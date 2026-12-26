#!/usr/bin/env python3
"""Unified whole-call pricing model for fresh v0.5.38 decode_parallel on i9-10900K (10T).

Zero external dependencies. Reads only pinned local snapshots in ./data/ and
../../cost-map/results/. Does NOT fit coefficients to held-out validation rows.
"""

from __future__ import annotations

import csv
import json
from dataclasses import dataclass, asdict
from pathlib import Path
from typing import Dict, List, Tuple

ROOT = Path(__file__).resolve().parent
DATA = ROOT / "data"

# Primary objective: public Rust decode_parallel, fresh contiguous output,
# Wikidata x4 (838,800,784 B = 204,786 4-KiB pages, 932 Open + 792 small blocks),
# 10 unrestricted threads on i9-10900K (20 MiB inclusive L3, 33.9 GB/s IMC peak).
X4_BYTES = 838_800_784
X4_OUTPUT_PAGES = 204_786
X4_OPEN_BLOCKS = 932
X4_SMALL_BLOCKS = 792
X4_API_0538_MS = 125.77
TARGET_10GBS_MS = X4_BYTES / 10e9 * 1000.0  # 83.880 ms
GAP_MS = X4_API_0538_MS - TARGET_10GBS_MS   # 41.890 ms

# Hardware & DRAM roofline parameters (from archived i9 measurements)
DRAM_PEAK_GBS = 33.9          # i9-10900K measured STREAM/peak (0.5.35 E2 record)
DRAM_0535_BB = 4.121          # uncore_imc 3.457 GB / 0.8388 GB (0.5.35 insitu-10)
DRAM_0535_SUSTAINED_GBS = 25.45  # 75.1% of peak
DRAM_FLOOR_BB = 1.407         # fresh output (1.05 R + 4.12 W KiB/page) + input
GHZ_10T = 4.89                # i9-10900K sustained all-core clock at 10T

# Page-fault micro-parameters (from fresh-output-pay-once/data/i9-observations.json)
FAULT_SYS_US = 1.142          # fitted kernel time per fault (output-reuse BSW vs 0)
FAULT_CYCLES_INCALL = 5308.0  # perf cycles:k per fault inside decode_parallel
FAULT_CYCLES_PACED = 4270.0   # perf cycles:k per fault in paced 10W micro-benchmark
USER_FRESH_CYC_PAGE = 1053.0  # user write cycles per just-zeroed 4 KiB page
USER_POP_CYC_PAGE = 2133.0    # user write cycles per populated 4 KiB page (RFO)
RFO_PENALTY_US_PAGE = 0.291   # fitted populated-minus-fresh user time per page
SCRATCH_FREE_US_PAGE = 0.17   # [0.15, 0.20] caller serial munmap/free per page
SCRATCH_FREE_SERIAL_MS = (2.04, 2.22, 2.40)  # lo, central, hi (serial_gap.py x4)
SCRATCH_PAGES_X4_I9 = (13_666, 14_300, 15_000)  # i9 minflt-output vs VM census


@dataclass(frozen=True)
class ConcurrencyLaw:
    """Two-parameter scaling law measured across all 9 parallel releases (170.77 -> 125.77 ms):

        api_s(x) = T_fixed + (x * C_body_x1) / eta_par
        call_cpu(x) = C_0 + x * C_body_x1
    """
    eta_par: float            # marginal parallel cores (x4-x1 slope across 9 releases)
    eta_par_lo: float
    eta_par_hi: float
    t_fixed_ms: float         # 0.5.38 fixed call overhead (serial + one-time parallel)
    t_fixed_lo: float
    t_fixed_hi: float
    c0_core_ms: float         # 0.5.38 one-time call CPU (spawn/init + scratch faults + free)
    serial_fixed_ms: float    # portion of t_fixed running serially (free + spawn/join/drain)
    c_body_x1_0538: float     # 0.5.38 marginal call_cpu per x1 Wikidata copy


