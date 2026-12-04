use std::collections::{BTreeMap, HashMap, btree_map, hash_map::Entry};
use std::hash::Hash;
use std::ops::Deref;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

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

    fn from_notices(notices: &[Span]) -> Self {
        let mut valid = notices.iter().copied().filter(|&(lo, hi)| lo < hi);
        let Some((mut lo, mut hi)) = valid.next() else {
            return Self::Joined(Vec::new());
        };
        for (next_lo, next_hi) in valid {
            if hi < next_lo || next_hi < lo {
                return Self::joined(notices.to_vec());
            }
            lo = lo.min(next_lo);
            hi = hi.max(next_hi);
        }
        Self::One((lo, hi))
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

    fn overlaps(&self, first: u64, last: u64) -> bool {
        let spans = self.as_slice();
        spans
            .get(spans.partition_point(|&(_, hi)| hi <= first))
            .is_some_and(|&(lo, _)| lo <= last)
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

/// The ordered index sorts by address first, then any additional key fields.
pub(super) trait AddressKey: Copy + Ord + Hash {
    fn address(self) -> u64;
}

impl AddressKey for u64 {
    fn address(self) -> u64 {
        self
    }
}

impl AddressKey for (u64, u32, bool) {
    fn address(self) -> u64 {
        self.0
    }
}

impl AddressKey for (u64, u32, i32) {
    fn address(self) -> u64 {
        self.0
    }
}

/// Address blocks bound the amount of key data shifted by most mutations.
/// An isolated address costs one ordered entry and no separate allocation.
const BLOCK_SHIFT: u32 = 20;

enum Bucket<K> {
    Single(K),
    Many(Vec<K>),
}

impl<K: AddressKey> Bucket<K> {
    fn keys(&self) -> &[K] {
        match self {
            Self::Single(key) => std::slice::from_ref(key),
            Self::Many(keys) => keys,
        }
    }

    fn insert(&mut self, key: K) {
        match self {
            Self::Single(first) => {
                let pair = if *first < key {
                    [*first, key]
                } else {
                    [key, *first]
                };
                *self = Self::Many(pair.to_vec());
            }
            Self::Many(keys) if keys.last().is_some_and(|&last| last < key) => keys.push(key),
            Self::Many(keys) => keys.insert(keys.partition_point(|&other| other < key), key),
        }
    }

    fn remove(&mut self, key: &K) -> bool {
        match self {
            Self::Single(only) => {
                debug_assert!(*only == *key);
                true
            }
            Self::Many(keys) => {
                let at = keys
                    .binary_search(key)
                    .expect("RT address index out of sync");
                keys.remove(at);
                keys.is_empty()
            }
        }
    }
}

struct AddressIndex<K> {
    blocks: BTreeMap<u64, Bucket<K>>,
}

impl<K: AddressKey> AddressIndex<K> {
    fn new() -> Self {
        Self {
            blocks: BTreeMap::new(),
        }
    }

    fn insert(&mut self, key: K) {
        match self.blocks.entry(key.address() >> BLOCK_SHIFT) {
            btree_map::Entry::Vacant(slot) => {
                slot.insert(Bucket::Single(key));
            }
            btree_map::Entry::Occupied(mut slot) => slot.get_mut().insert(key),
        }
    }

    fn remove(&mut self, key: &K) {
        let btree_map::Entry::Occupied(mut slot) = self.blocks.entry(key.address() >> BLOCK_SHIFT)
        else {
            unreachable!("RT address index out of sync");
        };
        if slot.get_mut().remove(key) {
            slot.remove();
        }
    }

    fn range(&self, lo: u64, hi: u64) -> impl Iterator<Item = K> + '_ {
        self.blocks
            .range((lo >> BLOCK_SHIFT)..=((hi - 1) >> BLOCK_SHIFT))
            .flat_map(move |(_, bucket)| {
                let keys = bucket.keys();
                let first = keys.partition_point(|key| key.address() < lo);
                let end = keys.partition_point(|key| key.address() < hi);
                keys[first..end].iter().copied()
            })
    }

    fn trim(&mut self, spans: &Spans) {
        self.blocks.retain(|_, bucket| {
            let keys = bucket.keys();
            let (first, last) = (keys[0].address(), keys[keys.len() - 1].address());
            if spans.containing(first).is_some_and(|(_, hi)| last < hi) {
                return false;
            }
            if spans.overlaps(first, last)
                && let Bucket::Many(keys) = bucket
            {
                keys.retain(|key| spans.containing(key.address()).is_none());
                return !keys.is_empty();
            }
            true
        });
    }
}

/// Keep the hash table's lookup and iteration paths. Only new or removed
/// keys affect the optional ordered index. Both live under the caller's lock.
pub(super) struct AddressMap<K, V> {
    map: HashMap<K, V>,
    keys: Option<AddressIndex<K>>,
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
            keys: indexed.then(AddressIndex::new),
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
            keys.range(lo, hi).collect()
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
            candidates.extend(keys.range(lo, hi).take(sparse_left + 1));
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
        keys.trim(spans);
        self.keys = Some(keys);
    }
}

