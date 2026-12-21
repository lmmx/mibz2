"""Training-only cost breakdown. Never select on a held timing."""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
from statistics import median

import oracle
import screen


def band(b):
    # All quantities used by these predicates already exist before induction.
    if not b.r:
        return "column"
    if 64 * b.r < b.n:
        return "sparse"
    if 100 * b.r >= 21 * b.n:
        return "dense-refusal"
    if 20 * b.r >= 3 * b.n:
        return "cap-prepass"
    return "open-band"


def ratios(data, cost):
    # Alternative binaries include any automatic admission failures and their
    # fallbacks. Measured speedups of a duplicate path earn no routing credit.
    star = sum(median(x["RBS"]) for x in data.values())
    tax = sum(cost[b.file]["branch_ns"] for b in data)
    result = {}
    for name in screen.ARMS:
        if not any(name in b.eligible() for b in data):
            continue
        ratio = (sum(median(x[name]) for x in data.values()) + tax) / star
        by_round = [sum(x[name][i] for x in data.values()) /
                    sum(x["RBS"][i] for x in data.values()) for i in range(screen.ROUNDS)]
        result[name] = dict(ratio=ratio, median_round=median(by_round),
                            wins=sum(r < 1 for r in by_round))
    return dict(blocks=len(data), rows=sum(b.n for b in data), star_ms=star / 1e6,
                routes=dict(Counter(b.route for b in data)), tax_us=tax / 1e3, arms=result)


def diagnose(directory):
    out = {}
    for layout in screen.BUILDS:
        data, cost = oracle.load(directory, layout)
        data = {b: x for b, x in data.items() if not b.held}
        with (directory / f"{layout}.tsv").open() as f:
            scan = {(row["file"], int(row["id"])): int(row["thin_ns"])
                    for row in csv.DictReader(f, delimiter="\t")}
        cells = {}
        for file, which in sorted(set((b.file, band(b)) for b in data)):
            cell = {b: x for b, x in data.items() if b.file == file and band(b) == which}
            summary = ratios(cell, cost)
            summary["thin_ms"] = sum(scan[b.file, b.id] for b in cell) / 1e6
            cells[file + "/" + which] = summary
        out[layout] = cells
    return out


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("directory", type=Path)
    args = ap.parse_args()
    print(json.dumps(diagnose(args.directory), indent=2))
