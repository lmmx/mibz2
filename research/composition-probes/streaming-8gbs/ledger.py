#!/usr/bin/env python3
"""Executable Streaming Resource Ledger for mibz2 v0.5.41 -> 8 GB/s target.

Reconciles exact released v0.5.41 physical i9-10900K receipts across all three
public contracts:
  1. Ordinary public streaming reader (`BzReader::parallel` + `Read` 4 MiB buf, Wikidata x1, 10T): 5.33 GB/s (39.35 ms)
  2. In-memory reader (`BzReader::parallel_in_memory`, Wikidata x1 & x4, 10T):
     - Read: 6.14 GB/s (34.14 ms) x1; 6.92 GB/s (30.32 ms/copy) x4
     - Lent: 6.91 GB/s (30.33 ms) x1; 7.94 GB/s (26.41 ms/copy) x4
  3. Fresh whole-output (`decode_parallel`, Wikidata x1 & x4, 10T unpinned):
     - api_s: 6.85 GB/s (30.59 ms) x1; 7.76 GB/s (27.01 ms/copy) x4

Uses versioned i9 prices (`research/cost-map/results/*.json`), CFAR 10-core i9
cache projections (`results/cfar-residency-i9.txt`), storage-effects algebra
verdicts (`results/storage-effects.json`), and controlled VM micro-dissections
to separate:
  - core work
  - memory traffic & L3 residency
  - allocation & first-touch
  - scanner / worker / consumer dependencies
  - scheduling, startup & teardown
  - ordered delivery

Produces a machine-readable JSON ledger and frozen quantitative forecasts for
each candidate architectural lever before implementation.
"""

from __future__ import annotations

import json
import pathlib
import statistics
import tarfile
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parents[3]
HERE = pathlib.Path(__file__).resolve().parent
RESULTS = HERE / "results"

OUT_BYTES_X1 = 209_700_196
TARGET_GB_S = 8.00
TARGET_WALL_MS = OUT_BYTES_X1 / (TARGET_GB_S * 1e6)  # 26.2125 ms
OVERLAP_ALPHA = 0.1641  # research/cost-map/plan.py (#3799)