pub(super) fn first_notice(address: u64, notices: &[Span]) -> Option<Span> {
    notices
        .iter()
        .copied()
        .find(|&(lo, hi)| lo <= address && address < hi)
}

/// The high bit announces a batch; the remaining bits count active or
/// entering RT operations. Both share one modification order.
const PENDING: usize = 1 << (usize::BITS - 1);

pub(super) struct Gate {
    state: AtomicUsize,
    ranges: Mutex<Vec<Span>>,
}

impl Gate {
    pub(super) const fn new() -> Self {
        Self {
            state: AtomicUsize::new(0),
            ranges: Mutex::new(Vec::new()),
        }
    }

    pub(super) fn gather(&self, span: Span) -> bool {
        if self.state.load(Ordering::Relaxed) & !PENDING != 0 {
            return false;
        }
        let mut ranges = self.ranges.lock().unwrap_or_else(|e| e.into_inner());
        let can_append = if ranges.is_empty() {
            self.state
                .compare_exchange(0, PENDING, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
        } else {
            // The first notice already announced this batch. The mutex
            // orders appending with the flush even if an entrant is waiting.
            self.state.load(Ordering::Relaxed) == PENDING
        };
        if !can_append {
            return false;
        }
        // A waiter may now register, but the queue mutex keeps it from
        // flushing until this notice is visible.
        ranges.push(span);
        true
    }

    pub(super) fn flush(&self, apply: impl FnOnce(Spans, &[Span])) {
        if self.state.load(Ordering::Acquire) & PENDING != 0 {
            self.flush_pending(apply);
        }
    }

    fn flush_pending(&self, apply: impl FnOnce(Spans, &[Span])) {
        let mut ranges = self.ranges.lock().unwrap_or_else(|e| e.into_inner());
        if ranges.is_empty() {
            return;
        }
        // Publish completion while still holding the queue mutex, including
        // during unwinding. Waiters may enter only after this publication.
        struct Clear<'a>(&'a AtomicUsize);
        impl Drop for Clear<'_> {
            fn drop(&mut self) {
                self.0.fetch_and(!PENDING, Ordering::Release);
            }
        }
        let _clear = Clear(&self.state);
        let mut original = std::mem::take(&mut *ranges);
        apply(Spans::from_notices(&original), &original);
        original.clear();
        *ranges = original;
    }

    pub(super) fn enter(&self, apply: impl FnOnce(Spans, &[Span])) -> Activity<'_> {
        let state = self.state.fetch_add(1, Ordering::AcqRel);
        let active = Activity(self);
        if state & PENDING != 0 {
            self.flush_pending(apply);
        }
        active
    }
}

#[must_use]
pub(super) struct Activity<'a>(&'a Gate);

