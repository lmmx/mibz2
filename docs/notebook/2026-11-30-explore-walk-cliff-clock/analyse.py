"""Re-read text-walk-l3's counters.jsonl: clock within each event group, and the cliff against the k = 6 cells.

Usage: python3 -I analyse.py PATH/TO/counters.jsonl
Bundle: origin/evidence 93df8c47, text-walk-l3/run-20261130T065145Z.tar.gz,
sha256 9bdebca00a7488c73b0def2fc9227e461962589dd1836b550eb0d3d87f0b8497.
"""

import collections
import json
import statistics as st
import sys

rows = [json.loads(line) for line in open(sys.argv[1])]


def n(r, e):
    return float(r["counts"][e][0])


def med(xs):
    return st.median(xs)


cells = [("6-24", 8), ("6-24", 10), ("8-32", 8), ("8-32", 10)]
by = collections.defaultdict(list)
for r in rows:
    by[(r["arm"][-4:], r["threads"], r["group"])].append(r)

print("1. Clock: cycles / task-clock within group 3 (the same process counts both)")
for a, t in cells:
    v = [n(r, "cycles") / n(r, "task-clock") / 1e6 for r in by[(a, t, 3)]]
    print(f"  occ-{a} {t:2d} cores: median {med(v):.3f} GHz  range {min(v):.3f}-{max(v):.3f}")
print("   cross-group (group 0 cycles / group 3 task-clock), as in synthesis 47:")
for a, t in cells:
    c0 = med([n(r, "cycles") for r in by[(a, t, 0)]])
    tc = med([n(r, "task-clock") for r in by[(a, t, 3)]])
    print(f"  occ-{a} {t:2d} cores: {c0 / tc / 1e6:.3f} GHz")

print("\n2. Cycles, 10 cores over 8, per event group (medians of each cell)")
for a in ("8-32", "6-24"):
    for g in range(4):
        x8 = med([n(r, "cycles") for r in by[(a, 8, g)]])
        x10 = med([n(r, "cycles") for r in by[(a, 10, g)]])
        print(f"  occ-{a} group {g}: {x8 / 1e6:6.0f}M -> {x10 / 1e6:6.0f}M  {x10 / x8:.3f}")

print("\n3. The four cells in absolute terms (medians; M = 1e6)")
print(
    "  cell            wall ms  task-clock ms  cycles M  instr M  L1D-miss M  LLC-miss M"
    "  mem-stall M  L3-miss-stall M  non-L3 stall / L1D miss"
)
for a, t in cells:
    wall = med([r["wall"] * 1e3 for g in range(4) for r in by[(a, t, g)]])
    tc = med([n(r, "task-clock") for r in by[(a, t, 3)]])
    cyc = med([n(r, "cycles") for r in by[(a, t, 0)]])
    ins = med([n(r, "instructions") for r in by[(a, t, 0)]])
    l1 = med([n(r, "L1-dcache-load-misses") for r in by[(a, t, 1)]])
    llc = med([n(r, "LLC-load-misses") for r in by[(a, t, 1)]])
    ms = med([n(r, "cycle_activity.stalls_mem_any") for r in by[(a, t, 2)]])
    l3 = med([n(r, "cycle_activity.stalls_l3_miss") for r in by[(a, t, 2)]])
    print(
        f"  occ-{a} {t:2d} cores  {wall:7.1f}  {tc:13.1f}  {cyc / 1e6:8.0f}  {ins / 1e6:7.0f}"
        f"  {l1 / 1e6:10.1f}  {llc / 1e6:10.2f}  {ms / 1e6:11.0f}  {l3 / 1e6:15.0f}"
        f"  {(ms - l3) / l1:23.1f}"
    )
