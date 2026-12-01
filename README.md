# VIctory xmem-lite

A lightweight fork of [lobomfz/VIctory-xmem](https://github.com/lobomfz/victory-xmem) optimized for 8 GB VRAM and 16 GB RAM Linux systems with AMD RDNA4 GPUs (tested on an RX 9060 XT 8 GB, Ryzen 5 5500, 16 GB RAM, CachyOS, and Proton-CachyOS with `ntsync`).

## Key Modifications in `victory-xmem-lite`

- **PC FSR 4.1 Series S Support (`apps/victory/src/run.rs`)**: Enables PC FSR 4.1 upscaling in Series S mode at `1920x1080` to resolve black 3D rendering issues when console shader fallbacks fail.
- **VRAM Allocation Cap (`crates/victory-gpu/src/um.rs`)**: Limits `card_memory` to `3072 MiB` to ensure smooth skin and decoration bakes while preserving ~4.4 GiB VRAM for open-world texture streaming.
- **Removed Process Memory Caps (`run.sh`)**: Deletes the `systemd-run` `MemoryMax` and `MemorySwapMax` limits to prevent premature OOM kills and swap stalling.
- **30 FPS & Lighting Preset (`run.conf.example`)**: Configures a Series S profile at `1920x1080` with `0.5` render scale, a locked 33.333 ms frame interval, high process priority, disabled ray tracing, and adjusted indirect lighting/crease shadows.

## Performance & Requirements

- **Status (2026-12-01)**: Delivers a playable ~23–30 fps experience over extended open-world sessions on 16 GB system RAM / 8 GB VRAM hardware configurations.
- **Kernel GTT Limit**: On 16 GB RAM machines, increase the kernel GTT limit to 16 GiB via boot parameters (`amdgpu.gttsize=16384 ttm.pages_limit=4194304`) in Limine, GRUB, or systemd-boot to avoid command submission memory errors during streaming.

## Usage

Run the setup and launch workflow:
```fish
./setup.sh
env PROTON=/usr/share/steam/compatibilitytools.d/proton-cachyos-slr ./setup.sh fsr4
cp run.conf.example run.conf   # set GAME=/path/to/your/dump
./run.sh shaders
./run.sh warm
./run.sh play
```
For a complete list of configuration options, patch workflows, and file structures, please refer to the repository files in [lobomfz/victory-xmem](https://github.com/lobomfz/victory-xmem).

## Credits & License

- **VIctory xmem** by [lobomfz](https://github.com/lobomfz/victory-xmem) (`lobomfz/VIctory-xmem`), the foundational fork.
- **VIctory** by Marvisak, avatarmanz, fxceless, DexNom, Belobug, FQY55kai, myokex, triippywhale, trustno1-coder, PastiiJay, Geckomacabre, cxy0072019-sketch, and gassy.
- **License**: GPL-3.0-or-later (`LICENSE`).
