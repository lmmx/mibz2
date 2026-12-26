#!/usr/bin/env python3
"""Run the complete unified whole-call pricing model, blind calibration,
held-out census transfer check, and overlap-aware Pareto frontier.

Writes:
  results/report.json   -- machine-readable full output
  results/summary.md    -- concise human-readable tables
"""

from __future__ import annotations

import json
from pathlib import Path

from calibrate import run_blind_calibration
from model import (
    DRAM_0535_BB,
    DRAM_FLOOR_BB,
    DRAM_PEAK_GBS,
    GAP_MS,
    TARGET_10GBS_MS,
    X4_API_0538_MS,
    X4_BYTES,
    X4_OUTPUT_PAGES,
    census_summary,
    check_stage_closure,
    contradiction_ledger,
    dram_wall_floor_ms,
    fit_concurrency_law,
    stage_table_0538,
)
from pareto import build_pareto_report

ROOT = Path(__file__).resolve().parent
RESULTS = ROOT / "results"


def heldout_transfer_check(census: dict) -> dict:
    """Quantify why strip/word-class interventions shrink or invert on distinct blocks."""
    tr = census["x1_train_lt117"]
    ho = census["x1_held_ge117"]
    di = census["distinct_all"]
    dh = census["distinct_held"]
    return {
        "x1_train_vs_held": {
            "n_over_m_train": tr["n_over_m"],
            "n_over_m_held": ho["n_over_m"],
            "long_visit_frac_train": tr["long_visit_frac"],
            "long_visit_frac_held": ho["long_visit_frac"],
            "long_byte_frac_train": tr["long_byte_frac"],
            "long_byte_frac_held": ho["long_byte_frac"],
            "lit_visit_frac_train": tr["lit_visit_frac"],
            "lit_visit_frac_held": ho["lit_visit_frac"],
            "note": "x1 held-out split (ord>=117) matches train (ord<117) closely; distinct-119 is a distinct regime.",
        },
        "wikidata_vs_distinct": {
            "m_over_n_ratio_dist_over_x1": round(di["m_over_n"] / census["x1_all"]["m_over_n"], 3),
            "n_over_m_ratio_dist_over_x1": round(di["n_over_m"] / census["x1_all"]["n_over_m"], 3),
            "long_byte_frac_x1": census["x1_all"]["long_byte_frac"],
            "long_byte_frac_distinct": di["long_byte_frac"],
            "long_byte_frac_distinct_held": dh["long_byte_frac"],
            "long_visit_frac_x1": census["x1_all"]["long_visit_frac"],
            "long_visit_frac_distinct": di["long_visit_frac"],
            "implication": (
                "Distinct blocks have 1.77x more retained visits per byte (m/n) and 0.76x the long-byte "
                "share (61.9% vs 81.3%), explaining why b2v9/H81 shrink (h06 U=0.975 vs 0.962) and "
                "LB64/FIUW8 invert or pay for unused CRC seeds."
            ),
        },
    }


