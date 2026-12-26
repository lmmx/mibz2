"""Aggregate streaks_*.jsonl (literal streaks in tour order). Prints the tables used in literal-regime.md s2."""
import json
import sys

import numpy as np

f = sys.argv[1] if len(sys.argv) > 1 else "streaks_train.jsonl"
R = [json.loads(l) for l in open(f)]
n = len(R)
m = sum(r["m"] for r in R)
lit = sum(r["lit"] for r in R)
short = sum(r["short"] for r in R)
long_ = sum(r["long"] for r in R)
st = sum(r["streaks"] for r in R)
print(f"blocks {n}  m {m:,}  literal {lit:,} ({lit/m:.4f})  short {short:,}  long {long_:,}  streaks {st:,}  "
      f"mean streak {lit/st:.2f} visits")
keys = list(R[0]["hist"].keys())
print("\n| streak length (visits) | streaks | literal visits | share of literal visits |")
print("|---|---:|---:|---:|")
for k in keys:
    a = sum(r["hist"][k][0] for r in R)
    b = sum(r["hist"][k][1] for r in R)
    if a:
        print(f"| {k} | {a:,} | {b:,} | {b/lit:.4f} |")
names = {"0": "literal", "1": "short 2-16", "2": "long >16"}
print("\n| before -> after | streaks | literal visits | share |")
print("|---|---:|---:|---:|")
for k in R[0]["bracket"]:
    a = sum(r["bracket"][k][0] for r in R)
    b = sum(r["bracket"][k][1] for r in R)
    if a:
        print(f"| {names[k[0]]} -> {names[k[1]]} | {a:,} | {b:,} | {b/lit:.4f} |")
wh = np.sum([r["lit_w_hist"] for r in R], axis=0)
print("\nliteral rows by own L-run width: " + ", ".join(f"w{i} {wh[i]/lit:.3f}" for i in range(1, 17)))
s32 = sum(r["lit_in_streak32"] for r in R)
s32w1 = sum(r["lit_in_streak32_w1"] for r in R)
adj = sum(r["adj_lit_pairs"] for r in R)
eqw = sum(r["adj_eq_w"] for r in R)
eqw2 = sum(r["adj_eq_w2"] for r in R)
print(f"literal visits in streaks >= 32: {s32:,} ({s32/lit:.4f}); of them own width 1: {s32w1:,} ({s32w1/s32:.4f})")
print(f"adjacent literal pairs in tour order: {adj:,}; equal own width {eqw:,} ({eqw/adj:.4f}); "
      f"equal width >= 2 {eqw2:,} ({eqw2/adj:.4f})")
pl = [r["prev_len_mean_long"] for r in R if r["prev_len_mean_long"] > 0]
print(f"mean length of the long word before a long-bracketed streak (block means, mean of means): {np.mean(pl):.1f} B")
