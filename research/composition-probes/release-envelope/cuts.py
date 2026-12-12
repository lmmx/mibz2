"""Offline release and deadline cuts on the pinned stream experiment."""

import csv
import hashlib
import heapq
import json
import sys
import tarfile
from collections import defaultdict
from pathlib import Path
from statistics import median

ARCHIVE = "cb5c1741d74b5204d3ebf88fc4e7ae77a5556d8d22045f6926abdb755b06d976"
N = 1724
WIDTHS = (8, 16, 32, 64, 128, N)


def check(ok):
    if not ok:
        raise ValueError("inconsistent timeline")


def prices(child, width=32):
    """Return scan, worker and reader durations, and actual reader endpoints."""
    events = defaultdict(dict)
    slots, requests = [], []
    inp = None
    for thread in child["timeline"]:
        for t, kind, i, *_ in thread["marks"]:
            if kind == "SlotGot":
                slots.append(t)
            elif kind == "ReadWait":
                requests.append(t)
            elif kind == "InputWait":
                check(inp is None)
                inp = t
            elif kind in ("InputGot", "InputEnd"):
                slots[-1] += t - inp
                inp = None
            elif kind in ("Issued", "DecodeStart", "DecodeEnd", "Taken"):
                check(i not in events[kind])
                events[kind][i] = t
    check(len(requests) == N + 1 and len(slots) == N + 1 and inp is None)
    scan, decode, read = [], [], []
    for i in range(N):
        a, b, c, d = (events[k][i] for k in ("Issued", "DecodeStart", "DecodeEnd", "Taken"))
        check(slots[i] <= a <= b <= c <= d and requests[i] <= d <= requests[i + 1])
        if i:
            check(events["Issued"][i - 1] <= slots[i])
        if i >= width:
            check(events["Taken"][i - width] <= slots[i])
        scan.append(a - slots[i])
        decode.append(c - b)
        read.append(requests[i + 1] - d)
    return scan, decode, read, requests[1:]


def schedule(scan, decode, read, width, workers=8):
    """Return lower and feasible upper turnaround endpoints for fixed durations."""
    low, high, taken, fifo = [], [], [], []
    issue = service = prefix = intercept = 0
    free = [0] * workers
    for i, (s, d, r) in enumerate(zip(scan, decode, read, strict=True)):
        issue = max(issue, taken[i - width] if i >= width else 0) + s
        intercept = max(intercept, issue - prefix)
        prefix += d / workers
        taken.append(max(issue + d, intercept + prefix, low[-1] if low else 0))
        low.append(taken[-1] + r)

        service = max(service, fifo[i - width] if i >= width else 0) + s
        done = max(service, free[0]) + d
        heapq.heapreplace(free, done)
        fifo.append(max(done, high[-1] if high else 0))
        high.append(fifo[-1] + r)
        check(low[-1] <= high[-1] + 0.001)
    return low, high


def evaluate(child):
    s, d, r, actual = prices(child)
    result = {}
    for mode, supply in (
        ("observed", s),
        ("balanced", balance(s, d)),
        ("uniform", [sum(d) / (8 * N)] * N),
    ):
        for width in WIDTHS:
            for variant, work, turn in (
                ("base", d, r),
                ("fast", [x * 0.875 for x in d], r),
                ("free", d, [0] * N),
            ):
                lo, hi = schedule(supply, work, turn, width)
                if mode == "observed" and width == 32 and variant == "base":
                    check(all(x <= y for x, y in zip(lo, actual, strict=True)))
                result[mode, width, variant] = (lo[-1] / 1e6, hi[-1] / 1e6)
    return result


def balance(scan, decode):
    k = sum(decode) / (8 * sum(scan))
    return [x * k for x in scan]


def main(path):
    check(hashlib.sha256(path.read_bytes()).hexdigest() == ARCHIVE)
    runs = defaultdict(dict)
    with tarfile.open(path) as archive:
        for line in archive.extractfile("run-20261207T090829Z/raw_runs.jsonl"):
            row = json.loads(line)
            arm = row["arm"]
            if arm in ("Ca0nLt", "SCa0nLt"):
                check(row["round"] not in runs[arm])
                runs[arm][row["round"]] = evaluate(row["child"])
    check(len(runs) == 2)
    writer = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    writer.writerow(("arm", "round", "supply", "window", "variant", "lower_ms", "fifo_ms"))
    for arm, data in sorted(runs.items()):
        check(set(data) == set(range(12)))
        diff = []
        for rnd, obs in sorted(data.items()):
            diff.append(obs["balanced", 32, "base"][0] - obs["balanced", N, "base"][0])
            for key, (lo, hi) in obs.items():
                writer.writerow((arm, rnd, *key, f"{lo:.6f}", f"{hi:.6f}"))
        print(arm, sorted(diff)[2], median(diff), sorted(diff)[9], file=sys.stderr)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