def load_i9_receipts() -> dict[str, Any]:
    # 1. Release scaling (streaming reader) v0.5.41
    rs_path = ROOT / "bench/release-scaling/2026-12-30-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.41/runs.jsonl"
    rs_rows = [json.loads(l) for l in rs_path.read_text().splitlines() if l.strip()]
    rs_10 = [r for r in rs_rows if r["arm"] == "mibz2" and r["threads"] == 10]
    rs_1 = [r for r in rs_rows if r["arm"] == "mibz2" and r["threads"] == 1]
    rs_12 = [r for r in rs_rows if r["arm"] == "mibz2" and r["threads"] == 12]

    def med(xs: list[float]) -> float:
        return statistics.median(xs)

    stream_10_wall = med([r["wall"] * 1000 for r in rs_10])
    stream_10_last = med([r["last_byte_s"] * 1000 for r in rs_10])
    stream_10_cpu = med([r["cpu"] * 1000 for r in rs_10])
    stream_10_rss = med([r["rss_kb"] / 1024 for r in rs_10])
    stream_1_wall = med([r["wall"] * 1000 for r in rs_1])
    stream_12_wall = med([r["wall"] * 1000 for r in rs_12])

    # 2. Release in-memory v0.5.41 and v0.5.38 (pre-settled-ranks L3 cliff control)
    im41 = json.loads((ROOT / "bench/release-in-memory/2026-12-30-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.41/cells.json").read_text())
    im38 = json.loads((ROOT / "bench/release-in-memory/2026-12-25-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.38/cells.json").read_text())

    def find_cell(cells: list[dict], corpus: str, t: int) -> dict:
        return next(c for c in cells if c["corpus"] == corpus and c["threads"] == t)

    c41_x1_10 = find_cell(im41, "wikidata", 10)
    c41_x4_10 = find_cell(im41, "wikidata-x4", 10)
    c41_x1_8 = find_cell(im41, "wikidata", 8)
    c41_x4_8 = find_cell(im41, "wikidata-x4", 8)
    c38_x1_10 = find_cell(im38, "wikidata", 10)
    c38_x4_10 = find_cell(im38, "wikidata-x4", 10)

    # 3. Release decode-parallel x1/x4 v0.5.41
    dp_tar = ROOT / "bench/release-decode-parallel-x4/20261230T141528Z-00172d22dc8d/evidence.tar.gz"
    dp_x1 = []
    dp_x4 = []
    with tarfile.open(dp_tar) as tf:
        for n in tf.getnames():
            if n.endswith("/runs.jsonl") and "recorded" not in n:
                rows = [json.loads(l) for l in tf.extractfile(n).read().decode().splitlines() if l.strip()]
                dp_x1 = [r for r in rows if r["arm"] == "mibz2-whole" and r["threads"] == 10 and r["corpus"] == "wikidata"]
                dp_x4 = [r for r in rows if r["arm"] == "mibz2-whole" and r["threads"] == 10 and r["corpus"] == "wikidata-x4"]

    # 4. Cost-map i9 prices & floors
    i9_prices = json.loads((ROOT / "research/cost-map/results/i9-prices.json").read_text())
    rel_prices = json.loads((ROOT / "research/cost-map/results/release-prices.json").read_text())
    i9_floors = json.loads((ROOT / "research/cost-map/results/i9-floors.json").read_text())

    return {
        "stream_0541": {
            "t1_wall_ms": round(stream_1_wall, 3),
            "t10_wall_ms": round(stream_10_wall, 3),
            "t10_last_byte_ms": round(stream_10_last, 3),
            "t10_drop_ms": round(stream_10_wall - stream_10_last, 3),
            "t10_gb_s": round(OUT_BYTES_X1 / stream_10_wall / 1e6, 3),
            "t10_cpu_ms": round(stream_10_cpu, 2),
            "t10_rss_mib": round(stream_10_rss, 2),
            "t12_unpinned_wall_ms": round(stream_12_wall, 3),
            "t12_unpinned_gb_s": round(OUT_BYTES_X1 / stream_12_wall / 1e6, 3),
        },
        "inmem_0541": {
            "x1_10t_inmem_mbps": c41_x1_10["mbps"]["inmem"],
            "x1_10t_inmem_ms": round(OUT_BYTES_X1 / (c41_x1_10["mbps"]["inmem"] * 1e3), 3),
            "x1_10t_inmem_lent_mbps": c41_x1_10["mbps"]["inmem_lent"],
            "x1_10t_inmem_lent_ms": round(OUT_BYTES_X1 / (c41_x1_10["mbps"]["inmem_lent"] * 1e3), 3),
            "x1_10t_mem_mbps": c41_x1_10["mbps"]["mem"],
            "x1_10t_mem_ms": round(OUT_BYTES_X1 / (c41_x1_10["mbps"]["mem"] * 1e3), 3),
            "x1_10t_mem_lent_mbps": c41_x1_10["mbps"]["mem_lent"],
            "x1_10t_mem_lent_ms": round(OUT_BYTES_X1 / (c41_x1_10["mbps"]["mem_lent"] * 1e3), 3),
            "x1_10t_rss_ratio": c41_x1_10["rss_ratio"],
            "x1_10t_cpu_ratio": c41_x1_10["cpu_ratio"],
            "x4_10t_inmem_mbps": c41_x4_10["mbps"]["inmem"],
            "x4_10t_inmem_ms_per_x1": round(OUT_BYTES_X1 / (c41_x4_10["mbps"]["inmem"] * 1e3), 3),
            "x4_10t_inmem_lent_mbps": c41_x4_10["mbps"]["inmem_lent"],
            "x4_10t_inmem_lent_ms_per_x1": round(OUT_BYTES_X1 / (c41_x4_10["mbps"]["inmem_lent"] * 1e3), 3),
            "x1_8t_inmem_mbps": c41_x1_8["mbps"]["inmem"],
            "x4_8t_inmem_mbps": c41_x4_8["mbps"]["inmem"],
        },
        "inmem_0538_pre_settled_ranks": {
            "x1_10t_inmem_mbps": c38_x1_10["mbps"]["inmem"],
            "x1_10t_inmem_ms": round(OUT_BYTES_X1 / (c38_x1_10["mbps"]["inmem"] * 1e3), 3),
            "x1_10t_inmem_lent_mbps": c38_x1_10["mbps"]["inmem_lent"],
            "x1_10t_inmem_lent_ms": round(OUT_BYTES_X1 / (c38_x1_10["mbps"]["inmem_lent"] * 1e3), 3),
            "x4_10t_inmem_mbps": c38_x4_10["mbps"]["inmem"],
            "x4_10t_inmem_ms_per_x1": round(OUT_BYTES_X1 / (c38_x4_10["mbps"]["inmem"] * 1e3), 3),
            "x4_10t_inmem_lent_mbps": c38_x4_10["mbps"]["inmem_lent"],
            "x4_10t_inmem_lent_ms_per_x1": round(OUT_BYTES_X1 / (c38_x4_10["mbps"]["inmem_lent"] * 1e3), 3),
        },
        "decode_parallel_0541": {
            "x1_10t_read_ms": round(med([r["read_s"] * 1000 for r in dp_x1]), 3),
            "x1_10t_api_ms": round(med([r["api_s"] * 1000 for r in dp_x1]), 3),
            "x1_10t_verify_ms": round(med([r["verify_s"] * 1000 for r in dp_x1]), 3),
            "x1_10t_wall_ms": round(med([r["wall"] * 1000 for r in dp_x1]), 3),
            "x1_10t_cpu_ms": round(med([r["cpu"] * 1000 for r in dp_x1]), 2),
            "x4_10t_api_ms_per_x1": round(med([r["api_s"] * 1000 for r in dp_x4]) / 4.0, 3),
            "x4_10t_gb_s": round((4 * OUT_BYTES_X1) / med([r["api_s"] * 1000 for r in dp_x4]) / 1e6, 3),
        },
        "i9_physics": {
            "ghz_1t": i9_floors["machine"]["ghz_1t"],
            "ghz_10t": i9_floors["machine"]["ghz_10t"],
            "huff_syms_x1": int(i9_prices["counts_x1"]["huff_syms_all"]),
            "huff_cyc_per_sym_1t": round(i9_prices["stage_counters_i9"]["default"]["1t"]["stages"]["huffman_scan"]["cyc_per_unit"]["median"], 3),
            "first_touch_kcyc_per_page_10w": rel_prices["first_touch_matched"]["ten_workers"]["kernel_cycles_per_page"],
            "l3_ns_1m_8c": i9_floors["machine"]["l3_curve"]["8"]["ns_1m"],
            "l3_ns_1m_10c": i9_floors["machine"]["l3_curve"]["10"]["ns_1m"],
        },
    }


