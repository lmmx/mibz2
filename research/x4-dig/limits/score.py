"""Medians and paired ratios against arm L per build (research only).
usage: python3 -B score.py RUN.jsonl [CONTROL]"""
import json, sys, statistics as st, math
from collections import defaultdict
rows = [json.loads(l) for l in open(sys.argv[1])]
ctrl = sys.argv[2] if len(sys.argv) > 2 else "L"
# per (build, arm, outer): median of the process's timed calls
per = defaultdict(list)
for r in rows:
    per[(r["build"], r["arm"], r["outer"])].append(r)
def med(xs): return st.median(xs)
cell = {}
for k, rs in per.items():
    cell[k] = {m: med([r[m] for r in rs]) for m in ("api_ms", "core_ms", "user_ms", "sys_ms", "minflt")}
    stg = defaultdict(list)
    for r in rs:
        for s, v in r["stages"].items(): stg[s].append(v)
    cell[k]["stages"] = {s: med(v) for s, v in stg.items()}
builds = sorted({k[0] for k in cell}); arms = sorted({k[1] for k in cell})
for b in builds:
    print(f"== build {b}")
    print(f"{'arm':10} {'n':>2} {'api_ms':>8} {'core_ms':>8} {'user':>7} {'sys':>6} | core ratio [min,max] gm  | api ratio gm | wins(core)")
    for a in arms:
        ks = sorted(o for (bb, aa, o) in cell if bb == b and aa == a)
        if not ks: continue
        c = [cell[(b, a, o)] for o in ks]
        line = f"{a:10} {len(ks):2} {med([x['api_ms'] for x in c]):8.1f} {med([x['core_ms'] for x in c]):8.1f} {med([x['user_ms'] for x in c]):7.1f} {med([x['sys_ms'] for x in c]):6.1f}"
        pairs = [o for o in ks if (b, ctrl, o) in cell]
        if a != ctrl and pairs:
            rc = [cell[(b, a, o)]["core_ms"] / cell[(b, ctrl, o)]["core_ms"] for o in pairs]
            ra = [cell[(b, a, o)]["api_ms"] / cell[(b, ctrl, o)]["api_ms"] for o in pairs]
            gm = lambda xs: math.exp(sum(map(math.log, xs)) / len(xs))
            line += f" | {gm(rc):.4f} [{min(rc):.4f},{max(rc):.4f}] | {gm(ra):.4f} [{min(ra):.4f},{max(ra):.4f}] | {sum(x < 1 for x in rc)}/{len(rc)}"
        print(line)
    print("  stage medians (thread-CPU ms, summed over workers):")
    stages = sorted({s for k in cell if k[0] == b for s in cell[k]["stages"]})
    keep = [s for s in ["candidates", "huff", "front_runs", "c_pass1", "c_finish", "construct", "capture", "try_program", "finish_prog", "worker_total"] if s in stages]
    print("  " + f"{'arm':10}" + "".join(f"{s[:11]:>12}" for s in keep))
    for a in arms:
        ks = [o for (bb, aa, o) in cell if bb == b and aa == a]
        if ks:
            print("  " + f"{a:10}" + "".join(f"{med([cell[(b, a, o)]['stages'].get(s, 0) for o in ks]):12.1f}" for s in keep))
