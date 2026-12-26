#!/usr/bin/env python3
"""Use path columns to suggest prices for large groups. Verification needs no solver."""

from collections import Counter, defaultdict
import numpy as np
from scipy.optimize import linprog
from scipy.sparse import coo_matrix

import meet
from together import MUL


class Expansion:
    """Reachable path states sorted by the remaining open interval."""

    def __init__(self, piece, allow, pivot, required):
        g = meet.Interior(piece, allow)
        self.pivot = pivot
        self.vertices = list(allow)
        self.dest = {v: j + 1 for j, v in enumerate(self.vertices)}
        self.labels = g.g.start
        self.tail = g.g.tail
        self.required = required
        self.reward = {(t.start, t.end): t.value for t in piece.terms}
        self.penalty = 1 + sum(self.reward.values())
        self.indices = {a: i for i, a in enumerate(self.labels)}
        self.size = len(self.labels) + len(self.vertices) + len(required)
        self.by_pair = defaultdict(list)
        for i, (a, b, _) in enumerate(required):
            self.by_pair[a].append((1 << b, i))
            self.by_pair[b].append((1 << a, i))

        # Each arc shrinks the open interval. A layer can be priced all at once.
        states = g.entries()
        seen = set(states)
        for s in states:
            for _, t, _ in g.extend(s, pivot):
                if t is not None and t not in seen:
                    states.append(t)
                    seen.add(t)

        def span(s):
            return s[1] - s[0]

        states.sort(key=span)
        pos = {s: i + 1 for i, s in enumerate(states)}
        self.entry = {a: pos[s] for a, s in zip(self.labels, g.entries(), strict=True)}
        self.nstates = len(states)
        offsets = [0]
        go = []
        item = []
        rewards = []
        fee = [[] for _ in required]
        self.bands = []
        start = 0
        for i, s in enumerate(states):
            a, b, mask = s
            for v, t, _ in g.extend(s, pivot):
                if t is None:
                    go.append(0)
                    item.append(0)
                    rewards.append(0)
                else:
                    for k, j in self.by_pair[v]:
                        if k & mask:
                            fee[j].append(len(go))
                    go.append(pos[t])
                    item.append(self.dest[v])
                    rewards.append(sum(w for k, w in g.gain[v] if k & mask))
            offsets.append(len(go))
            if i + 1 == len(states) or span(states[i + 1]) != b - a:
                self.bands.append(
                    (
                        start + 1,
                        i + 2,
                        offsets[start],
                        offsets[i + 1],
                        np.array(offsets[start : i + 1]) - offsets[start],
                    )
                )
                start = i + 1
        self.offsets = offsets
        self.go = np.array(go, dtype=np.int32)
        self.item = np.array(item, dtype=np.int32)
        self.rewards = np.array(rewards, dtype=float)
        self.fee = [np.array(group, dtype=np.int32) for group in fee]
        self.pool = {}

    def column(self, seq):
        """Use sorted vertices to recover the ordinary edges independently of orientation."""
        if seq in self.pool:
            return False
        chosen = set(seq)
        earned = {e: w for e, w in self.reward.items() if e[0] in chosen and e[1] in chosen}
        rows = [self.indices[seq[0]]]
        m = len(self.labels)
        rows.extend(m + self.dest[v] - 1 for v in seq[1:])
        rows.extend(
            m + len(self.vertices) + i
            for i, (a, b, _) in enumerate(self.required)
            if (a, b) in earned
        )
        self.pool[seq] = (rows, sum(earned.values()), tuple(earned))
        return True

    def seed(self, original, allow):
        """Seed the restricted LP with every entry, first steps and available original paths."""
        nxt = {u: v for v, p in allow.items() if (u := original[v]) in p}
        for a in self.labels:
            self.column((a,))
            for v in self.vertices:
                if self.tail[a] in allow[v]:
                    self.column((a, v))
            seq = [a]
            while self.tail.get(seq[-1]) in nxt:
                seq.append(nxt[self.tail[seq[-1]]])
            self.column(tuple(seq))

    def extend(self, p):
        """Return the best improving paths after optimizing each first decision."""
        n = len(self.labels)
        m = len(self.vertices)
        prices = np.r_[0.0, p[n : n + m]]
        val = self.rewards - prices[self.item]
        for k, r in enumerate(self.fee):
            val[r] -= p[n + m + k]
        best = np.zeros(self.nstates + 1)
        for u, v, l, h, ind in self.bands:
            val[l:h] += best[self.go[l:h]]
            best[u:v] = np.maximum.reduceat(val[l:h], ind)
        added = 0
        for k, a in enumerate(self.labels):
            j = self.entry[a]
            l, h = self.offsets[j - 1 : j + 1]
            if best[j] <= p[k] + 1.0e-5:
                continue
            for first in np.argsort(-val[l:h], kind="stable")[:6]:
                i = l + first
                if val[i] <= p[k] + 1.0e-5:
                    break
                vertices = []
                while self.item[i]:
                    vertices.append(self.vertices[self.item[i] - 1])
                    j = self.go[i]
                    lo, hi = self.offsets[j - 1 : j + 1]
                    i = lo + np.argmax(val[lo:hi])
                seq = (a, *sorted(vertices))
                if self.column(seq):
                    added += 1
        return added

    def optimize(self):
        """All dual values and primal paths will be independently checked."""
        n = len(self.labels)
        m = len(self.vertices)
        rhs = np.array([1] * (n + m) + [int(v) for _, _, v in self.required])
        for _ in range(1000):
            # Signed artificial columns bound the suggested prices, including empty branches.
            row = []
            col = []
            cost = []
            for j, (rows, value, _) in enumerate(self.pool.values()):
                row.extend(rows)
                col.extend([j] * len(rows))
                cost.append(-value)
            vals = [1.0] * len(row)
            for i in range(n, self.size):
                for x in (1.0, -1.0):
                    row.append(i)
                    col.append(len(cost))
                    vals.append(x)
                    cost.append(self.penalty)
            mat = coo_matrix((vals, (row, col)), shape=(self.size, len(cost))).tocsc()
            sol = linprog(cost, A_eq=mat, b_eq=rhs, method="highs-ds")
            if not sol.success:
                raise RuntimeError(sol.message)
            p = -sol.eqlin.marginals
            if not self.extend(p):
                break
        else:
            raise RuntimeError("insufficient column iterations")
        prices = [round(MUL * float(x)) for x in p[n:]]
        bid = {"meet": [self.pivot, prices[:m], prices[m:]]}
        edges = Counter()
        active = Counter()
        for path, w in zip(self.pool, sol.x[: len(self.pool)], strict=True):
            if w <= 0:
                continue
            for a, b in zip(path, path[1:]):
                edges[self.tail[a], b] += float(w)
            for e in self.pool[path][2]:
                active[e] += float(w)
        return bid, edges, active, -sol.fun, len(self.pool)


def proposal(piece, original, pivot, incremental=False):
    """Return a caller for the checked predecessor and same-path branches."""

    def run(q, allow, required):
        assert q is piece
        g = Expansion(piece, allow, pivot, required)
        g.seed(original, allow)
        if incremental:
            import warm

            return warm.price(g)
        return g.optimize()

    return run
