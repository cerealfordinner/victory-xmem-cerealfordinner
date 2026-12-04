use std::sync::Arc;

/// Maximum linear-probe distance matching `REMAP_HLSL`.
pub(super) const PROBES: usize = 64;

/// Minimum slot count of the BLAS remap hash table.
pub(super) const MIN_CAP: u32 = 4096;

/// Upper bound on spare upload memory held in `HwRtManager::tables`.
pub(super) const REMAP_TABLE_SPARE_BYTES: u64 = 16 << 20;

/// Largest snapshot bucket retained inside `TableCache::snapshot`.
pub(super) const REMAP_SNAPSHOT_MAX_BYTES: u64 = 16 << 20;

/// CPU `entries` scratch ceiling before excess capacity is released on shrink.
const SCRATCH_KEEP_MAX_SLOTS: usize = 262_144;

/// Remap snapshot reuse is enabled unless explicitly disabled with `=0`.
pub(super) fn enabled(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_none_or(|value| value != "0")
}

/// 32-bit mix matching `hash_u64` in `REMAP_HLSL`.
pub(super) fn hash_u64(va: u64) -> u32 {
    let lo = va as u32;
    let hi = (va >> 32) as u32;
    let mut h = lo ^ hi.wrapping_mul(0x9e37_79b9);
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    h
}

/// Power-of-two capacity preserving load factor <= 0.5 with a 1,024-entry headroom.
pub(super) fn table_cap(live_len: usize) -> u32 {
    ((live_len + 1024) * 2)
        .next_power_of_two()
        .max(MIN_CAP as usize) as u32
}

/// Populates `entries` (cap slots of `[console_va, host_va]`) and records
/// indices in `live` that were inserted within [`PROBES`].
pub(super) fn build_entries_into(
    entries: &mut Vec<[u64; 2]>,
    cap: u32,
    live: &[(u64, u64)],
    named: &mut Vec<usize>,
) {
    let cap_usize = cap as usize;
    entries.clear();
    entries.resize(cap_usize, [0u64, 0u64]);
    let shrink_floor = cap_usize.max(MIN_CAP as usize);
    if entries.capacity() > shrink_floor.saturating_mul(4)
        && entries.capacity() > SCRATCH_KEEP_MAX_SLOTS
    {
        entries.shrink_to(shrink_floor);
    }

    named.clear();
    named.reserve(live.len().saturating_sub(named.capacity()));
    let mask = (cap - 1) as usize;
    'live: for (i, &(key, host)) in live.iter().enumerate() {
        if key == 0 {
            continue;
        }
        let mut slot = (hash_u64(key) as usize) & mask;
        for _ in 0..PROBES {
            if entries[slot][0] == 0 {
                entries[slot] = [key, host];
                named.push(i);
                continue 'live;
            }
            slot = (slot + 1) & mask;
        }
    }
}

/// Allocates and builds a remap table (`cap` slots) plus inserted `live` indices.
#[allow(dead_code)]
pub(super) fn table_entries(cap: u32, live: &[(u64, u64)]) -> (Vec<[u64; 2]>, Vec<usize>) {
    let mut entries = Vec::new();
    let mut named = Vec::new();
    build_entries_into(&mut entries, cap, live, &mut named);
    (entries, named)
}

/// CPU mirror of `REMAP_HLSL` lookup for validation and testing.
#[allow(dead_code)]
pub(super) fn remap_lookup(entries: &[[u64; 2]], key: u64) -> Option<u64> {
    let mask = entries.len().checked_sub(1)?;
    let slot = (hash_u64(key) as usize) & mask;
    for step in 0..PROBES {
        let e = entries[(slot + step) & mask];
        if e[0] == 0 {
            break;
        }
        if e[0] == key {
            return Some(e[1]);
        }
    }
    None
}

/// Immutable GPU-visible remap table snapshot keyed by `Ledger::version`.
#[allow(dead_code)]
pub(super) struct Snapshot<P, R> {
    pub(super) version: u64,
    pub(super) cap: u32,
    pub(super) gpu_va: u64,
    pub(super) bucket: u64,
    pub(super) piece: P,
    pub(super) refs: Arc<R>,
}

/// Remap table lease bound to a TLAS remap step.
pub(super) enum RemapUse<P, R> {
    Shared(Arc<Snapshot<P, R>>),
    Owned {
        piece: P,
        gpu_va: u64,
        cap: u32,
        refs: Arc<R>,
    },
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) struct RemapStats {
    pub(super) snapshot_hits: u64,
    pub(super) snapshot_misses: u64,
    pub(super) copied_bytes: u64,
    pub(super) upload_allocs: u64,
}

