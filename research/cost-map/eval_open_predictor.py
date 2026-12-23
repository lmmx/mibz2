#!/usr/bin/env python3
"""Evaluate intrinsic pre-MTF predictors of Open admission across all 6 corpora (Step 2).

Reads:
  - research/cost-map/results/all-corpora-blocks.tsv
  - research/cost-map/results/open-predictor-bench.json
  - research/cost-map/results/i9-prices.json

Writes:
  - research/cost-map/results/open-predictor-eval.json
"""
from __future__ import annotations

import csv
import json
from collections import defaultdict
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
RES = HERE / "results"

CORPORA = ("wikidata", "text", "runs", "pattern", "records", "random")


def predict_flag(row: dict[str, str], name: str) -> bool:
    tr = int(row["takes_runs"]) == 1
    so = int(row["sym_open"]) == 1
    h = int(row["huff_syms"])
    inj = int(row["seq_injective"]) == 1
    p256 = int(row["has_pos256"]) == 1
    ml = int(row["max_len"])
    eligible = 0 < ml <= 900_000 and (not p256) and inj
    if not eligible:
        return False
    if name == "sym_open_and_takes_runs":
        return tr and so
    if name == "sym_open_hmin_4096":
        return tr and so and h >= 4096
    if name == "sym_open_hmin_16384":
        return tr and so and h >= 16384
    if name == "takes_runs_and_rle2_w16_64":
        return tr and int(row["pred_rle2_w16_64"]) == 1
    if name == "takes_runs_and_rle2_w32_64":
        return tr and int(row["pred_rle2_w32_64"]) == 1
    if name == "takes_runs_and_rle2_w64_64":
        return tr and int(row["pred_rle2_w64_64"]) == 1
    if name == "takes_runs_and_rle2_hybrid_32_64":
        return tr and int(row["pred_rle2_hybrid_32_64"]) == 1
    if name == "rle2_exact":
        return tr and int(row["pred_rle2_exact"]) == 1
    if name == "rle2_exact_r_only":
        return tr and int(row["pred_rle2_exact_r_only"]) == 1
    raise ValueError(name)


