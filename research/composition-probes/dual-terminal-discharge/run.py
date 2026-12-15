"""Run shuffled one-worker screens and rescore the original logs."""

import hashlib
import math
import random
import statistics as st
import subprocess as sp
import sys
from pathlib import Path

d = Path(sys.argv[1]).resolve()
mode = sys.argv[2]
tag = sys.argv[3]
rounds = int(sys.argv[4])
seed = int(sys.argv[5])
arms = sys.argv[6:]
trials = [
    (r, a)
    for r in range(rounds + 1)
    for a in random.Random(seed + r).sample(arms, len(arms))
]
p = d / (tag + ".log")
if mode == "run":
    for name, digest in [
        ("wiki", "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"),
        ("ref", "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"),
    ]:
        assert hashlib.sha256((d.parent / name).read_bytes()).hexdigest() == digest
    with p.open("x") as f:
        for r, a in trials:
            child = sp.run(
                [
                    "taskset",
                    "-c",
                    "2",
                    d / a / "probe",
                    d.parent / "wiki",
                    d.parent / "ref",
                ],
                stderr=sp.PIPE,
                text=True,
                check=True,
            )
            for row in child.stderr.splitlines():
                assert row.split()[0] in ("b", "p"), row
                print(r, a, row, file=f)
            f.flush()
stats = {}
detail = {}
for row in p.read_text().splitlines():
    r, a, kind, *x = row.split()
    dst = stats if kind == "b" else detail
    dst.setdefault((int(r), a), []).append(tuple(map(int, x)))
assert set(stats) == set(trials)
for r, a in trials:
    data = stats[r, a]
    assert len(data) == 233
    assert [sum(c) for c in zip(*data)][:3] == [209697662, 26567581, 755021]
    assert [i[:3] for i in data] == [i[:3] for i in stats[0, arms[0]]]
vals = {}
for a in arms:
    ns = [sum(row[-1] for row in stats[r, a]) * 1e-6 for r in range(1, rounds + 1)]
    vals[a] = ns
    print(
        a,
        "median ms",
        round(st.median(ns), 4),
        "nodes, moves, spans, hits",
        *[sum(c) for c in list(zip(*stats[0, a]))[3:7]],
    )
    if detail:
        print(
            "parts",
            *[
                round(
                    st.median(
                        sum(c[i] for c in detail[r, a]) / 1e6
                        for r in range(1, rounds + 1)
                    ),
                    4,
                )
                for i in range(len(detail[0, a][0]))
            ],
        )
for a in arms:
    if a in ["stock", "flat", "pop"]:
        continue
    for base in arms[:3]:
        logs = [math.log(l / r) for l, r in zip(vals[a], vals[base])]
        mean = st.mean(logs)
        e = (
            {7: 2.447, 9: 2.306, 11: 2.228, 13: 2.179, 15: 2.145}[rounds]
            * st.stdev(logs)
            / math.sqrt(rounds)
        )
        print(
            a,
            base,
            *[round(math.exp(x), 4) for x in [mean, mean - e, mean + e]],
            sum(x < 0 for x in logs),
            "wins",
        )
