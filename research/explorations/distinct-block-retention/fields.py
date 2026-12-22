#!/usr/bin/env python3
"""Field attribution: per sample group, each JSON field's byte share and retention rate (Open,
n >= 800k), and the exact decomposition of the m/n gap into mix and rate terms."""
import csv, sys
from collections import defaultdict
blocks = {(r["sample"], r["file"], r["block"]): r for r in csv.DictReader(open("results/blocks.tsv"), delimiter="\t")}
def group(s, f):
    if s == "bench1019": return "A"
    if s == "prefix1214": return "D"
    return "B" if int(f[1:3]) % 2 else "C"
CLASS = [  # (class, predicate on field name)
    ("struct", lambda k: k == "s"),
    ("keys", lambda k: k.startswith("k:")),
    ("statement/claim id (GUID)", lambda k: k == "id"),
    ("hash (40 hex)", lambda k: k == "hash"),
    ("label/description/alias value", lambda k: k == "value"),
    ("sitelink title", lambda k: k == "title"),
    ("numbers", lambda k: k.endswith("#num")),
    ("entity refs (Q/P ids)", lambda k: k in ("numeric-id", "entity-type") or k == "property"),
    ("language codes", lambda k: k == "language"),
    ("site codes", lambda k: k == "site"),
    ("type/datatype tags", lambda k: k in ("type", "datatype", "snaktype", "rank", "entity-type")),
    ("time/amount/unit/etc", lambda k: k in ("time", "amount", "unit", "upperBound", "lowerBound", "calendarmodel", "timezone", "before", "after", "precision", "globe", "latitude", "longitude")),
]
def cls(k):
    for c, p in CLASS:
        if p(k): return c
    return "other"
acc = defaultdict(lambda: defaultdict(lambda: [0, 0, 0]))
top = defaultdict(lambda: defaultdict(lambda: [0, 0]))
for r in csv.DictReader(open(sys.argv[1]), delimiter="\t"):
    b = blocks[(r["sample"], r["file"], r["block"])]
    if not r["route"].startswith("open") or int(b["n"]) < 800_000:
        continue
    g = group(r["sample"], r["file"])
    v = acc[g][cls(r["field"])]
    for i, k in enumerate(("bytes", "retained", "literal")):
        v[i] += int(r[k])
    t = top[g][r["field"]]
    t[0] += int(r["bytes"]); t[1] += int(r["retained"])
for g in sorted(acc):
    n = sum(v[0] for v in acc[g].values()); m = sum(v[1] for v in acc[g].values())
    print(f"== group {g}: n {n} m {m} m/n {m/n:.4f}")
    print(f"   {'class':32s} share  rate   lit/ret  contrib(m/n)")
    for c, v in sorted(acc[g].items(), key=lambda x: -x[1][1]):
        print(f"   {c:32s} {v[0]/n:.4f} {v[1]/max(v[0],1):.4f} {v[2]/max(v[1],1):.3f}  {v[1]/n:.4f}")
def decomp(a, d):
    na = sum(v[0] for v in acc[a].values()); nd = sum(v[0] for v in acc[d].values())
    cs = set(acc[a]) | set(acc[d])
    print(f"\n== decomposition of m/n gap {d} - {a}")
    tm = tr = 0
    rows = []
    for c in cs:
        sa = acc[a][c][0] / na; sd = acc[d][c][0] / nd
        ra = acc[a][c][1] / max(acc[a][c][0], 1); rd = acc[d][c][1] / max(acc[d][c][0], 1)
        mix = (sd - sa) * ra; rate = sd * (rd - ra)
        tm += mix; tr += rate; rows.append((c, mix, rate))
    for c, mix, rate in sorted(rows, key=lambda x: -(x[1] + x[2])):
        print(f"   {c:32s} mix {mix:+.4f}  rate {rate:+.4f}  total {mix+rate:+.4f}")
    print(f"   {'TOTAL':32s} mix {tm:+.4f}  rate {tr:+.4f}  total {tm+tr:+.4f}")
decomp("A", "D"); decomp("A", "B")
for g in ("A", "D"):
    n = sum(v[0] for v in top[g].values())
    print(f"\n== top fields by retained rows, group {g}")
    for f, v in sorted(top[g].items(), key=lambda x: -x[1][1])[:18]:
        print(f"   {f:28s} share {v[0]/n:.4f} rate {v[1]/max(v[0],1):.4f} contrib {v[1]/n:.4f}")
