"""Project exact lengths into the measured queue, without changing the event times."""

import csv
import sys
from collections import Counter
from pathlib import Path

from phase import check, reproduce, show


def occupancy(rows, sizes, stop):
    events = Counter()
    area = 0
    for i, row in enumerate(rows):
        n = sizes[i % 431]
        events[row[9]] += n
        events[row[stop]] -= n
        area += (row[stop] - row[9]) * n
    peak = live = sweep = t = 0
    for time, delta in sorted(events.items()):
        sweep += live * (time - t)
        live += delta
        check(live >= 0, "occupancy")
        peak = max(peak, live)
        t = time
    check(live == 0 and area == sweep, "byte-time conservation")
    return peak, area


def queues(runs, layout, programs):
    sizes = [int(p["program"]) for p in programs]
    syms = [x[3] for x in layout]
    check(len(sizes) == len(syms) == 431, "blocks")
    graph = show("20ebec456a5533d8537f7d6d556d394a829d9d98:research/synthesis/calls/actual.csv")
    for i, (p, x, g) in enumerate(
        zip(programs, layout, csv.DictReader(graph.splitlines()), strict=True)
    ):
        check(
            int(p["block"]) == int(g["block"]) == i
            and int(p["raw"]) == x[1]
            and int(p["bytes"]) == x[4],
            "layout",
        )
        check(
            int(g["arcs"]) == int(p["letters"])
            and int(p["calls"]) == int(g["calls"])
            and int(p["heads"]) == int(g["heads"])
            and int(p["copies"]) + int(p["heads"]) - 1 == int(g["calls"]),
            "calls",
        )
    print("single program, symbols:", sum(sizes), sum(syms), file=sys.stderr)
    check(sum(syms) == 49958598, "symbol lengths")
    denied = 0
    w = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    w.writerow(["round", "arm", "end", "symbols", "program", "symbols_byte_ns", "program_byte_ns"])
    for (b, a), rows in sorted(runs.items()):
        for stop in (11, 12):
            x, y = occupancy(rows, syms, stop)
            u, v = occupancy(rows, sizes, stop)
            denied += stop == 11 and u > x
            w.writerow([b, a, "got" if stop == 11 else "ready", x, u, y, v])
    print("misses", denied, "pass", not denied and sum(sizes) <= 50086174, file=sys.stderr)


if __name__ == "__main__":
    runs, layout = reproduce(Path(sys.argv[1]))
    with open(sys.argv[2]) as f:
        queues(runs, layout, list(csv.DictReader(f)))