impl Drop for Activity<'_> {
    fn drop(&mut self) {
        self.0.state.fetch_sub(1, Ordering::Release);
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
        let pending = Gate::new();
        assert!(pending.gather((1, 3)));
        let outer = pending.enter(|spans, _| assert_eq!(spans.containing(2), Some((1, 3))));
        let inner = pending.enter(|_, _| panic!("another operation is active"));
        assert!(!pending.gather((3, 5)));
        drop(inner);
        assert!(!pending.gather((3, 5)));
        drop(outer);
        assert!(pending.gather((3, 5)));
        pending.flush(|spans, _| {
            assert_eq!(spans.containing(2), None);
            assert_eq!(spans.containing(3), Some((3, 5)));
        });
    }

    #[test]
    fn pending_flush_keeps_the_first_original_notice_for_diagnostics() {
        let gate = Gate::new();
        for notice in [(5, 15), (10, 20), (1, 5)] {
            assert!(gate.gather(notice));
        }
        gate.flush(|spans, original| {
            assert_eq!(spans.containing(10), Some((1, 20)));
            assert_eq!(first_notice(10, original), Some((5, 15)));
            assert_eq!(first_notice(15, original), Some((10, 20)));
            assert_eq!(first_notice(20, original), None);
        });
    }

    #[test]
    fn concurrent_entrants_wait_for_exactly_one_pending_flush() {
        use std::{
            sync::Barrier,
            thread,
            time::{Duration, Instant},
        };

        let gate = Gate::new();
        let flushing = Barrier::new(2);
        let flushed = AtomicUsize::new(0);
        assert!(gate.gather((1, 3)));
        thread::scope(|scope| {
            scope.spawn(|| {
                let _active = gate.enter(|_, _| {
                    flushing.wait();
                    let start = Instant::now();
                    while gate.state.load(Ordering::Acquire) != (PENDING | 2) {
                        assert!(start.elapsed() < Duration::from_secs(5));
                        thread::yield_now();
                    }
                    flushed.store(1, Ordering::Relaxed);
                });
            });
            flushing.wait();
            let _active = gate.enter(|_, _| panic!("the first entrant applies the queue"));
            assert_eq!(flushed.load(Ordering::Relaxed), 1);
        });
        assert!(gate.gather((3, 4)));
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
            assert_eq!(
                indexed
                    .keys
                    .as_ref()
                    .unwrap()
                    .blocks
                    .values()
                    .map(|b| b.keys().len())
                    .sum::<usize>(),
                indexed.len()
            );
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
                let mut expected = scanned.keys_in((0, 1024));
                expected.sort_unstable();
                assert_eq!(indexed.keys_in((0, 1024)), expected);
            }
        }
    }

    #[test]
    fn block_edges_and_multiple_dense_ranges_keep_exact_composite_keys() {
        const BLOCK: u64 = 1 << BLOCK_SHIFT;
        let mut scanned = AddressMap::new(false);
        let mut indexed = AddressMap::new(true);
        for block in 0..10 {
            for offset in (0..256).chain([BLOCK - 1]) {
                for tail in [i32::MIN, 0] {
                    let key = (block * BLOCK + offset, 0, tail);
                    indexed.insert(key, block);
                    scanned.insert(key, block);
                }
            }
        }
        let ranges = [
            (BLOCK - 1, BLOCK + 1),
            (2 * BLOCK + 30, 5 * BLOCK + 20),
            (7 * BLOCK, 8 * BLOCK),
        ];
        let removed = indexed.invalidate(&Spans::joined(ranges.to_vec()), |_, _, _| {});
        assert_eq!(
            removed,
            scanned.invalidate(&Spans::joined(ranges.to_vec()), |_, _, _| {})
        );
        assert_eq!(indexed.map, scanned.map);
        let mut kept = scanned.keys_in((0, 10 * BLOCK));
        kept.sort_unstable();
        assert_eq!(indexed.keys_in((0, 10 * BLOCK)), kept);
        assert_eq!(
            indexed.keys_in((BLOCK, BLOCK + 2)),
            [(BLOCK + 1, 0, i32::MIN), (BLOCK + 1, 0, 0)]
        );
    }
}
