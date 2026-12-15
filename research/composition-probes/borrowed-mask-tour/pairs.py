"""Compare fresh-process serial decodes on each individual stream, counterbalanced."""

import argparse
import bz2
import hashlib
import os
import random
import statistics
import subprocess
from pathlib import Path

here = Path(__file__).resolve().parent
t = here.parents[2] / "target/borrowed-mask-tour"
p = argparse.ArgumentParser()
p.add_argument("label")
p.add_argument("arms", nargs="+")
p.add_argument("--rounds", type=int, default=4)
p.add_argument("--part", default="train")
args = p.parse_args()
source = (t / (args.part + ".bz2")).read_bytes()
windows = []
for i in range(6):
    d = bz2.BZ2Decompressor()
    raw = d.decompress(source)
    w = t / f"{args.part}{i}.bz2"
    w.write_bytes(source[: -len(d.unused_data)] if d.unused_data else source)
    windows.append((w, len(raw)))
    source = d.unused_data
assert not source
r = random.Random(608)
arms = ["stock", *args.arms]
ids = {a: hashlib.sha256((t / a / "run").read_bytes()).hexdigest() for a in arms}
results = Path(os.environ.get("BORROWED_RESULTS", here / "data"))
with (results / (args.label + ".tsv")).open("x") as f:
    print(
        "window pair arm wall_ms cpu_ns rss_kib bytes fold hash".replace(" ", "\t"),
        file=f,
    )
    obs = {a: [] for a in arms}
    for j in range(args.rounds):
        order = list(range(6))
        r.shuffle(order)
        for i in order:
            w, n = windows[i]
            if not j % 2:
                if i == order[0]:
                    schedules = {}
                sched = arms[:]
                r.shuffle(sched)
                schedules[i] = sched
            else:
                sched = schedules[i][::-1]
            checks = set()
            cur = {}
            for a in sched:
                row = subprocess.check_output(
                    ["taskset", "-c", "4", t / a / "run", "U", "serial", w, "1"],
                    text=True,
                ).split()
                assert int(row[9]) == n
                checks.add(tuple(row[9:12]))
                cur[a] = int(row[4])
                print(
                    w.stem,
                    j,
                    a,
                    row[2],
                    row[4],
                    row[5],
                    row[9],
                    row[11],
                    ids[a],
                    sep="\t",
                    file=f,
                    flush=True,
                )
            assert len(checks) == 1
            for a in arms:
                obs[a].append(cur[a] / cur["stock"])
    for a in arms:
        print(a, statistics.median(obs[a]), sum(x < 1 for x in obs[a]), len(obs[a]))
