"""Paired timing of several builds of one timer, each run a fresh process.

    paired.py ROWS.tsv base=BIN,aa=BIN,new=BIN CORPUS_DIR name:threads:rounds:reps ...

BIN prints "milliseconds hash" for FILE THREADS REPS (timer.rs). Threads 0 is `decode` pinned to one
CPU. The order rotates each round. Prints the median paired ratio to the first build and its 95%
bootstrap interval, and appends every sample to ROWS.tsv. Any hash that differs stops the run.
"""
import random
import statistics
import subprocess
import sys

rows, builds, corpora, *cells = sys.argv[1:]
builds = dict(b.split("=") for b in builds.split(","))
names = list(builds)
random.seed(1)
for cell in cells:
    corpus, threads, rounds, reps = cell.split(":")
    rounds = int(rounds)
    ms = {n: [] for n in names}
    hashes = set()
    pin = ["taskset", "-c", "1"] if threads == "0" else []
    for r in range(rounds):
        k = r % len(names)
        for n in names[k:] + names[:k]:
            cmd = [*pin, builds[n], f"{corpora}/{corpus}.bz2", threads, reps]
            t, h = subprocess.run(
                cmd, capture_output=True, text=True, check=True
            ).stdout.split()
            ms[n].append(float(t))
            hashes.add(h)
            with open(rows, "a") as f:
                print(corpus, threads, r, n, t, h, sep="\t", file=f)
    assert len(hashes) == 1, (cell, hashes)
    base = ms[names[0]]
    line = f"{corpus:8} t{threads:3} {names[0]} {statistics.median(base):8.2f} ms"
    for n in names[1:]:
        q = [a / b for a, b in zip(ms[n], base)]
        boot = sorted(
            statistics.median(random.choices(q, k=rounds)) for _ in range(2000)
        )
        line += f" | {n} {statistics.median(q):.3f} [{boot[50]:.3f}, {boot[1949]:.3f}]"
    print(line, flush=True)
