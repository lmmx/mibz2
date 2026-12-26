#!/usr/bin/env python3
"""Find candidate multipliers. Only certificate.py and integer arithmetic verify them."""

from bisect import bisect_left
import json
import lzma
from pathlib import Path
import sys

import numpy as np
from scipy.optimize import linprog
from scipy.sparse import coo_matrix

import certificate as cv
from certificate import gates


def pieces(rows):
    """All finish intervals starting before the current end remain in the component."""
    left = last = 0
    for i, r in enumerate(rows):
        if i and r.start > last:
            yield left, i
            left = i
        last = max(last, r.stop)
    yield left, len(rows)


def matrix(n, m, entries):
    """Build a sparse 0/1 incidence matrix."""
    if not entries:
        return coo_matrix((n, m))
    j, k = zip(*entries)
    return coo_matrix((np.ones(len(j)), (j, k)), shape=(n, m)).tocsc()


def suggest(rows, masks):
    """One color per interval. Any simultaneous set consumes one worker capacity."""
    a = []
    c = []
    idx = []
    limits = {}
    starts = [r.start for r in rows]
    penalty = sum(r.mass for r in rows) + 1
    for i, (r, mask) in enumerate(zip(rows, masks, strict=True)):
        for w in range(mask.bit_length()):
            if not mask & (1 << w):
                continue
            for k in range(i, bisect_left(starts, r.stop)):
                if masks[k] & (1 << w):
                    limits.setdefault((k, w), []).append(len(c))
            c.append(-r.mass if r.owner == w else 0)
            a.append((i, len(idx)))
            idx.append((i, w))
        # A private artificial worker keeps each subproblem feasible.
        c.append(penalty)
        a.append((i, len(idx)))
        idx.append((i, -1))
    b = []
    events = []
    for key, group in limits.items():
        if len(group) > 1:
            b.extend((len(events), j) for j in group)
            events.append(key)
    solution = linprog(
        c,
        A_ub=matrix(len(events), len(c), b),
        b_ub=np.ones(len(events)),
        A_eq=matrix(len(rows), len(c), a),
        b_eq=np.ones(len(rows)),
        method="highs-ds",
    )
    if not solution.success:
        raise RuntimeError(solution.message)
    costs = []
    for (k, w), v in zip(events, solution.ineqlin.marginals, strict=True):
        credit = round(-float(v) * cv.SCALE)
        if credit > 0:
            costs.append([k, w, credit])
    # Pick one whole candidate assignment, if available. Fractional or
    # approximate solutions are not evidence. Each witness is checked afresh.
    best = [(-1.0, -1)] * len(rows)
    split = []
    for (i, w), x in zip(idx, solution.x, strict=True):
        best[i] = max(best[i], (float(x), w))
        if w >= 0 and masks[i].bit_count() > 1:
            split.append((abs(float(x) - 0.5), i, w))
    choice = [w for _, w in best]
    candidate = None
    if all(w >= 0 for w in choice):
        last = {}
        for r, w in zip(rows, choice, strict=True):
            if last.get(w, -1) >= r.start:
                break
            last[w] = r.stop
        else:
            candidate = (cv.score(rows, choice), choice)
    return costs, candidate, min(split, default=None)


def solve(rows):
    """Split a fractional upper bound until it proves the best legal witness."""
    original = [r.original for r in rows]
    record = (cv.score(rows, original), original)

    def visit(masks):
        nonlocal record
        if cv.upper(rows, masks, []) <= record[0]:
            return {"prices": []}
        prices, candidate, split = suggest(rows, masks)
        if candidate is not None and candidate[0] > record[0]:
            record = candidate
        if cv.upper(rows, masks, prices) <= record[0]:
            return {"prices": prices}
        assert split is not None
        _, i, w = split
        only = masks.copy()
        only[i] = 1 << w
        without = masks.copy()
        without[i] ^= 1 << w
        return {"choose": [i, w], "yes": visit(only), "no": visit(without)}

    proof = visit([r.allowed for r in rows])
    return record[1], proof


def build(root, target):
    """Construct each proof independently and recheck it before compression."""
    all_records = {}
    for label, d, entries, jobs in gates.cases(root):
        rows = cv.instance(jobs, d, list(map(gates.check.payload, entries)))
        group = []
        workers = []
        for a, b in pieces(rows):
            choice, proof = solve(rows[a:b])
            workers.extend(choice)
            group.append([b, proof])
        rec = dict(workers=workers, groups=group)
        retained, c = cv.check(rows, rec)
        print(label, retained, len(group), c["leaves"], c["events"], flush=True)
        all_records[label] = rec
    assert len(all_records) == 52
    data = json.dumps(all_records, sort_keys=True, separators=(",", ":")).encode()
    with target.open("xb") as f:
        f.write(lzma.compress(data))


if __name__ == "__main__":
    assert __debug__
    build(*map(Path, sys.argv[1:]))
