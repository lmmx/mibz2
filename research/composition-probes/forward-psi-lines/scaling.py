"""Describe six to ten workers from already recorded process medians. No cross-cell pairing."""

import csv
from pathlib import Path
from statistics import median
import sys


def contrast(data, label, arm, n):
    """Each arm and placement ran in a separate process and kept every byte."""
    result = []
    for w in ("w6", "w10"):
        rows = [r for r in data if r["input"] == label and r["request"] == w and r["arm"] == arm]
        assert [int(r["round"]) for r in rows] == list(range(n))
        assert all(r["threads"] == w[1:] for r in rows)
        assert len({r["bytes"] for r in rows}) == 1
        size = int(rows[0]["bytes"])
        if result:
            assert old == size
        old = size
        wall, cpu, rss, faults = [
            median(int(r[k]) for r in rows) for k in ["wall_ns", "ticks", "rss_kib", "faults"]
        ]
        result.append(
            (wall / 1e6, 10 * cpu, rss / 1024, faults, 1e7 * cpu / size, rss * 1024 / size)
        )
    a, b = result
    print(
        label,
        arm,
        *(f"{x:.3f}/{y:.3f}" for x, y in zip(a, b, strict=True)),
        f"{b[0] / a[0]:.4f}",
        f"{b[1] / a[1]:.4f}",
        f"{b[2] - a[2]:+.3f}",
    )


def describe(path, n):
    """The physical reader also has explicit six- and ten-worker cells for text and wiki."""
    with path.open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    groups = [(r["input"], r["request"]) for r in rows]
    for name in dict.fromkeys(r["input"] for r in rows):
        if not all((name, w) in groups for w in ("w6", "w10")):
            continue
        for arm in ("base", "aa", "strip"):
            contrast(rows, name, arm, n)


if __name__ == "__main__":
    assert __debug__
    print("Descriptive medians only. Placement groups are not paired.")
    print(
        "input arm w6/w10 wall_ms cpu_ms rss_MiB faults cpu_ns_per_byte rss_B_per_byte wall10/6 cpu10/6 delta_RSS_MiB"
    )
    if len(sys.argv) == 2:
        describe(Path(sys.argv[1]), 12)
    else:
        assert len(sys.argv) == 1
        root = Path(__file__).resolve().parent / "results"
        describe(root / "train.tsv", 6)
        describe(root / "held.tsv", 10)
