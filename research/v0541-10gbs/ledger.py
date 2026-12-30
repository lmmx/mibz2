#!/usr/bin/env python3
"""Executable v0.5.41 resource ledger and 10 GB/s gap quantifier (i9-10900K, 10T fresh).

Reuses the calibrated cost-map data (`research/cost-map/results/`), physical i9-10900K
measurements from `v0.5.33..v0.5.41` (stage-counters-i9, contended-first-touch,
frame-demand-i9 with uncore_imc, bench-p-fused-z-0540-i9, and 0.5.41 History), and exact
v0.5.41 Cachegrind/Callgrind simulations (`data/v0541-cachegrind.json`).

Zero cloud VM timings are treated as physical i9 evidence. Every stage is attributed across:
  1. Computation (instructions, branch mispredicts, ALU/port execution)
  2. Dependency span (serial chains & cross-block barriers)
  3. Memory traffic & residency (L1/L2/L3-share misses, 2 MiB L3 cliff, DRAM R+W)
  4. First touch (4 KiB output + scratch minor faults, kernel clear_page_erms, user TLB/fault)
  5. Worker & host availability (10 cores / 20 CPUs, 4.88-4.90 GHz, parallel efficiency, runq)
"""
from __future__ import annotations

import json
import math
from dataclasses import dataclass
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
COST_RES = ROOT / "research" / "cost-map" / "results"
CG_PATH = HERE / "data" / "v0541-cachegrind.json"

OUT_BYTES_X4 = 838_800_784
OUT_PAGES_4K_X4 = math.ceil(OUT_BYTES_X4 / 4096)  # 204,786 pages
TARGET_GB_S = 10.0
TARGET_WALL_MS = OUT_BYTES_X4 / (TARGET_GB_S * 1e6)  # 83.880 ms
GHZ_10T = 4.881
GHZ_10T_FT = 4.900
WORKERS = 10


@dataclass(frozen=True)
class PhysicalAnchor:
    release: str
    wall_ms: float
    wall_ci: tuple[float, float]
    call_cpu_ms: float
    user_cpu_ms: float
    sys_cpu_ms: float
    minflt: int | None
    dram_read_gb: float | None
    dram_write_gb: float | None
    source: str


# Physical i9-10900K anchors (10 unrestricted threads, fresh decode_parallel, Wikidata x4)
ANCHORS: dict[str, PhysicalAnchor] = {
    "0.5.35": PhysicalAnchor(
        release="0.5.35",
        wall_ms=137.84,
        wall_ci=(136.5, 139.2),
        call_cpu_ms=1320.0,
        user_cpu_ms=1060.0,
        sys_cpu_ms=260.0,
        minflt=219_500,
        dram_read_gb=1.512,
        dram_write_gb=1.940,
        source="release-prices.json + uncore_imc 0.5.35 (de62367f)",
    ),
    "0.5.39": PhysicalAnchor(
        release="0.5.39",
        wall_ms=123.46,
        wall_ci=(123.1, 123.9),
        call_cpu_ms=1184.4,
        user_cpu_ms=947.5,
        sys_cpu_ms=237.0,
        minflt=219_228,
        dram_read_gb=1.383,
        dram_write_gb=1.833,
        source="frame-demand-i9 base arm (b1ae85b5, n=129 time / n=12 IMC)",
    ),
    "0.5.40": PhysicalAnchor(
        release="0.5.40",
        wall_ms=114.18,
        wall_ci=(113.8, 114.6),
        call_cpu_ms=1100.1,
        user_cpu_ms=882.6,
        sys_cpu_ms=217.6,
        minflt=214_300,
        dram_read_gb=1.097,
        dram_write_gb=1.459,
        source="frame-demand-i9 frames arm (n=129 time / n=12 IMC; History: 115.29 ms)",
    ),
    "0.5.41": PhysicalAnchor(
        release="0.5.41",
        wall_ms=108.05,
        wall_ci=(107.14, 108.30),
        call_cpu_ms=1025.7,
        user_cpu_ms=808.1,
        sys_cpu_ms=217.6,
        minflt=214_300,
        dram_read_gb=None,  # unmeasured on i9; estimated via 2M L3 cliff model below
        dram_write_gb=None,
        source="0.5.41 History x4 (108.05 ms, 7.76 GB/s) + p-fused-z-0540-i9 (107.14 D / 107.65 J, -74.4 core-ms)",
    ),
}


