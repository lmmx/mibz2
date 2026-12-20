"""Summarise balanced pairs without dropping outliers or pooling the two builds."""

from pathlib import Path
import argparse
import csv
import statistics

OUT = Path(__file__).resolve().parents[1] / "results"


def pairs(file):
    """Validate every cell and yield the two arms in logical order."""
    rows = {}
    with file.open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            key = int(r["round"]), r["arm"], r["group"]
            assert key not in rows
            rows[key] = [int(r[f"{s}_ns"]) for s in ("produce", "consume", "worker")]
    assert len(rows) == 90
    return [
        [
            {group: rows[i, arm, group] for group in ("training", "held", "other")}
            for arm in ("control", "trial")
        ]
        for i in range(15)
    ]


def summarise(data, group, indices):
    """Calculate the paired median, its order sensitivity, totals and wins."""
    a, b = zip(
        *[(sum(arm[g][j] for g in group for j in indices) for arm in pair) for pair in data],
        strict=True,
    )
    x = [t / c for t, c in zip(b, a, strict=True)]
    med = statistics.median
    return [
        f"{z:.6f}"
        for z in (med(a) / 1e6, med(b) / 1e6, med(x), sum(b) / sum(a), med(x[::2]), med(x[1::2]))
    ] + [str(sum(t < 1 for t in x))]


def render(key, mode):
    """Separate paid worker times from clocks in the instrumented binary."""
    result = ["build\tgroup\tstage\tcontrol_ms\ttrial_ms\tmedian\taggregate\tAB\tBA\twins"]
    stages = (
        {"produce": [0], "consume": [1], "kernel": [0, 1]} if mode == "kernel" else {"worker": [2]}
    )
    groups = {"training": ["training"], "held": ["held"], "open": ["training", "held"]}
    if mode == "worker":
        groups.update(other=["other"], all=["training", "held", "other"])
    for build in ("default", "jcc32"):
        rows = pairs(OUT / f"{key}-{mode}-{build}.tsv")
        for group, g in groups.items():
            for stage, j in stages.items():
                result.append("\t".join([build, group, stage] + summarise(rows, g, j)))
    return "\n".join(result) + "\n"


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("key", choices=["W1", "R1"])
    p.add_argument("mode", choices=["kernel", "worker"])
    p.add_argument("--check", action="store_true")
    args = p.parse_args()
    table = render(args.key, args.mode)
    file = OUT / f"{args.key}-{args.mode}.tsv"
    if args.check:
        assert file.read_text() == table
    else:
        file.write_text(table)
    print(table, end="")
