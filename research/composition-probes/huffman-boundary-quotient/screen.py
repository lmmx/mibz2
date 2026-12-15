"""Full resident scanner per sample. Disjoint sequential process work only."""

import math
import random
import statistics as st
import subprocess as sp
import sys
from pathlib import Path

d = Path(sys.argv[1]).resolve()
trace = d / (sys.argv[2] + ".tsv")
rounds = int(sys.argv[3])
seed = int(sys.argv[4])
arms = sys.argv[5:]


def take(p):
    return int(Path("/proc", str(p.pid), "schedstat").read_text().split()[0])


def trial(p, k):
    before = take(p)
    print(k, file=p.stdin, flush=True)
    elapsed = int(p.stdout.readline())
    after = take(p)
    assert after > before and after - before < elapsed * 1.15
    return (after - before, elapsed)


if not trace.exists():
    procs = {}
    expected = None
    try:
        for a in arms:
            p = sp.Popen(
                ["taskset", "-c", "2", d / a / "probe", d.parent / "wiki", "time"],
                stdin=sp.PIPE,
                stdout=sp.PIPE,
                text=True,
            )
            procs[a] = p
            line = p.stdout.readline().strip()
            if expected is None:
                expected = line
            assert line == expected == "ready (431, 20357884080)"
        with trace.open("x") as f:
            for r in range(rounds + 1):
                for a in random.Random(seed + r).sample(arms, len(arms)):
                    cpu, wall = trial(procs[a], 2)
                    print(r, a, cpu, wall, sep="\t", file=f, flush=True)
    finally:
        for p in procs.values():
            p.stdin.close()
            if p.wait():
                raise ValueError("child failed")
rows = {}
for i, line in enumerate(trace.read_text().splitlines()):
    r, a, c, w = line.split()
    assert int(r) == i // len(arms)
    assert a == random.Random(seed + int(r)).sample(arms, len(arms))[i % len(arms)]
    rows[int(r), a] = (int(c) / 2e6, int(w) / 2e6)
assert len(rows) == len(arms) * (1 + rounds)
for i in range(2):
    print(["CPU", "wall"][i])
    for a in arms:
        data = [rows[r, a][i] for r in range(1, rounds + 1)]
        logs = [math.log(t / rows[r, arms[0]][i]) for r, t in enumerate(data, 1)]
        mu = st.mean(logs)
        delta = st.stdev(logs) * {11: 2.228, 15: 2.145}[rounds] / math.sqrt(rounds)
        print(
            a,
            round(st.median(data), 4),
            *[round(math.exp(q), 4) for q in [mu, mu - delta, mu + delta]],
            sum(x < 0 for x in logs),
        )