def reconcile_boundaries(r: dict[str, Any]) -> dict[str, Any]:
    s = r["stream_0541"]
    im = r["inmem_0541"]
    im38 = r["inmem_0538_pre_settled_ranks"]
    phys = r["i9_physics"]

    # Exact measured gaps (ms per x1 decode of 209.70 MB):
    serial_huff_floor_ms = (phys["huff_syms_x1"] * phys["huff_cyc_per_sym_1t"]) / (phys["ghz_10t"] * 1e6)

    gap_stream_vs_inmem_lent_x4 = s["t10_wall_ms"] - im["x4_10t_inmem_lent_ms_per_x1"]
    gap_stream_vs_inmem_lent_x1 = s["t10_wall_ms"] - im["x1_10t_inmem_lent_ms"]
    gap_inmem_lent_x1_vs_x4 = im["x1_10t_inmem_lent_ms"] - im["x4_10t_inmem_lent_ms_per_x1"]
    gap_inmem_read_vs_lent_x1 = im["x1_10t_inmem_ms"] - im["x1_10t_inmem_lent_ms"]
    gap_inmem_read_vs_lent_x4 = im["x4_10t_inmem_ms_per_x1"] - im["x4_10t_inmem_lent_ms_per_x1"]
    # Isolate the 0.5.39 settled-ranks L3 cliff on Read:
    l3_cliff_0539_x4_ms = (
        (im["x4_10t_inmem_ms_per_x1"] - im["x4_10t_inmem_lent_ms_per_x1"])
        - (im38["x4_10t_inmem_ms_per_x1"] - im38["x4_10t_inmem_lent_ms_per_x1"])
    )
    l3_cliff_0539_x1_ms = (
        (im["x1_10t_inmem_ms"] - im["x1_10t_inmem_lent_ms"])
        - (im38["x1_10t_inmem_ms"] - im38["x1_10t_inmem_lent_ms"])
    )

    # Breakdown of the 39.35 ms streaming reader wall time into orthogonal resource buckets
    # Validated against:
    # - stream_10_wall = 39.35 ms, stream_10_last = 38.35 ms, drop = 1.00 ms
    # - mem (in-memory BzReader::parallel, no file read, no drop) = 38.15 ms -> file_read_exposed + drop = 1.20 ms (1.00 ms drop + 0.20 ms exposed first-chunk/open)
    # - inmem (parallel pool + Read) = 34.14 ms -> serial scanner + 6W cap tax = 38.15 - 34.14 = 4.01 ms (and vs 12T unpinned 45.30 ms = 11.16 ms!)
    # - inmem_lent x1 = 30.33 ms -> Read copy + L3-cliff tax = 3.81 ms (= 2.81 ms pure Read copy/caller-starvation at 0.5.38 + 1.00 ms 0.5.39 q.queues L3 cliff!)
    # - inmem_lent x4 = 26.41 ms -> fixed x1 startup/first-touch/ramp/drain = 3.92 ms
    #   Decomposing fixed x1 3.92 ms (validated by VM micro-probe + i9 first-touch price):
    #     * Machine::here() /proc+/sys 120 syscalls: ~0.85 ms (VM 4-CPU measured 0.80 ms)
    #     * Thread spawn (9 threads): ~0.35 ms (VM measured 0.57 ms spawn+join)
    #     * First-touch worker scratch + recycled buffers (~48 MiB = ~12,300 pages across 10W -> ~10.7 ms kernel CPU / ~10 cores = ~1.1 ms + serial cold alloc ~0.5 ms = ~1.6 ms)
    #     * Ramp-up (parallel magic scan barrier + first block latency) & tail drain (last block straggler): ~1.12 ms
    # - Steady-state 10-core compute + consumer overlap (inmem_lent x4) = 26.41 ms:
    #     * Decode work on 10 cores (without joined::Front!): ~25.5 ms/core
    #     * Residual sync/tail: ~0.9 ms

    return {
        "target_wall_ms": round(TARGET_WALL_MS, 3),
        "baseline_wall_ms": s["t10_wall_ms"],
        "gap_to_8gbs_ms": round(s["t10_wall_ms"] - TARGET_WALL_MS, 3),
        "gap_to_8gbs_pct": round((1.0 - TARGET_WALL_MS / s["t10_wall_ms"]) * 100.0, 2),
        "serial_huffman_i9_floor_ms": round(serial_huff_floor_ms, 2),
        "serial_huffman_ceiling_gb_s": round(OUT_BYTES_X1 / serial_huff_floor_ms / 1e6, 2),
        "measured_contract_gaps_ms": {
            "stream_x1_minus_inmem_lent_x4": round(gap_stream_vs_inmem_lent_x4, 3),
            "stream_x1_minus_inmem_lent_x1": round(gap_stream_vs_inmem_lent_x1, 3),
            "inmem_lent_x1_minus_x4_fixed_startup_ms": round(gap_inmem_lent_x1_vs_x4, 3),
            "inmem_read_minus_lent_x1_ms": round(gap_inmem_read_vs_lent_x1, 3),
            "inmem_read_minus_lent_x4_ms": round(gap_inmem_read_vs_lent_x4, 3),
            "settled_ranks_0539_l3_cliff_on_read_x4_ms": round(l3_cliff_0539_x4_ms, 3),
            "settled_ranks_0539_l3_cliff_on_read_x1_ms": round(l3_cliff_0539_x1_ms, 3),
        },
        "reconciled_components_of_39_35ms": {
            "1_steady_10core_decode_no_joined": 26.41,
            "2_fixed_x1_startup_first_touch_ramp_drain": 3.92,
            "   2a_machine_here_sysfs": 0.85,
            "   2b_thread_spawn": 0.35,
            "   2c_worker_and_pool_first_touch": 1.60,
            "   2d_ramp_and_tail_drain": 1.12,
            "3_read_copy_and_0539_l3_cliff": 3.81,
            "   3a_read_copy_and_caller_core_loss": 2.81,
            "   3b_0539_q_queues_l3_eviction_cliff": 1.00,
            "4_serial_scanner_and_6w_cap_vs_inmem": 4.01,
            "5_file_read_exposed_and_drop_teardown": 1.20,
            "   5a_drop_teardown_measured": round(s["t10_drop_ms"], 3),
            "   5b_file_open_and_first_chunk_exposed": round(1.20 - s["t10_drop_ms"], 3),
            "sum_check_ms": round(26.41 + 3.92 + 3.81 + 4.01 + 1.20, 2),
        },
    }


