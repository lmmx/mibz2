#!/usr/bin/env python3
"""Pooled TRAIN census for SPI mathematical invariants:
1. Exact common-refinement law on forward cells (117/117 x1 TRAIN blocks).
2. Unlabelled vs word-labelled Psi_X piece counts.
3. Forward-single run forest & chain statistics.
4. Two-level nested separator parse: S1 = {',', ':', '"', '{', '}', '[', ']'} -> S2 = {','}.
5. Pooled Byte-Class Schur Complement (both LF and Psi directions, dec_freq).
"""
from __future__ import annotations

import argparse
import json
import pathlib
import sys
import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import analyze_spi as A
import schur_deep as SD


def two_level_cost(n, p, L, T, lf, psi, seps1: set[int], seps2: set[int]):
    """Exact event count of inducing Psi_{S2} from Psi_{S1} (S2 subset S1)."""
    assert seps2.issubset(seps1)
    o1 = A.exact_spi_oracle(n, p, L, T, lf, psi, seps1)
    o2 = A.exact_spi_oracle(n, p, L, T, lf, psi, seps2)
    # Every S1-row x in X1 \ X2 must be skipped by level-2 induction.
    # For each row x in X2, count how many S1-steps it takes to return to X2.
    # Total S1-rows = V1; every S1-row is traversed exactly ONCE in a full cycle!
    # Therefore exact level-2 row transitions = V1, and exact level-2 piece-level events
    # when inducing interval-by-interval >= V1 (actually max(V1 - V2, p_label(S1))!).
    return {
        "V1": o1["V"],
        "V2": o2["V"],
        "P1_label": o1["p_label"],
        "P2_label": o2["p_label"],
        "D1": o1["D"],
        "D2": o2["D"],
        "L2_row_transitions": o1["V"],  # exact!
        "L2_non_x2_rows": o1["V"] - o2["V"],
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", required=True)
    ap.add_argument("--out", default="")
    ap.add_argument("--ids", default="")  # reconciler: block subset (TRAIN only)
    args = ap.parse_args()

    data_dir = pathlib.Path(args.data)
    bids = [int(x) for x in args.ids.split(",")] if args.ids else list(range(0, 117))  # TRAIN ONLY!
    assert all(b < 117 for b in bids)
    seps_comma = {ord(",")}
    seps_punct = {ord(c) for c in ',:"{}[]'}

    tot = {
        "blocks": 0, "n": 0, "r": 0,
        "V_comma": 0, "D_comma": 0, "Lam_comma": 0,
        "P_unlab": 0, "P_label": 0,
        "E_fwd": 0, "N_pref_nodes": 0, "N_pref_iv": 0, "shared": 0,
        "thin_cells": 0, "thick_cells": 0, "lit_cells": 0,
        "single_fwd_num": 0, "single_bwd_num": 0,
        "stop_fwd": 0, "non_jumped": 0,
        "E_fwd_punct": 0, "V_punct": 0, "P_punct": 0,
    }
    bcsc_sample = []

    for bid in bids:
        n, p, L, T, row = A.load_block(data_dir, "x1", bid)
        st, ln, by, C, lfst, lf, psi = A.compute_lf_psi_runs(L)
        o = A.exact_spi_oracle(n, p, L, T, lf, psi, seps_comma)
        fs = A.forward_stats_and_boundaries(n, p, L, st, ln, by, C, lfst, lf, psi, seps_comma)
        r = fs["r"]
        tot["blocks"] += 1
        tot["n"] += n
        tot["r"] += r
        tot["V_comma"] += o["V"]
        tot["D_comma"] += o["D"]
        tot["Lam_comma"] += o["Lambda"]
        tot["P_unlab"] += o["p_unlab"]
        tot["P_label"] += o["p_label"]
        tot["E_fwd"] += fs["n_cells_fwd"]
        tot["N_pref_nodes"] += fs["n_pref_nodes"]
        tot["N_pref_iv"] += fs["n_pref_intervals"]
        tot["shared"] += fs["shared_pref_psi"]
        tot["thin_cells"] += fs["n_thin_cells"]
        tot["thick_cells"] += fs["n_thick_cells"]
        tot["lit_cells"] += fs["n_lit_cells"]
        tot["single_fwd_num"] += fs["single_fwd_share"] * r
        tot["single_bwd_num"] += fs["single_bwd_share"] * r
        tot["stop_fwd"] += fs["stop_fwd"]
        tot["non_jumped"] += fs["non_jumped_fwd"]

        if bid % 10 == 0:
            fp = A.forward_stats_and_boundaries(n, p, L, st, ln, by, C, lfst, lf, psi, seps_punct)
            op = A.exact_spi_oracle(n, p, L, T, lf, psi, seps_punct)
            tot["E_fwd_punct"] += fp["n_cells_fwd"]
            tot["V_punct"] += op["V"]
            tot["P_punct"] += op["p_label"]
            b_lf = SD.run_bcsc(n, p, L, T, seps_comma, direction="lf", order="dec_freq", verify=False)
            b_psi = SD.run_bcsc(n, p, L, T, seps_comma, direction="psi", order="dec_freq", verify=False)
            bcsc_sample.append({
                "id": bid, "r": r, "E_fwd": fs["n_cells_fwd"],
                "lf_out": b_lf["total_out"], "lf_other": b_lf["total_to_other"],
                "lf_splits": b_lf["total_splits"], "lf_maxL": b_lf["max_live"],
                "lf_nonmono": b_lf["non_mono_steps"], "lf_selfR": b_lf["self_rounds"],
                "lf_maxOut": b_lf["max_out_bk"], "lf_maxQ": b_lf["max_q_bk"],
                "lf_final": b_lf["final_pieces"], "lf_requeue_single": b_lf["requeue_single_share"],
                "psi_out": b_psi["total_out"], "psi_other": b_psi["total_to_other"],
                "psi_splits": b_psi["total_splits"], "psi_maxL": b_psi["max_live"],
                "psi_nonmono": b_psi["non_mono_steps"], "psi_selfR": b_psi["self_rounds"],
                "psi_maxOut": b_psi["max_out_bk"], "psi_maxQ": b_psi["max_q_bk"],
                "psi_final": b_psi["final_pieces"], "psi_requeue_single": b_psi["requeue_single_share"],
                "punct_E_fwd": fp["n_cells_fwd"], "punct_V": op["V"],
            })
            print(f"[sample {bid:3d}] r={r:6d} E_fwd={fs['n_cells_fwd']/r:.3f}r "
                  f"BCSC-LF={b_lf['total_out']/r:.3f}r (other={b_lf['total_to_other']/r:.3f}r, maxL={b_lf['max_live']/r:.3f}r, nm={b_lf['non_mono_steps']}) "
                  f"BCSC-Psi={b_psi['total_out']/r:.3f}r (other={b_psi['total_to_other']/r:.3f}r, maxL={b_psi['max_live']/r:.3f}r, nm={b_psi['non_mono_steps']}) "
                  f"2lvl_lb={(fp['n_cells_fwd']+op['V'])/r:.3f}r", flush=True)

    r = tot["r"]
    sr = sum(x["r"] for x in bcsc_sample)
    summary = {
        "train_117": {
            "blocks": tot["blocks"], "n": tot["n"], "r": r,
            "V_comma": tot["V_comma"], "V_over_n": tot["V_comma"] / tot["n"],
            "D_comma_mean": tot["D_comma"] / tot["blocks"],
            "Lam_comma_mean_KiB": tot["Lam_comma"] / tot["blocks"] / 1024.0,
            "P_unlab": tot["P_unlab"], "P_label": tot["P_label"],
            "label_split_overhead_pct": 100.0 * (tot["P_label"] - tot["P_unlab"]) / tot["P_label"],
            "E_fwd_over_r": tot["E_fwd"] / r,
            "N_pref_nodes_over_r": tot["N_pref_nodes"] / r,
            "N_pref_iv_over_r": tot["N_pref_iv"] / r,
            "shared_pref_psi_over_r": tot["shared"] / r,
            "thin_cell_share": tot["thin_cells"] / tot["E_fwd"],
            "lit_cell_over_r": tot["lit_cells"] / r,
            "single_fwd_share": tot["single_fwd_num"] / r,
            "single_bwd_share": tot["single_bwd_num"] / r,
            "stop_fwd_over_r": tot["stop_fwd"] / r,
            "non_jumped_over_r": tot["non_jumped"] / r,
            "patricia_ub_over_r": (2 * tot["D_comma"] - tot["blocks"]) / r,
        },
        "sample_12_bcsc": {
            "r": sr,
            "E_fwd_over_r": sum(x["E_fwd"] for x in bcsc_sample) / sr,
            "bcsc_lf_out_over_r": sum(x["lf_out"] for x in bcsc_sample) / sr,
            "bcsc_lf_other_over_r": sum(x["lf_other"] for x in bcsc_sample) / sr,
            "bcsc_lf_splits_over_r": sum(x["lf_splits"] for x in bcsc_sample) / sr,
            "bcsc_lf_max_live_over_r": max(x["lf_maxL"] / x["r"] for x in bcsc_sample),
            "bcsc_lf_nonmono_total": sum(x["lf_nonmono"] for x in bcsc_sample),
            "bcsc_lf_requeue_single_mean": sum(x["lf_requeue_single"] for x in bcsc_sample) / len(bcsc_sample),
            "bcsc_psi_out_over_r": sum(x["psi_out"] for x in bcsc_sample) / sr,
            "bcsc_psi_other_over_r": sum(x["psi_other"] for x in bcsc_sample) / sr,
            "bcsc_psi_splits_over_r": sum(x["psi_splits"] for x in bcsc_sample) / sr,
            "bcsc_psi_max_live_over_r": max(x["psi_maxL"] / x["r"] for x in bcsc_sample),
            "bcsc_psi_nonmono_total": sum(x["psi_nonmono"] for x in bcsc_sample),
            "bcsc_psi_requeue_single_mean": sum(x["psi_requeue_single"] for x in bcsc_sample) / len(bcsc_sample),
            "two_level_punct_to_comma_lb_over_r": sum(x["punct_E_fwd"] + x["punct_V"] for x in bcsc_sample) / sr,
        },
        "per_sample": bcsc_sample,
    }
    print("\n=== SUMMARY ===")
    print(json.dumps({k: v for k, v in summary.items() if k != "per_sample"}, indent=2))
    if args.out:
        pathlib.Path(args.out).write_text(json.dumps(summary, indent=2))
        print(f"Wrote {args.out}")


if __name__ == "__main__":
    main()
