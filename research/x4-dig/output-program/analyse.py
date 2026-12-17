#!/usr/bin/env python3
"""analyse.py FILE.jsonl [CONTROL]: per (build, workers) medians and paired per-round ratios vs control."""
import json, math, statistics as st, sys
from collections import defaultdict
rows = [json.loads(l) for l in open(sys.argv[1])]
ctl = sys.argv[2] if len(sys.argv) > 2 else "Q"
groups = defaultdict(list)
for r in rows:
    groups[(r["build"], r["workers"])].append(r)
for (b, w), rs in sorted(groups.items()):
    arms = sorted({r["arm"] for r in rs}, key=lambda a: (a != ctl, a))
    by = {(r["arm"], r["round"]): r for r in rs}
    rounds = sorted({r["round"] for r in rs})
    print(f"## build={b} W={w} rounds={len(rounds)}")
    print("| arm | med API ms | med in-API core-ms | med user | med sys | CPU ratio gm [min,max] | wins | API ratio gm [min,max] |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|")
    for a in arms:
        xs = [by[(a, k)] for k in rounds if (a, k) in by]
        api = st.median(x["api_ms"] for x in xs); cpu = st.median(x["cpu_s"] for x in xs) * 1e3
        us = st.median(x["user_s"] for x in xs) * 1e3; ss = st.median(x["sys_s"] for x in xs) * 1e3
        if a == ctl:
            print(f"| {a} | {api:.1f} | {cpu:.1f} | {us:.1f} | {ss:.1f} | control | | |"); continue
        cr = [by[(a, k)]["cpu_s"] / by[(ctl, k)]["cpu_s"] for k in rounds if (a, k) in by and (ctl, k) in by]
        ar = [by[(a, k)]["api_ms"] / by[(ctl, k)]["api_ms"] for k in rounds if (a, k) in by and (ctl, k) in by]
        gm = lambda v: math.exp(sum(map(math.log, v)) / len(v))
        print(f"| {a} | {api:.1f} | {cpu:.1f} | {us:.1f} | {ss:.1f} | {gm(cr):.4f} [{min(cr):.3f}, {max(cr):.3f}] | {sum(c < 1 for c in cr)}/{len(cr)} | {gm(ar):.4f} [{min(ar):.3f}, {max(ar):.3f}] |")
    print()