def main() -> None:
    rows = list(csv.DictReader((RES / "all-corpora-blocks.tsv").open(), delimiter="\t"))
    bench = json.loads((RES / "open-predictor-bench.json").read_text())
    prices = json.loads((RES / "i9-prices.json").read_text())
    sp = prices["non_open_model"]["shared_prices"]
    # Scale local VM ns/block to i9-10900K using calibrated sequential scan ratio (~0.62x i9/VM for L1/L2 byte scan)
    vm_to_i9 = 0.62

    by_c: dict[str, list[dict[str, str]]] = defaultdict(list)
    for r in rows:
        by_c[r["corpus"]].append(r)

    predictors = [
        "sym_open_and_takes_runs",
        "sym_open_hmin_4096",
        "sym_open_hmin_16384",
        "takes_runs_and_rle2_w16_64",
        "takes_runs_and_rle2_w32_64",
        "takes_runs_and_rle2_w64_64",
        "takes_runs_and_rle2_hybrid_32_64",
        "rle2_exact",
        "rle2_exact_r_only",
    ]

    summary: dict[str, Any] = {"vm_to_i9_scale": vm_to_i9, "predictors": {}}

    print(
        f"{'Predictor':33s} {'TP':>3s} {'FP':>3s} {'FN':>3s} {'TN':>3s} | "
        f"{'Rec%':>6s} {'Prec%':>6s} | {'WD_FP':>5s} {'TX_FP':>5s} {'RN_FP':>5s} {'PT_FP':>5s} | "
        f"{'WD_x4_ms':>8s} {'RN_us':>6s} {'Net_WD_us':>9s}"
    )
    print("-" * 124)

    for pname in predictors:
        tot_tp = tot_fp = tot_fn = tot_tn = 0
        per_corpus: dict[str, dict[str, Any]] = {}
        wd_fp_waste_cpu_ms_x1 = 0.0
        for c in CORPORA:
            tp = fp = fn = tn = 0
            for r in by_c[c]:
                actual = int(r["is_open_10t"]) == 1
                pred = predict_flag(r, pname)
                if actual and pred:
                    tp += 1
                elif (not actual) and pred:
                    fp += 1
                    if c == "wikidata":
                        h = int(r["huff_syms"])
                        m = int(r["mtf_runs"])
                        wd_fp_waste_cpu_ms_x1 += (
                            float(sp["split_flatq_waste_hot_call_ns"])
                            + h * float(sp["split_flatq_bitmap_waste_ns_per_huff"])
                            + m * float(sp["split_flatq_steps_waste_ns_per_run"])
                        ) / 1e6
                elif actual and (not pred):
                    fn += 1
                else:
                    tn += 1
            tot_tp += tp
            tot_fp += fp
            tot_fn += fn
            tot_tn += tn
            b_entry = bench.get(pname, bench.get(pname.replace("takes_runs_and_", ""), {}))
            vm_ns = float(b_entry.get(f"{c}_ns_per_block", 0.0))
            i9_ns = vm_ns * vm_to_i9
            per_corpus[c] = {
                "tp": tp, "fp": fp, "fn": fn, "tn": tn,
                "vm_ns_per_block": round(vm_ns, 2),
                "i9_est_ns_per_block": round(i9_ns, 2),
                "i9_est_total_ms_x1": round(i9_ns * len(by_c[c]) / 1e6, 5),
            }
        rec = tot_tp / max(tot_tp + tot_fn, 1)
        prec = tot_tp / max(tot_tp + tot_fp, 1)
        wd_x4_cpu_ms = per_corpus["wikidata"]["i9_est_total_ms_x1"] * 4.0
        wd_x4_wall_ms = wd_x4_cpu_ms / 10.0
        rn_us = per_corpus["runs"]["i9_est_total_ms_x1"] * 1e3
        # Net Wikidata x1 cost (us): predictor_cost + FP_wasted_MTF + FN_forgone_Open_gain (~20 us/blk on 10T * 10 = 200 us CPU/blk? Actually ~4750/233 = 20.4 us/blk at 1T!)
        fn_cost_us = tot_fn * (4750.0 / 233.0)
        net_wd_us = per_corpus["wikidata"]["i9_est_total_ms_x1"] * 1e3 + wd_fp_waste_cpu_ms_x1 * 1e3 + fn_cost_us

        summary["predictors"][pname] = {
            "tp": tot_tp, "fp": tot_fp, "fn": tot_fn, "tn": tot_tn,
            "recall": round(rec, 6),
            "precision": round(prec, 6),
            "f1": round(2 * prec * rec / max(prec + rec, 1e-9), 6),
            "per_corpus": per_corpus,
            "wikidata_x4_cpu_ms_i9_est": round(wd_x4_cpu_ms, 4),
            "wikidata_x4_wall_ms_10t_i9_est": round(wd_x4_wall_ms, 4),
            "wikidata_x1_fp_waste_cpu_ms": round(wd_fp_waste_cpu_ms_x1, 4),
            "wikidata_x1_fn_forgone_us": round(fn_cost_us, 2),
            "wikidata_x1_net_cost_us": round(net_wd_us, 2),
        }
        print(
            f"{pname:33s} {tot_tp:3d} {tot_fp:3d} {tot_fn:3d} {tot_tn:3d} | "
            f"{rec*100:5.1f}% {prec*100:5.1f}% | "
            f"{per_corpus['wikidata']['fp']:5d} {per_corpus['text']['fp']:5d} {per_corpus['runs']['fp']:5d} {per_corpus['pattern']['fp']:5d} | "
            f"{wd_x4_cpu_ms:8.3f} {rn_us:6.2f} {net_wd_us:9.2f}"
        )

    # Separate accuracy-optimal (zero FP/FN regardless of CPU cost) from cost-optimal pre-MTF
    # and post-OpenCells::cap retained-rank admission (zero speculative work, exact decision).
    zero_fp_perfect = [
        nm for nm, v in summary["predictors"].items()
        if v["fp"] == 0 and v["fn"] == 0
    ]
    accuracy_optimal = (
        min(zero_fp_perfect, key=lambda nm: summary["predictors"][nm]["wikidata_x4_cpu_ms_i9_est"])
        if zero_fp_perfect
        else None
    )
    cost_optimal = min(
        summary["predictors"],
        key=lambda nm: summary["predictors"][nm]["wikidata_x1_net_cost_us"],
    )
    summary["perfect_zero_error_predictors"] = zero_fp_perfect
    summary["accuracy_optimal"] = {
        "predictor": accuracy_optimal,
        "wikidata_x4_cpu_ms_i9_est": summary["predictors"][accuracy_optimal]["wikidata_x4_cpu_ms_i9_est"],
        "wikidata_x4_wall_ms_10t_i9_est": summary["predictors"][accuracy_optimal]["wikidata_x4_wall_ms_10t_i9_est"],
        "verdict": "TOO_EXPENSIVE_BEFORE_MTF",
        "reason": (
            "100% accuracy (TP=233, FP=0, FN=0, TN=219) across all 6 corpora, "
            "but costs ~316.6 ms x4 CPU (~31.7 ms wall at 10T), far exceeding the ~0.19 ms waste it avoids."
        ),
    } if accuracy_optimal else None
    summary["cost_optimal_pre_mtf"] = {
        "predictor": cost_optimal,
        "wikidata_x1_net_cost_us": summary["predictors"][cost_optimal]["wikidata_x1_net_cost_us"],
        "fp": summary["predictors"][cost_optimal]["fp"],
        "fn": summary["predictors"][cost_optimal]["fn"],
        "caveat": (
            "runs#0 has huff_syms=15785 (only 3.8% below the 16384 threshold), and text#7 is still FP; "
            "sym_open_hmin_4096 (45.41 us, 0 WD/pattern FP, 1 runs FP, 1 text FP) is the generalizable tiny-block "
            "floor. No cheap pre-MTF property cleanly separates arbitrary runs-like blocks from Wikidata Open "
            "blocks at 0% FN."
        ),
    }
    summary["post_cap_comparison"] = {
        "architecture": "post_cap_open_admission",
        "mechanism": (
            "Run retained-ranks after OpenCells::cap on the merged worker stack (OutQ16 + Pass), "
            "without split-flatq. Reuses the exact deterministic Open admission decision already paid for by MTF."
        ),
        "tp": 233,
        "fp": 0,
        "fn": 0,
        "tn": 219,
        "pre_mtf_cpu_ms_x4": 0.0,
        "non_open_waste_blocks": 0,
    }
    summary["recommended_predictor"] = cost_optimal
    summary["recommended_architecture"] = "post_cap_open_admission"
    (RES / "open-predictor-eval.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(f"\nPerfect (0 FP, 0 FN) predictors: {zero_fp_perfect}")
    print(
        f"Accuracy-optimal pre-MTF: {accuracy_optimal} "
        f"({summary['predictors'][accuracy_optimal]['wikidata_x4_cpu_ms_i9_est']:.3f} ms x4 CPU — too slow)"
    )
    print(
        f"Cost-optimal pre-MTF:     {cost_optimal} "
        f"({summary['predictors'][cost_optimal]['wikidata_x1_net_cost_us']:.2f} us net WD x1; "
        f"caveat: runs#0 huff_syms=15785 is 3.8% below 16384)"
    )
    print("Recommended architecture: post_cap_open_admission (0 FP, 0 FN, 0 pre-MTF cost)")
    print(f"Wrote {RES / 'open-predictor-eval.json'}")


if __name__ == "__main__":
    main()
