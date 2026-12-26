"""Aggregate chainfree.py output (robust to interleaved lines). Prints the B2 census tables."""
import json
import sys

import numpy as np

f = sys.argv[1]
s = open(f).read()
dec = json.JSONDecoder()
i = 0
R = []
while i < len(s):
    while i < len(s) and s[i].isspace():
        i += 1
    if i >= len(s):
        break
    o, j = dec.raw_decode(s, i)
    R.append(o)
    i = j
R.sort(key=lambda r: r["id"])
assert len(set(r["id"] for r in R)) == len(R)
open(f.replace(".raw", ".jsonl"), "w").write("".join(json.dumps(r) + "\n" for r in R))
m = sum(r["m"] for r in R)
lit = sum(r["lit"] for r in R)
print(f"blocks {len(R)}  m {m:,}  literal {lit:,}")
print("\n| order | candidates (gathers) | cand / m | J | dead | dead / m | dead / literal | J / dead | dead / cand | "
      "pairs sum | pairs max | regions / block |")
print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
summ = {}
for k in ("asc", "desc", "dasc", "ddesc"):
    c = sum(r[k]["cand"] for r in R)
    J = sum(r[k]["J"] for r in R)
    d = sum(r[k]["dead"] for r in R)
    p = [r[k]["pairs"] for r in R]
    rg = np.mean([r[k]["regions"] for r in R])
    print(f"| {k} | {c:,} | {c/m:.4f} | {J:,} | {d:,} | {d/m:.4f} | {d/lit:.4f} | {J/d:.4f} | {d/c:.4f} | "
          f"{sum(p):,} | {max(p)} | {rg:.0f} |")
    G = np.sum([r[k]["gather"] for r in R], axis=0)
    dc = np.sum([r[k]["dead_cls"] for r in R], axis=0)
    summ[k] = dict(cand=c, J=J, dead=d, pairs=sum(p), pairs_max=max(p), regions_mean=float(rg), gather=G.tolist(),
                   dead_cls=dc.tolist())
ad = dict(J=sum(r["asc+desc"]["J"] for r in R), dead=sum(r["asc+desc"]["dead"] for r in R))
print(f"| asc+desc (not chain-free) | - | - | {ad['J']:,} | {ad['dead']:,} | {ad['dead']/m:.4f} | {ad['dead']/lit:.4f} | "
      f"{ad['J']/ad['dead']:.4f} | - | - | - | - |")
names = ["lit w=1", "lit w>=2", "non-literal"]
print("\ncandidate gather locality (LRU 32 KiB / 256 KiB lines, sweep order), by y class")
print("| order | y class | gathers | L1 | L2 | L2 miss |")
print("|---|---|---:|---:|---:|---:|")
for k in ("asc", "desc"):
    G = np.array(summ[k]["gather"])
    for c in range(3):
        t = G[c].sum()
        print(f"| {k} | {names[c]} | {t:,} | {G[c,0]/t:.3f} | {G[c,1]/t:.3f} | {G[c,2]/t:.3f} |")
    t = G.sum()
    print(f"| {k} | all | {t:,} | {G[:,0].sum()/t:.3f} | {G[:,1].sum()/t:.3f} | {G[:,2].sum()/t:.3f} |")
    dc = summ[k]["dead_cls"]
    print(f"| {k} | dead rows w=1 / w>=2 | {dc[0]:,} / {dc[1]:,} | | | |")
per = np.array([r["desc"]["dead"] / r["m"] for r in R])
print(f"\ndesc dead/m per block: min {per.min():.4f} p10 {np.percentile(per,10):.4f} median {np.median(per):.4f} "
      f"max {per.max():.4f}")
json.dump(dict(blocks=len(R), m=m, lit=lit, orders=summ, asc_desc=ad), open(f.replace(".raw", "_summary.json"), "w"),
          indent=1)
