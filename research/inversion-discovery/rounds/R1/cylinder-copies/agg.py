"""Aggregate cyl.py JSONL output: per family and k, totals and fractions; adaptive greedy totals."""
import json
import sys

rs = [json.loads(l) for l in open(sys.argv[1])]
S = lambda f: sum(f(r) for r in rs)
n = S(lambda r: r["n"])
m = S(lambda r: r["m"])
print(f"blocks {len(rs)} ids {[r['id'] for r in rs][:12]}{'...' if len(rs) > 12 else ''} n {n} m {m}")
ks = list(rs[0]["fam"].keys())
fams = list(rs[0]["fam"][ks[0]].keys())
print("family k | cylinders cyl/m | aligned | hits hits/aligned | copied visits/m | copied bytes/n | hits_seg/aligned | seg bytes/n | class any-earlier")
for f in fams:
    for k in ks:
        g = lambda key: S(lambda r: r["fam"][k][f].get(key, 0))
        cyl, al, h, hb, hs, hbs = g("cylinders"), g("aligned"), g("hits"), g("hit_bytes"), g("hits_seg"), g("hit_bytes_seg")
        extra = ""
        if f == "CLASS":
            extra = f" any {g('hits_any_earlier')} ({g('hits_any_earlier')/al:.4f}) bytes {g('hit_bytes_any_earlier')/n:.4f}"
        print(f"{f:5s} {k:>2s} | {cyl:9d} {cyl/m:.4f} | {al:8d} | {h:8d} {h/al:.4f} | {int(k)*h/m:.4f} | {hb/n:.4f} |"
              f" {hs/al:.4f} | {hbs/n:.4f}{extra}")
if "adaptive" in rs[0]:
    print("adaptive greedy (decisions = lookups; copied visits/m; copied bytes/n; mean copy visits)")
    for key in rs[0]["adaptive"]:
        if key.endswith("hist"):
            continue
        g = lambda f: S(lambda r: r["adaptive"][key][f])
        c = g("copies")
        print(f"{key:18s} decisions {g('decisions'):9d} ({g('decisions')/m:.4f} m) copies {c:8d} copied_visits {g('copied_visits')/m:.4f}"
              f" bytes {g('copied_bytes')/n:.4f} mean {g('copied_visits')/max(c,1):.2f} chased {g('chased')/m:.4f}")
    import numpy as np
    for name in ("D", "LL"):
        h = np.sum([r["adaptive"][f"{name}_cj_hist"] for r in rs], axis=0)
        print(name, "c(j) hist 0..16", h[:17].tolist(), ">=17", int(h[17:].sum()), "cap64", int(h[-1]))
    print("monotone violations", S(lambda r: r["adapt_monotone_violations"]))
