#!/usr/bin/env python3
"""Suggest path potentials and matching witnesses. The verifier uses exact integers."""

from collections import Counter
import json
import lzma
from pathlib import Path
import sys

import numpy as np
from scipy.optimize import linprog
from scipy.sparse import coo_matrix

from together import Cover, MODES, MUL, gates


def proposal(piece, allow):
    """Minimize one potential-drop bound. Prices are for a single component."""
    costs = []
    limits = []
    row = []
    col = []
    data = []
    rhs = []

    def variable(cost, lo=0, hi=None):
        k = len(costs)
        costs.append(cost)
        limits.append((lo, hi))
        return k

    def add(r, k, w):
        row.append(r)
        col.append(k)
        data.append(w)

    penalty = 1 + sum(t.value for t in piece.terms)
    p = {v: variable(1, -penalty) for v in allow}
    q = {}
    edge = {}
    for v, sources in allow.items():
        for u in sources:
            if u not in q:
                q[u] = variable(1)
            r = len(rhs)
            edge[u, v] = r
            rhs.append(0)
            add(r, p[v], -1)
            add(r, q[u], -1)

    potential = []
    for t in piece.terms:
        z = {v: variable(0, 0, t.value) for v in t.internal}
        potential.append(list(z.values()))
        for u, v in t.edges:
            if (u, v) not in edge:
                continue
            k = piece.root[u]
            r = edge[u, v]
            if k == t.start:
                # Direct rewards or source → internal. Potential is at most V.
                rhs[r] -= t.value
                if v != t.end:
                    add(r, z[v], -1)
            elif v == t.end:
                add(r, z[k], 1)
            else:
                h = variable(0)
                add(r, h, 1)
                a = len(rhs)
                rhs.append(0)
                add(a, z[k], 1)
                add(a, z[v], -1)
                add(a, h, -1)
    mat = coo_matrix((data, (row, col)), shape=(len(rhs), len(costs))).tocsc()
    solution = linprog(costs, A_ub=mat, b_ub=np.array(rhs), bounds=limits, method="highs-ds")
    if not solution.success:
        raise RuntimeError(solution.message)

    def scaled(i):
        return max(0, round(MUL * float(solution.x[i])))

    bid = [
        [[u, scaled(i)] for u, i in q.items() if scaled(i)],
        [
            [min(t.value * MUL, scaled(i)) for i in z]
            for z, t in zip(potential, piece.terms, strict=True)
        ],
    ]
    score = {e: -float(solution.ineqlin.marginals[r]) for e, r in edge.items()}
    x = {v: max(choices, key=lambda u: score[u, v]) for v, choices in allow.items()}
    if len(set(x.values())) != len(x):
        x = None
    split = min(
        ((abs(a - 0.5), v, u) for (u, v), a in score.items() if len(allow[v]) > 1), default=None
    )
    return bid, x, split


def solve(piece, original):
    """Cover all predecessor choices, never relabel a relaxation as a schedule."""
    witness = {v: original[v] for v in piece.allowed}
    best = piece.revenue(witness)
    ceiling = sum(t.value for t in piece.terms)

    def visit(allow):
        nonlocal best, witness
        if best == ceiling:
            return None
        bid, x, split = proposal(piece, allow)
        if x is not None:
            gain = piece.revenue(x)
            if gain > best:
                best = gain
                witness = x
        if best == ceiling:
            return None
        if piece.upper(allow, bid) <= best:
            return bid
        if split is None:
            raise ValueError("no legal branch while upper certificate remains open")
        _, v, u = split
        yes = visit({**allow, v: (u,)})
        no = visit({**allow, v: tuple(k for k in allow[v] if k != u)})
        return [v, u, yes, no]

    proof = visit(piece.allowed)
    assert piece.bound(proof, Counter()) == best
    return [[witness[v] for v in piece.allowed], proof]


def compute(c, mode, win):
    """Generate and verify each full matching including components without rewards."""
    _, _, terms = c.rewards(mode)
    groups = c.pieces(terms)
    record = [solve(piece, c.original) for piece in groups]
    result = c.check(mode, record, win)
    return record, result


def build(root, folder):
    """Use one file per input and order so a completed proof needs no recomputation."""
    folder.mkdir(exist_ok=True)
    records = {}
    for label, d, entries, jobs in gates.cases(root):
        mass = list(map(gates.check.payload, entries))
        c = Cover(jobs, d, mass)
        out = {}
        for mode in MODES:
            path = folder / (label.replace(" ", "-") + "-" + mode + ".json.xz")
            if path.is_file():
                rec = json.loads(lzma.decompress(path.read_bytes()))
                result = c.check(mode, rec, 4 * d)
            else:
                rec, result = compute(c, mode, 4 * d)
                raw = json.dumps(rec, separators=(",", ":")).encode()
                with path.open("xb") as f:
                    f.write(lzma.compress(raw, preset=3))
            print(label, mode, *result, flush=True)
            out[mode] = rec
        records[label] = out
    assert len(records) == 52
    data = json.dumps(records, separators=(",", ":"), sort_keys=True).encode()
    with (folder / "joint.json.xz").open("xb") as f:
        f.write(lzma.compress(data))


if __name__ == "__main__":
    assert __debug__
    build(*map(Path, sys.argv[1:]))
