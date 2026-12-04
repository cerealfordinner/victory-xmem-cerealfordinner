# Porting VICTORY_MEMORY_UINT4 (and its VICTORY_MEMORY_PEEL base)

Status: not landed. This is a ready-to-execute spec for a session with the
RDNA hardware in the loop (fps A/B + visual diff). UINT4 is the sibling fork's
software-RT win (briefing's "+3.4 fps with RT"); it is off by default and only
affects the software walkers, not HW RT.

## Source (sibling fork `MJ26gaming/victory-rdna4-linux-rt-MJ26`)

Chain, in order (each builds on the previous):

1. `1054053c0` — `VICTORY_MEMORY_PEEL`: one uniform view per distinct copy in
   the wave for walkers' loads (experiment, off). Files: `shader_cache.rs` (+2),
   `emit/lower.rs` (+83), `emit/mod.rs` (+16).
2. `fe1a11bf8` — `VICTORY_MEMORY_UINT4`: peeled 16-byte loads on 16 read a
   structured view of 16-byte elements (opt-in, with PEEL). Files:
   `descriptor/host.rs` (+31), `memory.rs` (+14/-1), `shader_cache.rs` (+2),
   `emit/lower.rs` (+64/-3), `emit/mod.rs` (+16).
3. `067c27d80` — `VICTORY_MEMORY_UINT4=2`: the wave tests lane alignment once
   before the peel loop. Files: `memory.rs` (+2/-2), `emit/lower.rs` (+30/-6),
   `emit/mod.rs` (+10/-3).
4. `00e28d8fa` — a heap's run of copy views is found by the heap's number, not
   its address. Files: `memory.rs` (+5/-2).

Fetch a hunk with:
`gh api repos/MJ26gaming/victory-rdna4-linux-rt-MJ26/commits/<sha> --jq '.files[].patch'`

## Why it is not a drop-in

PEEL/UINT4 are written against a memory-view refactor our tree does not have.
The sibling's `emit/lower.rs` splits the read path into:

- `memory_page(lo, hi)` — the 64 KiB page number (lower.rs:3500 sibling).
- `memory_entry(page, guard, store)` — directory look, returns
  `(slot, start, there)` (sibling 3526).
- `memory_view(slot, start, lo)` — the raw view handle + byte (sibling 3591).
- `memory_words(h, byte, n)` — n dwords through one handle (sibling 3673).
- `memory_shares()` — whether the program reuses directory looks (sibling 3608).

Our tree has a single inlined `memory_view(lo, hi, guard, store, nonuniform,
notes)` (lower.rs:4863) and `memory()` = `memory_view(..., true, 1)` (4859).
Our `heap_handle` also has a different arity than the sibling's
(`heap_handle(c, slot, nonuniform, flags)` vs the sibling's 5-arg form).

## Steps

1. **Refactor `memory_view` into page/entry/view** in our `emit/lower.rs`,
   preserving our extras: the `nonuniform` flag, the `notes` repeat count, the
   `mark_pure(entry)` call, and the `loop_probe` / `fault_tag` bookkeeping.
   Keep `memory()` behaviour byte-identical so the default path is unchanged.
2. **Add `memory_words`, `memory_shares`, `memory_peel`, `memory_peels`,
   `memory_peel_words`** from `1054053c0`, adapting the `heap_handle` call to
   our arity. `memory_peel_words` uses wave ops (`waveActiveOp` opcode 119,
   `waveAnyTrue` 113) and sets `flags::WAVE_OPS` — both already present here.
3. **Hook PEEL** into the `global_load_*` path (lower.rs:5311) behind
   `self.memory_peels(n)`, exactly as the sibling hunk does.
4. **Add `memory_peel()` / `memory_uint4()`** to `emit/mod.rs` and the two
   names to the `shader_cache.rs` key list (so toggling rebuilds shaders).
5. **UINT4** (`fe1a11bf8` + `067c27d80`): add `MEMORY_STRUCTURED` and the
   structured UAV slots in `memory.rs` (a structured view of 16-byte elements
   just past each copy's raw view), `structured_uav_at` in
   `descriptor/host.rs`, and make the peeled 16-byte read pick the structured
   view when `memory_uint4()` is on and the byte is 16-aligned.
6. **`00e28d8fa`**: find a heap's copy-view run by heap number in `memory.rs`.

## Validation (hardware, per briefing §12/§15)

- `cargo check -p victory-shader -p victory-gpu --lib --target
  x86_64-pc-windows-gnu` after each step.
- Default path unchanged: `VICTORY_MEMORY_PEEL=0` must render identically.
- A/B on the software-RT path (`VICTORY_HW_RT=0`, `VICTORY_BVH_BUILDER=1`)
  with `VICTORY_MEMORY_PEEL=1` then `VICTORY_MEMORY_UINT4=1`/`=2`, 5+ runs
  each, alternating A/B.
- Visual diff vs baseline (FSR/FG off) on every RT change (§13).

## Risk

The refactor touches the default title-memory read path; a mistake breaks all
reads, not just the opt-in. Do not land without the visual diff and validation
layer run.