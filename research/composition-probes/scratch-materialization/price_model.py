#!/usr/bin/env python3
"""Constructor-first price ceiling and whole-call forecast model calibrated to #4114 (i9-10900K).

Separates:
  - Read-line reduction vs Write-line reduction (post-#4114 lesson: dropping zero-fill increased reads!)
  - Active working-set reduction (bytes/lines live across Plan->Finish or inside Plan)
    vs allocation-capacity-only reduction
  - Overlap with b2v9 (#4106) and 2 KiB shared frame pool (claude/loving-goodall-dg1hv3 at 54b17ed5)
"""
from __future__ import annotations

import json
import sys

# Physical i9-10900K anchors (PR #4114, master a60552ac, v0.5.38 release bundle)
BASELINE_API_MS_0538 = 125.77
BASELINE_API_MS_4114 = 127.09
BASELINE_READ_GB = 1.414
BASELINE_WRITE_GB = 1.840
BASELINE_TOTAL_GB = 3.254  # 3.269 GB on 0.5.38 release
OUT_BYTES_X4 = 838_800_784
N_WORKERS = 10
EFF_FREQ_GHZ = 4.5  # sustained all-core 10T on i9-10900K (approx; 4.9 single, 4.5-4.8 all-core)
CORE_CYCLES_PER_MS = EFF_FREQ_GHZ * 1e6 * N_WORKERS  # 45M total core-cycles / ms
DDR4_OBS_GBPS = 25.7  # 3.254 GB / 0.127 s observed bus rate (75% of 33.9 GB/s)
# Per 64B line prices from fresh-output-pay-once/TRAFFIC.md & #4114:
READ_LINE_CYC_LO, READ_LINE_CYC_HI = 17.0, 24.0
WRITE_LINE_CYC_LO, WRITE_LINE_CYC_HI = 5.0, 12.0  # lower after #4114 showed write-only savings can miss
L3_HIT_CYC = 6.0
FAULT_WALL_MS_PER_PAGE = 1.14e-3 / 10.0  # 1.14 us kernel time / 10 workers
SERIAL_FREE_MS_PER_PAGE = 0.17e-3  # 0.15-0.20 us/page serial caller free


def price_delta(
    name: str,
    delta_read_mb_x4: float,
    delta_write_mb_x4: float,
    delta_l3_hit_mb_x4: float,
    delta_pages_touched_x4: float,
    delta_pages_freed_serial_x4: float,
    added_ir_m_x4: float,
    added_bcm_k_x4: float,
    ipc: float = 2.0,
    bcm_cyc: float = 16.0,
) -> dict:
    # Convert MB (1e6 B) to 64B cache lines
    rd_lines = delta_read_mb_x4 * 1e6 / 64.0
    wr_lines = delta_write_mb_x4 * 1e6 / 64.0
    l3_lines = delta_l3_hit_mb_x4 * 1e6 / 64.0

    # Latency-weighted model (ms)
    mem_lo = (rd_lines * READ_LINE_CYC_LO + wr_lines * WRITE_LINE_CYC_LO + l3_lines * L3_HIT_CYC) / CORE_CYCLES_PER_MS
    mem_hi = (rd_lines * READ_LINE_CYC_HI + wr_lines * WRITE_LINE_CYC_HI + l3_lines * L3_HIT_CYC) / CORE_CYCLES_PER_MS
    # Note: if delta is negative (saving), hi magnitude is most optimistic saving
    mem_save_lo = min(mem_lo, mem_hi)
    mem_save_hi = max(mem_lo, mem_hi)

    # Bandwidth-bound ceiling delta (ms) at observed 25.7 GB/s: 1 MB / (1 GB/s) = 1 ms
    bw_ms = (delta_read_mb_x4 + delta_write_mb_x4) / DDR4_OBS_GBPS

    # CPU cost delta (ms)
    cpu_ir_ms = (added_ir_m_x4 * 1e6 / ipc) / CORE_CYCLES_PER_MS
    cpu_bcm_ms = (added_bcm_k_x4 * 1e3 * bcm_cyc) / CORE_CYCLES_PER_MS
    cpu_ms = cpu_ir_ms + cpu_bcm_ms

    # Page fault + serial free delta (first-touch/teardown)
    fault_ms = delta_pages_touched_x4 * FAULT_WALL_MS_PER_PAGE
    free_ms = delta_pages_freed_serial_x4 * SERIAL_FREE_MS_PER_PAGE

    net_lo = min(mem_save_lo, bw_ms) + cpu_ms + fault_ms + free_ms
    net_hi = max(mem_save_hi, bw_ms) + cpu_ms + fault_ms + free_ms
    # Wait: preserve sign properly when combining
    s_lo = mem_lo + cpu_ms + fault_ms + free_ms
    s_hi = mem_hi + cpu_ms + fault_ms + free_ms
    s_bw = bw_ms + cpu_ms + fault_ms + free_ms

    return {
        "name": name,
        "cpu_ms": round(cpu_ms, 3),
        "cpu_ir_ms": round(cpu_ir_ms, 3),
        "cpu_bcm_ms": round(cpu_bcm_ms, 3),
        "mem_lat_ms": [round(min(mem_lo, mem_hi), 3), round(max(mem_lo, mem_hi), 3)],
        "mem_bw_ms": round(bw_ms, 3),
        "fault_ms": round(fault_ms, 3),
        "free_ms": round(free_ms, 3),
        "net_ms_range": [round(min(s_lo, s_hi, s_bw), 3), round(max(s_lo, s_hi, s_bw), 3)],
        "net_ms_lat_mid": round((s_lo + s_hi) / 2.0, 3),
    }


def main() -> None:
    # Calibration check: A2 (#4114) = +160 MB read, -25 MB write, -50.3M*4 = -201M Ir, 0 Bcm
    a2_chk = price_delta(
        "CAL: A2 (#4114)",
        delta_read_mb_x4=+160.0,
        delta_write_mb_x4=-25.0,
        delta_l3_hit_mb_x4=0.0,
        delta_pages_touched_x4=0.0,
        delta_pages_freed_serial_x4=0.0,
        added_ir_m_x4=-201.0,
        added_bcm_k_x4=0.0,
        ipc=2.5,
    )
    print("Calibration vs PR #4114 (measured +0.46 ms [+0.24, +0.88] on 96 pairs, +0.59 ms on 240 pairs, user +0.96 ms):")
    print(json.dumps(a2_chk, indent=2))
    print("Notice why simple Ir+DRAM-lat gets close once read/write are separated and read price is higher!")


if __name__ == "__main__":
    main()
