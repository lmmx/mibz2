"""Recompute the Stage 2 summary from the raw per-repeat TSVs (columns: suite, regime, repeat,
arm, disc, tbl, prop, pad, C, E, C+E; ms summed over the 116 held-out blocks)."""
import csv
import statistics as st
import sys
from pathlib import Path

data = Path(sys.argv[1])
for run in ["run1_void", "run2_void"]:
    for b in ["baseline", "native"]:
        rows = list(csv.reader(open(data / f"heldout_{b}_{run}_repeats.tsv"), delimiter="\t"))
        for reg in ["WARM", "EVICT64"]:
            d = {}
            for r in rows:
                if r[1] == reg:
                    d.setdefault(r[3], {})[int(r[2])] = (float(r[8]), float(r[9]), float(r[10]))
            ce = lambda a: [d[a][i][2] for i in range(7)]
            c4, v4d, v4e = ce("ctrl_open_fwd_4lane"), ce("v4d_endpoint_direct7"), ce("v4e_bands_rle_u8")
            e4d = st.median(d["v4d_endpoint_direct7"][i][1] for i in range(7))
            e4e = st.median(d["v4e_bands_rle_u8"][i][1] for i in range(7))
            m = st.median
            spread = max(c4) / min(c4)
            print(
                f"{run} {b} {reg}: ctrl4 spread {spread:.4f} {'VALID' if spread <= 1.25 else 'VOID'}"
                f" | C+E med ctrl4 {m(c4):.2f} v4d {m(v4d):.2f} v4e {m(v4e):.2f}"
                f" | v4e/v4d {m(v4e) / m(v4d):.4f} paired v4e<v4d {sum(x < y for x, y in zip(v4e, v4d))}/7"
                f" | v4e/ctrl4 {m(v4e) / m(c4):.4f} v4d/ctrl4 {m(v4d) / m(c4):.4f}"
                f" | E med v4d {e4d:.2f} v4e {e4e:.2f} ({e4e / e4d:.3f}x)"
            )