def fit_concurrency_law() -> Tuple[ConcurrencyLaw, List[Dict]]:
    """Derive exact x1->x4 marginal concurrency across all 9 parallel releases."""
    traj = json.loads((DATA / "release-trajectory.json").read_text())["releases"]
    # First entry (c6819793) predates the parallel direct architecture (conc=7.45).
    rows = []
    for r in traj:
        x1, x4 = r["x1_10t"], r["x4_10t"]
        dc_per_x1 = (x4["call_cpu_med_ms"] - x1["call_cpu_med_ms"]) / 3.0
        da_per_x1 = (x4["api_med_ms"] - x1["api_med_ms"]) / 3.0
        eta = dc_per_x1 / da_per_x1
        c0 = x1["call_cpu_med_ms"] - dc_per_x1
        t0 = x1["api_med_ms"] - da_per_x1
        rows.append({
            "bundle": r["bundle"],
            "x1_api_ms": x1["api_med_ms"],
            "x4_api_ms": x4["api_med_ms"],
            "x1_call_cpu_ms": x1["call_cpu_med_ms"],
            "x4_call_cpu_ms": x4["call_cpu_med_ms"],
            "dc_per_x1": round(dc_per_x1, 2),
            "da_per_x1": round(da_per_x1, 3),
            "eta_par": round(eta, 4),
            "c0_core_ms": round(c0, 2),
            "t_fixed_ms": round(t0, 3),
        })

    par_rows = rows[1:]  # 9 direct-parallel releases (170.77 -> 125.77 ms)
    etas = [r["eta_par"] for r in par_rows]
    latest = par_rows[-1]  # v0.5.38 (004d9c30)
    law = ConcurrencyLaw(
        eta_par=round(sum(etas) / len(etas), 4),
        eta_par_lo=round(min(etas), 4),
        eta_par_hi=round(max(etas), 4),
        t_fixed_ms=latest["t_fixed_ms"],
        t_fixed_lo=min(r["t_fixed_ms"] for r in par_rows[-4:]),
        t_fixed_hi=max(r["t_fixed_ms"] for r in par_rows[-4:]),
        c0_core_ms=latest["c0_core_ms"],
        serial_fixed_ms=round(latest["t_fixed_ms"] - (SCRATCH_PAGES_X4_I9[1] * FAULT_SYS_US / 1000.0) / 9.94, 3),
        c_body_x1_0538=latest["dc_per_x1"],
    )
    return law, rows


def stage_table_0538() -> List[Dict]:
    """Reconciled 0.5.38 x4 10T fresh decode_parallel stage budget (core-ms).

    Each stage carries [lo, central, hi] core-ms, evidence basis, and whether it
    is user CPU, kernel CPU, or fixed one-time overhead.
    """
    return [
        {"stage": "magic_scan",          "lo": 14.4,  "mid": 18.0,  "hi": 23.9,  "kind": "user_par",   "basis": "0.5.33 stage-counters 23.9; atlas-magic-avx2 after 0.5.33"},
        {"stage": "huffman_scan",        "lo": 139.0, "mid": 142.6, "hi": 152.0, "kind": "user_par",   "basis": "0.5.33 stage-counters 142.6; huff.rs unchanged; 7 cyc/lookup chain"},
        {"stage": "mtf_pass1_fused",     "lo": 158.0, "mid": 162.7, "hi": 168.0, "kind": "user_par",   "basis": "0.5.35 (268.0) minus #3940 front-ranks i9 delta (-105.3 core-ms)"},
        {"stage": "induction_arena_seal","lo": 160.0, "mid": 175.0, "hi": 190.0, "kind": "user_par",   "basis": "0.5.33 212.8 -> V6b/BM8; uc-int 155-181; par_fused 191.4"},
        {"stage": "wiring_and_edit",     "lo": 75.0,  "mid": 81.7,  "hi": 86.0,  "kind": "user_par",   "basis": "0.5.33 direct scalar wire 81.7 (par_fused is 55.3); includes cold-tail stall"},
        {"stage": "chase_12lane",        "lo": 120.0, "mid": 145.0, "hi": 160.0, "kind": "user_par",   "basis": "0.5.33 170.6; par_fused 152.3; uc-int derived 116.8 (unmeasured on 0.5.38)"},
        {"stage": "spelling_user",       "lo": 155.0, "mid": 168.0, "hi": 182.0, "kind": "user_par",   "basis": "0.5.33 (444.6-251=193.6) -> long_visit 8.7 ns; 126 loop + 42 fresh-line write"},
        {"stage": "rle1_crc_scan",       "lo": 58.0,  "mid": 65.5,  "hi": 70.0,  "kind": "user_par",   "basis": "0.5.33 rle1 14.6 + crc 51.1 (0.043-0.061 ns/B)"},
        {"stage": "tape_memset_other",   "lo": 14.0,  "mid": 19.5,  "hi": 25.0,  "kind": "user_par",   "basis": "0.5.33 excl. 44.1 ms free bug; includes 153.6 MB page-tape memset (~10-13 core-ms)"},
        {"stage": "kernel_output_faults","lo": 222.0, "mid": 233.9, "hi": 240.0, "kind": "kernel_par", "basis": "204,786 pages x 1.142 us (in-call 5308 cyc = 222.2; fit = 233.9)"},
        {"stage": "kernel_scratch_fault","lo": 14.3,  "mid": 16.3,  "hi": 17.1,  "kind": "kernel_fix", "basis": "13,666-15,000 non-output faults x 1.142 us (one-time per call)"},
        {"stage": "serial_free_spawn",   "lo": 4.0,   "mid": 4.7,   "hi": 5.3,   "kind": "serial_fix", "basis": "scratch free 2.04-2.40 ms + thread spawn/join/drain ~2.4 ms"},
    ]


