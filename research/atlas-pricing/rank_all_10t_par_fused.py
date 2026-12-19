#!/usr/bin/env python3
"""Master atlas candidate builder & ranker on i9-10900K `10t_par_fused` via `research/cost-map/plan.py`.

Every atlas product is a choice of which rows `S ⊆ [0..n)` to keep.
This script gathers:
  - Shipped Open (`LIMIT = 16`) baseline + reference fixed-m microarch stack (`V6b + P6`)
  - All 36 WordIET row-selection policies (`results/rank3-wordiet-233.tsv`)
  - All 7 non-WordIET direct literal-bigram / Max-Cut contractions (`results/rank3-direct-233.tsv`)
  - Peak and representative F-bucket 1-hop skip points (`results/fbucket-1hop-233.tsv`)
  - Row relabelling (`results/relabel-233.tsv`: R1-R6 static + R8 oracle)
  - Word-length cap (`W_max = 16 B`) and inline slot widening (`INLINE = 32/64`)
  - Historical atlas products & online constructors (`retrospective-summary.json`, scaled 116 -> 233 Open blocks)

Writes `results/atlas-candidates-10t-par-fused.json` and runs `plan.py atlas-rank --mode 10t_par_fused`
so every candidate is ranked strictly by predicted `10t_par_fused` wall time (Wikidata x4 = 838.80 MB)
and evaluated against the planner's Rank-3 gate (`m` cut 25-40% and `C_add / S_m <= 0.35-0.50x`).
"""
from __future__ import annotations

import csv
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DIR = Path(__file__).resolve().parent
RES = DIR / "results"
sys.path.insert(0, str(ROOT / "research/cost-map"))
from plan import CostPlanner  # noqa: E402


def read_tsv(path: Path) -> list[dict[str, str]]:
    with path.open() as f:
        lines = [ln for ln in f if ln.strip() and not ln.startswith("#")]
    return list(csv.DictReader(lines, delimiter="\t"))


