"""Paired VM timings of the in-memory lent reader: `pair.py OUT.jsonl WORKERS ROUNDS FILE...`.

`BIN_STOCK` and `BIN_CAND` are builds of lp.rs on the two commits. A process is one sample, and the
two arms' order is shuffled in each round. `pair.py --read OUT.jsonl` prints the 10%-trimmed mean
of the paired log ratios and its interval of 2.4 standard errors.
"""

import json
import math
import os
from pathlib import Path
import random
import statistics
import subprocess
import sys

ARMS = ("stock", "cand")


def take(out, workers, rounds, files):
    """Append every sample of `rounds` rounds on `workers` workers beside the caller."""
    cpus = f"0-{min(os.cpu_count() - 1, workers)}"
    with open(out, "a") as log:
        for file in files:
            for r in range(rounds):
                arms = random.Random(r).sample(ARMS, 2)
                for arm in arms:
                    run = ["taskset", "-c", cpus, os.environ[f"BIN_{arm.upper()}"], file]
                    line = subprocess.check_output([*run, str(workers), str(workers), "1"])
                    key = dict(file=Path(file).stem, workers=workers, round=r, arm=arm)
                    log.write(json.dumps({**key, **json.loads(line)}) + "\n")


def read(path):
    """Print candidate over stock for each file and worker count."""
    cells = {}
    for line in open(path):
        s = json.loads(line)
        cells.setdefault((s["file"], s["workers"]), {}).setdefault(s["round"], {})[s["arm"]] = s
    for (file, workers), rounds in cells.items():
        pairs = list(rounds.values())
        assert len({p[a]["h"] for p in pairs for a in ARMS}) == 1, "the outputs differ"
        row = [f"{file} {workers} workers, {len(pairs)} rounds"]
        for name, of in (("wall", lambda s: s["wall"]), ("cpu", lambda s: s["user"] + s["sys"])):
            logs = sorted(math.log(of(p["cand"]) / of(p["stock"])) for p in pairs)
            cut = len(logs) // 10
            logs = logs[cut : len(logs) - cut]
            mid = statistics.fmean(logs)
            half = 2.4 * statistics.stdev(logs) / math.sqrt(len(logs))
            low, ratio, high = (math.exp(x) for x in (mid - half, mid, mid + half))
            row.append(f"{name} {ratio:.3f} [{low:.3f}, {high:.3f}]")
        rss = [statistics.median(p[a]["rss"] for p in pairs) / 1024 for a in ARMS]
        print(" | ".join([*row, f"peak RSS {rss[0]:.1f} to {rss[1]:.1f} MiB"]))


if __name__ == "__main__":
    if sys.argv[1] == "--read":
        read(sys.argv[2])
    else:
        take(sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4:])