def check_stage_closure(stages: List[Dict], law: ConcurrencyLaw) -> Dict:
    """Reconcile bottom-up stage sum with top-down measured 0.5.38 call_cpu and api_s."""
    user_mid = sum(s["mid"] for s in stages if s["kind"] == "user_par")
    user_lo = sum(s["lo"] for s in stages if s["kind"] == "user_par")
    user_hi = sum(s["hi"] for s in stages if s["kind"] == "user_par")
    kern_out = next(s["mid"] for s in stages if s["stage"] == "kernel_output_faults")
    kern_scr = next(s["mid"] for s in stages if s["stage"] == "kernel_scratch_fault")
    ser_fix = next(s["mid"] for s in stages if s["stage"] == "serial_free_spawn")

    meas_call_cpu_x4 = 1208.3
    meas_body_x4 = law.c_body_x1_0538 * 4.0
    bu_total_cpu = user_mid + kern_out + kern_scr + ser_fix
    bu_api_ms = ser_fix + (user_mid + kern_out + kern_scr) / law.eta_par
    unattributed_core_ms = bu_total_cpu - meas_call_cpu_x4
    return {
        "user_par_sum_core_ms": {"lo": round(user_lo, 1), "mid": round(user_mid, 1), "hi": round(user_hi, 1)},
        "kernel_output_core_ms": kern_out,
        "kernel_scratch_core_ms": kern_scr,
        "serial_fixed_ms": ser_fix,
        "bottom_up_total_core_ms": round(bu_total_cpu, 1),
        "measured_0538_call_cpu_core_ms": meas_call_cpu_x4,
        "measured_0538_body_4x_core_ms": round(meas_body_x4, 1),
        "residual_core_ms": round(unattributed_core_ms, 1),
        "residual_pct": round(100.0 * unattributed_core_ms / meas_call_cpu_x4, 2),
        "bottom_up_api_ms": round(bu_api_ms, 2),
        "measured_0538_api_ms": X4_API_0538_MS,
        "api_residual_ms": round(bu_api_ms - X4_API_0538_MS, 2),
        "note": (
            "The +23.7 core-ms (+2.0%) bottom-up residual is NOT fudged away: it sits inside "
            "the unmeasured 0.5.33->0.5.38 shift in chase_12lane [120,160] and induction [160,190]."
        ),
    }


def dram_wall_floor_ms(bytes_per_byte: float, peak_util: float = 1.0) -> float:
    """DRAM bandwidth lower bound on x4 wall time (ms)."""
    bw = DRAM_PEAK_GBS * peak_util
    return (X4_BYTES * bytes_per_byte) / (bw * 1e9) * 1000.0


