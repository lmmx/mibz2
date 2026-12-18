"""Summarise walk-screen.tsv: each variant against base, over the same blocks."""

import csv, statistics as st, sys

rows = list(csv.DictReader(open(sys.argv[1]), delimiter="\t"))
by = {}
for r in rows:
    by.setdefault(r["variant"], {})[r["block"]] = r
base = by["base"]
print("variant\tblocks\tmean_us\tsum_ratio\tmedian_ratio\tmin\tmax\tL3_loads\tL2_loads\tspan_us")
for v, d in by.items():
    rat = [int(d[b]["estimate_cycles"]) / int(base[b]["estimate_cycles"]) for b in d]
    print(
        f"{v}\t{len(d)}\t{st.mean(int(d[b]['estimate_cycles']) / 4.9e3 for b in d):.1f}\t"
        f"{sum(int(d[b]['estimate_cycles']) for b in d) / sum(int(base[b]['estimate_cycles']) for b in d):.3f}\t"
        f"{st.median(rat):.3f}\t{min(rat):.3f}\t{max(rat):.3f}\t{st.mean(int(d[b]['L3']) for b in d):.0f}\t"
        f"{st.mean(int(d[b]['L2']) for b in d):.0f}\t{st.mean(int(d[b]['span_cycles']) for b in d) / 4.9e3:.1f}"
    )