def main() -> None:
    RESULTS.mkdir(exist_ok=True)
    law, rel_rows = fit_concurrency_law()
    stages = stage_table_0538()
    closure = check_stage_closure(stages, law)
    census = census_summary()
    transfer = heldout_transfer_check(census)
    calib = run_blind_calibration()
    pareto = build_pareto_report()

    # Invariant checks
    assert pareto["double_count_guards_passed"]
    assert abs(closure["measured_0538_api_ms"] - 125.77) < 1e-6
    assert 9.85 <= law.eta_par <= 10.05, f"Unexpected eta_par={law.eta_par}"
    assert calib["summary"]["positives"] == 16
    assert calib["summary"]["stops_and_nulls"] == 10
    # All 16 positive experiments must match sign
    pos_wrong = [r["name"] for r in calib["blind_results"] if r["kind"] == "positive" and not r["sign_match"]]
    assert not pos_wrong, f"Positive calibration mismatch: {pos_wrong}"

    report = {
        "schema": "whole-call-pricing-0538/1",
        "objective": {
            "x4_bytes": X4_BYTES,
            "x4_output_pages": X4_OUTPUT_PAGES,
            "v0538_api_ms": X4_API_0538_MS,
            "target_10gbs_ms": round(TARGET_10GBS_MS, 3),
            "gap_ms": round(GAP_MS, 3),
        },
        "concurrency_law": law.__dict__,
        "release_rows": rel_rows,
        "stages_0538": stages,
        "stage_closure_0538": closure,
        "dram_bounds": {
            "bb_0535": DRAM_0535_BB,
            "bb_floor": DRAM_FLOOR_BB,
            "peak_gbs": DRAM_PEAK_GBS,
            "floor_ms_0535_100pct": round(dram_wall_floor_ms(DRAM_0535_BB, 1.00), 2),
            "floor_ms_0535_85pct": round(dram_wall_floor_ms(DRAM_0535_BB, 0.85), 2),
            "bb_max_10gbs_100pct": round(DRAM_PEAK_GBS / 10.0, 3),
            "bb_max_10gbs_85pct": round(DRAM_PEAK_GBS * 0.85 / 10.0, 3),
        },
        "census": census,
        "heldout_transfer": transfer,
        "contradictions": contradiction_ledger(),
        "calibration": calib,
        "pareto": pareto,
    }
    (RESULTS / "report.json").write_text(json.dumps(report, indent=2) + "\n")

    # Build concise summary markdown
    lines = [
        "# Whole-Call Pricing Summary (`v0.5.38` fresh `decode_parallel`, i9-10900K 10T)",
        "",
        f"- **Baseline:** `125.77 ms` (`6.67 GB/s`, `1,208.3 core-ms` call CPU); **Target:** `83.88 ms` (`10.00 GB/s`); **Gap:** `41.89 ms` (`-33.3%`).",
        f"- **Concurrency law (9 parallel releases, `170.77 -> 125.77 ms`):** `eta_par = {law.eta_par:.2f}` cores `[{law.eta_par_lo:.2f}, {law.eta_par_hi:.2f}]`, `T_fixed = {law.t_fixed_ms:.2f} ms`, `C_0 = {law.c0_core_ms:.1f} core-ms` (`0.402 ms wall / x1 ms`).",
        f"- **Bottom-up stage closure:** user `{closure['user_par_sum_core_ms']['mid']}` + kernel out `{closure['kernel_output_core_ms']}` + kernel scratch `{closure['kernel_scratch_core_ms']}` + serial `{closure['serial_fixed_ms']}` = `{closure['bottom_up_total_core_ms']}` vs measured `{closure['measured_0538_call_cpu_core_ms']}` core-ms (residual `{closure['residual_core_ms']:+.1f}` core-ms, `{closure['residual_pct']:+.2f}%`).",
        f"- **Blind calibration:** `{calib['summary']['decision_accuracy']}` sign/decision accuracy across `16` positives + `10` STOPs/nulls (`MAE = {calib['summary']['mae_ms']:.2f} ms`, max error `{calib['summary']['max_abs_err_ms']:.2f} ms` on `{calib['summary']['max_err_case']}` — exposes unpriced kernel lock/RFO serialization in `MADV_POPULATE_WRITE`).",
        f"- **DRAM roofline (`0.5.35` IMC `4.121 B/B`, peak `33.9 GB/s`):** floor `{report['dram_bounds']['floor_ms_0535_100pct']} ms` (100% peak) / `{report['dram_bounds']['floor_ms_0535_85pct']} ms` (85%). `10 GB/s` needs `<= {report['dram_bounds']['bb_max_10gbs_100pct']} B/B` (100%) / `<= {report['dram_bounds']['bb_max_10gbs_85pct']} B/B` (85%).",
        "",
        "## Pareto Frontier & Key Portfolios (Wikidata x4, 5,000 Monte Carlo draws)",
        "",
        "| Frontier | Portfolio | p50 [p10, p90] ms | d85 ms | GB/s | B/B | Unsafe | Gap closed |",
        "|---|---|---:|---:|---:|---:|---:|---:|",
    ]
    for e in pareto["portfolios"]:
        star = "`*`" if e["name"] in pareto["pareto_frontier_fresh_4k"] else ""
        w = e["wall_with_dram100_ms"]
        lines.append(
            f"| {star} | {e['name']} | {w['p50']:.2f} [{w['p10']:.2f}, {w['p90']:.2f}] | "
            f"{e['wall_with_dram85_ms']['p50']:.2f} | {e['gbs_p50']:.2f} | {e['dram_bb_p50']:.2f} | "
            f"{e['unsafe_added']} | {e['gap_closed_pct']:.1f}% |"
        )
    lines.append("")
    (RESULTS / "summary.md").write_text("\n".join(lines))
    print("OK:", RESULTS / "report.json")
    print("OK:", RESULTS / "summary.md")
    print("Decision accuracy:", calib["summary"]["decision_accuracy"], "| MAE:", calib["summary"]["mae_ms"], "ms")
    print("Pareto frontier (fresh 4 KiB):", pareto["pareto_frontier_fresh_4k"])


if __name__ == "__main__":
    main()
