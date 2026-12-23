#!/usr/bin/env python3
"""Price the Part-2 oracle attack candidates on i9-10900K `10t_par_fused` via `research/cost-map/plan.py`.

Evaluates every theoretical ceiling, isolated micro-kernel lower bound (`selection_microbench`),
and byte-exact 233/233 end-to-end run-space kernel (`streaming_select_kernel`) against
shipped Open (`LIMIT = 16`) and the Rank-3 budget (`C_add / S_m <= 0.35-0.50x`, `1.12-1.68 ns/elim`).

Writes:
  - `results/oracle-attack-candidates.json`
  - `results/oracle-attack-10t-par-fused.json`
"""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DIR = Path(__file__).resolve().parent
RES = DIR / "results"
sys.path.insert(0, str(ROOT / "research/cost-map"))
from plan import CostPlanner  # noqa: E402


def main() -> None:
    """Price oracle-attack ceilings, isolated floors, and full run-space kernels."""
    planner = CostPlanner(build="default")
    m_base = planner.c1["m"]  # 26,567,581
    sc10 = planner.sc["10t_stream"]["stages"]
    p1_10t_x1 = sc10["pass1"]["ms_x4"]["median"] / 4.0               # 30.57 ms
    wire_10t_x1 = sc10["wiring"]["ms_x4"]["median"] / 4.0            # 12.02 ms

    # Verified `selection_microbench` (9-round median, 233 Open Wikidata blocks, #[inline(never)] kernels):
    #   OutQ pass1 = 145.11 ms VM -> 30.57 ms i9 10T (0.2107x)
    #   wire_outq  =  35.10 ms VM -> 12.02 ms i9 10T (0.3425x)
    #   avg scale  = 0.2766x (for pure CPU fused-scan deltas)
    scale_p1 = p1_10t_x1 / 145.11
    scale_wire = wire_10t_x1 / 35.10
    scale_avg = 0.5 * (scale_p1 + scale_wire)

    # Exact 233-block counts & 8-lane set-associative L1/L2 miss rates (deterministic sorted Max-Cut):
    #   Oracle (`rank3-direct-233.tsv`): m=16,439,609, L1=0.765593, L2=0.131681 (elim=10,127,972)
    #   1-gram (`streaming_select_kernel`): m=21,433,448, L1=0.8290, L2=0.2261 (elim=5,134,133)
    #   2-gram (`streaming_select_kernel`): m=19,653,816, L1=0.8090, L2=0.1901 (elim=6,913,765)
    m_ora, l1_ora, l2_ora = 16_439_609.0, 0.765593, 0.131681
    m_1g, l1_1g, l2_1g = 21_433_448.0, 0.8290, 0.2261
    m_2g, l1_2g, l2_2g = 19_653_816.0, 0.8090, 0.1901
    elim_ora = m_base - m_ora
    elim_1g = m_base - m_1g
    elim_2g = m_base - m_2g
    b1b2_rows = 6_725_282.0  # exact maximal thin rows inside 53,409 B1->B2 spans

    # Verified isolated micro-kernel lower bounds (1x = 233 Open blocks, ms on i9 10T):
    c1_pred_10t = 16.62 * scale_avg          # 4.60 ms (1-gram C1 predicate fused into maximal)
    f2_hist_10t = 20.39 * scale_avg          # 5.64 ms (cnt_lf[F][L] fused into maximal)
    f2_pref_10t = 14.19 * scale_avg          # 3.92 ms (f2_end[256^2] transpose + prefix sum)
    f2_acq_10t = f2_hist_10t + f2_pref_10t   # 9.56 ms (bare F_2 acquisition floor, before pred/C2/C3/wire)
    w3_flat_ora_10t = 57.41 * scale_wire     # 19.66 ms directly on exact 10,127,972 oracle rows (1.94 ns/elim)
    w3_flat_b1b2_10t = 36.31 * scale_wire    # 12.44 ms directly on exact 6,725,282 B1->B2 rows (1.85 ns/row)
    w3_stream_b1b2_10t = 43.51 * scale_wire  # 14.90 ms directly on exact 6,725,282 B1->B2 rows (2.22 ns/row)

    # Verified byte-exact 233/233 `streaming_select_kernel` end-to-end deltas (1x, i9 10T):
    # Conservative Pass-1 scaling via flat_q ratio (21.17 / 210.01 = 0.1008x) and wire via wire_outq (0.3425x)
    sc_flatq_p1 = 21.17 / 210.01
    full1g_wire_only_10t = 62.54 * scale_wire
    full1g_total_10t = 371.37 * sc_flatq_p1 + full1g_wire_only_10t
    full2g_wire_only_10t = 102.88 * scale_wire
    full2g_total_10t = 701.30 * sc_flatq_p1 + full2g_wire_only_10t

    candidates = [
        {
            "name": "BASE: Open (LIMIT=16, shipped)",
            "category": "baseline",
        },
        {
            "name": "Oracle: D_alt_2step_lit (0-cost ceiling)",
            "category": "oracle_ceiling",
            "counts_override_x1": {"m": m_ora},
            "chase_l1_miss_override": l1_ora,
            "chase_l2_miss_override": l2_ora,
            "extra_ms_x1": 0.0,
        },
        {
            "name": "Oracle: D_alt_2step_lit + flat W3 floor",
            "category": "oracle_plus_w3_flat_floor",
            "counts_override_x1": {"m": m_ora},
            "chase_l1_miss_override": l1_ora,
            "chase_l2_miss_override": l2_ora,
            # Measured directly on all 10,127,972 exact oracle rows (6,352,988 thin runs, mean w=1.59)
            "extra_ms_x1": round(w3_flat_ora_10t, 3),
        },
        {
            "name": "Oracle: D_alt_2step_lit + stream W3 floor",
            "category": "oracle_plus_w3_stream_floor",
            "counts_override_x1": {"m": m_ora},
            "chase_l1_miss_override": l1_ora,
            "chase_l2_miss_override": l2_ora,
            # Scale exact B1->B2 streaming W3 rate (2.22 ns/row on 6.73M rows) to 10.13M oracle rows
            "extra_ms_x1": round(w3_stream_b1b2_10t * (elim_ora / b1b2_rows), 3),
        },
        {
            "name": "2-gram De Bruijn: 0-cost ceiling",
            "category": "local_ceiling",
            "counts_override_x1": {"m": m_2g},
            "chase_l1_miss_override": l1_2g,
            "chase_l2_miss_override": l2_2g,
            "extra_ms_x1": 0.0,
        },
        {
            "name": "2-gram De Bruijn: +F2 acquisition floor only",
            "category": "selection_floor",
            "counts_override_x1": {"m": m_2g},
            "chase_l1_miss_override": l1_2g,
            "chase_l2_miss_override": l2_2g,
            "extra_ms_x1": round(f2_acq_10t, 3),
        },
        {
            "name": "2-gram De Bruijn: +F2 + flat W3 floor",
            "category": "combined_flat_floor",
            "counts_override_x1": {"m": m_2g},
            "chase_l1_miss_override": l1_2g,
            "chase_l2_miss_override": l2_2g,
            "extra_ms_x1": round(f2_acq_10t + w3_flat_b1b2_10t * (elim_2g / b1b2_rows), 3),
        },
        {
            "name": "2-gram De Bruijn: +F2 + stream W3 floor",
            "category": "combined_stream_floor",
            "counts_override_x1": {"m": m_2g},
            "chase_l1_miss_override": l1_2g,
            "chase_l2_miss_override": l2_2g,
            "extra_ms_x1": round(f2_acq_10t + w3_stream_b1b2_10t * (elim_2g / b1b2_rows), 3),
        },
        {
            "name": "2-gram De Bruijn: +measured W3 wire delta only",
            "category": "measured_wire",
            "counts_override_x1": {"m": m_2g},
            "chase_l1_miss_override": l1_2g,
            "chase_l2_miss_override": l2_2g,
            "extra_ms_x1": round(full2g_wire_only_10t, 3),
        },
        {
            "name": "2-gram De Bruijn: FULL_2GRAM_RUNSPACE (233/233)",
            "category": "measured_e2e",
            "counts_override_x1": {"m": m_2g},
            "chase_l1_miss_override": l1_2g,
            "chase_l2_miss_override": l2_2g,
            "extra_ms_x1": round(full2g_total_10t, 3),
        },
        {
            "name": "1-gram Bipartite: 0-cost ceiling",
            "category": "local_ceiling",
            "counts_override_x1": {"m": m_1g},
            "chase_l1_miss_override": l1_1g,
            "chase_l2_miss_override": l2_1g,
            "extra_ms_x1": 0.0,
        },
        {
            "name": "1-gram Bipartite: +C1 pred floor only",
            "category": "selection_floor",
            "counts_override_x1": {"m": m_1g},
            "chase_l1_miss_override": l1_1g,
            "chase_l2_miss_override": l2_1g,
            "extra_ms_x1": round(c1_pred_10t, 3),
        },
        {
            "name": "1-gram Bipartite: +stream W3 floor only",
            "category": "wiring_floor",
            "counts_override_x1": {"m": m_1g},
            "chase_l1_miss_override": l1_1g,
            "chase_l2_miss_override": l2_1g,
            "extra_ms_x1": round(w3_stream_b1b2_10t * (elim_1g / b1b2_rows), 3),
        },
        {
            "name": "1-gram Bipartite: +C1 pred + stream W3 floor",
            "category": "combined_floor",
            "counts_override_x1": {"m": m_1g},
            "chase_l1_miss_override": l1_1g,
            "chase_l2_miss_override": l2_1g,
            "extra_ms_x1": round(c1_pred_10t + w3_stream_b1b2_10t * (elim_1g / b1b2_rows), 3),
        },
        {
            "name": "1-gram Bipartite: FULL_1GRAM_RUNSPACE (233/233)",
            "category": "measured_e2e",
            "counts_override_x1": {"m": m_1g},
            "chase_l1_miss_override": l1_1g,
            "chase_l2_miss_override": l2_1g,
            "extra_ms_x1": round(full1g_total_10t, 3),
        },
    ]

    in_json = RES / "oracle-attack-candidates.json"
    in_json.write_text(json.dumps({"mode": "10t_par_fused", "candidates": candidates}, indent=2) + "\n")

    res = subprocess.run(
        [sys.executable, str(ROOT / "research/cost-map/plan.py"), "atlas-rank", str(in_json), "--mode", "10t_par_fused"],
        check=True,
        capture_output=True,
        text=True,
    )
    print(res.stdout)

    res_j = subprocess.run(
        [sys.executable, str(ROOT / "research/cost-map/plan.py"), "atlas-rank", str(in_json), "--mode", "10t_par_fused", "--json"],
        check=True,
        capture_output=True,
        text=True,
    )
    data = json.loads(res_j.stdout)
    print("\n=== PER-ELIMINATED-ROW BUDGET TABLE (i9-10900K 10T CPU, 1x = 233 Open blocks) ===")
    print(f"{'Candidate':48s} | {'Δm%':>6s} | {'S_m 1x':>7s} | {'C_add 1x':>8s} | {'C/S':>5s} | {'BE ns':>6s} | {'C ns/e':>6s} | {'Wall ms':>7s} | {'GB/s':>5s}")
    print("-" * 120)
    for r in data:
        rk = r["rank3"]
        pred = r["predicted"]
        elim = m_base - rk["m_x1"]
        s_m_1x = rk["m_side_saving_cpu_ms_x4"] / 4.0
        c_add_1x = rk["added_construction_cpu_ms_x4"] / 4.0
        ratio = rk["c_add_over_s_m"] if rk["c_add_over_s_m"] is not None else 0.0
        be_ns = (s_m_1x * 1e6 / elim) if elim > 0 else 0.0
        c_ns = (c_add_1x * 1e6 / elim) if elim > 0 else 0.0
        r["per_elim_budget"] = {
            "elim_x1": round(elim),
            "s_m_1x_ms": round(s_m_1x, 2),
            "c_add_1x_ms": round(c_add_1x, 2),
            "be_ns_per_elim": round(be_ns, 2),
            "budget_035_ns_per_elim": round(0.35 * be_ns, 2),
            "budget_050_ns_per_elim": round(0.50 * be_ns, 2),
            "c_add_ns_per_elim": round(c_ns, 2),
        }
        print(
            f"{r['idea']:48s} | {-rk['m_cut_pct']:+5.1f}% | {s_m_1x:6.2f}m | {c_add_1x:+7.2f}m | {ratio:4.2f}x | {be_ns:5.2f}n | {c_ns:5.2f}n | {pred['wall_ms']:7.2f} | {pred['gb_s']:5.2f}"
        )

    out_json = RES / "oracle-attack-10t-par-fused.json"
    out_json.write_text(json.dumps(data, indent=2) + "\n")
    print(f"\nWrote {in_json.relative_to(ROOT)} and {out_json.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
