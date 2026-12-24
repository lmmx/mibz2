"""Validate every closure offset and summarize the final registered screen."""

import csv
import sys
from pathlib import Path


def read(path):
    with Path(path).open() as stream:
        return list(csv.DictReader(stream, delimiter="\t"))


def main(closures, reference):
    rows = read(closures)
    blocks = [r for r in read(reference) if r["arm"] == "union"]
    if len(rows) != 233 or [r["block"] for r in rows] != [r["block"] for r in blocks]:
        raise ValueError("unexpected block sequence")
    for row, block in zip(rows, blocks):
        n = int(row["lap"])
        ends = [int(value) for value in row["window_end_gaps"].split(",") if value]
        if (
            n != int(block["lap"])
            or ends != sorted(set(ends))
            or any(g < 1 or g > n for g in ends)
            or len(ends) != int(row["certified"])
            or max(0, len(ends) - 16) != int(row["after_16_cuts"])
        ):
            raise ValueError("invalid closures on block " + row["block"])
    print("sample\tvisits\tcertified\tvisits_gt16\tafter_16_cuts\tmin_per_visit\tmax_per_visit")
    for name, group, copies in [
        ("first117", rows[:117], 1),
        ("remaining116", rows[117:], 1),
        ("x1", rows, 1),
        ("x4", rows, 4),
    ]:
        counts = [int(row["certified"]) for row in group]
        print(
            name,
            copies * len(group),
            copies * sum(counts),
            copies * sum(k > 16 for k in counts),
            copies * sum(max(0, k - 16) for k in counts),
            min(counts),
            max(counts),
            sep="\t",
        )


if __name__ == "__main__":
    main(*sys.argv[1:])
