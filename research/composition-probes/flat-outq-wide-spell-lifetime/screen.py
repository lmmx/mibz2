"""Single paired screen of complete contiguous output. Use score for replay."""
import argparse
import csv
from datetime import datetime, timezone
import math
import os
from pathlib import Path
from statistics import median
import subprocess
import time

from direct import ARMS, DEST, OUTPUT, WIKI, X4, sha
from measure import gmean_ci

# Fold little-endian words of the independent bzip2 output, zero-padding
# just the last partial word. SHA-256 of the actual output is checked first.
GRID = {
    "service": (X4, 10, 838800784, "7a6d88e87877ba40", 8),
    "native": (WIKI, 0, 209700196, "238229c819372e45", 3),
}
METRICS = ("api_ms", "wall_ms", "cpu_ms", "rss_kib", "minflt")
FIELDS = ("utc", "route", "round", "arm", "binary", "width", "bytes", "fold",
          *METRICS, "user_ms", "sys_ms", "majflt", "nvcsw", "nivcsw")


def grid():
    for route, (_, _, _, _, rounds) in GRID.items():
        for r in range(rounds):
            start = r // 2
            order = ARMS[start:] + ARMS[:start]
            for arm in (reversed(order) if r % 2 else order):
                yield route, r, arm


def sample(route, arm, r, binary):
    path, width, size, expected, _ = GRID[route]
    exe = DEST / arm / "probe"
    start = datetime.now(timezone.utc).isoformat(timespec="milliseconds")
    t0 = time.monotonic_ns()
    with subprocess.Popen([exe, path, route, "time"], stdout=subprocess.PIPE, text=True) as child:
        _, status, usage = os.wait4(child.pid, 0)
        wall = (time.monotonic_ns() - t0) / 1e6
        child.returncode = os.waitstatus_to_exitcode(status)
        assert child.returncode == 0, (child.returncode, route, arm, r)
        w, ns, n, fold = child.stdout.read().strip().split("\t")
    assert (int(w), int(n), fold) == (width, size, expected), (w, n, fold)
    return (start, route, r, arm, binary, w, n, fold, int(ns) / 1e6, wall,
            (usage.ru_utime + usage.ru_stime) * 1000, usage.ru_maxrss, usage.ru_minflt,
            usage.ru_utime * 1000, usage.ru_stime * 1000, usage.ru_majflt,
            usage.ru_nvcsw, usage.ru_nivcsw)


def measure(output, verified, deadline):
    proof = verified.read_text().splitlines()
    for route, (path, width, _, _, _) in GRID.items():
        for arm in ARMS:
            binary = sha(DEST / arm / "probe")
            assert f"{route} {arm} {binary} {width} {OUTPUT[path]}" in proof
    with output.open("x") as f:
        writer = csv.writer(f, delimiter="\t", lineterminator="\n")
        writer.writerow(FIELDS)
        for route, r, arm in grid():
            if deadline and datetime.now(timezone.utc) >= deadline:
                raise SystemExit("Budget ended, preserve partial evidence")
            binary = sha(DEST / arm / "probe")
            assert any(line.startswith(f"{route} {arm} {binary} ") for line in proof)
            writer.writerow(sample(route, arm, r, binary))
            f.flush()


def read(path):
    pairs = {"service": {}, "native": {}}
    binaries = {}
    with path.open() as f:
        reader = csv.DictReader(f, delimiter="\t")
        assert tuple(reader.fieldnames) == FIELDS
        for (route, r, arm), row in zip(grid(), reader, strict=True):
            assert (row["route"], int(row["round"]), row["arm"]) == (route, r, arm)
            _, width, size, digest, _ = GRID[route]
            assert (int(row["width"]), int(row["bytes"]), row["fold"]) == (width, size, digest)
            assert binaries.setdefault(arm, row["binary"]) == row["binary"]
            metrics = {k: float(row[k]) for k in METRICS}
            assert all(v > 0 and math.isfinite(v) for v in metrics.values())
            assert metrics["wall_ms"] >= metrics["api_ms"]
            pairs[route].setdefault(r, {})[arm] = metrics
    assert len(set(binaries.values())) == len(ARMS)
    return pairs


def report(path):
    data = read(path)
    points = {}
    for route, rows in data.items():
        print(route, "paired rounds", len(rows))
        print("arm medians", *METRICS)
        for arm in ARMS:
            vals = [median(pair[arm][m] for pair in rows.values()) for m in METRICS]
            print(arm, *(f"{v:.2f}" for v in vals))
        contrasts = [(a, "stock") for a in ARMS[1:]]
        contrasts += [("project", a) for a in ARMS[1:-1]] + [("lifetime", "carried")]
        for a, b in contrasts:
            line = []
            for metric in METRICS:
                ratios = [pair[a][metric] / pair[b][metric] for pair in rows.values()]
                result = gmean_ci(ratios)
                points[route, a, b, metric] = result
                point, lo, hi = result
                line.append(f"{metric} {point:.5f} [{lo:.5f}, {hi:.5f}]")
            print(f"{a}/{b}", *line)
    api = points["service", "project", "stock", "api_ms"]
    gates = {
        "stock_api": api[0] <= 0.95 and api[2] < 1,
        "spell_api": points["service", "project", "spell", "api_ms"][0] < 1,
        "carried_api": points["service", "project", "carried", "api_ms"][0] < 1,
        "stock_cpu": points["service", "project", "stock", "cpu_ms"][0] <= 1,
        "stock_rss": points["service", "project", "stock", "rss_kib"][0] <= 1.02,
        "native_cpu": points["native", "project", "stock", "cpu_ms"][0] <= 1.02,
    }
    print("VM gates", gates)
    print("VM OPPORTUNITY" if all(gates.values()) else "HOLD")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("action", choices=("measure", "score"))
    p.add_argument("tsv", type=Path)
    p.add_argument("--verified", type=Path)
    p.add_argument("--deadline", type=datetime.fromisoformat)
    args = p.parse_args()
    if not __debug__:
        p.error("Enable assertions")
    if args.action == "measure":
        if not args.verified:
            p.error("Supply the exact binary verification log")
        measure(args.tsv, args.verified, args.deadline)
    report(args.tsv)
