#!/usr/bin/env python3
"""Analyze the 50-cell Callgrind additivity matrix vs frozen Wave 1 PREDICTIONS.md.

Computes exact deltas vs stock, empirical composition additivity ratios c = actual / sum(singles),
H81 vs b2v9 replication, tile16k interaction with A2/b2v9/LB64, 2 MiB vs 16 MiB LL cliff behavior,
and updated calibrated i9 whole-call estimates (with prefetch-hidden [1,4] vs exposed [4,12]
D1mr sensitivity for tile16k).
"""
from __future__ import annotations

import csv
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent.parent
RES = HERE / "results"


def main() -> None:
    rows = list(csv.DictReader((RES / "direct-callgrind-matrix.tsv").open(), delimiter="\t"))
    idx = {(r["variant"], r["corpus"], r["ll"]): {k: int(r[k]) for k in ("ll_verified_b", "Ir", "Dr", "Dw", "I1mr", "D1mr", "D1mw", "ILmr", "DLmr", "DLmw", "Bc", "Bcm", "Bi", "Bim")} for r in rows}

    variants = ["stock", "a2", "tile16k", "h81", "b2v9", "lb64", "a2_b2v9", "a2_b2v9_tile16k", "a2_h81_tile16k", "a2_lb64_tile16k"]
    cells = [("wiki_train", "2m"), ("wiki_train", "16m"), ("distinct_held", "2m"), ("elf_bin", "2m")]

    # Verify LL cache sizes were honored exactly
    for (v, c, ll), d in idx.items():
        expected = 2097152 if ll == "2m" else 16777216
        assert d["ll_verified_b"] == expected, f"LL mismatch {v} {c} {ll}: {d['ll_verified_b']}"

    def delta(v: str, c: str, ll: str, metric: str) -> int:
        return idx[(v, c, ll)][metric] - idx[("stock", c, ll)][metric]

    out = {"cells": {}, "additivity": {}, "h81_vs_b2v9": {}, "i9_model_update": {}}

    for c, ll in cells:
        print(f"\n=== CELL: {c} (LL={ll}) | stock: Ir={idx[('stock',c,ll)]['Ir']:,} Bcm={idx[('stock',c,ll)]['Bcm']:,} D1mr={idx[('stock',c,ll)]['D1mr']:,} DLmr={idx[('stock',c,ll)]['DLmr']:,} DLmw={idx[('stock',c,ll)]['DLmw']:,} ===")
        print(f"  {'variant':18s} {'dIr':>11s} {'dIr%':>7s} {'dBcm':>9s} {'dD1mr':>10s} {'dDLmr':>9s} {'dDLmw':>9s} {'dDLtot':>9s}")
        cell_data = {}
        sb = idx[("stock", c, ll)]
        for v in variants[1:]:
            di = delta(v, c, ll, "Ir")
            db = delta(v, c, ll, "Bcm")
            d1 = delta(v, c, ll, "D1mr")
            dr = delta(v, c, ll, "DLmr")
            dw = delta(v, c, ll, "DLmw")
            print(f"  {v:18s} {di:+11,d} {100*di/sb['Ir']:+6.2f}% {db:+9,d} {d1:+10,d} {dr:+9,d} {dw:+9,d} {dr+dw:+9,d}")
            cell_data[v] = {"dIr": di, "dIr_pct": round(100 * di / sb["Ir"], 4), "dBcm": db, "dD1mr": d1, "dDLmr": dr, "dDLmw": dw, "dDLtot": dr + dw}
        out["cells"][f"{c}__{ll}"] = cell_data

    print("\n=== EMPIRICAL ADDITIVITY RATIOS (actual / sum_of_singles) ===")
    combos = [
        ("a2_b2v9", ["a2", "b2v9"]),
        ("a2_b2v9_tile16k", ["a2", "b2v9", "tile16k"]),
        ("a2_h81_tile16k", ["a2", "h81", "tile16k"]),
        ("a2_lb64_tile16k", ["a2", "lb64", "tile16k"]),
    ]
    for c, ll in [("wiki_train", "2m"), ("wiki_train", "16m"), ("distinct_held", "2m")]:
        print(f"--- {c} (LL={ll}) ---")
        key = f"{c}__{ll}"
        out["additivity"][key] = {}
        for comp, parts in combos:
            row = {}
            msg = []
            for m in ("Ir", "Bcm", "D1mr", "DLmr", "DLmw"):
                act = delta(comp, c, ll, m)
                exp = sum(delta(p, c, ll, m) for p in parts)
                ratio = (act / exp) if abs(exp) >= 1000 else None
                row[m] = {"actual": act, "sum_singles": exp, "ratio": round(ratio, 3) if ratio is not None else None}
                if ratio is not None:
                    msg.append(f"{m}: {act:+,d}/{exp:+,d} ({ratio:.3f}x)")
            out["additivity"][key][comp] = row
            print(f"  {comp:18s} | " + "  ".join(msg))

    print("\n=== TILE16K INCREMENTAL INTERACTION (x_with_tile16k - x_without_tile16k) ===")
    for c, ll in [("wiki_train", "2m"), ("wiki_train", "16m"), ("distinct_held", "2m")]:
        print(f"--- {c} (LL={ll}) ---")
        for base, with_t in [("stock", "tile16k"), ("a2_b2v9", "a2_b2v9_tile16k")]:
            d1 = idx[(with_t, c, ll)]["D1mr"] - idx[(base, c, ll)]["D1mr"]
            di = idx[(with_t, c, ll)]["Ir"] - idx[(base, c, ll)]["Ir"]
            dl = (idx[(with_t, c, ll)]["DLmr"] + idx[(with_t, c, ll)]["DLmw"]) - (idx[(base, c, ll)]["DLmr"] + idx[(base, c, ll)]["DLmw"])
            print(f"  {with_t:18s} - {base:8s}: dD1mr={d1:+10,d}  dIr={di:+9,d}  dDLtot={dl:+8,d}")

    print("\n=== LB64 INCREMENTAL INTERACTION ON A2+tile16k vs BARE b2v9 ===")
    for c, ll in [("wiki_train", "2m"), ("wiki_train", "16m"), ("distinct_held", "2m"), ("elf_bin", "2m")]:
        d1_bare = idx[("lb64", c, ll)]["D1mr"] - idx[("b2v9", c, ll)]["D1mr"]
        dl_bare = (idx[("lb64", c, ll)]["DLmr"] + idx[("lb64", c, ll)]["DLmw"]) - (idx[("b2v9", c, ll)]["DLmr"] + idx[("b2v9", c, ll)]["DLmw"])
        d1_comp = idx[("a2_lb64_tile16k", c, ll)]["D1mr"] - idx[("a2_b2v9_tile16k", c, ll)]["D1mr"]
        dl_comp = (idx[("a2_lb64_tile16k", c, ll)]["DLmr"] + idx[("a2_lb64_tile16k", c, ll)]["DLmw"]) - (idx[("a2_b2v9_tile16k", c, ll)]["DLmr"] + idx[("a2_b2v9_tile16k", c, ll)]["DLmw"])
        di_bare = idx[("lb64", c, ll)]["Ir"] - idx[("b2v9", c, ll)]["Ir"]
        di_comp = idx[("a2_lb64_tile16k", c, ll)]["Ir"] - idx[("a2_b2v9_tile16k", c, ll)]["Ir"]
        print(f"  {c:14s} {ll:3s} | bare lb64-b2v9: dIr={di_bare:+11,d} dD1mr={d1_bare:+10,d} dDL={dl_bare:+9,d} | on a2+t16k: dIr={di_comp:+11,d} dD1mr={d1_comp:+10,d} dDL={dl_comp:+9,d}")

    print("\n=== b2v9 vs H81 REPLICATION (b2v9 - h81) ===")
    for c, ll in cells:
        di = idx[("b2v9", c, ll)]["Ir"] - idx[("h81", c, ll)]["Ir"]
        db = idx[("b2v9", c, ll)]["Bcm"] - idx[("h81", c, ll)]["Bcm"]
        d1 = idx[("b2v9", c, ll)]["D1mr"] - idx[("h81", c, ll)]["D1mr"]
        dl = (idx[("b2v9", c, ll)]["DLmr"] + idx[("b2v9", c, ll)]["DLmw"]) - (idx[("h81", c, ll)]["DLmr"] + idx[("h81", c, ll)]["DLmw"])
        print(f"  {c:14s} {ll:3s}: dIr={di:+10,d}  dBcm={db:+8,d}  dD1mr={d1:+9,d}  dDLtot={dl:+8,d}")
        out["h81_vs_b2v9"][f"{c}__{ll}"] = {"dIr": di, "dBcm": db, "dD1mr": d1, "dDLtot": dl}

    # Plug empirical wiki_train (scaled from 33.3 MB -> 838.8 MB x4 = 25.189x!) into i9 model
    # Note: A2 memset benefit ONLY manifests under multi-worker buffer swapping, so add A2's direct tape memset cut separately!
    scale_x4 = 838_800_784.0 / 33_300_030.0
    print(f"\n=== UPDATED ZERO-DOUBLE-COUNT i9 PROJECTION FROM MEASURED wiki_train (LL=2MiB, scale={scale_x4:.2f}x -> x4) ===")
    print(f"  {'variant':18s} {'no_d1_ms':>9s} {'t16k[1..4]':>13s} {'t16k[4..12]':>13s} {'low_bw':>8s} {'high_bw':>8s} {'api_mid':>8s}")
    cyc_per_wall_ms = 4.89e6 * 10.0  # 10 cores @ 4.89 GHz
    for v in variants[1:]:
        di_x4 = delta(v, "wiki_train", "2m", "Ir") * scale_x4
        db_x4 = delta(v, "wiki_train", "2m", "Bcm") * scale_x4
        d1_x4 = delta(v, "wiki_train", "2m", "D1mr") * scale_x4
        dl_x4 = (delta(v, "wiki_train", "2m", "DLmr") + delta(v, "wiki_train", "2m", "DLmw")) * scale_x4
        a2_ms = 0.0  # A2 memset removal is ALREADY inside Callgrind dIr + dDLmw!
        # Blended core (IPC=2.90, TAGE=0.75, c_DL=12.5)
        no_d1 = (di_x4 / 2.90 + db_x4 * 17.8 * 0.75 + dl_x4 * 12.5) / cyc_per_wall_ms + a2_ms
        # Sensitivity on D1mr only for tile16k variants vs non-tile16k
        d1_1_4 = (d1_x4 * 2.5) / cyc_per_wall_ms if "tile16k" in v else 0.0
        d1_4_12 = (d1_x4 * 8.0) / cyc_per_wall_ms if "tile16k" in v else 0.0
        lo_bw = (di_x4 / 2.95 + db_x4 * 17.8 * 0.90 + dl_x4 * 4.5 + (d1_x4 * 2.5 if "tile16k" in v else 0.0)) / cyc_per_wall_ms + a2_ms
        hi_bw = (di_x4 / 2.95 + db_x4 * 17.8 * 0.65 + dl_x4 * 20.5 + (d1_x4 * 4.0 if "tile16k" in v else 0.0)) / cyc_per_wall_ms + a2_ms
        api_mid = 125.77 + no_d1 + d1_1_4
        print(f"  {v:18s} {no_d1:+9.2f} {no_d1+d1_1_4:+13.2f} {no_d1+d1_4_12:+13.2f} {lo_bw:+8.2f} {hi_bw:+8.2f} {api_mid:8.2f}")
        out["i9_model_update"][v] = {
            "d_ms_no_d1": round(no_d1, 2),
            "d_ms_d1_2_5cyc": round(no_d1 + d1_1_4, 2),
            "d_ms_d1_8cyc": round(no_d1 + d1_4_12, 2),
            "d_ms_low_bw": round(lo_bw, 2),
            "d_ms_high_bw": round(hi_bw, 2),
            "api_mid_conservative": round(api_mid, 2),
        }

    (RES / "direct-wave2-analysis.json").write_text(json.dumps(out, indent=2) + "\n")


if __name__ == "__main__":
    main()