def main() -> None:
    planner = CostPlanner(build="default")
    # Matched VM -> i9 10T scaling factors on the 233 Open blocks:
    #   10T chase_or_walk = 36.94 ms (1x) vs VM 8L chase ~ 86.61 ms (rank3_row_search) / 96.51 ms (fbucket_1hop)
    #   10T wiring        = 12.02 ms (1x) vs VM wire_baseline = 35.31 ms -> ratio 0.3404x
    sc10 = planner.sc["10t_stream"]["stages"]
    wire_10t_x1 = sc10["wiring"]["ms_x4"]["median"] / 4.0
    chase_10t_x1 = sc10["chase_or_walk"]["ms_x4"]["median"] / 4.0

    candidates: list[dict] = []

    # 0. Baseline + fixed-m microarch reference + theoretical Rank-3 target reference
    candidates.append({
        "name": "BASE: Open (LIMIT=16, shipped)",
        "category": "baseline",
    })
    candidates.append({
        "name": "REF-microarch: V6b + P6 (fixed m)",
        "category": "reference",
        "impls": {"elimination": "V6_in_ctx", "elim_construct": "V6b", "spelling": "P6"},
    })
    candidates.append({
        "name": "TARGET-Rank3 (-35% m, C_add=25ms)",
        "category": "target_reference",
        "count_deltas": {"m": "-35%", "long_spells": "-15%"},
        "extra_ms_x1": 6.25,  # 25 ms on x4
    })

    # 1. WordIET row-selection policies (all 36 measured on 233 Open blocks)
    for r in read_tsv(RES / "rank3-wordiet-233.tsv"):
        pol = r["policy"]
        if pol == "baseline_L16":
            continue
        candidates.append({
            "name": f"WordIET:{pol}",
            "category": "wordiet_row_subset",
            "counts_override_x1": {
                "m": float(r["m"]),
                "strips": float(r["strips"]),
                "steps": float(r["steps"]),
                "bands": float(r["bands"]),
                "long_spells": float(r["long_spells"]),
            },
            "chase_l1_miss_override": float(r["l1_miss_8l"]),
            "chase_l2_miss_override": float(r["l2_miss_8l"]),
        })

    # 2. Non-WordIET direct literal-bigram / Max-Cut contractions (with real measured micro-kernel C_add!)
    for r in read_tsv(RES / "rank3-direct-233.tsv"):
        pol = r["policy"]
        vm_c = float(r["vm_contract_ms"])
        vm_ch_base = float(r["vm_chase_base_ms"])
        vm_to_i9_10t = chase_10t_x1 / vm_ch_base
        c_extra_10t_x1 = vm_c * vm_to_i9_10t
        candidates.append({
            "name": f"Direct:{pol}",
            "category": "direct_contraction" if "oracle" not in pol else "oracle",
            "counts_override_x1": {
                "m": float(r["m_new"]),
            },
            "chase_l1_miss_override": float(r["l1_miss_8l"]),
            "chase_l2_miss_override": float(r["l2_miss_8l"]),
            "extra_ms_x1": round(c_extra_10t_x1, 3),
        })

    # 3. F-bucket 1-hop skip (zero-chain, 4B/row standard Open, super-interval monotonic cursor)
    for r in read_tsv(RES / "fbucket-1hop-233.tsv"):
        k = int(r["k_bytes"])
        if k not in (1, 4, 8, 10, 12, 16):
            continue
        vm_base_w = float(r["vm_base_wire_ms"])
        vm_extra_w = float(r["vm_extra_wire_ms"])
        wire_vm_to_i9_10t = wire_10t_x1 / vm_base_w
        c_extra_10t_x1 = vm_extra_w * wire_vm_to_i9_10t
        candidates.append({
            "name": f"FBucket1Hop:K={k}",
            "category": "fbucket_1hop",
            "counts_override_x1": {
                "m": float(r["m_new"]),
            },
            "chase_l1_miss_override": float(r["l1_miss_8l"]),
            "chase_l2_miss_override": float(r["l2_miss_8l"]),
            "extra_ms_x1": round(c_extra_10t_x1, 3),
        })

    # 4. Row relabelling (static R1/R3/R4 + R8 oracle)
    for r in read_tsv(RES / "relabel-233.tsv"):
        st = r["strategy"]
        if st not in ("R1_byte_freq", "R3_band_greedy", "R4_radix_next_256", "R8_oracle_tour"):
            continue
        spec: dict = {
            "name": f"Relabel:{st}",
            "category": "oracle" if "oracle" in st else "relabel",
            "chase_l1_miss_override": float(r["l1_miss_8l"]),
            "chase_l2_miss_override": float(r["l2_miss_8l"]),
        }
        if "oracle" not in st:
            # Explicit conjugation cost on i9 10T via atlas primitive `conjugate_row_4b_l3`
            spec["extra_ops_x1"] = {"conjugate_row_4b_l3": planner.c1["m"]}
        candidates.append(spec)

    # 5. Word-length cap W_max=16B & Inline slot widening INLINE=32/64 (micro-kernel measured)
    candidates.append({
        "name": "WordCap:W_max=16B (0 LONG)",
        "category": "wordcap",
        "counts_override_x1": {
            "m": 26_567_581.0 + 9_813_213.0,
            "long_spells": 0.0,
        },
        "chase_l1_miss_override": 0.905,
        "chase_l2_miss_override": 0.445,
    })
    candidates.append({
        "name": "InlineWidth:INLINE=32 (AVX2)",
        "category": "inline_width",
        "counts_override_x1": {"long_spells": 1_241_741.0},
        # Micro-kernel measured +0.18 ns/word AVX2 store-split + L1d surcharge on 25.3M short words + +1.0 ms seal
        "extra_ms_x1": round((25_325_840.0 * 0.20) / 1e6 + 1.0, 3),
    })
    candidates.append({
        "name": "InlineWidth:INLINE=64 (AVX2)",
        "category": "inline_width",
        "counts_override_x1": {"long_spells": 661_385.0},
        "extra_ms_x1": round((25_906_196.0 * 0.50) / 1e6 + 1.3, 3),
    })

    # 6. Historical atlas products & constructors (scaled from 116 held-out blocks -> 233 Open blocks:
    #    byte ratio 209.698 / 104.399 = 2.0086x, 10T/1T frequency+L3 factor ~1.12x for C and ~1.15x for E)
    blk_scale = 209_697_662.0 / 104_398_845.0  # 2.0086
    t10_c = 1.12
    t10_e = 1.15
    hist_items = [
        # (name, m_116, c_116_1t_ms, e_116_1t_ms)
        ("Hist:top3gram-v5e_dir12",     2_832_044, 162.04, 11.14),
        ("Hist:top3gram-v5h_surgical",  2_832_044, 174.58, 11.14),
        ("Hist:top3gram-v4d (i9 meas)", 2_832_044, 236.21, 11.14),
        ("Hist:BandBipartite-v9 (nat)", 11_030_000, 104.33, 35.50),
        ("Hist:wf1-wavefront (i9 nat)", 2_832_044, 221.45, 13.04),
        ("Hist:top3gram-Cmax-oracle",   2_832_044,  64.44, 11.14),
    ]
    for nm, m116, c116, e116 in hist_items:
        candidates.append({
            "name": nm,
            "category": "historical_atlas",
            "counts_override_x1": {"m": m116 * blk_scale},
            "constructor_override_x1_ms": round(c116 * blk_scale * t10_c, 2),
            "consumer_override_x1_ms": round(e116 * blk_scale * t10_e, 2),
        })

    out_json = RES / "atlas-candidates-10t-par-fused.json"
    out_json.write_text(json.dumps({"mode": "10t_par_fused", "candidates": candidates}, indent=2) + "\n")

    # Run plan.py atlas-rank directly!
    res = subprocess.run(
        [sys.executable, str(ROOT / "research/cost-map/plan.py"), "atlas-rank", str(out_json), "--mode", "10t_par_fused"],
        check=True,
        capture_output=True,
        text=True,
    )
    print(res.stdout)

    # Also save JSON ranking output for programmatic use
    res_j = subprocess.run(
        [sys.executable, str(ROOT / "research/cost-map/plan.py"), "atlas-rank", str(out_json), "--mode", "10t_par_fused", "--json"],
        check=True,
        capture_output=True,
        text=True,
    )
    (RES / "atlas-ranking-10t-par-fused.json").write_text(res_j.stdout)


if __name__ == "__main__":
    main()