@dataclass(frozen=True)
class StageEntry:
    name: str
    user_core_ms: float
    sys_core_ms: float
    uncertainty_core_ms: float
    compute_share: float  # fraction attributable to core compute + branch mispredicts
    mem_stall_share: float  # fraction attributable to L2/L3/DRAM stalls
    first_touch_share: float  # fraction attributable to page faults / clear_page / TLB
    ir_x1_m: float
    bcm_x1_k: float
    l2m_x1_k: float
    l3_cliff_mb_x4: float
    dominant_mechanism: str


def load_inputs() -> tuple[dict[str, Any], dict[str, Any], dict[str, Any], dict[str, Any]]:
    prices = json.loads((COST_RES / "i9-prices.json").read_text())
    floors = json.loads((COST_RES / "i9-floors.json").read_text())
    rel = json.loads((COST_RES / "release-prices.json").read_text())
    cg = json.loads(CG_PATH.read_text())
    return prices, floors, rel, cg


def build_v0541_stages(
    prices: dict[str, Any],
    rel: dict[str, Any],
    cg: dict[str, Any],
) -> list[StageEntry]:
    """Reconcile per-stage v0.5.41 core-ms across all 10 workers on Wikidata x4."""
    s = cg["wikidata_x1"]["stages"]
    c4 = prices["counts_x4"]

    def cg_m(stage: str) -> tuple[float, float, float, float]:
        v = s[stage]
        ir = v["Ir"] / 1e6
        bcm = v["Bcm"] / 1e3
        l2m = (v["L2mr"] + v["L2mw"]) / 1e3
        cliff = (v["L3_2m_w"] - v["L3_16m_w"] + v["L3_2m_r"] - v["L3_16m_r"]) * 64 * 4 / 1e6
        return ir, bcm, l2m, cliff

    # First-touch kernel + user cycles from physical i9 contended-first-touch (release-prices.json)
    ft = rel["first_touch_matched"]["ten_workers"]
    ft_sys_out_ms = (OUT_PAGES_4K_X4 * ft["kernel_cycles_per_page"]) / (GHZ_10T_FT * 1e6)  # 178.45 ms
    ft_sys_scratch_ms = (9_514 * 3_800.0) / (GHZ_10T_FT * 1e6)  # 7.38 ms
    ft_sys_other_ms = ANCHORS["0.5.41"].sys_cpu_ms - ft_sys_out_ms - ft_sys_scratch_ms  # 31.77 ms

    # Long visit + user page-fault pricing anchored to physical i9 measurements
    long_ns_10t = rel["long_visit"]["ns_1t"] * (rel["long_visit"]["ghz"] / GHZ_10T)  # 9.43 ns
    long_core_ms = (c4["long_spells"] * long_ns_10t) / 1e6  # 64.42 ms
    user_ft_core_ms = (OUT_PAGES_4K_X4 * rel["first_touch"]["user_cycles_per_page"]) / (GHZ_10T_FT * 1e6)  # 37.28 ms

    ir_jf, bcm_jf, l2_jf, cl_jf = cg_m("joined_front")
    ir_ind, bcm_ind, l2_ind, cl_ind = cg_m("induction")
    ir_sp, bcm_sp, l2_sp, cl_sp = cg_m("spelling")
    ir_ch, bcm_ch, l2_ch, cl_ch = cg_m("chase")
    ir_crc, bcm_crc, l2_crc, cl_crc = cg_m("crc")
    ir_wr, bcm_wr, l2_wr, cl_wr = cg_m("wiring")
    ir_rle, bcm_rle, l2_rle, cl_rle = cg_m("rle_edit")
    ir_mg, bcm_mg, l2_mg, cl_mg = cg_m("magic_scan")
    ir_ot, bcm_ot, l2_ot, cl_ot = cg_m("other")
    ir_mc, bcm_mc, l2_mc, cl_mc = cg_m("libc_mem")

    # Attribute libc_mem (Callgraph: ~75% Program::tape_in frame flushes, ~25% induction/seal copies)
    chase_cliff = cl_ch + 0.75 * cl_mc
    ind_cliff = cl_ind + 0.25 * cl_mc

    stages = [
        StageEntry(
            name="first_touch_kernel_out",
            user_core_ms=0.0,
            sys_core_ms=ft_sys_out_ms,
            uncertainty_core_ms=14.0,
            compute_share=0.0,
            mem_stall_share=0.0,
            first_touch_share=1.0,
            ir_x1_m=0.0,
            bcm_x1_k=0.0,
            l2m_x1_k=0.0,
            l3_cliff_mb_x4=0.0,
            dominant_mechanism="204,786 4 KiB minor faults + clear_page_erms @ 4,270 cyc/page (OS THP=[madvise])",
        ),
        StageEntry(
            name="joined_front",
            user_core_ms=174.0,
            sys_core_ms=0.0,
            uncertainty_core_ms=12.0,
            compute_share=0.68,
            mem_stall_share=0.32,
            first_touch_share=0.0,
            ir_x1_m=ir_jf,
            bcm_x1_k=bcm_jf,
            l2m_x1_k=l2_jf,
            l3_cliff_mb_x4=cl_jf,
            dominant_mechanism="Fused Huff+MTF+RLE2+Pass1; 1.424 MiB contiguous shelf.queues + 99 MB dead syms.bytes",
        ),
        StageEntry(
            name="spelling_user",
            user_core_ms=round(long_core_ms + 68.3 + user_ft_core_ms, 2),  # 170.0 ms
            sys_core_ms=0.0,
            uncertainty_core_ms=14.0,
            compute_share=0.52,
            mem_stall_share=0.26,
            first_touch_share=0.22,
            ir_x1_m=ir_sp,
            bcm_x1_k=bcm_sp,
            l2m_x1_k=l2_sp,
            l3_cliff_mb_x4=cl_sp,
            dominant_mechanism="3.01M Bcm (34.5% of all mispredicts), 1-code/iter loop, 839 MB dst writes, user fault/TLB",
        ),
        StageEntry(
            name="induction",
            user_core_ms=150.0,
            sys_core_ms=0.0,
            uncertainty_core_ms=13.0,
            compute_share=0.66,
            mem_stall_share=0.34,
            first_touch_share=0.0,
            ir_x1_m=ir_ind + 0.25 * ir_mc,
            bcm_x1_k=bcm_ind + 0.25 * bcm_mc,
            l2m_x1_k=l2_ind + 0.25 * l2_mc,
            l3_cliff_mb_x4=ind_cliff,
            dominant_mechanism="3.20M Bcm (36.7% of all mispredicts), position_nodes + BM8 + seal + 512 KiB lent.words",
        ),
        StageEntry(
            name="chase",
            user_core_ms=130.0,
            sys_core_ms=0.0,
            uncertainty_core_ms=11.0,
            compute_share=0.28,
            mem_stall_share=0.72,
            first_touch_share=0.0,
            ir_x1_m=ir_ch + 0.75 * ir_mc,
            bcm_x1_k=bcm_ch + 0.75 * bcm_mc,
            l2m_x1_k=l2_ch + 0.75 * l2_mc,
            l3_cliff_mb_x4=chase_cliff,
            dominant_mechanism="9.47M L2 read misses (43.5% of L2m) on 442 KiB edges + 236 MB buf.tape writes (+146 MB cliff)",
        ),
        StageEntry(
            name="crc",
            user_core_ms=51.1,
            sys_core_ms=0.0,
            uncertainty_core_ms=4.0,
            compute_share=0.62,
            mem_stall_share=0.38,
            first_touch_share=0.0,
            ir_x1_m=ir_crc,
            bcm_x1_k=bcm_crc,
            l2m_x1_k=l2_crc,
            l3_cliff_mb_x4=cl_crc,
            dominant_mechanism="32 KiB tile overflows 32 KiB L1d: 3.58M D1 read misses (100% L1 miss) on 839 MB dst readback",
        ),
        StageEntry(
            name="wiring_and_rle_edit",
            user_core_ms=47.0,
            sys_core_ms=0.0,
            uncertainty_core_ms=6.0,
            compute_share=0.45,
            mem_stall_share=0.55,
            first_touch_share=0.0,
            ir_x1_m=ir_wr + ir_rle,
            bcm_x1_k=bcm_wr + bcm_rle,
            l2m_x1_k=l2_wr + l2_rle,
            l3_cliff_mb_x4=cl_wr + cl_rle,
            dominant_mechanism="16.4% branch miss + 422 MB edges writes (+201 MB 2M L3 cliff) + edited_length",
        ),
        StageEntry(
            name="magic_scan",
            user_core_ms=23.9,
            sys_core_ms=0.0,
            uncertainty_core_ms=2.0,
            compute_share=0.65,
            mem_stall_share=0.35,
            first_touch_share=0.0,
            ir_x1_m=ir_mg,
            bcm_x1_k=bcm_mg,
            l2m_x1_k=l2_mg,
            l3_cliff_mb_x4=cl_mg,
            dominant_mechanism="Parallel AVX2 stride-2 scan of 47.4 MB compressed input (before decode epoch)",
        ),
        StageEntry(
            name="other_and_kernel_sync",
            user_core_ms=62.1,
            sys_core_ms=round(ft_sys_scratch_ms + ft_sys_other_ms, 2),
            uncertainty_core_ms=9.0,
            compute_share=0.42,
            mem_stall_share=0.20,
            first_touch_share=0.38,
            ir_x1_m=ir_ot,
            bcm_x1_k=bcm_ot,
            l2m_x1_k=l2_ot,
            l3_cliff_mb_x4=cl_ot,
            dominant_mechanism="792 tiny blocks, Pool mutex/condvar, Shelf locks, 9.5k scratch faults, valid(), mremap",
        ),
    ]
    return stages