def predict_fault_contention_factor(target_wall_ms: float, base_wall_ms: float = X4_API_0538_MS) -> Tuple[float, float]:
    """Bounds on extra kernel fault cycles when output pages clear faster.

    Holding 4 KiB pages fixed while speeding up user stages raises faults/sec
    and DRAM rate proportionally to base_wall/target_wall.
    From fresh-output-pay-once/LEDGER.md and contended-first-touch:
      - paced 10W: 4270 cyc/fault; in-call: 5308 cyc/fault (+1038 cyc)
      - micro coupling: +65 to +158 cyc/fault per GB/s of DRAM rate
      At 0.5.35 (137.8 ms), base fault+DRAM is 25.45 GB/s. Speeding to 83.88 ms
      without cutting traffic raises rate by ~1.5x (if traffic unchanged), adding
      ~250-1000 cyc/fault = ~1.0-4.2 ms wall if unmitigated.
    Returns (lo_ms_penalty, hi_ms_penalty).
    """
    if target_wall_ms >= base_wall_ms:
        return (0.0, 0.0)
    ratio = base_wall_ms / target_wall_ms
    # Assume 0% to 50% of the excess contention slope transfers from micro to call
    delta_gbs = 25.45 * (ratio - 1.0)
    extra_cyc_lo = 0.0  # optimistic: no additional contention penalty
    extra_cyc_hi = 65.0 * delta_gbs  # lower end of micro coupling (+65 cyc/(GB/s))
    lo_ms = X4_OUTPUT_PAGES * extra_cyc_lo / (GHZ_10T * 1e9) * 1000.0 / 9.94
    hi_ms = X4_OUTPUT_PAGES * extra_cyc_hi / (GHZ_10T * 1e9) * 1000.0 / 9.94
    return (round(lo_ms, 2), round(hi_ms, 2))


def census_summary() -> Dict:
    """Exact E0 census comparison across x1-train, x1-held, and distinct-119."""
    def load(fn: str) -> List[Dict]:
        with open(DATA / fn) as f:
            return list(csv.DictReader(f, delimiter="\t"))

    x1 = load("base-x1-all.tsv")
    dist = load("base-distinct-all.tsv")
    x1_tr = [r for r in x1 if int(r["id"]) < 117]
    x1_ho = [r for r in x1 if int(r["id"]) >= 117]
    dist_tr = [r for r in dist if int(r["id"]) % 50 == 0]
    dist_ho = [r for r in dist if int(r["id"]) % 50 == 25]

    def agg(rows: List[Dict]) -> Dict:
        n = sum(int(r["n"]) for r in rows)
        m = sum(int(r["m"]) for r in rows)
        thin = sum(int(r["thin_runs"]) for r in rows)
        strips = sum(int(r["strips"]) for r in rows)
        lit_v = sum(int(r["lit_visits"]) for r in rows)
        short_v = sum(int(r["short_visits"]) for r in rows)
        long_v = sum(int(r["long_visits"]) for r in rows)
        long_b = sum(int(r["long_bytes"]) for r in rows)
        bands = sum(int(r["bands_max"]) for r in rows)
        return {
            "blocks": len(rows),
            "n_total": n,
            "m_total": m,
            "n_over_m": round(n / m, 3),
            "m_over_n": round(m / n, 4),
            "thin_runs": thin,
            "strips": strips,
            "bands_max": bands,
            "lit_visit_frac": round(lit_v / m, 4),
            "short_visit_frac": round(short_v / m, 4),
            "long_visit_frac": round(long_v / m, 4),
            "long_byte_frac": round(long_b / n, 4),
        }

    return {
        "x1_all": agg(x1),
        "x1_train_lt117": agg(x1_tr),
        "x1_held_ge117": agg(x1_ho),
        "distinct_all": agg(dist),
        "distinct_train": agg(dist_tr),
        "distinct_held": agg(dist_ho),
    }