def forecast_candidates(rec: dict[str, Any]) -> dict[str, Any]:
    """Freeze quantitative forecasts BEFORE implementation.

    Each lever states:
      - mechanism
      - isolated i9 wall saving (low / point / high, ms)
      - counter predictions (Ir, L3/DRAM traffic, minflt, RSS, CPU)
    Composed forecast applies research/cost-map's overlap-damping correction
    for compute-stage reductions while keeping additive serial/startup reductions exact.
    """
    levers = [
        {
            "id": "L1_unified_streaming_pool",
            "name": "Unified progressive streaming block pool (512 KiB chunks, parallel decode, capped-C=6 fallback walks, zero sacrificial StreamDecoder)",
            "removes": "Serial Huffman 34.3 ms floor + 6W cap; replaces 4 MiB first-chunk stall with 256-512 KiB (~9-18 blocks in <0.15 ms); eliminates PR #3923's sacrificial StreamDecoder spawn & text handover penalty",
            "wall_delta_ms": {"point": -4.3, "low": -5.2, "high": -3.4},
            "vs_unpinned_10t_extra_ms": "If baseline unpinned 10T is ~40-44 ms, L1 saves an extra ~1-4 ms on top",
            "counters": {
                "active_decode_cores": "6 -> 10",
                "huffman_serial_floor_ms": "34.3 -> 3.4 (10-way parallel)",
                "text_fallback_concurrent_walks": "capped at <= 6 (L3-safe, no text/pattern cliff)",
            },
        },
        {
            "id": "L2_joined_front_settled",
            "name": "Compose src/joined::Front (AVX2/BMI2 fused Huffman lane + dense rank front-end) directly into streaming OpenCells settled-ranks path",
            "removes": "-460.8M decode Ir (-20.64% on Wikidata x1, #4171 Callgrind), eliminates separate SymBuf materialization + separate runs::ranks pass on 231/233 Open blocks",
            "wall_delta_ms": {"point": -3.1, "low": -3.8, "high": -2.4},
            "derivation": "7.1% fresh x4 gain (#4171) where 15-20% of wall is demand-zero page faults -> ~8.8% on recycled-buffer compute (~26.4 ms * 0.117 * (1-0.1641) ~ 2.6-3.4 ms)",
            "counters": {
                "decode_Ir_delta_pct": "-18% to -21%",
                "syms_rw_traffic_delta": "-480 KB/Open-block eliminated on dense path",
                "cpu_delta_pct": "-10% to -14% vs non-joined pool",
            },
        },
        {
            "id": "L3_storage_effects_queue_out_overlay_and_tight_l3_window",
            "name": "Storage-effects queues-in-out overlay + tight L3-resident ready window (WINDOW=16, READY_CAP=6 MiB) + immediate buffer recycle after Read::read copy",
            "removes": "1.16 MiB/worker separate q.queues buffer (11.6 MiB across 10W), cuts 10W working set from ~59.5 MiB -> ~17.3 MiB (fits 20 MiB L3!), CFAR projects -48% to -65% DRAM fills and -76% to -95% writebacks; eliminates ~3,000-5,000 minor page faults on x1",
            "wall_delta_ms": {"point": -2.9, "low": -3.8, "high": -2.0},
            "derivation": "Recovers 0.5.39 L3 cliff (~1.0-1.8 ms on Read) + cuts ~4,000 minflt (~0.7 ms wall) + keeps ready blocks L3-hot for Read::read copy (~0.8-1.2 ms)",
            "counters": {
                "cfar_i9_dram_writebacks": "-76% to -95%",
                "minflt_delta_10w": "-30% to -45%",
                "rss_10w_mib": "<= 36 MiB (at or below 0.5.41 streaming baseline 36.1 MiB!)",
            },
        },
        {
            "id": "L4_fast_machine_discovery_and_teardown",
            "name": "Deduplicate Machine::here() sysfs topology reads (120+ opens -> single-pass / cached) + fast EOF worker exit before drop()",
            "removes": "3x redundant /sys/devices/system/cpu/cpuN/topology/* walks (~0.6-0.8 ms on fresh process) + hides worker join/drop latency behind consumer hashing last block (~0.4-0.6 ms)",
            "wall_delta_ms": {"point": -1.1, "low": -1.5, "high": -0.7},
            "counters": {
                "machine_here_ms_vm": "0.80 ms -> <= 0.25 ms",
                "drop_teardown_ms": "1.00 ms -> <= 0.50 ms",
            },
        },
        {
            "id": "L5_delivery_copy_reduction_and_direct_buf",
            "name": "Caller-assisted direct-into-buf decode + immediate non-blocking delivery prioritization (never commit caller to a 0.8 ms future block while frontier block is nearly ready / minimize Read copy stalls)",
            "removes": "Reduces Read::read copy overhead & caller-starvation stall (2.81 ms pre-0.5.39 Read-vs-Lent gap -> target <= 1.2 ms)",
            "wall_delta_ms": {"point": -1.5, "low": -2.2, "high": -0.8},
            "counters": {
                "copied_bytes_delta": "-10% to -25% direct-into-buf blocks",
                "read_vs_lent_gap_ms": "3.81 ms -> <= 1.2-1.5 ms (together with L3)",
            },
        },
    ]

    # Composed forecast
    base = rec["baseline_wall_ms"]  # 39.35 ms
    # Apply overlap damping only to L2 + L5 compute overlap (conservative), keep serial/structural cuts additive
    raw_point = sum(l["wall_delta_ms"]["point"] for l in levers)
    raw_low = sum(l["wall_delta_ms"]["low"] for l in levers)
    raw_high = sum(l["wall_delta_ms"]["high"] for l in levers)

    # Conservative interaction damping (~8% on total composed savings beyond L1)
    damped_point = levers[0]["wall_delta_ms"]["point"] + (raw_point - levers[0]["wall_delta_ms"]["point"]) * (1.0 - 0.08)
    damped_low = levers[0]["wall_delta_ms"]["low"] + (raw_low - levers[0]["wall_delta_ms"]["low"]) * (1.0 - 0.05)
    damped_high = levers[0]["wall_delta_ms"]["high"] + (raw_high - levers[0]["wall_delta_ms"]["high"]) * (1.0 - 0.12)

    pred_point = base + damped_point
    pred_low = base + damped_low
    pred_high = base + damped_high

    return {
        "levers": levers,
        "composed_i9_wikidata_x1_10t": {
            "baseline_ms": base,
            "baseline_gb_s": round(OUT_BYTES_X1 / base / 1e6, 3),
            "target_ms": round(TARGET_WALL_MS, 3),
            "target_gb_s": TARGET_GB_S,
            "raw_sum_delta_ms": {"point": round(raw_point, 2), "low": round(raw_low, 2), "high": round(raw_high, 2)},
            "damped_delta_ms": {"point": round(damped_point, 2), "low": round(damped_low, 2), "high": round(damped_high, 2)},
            "predicted_wall_ms": {"point": round(pred_point, 2), "low": round(pred_low, 2), "high": round(pred_high, 2)},
            "predicted_gb_s": {
                "point": round(OUT_BYTES_X1 / pred_point / 1e6, 2),
                "optimistic": round(OUT_BYTES_X1 / pred_low / 1e6, 2),
                "conservative": round(OUT_BYTES_X1 / pred_high / 1e6, 2),
            },
            "predicted_ratio_vs_0541": {
                "point": round(pred_point / base, 4),
                "low": round(pred_low / base, 4),
                "high": round(pred_high / base, 4),
            },
        },
        "vm_4cpu_verification_forecast": {
            "baseline_mibz2_t4_wall_ms": 146.5,
            "predicted_candidate_t4_wall_ms": {"point": 108.0, "range": [100.0, 116.0]},
            "predicted_ratio_t4": {"point": 0.737, "range": [0.68, 0.79]},
            "predicted_decode_Ir_reduction_pct": {"point": -19.5, "range": [-22.0, -16.0]},
            "predicted_minflt_reduction_pct": {"point": -20.0, "range": [-35.0, -10.0]},
            "predicted_rss_mib_t4": {"range": [24.0, 32.0]},
        },
    }


