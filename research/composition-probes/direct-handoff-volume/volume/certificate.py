#!/usr/bin/env python3
"""Verify a fixed-order finisher optimum with integer sums. No numerical dependencies."""

from bisect import bisect_left
from collections import Counter
from dataclasses import dataclass, replace
import json
import lzma
from pathlib import Path
import sys

import gates

SCALE = 1 << 30
HERE = Path(__file__).resolve().parent


@dataclass(frozen=True)
class Row:
    """One complete finish interval with its original owner, weight and possible workers."""

    start: int
    stop: int
    owner: int
    mass: int
    allowed: int
    original: int


def instance(jobs, d, mass):
    """A bit per worker, cleared over each plan and before its first logged assignment."""
    n = 4 * len(jobs)
    busy = [0] * n
    active = [0] * n
    for j in jobs:
        mask = 1 << j.planner
        for t in range(j.assigned, j.published + 1):
            assert not busy[t] & mask
            busy[t] |= mask
        active[j.assigned] |= mask
        active[j.pickup] |= 1 << j.finisher
    for t in range(1, n):
        active[t] |= active[t - 1]
    rows = []
    for j, x in zip(jobs, mass, strict=True):
        allowed = active[j.pickup]
        for t in range(j.pickup, j.returned + 1):
            allowed &= ~busy[t]
        assert allowed >> d == 0 and allowed & (1 << j.finisher)
        rows.append(Row(j.pickup, j.returned, j.planner, x, allowed, j.finisher))
    return rows


def score(rows, workers):
    """A feasible assignment is a lower bound independent of all price certificates."""
    last = {}
    gain = 0
    for r, w in zip(rows, workers, strict=True):
        assert type(w) is int and w >= 0 and r.allowed & (1 << w)
        assert last.get(w, -1) < r.start < r.stop
        last[w] = r.stop
        gain += r.mass if w == r.owner else 0
    return gain


def upper(rows, masks, prices):
    """Sum the worker event capacities once and every job's best residual once."""
    n = len(rows)
    starts = [r.start for r in rows]
    # A price can be placed on a worker at any finish start. It constrains
    # every possible job interval covering that point, including its own.
    assert type(prices) is list
    at = {}
    for i, w, v in prices:
        assert type(i) is type(w) is type(v) is int
        assert 0 <= i < n and 0 <= w < 10 and v > 0 and (i, w) not in at
        at[i, w] = v
    result = sum(at.values())
    assert len(masks) == n
    for i, (r, mask) in enumerate(zip(rows, masks, strict=True)):
        assert 0 < mask and mask & ~r.allowed == 0
        end = bisect_left(starts, r.stop)
        assert i < end
        opts = []
        for w in range(mask.bit_length()):
            if mask & (1 << w):
                price = sum(at.get((k, w), 0) for k in range(i, end))
                opts.append((r.mass * SCALE if w == r.owner else 0) - price)
        result += max(opts)
    return result // SCALE


def tree(rows, masks, proof, counts):
    """Every real assignment has a child at each split, including uncovered colorings."""
    if set(proof) == {"prices"}:
        counts["leaves"] += 1
        counts["events"] += len(proof["prices"])
        return upper(rows, masks, proof["prices"])
    assert set(proof) == {"choose", "yes", "no"}
    i, w = proof["choose"]
    assert type(i) is type(w) is int and 0 <= i < len(rows) and 0 <= w < 10
    bit = 1 << w
    assert masks[i] & bit and masks[i] != bit

    def visit(key, m):
        alt = masks.copy()
        alt[i] = m
        return tree(rows, alt, proof[key], counts)

    return max(visit("yes", bit), visit("no", masks[i] ^ bit))


def check(rows, record):
    """Any partition of the jobs gives an upper bound. The lower witness is global."""
    assert set(record) == {"workers", "groups"}
    worker = record["workers"]
    lower = score(rows, worker)
    count = Counter()
    pos = bound = 0
    for end, proof in record["groups"]:
        assert type(end) is int and pos < end <= len(rows)
        part = rows[pos:end]
        u = tree(part, [r.allowed for r in part], proof, count)
        assert u == score(part, worker[pos:end])
        bound += u
        pos = end
    assert pos == len(rows) and bound == lower
    return bound, count


def report(root, archive, sweep=None):
    """Check all proofs and, if supplied, require exact agreement with the separate sweep."""
    records = json.loads(lzma.decompress(archive.read_bytes()))
    matches = sweep.read_text().splitlines() if sweep is not None else None
    stats = Counter()
    print("input layout arm name request N value groups leaves prices local moved gain")
    for label, d, entries, jobs in gates.cases(root):
        mass = list(map(gates.check.payload, entries))
        rows = instance(jobs, d, mass)
        record = records.pop(label)
        ans, c = check(rows, record)
        trial = [replace(j, finisher=w) for j, w in zip(jobs, record["workers"], strict=True)]
        gates.walk(trial, d, 4 * d, mass)
        layout, arm, name, request = label.split()
        trace = gates.r.trace_path(root, layout, arm, name, int(request))
        lines = trace.read_text().splitlines()
        for j in trial:
            for seq in (j.pickup, j.returned):
                word = lines[seq + 1].split()
                word[1] = str(j.finisher)
                lines[seq + 1] = " ".join(word)
        assert gates.r.verify(entries, int(request), lines) == trial
        local = score(rows, [row.original for row in rows])
        assert local <= ans <= sum(mass)
        if matches is not None:
            (result,) = [s for s in matches if s.startswith("opt " + label + " ")]
            x = list(map(int, result.split()[5:]))
            assert (x[0], x[2], x[4]) == (local, ans, ans - local)
        k = len(record["groups"])
        print(
            "input",
            label,
            len(rows),
            ans,
            k,
            c["leaves"],
            c["events"],
            local,
            sum(mass) - local,
            ans - local,
        )
        stats.update(c)
        stats["groups"] += k
        stats["jobs"] += len(rows)
        stats["orders"] += 1
    assert not records and stats["orders"] == 52 and stats["jobs"] == 52704
    print("totals", *stats.items())


if __name__ == "__main__":
    assert __debug__
    report(Path(sys.argv[1]), HERE / "certificate.json.xz", *map(Path, sys.argv[2:]))
