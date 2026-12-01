# victory-xmem-lite (8 GB VRAM / 16 GB RAM / RDNA4 Tuning)

## 1. Kernel GTT Pool (Required on 16 GB RAM Systems)
Add `amdgpu.gttsize=16384 ttm.pages_limit=4194304` to `KERNEL_CMDLINE[default]` in `/etc/default/limine`, run `sudo limine-update`, and reboot once.

## 2. Build & Install PC FSR 4.1
```fish
./setup.sh
env PROTON=/usr/share/steam/compatibilitytools.d/proton-cachyos-slr ./setup.sh fsr4
```

## 3. Configure & Play
```fish
cp run.conf.example run.conf   # set GAME=/path/to/your/dump
./run.sh shaders
./run.sh warm
./run.sh play
```