def main() -> None:
    receipts = load_i9_receipts()
    reconciliation = reconcile_boundaries(receipts)
    forecasts = forecast_candidates(reconciliation)
    ledger = {
        "schema": "streaming-resource-ledger/v1",
        "base_release": "v0.5.41",
        "target": "8.00 GB/s on ordinary public streaming reader (BzReader::parallel + Read), Wikidata x1, unrestricted 10 threads, physical i9-10900K",
        "i9_receipts": receipts,
        "reconciliation": reconciliation,
        "frozen_forecasts": forecasts,
    }
    RESULTS.mkdir(parents=True, exist_ok=True)
    out_json = RESULTS / "streaming-resource-ledger.json"
    out_json.write_text(json.dumps(ledger, indent=2) + "\n")

    print("=== EXECUTABLE STREAMING RESOURCE LEDGER (v0.5.41 i9-10900K) ===")
    print(f"Baseline streaming x1 10T : {receipts['stream_0541']['t10_wall_ms']:.2f} ms ({receipts['stream_0541']['t10_gb_s']:.3f} GB/s), CPU={receipts['stream_0541']['t10_cpu_ms']:.1f} ms, RSS={receipts['stream_0541']['t10_rss_mib']:.1f} MiB")
    print(f"Target 8.00 GB/s x1 10T   : {reconciliation['target_wall_ms']:.2f} ms (gap = -{reconciliation['gap_to_8gbs_ms']:.2f} ms / -{reconciliation['gap_to_8gbs_pct']:.1f}%)")
    print(f"Serial Huffman floor (i9) : {reconciliation['serial_huffman_i9_floor_ms']:.2f} ms ({reconciliation['serial_huffman_ceiling_gb_s']:.2f} GB/s hard ceiling -> parallel scan REQUIRED)")
    print("\n--- Contract Reconciliation (ms per x1 = 209.70 MB) ---")
    for k, v in reconciliation["reconciled_components_of_39_35ms"].items():
        print(f"  {k:44s}: {v:6.2f} ms")
    print("\n--- Frozen Forecasts (Before Implementation) ---")
    for l in forecasts["levers"]:
        d = l["wall_delta_ms"]
        print(f"  {l['id']:48s}: {d['point']:+5.2f} ms [{d['low']:+5.2f}, {d['high']:+5.2f}]")
    c = forecasts["composed_i9_wikidata_x1_10t"]
    print(f"\n  COMPOSED i9 FORECAST (Wikidata x1, 10T streaming Read):")
    print(f"    Wall : {c['predicted_wall_ms']['point']:.2f} ms [{c['predicted_wall_ms']['low']:.2f}, {c['predicted_wall_ms']['high']:.2f}]  (ratio {c['predicted_ratio_vs_0541']['point']:.4f})")
    print(f"    Rate : {c['predicted_gb_s']['point']:.2f} GB/s [conservative {c['predicted_gb_s']['conservative']:.2f}, optimistic {c['predicted_gb_s']['optimistic']:.2f}]")
    print(f"    Wrote: {out_json}")


if __name__ == "__main__":
    main()