/// Cached CPU entries plus the latest immutable GPU-readable snapshot by version.
pub(super) struct TableCache<P, R> {
    version: u64,
    cap: u32,
    entries: Vec<[u64; 2]>,
    refs: Option<Arc<R>>,
    snapshot: Option<Arc<Snapshot<P, R>>>,
    scratch_named: Vec<usize>,
    pub(super) left_out: usize,
    pub(super) stats: RemapStats,
}

impl<P, R> Default for TableCache<P, R> {
    fn default() -> Self {
        Self {
            version: 0,
            cap: 0,
            entries: Vec::new(),
            refs: None,
            snapshot: None,
            scratch_named: Vec::new(),
            left_out: 0,
            stats: RemapStats::default(),
        }
    }
}

impl<P, R> TableCache<P, R> {
    /// Returns a GPU-readable remap table for `version`, reusing the cached
    /// immutable snapshot when `reuse_snapshots` is true and `version` matches.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn prepare_remap<L>(
        &mut self,
        version: u64,
        reuse_snapshots: bool,
        mut build_live: impl FnMut() -> (Vec<(u64, u64)>, L, usize),
        mut build_refs: impl FnMut(&[usize], &L) -> R,
        mut alloc_piece: impl FnMut(u64) -> Option<(P, u64, *mut u8, u64)>,
        mut retire_refs: impl FnMut(Arc<R>),
        mut retire_snapshot: impl FnMut(Arc<Snapshot<P, R>>),
    ) -> Option<RemapUse<P, R>> {
        if reuse_snapshots
            && let Some(snap) = &self.snapshot
            && snap.version == version
        {
            self.stats.snapshot_hits += 1;
            return Some(RemapUse::Shared(Arc::clone(snap)));
        }

        if self.version != version || self.refs.is_none() {
            let (live, live_aux, unmade) = build_live();
            let cap = table_cap(live.len());
            build_entries_into(&mut self.entries, cap, &live, &mut self.scratch_named);
            self.left_out = live.len() - self.scratch_named.len() + unmade;
            let refs = Arc::new(build_refs(&self.scratch_named, &live_aux));
            self.version = version;
            self.cap = cap;
            if let Some(old_refs) = self.refs.replace(refs) {
                retire_refs(old_refs);
            }
            if let Some(old_snap) = self.snapshot.take() {
                retire_snapshot(old_snap);
            }
        }

        let cap = self.cap;
        let bytes = u64::from(cap) * 16;
        let (piece, gpu_va, ptr, bucket) = alloc_piece(bytes)?;
        // SAFETY: `alloc_piece` provides at least `bytes` (`cap * 16`) writable
        // upload bytes at `ptr`, and `self.entries` contains `cap` `[u64; 2]` slots.
        unsafe {
            std::ptr::copy_nonoverlapping(
                self.entries.as_ptr(),
                ptr.cast::<[u64; 2]>(),
                cap as usize,
            );
        }
        self.stats.snapshot_misses += 1;
        self.stats.copied_bytes += bytes;
        self.stats.upload_allocs += 1;

        let refs = Arc::clone(self.refs.as_ref()?);
        if reuse_snapshots {
            let snap = Arc::new(Snapshot {
                version,
                cap,
                gpu_va,
                bucket,
                piece,
                refs,
            });
            if bucket <= REMAP_SNAPSHOT_MAX_BYTES
                && let Some(old_snap) = self.snapshot.replace(Arc::clone(&snap))
            {
                retire_snapshot(old_snap);
            }
            Some(RemapUse::Shared(snap))
        } else {
            if let Some(old_snap) = self.snapshot.take() {
                retire_snapshot(old_snap);
            }
            Some(RemapUse::Owned {
                piece,
                gpu_va,
                cap,
                refs,
            })
        }
    }

    #[allow(dead_code)]
    pub(super) fn snapshot_bytes(&self) -> u64 {
        self.snapshot.as_ref().map_or(0, |snap| snap.bucket)
    }

    #[allow(dead_code)]
    pub(super) fn scratch_bytes(&self) -> u64 {
        (self.entries.capacity() * size_of::<[u64; 2]>()) as u64
    }
}