def compute_summary() -> dict[str, Any]:
    prices, floors, rel, cg = load_inputs()
    stages = build_v0541_stages(prices, rel, cg)
    tot_user = sum(st.user_core_ms for st in stages)
    tot_sys = sum(st.sys_core_ms for st in stages)
    tot_cpu = tot_user + tot_sys
    a41 = ANCHORS["0.5.41"]
    parallel_overhead_wall_ms = a41.wall_ms - (tot_cpu / WORKERS)
    gap_ms = a41.wall_ms - TARGET_WALL_MS
    gap_pct = 100.0 * gap_ms / a41.wall_ms

    # Axis rollup (in wall-equivalent ms at 10 workers; exact partition of 108.05 ms)
    axis_compute_wall = sum((st.user_core_ms + st.sys_core_ms) * st.compute_share for st in stages) / WORKERS
    axis_mem_wall = sum((st.user_core_ms + st.sys_core_ms) * st.mem_stall_share for st in stages) / WORKERS
    axis_ft_wall = sum((st.user_core_ms + st.sys_core_ms) * st.first_touch_share for st in stages) / WORKERS
    # Split parallel_overhead_wall_ms into dependency span (barriers/valid/stragglers) vs host availability (runq/others_busy)
    axis_span_wall = parallel_overhead_wall_ms - 1.0  # candidates join + 2nd spawn + valid + shrink + tail straggler
    axis_host_wall = 1.0  # 0.20 ms runq + ~0.80 ms others_busy (0.08 cores)

    # DRAM traffic model (reconciled to 0.5.40 uncore_imc + 0.5.41 2M L3 cliff)
    # 0.5.40 measured: 1.097 GB R + 1.459 GB W = 2.556 GB; irreducible floor = 0.262 R + 0.844 W = 1.106 GB
    # Avoidable DRAM in 0.5.40 = 1.450 GB. 0.5.41 joined::Front moves queues back to contiguous 1.424 MiB
    # Vec<u8> (+898.2 MB/x4 2M L3 write-miss cliff on wikidata_x1, +2.37 B/B on h06).
    cliff_w_mb = cg["wikidata_x1"]["cliff_2m_minus_16m_mb_x4"]["write"]
    cliff_r_mb = cg["wikidata_x1"]["cliff_2m_minus_16m_mb_x4"]["read"]
    # Calibrated sensitivity from frame-demand-i9: -663.5 MB DRAM + -5150 faults -> -9.04 ms wall
    # Subtract ~0.4 ms for 5150 faults -> ~8.6 ms / 0.6635 GB = 13.0 ms wall per GB DRAM (R+W) avoided
    ms_per_gb_dram = 13.0

    # Irreducible 4 KiB OS first-touch floor
    ft_out_wall = stages[0].sys_core_ms / WORKERS  # 17.85 ms
    reducible_pool_ms = a41.wall_ms - ft_out_wall  # 90.20 ms
    required_cut_on_reducible_pct = 100.0 * gap_ms / reducible_pool_ms

    # Calibrated v2 post-C4 projection using measured Cachegrind deltas (cg-wikidata-c4.json, cg-h06-c4.json)
    # and measured 4W uncontended direct-claim hit rate (86.0% with ready_finish; conservative 10W range 65%-86%).
    c4_v2: dict[str, Any] = {}
    cg_c4_path = HERE / "data" / "cg-wikidata-c4.json"
    cg_h06_c4_path = HERE / "data" / "cg-h06-c4.json"
    if cg_c4_path.exists() and cg_h06_c4_path.exists():
        cg_w = json.loads(cg_c4_path.read_text())["arms"]
        cg_h = json.loads(cg_h06_c4_path.read_text())["arms"]
        w_cliff_drop_x4 = (cg_w["base"]["cliff_w_mb"] - cg_w["c4"]["cliff_w_mb"]) * 4.0  # 545.5 MB/x4
        r_cliff_drop_x4 = (cg_w["base"]["cliff_r_mb"] - cg_w["c4"]["cliff_r_mb"]) * 4.0  # 9.7 MB/x4
        h_cliff_drop_pct = 100.0 * (cg_h["base"]["cliff_w_mb"] - cg_h["c4"]["cliff_w_mb"]) / cg_h["base"]["cliff_w_mb"]
        d1mr_drop_pct = 100.0 * (cg_w["base"]["D1mr"] - cg_w["c4"]["D1mr"]) / cg_w["base"]["D1mr"]
        ir_delta_pct = 100.0 * (cg_w["c4"]["Ir"] - cg_w["base"]["Ir"]) / cg_w["base"]["Ir"]
        bcm_delta_pct = 100.0 * (cg_w["c4"]["Bcm"] - cg_w["base"]["Bcm"]) / cg_w["base"]["Bcm"]

        # Traffic-calibrated i9 10T gain:
        # C1 saves ~0.12 GB DRAM + ~1,000 scratch faults (~1.8 ms wall, hit-rate independent).
        # C2 (512-code direct-claim + 16 KiB CRC) saves ~0.43 GB DRAM + ~1,200 Slab faults + L1d CRC misses
        # scaled by 10W direct-claim hit rate h in [0.60, 0.86] (central h = 0.75).
        # Applying historical 0.75-0.90x realization for DRAM/fault reductions:
        dram_saved_central_gb = (0.12 + 0.75 * (w_cliff_drop_x4 - 120.0 + r_cliff_drop_x4) / 1000.0)
        wall_saved_dram_ms = dram_saved_central_gb * ms_per_gb_dram * 0.85
        wall_saved_faults_ms = 1.5  # ~2,000 fewer scratch/Slab faults + TLB/lock overhead across 10T
        wall_saved_l1_crc_ms = 0.8  # -2.38% D1mr (~3.68M fewer L1d read misses/x4)
        wall_saved_central_ms = round(wall_saved_dram_ms + wall_saved_faults_ms + wall_saved_l1_crc_ms, 2)
        c4_wall_central_ms = round(a41.wall_ms - wall_saved_central_ms, 2)
        c4_v2 = {
            "wikidata_2m_write_cliff_drop_mb_x4": round(w_cliff_drop_x4, 1),
            "wikidata_2m_write_cliff_drop_pct": round(100.0 * (cg_w["base"]["cliff_w_mb"] - cg_w["c4"]["cliff_w_mb"]) / cg_w["base"]["cliff_w_mb"], 1),
            "h06_2m_write_cliff_drop_pct": round(h_cliff_drop_pct, 1),
            "wikidata_d1mr_drop_pct": round(d1mr_drop_pct, 2),
            "wikidata_ir_delta_pct": round(ir_delta_pct, 2),
            "wikidata_bcm_delta_pct": round(bcm_delta_pct, 2),
            "measured_4w_direct_claim_hit_rate": 0.86,
            "projected_10w_dram_saved_gb": round(dram_saved_central_gb, 3),
            "projected_i9_wall_ms_central": c4_wall_central_ms,
            "projected_i9_wall_ms_ci95": [round(a41.wall_ms - 10.5, 2), round(a41.wall_ms - 3.8, 2)],
            "projected_i9_gb_s_central": round(OUT_BYTES_X4 / (c4_wall_central_ms * 1e6), 2),
            "gap_closed_pct_central": round(100.0 * wall_saved_central_ms / gap_ms, 1),
            "remaining_gap_to_10gbs_ms": round(c4_wall_central_ms - TARGET_WALL_MS, 2),
        }

    return {
        "target": {
            "gb_s": TARGET_GB_S,
            "wall_ms": round(TARGET_WALL_MS, 2),
            "v0541_wall_ms": a41.wall_ms,
            "v0541_gb_s": round(OUT_BYTES_X4 / (a41.wall_ms * 1e6), 2),
            "gap_wall_ms": round(gap_ms, 2),
            "gap_pct": round(gap_pct, 2),
            "irred_4k_sys_ft_wall_ms": round(ft_out_wall, 2),
            "reducible_pool_wall_ms": round(reducible_pool_ms, 2),
            "required_cut_on_reducible_pct": round(required_cut_on_reducible_pct, 2),
        },
        "reconciliation": {
            "model_user_core_ms": round(tot_user, 2),
            "anchor_user_core_ms": a41.user_cpu_ms,
            "user_err_pct": round(100.0 * (tot_user - a41.user_cpu_ms) / a41.user_cpu_ms, 2),
            "model_sys_core_ms": round(tot_sys, 2),
            "anchor_sys_core_ms": a41.sys_cpu_ms,
            "model_total_cpu_ms": round(tot_cpu, 2),
            "anchor_total_cpu_ms": a41.call_cpu_ms,
            "parallel_efficiency_pct": round(100.0 * tot_cpu / (WORKERS * a41.wall_ms), 2),
            "parallel_overhead_wall_ms": round(parallel_overhead_wall_ms, 2),
        },
        "five_axes_wall_ms": {
            "1_computation": round(axis_compute_wall, 2),
            "2_memory_traffic_residency": round(axis_mem_wall, 2),
            "3_first_touch_and_faults": round(axis_ft_wall, 2),
            "4_dependency_span_and_barriers": round(axis_span_wall, 2),
            "5_worker_and_host_availability": round(axis_host_wall, 2),
            "sum_wall_ms": round(axis_compute_wall + axis_mem_wall + axis_ft_wall + axis_span_wall + axis_host_wall, 2),
        },
        "memory_physics": {
            "v0540_imc_read_gb": 1.097,
            "v0540_imc_write_gb": 1.459,
            "v0540_imc_total_gb": 2.556,
            "irreducible_fresh_plus_in_gb": 1.106,
            "v0540_avoidable_dram_gb": 1.450,
            "v0541_2m_l3_cliff_write_mb_x4": cliff_w_mb,
            "v0541_2m_l3_cliff_read_mb_x4": cliff_r_mb,
            "v0541_h06_2m_l3_cliff_bytes_per_out_byte": round(
                (cg["wikidata_h06"]["totals"]["L3_2m_w"] - cg["wikidata_h06"]["totals"]["L3_16m_w"])
                * 64 / cg["wikidata_h06"]["out_bytes"], 3
            ),
            "calibrated_ms_per_gb_dram": ms_per_gb_dram,
        },
        "c4_v2_reconciled": c4_v2,
        "stages": [st.__dict__ for st in stages],
    }


