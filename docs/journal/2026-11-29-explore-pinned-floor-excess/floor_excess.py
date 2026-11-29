#!/usr/bin/env python3
"""Pinned wall as floor x excess, from an ab runs.jsonl with per-thread CPU.

floor = max(W/nw, cpu/t, S): W the workers' summed CPU (threads named mibz2-<n>), nw their
count, cpu the process CPU, t the CPUs the run was pinned to, S the scanner's CPU.
excess = wall / floor. Usage: floor_excess.py RUNS.jsonl [CORPUS|-] [CPUS]
(CPUS: the pinned CPU count for runs pinned from outside, e.g. by taskset, which ab does not record)
"""

import collections, json, statistics as st, sys

cells = collections.defaultdict(list)
corpus = sys.argv[2] if len(sys.argv) > 2 and sys.argv[2] != "-" else None
forced = int(sys.argv[3]) if len(sys.argv) > 3 else None
for line in open(sys.argv[1]):
    r = json.loads(line)
    if r.get("termination", "success") != "success" or not r.get("thread_cpu"):
        continue
    if corpus and r.get("corpus") != corpus:
        continue
    cpus = r.get("cpus")
    if forced:
        t = forced
    elif not cpus or cpus == "all":
        continue  # unpinned: no CPU budget to divide by
    else:
        t = len(cpus.split(","))
    tc = {k: float(v) for k, v in (p.split("=") for p in r["thread_cpu"].split())}
    w = [v for k, v in tc.items() if k.startswith("mibz2-") and k[6:].isdigit()]
    if not w:
        continue
    floor = max(sum(w) / len(w), r["cpu"] / t, tc.get("mibz2-scan", 0.0))
    cells[(t, r["arm"], len(w))].append((r["wall"], floor))
print("cpus arm nw n wall_med floor_med excess_med")
for (t, arm, nw), v in sorted(cells.items()):
    print(
        t,
        arm,
        nw,
        len(v),
        f"{st.median(x[0] for x in v):.4f}",
        f"{st.median(x[1] for x in v):.4f}",
        f"{st.median(x[0] / x[1] for x in v):.3f}",
    )
