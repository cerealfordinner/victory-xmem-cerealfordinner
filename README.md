# VIctory xmem

[VIctory](https://github.com/Marvisak/VIctory) on Linux with an AMD card.
A patched RADV maps the title's memory straight into the GPU, the way the
console shares it, so nothing is copied back and forth every frame.

No game files in here. Bring your own dump.

## Status (2026-12-02)

About 44 fps at 1080p (Series X profile, ray tracing off) on the one machine
tested: Ryzen 9 5950X, 32 GB, RX 9070 XT, Arch, Wine 11.22.

Merged upstream performance PRs: `VICTORY_LATE_FENCE`, `VICTORY_PAGES=wc`, `VICTORY_UM_CARD_MB`,
`VICTORY_PAGE_YIELD_PCT`, auto `VICTORY_CARD_PULL`, BrLock VIEWS, shader pure-load CSE,
plus 13 RAGE 9 LOD switches (shadow, volumetric, foliage, world distance).

## Run

```sh
./setup.sh
# The first run asks for your game folder and writes run.conf (or write GAME=/path/to/your/dump in it)
./run.sh shaders
./run.sh warm    # optional: pre-compile pipelines used in previous runs (resumes if interrupted)
./run.sh play
```

`setup.sh` fetches and builds Mesa, vkd3d-proton, a wineserver for your Wine,
the Windows SDK and VIctory itself. It names any tool it misses.
Saves, caches and logs stay in `local/`.

`./run.sh warm` pre-compiles all pipelines the game has used before (from
`early-pipelines.txt`) in parallel background processes, storing them in
`local/pipelines/` (~6 GiB). It resumes if interrupted. The first `play`
does the same if the cache is empty; with `VICTORY_WARM=0` the game opens
at once and pipelines are compiled on first draw (stutter at first, less each run).

Settings go after the mode, or in `run.conf`:

### Output & Display

| Setting | Effect |
|---------|--------|
| `CONSOLE=series-s` | Series S profile |
| `VICTORY_OUTPUT=2560x1440` | Output size: 1280x720, 1664x936, 1920x1080, 2560x1440, 3840x2160. Default 2560x1440; with FSR 4, 3840x2160 unless set |
| `VICTORY_FULLSCREEN=1` | Borderless full screen |
| `VICTORY_FULLSCREEN_RES=2560x1440` | Fullscreen size, if not the screen's |
| `VICTORY_PILLARBOX=1` | With `VICTORY_FULLSCREEN=1`, black bars on non-16:9 (ultrawide); uses more VRAM |
| `VICTORY_UI_PLANE=3840x2160` | Separate 4K HUD plane (drawn 1:1, composed over scene), including with host FSR |

### Ray Tracing

| Setting | Effect |
|---------|--------|
| `VICTORY_BVH_BUILDER=0` | Disable ray tracing |
| `VICTORY_BVH_HARDWARE=0` | Ray tracing without the card's own node test |

### Memory & Paging

| Setting | Effect |
|---------|--------|
| `VICTORY_PAGES=` | Paging mode: unset = all pools move; `wc` = only write-combined pools move; `0` = all pools stay in RAM or on card |
| `VICTORY_PAGE_PASS_MS`, `VICTORY_PAGE_MOVE_MB` | Paging interval & pass budget (default 400 ms / 32 MiB) |
| `VICTORY_PAGE_ADAPTIVE=1` | Adjust discretionary budget using migration time & present intervals |
| `VICTORY_UM_CARD_MB=<mb>` | VRAM budget for title memory on unified-memory cards (e.g. `8192` = 8 GiB). Default: auto from VRAM size |
| `VICTORY_PAGE_YIELD_PCT=<pct>` | Cold pages yield early above this VRAM % (50–95) when GTT has headroom. Unset/0 = off |
| `VICTORY_PAGES_SEEN=1` | Also promote pages only shown, never read hot (off: filled VRAM at 8 MB/s) |
| `VICTORY_CARD_PULL=` | `0` = CPU reads card memory directly; `1` = always use card copies; unset = auto (copies only where CPU reads < 1000 MB/s; log shows speed) |
| `VICTORY_LATE_FENCE=1` | Opt-in: waiting queue submits behind in-flight fence signal without stalling sender |
| `VICTORY_POOL_MOVE=1` | Drain occupied texture blocks under VRAM pressure |
| `KEEP_FREE=4096` | MiB of RAM reserved for system (default 8192); game gets available minus this |

### Upscaling & Frame Generation

| Setting | Effect |
|---------|--------|
| `VICTORY_FSR_4K=performance` | FSR 4 (nativeaa, quality, balanced, performance) to `VICTORY_OUTPUT`, 4K unless set; after `./setup.sh fsr4` |
| `VICTORY_FSR_4K=nativeaa` | FSR 4 anti-aliasing at full render resolution (no upscaling); e.g. `VICTORY_OUTPUT=2560x1440` keeps both render and output at 1440p |
| `VICTORY_FSR_HOST=1` | FSR 4 for title's own upscaling at its sizes (Series S: 720p→1080p); after `./setup.sh fsr4` |
| `VICTORY_FIDELITYFX_FRAMEGEN=1` | AMD frame gen (FSR 3.1) on top of FSR 4K; own UI plane stays sharp |
| `LSFGVK_PROFILE=<profile>` | [lsfg-vk](https://lsfg-vk.dev) 2.x frame gen with that `conf.toml` profile (`LSFG_PROCESS` for 1.0) |

### LOD & Culling (Performance)

| Setting | Effect |
|---------|--------|
| `VICTORY_LOD_SCALE=0.35` | Detailed model distance: 1.0 = 1000 m, 0.1 = 145 m. Range 0.05–1.0 |
| `VICTORY_SMALL_CULL=2.5` | Small objects cull sooner (title's 1.0; range 0.25–16) |
| `VICTORY_VEHICLE_LOD_BIAS=0.5` | Simpler distant vehicles (title's 0.0; range -2 to 4) |

### Visual Quality (RAGE 9 Switches)

| Setting | Effect |
|---------|--------|
| `VICTORY_SHADOW_EXTRAS=0` | Disable alpha-tinted & particle shadows |
| `VICTORY_LOW_VOLUMETRIC=1` | Force volumetric/reflection map to 128 px / 7 mips (saves VRAM) |
| `VICTORY_VOLUMETRIC_QUALITY=0..3` | Volumetrics raymarch & lighting: 0=low, 1=med, 2=high, 3=ultra |
| `VICTORY_TREE_TESS=0` | Disable tree tessellation |
| `VICTORY_TREE_QUALITY=0..3` | Tree quality (primary + secondary): 0=low, 1=med, 2=high, 3=ultra |
| `VICTORY_FOLIAGE_TIER=0` | Foliage distance tier 0 (closest pop-in) |
| `VICTORY_TESS_LOW=1` | Force tessellation & deepsurface quality to low |
| `VICTORY_ITER_TIER=0` | Subsystem iteration-count tier 0 |
| `VICTORY_WORLD_DIST_SCALE=<float>` | World LOD distance scale (0.05–1.0; squared multiplier on LOD0/1/2) |

### Ambient Lighting (Local Fork)

| Setting | Effect |
|---------|--------|
| `VICTORY_AMBIENT_ALPHA=1` | Dust/particles indoors: light volume held to this multiple of surrounding light (0 = title's own) |

### Miscellaneous

| Setting | Effect |
|---------|--------|
| `VICTORY_SKIP_BINK=1` | Skip one-shot movies (logos, intro); `all` = skip looping menu backgrounds too |
| `VICTORY_WARM=0` | Open game without preparing pipelines first (made at first use) |
| `VICTORY_PLACED_COPIED=1` | Share GPU-written mips with compatible placed views (off by default) |
| `VICTORY_KEEP_GPU_WRITTEN=1` | Preserve GPU-written mips through deferred uploads (enabled by `VICTORY_PLACED_COPIED=1`) |
| `VICTORY_PANEL=full` | Panel: `full` (all), `compact` (graph+summary), `fps` (rate only), `off`. `F3` hides, `Shift+F3` cycles; menu changes at once |
| `VICTORY_LOG=warn` | Log level: `info` (default), `warn`, `error`, `off`; filters like `victory_gpu=warn,info`; `VERBOSE=1` restores Wine/vkd3d/DXVK logs |
| `VICTORY_MENU=1` | In-game settings menu on `F1` (off by default); edits this table, saves to `local/menu.conf` |
| `MUTE=1` | No sound |
| `VICTORY_PRESENT_TIMING=1` | Log Present time, render presents, SDK frames, DXGI timestamps |
| `VICTORY_NATIVE_GRAPHICS=1` | Native 0x1c8 pipelines cache variants by bound target formats, depth, samples, topology |
| `VICTORY_SHADER_OPT=63` | Shader opt passes: 63 = default, 191 = +experimental (cache key includes this) |
| `VICTORY_PRESENT_TIMING=1` | Log Present time, render presents, SDK frames, DXGI timestamps |
| `VICTORY_NATIVE_GRAPHICS=1` | Native 0x1c8 pipelines cache variants by bound target formats, depth, samples, topology |
| `VICTORY_SHADER_OPT=63` | Shader opt passes: 63 = default, 191 = +experimental (cache key includes this) |

The residency log includes the last pass duration and pages demoted after a CPU
access within 2 s of promotion. Use `VICTORY_RT_STAMPS=1` (diagnostics build)
to compare GPU dispatch timings. BVH page samples locate shader accesses and
report residency at readback. Compare runs with fixed paging settings.

Present timing (`VICTORY_PRESENT_TIMING=1`) reports render-thread Present calls,
SDK-generated frames, and DXGI timestamps. At 60 Hz with 1 generated frame per
rendered frame, target render interval ≈ 33.3 ms.

### Compare an Xbox frame with a Victory recording

The diagnostics build can compare the images in a completed `VICTORY_RECORD`
capture with SDR PNGs from the console. Match the game build, scene, camera,
output dimensions, SDR color space and frame order before comparing. For one
present, pass one opaque 8-bit RGB PNG. For a sequence captured with
`VICTORY_RECORD_FRAMES=N`, pass a directory containing `frame-1.png` through
`frame-N.png`, one Xbox reference per recorded present.

```sh
victory replay compare-xbox capture-1 xbox-frames --out comparison
```

Open `comparison/index.html` to see the Xbox reference, recorded Victory
image and difference mask for each present. By default any RGB difference
counts. `--threshold 3` highlights a pixel when any channel differs by more
than three 8-bit values. The report directory must be new.

The replay traces up to six regional peak differences per frame. Click an
image for coordinates, or select exact output pixels on a new run with
`--pixel 640,360 --pixel 900,500`. The table shows the last observed change
at each probe. The command log records list and command indices, pipeline
names where available, and raw texel values before and after each change.
These probes observe the presented texture. A final copy can lead back to an
intermediate texture through the ordinary `replay --pixel` tool. Writes of
identical values have no observable change. Each traced present reports
whether its replay reproduced the recorded RGB image. Image comparison also
works when GPU replay is unavailable. The comparison uses the capture and
reference PNGs independently of a game installation.

## Patches

`patches/` holds what changes in Mesa, vkd3d-proton and Wine
(`<name>.<submodule>.patch`: in a submodule of it). Edit under
`deps/<name>`, rebuild with `./setup.sh <name>`, save with
`tools/patch.sh <name>`.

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
cxy0072019-sketch and [gassy](https://codeberg.org/erry/coasting/src/branch/sex) for being a larper

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
