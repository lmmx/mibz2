"""Score a run.sh output: per (build, arm), median over processes of the per-process median of
rounds 1..2 (round 0 warms), and paired ratios against arm `none` of the same build and cycle.

usage: python3 -B score.py RESULTS_FILE [BASE_ARM]
"""
import re
import statistics as st
import sys
from collections import defaultdict

path = sys.argv[1]
base = sys.argv[2] if len(sys.argv) > 2 else "none"
rows = defaultdict(lambda: defaultdict(list))  # (build, arm) -> cycle -> [dict]
for line in open(path):
    if not line.startswith("cycle"):
        continue
    t = line.split()
    cyc, build, arm, rnd = int(t[1]), t[3], t[5], int(t[7])
    kv = dict(zip(t[8::2], t[9::2]))
    if rnd == 0:
        continue
    rows[(build, arm)][cyc].append({k: float(v) for k, v in kv.items() if re.match(r"^[\d.]+$", v)})


def proc(build, arm, key):
    return {c: st.median(r[key] for r in rs) for c, rs in rows[(build, arm)].items()}


keys = ["core_ms", "api_ms", "huff_ms", "front_ms"]
builds = sorted({b for b, _ in rows})
arms = []
for _, a in rows:
    if a not in arms:
        arms.append(a)
print(f"{'build':5} {'arm':6} {'n':>2} " + " ".join(f"{k:>10}" for k in keys)
      + "  core ratio [min,max]   api ratio [min,max]   core saved %")
for b in builds:
    bc = proc(b, base, "core_ms")
    ba = proc(b, base, "api_ms")
    for a in arms:
        if (b, a) not in rows:
            continue
        meds = [st.median(proc(b, a, k).values()) for k in keys]
        c = proc(b, a, "core_ms")
        w = proc(b, a, "api_ms")
        rc = [c[i] / bc[i] for i in c if i in bc]
        rw = [w[i] / ba[i] for i in w if i in ba]
        print(f"{b:5} {a:6} {len(c):2} " + " ".join(f"{m:10.1f}" for m in meds)
              + f"  {st.median(rc):.4f} [{min(rc):.3f},{max(rc):.3f}]"
              + f"  {st.median(rw):.4f} [{min(rw):.3f},{max(rw):.3f}]"
              + f"  {100 * (1 - st.median(rc)):6.2f}")
