"""Verify the path census by sweeping head lifetimes, without endpoint mates.

Usage: python3 peak.py TRACE_DIRECTORY
Requires NumPy. Indices in the interval formula are zero based; the ledger's
first_peak_event is the number of edges received (one based).
"""

import argparse
import csv
from pathlib import Path
from statistics import median

import numpy as np


HERE = Path(__file__).resolve().parent


def ledger(name):
    with (HERE / name).open() as file:
        rows = list(csv.DictReader(file, delimiter="\t"))
    records = {(r["block"], r["order"]): r for r in rows}
    if len(rows) != 466 or len(records) != len(rows):
        raise ValueError(f"invalid ledger: {name}")
    return records


def profile(m, sources, destinations, is_anchor, order):
    # A vertex is a nonempty path's head once its outgoing edge arrives, up
    # to but excluding its incoming edge. Split starts never lose that role.
    if order == "row":
        # The row clock IS the destination rank, even though the input trace
        # is in queued order. No sort, vertex-indexed time map or walk here.
        begin = destinations
        end = np.where(is_anchor[sources], m, sources)
        final_source = sources[destinations == m - 1].item()
    else:
        begin = np.arange(m)
        incoming_time = np.empty(m, dtype=np.int32)
        incoming_time[destinations] = begin
        end = np.where(is_anchor[sources], m, incoming_time[sources])
        final_source = sources[-1]
    nonempty = begin < end
    opened = np.zeros(m, dtype=bool)
    closed = np.zeros(m, dtype=bool)
    opened[begin[nonempty]] = True
    closed[end[nonempty & (end < m)]] = True
    population = np.cumsum(opened.astype(np.int32) - closed)
    if np.any(population < 0) or population[-1] != 16:
        raise ValueError("the final paths do not have sixteen heads")
    counts = {
        "birth": np.count_nonzero(opened & ~closed),
        "both": np.count_nonzero(~opened & closed),
        "only_left": np.count_nonzero(~opened & ~closed),
        "only_right": np.count_nonzero(opened & closed),
        "peak_paths": population.max(),
        "first_peak_event": population.argmax() + 1,
    }
    return counts, bool(is_anchor[final_source])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("traces", type=Path)
    args = parser.parse_args()
    endpoints = ledger("endpoints.tsv")
    chunks = ledger("chunks.tsv")
    if endpoints.keys() != chunks.keys():
        raise ValueError("block or order set differs")
    totals = {order: [] for order in ("queued", "row")}
    for block in sorted({b for b, _ in endpoints}):
        buf = np.fromfile(args.traces / (block + ".wire"), dtype="<u4")
        m, mark = map(int, buf[:2])
        if m < 16 or mark >= m or len(buf) != 2 + 3 * m:
            raise ValueError("invalid block header")
        sources, destinations, _ = buf[2:].reshape(m, 3).T
        if any(not np.all(np.bincount(x, minlength=m) == 1) for x in (sources, destinations)):
            raise ValueError("not a permutation")
        is_anchor = np.zeros(m, dtype=bool)
        is_anchor[[(mark + k * m // 16) % m for k in range(16)]] = True
        for order in totals:
            expected = endpoints[block, order]
            counts, last_is_anchor = profile(m, sources, destinations, is_anchor, order)
            if int(expected["m"]) != m or any(int(expected[k]) != x for k, x in counts.items()):
                raise ValueError(f"interval census differs on {block} {order}")
            paths = int(counts["peak_paths"])
            peak_chunks = int(chunks[block, order]["peak_live_chunks"])
            if paths > peak_chunks:
                raise ValueError("more nonempty paths than allocated nonempty chunks")
            totals[order].append((m, paths, peak_chunks, last_is_anchor))
    print(
        "order\tblocks\tpeak\tmin_over_m\tmedian_over_m\tmax_over_m\t"
        "within_m_over_32\tfinal_source_is_anchor"
    )
    for order, rows in totals.items():
        for name, column in (("paths", 1), ("chunks", 2)):
            ratios = [r[column] / r[0] for r in rows]
            within = sum(32 * r[column] <= r[0] for r in rows)
            print(
                f"{order}\t{len(rows)}\t{name}\t{min(ratios):.9f}\t"
                f"{median(ratios):.9f}\t{max(ratios):.9f}\t{within}\t"
                f"{sum(r[3] for r in rows)}"
            )


if __name__ == "__main__":
    main()