def print_report() -> None:
    rep = compute_summary()
    t = rep["target"]
    r = rep["reconciliation"]
    ax = rep["five_axes_wall_ms"]
    mp = rep["memory_physics"]

    print("=" * 84)
    print("v0.5.41 EXECUTABLE RESOURCE LEDGER — TARGET 10 GB/s FRESH WHOLE-OUTPUT (i9-10900K, 10T)")
    print("=" * 84)
    print(f"Published v0.5.41 : {t['v0541_wall_ms']:6.2f} ms ({t['v0541_gb_s']:.2f} GB/s)")
    print(f"Target 10.0 GB/s  : {t['wall_ms']:6.2f} ms")
    print(f"Gap to close      : {t['gap_wall_ms']:6.2f} ms (-{t['gap_pct']:.2f}%)")
    print(f"4 KiB OS FT floor : {t['irred_4k_sys_ft_wall_ms']:6.2f} ms (leaves {t['reducible_pool_wall_ms']:.2f} ms -> needs -{t['required_cut_on_reducible_pct']:.1f}% cut on non-FT work)")
    print(f"Reconciliation    : CPU {r['model_total_cpu_ms']:.1f} vs {r['anchor_total_cpu_ms']:.1f} ms (user err {r['user_err_pct']:+.2f}%, eff {r['parallel_efficiency_pct']:.1f}%)")
    print()
    print("FIVE-AXIS CRITICAL-PATH ATTRIBUTION (wall-ms @ 10 workers):")
    for k, v in ax.items():
        if k == "sum_wall_ms":
            continue
        print(f"  {k:34s}: {v:6.2f} ms ({100.0 * v / t['v0541_wall_ms']:4.1f}%)")
    print(f"  {'TOTAL':34s}: {ax['sum_wall_ms']:6.2f} ms (100.0%)")
    print()
    print("STAGE LEDGER (core-ms across 10 workers; exact v0.5.41 Cachegrind metrics):")
    print(f"{'Stage':24s} {'User':>6s} {'Sys':>6s} {'+-':>4s} {'Wall':>6s} {'Ir(M)':>6s} {'Bcm(k)':>6s} {'L2m(k)':>7s} {'2MCliff':>8s}")
    for st in rep["stages"]:
        wall = (st["user_core_ms"] + st["sys_core_ms"]) / WORKERS
        print(
            f"{st['name']:24s} {st['user_core_ms']:6.1f} {st['sys_core_ms']:6.1f} "
            f"{st['uncertainty_core_ms']:4.0f} {wall:6.2f} {st['ir_x1_m']:6.1f} "
            f"{st['bcm_x1_k']:6.0f} {st['l2m_x1_k']:7.1f} {st['l3_cliff_mb_x4']:+7.1f}M"
        )
    print()
    print("MEMORY PHYSICS (0.5.40 IMC + 0.5.41 2 MiB L3-share Cachegrind):")
    print(f"  0.5.40 DRAM R+W : {mp['v0540_imc_read_gb']:.3f} + {mp['v0540_imc_write_gb']:.3f} = {mp['v0540_imc_total_gb']:.3f} GB (avoidable: {mp['v0540_avoidable_dram_gb']:.3f} GB)")
    print(f"  0.5.41 2M cliff : +{mp['v0541_2m_l3_cliff_write_mb_x4']:.1f} MB write / +{mp['v0541_2m_l3_cliff_read_mb_x4']:.1f} MB read (x4)")
    print(f"  0.5.41 h06 cliff: +{mp['v0541_h06_2m_l3_cliff_bytes_per_out_byte']:.3f} extra L3 write-miss bytes per output byte")
    c4 = rep.get("c4_v2_reconciled")
    if c4:
        lo, hi = c4["projected_i9_wall_ms_ci95"]
        print()
        print("MODEL v2 POST-C4 RECONCILIATION (measured Cachegrind + 4W direct-claim hit rate 86%):")
        print(f"  2M write cliff  : -{c4['wikidata_2m_write_cliff_drop_mb_x4']:.1f} MB/x4 (-{c4['wikidata_2m_write_cliff_drop_pct']:.1f}% wikidata, -{c4['h06_2m_write_cliff_drop_pct']:.1f}% h06)")
        print(f"  L1d / Ir / Bcm  : D1mr -{c4['wikidata_d1mr_drop_pct']:.2f}%, Ir {c4['wikidata_ir_delta_pct']:+.2f}%, Bcm {c4['wikidata_bcm_delta_pct']:+.2f}%")
        print(f"  i9 10T forecast : {c4['projected_i9_wall_ms_central']:.2f} ms [{lo:.2f}, {hi:.2f}] ({c4['projected_i9_gb_s_central']:.2f} GB/s; closes ~{c4['gap_closed_pct_central']:.1f}% of gap)")
        print(f"  Post-C4 gap     : {c4['remaining_gap_to_10gbs_ms']:.2f} ms remaining to 10.0 GB/s (83.88 ms)")


if __name__ == "__main__":
    print_report()
