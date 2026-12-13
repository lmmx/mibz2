"""Local discriminator for a supplied cursor, never a physical workstation result."""

import csv
import hashlib
import os
import random
import statistics
import subprocess
import sys
from pathlib import Path

D = Path("target/prefix-cursor-debt")
INPUT = Path("corpora/wikidata.bz2")
ARMS = "NBPA"
FIELDS = "round order arm elapsed_ns symbols packets cold digest".split()


def plan():
    """Fresh Williams mapping every four rounds."""
    rng = random.Random(121253)
    for base in (1, 5, 9):
        labels = list(ARMS)
        rng.shuffle(labels)
        for i, pattern in enumerate(("0132", "1203", "2310", "3021")):
            for j, k in enumerate(pattern):
                yield base + i, j, labels[int(k)]


def run(folder):
    """One complete pass per invocation after one fixed warmup."""
    assert (
        hashlib.sha256(INPUT.read_bytes()).hexdigest()
        == "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
    )
    folder.mkdir()
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    with (folder / "host.txt").open("x") as f:
        print("Local CPU", cpu, file=f)
        print(
            next(
                x
                for x in Path("/proc/cpuinfo").read_text().splitlines()
                if x.startswith("model name")
            ),
            file=f,
        )
        for tool in ("rustc", "g++", "python3"):
            print(subprocess.check_output([tool, "--version"], text=True).splitlines()[0], file=f)
        for filename in ("scan", "screen", "events"):
            with (D / filename).open("rb") as obj:
                print(filename, hashlib.file_digest(obj, "sha256").hexdigest(), file=f)
    with (folder / "local.tsv").open("x") as f:
        out = csv.writer(f, delimiter="\t", lineterminator="\n")
        out.writerow(FIELDS)
        for r, order, arm in plan():
            cmd = [D / "scan", INPUT] if arm == "N" else [D / "screen", INPUT, D / "events", arm]
            words = subprocess.check_output(cmd, text=True, timeout=90).split()
            assert len(words) == 6 and words[0] == arm
            out.writerow((r, order, *words))
            f.flush()


def score(path):
    """Validate the full trial, report paired values before any conclusion."""
    with path.open() as f:
        records = list(csv.DictReader(f, delimiter="\t"))
    times = {k: [] for k in ARMS}
    checks = set()
    for row, (r, order, arm) in zip(records, plan(), strict=True):
        assert (int(row["round"]), int(row["order"]), row["arm"]) == (r, order, arm)
        assert int(row["symbols"]) == 4 * 24979299
        assert (int(row["packets"]), int(row["cold"])) == (
            (0, 0) if arm == "N" else (25516624, 614220)
        )
        if arm in "BP":
            checks.add(int(row["digest"]))
        ns = int(row["elapsed_ns"])
        assert ns > 0
        times[arm].append(ns / 1e6)
    assert len(checks) == 1 and 0 not in checks

    def order_stats(values):
        return [statistics.median(values), sorted(values)[2], sorted(values)[9]]

    def ratios(a, b):
        return order_stats([x / y for x, y in zip(times[a], times[b], strict=True)])

    for a in ARMS:
        print(a, "ms", order_stats(times[a]), "vs N", ratios(a, "N"))
    for a, b in ("BP", "PA"):
        print(
            a + "-" + b,
            "paired ms",
            order_stats([x - y for x, y in zip(times[a], times[b], strict=True)]),
        )
    print("retain local lead", ratios("B", "N")[0] <= 0.6 and ratios("B", "N")[2] < 0.7)
    print("change cursor chain", ratios("A", "N")[0] > 0.7)


if __name__ == "__main__":
    if sys.argv[1] == "run":
        run(Path(sys.argv[2]))
    else:
        assert sys.argv[1] == "score"
        score(Path(sys.argv[2]))
