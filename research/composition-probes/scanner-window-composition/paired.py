#!/usr/bin/env python3
"""The 2x2 of window and pool: paired.py BASE_EXE WINDOW_EXE FILE THREADS ROUNDS ROWS.tsv [POOL_ARM]

Each round runs the four arms once, in a rotated order that reverses every other round. Prints
geometric means of paired ratios with 95% t intervals, and the interaction (window's ratio on the
pool over its ratio on the scanner). Stops if any arm's bytes or CRC differ."""

import math
import subprocess
import sys

T95 = {7: 2.365, 9: 2.262, 11: 2.201, 15: 2.131, 19: 2.093, 23: 2.069}
base, window, path, threads, rounds, out = sys.argv[1:7]
pool = sys.argv[7] if len(sys.argv) > 7 else "pool"
ARMS = {"serial": (base, "serial"), "serial+window": (window, "serial"),
        "pool": (base, pool), "pool+window": (window, pool)}


def run(exe, arm, check=()):
    r = subprocess.run([exe, arm, path, threads, *check], capture_output=True, text=True, check=True)
    f = r.stdout.rstrip("\n").split("\t")
    return float(f[2]), float(f[3]), int(f[4]), f[5], f[6], f[7]


checked = {run(e, a, ["check"])[3:5] for e, a in ARMS.values()}
assert len(checked) == 1, checked
walls, rows = {a: [] for a in ARMS}, []
for r in range(-1, int(rounds)):
    order = list(ARMS)
    order = order[r % 4:] + order[: r % 4]
    for a in order if r % 2 else order[::-1]:
        wall, cpu, rss, *_, note = run(*ARMS[a])
        if r >= 0:
            walls[a].append(math.log(wall))
            rows.append(f"{r}\t{a}\t{wall}\t{cpu}\t{rss}\t{note}")
with open(out, "w") as f:
    f.write("round\tarm\twall_s\tcpu_s\trss_kib\tnote\n" + "\n".join(rows) + "\n")


def show(name, d):
    n = len(d)
    m = sum(d) / n
    h = T95[max(k for k in T95 if k < n)] * math.sqrt(sum((x - m) ** 2 for x in d) / (n - 1) / n)
    print(f"{name:32} {math.exp(m):.3f} [{math.exp(m - h):.3f}, {math.exp(m + h):.3f}]")


w = walls
sub = lambda a, b: [x - y for x, y in zip(w[a], w[b])]  # noqa: E731
print(path.split("/")[-1], threads, "threads", rounds, "rounds")
show("serial+window / serial", sub("serial+window", "serial"))
show("pool / serial", sub("pool", "serial"))
show("pool+window / pool", sub("pool+window", "pool"))
show("pool+window / serial", sub("pool+window", "serial"))
show("interaction", [a - b for a, b in zip(sub("pool+window", "pool"), sub("serial+window", "serial"))])
