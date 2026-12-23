"""Summarise the per-block counts (counts/raw/<release>.<kernel>.tsv.gz) into counts/summary.tsv.

    python3 -I research/performance-model/counts/summarise.py

Each raw row is one block of the pinned Wikidata file (SHA-256 82f65ace..., 431 blocks) decoded
by one release's kernel on one thread with the `pm` hooks (instrument/), output checked against
the reference SHA-256 3f075e30... (counts/raw/<release>.sha.txt). Counted on a 4-vCPU Xeon VM;
counts do not depend on the machine (routes, rows, strips, chains, allocations), timings are not
taken here at all.
"""

import csv
import gzip
import statistics
from collections import Counter
from pathlib import Path

RAW = Path(__file__).resolve().parent / "raw"
FULL = 800_000  # a full block of this file (233 blocks carry 99.996% of the bytes)


def route_of(chain):
    """The block's first leaf, and its fallback when the chain ends in Segmented"""
    first = chain.split(">")[0]
    return first + (
        ">segmented"
        if chain.endswith("segmented:runs") or chain.endswith("segmented:column-in-place")
        else ""
    )


def main():
    cols = [
        "release",
        "kernel",
        "blocks",
        "full_blocks",
        "bytes",
        "routes_full",
        "open_blocks",
        "open_bytes",
        "sum_m",
        "sum_thick",
        "sum_bands",
        "sum_table_bytes",
        "chains_full",
        "mean_m_open",
        "mean_m_over_n",
        "rle1_runs",
        "rle1_run_bytes",
        "alloc_after_first_full_kib",
        "alloc_final_kib",
        "peak_final_kib",
    ]
    out = [cols]
    for f in sorted(
        RAW.glob("*.tsv.gz"), key=lambda p: ([int(x) for x in p.name.split(".")[:3]], p.name)
    ):
        release = ".".join(f.name.split(".")[:3])
        kernel = f.name.split(".")[3]
        rows = list(csv.DictReader(gzip.open(f, "rt"), delimiter="\t"))
        full = [r for r in rows if int(r["out"]) >= FULL]
        routes = Counter(route_of(r["chain"]) for r in full)
        opened = [r for r in full if r["route"] == "runs" and r["chain"].startswith("open")]
        chains = Counter(r["lanes"] for r in opened)
        first_full = next(r for r in rows if int(r["out"]) >= FULL)
        out.append(
            [
                release,
                kernel,
                len(rows),
                len(full),
                sum(int(r["out"]) for r in rows),
                ";".join(f"{k}={v}" for k, v in sorted(routes.items())),
                len(opened),
                sum(int(r["out"]) for r in opened),
                sum(int(r["m"]) for r in opened),
                sum(int(r["thick"]) for r in opened),
                sum(int(r["bands"]) for r in opened),
                sum(int(r["table_bytes"]) for r in opened),
                ";".join(f"{k}={v}" for k, v in sorted(chains.items())),
                f"{statistics.mean(int(r['m']) for r in opened):.0f}" if opened else "",
                f"{statistics.mean(int(r['m']) / int(r['n']) for r in opened):.4f}"
                if opened
                else "",
                sum(int(r["rle1_runs"]) for r in rows),
                sum(int(r["rle1_run_bytes"]) for r in rows),
                int(first_full["live_after"]) // 1024,
                int(rows[-1]["live_after"]) // 1024,
                max(int(r["peak_during"]) for r in rows) // 1024,
            ]
        )
    with open(Path(__file__).resolve().parent / "summary.tsv", "w") as fh:
        for row in out:
            fh.write("\t".join(str(x) for x in row) + "\n")


if __name__ == "__main__":
    main()
