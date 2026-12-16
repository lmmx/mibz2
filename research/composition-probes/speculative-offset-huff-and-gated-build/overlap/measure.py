"""Run a fixed alternating matrix under the verified executables, or score raw rows."""

import csv
import hashlib
import json
import math
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

from build import WORK
from check import DATA, exe

FIELDS = [
    "cell", "pair", "order", "arm", "wall_ns", "cpu_ns", "thread_ns", "hwm_kib",
    "minor", "major", "direct_capacity", "workers", "table_bytes", "size", "count_or_capacity",
    "bit_or_sum",
]
# n=11 per scan, n=7 on the CPU-oversubscribed public API. The paired
# scanner first warms exactly its own range. Each API call starts fresh.
CELLS = [
    ("dev", "wikidata", "scan", "0", "215"),
    ("held", "wikidata", "scan", "215", "431"),
    ("text", "text", "scan", "0", "15"),
    ("random", "random", "scan", "0", "9"),
    ("api", "wikidata_x4", "api"),
]


def run(arm: str) -> None:
    verified = json.loads((WORK / f"verified-{arm}.json").read_text())
    arms = ["stock", arm]
    for a in arms:
        assert hashlib.sha256(exe(a).read_bytes()).hexdigest() == verified["executables"][a]
    write = csv.writer(sys.stdout, lineterminator="\n")
    write.writerow(FIELDS)
    for cell, dataset, op, *args in CELLS:
        path = DATA / f"{dataset}.bz2"
        sha, walk, expected = verified["datasets"][dataset]
        with path.open("rb") as f:
            assert hashlib.file_digest(f, "sha256").hexdigest() == sha
        for pair in range(7 if op == "api" else 11):
            prev = None
            for place, a in enumerate(arms[::(-1 if pair % 2 else 1)]):
                values = list(map(int, subprocess.check_output([exe(a), op, path, *args]).split(b",")))
                assert len(values) == len(FIELDS) - 4
                if op == "api":
                    assert values[6:8] + values[-3:] == expected
                else:
                    assert values[-2] == int(args[1]) - int(args[0])
                    if dataset != "wikidata":
                        assert values[-2:-4:-1] == walk
                assert prev is None or prev == values[-3:], (prev, values)
                prev = values[-3:]
                write.writerow([cell, pair, place, a, *values])
                sys.stdout.flush()


def interval(values: list[float]) -> tuple[float, float]:
    # Widest admissible tail trimming for a two-sided >=95% sign interval.
    n = len(values)
    k = max(
        i for i in range(n // 2)
        if 40 * sum(math.comb(n, j) for j in range(i + 1)) <= 2**n
    )
    arr = sorted(values)
    return arr[k], arr[-k - 1]


def score(path: Path) -> None:
    data = defaultdict(dict)
    with path.open() as source:
        for row in csv.DictReader(source):
            cell, pair, arm = row["cell"], int(row["pair"]), row["arm"]
            assert (pair, arm) not in data[cell]
            data[cell][pair, arm] = row
    write = csv.writer(sys.stdout, lineterminator="\n")
    write.writerow(["cell", "metric", "stock", "candidate", "paired", "lower", "upper", "wins", "n"])
    for cell, rows in data.items():
        n = 7 if cell == "api" else 11
        (arm,) = {a for _, a in rows if a != "stock"}
        assert len(rows) == 2 * n
        for metric in ["thread_ns", "wall_ns", "cpu_ns", "hwm_kib", "minor", "major"]:
            def series(a: str) -> list[float]:
                return [int(rows[i, a][metric]) / (1e6 if metric.endswith("_ns") else 1) for i in range(n)]

            x, y = series("stock"), series(arm)
            head = [
                cell, metric.replace("_ns", "_ms"),
                round(statistics.median(x), 5), round(statistics.median(y), 5),
            ]
            if min(x) == 0:
                write.writerow([*head, "", "", "", "", n])
                continue
            ratios = [b / a for a, b in zip(x, y)]
            center = [statistics.median(ratios), *interval(ratios)]
            write.writerow([*head, *(round(v, 6) for v in center), sum(v < 1 for v in ratios), n])


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("enable Python assertions")
    if sys.argv[1] == "run":
        run(sys.argv[2])
    elif sys.argv[1] == "score":
        score(Path(sys.argv[2]))
    else:
        raise SystemExit("use run ARM or score RAW.csv")
