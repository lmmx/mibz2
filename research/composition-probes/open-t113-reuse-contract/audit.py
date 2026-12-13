"""Exact finite-population bounds and small address/core trace falsifiers.

These are mathematical/synthetic checks, not PMU or cache measurements.
Run with no arguments for the archived deterministic result, or --counts JSON.
"""

import argparse
import itertools
import json
from collections import defaultdict
from pathlib import Path


def bounds(visits, misses, skipped):
    """Sharp overlap bounds when miss and skip sets' sizes alone are known."""
    if not all(type(x) is int for x in (visits, misses, skipped)):
        raise ValueError("counts must be exact integers")
    if not 0 <= misses <= visits or not 0 <= skipped <= visits:
        raise ValueError("need 0 <= misses, skipped <= visits")
    return max(0, misses + skipped - visits), min(misses, skipped)


def witness(visits, misses, skipped, overlap):
    low, high = bounds(visits, misses, skipped)
    if not low <= overlap <= high:
        raise ValueError("unattainable overlap")
    # Eligible skipped visits have indices [0, skipped).
    return list(range(overlap)) + list(range(skipped, skipped + misses - overlap))


def report(cells):
    rows = []
    for cell in cells:
        n, m, d = (cell[k] for k in ("visits", "misses", "skipped"))
        low, high = bounds(n, m, d)
        rows.append({**cell, "skipped_misses_min": low, "skipped_misses_max": high})
    return {"cells": rows, "skipped_misses_min": sum(r["skipped_misses_min"] for r in rows),
            "skipped_misses_max": sum(r["skipped_misses_max"] for r in rows)}


class Reuse:
    """Small trace oracle; O(number of distinct lines) per query.

    Keys are physical L2-sharing core domains, not lane, worker or logical CPU ids.
    Addresses are recorded byte addresses from one process/allocation epoch.
    Only modeled actual touches mutate state. The result is demand-trace reuse,
    not a prediction of hardware residency, prefetch or coherence.
    """

    def __init__(self):
        self.last = defaultdict(dict)
        self.tick = defaultdict(int)

    def observe(self, core, address, *, actual=True):
        if type(address) is not int or address < 0:
            raise ValueError("address must be a nonnegative byte address")
        line = address // 64
        last = self.last[core]
        before = last.get(line)
        result = {"line": line, "unseen": before is None,
                  "intervening_touches": None if before is None else self.tick[core] - before - 1,
                  "distinct_lines": None if before is None else sum(t > before for t in last.values())}
        if actual:
            last[line] = self.tick[core]
            self.tick[core] += 1
        return result


def checks():
    exhaustive = 0
    for n in range(9):
        observed = defaultdict(set)
        for bits in itertools.product((0, 1), repeat=n):
            m = sum(bits)
            for d in range(n + 1):
                observed[m, d].add(sum(bits[:d]))
                exhaustive += 1
        for (m, d), overlaps in observed.items():
            low, high = bounds(n, m, d)
            assert overlaps == set(range(low, high + 1))
            for overlap in overlaps:
                indices = witness(n, m, d, overlap)
                assert len(set(indices)) == m
                assert all(0 <= i < n for i in indices)
                assert sum(i < d for i in indices) == overlap

    r = Reuse()
    r.observe("core0", 0)
    same_line = r.observe("core0", 4)
    other_core = r.observe("core1", 4, actual=False)
    r.observe("core0", 60)
    boundary = r.observe("core0", 64, actual=False)
    assert same_line["distinct_lines"] == 0 and other_core["unseen"] and boundary["unseen"]
    # A probe for a skipped visit must not manufacture warmth for its successor.
    assert r.observe("core0", 68, actual=False)["unseen"]
    r.observe("core0", 64)
    for _ in range(4096):
        r.observe("core0", 128)
    repeated = r.observe("core0", 64, actual=False)
    assert repeated["intervening_touches"] == 4096 and repeated["distinct_lines"] == 1
    # The same address on another core never updates core0's private history.
    before = r.observe("core0", 64, actual=False)
    r.observe("core1", 64)
    assert r.observe("core0", 64, actual=False) == before
    # Warmth on the same physical core is shared across its logical threads.
    assert r.observe("core0", 68, actual=False)["distinct_lines"] == 1

    cells = [{"class": "near", "visits": 900, "misses": 90, "skipped": 90},
             {"class": "far", "visits": 100, "misses": 50, "skipped": 10}]
    counterexample = report(cells)
    assert counterexample["skipped_misses_min"] == 0
    assert counterexample["skipped_misses_max"] == 100
    populations = {}
    for name, extreme in (("none_skipped_miss", 0), ("all_skipped_miss", 1)):
        populations[name] = {}
        for cell in cells:
            n, m, d = (cell[k] for k in ("visits", "misses", "skipped"))
            lo, hi = bounds(n, m, d)
            populations[name][cell["class"]] = witness(n, m, d, (lo, hi)[extreme])
    return {"scope": "synthetic exact checks, not hardware evidence",
            "enumerated_assignments_and_prefixes": exhaustive,
            "line_falsifiers": {"same_line": same_line, "other_core": other_core,
                                "boundary": boundary, "repeated_touch": repeated},
            "counterexample": counterexample, "miss_indices": populations}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--counts", type=Path, help="JSON array of disjoint exact census cells")
    args = parser.parse_args()
    result = report(json.loads(args.counts.read_text())) if args.counts else checks()
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
