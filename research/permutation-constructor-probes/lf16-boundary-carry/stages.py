"""Collect one train screen. One row per process, plus all charged block keys."""

import csv
import os
from pathlib import Path
import subprocess as sp
import sys


def run(folder, name, arm):
    """Run one complete fresh serial decode pinned to CPU 0."""
    ref = folder / "data" / (name + ".out")
    result = sp.run(
        [
            "taskset",
            "-c",
            "0",
            folder / (arm + "-clock"),
            ref.with_suffix(".bz2"),
            "0",
            str(ref.stat().st_size),
            ref,
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    values = list(map(int, result.stdout.split()))
    assert len(values) == 6 and values[1:3] == [0, ref.stat().st_size] and values[3] > 0
    entries = []
    for line in result.stderr.splitlines():
        tag, *numbers = line.split()
        assert tag == "B" and len(numbers) == 11, line
        entries.append(tuple(map(int, numbers)))
    assert entries and all(r[0] >= 131072 and min(r[3:7]) > 0 for r in entries)
    return values, entries


def screen(folder, where, variant):
    """Preserve the full row and each ordered block for all paired calls."""
    assert os.sysconf("SC_CLK_TCK") == 100
    arms = ["base", "dynamic"]
    if variant != "oracle":
        arms.append(variant)
    with (
        (where / (variant + ".tsv")).open("x") as f,
        (where / (variant + "-blocks.tsv")).open("x") as g,
    ):
        whole = csv.writer(f, delimiter="\t", lineterminator="\n")
        stage = csv.writer(g, delimiter="\t", lineterminator="\n")
        header = "input round position arm "
        whole.writerow((header + "wall threads bytes ticks faults rss c e cw ew").split())
        stage.writerow((header + "rows records primary c e cw ew tt lf16 seg out").split())
        for name in ("text", "wiki", "pattern"):
            keys = None
            for i in range(5):
                order = arms.copy()
                if len(arms) == 3:
                    j = (i // 2) % 3
                    order = arms[j:] + arms[:j]
                if i % 2:
                    order.reverse()
                for position, arm in enumerate(order):
                    values, entries = run(folder, name, arm)
                    this = [r[:3] for r in entries]
                    if keys is None:
                        keys = this
                    assert this == keys, (name, i, arm, len(this), len(keys))
                    prefix = [name, i, position, arm]
                    totals = [sum(r[j] for r in entries) for j in range(3, 7)]
                    whole.writerow([*prefix, *values, *totals])
                    stage.writerows([*prefix, *r] for r in entries)
                    f.flush()
                    g.flush()
                    print(*prefix, len(entries), *totals[:2], flush=True)


if __name__ == "__main__":
    screen(Path(sys.argv[1]).resolve(), Path(sys.argv[2]), sys.argv[3])
