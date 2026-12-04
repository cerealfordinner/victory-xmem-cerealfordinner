# VIctory xmem

[VIctory](https://github.com/Marvisak/VIctory) on Linux with an AMD card.
A patched RADV maps the title's memory straight into the GPU, the way the
console shares it, so nothing is copied back and forth every frame.

This repository contains source code only. Use only a lawfully obtained copy of
the game; the project does not help obtain it and does not support unlawfully
obtained copies.

**Status:** VIctory xmem is maintained. A rewrite is being developed in a
separate private repository.

## Quick start

```sh
./setup.sh
./run.sh shaders
./run.sh play
```

- The first run asks for your game folder and writes `run.conf`. You can instead
  set `GAME=/path/to/your/dump` in it.
- The first `play` opens the game once to learn its pipelines: it presses
  Enter by itself, closes, prepares them all and opens again. Leave it alone
  until then: several minutes and roughly 8 GiB of cache (empirical). If
  interrupted, run `play` again to resume.
- With `VICTORY_WARM=0`, the game opens at once and builds pipelines at first
  use: missing geometry and stutter at first, improving as the cache fills.

## Requirements

Linux and an AMD GPU. `setup.sh` names missing tools and Mesas dependencies.
The full tool and `pkg-config` lists are in [docs/BUILD.md](docs/BUILD.md).

`wine` is required when Proton is not used. Proton is auto-detected unless
`USE_SYSTEM_WINE=1`; `PROTON=` overrides the detection.

Settings go after the mode, or in `run.conf`:

| Setting | Effect |
|---------|--------|
| `CONSOLE=series-s` | Series S profile |
| `VICTORY_OUTPUT=2560x1440` | Output size: 1280x720, 1664x936, 1920x1080, 2560x1440 or 3840x2160. 2560x1440 by default; with FSR 4, 3840x2160 unless set |
| `VICTORY_FULLSCREEN=1` | Borderless full screen |
| `VICTORY_FULLSCREEN_RES=2560x1440` | Its size, if not the screen's |
| `VICTORY_BVH_BUILDER=0` | No ray tracing |
| `VICTORY_BVH_HARDWARE=0` | Ray tracing without the card's own node test |
| `VICTORY_PAGES=0` | Title memory stays where it starts, RAM or card |
| `VICTORY_PAGE_PASS_MS`, `VICTORY_PAGE_MOVE_MB` | Paging interval and pass budget, default 400 ms and 32 MiB |
| `VICTORY_PAGE_ADAPTIVE=1` | Adjust the discretionary page budget using migration time and render-thread present intervals |
| `VICTORY_PAGE_SAMPLE=1`, `VICTORY_LOOP_PROBE=<shader hash prefix>` | Sample pages visited by a selected BVH traversal shader in a diagnostics build |
| `VICTORY_POOL_MOVE=1` | Drain occupied texture blocks under VRAM pressure |
| `VICTORY_CARD_PULL=0` | The CPU reads title memory on the card itself (about 100 MB/s) instead of by the card's copies |
| `VICTORY_PAGES_SEEN=1` | Also move to the card title pages it was only shown, never read hot (off: they filled VRAM at 8 MB/s) |
| `KEEP_FREE=4096` | MiB of RAM left to the rest of the system (default 8192); the game gets what is available less this, and stutters under 12 GiB |
| `VICTORY_FSR_4K=performance` | FSR 4 (quality, balanced or performance) to `VICTORY_OUTPUT`, 4K unless set, after `./setup.sh fsr4` |
| `VICTORY_FIDELITYFX_FRAMEGEN=1` | AMD frame generation (FSR 3.1) on top of `VICTORY_FSR_4K`. An interface the title presents on a plane of its own stays sharp; otherwise it is interpolated with the scene |
| `VICTORY_UI_PLANE=3840x2160` | Separate 4K HUD plane, including with host FSR |
| `VICTORY_FSR_HOST=1` | FSR 4 for the title's own upscaling at its own sizes, any profile (Series S: 720p to 1080p), after `./setup.sh fsr4` |
| `VICTORY_PRESENT_TIMING=1` | Log time spent in Present, successful render presents, SDK-generated frames and DXGI display timestamps where available |
| `VICTORY_SKIP_BINK=1` | Skip the title's movies that play once (logos, intro); `all` skips the looping menu backgrounds too (they stay dark). Off by default |
| `VICTORY_WARM=0` | Open the game without preparing pipelines first; they are made at first use |
| `VICTORY_PLACED_COPIED=1` | Share GPU-written mips with compatible placed views, including views made after a copy. Off by default |
| `VICTORY_KEEP_GPU_WRITTEN=1` | Preserve individual GPU-written mips through deferred title uploads. Enabled by `VICTORY_PLACED_COPIED=1` unless explicitly set to `0` |
| `VICTORY_READ_MAP=` | Empty disables the DirectStorage read-ahead map (default `~/.cache/victory/read-map.txt` in `run.sh`) |
| `VICTORY_PREFETCH_MB=40960` | MiB cap per session for background read-ahead prefetching into the OS page cache |
| `MUTE=1` | No sound |

## Build and update

`setup.sh` fetches and builds Mesa, vkd3d-proton, a patched Wine server (unless
Proton is used), the Windows SDK and VIctory itself. `./setup.sh fsr4` is the
optional FSR 4 step. `build.sh` builds the Windows target; `update.sh` merges
the latest `origin/main` and rebuilds. Before merging, it backs up the title's
saves and settings to `saves-backup/` in this checkout, keeping the newest 10
per data directory.

See [docs/BUILD.md](docs/BUILD.md) for versions, required packages and the
single-step rebuild commands.

## Running

| Command | Effect |
|---|---|
| `./run.sh shaders` | Translates every shader in `shaders.rpf` into the shader cache |
| `./run.sh warm` | Prepares pipelines |
| `./run.sh play` | Runs the game, preparing pipelines first unless `VICTORY_WARM=0` |

The launcher warns when GPU-accessible memory (GTT) is below 10240 MiB.
`KEEP_FREE` leaves 8192 MiB of RAM to the system by default, or 2048 MiB on
hosts with 18 GiB or less. Below 12288 MiB available for the game, it may swap
and stutter. A `systemd-inhibit sleep:idle` lock is held while the game runs.

### 16 GB of RAM

The title allocates a fixed amount of memory at start: about 12 GB on Series X
and 7.8 GB on Series S, the same on every preset. Here it is pinned RAM unless
it is paged to the card, so presets lower detail and card memory but not this.
It fits in 16 GB, but tightly:

- Raise the GPU's memory limit: `amdgpu.gttsize=11264 ttm.pages_limit=3145728`
  on the kernel command line (the launcher warns below 10240 MiB).
- Close what you can. Browsers and launchers come out of the same RAM.
- **Series S is the more stable choice**: it fits with room to spare. It uses
  the title's own upscaler and 1920x1080 output by default. Larger outputs stop
  it while it starts, and render scales above 2/3 once gameplay starts.
- **Series X needs `VICTORY_TILE_HEAP_MB=3977`.** Its streaming heap is
  6236 MiB against Series S's 3977 MiB, and the title fills it once the world
  loads. With Series S's size Series X fits, but it is still tighter and slower
  than Series S, and it may stream more than the smaller heap holds. It is the
  only profile with FSR 4 output and frame generation.
- Frame generation and ray tracing add to memory use: turn them off first when
  it is too tight.

## Configuration

Put settings in `run.conf`, or after the mode:

```sh
./run.sh play VICTORY_PRESET=medium
```

> **`VICTORY_*` variables set before `./run.sh` are cleared.** Put them after the
> mode instead.

Precedence, from lowest to highest:

1. Preset files
2. `run.conf`
3. `NAME=value` arguments after the mode

`F1` opens the in-game menu. It is on by default; `VICTORY_MENU=0` disables it.
In it, `F10` saves and restarts the game.
The menu edits `run.conf` directly, keeps comments and unknown lines, and saves
at once. Changes apply at the next start, except `VICTORY_PANEL`, which applies
immediately. Choosing a preset writes its name and clears explicit overrides
for the settings it owns; preset values are not copied into the file. An
existing `local/menu.conf` is migrated once, with a backup at
`local/run.conf.before-menu`.

> Settings without an explicit choices list only cycle `0|1` in the menu,
> including numeric ones. Edit `run.conf` for other values.

### Common settings

| Setting | Default | Effect |
|---|---|---|
| `CONSOLE` | `series-x` | `series-x` or `series-s` |
| `VICTORY_PRESET` | unset | `potato`, `low`, `medium`, `high`, `ultra` |
| `VICTORY_OUTPUT` | `2560x1440` | Output size; with FSR 4, 3840x2160 unless set; Series S: 1920x1080 unless set, and no larger ([#66](https://github.com/lobomfz/VIctory-xmem/issues/66)) |
| `VICTORY_FULLSCREEN` | unset | `1`: borderless fullscreen |
| `VICTORY_FRAME_INTERVAL_MS` | unset | 16.667 is 60 fps, 33.333 is 30 fps, 0 is no wait |
| `VICTORY_FSR_4K` | unset | FSR 4 (or FSR 3.1 fallback on RDNA 2/3) to the output size; requires `CONSOLE=series-x` and `./setup.sh fsr4` |
| `VICTORY_FIDELITYFX_FRAMEGEN` | unset | AMD frame generation over FSR 4 (or FSR 3.1 fallback on RDNA 2/3); `4`: experimental ML frame generation (FSR FG 4.x from the driver, direct path only; RDNA 4, run `./setup.sh win11` once for a Windows 11 prefix; without it, falls back to the built-in 3.x generator on the direct path, never the proxy) |
| `VICTORY_BVH_BUILDER` | `1` | `0`: no ray tracing |
| `VICTORY_CARD_PULL` | unset | `0`: CPU reads GPU memory; `1`: GPU copies; unset auto |
| `VICTORY_PANEL` | `full` | `full`, `compact`, `fps`, `off`; `F3` hides, `Shift+F3` steps |
| `VICTORY_LOG` | `info` | `info`, `warn`, `error`, `off` |
| `VICTORY_KBM_PC` | unset | `1`: PC-style keyboard and mouse |
| `VICTORY_DUALSENSE` | unset | `1`: DualSense light bar, triggers and haptics |
| `VICTORY_DUALSHOCK` | unset | `1`: DualShock 4 light bar only |
| `VICTORY_WARM` | unset | `0`: no pipeline preparation |
| `KEEP_FREE` | `8192` | MiB of RAM left to the system; 2048 on hosts with 18 GiB or less |

The full reference, including ranges, defaults and diagnostics-only switches, is
in [docs/SETTINGS.md](docs/SETTINGS.md). `run.conf.default` is the source for
the menu: its sections, names and descriptions.

## Presets

Preset files are in `presets/`. Select one with `VICTORY_PRESET` or in the `F1`
menu. Individual settings override it. Presets do not set the output resolution.

| Preset | Intended hardware | Ray tracing | FSR 4 |
|---|---|---|---|
| `potato` | 8 GB cards, slow CPUs | off | performance |
| `low` | 8-12 GB cards | off | performance |
| `medium` | 12-16 GB cards | off | balanced |
| `high` | 16 GB cards | off | quality |
| `ultra` | 16 GB+ cards | on | quality |

Every preset sets `VICTORY_FSR_4K`, which requires `CONSOLE=series-x` and
`./setup.sh fsr4`. Exact values are in the preset files.

Measured on a 16 GB AMD GPU, 8-core AMD CPU, 32 GB RAM at 1080p, runs of 3-5
minutes (empirical):

| Preset | Avg FPS | Median | Min 5 s |
|---|---:|---:|---:|
| potato | 45.0 | 45.0 | 15.7 |
| low | 39.5 | 40.9 | 23.2 |
| medium | 35.8 | 36.1 | 14.9 |
| high | 34.8 | 34.8 | 21.2 |
| ultra | 28.5 | 27.4 | 15.8 |

The route and sample count varied. "Min 5 s" is the worst 5-second window, not a
per-frame 1% low.

## Hardware ray tracing

With an AMD card that supports hardware ray queries (RDNA 3+, tested on RDNA 4),
set `VICTORY_HW_RT=1` to lift the title's translated ray-tracing loops into DXIL
`RayQuery` programs traced on the card's own RT accelerators, instead of walking
console structures in a shader loop.

Hardware ray tracing is off by default (`VICTORY_HW_RT=0`). The switch and its
knobs:

| Setting | Effect |
|---|---|
| `VICTORY_HW_RT` | `1`: trace with hardware ray queries (off by default) |
| `VICTORY_HW_RT_REUSE` | `1`: drop host structures of console structures the title wrote over |
| `VICTORY_HW_RT_PACK` | `1`: empty sparse blocks of long-lived structures and give them back |
| `VICTORY_HW_RT_DEMOTE` | `1`: rebuild idle updatable structures as compact ones |

The title's structure builder keeps running (a tap, not a replacement): its build,
refit and copy calls are passed on, and the same triangles and instances go into
host bottom- and top-level structures that the lifted programs trace. Diagnostics
via `VICTORY_RT_STAMPS=rt` stamp only the ray-tracing dispatches and the host
builds.

The ported host-side ray-query machinery comes from
[VIctory-NVIDIA PR #3706](https://github.com/trustno1-coder/VIctory-NVIDIA/pull/3706)
(GPL-3.0), as ported to RADV by
[MJ26gaming/victory-rdna4-linux-rt-MJ26](https://github.com/MJ26gaming/victory-rdna4-linux-rt-MJ26);
the lifter's exactness rules come from
[dakisback2/VIctory-Nvidia-Linux](https://github.com/dakisback2/VIctory-Nvidia-Linux)
and
[Leslie-d-a/VIctory-NVIDIA-HWRT](https://github.com/Leslie-d-a/VIctory-NVIDIA-HWRT).

This repository brings that work in through:

- [upstream PR #374](https://github.com/lobomfz/VIctory-xmem/pull/374) — host
  structures for hardware ray tracing and the structure-walk lifter, merged on
  the `try/hwrt-374` branch
- [upstream PR #397](https://github.com/lobomfz/VIctory-xmem/pull/397) and
  [upstream PR #398](https://github.com/lobomfz/VIctory-xmem/pull/398) —
  follow-up merges onto main

Also see [#33](https://github.com/lobomfz/VIctory-xmem/issues/33) for the
canonical 64-bit VA / lazy BVH64 mapping fix, and
[#61](https://github.com/lobomfz/VIctory-xmem/issues/61) for ambient ray tracing
staying opt-in (`VICTORY_AMBIENT_RT`).

## Controls

A controller works, as does the keyboard while the window has focus.

| Keys | Controller |
|---|---|
| W/A/S/D, I/J/K/L | Left stick, right stick |
| Arrows | D-pad |
| Enter, Backspace, X, Y | A, B, X, Y |
| Q/E, Z/C | Shoulders, triggers |
| F/H | Stick clicks |
| Esc, Tab | Menu, View |

`VICTORY_KBM_PC=1` adds a PC-style keyboard and mouse layout. The full layout,
mouse-lock keys, DualSense/DualShock details and controller settings are in
[docs/CONTROLS.md](docs/CONTROLS.md).

## Benchmark

```sh
./run.sh play VICTORY_BENCH=rt
./run.sh play VICTORY_BENCH=nort
```

`rt` runs with ray tracing on, `nort` with it off. `VICTORY_BENCH_MINUTES` sets
the length: 1 to 240, default 5. The run uses Series X, FSR 4 Quality to
3840x2160, no frame generation, intro skipped and the full panel.
The `F1` menu's benchmark rows start the same run.

Enter (and the first controller's A) is pressed once a second from 5 to 65
seconds. The game closes after the requested time. For runs of 2 minutes or
more, stats leave out the first 60 seconds.

`screenshot.png`, `bench_stats.txt` and `bench_results.txt` are saved under
`local/benchmark/<date>-rt|nort/`. Reported figures are average, slowest and
quickest whole second, 1% low, peak video memory and working set; no frame-time
log is made. The game restarts with your settings; a crash also writes results
and restarts. Uploading to the [PortWatch](https://portwatch-vi.xyz/lab/#report)
form is manual.

## Diagnostics and development

Build the diagnostics profile with `PROFILE=diag ./build.sh`. Page sampling, RT
timestamps, capture/replay, shader optimization switches and the Xbox frame
comparison are documented in
[docs/DIAGNOSTICS.md](docs/DIAGNOSTICS.md).

`tools/session-fps.sh [log] [min-draws]` summarizes in-world `stats: frame`
samples.

## Troubleshooting: Wine crashes and freezes

A crash in `ntdll.dll` (`RtlWakeAddressSingle`, a read near null) or a random
freeze, minutes or hours in, points to a known Wine wait-on-address race. It is
fixed by Wine commit `81e52628b` (2026-10-14). `tools/wake-race.sh` tests
whether your Wine or Proton has the fix.

## Patches

Changes to Mesa, vkd3d-proton and Wine are in `patches/`. Edit under
`deps/<name>`, rebuild with `./setup.sh <name>`, and save with
`tools/patch.sh <name>`.

## Repacks and third-party distributions

This project does not collaborate with, endorse or support repacks that include
proprietary code, assets, keys or cracks. Such a package is not this project,
and problems it causes are out of scope. Do not ask for, link to or distribute
them.

If you share a build, share this repository's source only and let each user
supply their own copy. Do not put proprietary files in a release archive.

## Credits

[VIctory](https://github.com/Marvisak/VIctory) by Marvisak and contributors,
through [avatarmanz](https://github.com/avatarmanz/VIctory-7900XTX),
[fxceless](https://github.com/fxceless/victory-fork),
[DexNom](https://github.com/DexNom/VIctory),
[Belobug](https://github.com/Belobug/VIctory-Belobug-AMD),
[FQY55kai](https://github.com/FQY55kai/ZJOU-VICTORY),
[myokex](https://github.com/myokex/victory-amd),
[triippywhale](https://github.com/triippywhale/VIctory-7900XTX),
[trustno1-coder](https://github.com/trustno1-coder/VIctory-NVIDIA),
[PastiiJay](https://github.com/PastiiJay/klbf-lab), Geckomacabre,
cxy0072019-sketch and [gassy](https://codeberg.org/erry/coasting/src/branch/sex).

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
