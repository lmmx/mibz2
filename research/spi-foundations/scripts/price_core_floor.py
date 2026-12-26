#!/usr/bin/env python3
"""Reproducible pricing of the minimal SPI core-floor benchmark (E1 Cachegrind, i9 geometry)
against the frozen UC MODEL.md primitives and W2 checked consumer budget.

Exact frozen constants (from origin/claude/focused-mayer-sr9l03:
  research/uc-intermediate/model/MODEL.md and waves/W2/spi--check.md):
  - i9 4-wide issue peak: 1 / (4 * 4.88 GHz) = 0.05123 ns/Ir (wait: use exact 1/19.52 ns/Ir
    or verify against W2 spi--check: 57.44 Ir -> 2.941 ns => 2.941 / 57.44 = 0.051201 ns/Ir)
  - branch mispredict: 3.65 ns
  - L2 miss (MLP-inclusive): 1.33 ns
  - L3 miss (MLP-inclusive): 4.45 ns
  - TRAIN r = 7,632,909; x1 scale = 26,567,581 / 13,042,101 = 2.037063 -> r_x1 = 15.5487 M
  - Removed (W2 spi-consumer): 110.42 ms x1
  - Checked consumer (W2 spi-consumer): 23.57 ms x1 [18.29, 35.55]
  - Bar: 9.80 ms x1
  - Constructor budget (1.0x): 110.42 - 23.57 - 9.80 = 77.05 ms x1
  - Constructor budget (1.3x checked): (110.42 - 9.80) / 1.3 - 23.57 = 53.83 ms x1
"""
from __future__ import annotations

import json
import pathlib
import subprocess

NS_PER_IR = 2.941 / 57.44          # 0.051201 ns/Ir (exact match to W2 spi--check.md)
NS_PER_BCM = 3.65                  # MODEL.md s2
NS_PER_L2_MLP = 1.33               # MODEL.md s2
NS_PER_L3_MLP = 4.45               # MODEL.md s2 (already MLP-inclusive, Correction 2026-12-26)
NS_PER_STREAM_L2 = 0.451 / 0.1855  # W2 spi--check.md merge3 stream-read calibration

R_TRAIN_ALL = 7_632_909
X1_SCALE = 26_567_581 / 13_042_101
R_X1 = R_TRAIN_ALL * X1_SCALE      # 15.5487 M runs x1

REMOVED_X1 = 110.42
CONSUMER_X1 = 23.57
BAR_X1 = 9.80
BUDGET_1X = REMOVED_X1 - CONSUMER_X1 - BAR_X1
BUDGET_CHECKED = (REMOVED_X1 - BAR_X1) / 1.3 - CONSUMER_X1

R_SAMPLE = 1_596_718
HOPS_SAMPLE = 1_412_488
HEADS_SAMPLE = 424_730


def parse_cg(path: str) -> dict[str, dict[str, int]]:
    out = subprocess.check_output(
        ["cg_annotate", "--show=Ir,D1mr,D1mw,DLmr,DLmw,Bcm", path],
        text=True,
    )
    res = {}
    for line in out.splitlines():
        if not line.startswith(">"):
            continue
        body = line[1:].strip()
        # Extract the 6 leading integer fields before the symbol name
        parts = body.split()
        vals = []
        idx = 0
        while len(vals) < 6 and idx < len(parts):
            tok = parts[idx].replace(",", "")
            if tok.isdigit():
                vals.append(int(tok))
                idx += 1
            else:
                idx += 1
        sym = parts[-1].rstrip(":")
        for key in ("merge_compact", "merge_deg_only", "chase_chains_12", "collect_chain_heads"):
            if key in sym:
                res[key] = {
                    "Ir": vals[0],
                    "D1mr": vals[1],
                    "D1mw": vals[2],
                    "DLmr": vals[3],
                    "DLmw": vals[4],
                    "Bcm": vals[5],
                }
    return res


