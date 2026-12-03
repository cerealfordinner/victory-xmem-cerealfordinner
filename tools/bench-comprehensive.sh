#!/bin/bash
# Comprehensive benchmark script for VIctory-xmem
# Tests multiple configurations and compares results

set -euo pipefail
root=$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd)

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

# Results file
RESULTS_FILE="$root/local/bench-comprehensive-$(date +%Y%m%d-%H%M%S).tsv"
mkdir -p "$root/local/bench-shots"

# Initialize results file
printf 'timestamp\tlabel\tfps\tframe_ms\tdraws\tprep_ms\tgpu_wait_ms\tgpu_busy\tvram_mb\tram_mb\targs\n' > "$RESULTS_FILE"

log_info() { echo -e "${BLUE}[INFO]${NC} $*"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $*"; }
log_error() { echo -e "${RED}[ERROR]${NC} $*"; }
log_success() { echo -e "${GREEN}[OK]${NC} $*"; }

# Kill any existing victory process
cleanup() {
    pkill -f '[v]ictory.exe' 2>/dev/null || true
    sleep 1
}

# Run a single benchmark configuration
run_bench() {
    local label=$1
    shift
    local vars=("$@")

    log_info "Starting benchmark: $label"
    log_info "Variables: ${vars[*]}"

    cleanup

    # Build the command
    local cmd=("$root/run.sh" play)
    for var in "${vars[@]}"; do
        cmd+=("$var")
    done

    # Launch in background
    "${cmd[@]}" >/dev/null 2>&1 &
    local pid=$!

    trap "cleanup; kill $pid 2>/dev/null || true" EXIT

    # Wait for log to appear
    local log="$root/local/run/last.log"
    sleep 5

    for _ in $(seq 60); do
        if [ -f "$log" ] && sed 's/\x1b\[[0-9;]*m//g' "$log" | grep -aq "SettingsProfileSettings"; then
            break
        fi
        sleep 1
    done

    sleep 8

    log_info "Waiting for in-world gameplay (draws > 2000)..."

    local samples=()
    local in_world=0
    local last_fps="" last_fms="" last_draws="" last_prep="" last_gpuw="" last_busy=""

    for _ in $(seq 180); do
        local line=$(sed 's/\x1b\[[0-9;]*m//g' "$log" | grep -a "stats: frame " | tail -1 || true)
        if [ -n "$line" ]; then
            local draws=$(echo "$line" | sed -n 's/.*draws=\([0-9.]*\).*/\1/p')
            if [ -n "$draws" ] && awk "BEGIN{exit !($draws > 2000)}"; then
                if (( in_world == 0 )); then
                    in_world=1
                    log_info "In-world detected, settling for 15s..."
                    sleep 15
                    continue
                fi
                local ts=$(echo "$line" | awk '{print $1}')
                if [[ " ${samples[*]} " != *" $ts "* ]]; then
                    samples+=("$ts")
                    local fps=$(echo "$line" | sed -n 's/.*fps=\([0-9.]*\).*/\1/p')
                    local fms=$(echo "$line" | sed -n 's/.*frame_ms=\([0-9.]*\).*/\1/p')
                    local prep=$(echo "$line" | sed -n 's/.*preparing_ms=\([0-9.]*\).*/\1/p')
                    local gpuw=$(echo "$line" | sed -n 's/.*gpu_wait_ms=\([0-9.]*\).*/\1/p')
                    local busy=$(cat /sys/class/drm/card*/device/gpu_busy_percent 2>/dev/null | head -1 || echo "?")

                    # Get memory stats from log
                    local vram_line=$(sed 's/\x1b\[[0-9;]*m//g' "$log" | grep -a "vram" | tail -1 || true)
                    local vram_mb=$(echo "$vram_line" | sed -n 's/.*vram=\([0-9]*\).*/\1/p')
                    local ram_mb=$(echo "$vram_line" | sed -n 's/.*ram=\([0-9]*\).*/\1/p')

                    log_info "Sample ${#samples[@]}/5: fps=$fps frame_ms=$fms draws=$draws prep=$prep gpu_wait=$gpuw gpu_busy=$busy% vram=${vram_mb}MB ram=${ram_mb}MB"

                    last_fps=$fps; last_fms=$fms; last_draws=$draws; last_prep=$prep; last_gpuw=$gpuw; last_busy=$busy
                    last_vram=$vram_mb; last_ram=$ram_mb
                fi
                (( ${#samples[@]} >= 5 )) && break
            fi
        fi
        sleep 2
    done

    # Screenshot
    local shot_dir="$root/local/bench-shots"
    local shot="$shot_dir/${label}.png"
    if command -v grim >/dev/null 2>&1 && [ -n "${WAYLAND_DISPLAY:-}" ]; then
        grim "$shot" 2>/dev/null && log_info "SHOT: $shot" || log_warn "SHOT: failed"
    fi

    cleanup
    trap - EXIT

    if (( ${#samples[@]} == 0 )); then
        log_error "FAIL: did not reach in-world steady state for $label"
        return 1
    fi

    # Save results
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
        "$(date '+%F %T')" "$label" "$last_fps" "$last_fms" "$last_draws" "$last_prep" "$last_gpuw" "$last_busy" "${last_vram:-0}" "${last_ram:-0}" "${vars[*]}" >> "$RESULTS_FILE"

    log_success "SAVED: $label -> fps=$last_fps frame_ms=$last_fms draws=$last_draws gpu_busy=$last_busy% vram=${last_vram}MB ram=${last_ram}MB"
    return 0
}

# Main benchmark configurations
log_info "=== VIctory-xmem Comprehensive Benchmark ==="
log_info "Results will be saved to: $RESULTS_FILE"
echo

# Configuration 1: Baseline (current defaults)
run_bench "baseline" \
    VICTORY_PAGE_ADAPTIVE=0 \
    VICTORY_PAGE_YIELD_PCT=0 \
    VICTORY_PAGES_SEEN=0 \
    VICTORY_CARD_PULL=1 \
    VICTORY_CARD_PULL_BATCH=1

# Configuration 2: Adaptive paging enabled
run_bench "adaptive-paging" \
    VICTORY_PAGE_ADAPTIVE=1 \
    VICTORY_PAGE_YIELD_PCT=0 \
    VICTORY_PAGES_SEEN=0 \
    VICTORY_CARD_PULL=1 \
    VICTORY_CARD_PULL_BATCH=1

# Configuration 3: Adaptive + early yield
run_bench "adaptive-yield-75" \
    VICTORY_PAGE_ADAPTIVE=1 \
    VICTORY_PAGE_YIELD_PCT=75 \
    VICTORY_PAGES_SEEN=0 \
    VICTORY_CARD_PULL=1 \
    VICTORY_CARD_PULL_BATCH=1

# Configuration 4: Adaptive + yield + seen pages
run_bench "adaptive-yield-seen" \
    VICTORY_PAGE_ADAPTIVE=1 \
    VICTORY_PAGE_YIELD_PCT=75 \
    VICTORY_PAGES_SEEN=1 \
    VICTORY_CARD_PULL=1 \
    VICTORY_CARD_PULL_BATCH=1

# Configuration 5: CPU readback (from log analysis)
run_bench "cpu-readback" \
    VICTORY_PAGE_ADAPTIVE=1 \
    VICTORY_PAGE_YIELD_PCT=75 \
    VICTORY_PAGES_SEEN=1 \
    VICTORY_CARD_PULL=0 \
    VICTORY_CARD_PULL_BATCH=1

# Configuration 6: Full optimized (recommended)
run_bench "full-optimized" \
    VICTORY_PAGE_ADAPTIVE=1 \
    VICTORY_PAGE_YIELD_PCT=75 \
    VICTORY_PAGES_SEEN=1 \
    VICTORY_CARD_PULL=0 \
    VICTORY_CARD_PULL_BATCH=1 \
    VICTORY_LATE_FENCE=1 \
    VICTORY_KEEP_HOST_BUFFERS=1 \
    VICTORY_RECORD_PLACES=1 \
    VICTORY_RECORD_RANGES=1

# Configuration 7: With RT
run_bench "full-optimized-rt" \
    VICTORY_PAGE_ADAPTIVE=1 \
    VICTORY_PAGE_YIELD_PCT=75 \
    VICTORY_PAGES_SEEN=1 \
    VICTORY_CARD_PULL=0 \
    VICTORY_CARD_PULL_BATCH=1 \
    VICTORY_LATE_FENCE=1 \
    VICTORY_KEEP_HOST_BUFFERS=1 \
    VICTORY_RECORD_PLACES=1 \
    VICTORY_RECORD_RANGES=1 \
    VICTORY_BVH_BUILDER=1 \
    VICTORY_BVH_HARDWARE=1 \
    VICTORY_BVH_LOOKAHEAD=1

# Configuration 8: Ultra quality preset
run_bench "ultra-preset" \
    VICTORY_PRESET=ultra \
    VICTORY_PAGE_ADAPTIVE=1 \
    VICTORY_PAGE_YIELD_PCT=75 \
    VICTORY_PAGES_SEEN=1 \
    VICTORY_CARD_PULL=0 \
    VICTORY_CARD_PULL_BATCH=1

# Configuration 9: Low latency (high refresh)
run_bench "low-latency" \
    VICTORY_FRAME_INTERVAL_MS=16.667 \
    VICTORY_PAGE_ADAPTIVE=1 \
    VICTORY_PAGE_YIELD_PCT=75 \
    VICTORY_PAGES_SEEN=1 \
    VICTORY_CARD_PULL=0 \
    VICTORY_CARD_PULL_BATCH=1 \
    VICTORY_LATE_FENCE=1

# Configuration 10: Memory constrained (16GB system)
run_bench "memory-constrained" \
    KEEP_FREE=4096 \
    VICTORY_TILE_HEAP_MB=3977 \
    VICTORY_PAGE_ADAPTIVE=1 \
    VICTORY_PAGE_YIELD_PCT=70 \
    VICTORY_PAGES_SEEN=1 \
    VICTORY_CARD_PULL=0 \
    VICTORY_CARD_PULL_BATCH=1 \
    VICTORY_GPU_GUARD=1 \
    VICTORY_GPU_GUARD_PERCENT=80

log_info "=== All benchmarks complete ==="
log_info "Results saved to: $RESULTS_FILE"

# Print summary
echo
echo "=== SUMMARY ==="
column -t -s $'\t' "$RESULTS_FILE" | head -20
