#!/usr/bin/env python3
"""Deliberately corrupt copies of the archived order, never the original observations."""

from pathlib import Path
import sys

from replay import certified, trace_path, verify


def refusal(rows, width, lines):
    """A damaged field must not appear to be another plausible record."""
    try:
        verify(rows, width, lines)
    except (AssertionError, IndexError, ValueError):
        return
    raise AssertionError("invalid record accepted")


def run(root):
    """Check state, ownership, entry size, route, tape, receipt and dropped records."""
    total = 0
    for item in ["wikidata", "wikidata-x4", "held-256", "wikidata-distinct"]:
        rows = certified(root, item)
        lines = trace_path(root, "default", "base", item, 10).read_text().splitlines()
        jobs = verify(rows, 10, lines)
        indices = {
            next(i for i, j in enumerate(jobs) if j.required and j.filled),
            next(i for i, j in enumerate(jobs) if j.required and not j.filled),
            next(i for i, j in enumerate(jobs) if not j.required),
            next(i for i, j in enumerate(jobs) if j.finisher != j.planner),
            next(i for i, j in enumerate(jobs) if j.previous >= 0 and j.incoming[0] > 0),
            len(rows) - 1,
        }
        attempts = 0
        for i in indices:
            j = jobs[i]
            for place in (j.assigned, j.published, j.pickup, j.returned):
                n = place + 1
                fields = lines[n].split()
                for col, original in enumerate(fields):
                    if col == 1:
                        value = str((int(original) + 1) % 10)
                    elif col == 2:
                        value = str((int(original) + 1) % len(rows))
                    elif col == 8:
                        value = f"{int(original, 16) ^ 1:08x}"
                    elif col == 10:
                        value = "invalid"
                    else:
                        value = str(int(original) + 1)
                    damaged = lines.copy()
                    damaged[n] = " ".join(fields[:col] + [value] + fields[col + 1 :])
                    refusal(rows, 10, damaged)
                    attempts += 1
                refusal(rows, 10, lines[:n] + lines[n + 1 :])
                refusal(rows, 10, lines[:n] + lines[n - 1 :])
                attempts += 2
            damaged = lines.copy()
            u, v = j.assigned + 1, j.returned + 1
            damaged[u], damaged[v] = damaged[v], damaged[u]
            refusal(rows, 10, damaged)
            attempts += 1
        refusal(rows, 10, ["epoch 0 9", *lines[1:]])
        refusal(rows, 10, [*lines[:-1], "checked 10 0"])
        attempts += 2
        total += attempts
        print("rejected", item, attempts)
    print("total", total)


if __name__ == "__main__":
    assert __debug__
    run(Path(sys.argv[1]))