def main():
    l2 = parse_cg("/tmp/uc-work/cg_core_l2.out")
    l3 = parse_cg("/tmp/uc-work/cg_core_l3.out")
    table = {}
    for fn in ("merge_deg_only", "merge_compact", "collect_chain_heads", "chase_chains_12"):
        a = l2[fn]
        b = l3[fn]
        ir_r = a["Ir"] / R_SAMPLE
        bcm_r = a["Bcm"] / R_SAMPLE
        d1mr_r = a["D1mr"] / R_SAMPLE
        l2mr_r = a["DLmr"] / R_SAMPLE
        l2mw_r = a["DLmw"] / R_SAMPLE
        l3mr_r = b["DLmr"] / R_SAMPLE
        l3mw_r = b["DLmw"] / R_SAMPLE

        issue_ns_r = ir_r * NS_PER_IR
        bcm_ns_r = bcm_r * NS_PER_BCM
        # Stream memory price for sequential merges; MLP-inclusive L2/L3 for random tables
        mem_stream_ns_r = l2mr_r * 0.451 / 0.1855
        mem_rand_ns_r = l2mr_r * NS_PER_L2_MLP + l3mr_r * NS_PER_L3_MLP

        entry = {
            "Ir_per_run": round(ir_r, 3),
            "Bcm_per_run": round(bcm_r, 4),
            "D1mr_per_run": round(d1mr_r, 4),
            "L2mr_per_run": round(l2mr_r, 4),
            "L2mw_per_run": round(l2mw_r, 4),
            "L3mr_per_run": round(l3mr_r, 4),
            "L3mw_per_run": round(l3mw_r, 4),
            "issue_ns_per_run": round(issue_ns_r, 3),
            "bcm_ns_per_run": round(bcm_ns_r, 3),
            "issue_ms_x1": round(issue_ns_r * R_X1 / 1e6, 2),
            "bcm_ms_x1": round(bcm_ns_r * R_X1 / 1e6, 2),
            "issue_plus_bcm_ms_x1": round((issue_ns_r + bcm_ns_r) * R_X1 / 1e6, 2),
            "with_stream_mem_ms_x1": round((issue_ns_r + bcm_ns_r + mem_stream_ns_r) * R_X1 / 1e6, 2),
            "with_rand_mem_ms_x1": round((issue_ns_r + bcm_ns_r + mem_rand_ns_r) * R_X1 / 1e6, 2),
        }
        if fn == "chase_chains_12":
            entry["Ir_per_hop"] = round(a["Ir"] / HOPS_SAMPLE, 3)
            entry["Bcm_per_hop"] = round(a["Bcm"] / HOPS_SAMPLE, 4)
            entry["L2mr_per_hop"] = round(a["DLmr"] / HOPS_SAMPLE, 4)
            entry["mean_chain_len"] = round(HOPS_SAMPLE / HEADS_SAMPLE, 3)
        table[fn] = entry

    summary = {
        "r_sample_24": R_SAMPLE,
        "r_x1_M": round(R_X1 / 1e6, 4),
        "budget_1x_ms_x1": round(BUDGET_1X, 2),
        "budget_checked_1p3x_ms_x1": round(BUDGET_CHECKED, 2),
        "w2_spi_check_merge3_ms_x1": 63.80,
        "w2_spi_check_dfs2_ms_x1": 316.39,
        "w2_spi_check_total_ms_x1": 386.54,
        "w2_spi_check_guarded_ms_x1": 393.16,
        "functions": table,
        "assembled_core_chain_estimate_ms_x1": {
            "front_est": 3.10,
            "merge_compact_stream": table["merge_compact"]["with_stream_mem_ms_x1"],
            "collect_chain_heads_issue_bcm": table["collect_chain_heads"]["issue_plus_bcm_ms_x1"],
            "chase_chains_12_issue_bcm_randmem": table["chase_chains_12"]["with_rand_mem_ms_x1"],
            "fixed_roots_dict_meta_wire_guard": 4.08,
            "core_splits_optimistic_3ns_per_piece_0p625r": round(0.625 * R_X1 * 3.0 / 1e6, 2),
            "subtotal_no_core_no_dict_build": round(
                3.10
                + table["merge_compact"]["with_stream_mem_ms_x1"]
                + table["collect_chain_heads"]["issue_plus_bcm_ms_x1"]
                + table["chase_chains_12"]["with_rand_mem_ms_x1"]
                + 4.08,
                2,
            ),
            "total_optimistic_with_core": round(
                3.10
                + table["merge_compact"]["with_stream_mem_ms_x1"]
                + table["collect_chain_heads"]["issue_plus_bcm_ms_x1"]
                + table["chase_chains_12"]["with_rand_mem_ms_x1"]
                + 4.08
                + 0.625 * R_X1 * 3.0 / 1e6,
                2,
            ),
        },
        "zero_mispredict_floor_ms_x1": {
            "merge_22ir_floor": 17.51,
            "chase_chains_12_issue_only": table["chase_chains_12"]["issue_ms_x1"],
            "core_splits_optimistic_0p625r_3ns": round(0.625 * R_X1 * 3.0 / 1e6, 2),
            "fixed_terms_cheapest_guard": 7.18,
            "total_zero_mispred_floor": round(
                17.51 + table["chase_chains_12"]["issue_ms_x1"] + 0.625 * R_X1 * 3.0 / 1e6 + 7.18,
                2,
            ),
        },
    }
    out_path = pathlib.Path("research/spi-foundations/out/core_floor_price.json")
    out_path.write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
