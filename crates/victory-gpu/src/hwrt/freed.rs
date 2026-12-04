use std::collections::{BTreeSet, HashMap, hash_map::Entry};
use std::hash::Hash;
use std::ops::Deref;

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

    pub(super) fn as_slice(&self) -> &[Span] {
        match self {
            Self::One(span) => std::slice::from_ref(span),
            Self::Joined(spans) => spans,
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

/// The ordered index sorts by address first. At a range boundary include
/// every variant of the key, even when its signed suffix is negative.
pub(super) trait AddressKey: Copy + Ord + Hash {
    fn address(self) -> u64;
    fn first(address: u64) -> Self;
}

impl AddressKey for u64 {
    fn address(self) -> u64 {
        self
    }
    fn first(address: u64) -> Self {
        address
    }
}

impl AddressKey for (u64, u32, bool) {
    fn address(self) -> u64 {
        self.0
    }
    fn first(address: u64) -> Self {
        (address, 0, false)
    }
}

impl AddressKey for (u64, u32, i32) {
    fn address(self) -> u64 {
        self.0
    }
    fn first(address: u64) -> Self {
        (address, 0, i32::MIN)
    }
}

/// Keep the hash table's lookup and iteration paths. Only new or removed
/// keys affect the optional ordered index. Both live under the caller's lock.
pub(super) struct AddressMap<K, V> {
    map: HashMap<K, V>,
    keys: Option<BTreeSet<K>>,
}

impl<K, V> Deref for AddressMap<K, V> {
    type Target = HashMap<K, V>;

    fn deref(&self) -> &Self::Target {
        &self.map
    }
}

impl<K: AddressKey, V> AddressMap<K, V> {
    pub(super) fn new(indexed: bool) -> Self {
        Self {
            map: HashMap::new(),
            keys: indexed.then(BTreeSet::new),
        }
    }

    pub(super) fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        self.map.get_mut(key)
    }

    pub(super) fn insert(&mut self, key: K, value: V) -> Option<V> {
        let Some(keys) = &mut self.keys else {
            return self.map.insert(key, value);
        };
        match self.map.entry(key) {
            Entry::Occupied(mut entry) => Some(entry.insert(value)),
            Entry::Vacant(entry) => {
                keys.insert(key);
                entry.insert(value);
                None
            }
        }
    }

    pub(super) fn remove(&mut self, key: &K) -> Option<V> {
        let value = self.map.remove(key)?;
        if let Some(keys) = &mut self.keys {
            keys.remove(key);
        }
        Some(value)
    }

    pub(super) fn keys_in(&self, (lo, hi): Span) -> Vec<K> {
        if lo >= hi {
            return Vec::new();
        }
        if let Some(keys) = &self.keys {
            keys.range(K::first(lo)..K::first(hi)).copied().collect()
        } else {
            self.map
                .keys()
                .copied()
                .filter(|key| lo <= key.address() && key.address() < hi)
                .collect()
        }
    }

    pub(super) fn invalidate(
        &mut self,
        spans: &Spans,
        mut removed: impl FnMut(u64, &V, Span),
    ) -> usize {
        let Some(keys) = &mut self.keys else {
            return invalidate(&mut self.map, spans, |key| key.address(), removed);
        };
        let mut candidates = Vec::new();
        let before = self.map.len();
        // A sparse range avoids inspecting unrelated slots. With many
        // victims, one sequential pass beats removing every key separately.
        let mut sparse_left = (before / 16).max(64);
        for &(lo, hi) in spans.as_slice() {
            if lo >= hi {
                continue;
            }
            candidates.extend(
                keys.range(K::first(lo)..K::first(hi))
                    .take(sparse_left + 1)
                    .copied(),
            );
            if candidates.len() > sparse_left {
                self.invalidate_dense(spans, removed);
                break;
            }
            sparse_left -= candidates.len();
            for key in candidates.drain(..) {
                let value = self.map.remove(&key).expect("RT address index out of sync");
                keys.remove(&key);
                removed(key.address(), &value, (lo, hi));
            }
        }
        before - self.map.len()
    }

    fn invalidate_dense(&mut self, spans: &Spans, removed: impl FnMut(u64, &V, Span)) {
        // If a retirement callback unwinds, fall back to hash-only lookups
        // on this table. Never retain a possibly stale address index.
        let mut keys = self
            .keys
            .take()
            .expect("dense RT eviction requires an address index");
        invalidate(&mut self.map, spans, |key| key.address(), removed);
        match *spans {
            Spans::One((lo, hi)) if keys.first().is_some_and(|key| lo <= key.address()) => {
                keys = keys.split_off(&K::first(hi));
            }
            Spans::One((lo, hi)) if keys.last().is_some_and(|key| key.address() < hi) => {
                keys.split_off(&K::first(lo));
            }
            _ => keys.retain(|key| spans.containing(key.address()).is_none()),
        }
        self.keys = Some(keys);
    }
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

    #[test]
    fn indexed_and_scanned_maps_match_after_mixed_mutations() {
        let mut scanned = AddressMap::new(false);
        let mut indexed = AddressMap::new(true);
        let mut rng = 384_u64;
        for step in 0..4000 {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let lo = if (rng & 8) == 0 {
                rng % 128
            } else {
                u64::MAX - rng % 128
            };
            let key = (lo, (rng % 3) as u32, i32::MIN + (rng % 7) as i32);
            match rng % 16 {
                0..=1 => assert_eq!(indexed.remove(&key), scanned.remove(&key)),
                2..=3 => {
                    let hi = lo.saturating_add(rng % 5);
                    let spans = Spans::joined(vec![(lo, hi), (2, 4), (7, 7)]);
                    let mut a = Vec::new();
                    let mut b = Vec::new();
                    let count =
                        scanned.invalidate(&spans, |va, value, span| a.push((va, *value, span)));
                    assert_eq!(
                        indexed.invalidate(&spans, |va, value, span| b.push((va, *value, span))),
                        count
                    );
                    a.sort_unstable();
                    b.sort_unstable();
                    assert_eq!(a, b);
                }
                4 => {
                    let hi = lo.saturating_add(16);
                    let mut expected = scanned.keys_in((lo, hi));
                    expected.sort_unstable();
                    assert_eq!(indexed.keys_in((lo, hi)), expected);
                }
                _ => assert_eq!(indexed.insert(key, step), scanned.insert(key, step)),
            }
            assert_eq!(indexed.map, scanned.map);
            assert_eq!(indexed.keys.as_ref().unwrap().len(), indexed.len());
        }
    }

    #[test]
    fn indexed_ranges_cover_all_keys_at_the_lower_boundary() {
        let mut index = AddressMap::new(true);
        for key in [(3, 0, i32::MIN), (3, 0, -1), (3, 1, 0), (4, 0, i32::MIN)] {
            index.insert(key, key);
        }
        assert_eq!(index.invalidate(&Spans::One((3, 4)), |_, _, _| {}), 3);
        assert!(index.contains_key(&(4, 0, i32::MIN)));
        let mut flips = AddressMap::new(true);
        flips.insert((3, 0, false), 0);
        flips.insert((3, 0, true), 1);
        assert_eq!(flips.keys_in((3, 4)), [(3, 0, false), (3, 0, true)]);
    }

    #[test]
    fn dense_eviction_leaves_the_index_ready_for_later_sparse_frees() {
        let ranges = [
            vec![(0, 900)],
            vec![(500, 1400)],
            vec![(250, 850)],
            vec![(20, 40), (150, 500)],
        ];
        for ranges in ranges {
            let mut scanned = AddressMap::new(false);
            let mut indexed = AddressMap::new(true);
            for key in 0..1024 {
                scanned.insert(key, key);
                indexed.insert(key, key);
            }
            for spans in [
                Spans::joined(ranges),
                Spans::One((2, 4)),
                Spans::One((995, 1000)),
            ] {
                let mut a = Vec::new();
                let mut b = Vec::new();
                assert_eq!(
                    scanned.invalidate(&spans, |va, _, _| a.push(va)),
                    indexed.invalidate(&spans, |va, _, _| b.push(va)),
                );
                a.sort_unstable();
                b.sort_unstable();
                assert_eq!(a, b);
                assert_eq!(indexed.map, scanned.map);
                let expected: BTreeSet<_> = scanned.keys_in((0, 1024)).into_iter().collect();
                assert_eq!(indexed.keys.as_ref().unwrap(), &expected);
            }
        }
    }
}
