#!/usr/bin/env python3
"""Paired per-round ratios vs a control label within the same build.

usage: score.py IN.jsonl [IN2.jsonl ...]
Labels are ARM.BUILD (e.g. P0.jcc). Control per build is Q.BUILD. Per process the median
over reps is taken; ratio per round = arm/control. Prints median ratio, min-max, wins, and
medians of api_ms / cpu_ms (in-API user+sys) / user / sys.
"""
import json, sys, os, statistics as st, collections
MIN = os.environ.get("SCORE_MIN") == "1"   # per-process minimum over reps instead of median
rows = [json.loads(l) for fn in sys.argv[1:] for l in open(fn)]
by = collections.defaultdict(lambda: collections.defaultdict(list))
for d in rows:
    by[(d["arm"], d.get("workers"))][d["round"]].append(d)
def agg(ds, k): return (min if MIN else st.median)(x[k] for x in ds)
for wk in sorted({k[1] for k in by}):
  labels = sorted({k[0] for k in by if k[1] == wk})
  builds = sorted({l.split(".")[1] for l in labels})
  for b in builds:
    ctl = f"Q.{b}"
    if (ctl, wk) not in by: continue
    print(f"== W={wk} build={b}")
    print(f"{'arm':10} {'n':>2} {'api_ms':>8} {'cpu_ms':>8} {'user_s':>7} {'sys_s':>7} {'cpuR med (boot95) wins':>32} {'apiR med (boot95) wins':>32}")
    for l in [x for x in labels if x.endswith("." + b)]:
        R = by[(l, wk)]; C = by[(ctl, wk)]
        rr = [r for r in R if r in C]
        cr = [agg(R[r], "cpu_ms") / agg(C[r], "cpu_ms") for r in rr]
        ar = [agg(R[r], "api_us") / agg(C[r], "api_us") for r in rr]
        allr = [x for r in R for x in R[r]]
        def ci(v):
            import random
            rnd = random.Random(7); bs = sorted(st.median(rnd.choices(v, k=len(v))) for _ in range(4000))
            return bs[100], bs[3899]
        s = lambda v: (lambda lo, hi: f"{st.median(v):.4f} ({lo:.3f},{hi:.3f}) {sum(x<1 for x in v)}/{len(v)}")(*ci(v))
        print(f"{l:10} {len(rr):>2} {agg(allr,'api_us')/1e3:8.1f} {agg(allr,'cpu_ms'):8.1f} {agg(allr,'user_s'):7.3f} {agg(allr,'sys_s'):7.3f} {s(cr):>32} {s(ar):>32}")
  # cross-build: same arm, jcc vs def
  for l in sorted({x.split(".")[0] for x in labels}):
    if (f"{l}.def", wk) in by and (f"{l}.jcc", wk) in by:
        D, J = by[(f"{l}.def", wk)], by[(f"{l}.jcc", wk)]
        rr = [r for r in D if r in J]
        v = [agg(J[r], "cpu_ms") / agg(D[r], "cpu_ms") for r in rr]
        print(f"W={wk} {l}: jcc/def cpu {st.median(v):.4f} [{min(v):.4f},{max(v):.4f}]")
