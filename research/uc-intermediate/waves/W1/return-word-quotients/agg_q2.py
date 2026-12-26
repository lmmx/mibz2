"""Aggregate q2_train.jsonl (117 x1 TRAIN blocks) into the invariant table (sums and per-block ranges)."""
import json, sys
import numpy as np
rows = [json.loads(l) for l in open(sys.argv[1] if len(sys.argv) > 1 else "q2_train.jsonl")]
rows.sort(key=lambda r: r["id"])
N = len(rows); assert N in (117, 60), N
S = lambda k: sum(r[k] for r in rows)
m = S("m"); lit = S("lit")
print(f"blocks {len(rows)}  n {S('n'):,}  m {m:,}  lit {lit:,} ({lit/m:.4f})  long {S('long'):,}  words {S('words'):,}  bands {S('bands'):,}")
def frac(k, base=m):
    v = np.array([r[k] / r["m"] for r in rows])
    return f"{S(k):>12,}  {S(k)/base:.4f}  [{v.min():.4f}, {v.max():.4f}]"
for q in ("b1", "b2", "w1", "w2", "w3", "w4", "w8"):
    Hm = sum(r[q + "_H"] * r[q + "_n"] for r in rows) / S(q + "_n")
    print(f"{q}: ctx {S(q+'_ctx'):>10,}  edges {S(q+'_edges'):>10,} ({S(q+'_edges')/m:.4f} m)  det {frac(q+'_det')}  rdet {frac(q+'_rdet')}  H {Hm:.3f} bits/visit")
for k in ("b1_det_lit", "w1_det_lit", "w2_det_lit"):
    print(f"{k}: {S(k):,} ({S(k)/lit:.4f} of literal visits)")
for k in ("P1", "P2", "fan1_visits", "coh_visits", "coh_visits_w2", "kgram8_distinct", "kgram32_distinct",
          "twin_lit_32", "twin_lit_256", "twin_lit_any"):
    print(f"{k}: {frac(k)}")
for k in ("twin_lit_32", "twin_lit_256"):
    print(f"{k} / lit: {S(k)/lit:.4f}")
# derived sequences
for j, name in enumerate(["top1", "top2", "top3", "topLONG"]):
    ret = dist = 0; L = []
    for r in rows:
        ds = r["derived"]
        if j < 3:
            d = ds[j] if len(ds) > j and ds[j]["ulen"] >= 0 else None
        else:
            d = [x for x in ds if x["ulen"] > 16]
            d = d[-1] if d else None
        if d:
            ret += d["returns"]; dist += d["distinct"]; L.append(d["mean_len"])
    print(f"derived {name}: returns {ret:,} distinct {dist:,} distinct/returns {dist/ret:.4f}  mean return length {np.mean(L):.1f} codes")