def contradiction_ledger() -> List[Dict]:
    """Cross-campaign contradictions reconciled without merely fitting coefficients."""
    return [
        {
            "id": "C1",
            "topic": "First-touch cost of fresh output (12.5 vs 25.2 vs 28.1 ms wall)",
            "claims": {
                "compressed_fe_BUDGET": "12.5 ms of critical path (under a table summing to ~967 core-ms)",
                "fresh_output_LEDGER": "252 core-ms kernel (25.2 ms wall @ 10T) gross; 234 core-ms output alone",
                "uc_intermediate_MODEL": "70.2 ms x1 (280.8 core-ms x4 = 59.2 kernel + 11.0 user fresh-line write)",
            },
            "root_cause": (
                "12.5 ms in compressed-front-end comes from release-prices.json first_touch_F_w10_paced, "
                "which is the NET fresh-minus-populated delta (4270+1053-2133 = 3190 cyc/page), NOT the "
                "gross kernel fault cost inside fresh decode_parallel (5308 cyc/page kernel). Subtracting "
                "12.5 ms from 125.77 ms misstates user decoder budget by ~12 ms."
            ),
            "resolution": "Separate gross kernel faults (252 core-ms) from populated RFO penalty (-60 to -86 core-ms) and user fresh-line write (~42-44 core-ms).",
        },
        {
            "id": "C2",
            "topic": "Wiring and chase baseline prices (par_fused vs 10t_direct)",
            "claims": {
                "compressed_fe_BUDGET": "wiring 48-55 core-ms, chase 148-152 core-ms (copied from par_fused_stages)",
                "uc_intermediate_MODEL": "wiring 81.7 core-ms (20.42 x1), chase 116.8 core-ms (29.2 x1 derived)",
                "i9_stage_counters_0533": "10t_direct wiring 81.7 core-ms, chase 170.6 core-ms; 10t_stream wiring 53.6, chase 164",
            },
            "root_cause": (
                "compressed-front-end mixed par_fused (recycled-buffer, pre-V6b) stage shares into fresh "
                "10t_direct, while uc-intermediate derived chase as par_fused_hop*1.12 without confirming "
                "0.5.38's actual 10t_direct counter."
            ),
            "resolution": "Use 81.7 core-ms [75,86] for 10t_direct wiring and keep chase explicitly wide [120,160] core-ms until 0.5.38 stage counters exist.",
        },
        {
            "id": "C3",
            "topic": "x1 CPU -> x4 wall conversion factor (0.388 vs 0.385/0.322 vs 0.402)",
            "claims": {
                "compressed_fe_BUDGET": "cpu/10.3 -> 0.388 ms wall per x1 ms",
                "uc_intermediate_MODEL": "0.385 single / 0.322 composed (kappa = 1 - 0.1641)",
                "nine_release_law": "eta_par = 9.94 +- 0.03 cores -> 0.402 ms wall per x1 ms; T_fixed = 6.62 ms",
            },
            "root_cause": (
                "Single-point c/api ratios omit T_fixed (6.62 ms serial+one-time), and uc-intermediate's "
                "0.322 conflates parallelism with multi-body stack attenuation (c ~ 0.84-0.88). Using "
                "9.94 marginal cores matches all 9 direct-parallel releases within +-0.82 ms max residual."
            ),
            "resolution": "Keep eta_par = 9.94 [9.90, 9.99] separate from T_fixed = 6.62 ms and separate from stack attenuation c = 0.88 (when >=2 unmeasured bodies stack).",
        },
        {
            "id": "C4",
            "topic": "A2 (#4104/#4109) traffic savings and live buffer count",
            "claims": {
                "twm_LEDGER": "A2 cuts -68.6 MB/x4 of 2 MiB DLmw write misses, peak_live_buffers=43, peak_pending_cap 41.06->24.77 MB",
                "fresh_output_replay4": "A2 retraced in 10W shared 20 MiB L3: 11,294 vs 11,239 DRAM lines refetched (+55); pool.c sees 10.5 live buffers",
            },
            "root_cause": (
                "Single-worker Cachegrind sees zero-fill write misses separately from subsequent overwrites, "
                "and 10 threads on a 4-CPU VM queue up to 43 live buffers vs 10.5 on 10 equal-speed cores. "
                "A2 genuinely removes 133.7 MB of memset stores (short-block s.ll swap), NOT cache-line fetches."
            ),
            "resolution": "Price A2 at 0.9-1.3 ms central (0.5-2.0 ms range; PR #4104 hopeful end 2.8 ms = 0.978x unlikely unless buffer bloat matters more on i9).",
        },
        {
            "id": "C5",
            "topic": "LB64 (#4111) Callgrind U vs last-level cache misses and FIUW8 (#4101) overlap",
            "claims": {
                "pr4111_forecast": "lb64/b2v9 Callgrind U = 0.9834/0.9862 -> -1.1 ms wall (0.60x guess)",
                "counts_pr4111_raw": "lb64/b2v9 cuts -70.9M Ir/x1 in finish, BUT adds +491k DL/x1 in plan (+415.5k DL net = +106.4 MB/x4!)",
                "pr4101_FIUW8": "width-coded spelling + long-word CRC seeds: -0.19 to -0.43 ms",
            },
            "root_cause": (
                "Callgrind U underweights last-level cache misses (~7-9 cyc vs 17-32 cyc at 10W on the 2 MiB/worker L3 cliff). "
                "Moreover LB64 and FIUW8 both number words by width class and precompute long-word CRC seeds."
            ),
            "resolution": "Price LB64 at -0.3 to -1.1 ms (central -0.7 ms) with explicit DL cliff risk; mark LB64 and FIUW8 mutually exclusive (no double-counting).",
        },
        {
            "id": "C6",
            "topic": "Overlap among strip-constructor / AA-wire / RLE1-scan PRs",
            "claims": {
                "PR_4100_S": "sparse rank handoff for RLE1 + plain vector wire (-1.11 ms forecast)",
                "PR_4097_W1": "ordered J3 queries + plain vector wire (-0.56 ms forecast)",
                "PR_4105_H81": "1-pass strip constructor + RLE1 candidates (-2.7 ms forecast, S dropped)",
                "PR_4111_b2v9": "3-pass strip constructor + RLE1 candidates (-2.9 ms forecast)",
            },
            "root_cause": "All four modify the same wiring/AA-filter/interval_rle::edited_length interface.",
            "resolution": "Treat {S, W1, H81, b2v9} as mutually exclusive competing controls; only ONE enters a valid composition.",
        },
        {
            "id": "C7",
            "topic": "0.5.33 stage-counters free bug (+44.1 ms in main)",
            "claims": {
                "raw_0533_wall": "193.84 ms (4.33 GB/s)",
                "call_only_0533": "149.8 ms (145.2 ms in 0.5.33 release receipt)",
            },
            "root_cause": "stage_counters.rs dropped the 838.8 MB output Vec inside the timed block on repetitions 2+.",
            "resolution": "Exclude 44.1 ms from stage_counters other_overhead; confirmed by release-trajectory.json (145.18 ms).",
        },
        {
            "id": "C8",
            "topic": "2 MiB output pages replay bug (held/closed owner policy)",
            "claims": {
                "fresh_output_wave1": "global-2m lost 8,143 (replay-1) then 5,223 (replay-2) cleared output lines/block -> -8 to +11 ms",
                "fresh_output_corrected": "replay-5-places: only 53 DRAM / 14,062 L3 output lines/block -> +7 to +14 ms paper before waits/admission",
            },
            "root_cause": "Extent alignment cut blocks at 14,062 lines instead of 14,063, clearing next extent one block early.",
            "resolution": "Record corrected paper bound strictly as a CLOSED/HELD reference boundary; DO NOT reopen or recommend huge pages.",
        },
    ]


