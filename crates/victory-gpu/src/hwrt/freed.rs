use std::collections::HashMap;

pub(super) type Span = (u64, u64);

/// Half-open ranges. Keep the one-range case allocation-free.
#[derive(Clone)]
pub(super) enum Spans {
    One(Span),
    Joined(Vec<Span>),
}

impl Spans {
    pub(super) fn joined(mut ranges: Vec<Span>) -> Self {
        ranges.sort_unstable();
        let mut kept = 0;
        for i in 0..ranges.len() {
            let (lo, hi) = ranges[i];
            if lo >= hi {
                continue;
            }
            if kept > 0 && lo <= ranges[kept - 1].1 {
                ranges[kept - 1].1 = ranges[kept - 1].1.max(hi);
            } else {
                ranges[kept] = (lo, hi);
                kept += 1;
            }
        }
        ranges.truncate(kept);
        match ranges.as_slice() {
            &[one] => Self::One(one),
            _ => Self::Joined(ranges),
        }
    }

    pub(super) fn containing(&self, address: u64) -> Option<Span> {
        match self {
            &Self::One((lo, hi)) => (lo <= address && address < hi).then_some((lo, hi)),
            Self::Joined(spans) => spans
                .get(spans.partition_point(|&(_, hi)| hi <= address))
                .copied()
                .filter(|&(lo, _)| lo <= address),
        }
    }
}

pub(super) fn invalidate<K, V>(
    map: &mut HashMap<K, V>,
    spans: &Spans,
    mut address: impl FnMut(&K) -> u64,
    mut removed: impl FnMut(u64, &V, Span),
) -> usize {
    let before = map.len();
    map.retain(|key, value| {
        let va = address(key);
        if let Some(span) = spans.containing(va) {
            removed(va, value, span);
            false
        } else {
            true
        }
    });
    before - map.len()
}

#[derive(Default)]
pub(super) struct Pending {
    active: usize,
    ranges: Vec<Span>,
}

impl Pending {
    pub(super) const fn new() -> Self {
        Self {
            active: 0,
            ranges: Vec::new(),
        }
    }

    pub(super) fn gather(&mut self, span: Span) -> bool {
        if self.active != 0 {
            return false;
        }
        self.ranges.push(span);
        true
    }

    pub(super) fn flush(&mut self, apply: impl FnOnce(Spans)) {
        if !self.ranges.is_empty() {
            debug_assert_eq!(self.active, 0);
            apply(Spans::joined(std::mem::take(&mut self.ranges)));
        }
    }

    pub(super) fn enter(&mut self, apply: impl FnOnce(Spans)) {
        self.flush(apply);
        self.active += 1;
    }

    pub(super) fn leave(&mut self) {
        self.active -= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joined_eviction_matches_single_spans_on_randomized_registries() {
        let mut rng = 384_u64;
        for _ in 0..200 {
            let mut next = || {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                rng
            };
            let mut ranges: Vec<_> = (0..32)
                .map(|_| {
                    let lo = next() % 256;
                    (lo, lo + next() % 12)
                })
                .collect();
            ranges.extend([
                (0, 0),
                (12, 16),
                (16, 20),
                (17, 18),
                (u64::MAX - 2, u64::MAX),
            ]);
            let mut old: HashMap<_, _> = (0..280)
                .chain(u64::MAX - 3..=u64::MAX)
                .map(|k| (k, k % 5))
                .collect();
            let mut batched = old.clone();
            let mut removed_old = 0;
            for &span in &ranges {
                removed_old += invalidate(&mut old, &Spans::One(span), |&k| k, |_, _, _| {});
            }
            let removed = invalidate(&mut batched, &Spans::joined(ranges), |&k| k, |_, _, _| {});
            assert_eq!(removed, removed_old);
            assert_eq!(batched, old);
        }
    }

    #[test]
    fn an_intervening_operation_flushes_and_prevents_gathering() {
        let mut pending = Pending::default();
        assert!(pending.gather((1, 3)));
        pending.enter(|spans| assert_eq!(spans.containing(2), Some((1, 3))));
        pending.enter(|_| panic!("another operation is active"));
        assert!(!pending.gather((3, 5)));
        pending.leave();
        assert!(!pending.gather((3, 5)));
        pending.leave();
        assert!(pending.gather((3, 5)));
        pending.flush(|spans| {
            assert_eq!(spans.containing(2), None);
            assert_eq!(spans.containing(3), Some((3, 5)));
        });
    }
}