/// Per-list remap binding state across executions.
pub(super) struct RemapRun<P, R> {
    number: u64,
    piece: Option<P>,
    snapshot: Option<Arc<Snapshot<P, R>>>,
    refs: Option<Arc<R>>,
}

impl<P, R> Default for RemapRun<P, R> {
    fn default() -> Self {
        Self {
            number: 0,
            piece: None,
            snapshot: None,
            refs: None,
        }
    }
}

impl<P, R> RemapRun<P, R> {
    /// Binds `use_table` to the list's remap step, updating indirect arguments
    /// when needed and retiring any superseded upload pieces/snapshots/refs.
    /// Returns `(refs, args_written, rewritten_in_flight)`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bind(
        &mut self,
        use_table: RemapUse<P, R>,
        number: u64,
        finished: u64,
        mut write_args: impl FnMut(u64, u32),
        mut retire_piece: impl FnMut(P),
        mut retire_snapshot: impl FnMut(Arc<Snapshot<P, R>>),
        mut retire_refs: impl FnMut(Arc<R>),
    ) -> (Arc<R>, bool, bool) {
        match use_table {
            RemapUse::Shared(snap) => {
                let same = self.piece.is_none()
                    && self
                        .snapshot
                        .as_ref()
                        .is_some_and(|old| Arc::ptr_eq(old, &snap));
                if same {
                    self.number = number;
                    return (Arc::clone(&snap.refs), false, false);
                }
                write_args(snap.gpu_va, snap.cap - 1);
                let rewritten = self.number != 0 && self.number > finished;
                self.number = number;
                if let Some(old_piece) = self.piece.take() {
                    retire_piece(old_piece);
                }
                if let Some(old_snap) = self.snapshot.replace(Arc::clone(&snap)) {
                    retire_snapshot(old_snap);
                }
                if let Some(old_refs) = self.refs.take() {
                    retire_refs(old_refs);
                }
                (Arc::clone(&snap.refs), true, rewritten)
            }
            RemapUse::Owned {
                piece,
                gpu_va,
                cap,
                refs,
            } => {
                write_args(gpu_va, cap - 1);
                let rewritten = self.number != 0 && self.number > finished;
                self.number = number;
                if let Some(old_snap) = self.snapshot.take() {
                    retire_snapshot(old_snap);
                }
                if let Some(old_piece) = self.piece.replace(piece) {
                    retire_piece(old_piece);
                }
                if let Some(old_refs) = self.refs.replace(Arc::clone(&refs)) {
                    retire_refs(old_refs);
                }
                (refs, true, rewritten)
            }
        }
    }

    #[allow(dead_code)]
    pub(super) fn has_snapshot(&self) -> bool {
        self.snapshot.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::ffi::OsStr;
    use std::sync::Mutex;

    const BURY_LAG: u64 = 128;

    #[derive(Clone)]
    struct MockPool {
        inner: Arc<Mutex<MockPoolInner>>,
    }

    struct MockPoolInner {
        spare: Vec<(u64, Vec<[u64; 2]>)>,
        spare_bytes: u64,
        live_buffers: usize,
        retired: std::collections::VecDeque<(u64, Box<dyn Send>)>,
        next_va: u64,
    }

    struct MockPiece {
        bucket: u64,
        data: Option<Vec<[u64; 2]>>,
        pool: MockPool,
    }

    impl Drop for MockPiece {
        fn drop(&mut self) {
            let Some(data) = self.data.take() else { return };
            let mut inner = self.pool.inner.lock().unwrap();
            inner.spare_bytes += self.bucket;
            inner.spare.push((self.bucket, data));
            while inner.spare_bytes > REMAP_TABLE_SPARE_BYTES {
                let (b, _) = inner.spare.remove(0);
                inner.spare_bytes -= b;
                inner.live_buffers -= 1;
            }
        }
    }

    struct MockRefs {
        held_blases: Vec<u64>,
    }

    impl MockPool {
        fn new() -> Self {
            Self {
                inner: Arc::new(Mutex::new(MockPoolInner {
                    spare: Vec::new(),
                    spare_bytes: 0,
                    live_buffers: 0,
                    retired: std::collections::VecDeque::new(),
                    next_va: 0x1_0000_0000,
                })),
            }
        }

        fn alloc(&self, bytes: u64) -> (MockPiece, u64, *mut u8, u64) {
            let bucket = bytes.max(64 << 10).next_power_of_two();
            let mut inner = self.inner.lock().unwrap();
            let mut data = if let Some(pos) = inner.spare.iter().rposition(|(b, _)| *b == bucket) {
                let (b, buf) = inner.spare.swap_remove(pos);
                inner.spare_bytes -= b;
                buf
            } else {
                inner.live_buffers += 1;
                vec![[0u64; 2]; (bucket / 16) as usize]
            };
            let gpu_va = inner.next_va;
            inner.next_va += bucket;
            let ptr = data.as_mut_ptr().cast::<u8>();
            (
                MockPiece {
                    bucket,
                    data: Some(data),
                    pool: self.clone(),
                },
                gpu_va,
                ptr,
                bucket,
            )
        }

        fn retire_piece(&self, newest: u64, p: MockPiece) {
            self.inner
                .lock()
                .unwrap()
                .retired
                .push_back((newest, Box::new(p)));
        }

        fn retire_snap(&self, newest: u64, s: Arc<Snapshot<MockPiece, MockRefs>>) {
            self.inner
                .lock()
                .unwrap()
                .retired
                .push_back((newest, Box::new(s)));
        }

        fn retire_refs(&self, newest: u64, r: Arc<MockRefs>) {
            self.inner
                .lock()
                .unwrap()
                .retired
                .push_back((newest, Box::new(r)));
        }

        fn bury(&self, finished: u64) {
            loop {
                let item = {
                    let mut inner = self.inner.lock().unwrap();
                    let ready = inner
                        .retired
                        .front()
                        .is_some_and(|(sub, _)| sub.saturating_add(BURY_LAG) <= finished);
                    if ready {
                        inner.retired.pop_front()
                    } else {
                        None
                    }
                };
                if let Some((_, obj)) = item {
                    drop(obj);
                } else {
                    break;
                }
            }
        }
    }

    fn read_piece(
        use_table: &RemapUse<MockPiece, MockRefs>,
        cap: u32,
        pool: &MockPool,
    ) -> Vec<[u64; 2]> {
        let _ = pool;
        match use_table {
            RemapUse::Shared(snap) => snap.piece.data.as_ref().unwrap()[..cap as usize].to_vec(),
            RemapUse::Owned { piece, .. } => piece.data.as_ref().unwrap()[..cap as usize].to_vec(),
        }
    }

    #[test]
    fn enabled_accepts_default_and_opts_out_on_zero() {
        assert!(enabled(None));
        assert!(enabled(Some(OsStr::new("1"))));
        assert!(enabled(Some(OsStr::new("yes"))));
        assert!(!enabled(Some(OsStr::new("0"))));
    }

    #[test]
    fn unchanged_version_reuses_snapshot_across_lists_without_copy_or_alloc() {
        let pool = MockPool::new();
        let mut cache = TableCache::default();
        let mut runs = [RemapRun::default(), RemapRun::default()];
        let live = vec![(0x1000, 0xA000), (0x2000, 0xB000), (0x3000, 0xC000)];

        for (sub, idx) in [(1u64, 0usize), (2, 1), (3, 0), (4, 1)] {
            let run = &mut runs[idx];
            let mut args = (0u64, 0u32);
            let used = cache
                .prepare_remap(
                    1,
                    true,
                    || (live.clone(), live.clone(), 0),
                    |named, src| MockRefs {
                        held_blases: named.iter().map(|&i| src[i].1).collect(),
                    },
                    |bytes| Some(pool.alloc(bytes)),
                    |r| pool.retire_refs(sub, r),
                    |s| pool.retire_snap(sub, s),
                )
                .unwrap();
            let (refs, wrote, rewritten) = run.bind(
                used,
                sub,
                0,
                |va, mask| args = (va, mask),
                |p| pool.retire_piece(sub, p),
                |s| pool.retire_snap(sub, s),
                |r| pool.retire_refs(sub, r),
            );
            assert_eq!(refs.held_blases.len(), 3);
            assert!(!rewritten);
            // Sub 1 & 2 bind a brand-new cell (`wrote == true`), while sub 3 & 4
            // re-execute existing lists with the exact same snapshot (`wrote == false`).
            assert_eq!(wrote, sub <= 2);
            if wrote {
                assert_ne!(args.0, 0);
                assert_eq!(args.1, MIN_CAP - 1);
            }
        }

        assert_eq!(cache.stats.snapshot_misses, 1);
        assert_eq!(cache.stats.snapshot_hits, 3);
        assert_eq!(cache.stats.upload_allocs, 1);
        assert_eq!(cache.stats.copied_bytes, u64::from(MIN_CAP) * 16);
        assert!(runs[0].has_snapshot() && runs[1].has_snapshot());
    }

    #[test]
    fn differential_randomized_updates_and_shrinkage_match_between_modes() {
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next_u64 = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };

        let mut ledger: BTreeMap<u64, u64> = BTreeMap::new();
        let mut version = 1u64;
        let mut cache_on = TableCache::default();
        let mut cache_off = TableCache::default();
        let pool_on = MockPool::new();
        let pool_off = MockPool::new();
        let mut runs_on = [RemapRun::default(), RemapRun::default()];
        let mut runs_off = [RemapRun::default(), RemapRun::default()];

        for step in 1u64..=300 {
            // Grow up to >4096 keys, stay unchanged on half of the steps, then shrink back.
            let phase_change = step % 3 == 1;
            if phase_change {
                version += 1;
                if step < 120 {
                    for _ in 0..80 {
                        let c_va = ((next_u64() % 20_000) + 1) * 256;
                        let h_va = 0x1_0000_0000 + c_va;
                        ledger.insert(c_va, h_va);
                    }
                } else {
                    let keys: Vec<u64> = ledger.keys().copied().take(90).collect();
                    for k in keys {
                        ledger.remove(&k);
                    }
                }
            }
            let live: Vec<(u64, u64)> = ledger.iter().map(|(&k, &v)| (k, v)).collect();
            let list_idx = (step as usize) & 1;

            let use_on = cache_on
                .prepare_remap(
                    version,
                    true,
                    || (live.clone(), live.clone(), 0),
                    |named, src| MockRefs {
                        held_blases: named.iter().map(|&i| src[i].1).collect(),
                    },
                    |b| Some(pool_on.alloc(b)),
                    |r| pool_on.retire_refs(step, r),
                    |s| pool_on.retire_snap(step, s),
                )
                .unwrap();
            let use_off = cache_off
                .prepare_remap(
                    version,
                    false,
                    || (live.clone(), live.clone(), 0),
                    |named, src| MockRefs {
                        held_blases: named.iter().map(|&i| src[i].1).collect(),
                    },
                    |b| Some(pool_off.alloc(b)),
                    |r| pool_off.retire_refs(step, r),
                    |s| pool_off.retire_snap(step, s),
                )
                .unwrap();

            let cap = table_cap(live.len());
            let entries_on = read_piece(&use_on, cap, &pool_on);
            let entries_off = read_piece(&use_off, cap, &pool_off);
            assert_eq!(entries_on, entries_off, "step {step} bit-exact parity");
            for &(k, v) in live.iter().take(64) {
                assert_eq!(remap_lookup(&entries_on, k), Some(v));
            }

            let mut args_on = (0u64, 0u32);
            let mut args_off = (0u64, 0u32);
            let _ = runs_on[list_idx].bind(
                use_on,
                step,
                step.saturating_sub(2),
                |va, mask| args_on = (va, mask),
                |p| pool_on.retire_piece(step, p),
                |s| pool_on.retire_snap(step, s),
                |r| pool_on.retire_refs(step, r),
            );
            let _ = runs_off[list_idx].bind(
                use_off,
                step,
                step.saturating_sub(2),
                |va, mask| args_off = (va, mask),
                |p| pool_off.retire_piece(step, p),
                |s| pool_off.retire_snap(step, s),
                |r| pool_off.retire_refs(step, r),
            );
            pool_on.bury(step);
            pool_off.bury(step);
            assert!(pool_on.inner.lock().unwrap().spare_bytes <= REMAP_TABLE_SPARE_BYTES);
            let _ = (args_on, args_off);
        }

        // Verify full drain releases all retired buffers cleanly.
        drop(cache_on);
        drop(runs_on);
        pool_on.bury(10_000);
        assert!(pool_on.inner.lock().unwrap().retired.is_empty());
        assert!(pool_on.inner.lock().unwrap().spare_bytes <= REMAP_TABLE_SPARE_BYTES);
    }

    #[test]
    fn oversized_snapshot_is_not_pinned_and_alloc_failure_keeps_prior_state() {
        let pool = MockPool::new();
        let mut cache = TableCache::default();
        let mut run = RemapRun::default();
        let large_live: Vec<(u64, u64)> = (1..=600_000u64).map(|i| (i * 256, i * 512)).collect();
        // cap > 1M slots => bytes > 16 MiB (REMAP_SNAPSHOT_MAX_BYTES)
        let cap = table_cap(large_live.len());
        assert!(u64::from(cap) * 16 > REMAP_SNAPSHOT_MAX_BYTES);

        let used = cache
            .prepare_remap(
                1,
                true,
                || (large_live.clone(), large_live.clone(), 0),
                |named, src| MockRefs {
                    held_blases: named.iter().map(|&i| src[i].1).collect(),
                },
                |bytes| Some(pool.alloc(bytes)),
                |r| pool.retire_refs(1, r),
                |s| pool.retire_snap(1, s),
            )
            .unwrap();
        assert_eq!(cache.snapshot_bytes(), 0);
        let mut args = (0u64, 0u32);
        let (_, wrote, _) = run.bind(
            used,
            1,
            0,
            |va, mask| args = (va, mask),
            |p| pool.retire_piece(1, p),
            |s| pool.retire_snap(1, s),
            |r| pool.retire_refs(1, r),
        );
        assert!(wrote);
        let saved_args = args;

        // Allocation failure leaves existing `run` and `args` intact.
        let fail = cache.prepare_remap(
            2,
            true,
            || (vec![(0x100, 0x200)], vec![(0x100, 0x200)], 0),
            |_, _| MockRefs {
                held_blases: vec![0x200],
            },
            |_| None,
            |r| pool.retire_refs(2, r),
            |s| pool.retire_snap(2, s),
        );
        assert!(fail.is_none());
        assert_eq!(args, saved_args);
        assert!(run.has_snapshot());
    }

    #[test]
    fn overlapping_submissions_and_newer_snapshots_keep_retired_refs_alive() {
        let pool = MockPool::new();
        let mut cache = TableCache::default();
        let mut run = RemapRun::default();

        // Submission 10 binds snapshot v1 on an in-flight list.
        let v1_live = vec![(0x1000, 0xA000)];
        let u1 = cache
            .prepare_remap(
                1,
                true,
                || (v1_live.clone(), v1_live.clone(), 0),
                |named, src| MockRefs {
                    held_blases: named.iter().map(|&i| src[i].1).collect(),
                },
                |b| Some(pool.alloc(b)),
                |r| pool.retire_refs(10, r),
                |s| pool.retire_snap(10, s),
            )
            .unwrap();
        let (refs1, wrote1, rewritten1) = run.bind(
            u1,
            10,
            5,
            |_, _| {},
            |p| pool.retire_piece(10, p),
            |s| pool.retire_snap(10, s),
            |r| pool.retire_refs(10, r),
        );
        assert!(wrote1 && !rewritten1);
        assert_eq!(refs1.held_blases, vec![0xA000]);

        // Submission 11 updates ledger to v2 while submission 10 is still in flight (`finished = 5`).
        // Re-binding the list rewrites indirect args cleanly (`rewritten == true`) and retires v1
        // snapshot + refs until `11 + BURY_LAG` completes.
        let v2_live = vec![(0x2000, 0xB000)];
        let u2 = cache
            .prepare_remap(
                2,
                true,
                || (v2_live.clone(), v2_live.clone(), 0),
                |named, src| MockRefs {
                    held_blases: named.iter().map(|&i| src[i].1).collect(),
                },
                |b| Some(pool.alloc(b)),
                |r| pool.retire_refs(11, r),
                |s| pool.retire_snap(11, s),
            )
            .unwrap();
        let (refs2, wrote2, rewritten2) = run.bind(
            u2,
            11,
            5,
            |_, _| {},
            |p| pool.retire_piece(11, p),
            |s| pool.retire_snap(11, s),
            |r| pool.retire_refs(11, r),
        );
        assert!(wrote2 && rewritten2);
        assert_eq!(refs2.held_blases, vec![0xB000]);
        assert!(pool.inner.lock().unwrap().spare_bytes == 0);
        assert!(!pool.inner.lock().unwrap().retired.is_empty());

        // Burying before `11 + BURY_LAG` must retain retired v1 snapshot/piece/refs.
        pool.bury(11 + BURY_LAG - 1);
        assert!(!pool.inner.lock().unwrap().retired.is_empty());
        assert_eq!(pool.inner.lock().unwrap().spare_bytes, 0);

        // Once `11 + BURY_LAG` finishes, v1 piece returns to spare pool and v1 refs drop.
        pool.bury(11 + BURY_LAG);
        assert!(pool.inner.lock().unwrap().retired.is_empty());
        assert_eq!(pool.inner.lock().unwrap().spare_bytes, 64 << 10);
    }
}
