#!/usr/bin/env python3
"""Suggest node prices by a flow of single-worker histories with unit coverage."""

from collections import Counter
import json
import lzma
from pathlib import Path
import sys

import numpy as np
from scipy.optimize import linear_sum_assignment, linprog
from scipy.sparse import coo_matrix

import chain
import find_joint
import find_meet
import recover_chain
from together import Cover, MUL, gates

# Only the optional price search depends on these hints. For orders with a
# large expansion, choose path columns. The last number is the point at
# which that search changes ends. The verifier has no lookup table.
LARGE = {
    ("default base wikidata-x4 8", 5): 738,
    ("default base wikidata-x4 10", 11): 1508,
    ("default base wikidata-x4 20", 5): 989,
    ("default s wikidata 20", 1): 235,
    ("default s wikidata-x4 20", 8): 1630,
    ("jcc32 base wikidata-x4 20", 2): 0,
    ("jcc32 s wikidata-x4 10", 16): 2274,
}


def propose(piece, allow, required=()):
    """The continuous flow is only a source of suggestions for the integer check."""
    g = chain.Graph(piece, allow, required)
    levels = g.advance()
    state = {(a, mask): 0 for a in g.nodes for mask in sorted(levels[a])}
    state = dict(zip(state, range(len(state)), strict=True))
    dest = {a: k for k, a in enumerate(allow)}
    penalty = 1 + sum(t.value for t in piece.terms)
    rewards = [-penalty] * len(dest)
    choices = []
    inflow = list(range(len(dest)))
    here = []
    there = []
    for (a, mask), i in state.items():
        for v in g.child[a]:
            if not g.accepts(mask, v):
                continue
            j = state[v, g.state(mask, v)]
            rewards.append(g.earns(mask, v))
            choices.append((g.tail[a], v, mask))
            inflow.append(dest[v])
            here.append(i)
            there.append(j)
    flows = np.arange(len(dest), len(rewards))
    ones = np.ones(len(flows))
    conservation = coo_matrix(
        (np.r_[ones, -ones], (here + there, np.r_[flows, flows])), shape=(len(state), len(rewards))
    ).tocsc()
    limit = np.zeros(len(state))
    for a in g.start:
        limit[state[a, g.state(0, a)]] = 1
    needed = coo_matrix(
        (np.ones(len(inflow)), (inflow, np.arange(len(inflow)))), shape=(len(dest), len(rewards))
    ).tocsc()
    lp = linprog(
        -np.array(rewards, dtype=float),
        A_eq=needed,
        b_eq=np.ones(len(dest)),
        A_ub=conservation,
        b_ub=limit,
        method="highs-ds",
    )
    if not lp.success:
        raise ValueError(lp.message)
    prices = [-round(MUL * float(x)) for x in lp.eqlin.marginals]
    score = Counter()
    active = Counter()
    for w, (u, v, mask) in zip(lp.x[len(dest) :], choices, strict=True):
        if w > 0:
            score[u, v] += float(w)
            for bit, _ in g.gain[v]:
                if bit & mask:
                    active[bit.bit_length() - 1, v] += float(w)
    return {"chain": prices}, score, active, -lp.fun, len(choices)


def recover(allow, score):
    """Try a complete high-weight matching even for ties or fractional flows."""
    sources = sorted({u for vs in allow.values() for u in vs})
    dest = list(allow)
    if len(sources) < len(dest):
        return None
    i = {u: j for j, u in enumerate(sources)}
    w = np.full((len(dest), len(sources)), -1.0e6)
    for k, v in enumerate(dest):
        for u in allow[v]:
            w[k, i[u]] = score[u, v]
    _, js = linear_sum_assignment(w, maximize=True)
    x = dict(zip(dest, (sources[j] for j in js), strict=True))
    return x if all(u in allow[v] for v, u in x.items()) else None


def solve(piece, original, proposal=propose):
    """Split ambiguous predecessor choices only when a numerical suggestion needs it."""
    witness = {v: original[v] for v in piece.allowed}
    best = piece.revenue(witness)
    ceiling = sum(t.value for t in piece.terms)

    def visit(allow, required=()):
        nonlocal best, witness
        if best == ceiling:
            return None
        bid, score, active, *_ = proposal(piece, allow, required)
        x = recover(allow, score)
        if x is not None:
            gain = piece.revenue(x)
            if gain > best:
                best, witness = gain, x
        if best == ceiling:
            return None
        bound = piece.upper(allow, bid, required)
        if bound <= best:
            return bid
        if not any(1.0e-6 < z < 1.0 - 1.0e-6 for z in active.values()):
            alt = recover_chain.assignment(piece, allow, active)
            if alt is not None and (value := piece.revenue(alt)) > best:
                witness, best = alt, value
                if best >= bound:
                    return bid
        opts = [
            (abs(w - 0.5), a, b)
            for (a, b), w in active.items()
            if 1.0e-6 < w < 1 - 1.0e-6 and all((a, b) != (j, k) for j, k, _ in required)
        ]
        if opts:
            _, a, b = min(opts)
            yes = visit(allow, (*required, (a, b, True)))
            no = visit(allow, (*required, (a, b, False)))
            return {"pair": [a, b, yes, no]}
        _, v, u = min(
            (abs(score[u, v] - 0.5), v, u)
            for v, choices in allow.items()
            if len(choices) > 1
            for u in choices
        )
        yes = visit({**allow, v: (u,)}, required)
        no = visit({**allow, v: tuple(k for k in allow[v] if k != u)}, required)
        return [v, u, yes, no]

    proof = visit(piece.allowed)
    assert piece.bound(proof, Counter()) == best
    return [[witness[v] for v in piece.allowed], proof]


def build(root, folder):
    """Resume at single components, checking every reused component at the end."""
    folder.mkdir(exist_ok=True)
    records = {}
    for label, d, rows, jobs in gates.cases(root):
        c = Cover(jobs, d, list(map(gates.check.payload, rows)))
        key = label.replace(" ", "-")
        record = []
        for i, q in enumerate(c.pieces(c.rewards("any")[2])):
            path = folder / f"{key}-{i}.json"
            if not path.is_file():
                generator = propose
                if (label, i) in LARGE:
                    point = LARGE[label, i]
                    # The first two complete component proofs used fresh LPs.
                    # The remaining five reused a simplex basis across columns.
                    generator = find_meet.proposal(
                        q, c.original, point, incremental=point not in (0, 738)
                    )
                result = solve(q, c.original, generator)
                with path.open("x") as f:
                    json.dump(result, f)
            record.append(json.loads(path.read_bytes()))
        print(label, "any", *c.check("any", record, 4 * d), flush=True)
        other, res = find_joint.compute(c, "immediate", 4 * d)
        print(label, "immediate", *res, flush=True)
        records[label] = {"any": record, "immediate": other}
    assert len(records) == 52
    data = json.dumps(records, separators=(",", ":"), sort_keys=True).encode()
    with (folder / "joint.json.xz").open("xb") as f:
        f.write(lzma.compress(data))


if __name__ == "__main__":
    assert __debug__
    build(*map(Path, sys.argv[1:]))
