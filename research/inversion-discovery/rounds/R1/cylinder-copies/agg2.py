"""Aggregate cyl2.py JSONL (exact adaptive cylinder copies)."""
import json
import sys

import numpy as np

rs = [json.loads(l) for l in open(sys.argv[1])]
S = lambda f: sum(f(r) for r in rs)
n, m = S(lambda r: r["n"]), S(lambda r: r["m"])
print(f"blocks {len(rs)} n {n} m {m}; P1 {S(lambda r: r['P1'])} ({S(lambda r: r['P1'])/m:.4f} m);"
      f" h max {max(r['h_max'] for r in rs)}; piece width max {max(r['piece_width_max'] for r in rs)}")
h = np.sum([r["h_pairs_hist_log2"] for r in rs], axis=0)
print("pair horizon h>0 log2 hist", h.tolist(), "h=0", S(lambda r: r["h_zero"]))
c = np.sum([r["cj_any_hist_log2"] for r in rs], axis=0)
print("visitor c(j) (ANY) log2 hist", c.tolist(), "zero", S(lambda r: r["cj_any_zero"]), "max", max(r["cj_any_max"] for r in rs))
print("variant | decisions/m | copies/m | copied visits/m | copied bytes/n | mean copy visits | chased/m")
for key in rs[0]["greedy"]:
    g = lambda f: S(lambda r: r["greedy"][key][f])
    cp = g("copies")
    print(f"{key:16s} | {g('decisions')/m:.4f} | {cp/m:.5f} | {g('copied_visits')/m:.4f} | {g('copied_bytes')/n:.4f} |"
          f" {g('copied_visits')/max(cp,1):6.2f} | {g('chased')/m:.4f}")
