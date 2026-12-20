#!/usr/bin/env python3
"""Price Step 3 candidates (Candidate A vs Candidate B) on the merged worker stack.

Uses:
  - research/cost-map/plan.py (COMPOSITION_OVERLAP_ALPHA, apply_composition_overlap,
    OUT_BYTES_X4, CostPlanner, IdeaSpec)
  - research/cost-map/results/i9-prices.json (#3800 reference cells + perf_stat)
  - research/cost-map/results/open-predictor-eval.json (Step 2 pre-MTF predictor results)
  - #3786 verified complete i9 screen (bench-retained-rank-i9, split-flatq in both arms)

Writes:
  - research/cost-map/results/step3-candidates.json
"""
from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
RES = HERE / "results"
sys.path.insert(0, str(HERE))

from plan import (  # noqa: E402
    COMPOSITION_OVERLAP_ALPHA,
    OUT_BYTES_X4,
    CostPlanner,
    IdeaSpec,
    apply_composition_overlap,
)


def gbps_x4(wall_ms: float) -> float:
    return (OUT_BYTES_X4 / 1e9) / (wall_ms / 1e3)


def main() -> None:
    prices = json.loads((RES / "i9-prices.json").read_text())
    pred_eval = json.loads((RES / "open-predictor-eval.json").read_text())
    ref = prices["non_open_model"]["reference_3800_cells"]
    pstat = prices["non_open_model"]["reference_3800_perf_stat"]

    # Verified #3800 baseline (par-fused + worker-kernel-stack, no split-flatq) on Wikidata x4 10T
    base_d = ref["default:wikidata_x4_10t_par_fused"]["stack_med_ms"]
    base_j = ref["jcc32:wikidata_x4_10t_par_fused"]["stack_med_ms"]
    sf_d = ref["default:wikidata_x4_10t_par_fused"]["stack_sf_med_ms"]
    sf_j = ref["jcc32:wikidata_x4_10t_par_fused"]["stack_sf_med_ms"]
    sf_delta_d = sf_d - base_d  # -0.894 ms
    sf_delta_j = sf_j - base_j  # -1.868 ms
    sf_ci_d = ref["default:wikidata_x4_10t_par_fused"]["ci95"]
    sf_ci_j = ref["jcc32:wikidata_x4_10t_par_fused"]["ci95"]

    # Verified #3800 Wikidata x4 10T hidden non-Open waste from census model
    wd_waste_wall_ms = 0.12  # hot/warm reuse estimate within 0.04..0.19 ms census range
    wd_waste_census_ms = 0.1897

    # Verified #3786 isolated retained-rank gain (split-flatq in BOTH arms) on Wikidata x4 10T
    # Default: 98.614 -> 94.494 ms (-4.120 ms, gmean 0.962879x, 8.877 GB/s)
    # jcc32:   gmean 0.955623x (delta ~= -4.40 ms against ~99.2 ms split-flatq control)
    rr_3786_d_delta_ms = 94.494 - 98.614  # -4.120 ms
    rr_3786_j_delta_ms = -4.400

    # Candidate B: retained-ranks ported directly onto merged worker-kernel-stack (OutQ16 + Pass),
    # NO split-flatq. Subtracts ~0.25 ms split16-only `strips` copy -> ~94% of #3786 gain.
    rr_b_share = 0.94
    b_gross_d = rr_3786_d_delta_ms * rr_b_share  # -3.8728 ms
    b_gross_j = rr_3786_j_delta_ms * rr_b_share  # -4.1360 ms
    b_wall_d = base_d + b_gross_d
    b_wall_j = base_j + b_gross_j
    b_cons_d, b_pen_d = apply_composition_overlap(base_d, b_wall_d, COMPOSITION_OVERLAP_ALPHA)
    b_cons_j, b_pen_j = apply_composition_overlap(base_j, b_wall_j, COMPOSITION_OVERLAP_ALPHA)

    # Candidate A: routed split-flatq + retained-ranks on worker-kernel-stack.
    # Routed split-flatq recovers Wikidata non-Open waste (~0.12 ms on x4).
    a_sf_routed_d = sf_delta_d - wd_waste_wall_ms
    a_sf_routed_j = sf_delta_j - wd_waste_wall_ms
    a_naive_d = base_d + a_sf_routed_d + rr_3786_d_delta_ms
    a_naive_j = base_j + a_sf_routed_j + rr_3786_j_delta_ms
    a_adj_d, a_pen_d = apply_composition_overlap(base_d, a_naive_d, COMPOSITION_OVERLAP_ALPHA)
    a_adj_j, a_pen_j = apply_composition_overlap(base_j, a_naive_j, COMPOSITION_OVERLAP_ALPHA)

    # Check guardrail risk flags via CostPlanner asymmetric screening
    planner_d = CostPlanner(build="default")
    cand_b_guardrails = planner_d.predict_all_corpora(
        IdeaSpec(
            name="candidate_b_retained_ranks_stack",
            counter_predictions={
                "instructions": "0.965x..0.988x",
                "cycles": "0.955x..0.985x",
                "L1-dcache-load-misses": "0.950x..0.992x",
                "l2_rqsts.miss": "0.955x..0.995x",
                "branch-misses": "0.950x..1.010x",
                "LLC-load-misses": "0.920x..1.080x",
            },
        ),
        mode="10t_par_fused",
        split_flatq=False,
    )
    cand_a_h4096_guardrails = planner_d.predict_all_corpora(
        IdeaSpec(name="candidate_a_routed_hmin_4096"),
        mode="10t_par_fused",
        split_flatq=True,
        pre_mtf_gate="sym_open_hmin_4096",
    )
    cand_a_h16384_guardrails = planner_d.predict_all_corpora(
        IdeaSpec(name="candidate_a_routed_hmin_16384"),
        mode="10t_par_fused",
        split_flatq=True,
        pre_mtf_gate="sym_open_hmin_16384",
    )

    out: dict[str, Any] = {
        "schema": 1,
        "evidence_anchors": {
            "bench_retained_rank_breadth_i9": {
                "attempt": "20261220T130454Z-ade042e7d380",
                "origin_evidence_commit": "7691ca3c2",
                "status": "FAILED_EXIT_3",
                "reason": "OVERRAN batch_seconds (effort_seconds=1720.24 > batch_seconds=900); metadata only, zero timing data",
                "used_for_pricing": False,
            },
            "bench_retained_rank_i9_3786": {
                "pr": 3786,
                "verdict": "KEEP",
                "split_flatq_in_both_arms": True,
                "default_control_ms": 98.614,
                "default_cand_ms": 94.494,
                "default_delta_ms": round(rr_3786_d_delta_ms, 3),
                "default_gmean_ratio": 0.962879,
                "default_gb_s": 8.877,
                "jcc32_gmean_ratio": 0.955623,
                "jcc32_delta_ms_est": round(rr_3786_j_delta_ms, 3),
            },
            "bench_worker_stack_split_flatq_i9_3800": {
                "pr": 3800,
                "verdict": "STOP",
                "default_stack_ms": base_d,
                "default_stack_sf_ms": sf_d,
                "default_delta_ms": round(sf_delta_d, 3),
                "default_gmean_ratio": round(ref["default:wikidata_x4_10t_par_fused"]["gmean"], 4),
                "default_ci95": [round(x, 4) for x in sf_ci_d],
                "jcc32_stack_ms": base_j,
                "jcc32_stack_sf_ms": sf_j,
                "jcc32_delta_ms": round(sf_delta_j, 3),
                "jcc32_gmean_ratio": round(ref["jcc32:wikidata_x4_10t_par_fused"]["gmean"], 4),
                "jcc32_ci95": [round(x, 4) for x in sf_ci_j],
                "l2_miss_ratio_default_10t": round(pstat["default:10t_x4"]["l2_rqsts.miss_ratio"], 4),
                "l2_miss_ratio_jcc32_10t": round(pstat["jcc32:10t_x4"]["l2_rqsts.miss_ratio"], 4),
                "mechanism_verdict": "UNEXPLAINED_RESIDENCY_ABSENT",
                "wikidata_non_open_waste_wall_ms_census": wd_waste_census_ms,
                "wikidata_non_open_waste_wall_ms_warm_est": wd_waste_wall_ms,
            },
            "composition_overlap_3799": {
                "pr": 3799,
                "alpha": COMPOSITION_OVERLAP_ALPHA,
            },
        },
        "pre_mtf_predictor_summary": {
            "accuracy_optimal": pred_eval["accuracy_optimal"],
            "cost_optimal_pre_mtf": pred_eval["cost_optimal_pre_mtf"],
            "post_cap_comparison": pred_eval["post_cap_comparison"],
        },
        "candidates": {
            "candidate_b_retained_ranks_on_worker_stack": {
                "name": "Candidate B: retained-ranks ported directly onto merged worker-kernel-stack (OutQ16 + Pass, NO split-flatq)",
                "features": "par-fused,worker-kernel-stack,retained-ranks",
                "mechanism": (
                    "Eliminates finish_with's first[a] + sw[1] += first[a] + image_order scatter pass "
                    "and induced_out_scratch_flat's 3-pass classic node construction, replacing them "
                    "with single-pass retained-coordinate rank_nodes_from_edges on self.edges[0..3*ns] "
                    "after OpenCells::cap has already admitted the block."
                ),
                "wikidata_x4_10t": {
                    "default": {
                        "base_ms": round(base_d, 3),
                        "gross_delta_ms": round(b_gross_d, 3),
                        "pred_ms": round(b_wall_d, 3),
                        "pred_ratio": round(b_wall_d / base_d, 4),
                        "pred_gb_s": round(gbps_x4(b_wall_d), 3),
                        "conservative_overlap_penalty_ms": round(b_pen_d, 3),
                        "conservative_ms": round(b_cons_d, 3),
                        "conservative_ratio": round(b_cons_d / base_d, 4),
                        "conservative_gb_s": round(gbps_x4(b_cons_d), 3),
                    },
                    "jcc32": {
                        "base_ms": round(base_j, 3),
                        "gross_delta_ms": round(b_gross_j, 3),
                        "pred_ms": round(b_wall_j, 3),
                        "pred_ratio": round(b_wall_j / base_j, 4),
                        "pred_gb_s": round(gbps_x4(b_wall_j), 3),
                        "conservative_overlap_penalty_ms": round(b_pen_j, 3),
                        "conservative_ms": round(b_cons_j, 3),
                        "conservative_ratio": round(b_cons_j / base_j, 4),
                        "conservative_gb_s": round(gbps_x4(b_cons_j), 3),
                    },
                },
                "non_open_waste_blocks": {
                    "wikidata": 0,
                    "text": 0,
                    "runs": 0,
                    "pattern": 0,
                    "records": 0,
                    "random": 0,
                },
                "guardrail_risk_flags": cand_b_guardrails["assessment"]["guardrail_risk_flags"],
                "clears_wikidata_objective": True,
                "counter_predictions_10t_x4": {
                    "instructions": {"range": [0.965, 0.988], "mechanism": "Eliminated first[a] + image_order scatter + 3-pass node build"},
                    "cycles": {"range": [0.955, 0.985], "mechanism": "Cycle reduction matching wall-time gain"},
                    "L1-dcache-load-misses": {"range": [0.950, 0.992], "mechanism": "Single sequential strips_raw scan replaces 3 passes + random image_order gather"},
                    "l2_rqsts.miss": {"range": [0.955, 0.995], "mechanism": "Eliminates random image_order gather and redundant arena touches"},
                    "l2_rqsts.references": {"range": [0.955, 0.995], "mechanism": "Fewer constructor memory references"},
                    "branch-misses": {"range": [0.950, 1.010], "mechanism": "Flat to modest reduction"},
                    "LLC-load-misses": {"range": [0.920, 1.080], "mechanism": "Flat; arena stays L2-resident"},
                },
            },
            "candidate_a_routed_split_flatq_plus_retained_ranks": {
                "name": "Candidate A: routed split-flatq + retained-ranks on merged worker-kernel-stack",
                "features": "par-fused,worker-kernel-stack,split-flatq,retained-ranks (+ pre-MTF gate)",
                "wikidata_x4_10t": {
                    "default": {
                        "base_ms": round(base_d, 3),
                        "routed_sf_delta_ms": round(a_sf_routed_d, 3),
                        "retained_rank_delta_ms": round(rr_3786_d_delta_ms, 3),
                        "naive_ms": round(a_naive_d, 3),
                        "overlap_alpha": COMPOSITION_OVERLAP_ALPHA,
                        "overlap_penalty_ms": round(a_pen_d, 3),
                        "pred_ms": round(a_adj_d, 3),
                        "pred_ratio": round(a_adj_d / base_d, 4),
                        "pred_gb_s": round(gbps_x4(a_adj_d), 3),
                        "incremental_vs_b_ms": round(a_adj_d - b_wall_d, 3),
                        "incremental_vs_b_pct": round((a_adj_d / b_wall_d - 1.0) * 100.0, 2),
                    },
                    "jcc32": {
                        "base_ms": round(base_j, 3),
                        "routed_sf_delta_ms": round(a_sf_routed_j, 3),
                        "retained_rank_delta_ms": round(rr_3786_j_delta_ms, 3),
                        "naive_ms": round(a_naive_j, 3),
                        "overlap_alpha": COMPOSITION_OVERLAP_ALPHA,
                        "overlap_penalty_ms": round(a_pen_j, 3),
                        "pred_ms": round(a_adj_j, 3),
                        "pred_ratio": round(a_adj_j / base_j, 4),
                        "pred_gb_s": round(gbps_x4(a_adj_j), 3),
                        "incremental_vs_b_ms": round(a_adj_j - b_wall_j, 3),
                        "incremental_vs_b_pct": round((a_adj_j / b_wall_j - 1.0) * 100.0, 2),
                    },
                },
                "gate_risks": {
                    "sym_open_hmin_4096": {
                        "sf_wasted": {c: cand_a_h4096_guardrails["corpora"][c]["sf_wasted"] for c in cand_a_h4096_guardrails["corpora"]},
                        "guardrail_risk_flags": cand_a_h4096_guardrails["assessment"]["guardrail_risk_flags"],
                    },
                    "sym_open_hmin_16384": {
                        "sf_wasted": {c: cand_a_h16384_guardrails["corpora"][c]["sf_wasted"] for c in cand_a_h16384_guardrails["corpora"]},
                        "guardrail_risk_flags": cand_a_h16384_guardrails["assessment"]["guardrail_risk_flags"],
                        "boundary_note": "runs#0 huff_syms=15785 is only 3.8% below 16384",
                    },
                },
                "split_flatq_mechanism_status": "UNEXPLAINED_RESIDENCY_ABSENT (#3800 l2_rqsts.miss 0.9996x D / 0.9953x J)",
                "clears_incremental_bar_over_b": False,
            },
        },
        "decision": {
            "build": "candidate_b_retained_ranks_on_worker_stack",
            "do_not_build": "candidate_a_routed_split_flatq_plus_retained_ranks",
            "killed_on_guardrail_prediction": False,
            "rationale": (
                "Candidate B clears the Wikidata wall-time objective on both default "
                f"({b_wall_d:.2f} ms, {b_wall_d / base_d:.4f}x, conservative {b_cons_d:.2f} ms / {b_cons_d / base_d:.4f}x) "
                f"and jcc32 ({b_wall_j:.2f} ms, {b_wall_j / base_j:.4f}x, conservative {b_cons_j:.2f} ms / {b_cons_j / base_j:.4f}x) "
                "with 0/198 Wikidata non-Open waste, 0/21 guardrail blocks touched, and 0 pre-MTF speculative cost. "
                "Candidate A adds only "
                f"{a_adj_d - b_wall_d:+.2f} ms ({(a_adj_d / b_wall_d - 1.0) * 100.0:+.2f}%) on default over Candidate B "
                "(inside #3800's [-3.4%, +1.0%] CI crossing 1.000) and rests on split-flatq, whose claimed L2-residency "
                "mechanism was absent in #3800 (l2_rqsts.miss 0.9996x D / 0.9953x J). "
                "Per standing rule 4, Candidate A is NOT killed on guardrail risk; it is deferred because its incremental "
                "Wikidata gain over Candidate B on default is below noise and mechanistically unexplained."
            ),
        },
    }

    out_path = RES / "step3-candidates.json"
    out_path.write_text(json.dumps(out, indent=2) + "\n")
    print("=== STEP 3 CANDIDATE PRICING (WIKIDATA x4 10T vs worker-kernel-stack) ===")
    print(f"Baseline (#3800): default={base_d:.3f} ms, jcc32={base_j:.3f} ms")
    print(f"Candidate B (retained-ranks on OutQ16+Pass, no split-flatq):")
    print(f"  default: {b_wall_d:.3f} ms ({b_wall_d/base_d:.4f}x, {gbps_x4(b_wall_d):.3f} GB/s) | conservative: {b_cons_d:.3f} ms ({b_cons_d/base_d:.4f}x)")
    print(f"  jcc32:   {b_wall_j:.3f} ms ({b_wall_j/base_j:.4f}x, {gbps_x4(b_wall_j):.3f} GB/s) | conservative: {b_cons_j:.3f} ms ({b_cons_j/base_j:.4f}x)")
    print(f"  guardrail risk flags: {len(out['candidates']['candidate_b_retained_ranks_on_worker_stack']['guardrail_risk_flags'])}")
    print(f"Candidate A (routed split-flatq + retained-ranks, overlap alpha={COMPOSITION_OVERLAP_ALPHA:.4f}):")
    print(f"  default: {a_adj_d:.3f} ms ({a_adj_d/base_d:.4f}x, {gbps_x4(a_adj_d):.3f} GB/s) | vs B: {a_adj_d - b_wall_d:+.3f} ms ({(a_adj_d/b_wall_d-1)*100:+.2f}%)")
    print(f"  jcc32:   {a_adj_j:.3f} ms ({a_adj_j/base_j:.4f}x, {gbps_x4(a_adj_j):.3f} GB/s) | vs B: {a_adj_j - b_wall_j:+.3f} ms ({(a_adj_j/b_wall_j-1)*100:+.2f}%)")
    print(f"Decision: BUILD {out['decision']['build']}")
    print(f"Wrote {out_path}")


if __name__ == "__main__":
    main()
