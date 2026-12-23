#!/usr/bin/env python3
"""Paired, rotated screen. screen.py EXE FILE WORKERS ROUNDS PAGES ARM[:TILE]... ; rows to stdout,
geometric-mean ratios to the first arm with t intervals to stderr."""
import json
import math
import statistics as st
import subprocess
import sys

exe, file, workers, rounds, pages, *arms = sys.argv[1:]
T = {3: 4.303, 4: 3.182, 5: 2.776, 6: 2.571, 7: 2.447, 8: 2.365, 9: 2.306, 10: 2.262, 12: 2.201, 14: 2.160, 16: 2.131, 24: 2.069}
rows = {a: [] for a in arms}
for r in range(int(rounds)):
    order = arms[r % len(arms):] + arms[: r % len(arms)]
    if r % 2:
        order = order[::-1]
    for a in order:
        arm, _, tile = a.partition(":")
        o = subprocess.run([exe, file, arm, workers, tile or "32", pages], check=True, capture_output=True, text=True).stdout
        row = json.loads(o) | {"round": r, "file": file, "pages": pages}
        assert row["out"] == "some", row
        rows[a].append(row)
        print(json.dumps(row), flush=True)
n = int(rounds)
for a in arms:
    d = [math.log(x["ms"] / y["ms"]) for x, y in zip(rows[a], rows[arms[0]])]
    m, h = st.mean(d), T[n] * st.stdev(d) / math.sqrt(n) if a != arms[0] else 0
    med = lambda k: st.median(x[k] for x in rows[a])
    print(f"{file.split('/')[-1]:28} {pages} {workers}w {a:7} ms {med('ms'):7.1f} usr {med('user'):7.1f} sys {med('sys'):6.1f} flt {med('flt'):8.0f} rss {med('rss'):6.0f}  "
          f"{math.exp(m):.4f} [{math.exp(m-h):.4f}, {math.exp(m+h):.4f}] wins {sum(x < 0 for x in d)}/{n}", file=sys.stderr)