if __name__ == "__main__":
    law, rel_rows = fit_concurrency_law()
    stages = stage_table_0538()
    closure = check_stage_closure(stages, law)
    census = census_summary()
    out = {
        "objective": {
            "x4_bytes": X4_BYTES,
            "x4_output_pages": X4_OUTPUT_PAGES,
            "v0538_api_ms": X4_API_0538_MS,
            "v0538_gbs": round(X4_BYTES / (X4_API_0538_MS / 1000.0) / 1e9, 3),
            "target_10gbs_ms": round(TARGET_10GBS_MS, 3),
            "gap_ms": round(GAP_MS, 3),
        },
        "concurrency_law": asdict(law),
        "release_rows": rel_rows,
        "stage_closure_0538": closure,
        "dram_bounds": {
            "bb_0535": DRAM_0535_BB,
            "bb_floor": DRAM_FLOOR_BB,
            "peak_gbs": DRAM_PEAK_GBS,
            "floor_ms_at_0535_bb_100pct": round(dram_wall_floor_ms(DRAM_0535_BB, 1.0), 2),
            "floor_ms_at_0535_bb_85pct": round(dram_wall_floor_ms(DRAM_0535_BB, 0.85), 2),
            "bb_needed_for_10gbs_100pct": round(DRAM_PEAK_GBS / 10.0, 3),
            "bb_needed_for_10gbs_85pct": round(DRAM_PEAK_GBS * 0.85 / 10.0, 3),
            "note": "0.5.38 uncore_imc DRAM traffic is UNMEASURED until PR #4104 runs.",
        },
        "census": census,
        "contradictions": contradiction_ledger(),
    }
    print(json.dumps(out, indent=2))
