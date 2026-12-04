# Upstream PRs Analysis & Local Improvements

*Generated: 2026-12-03*
*Refreshed: 2026-12-04 (reconciled against current tree)*
*Upstream: lobomfz/VIctory-xmem*
*Our fork: cerealfordinner/victory-xmem-cerealfordinner*

> **Status 2026-12-04.** Most items below have since merged upstream and are
> present in the tree. Verified present: `VICTORY_SWEEP_SETTLE`,
> `VICTORY_PAGE_YIELD_PCT`, `VICTORY_PAGES_SEEN`, `VICTORY_HW_RT_DEMOTE`,
> `VICTORY_HW_RT_PACK`, `VICTORY_HW_RT_LEAN_BUILDER`, `VICTORY_BVH_LOOKAHEAD`,
> `VICTORY_RECORD_PLACES`/`RANGES`, `VICTORY_CLUSTER_GUEST_LOADS`,
> `VICTORY_UNIFORM_GUEST_LOADS`, plus `hwrt.rs`, the paging/residency and watch
> modules, and bench tooling in `tools/`. Sections 2 and 5 are kept for history;
> treat their "open"/"to implement" labels as stale. Still **not** in the tree:
> the sibling-fork software-RT vars `VICTORY_REHYDRATE_PREP`, `VICTORY_RT_MISS`,
> `VICTORY_MEMORY_PEEL`, `VICTORY_MEMORY_UINT4` (from
> `MJ26gaming/victory-rdna4-linux-rt-MJ26`; the last is its "+3.4 fps software
> RT" switch). Our open upstream PRs are tracked via `gh pr list --author
> cerealfordinner --state open`.

---

## 1. Merged Upstream Changes (Completed ✅)

Successfully merged `upstream/main` (commit `0b652f8`) with 80+ commits including:

| Area | PRs | Key Changes |
|------|-----|-------------|
| **Menu/Settings** | #348, #335 | Menu groups, readable names, missing settings |
| **Pipeline** | #335, #343, #315 | Name locks fix, warm start, HDR10 |
| **Residency/Paging** | #303, #356 | Adaptive paging, VRAM yield with hysteresis, page observation |
| **Performance** | Multiple (tommiehansen) | BVH, descriptor copy spans, guest loads, shader caching |
| **Hardware RT** | #262, #274, #306, #323, #328 | Ray queries, compact structures, sparse blocks |
| **Steam Deck** | #277, #333 | Memory guard, APU stability |
| **Input** | #339, #280, #311 | Plane controls, native keys, untrack deps |

---

## 2. High-Impact Open Upstream PRs (Priority Order)

### 🔴 Critical - Directly Address Our Log Issues

| PR | Title | Why Critical |
|----|-------|--------------|
| **[#356](https://github.com/lobomfz/VIctory-xmem/pull/356)** | `residency: adapt guest VRAM room with hysteresis and delayed-release damping` | **Directly fixes "shaders touched pages that had no copy"** - adds `VICTORY_PAGE_YIELD_PCT` with 3% hysteresis, GTT-aware yielding |
| **[#303](https://github.com/lobomfz/VIctory-xmem/pull/303)** | `residency: observe physical-page access and rank eligible VRAM promotions` | **Ranks pages by actual access** for smarter promotion/demotion decisions |
| **[#354](https://github.com/lobomfz/VIctory-xmem/pull/354)** | `host: sweep runs behind flights instead of draining every 1.5s (VICTORY_SWEEP_SETTLE)` | **Reduces GPU stalls** - sweep no longer blocks submissions |
| **[#355](https://github.com/lobomfz/VIctory-xmem/pull/355)** | `host, resource: spread sweep's texture look, placed textures outside table lock` | **Reduces lock contention** on hot paths |

### 🟡 High - Major Performance/Fidelity

| PR | Title | Impact |
|----|-------|--------|
| **[#342](https://github.com/lobomfz/VIctory-xmem/pull/342)** | Hardware RT: #262, #274, #306, #323, #328 combined | **Full hardware ray tracing** - ray queries, compact structures, demotion |
| **[#352](https://github.com/lobomfz/VIctory-xmem/pull/352)** | `shader: prove uniform shifted scalar addresses, share wide SMEM lookups` | Shader perf: uniform address proof + SMEM sharing |
| **[#351](https://github.com/lobomfz/VIctory-xmem/pull/351)** | `shader: cluster shifted, strided, and saddr guest loads` | Shader perf: load clustering |
| **[#344](https://github.com/lobomfz/VIctory-xmem/pull/344)** | `shader: wave32 pixel programs keep console lane numbers` | Fixes #189 (wave32 emulation) |
| **[#313](https://github.com/lobomfz/VIctory-xmem/pull/313)** | `draw: adapt frame budget for background texture streaming` | Dynamic frame budget for streaming |
| **[#308](https://github.com/lobomfz/VIctory-xmem/pull/308)** | `gpu: reuse closed command lists' wide refresh summaries` | Reduces redundant work |
| **[#279](https://github.com/lobomfz/VIctory-xmem/pull/279)** | `pool: 250ms quarantine for STAGING pieces` | Memory stability |

### 🟢 Medium - Quality of Life

| PR | Title | Impact |
|----|-------|--------|
| **[#337](https://github.com/lobomfz/VIctory-xmem/pull/337)** | `run: support systems without systemd user manager` | Portability |
| **[#296](https://github.com/lobomfz/VIctory-xmem/pull/296)** | `run.sh: udev netlink hotplug for controllers` | Controller support |
| **[#210](https://github.com/lobomfz/VIctory-xmem/pull/210)** | `run.sh: AUTO_UPDATE before every run` | Convenience |
| **[#207](https://github.com/lobomfz/VIctory-xmem/pull/207)** | `run.sh: Wayland/HDR environment and keep-awake` | Wayland/HDR support |

---

## 3. Local Config Improvements Applied (from Log Analysis)

### Applied to `run.conf.default` ✅

| Setting | Value | Reason |
|---------|-------|--------|
| `VICTORY_PAGE_ADAPTIVE` | `1` | Enable adaptive paging budget (from upstream) |
| `VICTORY_PAGE_YIELD_PCT` | `75` | Early cold page yield at 75% VRAM (PR #356) |
| `VICTORY_PAGES_SEEN` | `1` | Page memory only shown, never read hot |
| `VICTORY_CARD_PULL` | `0` | **Force CPU reads** - logs showed "card's copies no faster than processor" (106 vs 389 MB/s) |
| `VICTORY_CARD_PULL_BATCH` | `1` | Keep batched reads enabled |
| `CONSOLE` | `series-x` | Enable FSR 4 at 2560x1440 |

### Recommended Additional Settings (for `run.conf`)

```bash
# Late fence submission - reduces CPU wait
VICTORY_LATE_FENCE=1

# Keep host command allocators - reduces allocation overhead
VICTORY_KEEP_HOST_BUFFERS=1

# Faster texture/buffer lookup via record places/ranges
VICTORY_RECORD_PLACES=1
VICTORY_RECORD_RANGES=1

# Ray tracing look-ahead (experimental)
VICTORY_BVH_LOOKAHEAD=1

# Frame generation (if hardware supports)
# VICTORY_FIDELITYFX_FRAMEGEN=1
```

---

## 4. Log Analysis Findings (from recent runs)

### Key Issues Identified

1. **"Pipeline creation method not implemented"** (slots 0x218, 0x1c8)
   - Title requests pipelines we don't have
   - Falls back to slower paths
   - **Action**: Monitor, may need shader/pipeline updates

2. **"Shaders touched pages that had no copy"** (frames 1712+)
   - Pages evicted before shaders need them
   - **Fix**: `VICTORY_PAGE_ADAPTIVE=1`, `VICTORY_PAGE_YIELD_PCT=75`, `VICTORY_PAGES_SEEN=1`

3. **"Card's copies no faster than processor"** (106 vs 389 MB/s)
   - GPU readback slower than CPU on this hardware
   - **Fix**: `VICTORY_CARD_PULL=0` (force CPU reads)

4. **FSR 4 requires Series X profile**
   - Log: "VICTORY_FSR_4K is off: FSR 4 needs the Series X profile"
   - **Fix**: `CONSOLE=series-x` (already set)

5. **Unified memory ranges growing** (18 → 40,541 ranges)
   - Normal behavior, but indicates active paging

---

## 5. Local Implementation Opportunities (DONE — all present in tree as of 2026-12-04)

### A. Implement `VICTORY_SWEEP_SETTLE` (from PR #354)
**File**: `crates/victory-gpu/src/host.rs`
**Function**: `sweep()`
**Change**: Run sweep behind in-flight submissions instead of blocking drain

```rust
// Current: sweep() runs every ~1s and blocks
// New: Add VICTORY_SWEEP_SETTLE env var, run sweep after flights settle
```

### B. Spread Sweep Texture Look (from PR #355)
**File**: `crates/victory-gpu/src/host.rs` and `crates/victory-gpu/src/resource.rs`
**Change**: Spread texture cleanup over multiple frames, move placed textures outside table lock

### C. Frame Budget Adaptation (from PR #313)
**File**: `crates/victory-gpu/src/draw.rs`
**Change**: Dynamically adjust frame budget based on streaming load

### D. Command List Refresh Summary Reuse (from PR #308)
**File**: `crates/victory-gpu/src/queue.rs` / `list.rs`
**Change**: Cache and reuse wide refresh summaries from closed command lists

### E. 250ms STAGING Quarantine (from PR #279)
**File**: `crates/victory-gpu/src/pool.rs`
**Change**: Add quarantine period before reclaiming STAGING memory

---

## 6. Benchmark Plan

Run `./tools/bench-comprehensive.sh` to test:

| Config | Purpose |
|--------|---------|
| `baseline` | Current defaults (no adaptive, GPU pull) |
| `adaptive-paging` | Test adaptive paging alone |
| `adaptive-yield-75` | Test yield at 75% VRAM |
| `adaptive-yield-seen` | Test yield + seen pages |
| `cpu-readback` | Test CPU readback (from log analysis) |
| `full-optimized` | All perf settings combined |
| `full-optimized-rt` | Full + hardware RT |
| `ultra-preset` | Quality preset with optimizations |
| `low-latency` | High refresh rate tuned |
| `memory-constrained` | 16GB system tuned |

### Key Metrics to Compare
- Average FPS / 1% low FPS
- Frame time consistency
- GPU busy %
- VRAM / RAM usage
- "Pages touched with no copy" warnings
- Pipeline creation warnings

---

## 7. Next Steps

### Immediate (This Session)
1. ✅ Merge upstream/main
2. ✅ Apply config improvements to `run.conf.default`
3. ✅ Create comprehensive benchmark script
4. ⏳ Run benchmark to validate improvements

### Short Term (Next Session)
1. Run `./tools/bench-comprehensive.sh` (requires game running)
2. Analyze results, pick best config
3. Implement `VICTORY_SWEEP_SETTLE` locally (PR #354)
3. Implement sweep texture look spreading (PR #355)

### Medium Term
1. Review and potentially implement PR #303 (page access ranking)
2. Evaluate hardware RT PRs (#342) for fidelity
3. Monitor upstream for merged PRs, rebase periodically

### Long Term
1. Contribute local improvements back upstream
2. Set up automated benchmarking CI
3. Document optimal settings per hardware tier

---

## 8. Quick Reference: Key Environment Variables

```bash
# Residency / Paging
VICTORY_PAGE_ADAPTIVE=1           # Adaptive budget (upstream)
VICTORY_PAGE_YIELD_PCT=75         # Early yield at 75% VRAM (PR #356)
VICTORY_PAGES_SEEN=1              # Page shown-only memory
VICTORY_PAGE_PASS_MS=400          # Paging interval
VICTORY_PAGE_MOVE_MB=32           # Budget per pass

# Memory Readback
VICTORY_CARD_PULL=0               # CPU reads (faster on this HW)
VICTORY_CARD_PULL_BATCH=1         # Batched reads

# Host/GPU Optimization
VICTORY_LATE_FENCE=1              # Async fence submission
VICTORY_KEEP_HOST_BUFFERS=1       # Reuse command allocators
VICTORY_SWEEP_SETTLE=1            # Sweep behind flights (PR #354, not yet implemented)

# Shader Optimization
VICTORY_RECORD_PLACES=1           # Faster texture lookup
VICTORY_RECORD_RANGES=1           # Faster buffer lookup
VICTORY_UNIFORM_GUEST_LOADS=1     # Uniform address proof
VICTORY_CLUSTER_GUEST_LOADS=1     # Load clustering
VICTORY_HEAP_SPAN_INDEX=1         # Buffer bounds index

# Ray Tracing
VICTORY_BVH_BUILDER=1             # Software RT
VICTORY_BVH_HARDWARE=1            # Hardware RT test
VICTORY_BVH_LOOKAHEAD=1           # Fault look-ahead
VICTORY_HW_RT=1                   # Full HW RT (PR #262)
VICTORY_HW_RT_DEMOTE=1            # Demote structures (PR #323)
VICTORY_HW_RT_PACK=1              # Pack sparse blocks (PR #328)
VICTORY_HW_RT_LEAN_BUILDER=1      # Lean builder (PR #274)

# Quality
CONSOLE=series-x                  # Enable FSR 4
VICTORY_FSR_4K=quality            # FSR 4 quality mode
VICTORY_HDR=1                     # HDR10 output
VICTORY_PRESET=ultra              # Quality preset
```

---

## 9. Files Modified This Session

| File | Changes |
|------|---------|
| `run.conf.default` | Added `VICTORY_PAGE_ADAPTIVE=1`, `VICTORY_PAGE_YIELD_PCT=75`, `VICTORY_PAGES_SEEN=1`, `VICTORY_CARD_PULL=0` |
| `tools/bench-comprehensive.sh` | New comprehensive benchmark script |
| `UPSTREAM_PRS_AND_IMPROVEMENTS.md` | This document |

---

*End of document*