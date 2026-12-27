#!/usr/bin/env python3
"""Sums of ten.sh: lines read from memory and written to it a full block, by function, and the plans that waited in the same run.
usage: ten.py [-v]    -v: the functions with the most, means over the runs"""
import pathlib
import re
import sys
from statistics import mean

OUT = pathlib.Path(__file__).resolve().parents[5] / "target/cfe-apart/ten"
FULL = {"wikidata": 233, "x4": 932}


def functions(path):
    t, name, events = {}, None, None
    for l in path.open():
        if l.startswith("events:"):
            events = l.split()[1:]
        elif l.startswith("fn="):
            name = l[3:].strip()
        elif l[0].isdigit():
            a = t.setdefault(name, [0, 0])
            v = l.split()[1:]
            a[0] += int(v[events.index("DLmr")])
            a[1] += int(v[events.index("DLmw")])
    return t


for s, n in FULL.items():
    runs = {}
    for p in sorted(OUT.glob(f"*-{s}-*.txt")):
        t = functions(p.with_suffix(".cg"))
        w = re.search(r"waits: plans (\d+) waited (\d+) others ([\d.]+) most (\d+) buffers (\d+)", p.read_text())
        runs.setdefault(p.stem.split("-")[0], []).append((t, *map(float, w.groups())))
    arms = [a for a in "SJA" if a in runs]
    if not arms:
        continue
    print(f"{s}: a full block of {n}; plans that waited for an earlier block, others waiting when one is planned (mean, most), buffers made")
    base = None
    for a in arms:
        got = [[sum(v[k] for v in r[0].values()) / n for k in (0, 1)] for r in runs[a]]
        for g, r in zip(got, runs[a]):
            print(f"  {a}  read {g[0]:6.0f}  written {g[1]:7.0f} | waited {100 * r[2] / r[1]:3.0f}% of {r[1]:.0f}, others {r[3]:5.2f}, most {r[4]:2.0f}, buffers {r[5]:2.0f}")
        m = [mean(g[k] for g in got) for k in (0, 1)]
        base = base or m
        print(f"  {a}  mean of {len(got)}: read {m[0]:.0f} ({m[0] - base[0]:+.0f}), written {m[1]:.0f} ({m[1] - base[1]:+.0f})")
    if "-v" in sys.argv:
        names = {f for a in arms for r in runs[a] for f in r[0]}
        of = {(a, f): [mean(r[0].get(f, [0, 0])[k] for r in runs[a]) / n for k in (0, 1)] for a in arms for f in names}
        for f in sorted(names, key=lambda f: -max(of[a, f][0] for a in arms))[:9]:
            print("    ", f[:58].ljust(58), "  ".join(f"{a} {of[a, f][0]:6.0f}/{of[a, f][1]:6.0f}" for a in arms))
