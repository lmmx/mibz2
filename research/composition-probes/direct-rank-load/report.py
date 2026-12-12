"""Aggregate the complete ×1 traversal for each order, then compare pairs."""

import collections
import csv
from itertools import permutations
from pathlib import Path
from statistics import median
import sys

WIDTHS = (1, 2, 4)
ROUNDS = range(1, 7)
FIELDS = ("bare", "masked", "supplied", "convert", "first", "combined")


def summarize(path, direct=False):
    fields = ("setup", "write", "raw", "tail", "total") if direct else FIELDS
    totals = collections.Counter()
    grid = set()
    orders = {}
    jobs = {}
    for line in csv.DictReader(Path(path).read_text().splitlines(), delimiter="\t"):
        row = {k: int(v) for k, v in line.items()}
        job, r, k, pos = (row[x] for x in ("block", "round", "k", "position"))
        assert 0 <= job < 431 and r in ROUNDS and k in WIDTHS and pos in range(3)
        assert (job, r, k) not in grid
        grid.add((job, r, k))
        assert jobs.setdefault(job, row["count"]) == row["count"] > 0
        assert orders.setdefault((r, pos), k) == k
        for clock in ("_ns", "_cpu_ns"):
            if direct:
                assert row["total" + clock] == row["setup" + clock] + row["tail" + clock]
                assert row["tail" + clock] == row["write" + clock] + row["raw" + clock]
            else:
                assert row["combined" + clock] == row["convert" + clock] + row["first" + clock]
                assert (row["convert" + clock] == 0) == (k == 1)
            for f in fields:
                value = row[f + clock]
                assert value >= 0
                totals[clock, r, k, f] += value
    assert len(grid) == 431 * 18 and sum(jobs.values()) == 71751214
    order = [tuple(orders[r, p] for p in range(3)) for r in ROUNDS]
    assert set(order) == set(permutations(WIDTHS))

    for clock, label in (("_ns", "Elapsed"), ("_cpu_ns", "Thread CPU")):
        print(label, "ms. One whole copy per row and width.")
        print("round order k", *fields)
        for r in ROUNDS:
            for k in WIDTHS:
                print(r, "".join(map(str, order[r-1])), k,
                      *(f"{totals[clock,r,k,f] / 1e6:.3f}" for f in fields))
        print("paired ratios    six orders    median")
        for f in fields:
            for k in WIDTHS:
                if f == "convert" or (k == 1 and f != "bare"):
                    continue
                base, b = ("masked", k) if f == "bare" else (f, 1)
                v = [totals[clock,r,k,f] / totals[clock,r,b,base] for r in ROUNDS]
                print(f"{f}{k}/{base}{b}", *(f"{x:.4f}" for x in v), f"  {median(v):.4f}")
                if label == "Elapsed" and f in ("supplied", "combined") and k == 4:
                    print("clears 10%:", median(v) <= .90)
        if direct:
            savings = [
                (totals[clock,r,1,"tail"] - totals[clock,r,2,"tail"]) / totals[clock,r,1,"raw"]
                for r in ROUNDS
            ]
            print("saving / k1 raw", *(f"{x:.4f}" for x in savings), f"  {median(savings):.4f}")
            if label == "Elapsed":
                print("clears 10%:", median(savings) >= .10)
        if clock == "_ns":
            print()


if __name__ == "__main__":
    summarize(sys.argv[1], direct=sys.argv[2:] == ["direct"])
