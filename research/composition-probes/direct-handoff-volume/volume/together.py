#!/usr/bin/env python3
"""Check joint locality bounds by worker paths, matching prices and integer drops."""

from collections import Counter, defaultdict
from dataclasses import dataclass, replace
import json
import lzma
from pathlib import Path
import sys

import chain
import gates
import meet
import paths

MUL = 1 << 30
HERE = Path(__file__).resolve().parent
MODES = ("any", "immediate")


def bits(mask):
    """Positions in a nonnegative bit set."""
    while mask:
        bit = mask & -mask
        yield bit.bit_length() - 1
        mask ^= bit


@dataclass(frozen=True)
class Term:
    """One logical reward. All its paths are confined to these edges."""

    start: int
    end: int
    value: int
    internal: tuple
    edges: tuple


@dataclass
class Piece:
    """A set of start choices not sharing a predecessor or a reward with another piece."""

    allowed: dict
    terms: list
    root: list

    def revenue(self, x):
        """Evaluate a complete matching on this piece."""
        assert set(self.allowed) == set(x) and len(set(x.values())) == len(x)
        assert all(u in self.allowed[v] for v, u in x.items())
        score = 0
        for t in self.terms:
            seen = {t.start}
            for u, v in t.edges:
                if x[v] == u and self.root[u] in seen:
                    seen.add(v)
            if t.end in seen:
                score += t.value
        return score

    def upper(self, allow, bid, required=()):
        """Bound a subset by integer positive drops and predecessor prices."""
        if bid is None:
            return sum(t.value for t in self.terms)
        if isinstance(bid, dict):
            if set(bid) == {"meet"}:
                pivot, prices, pair_prices = bid["meet"]
                return meet.upper(self, allow, prices, MUL, pivot, required, pair_prices)
            assert set(bid) == {"chain"}
            return chain.upper(self, allow, bid["chain"], MUL, required)
        prices, values = bid
        cost = dict(prices)
        assert len(cost) == len(prices)
        assert all(type(u) is type(k) is int and k > 0 for u, k in cost.items())
        credit = Counter()
        for t, theta in zip(self.terms, values, strict=True):
            assert all(type(k) is int and 0 <= k <= MUL * t.value for k in theta)
            potential = dict(zip(t.internal, theta, strict=True))
            potential[t.start] = MUL * t.value
            potential[t.end] = 0
            for u, v in t.edges:
                credit[u, v] += max(0, potential[self.root[u]] - potential[v])
        total = sum(cost.values())
        for v, sources in allow.items():
            total += max(credit[u, v] - cost.get(u, 0) for u in sources)
        return total // MUL

    def bound(self, proof, counts):
        """Both children of each branch cover all assignments of the parent."""

        def visit(allow, node, required=()):
            if isinstance(node, dict) and "pair" in node:
                assert set(node) == {"pair"}
                a, b, left, right = node["pair"]
                assert type(a) is type(b) is int and a < b and b in allow
                assert any(t.start == a and t.end == b for t in self.terms)
                counts["pair"] += 1
                return max(
                    visit(allow, left, (*required, (a, b, True))),
                    visit(allow, right, (*required, (a, b, False))),
                )
            if node is None or isinstance(node, dict) or len(node) == 2:
                counts["leaves"] += 1
                return self.upper(allow, node, required)
            v, u, left, right = node
            assert type(v) is type(u) is int and v in allow and u in allow[v] and len(allow[v]) > 1
            yes = {**allow, v: (u,)}
            no = {**allow, v: tuple(x for x in allow[v] if x != u)}
            return max(visit(yes, left, required), visit(no, right, required))

        return visit(self.allowed, proof)


class Cover:
    """Construct all possible immediately consecutive jobs and contract forced matches."""

    def __init__(self, jobs, d, mass):
        self.jobs, self.d, self.mass = jobs, d, mass
        self.release = [4 * len(jobs)] * d
        self.node = {}
        self.original = {}
        self.pred = {}
        self.root = list(range(d))
        last = list(range(d))
        pool = []
        free = 0
        for e, (kind, i, w) in enumerate(gates.ordered(jobs)):
            if self.release[w] > e:
                self.release[w] = e
                pool.append(w)
                free += 1
            if kind in (0, 2):
                v = len(self.root)
                self.node[i, kind] = v
                assert free > 0 and last[w] in pool
                self.pred[v] = tuple(pool)
                self.original[v] = last[w]
                self.root.append(self.root[pool[0]] if len(pool) == 1 else v)
                last[w] = v
                free -= 1
                if not free:
                    pool = []
            else:
                assert last[w] == self.node[i, kind - 1]
                free += 1
                pool.append(last[w])
        assert len(self.node) == 2 * len(jobs)
        self.variables = {v: p for v, p in self.pred.items() if len(p) > 1}
        count = Counter(u for vs in self.pred.values() for u in vs)
        assert all(count[vs[0]] == 1 for vs in self.pred.values() if len(vs) == 1)

    def graph(self):
        """Reachability of all possible predecessor edges after contracting fixed chains."""
        seen = [1 << i for i in range(len(self.root))]
        tail = seen.copy()
        for v, prev in self.variables.items():
            for u in prev:
                assert self.root[u] < v
                seen[v] |= seen[self.root[u]]
        for v in reversed(self.variables):
            for u in self.variables[v]:
                tail[self.root[u]] |= tail[v]
        return seen, tail

    def rewards(self, mode):
        """Immediate rewards are direct edges. Delayed rewards allow paths of arbitrary length."""
        assert mode in MODES
        fixed = possible = 0
        weights = Counter()
        direct = {}
        seen, tail = self.graph()
        for i, x in enumerate(self.mass):
            p, f = self.node[i, 0], self.node[i, 2]
            a, b = self.root[p], self.root[f]
            if mode == "immediate":
                if p not in self.pred[f]:
                    continue
                direct[a, b] = (p, f)
            elif not (seen[b] & (1 << a)):
                continue
            possible += x
            if a == b:
                fixed += x
            else:
                assert a < b
                weights[a, b] += x
        terms = []
        for (a, b), value in weights.items():
            if mode == "immediate":
                internal = ()
                edges = (direct[a, b],)
            else:
                sub = seen[b] & tail[a]
                assert (1 << a) & sub and (1 << b) & sub
                internal = tuple(v for v in bits(sub) if v not in (a, b))
                edges = tuple(
                    (u, v)
                    for v in (*internal, b)
                    for u in self.variables[v]
                    if (1 << self.root[u]) & sub
                )
            assert edges
            terms.append(Term(a, b, value, internal, edges))
        return fixed, possible, terms

    def pieces(self, terms):
        """Join choices that might conflict, then join every reward's full edge support."""
        parent = {v: v for v in self.variables}

        def key(v):
            while v != parent[v]:
                parent[v] = parent[parent[v]]
                v = parent[v]
            return v

        used = {}
        for v, sources in self.variables.items():
            for u in sources:
                parent[key(v)] = key(used.setdefault(u, v))
        for t in terms:
            for _, v in t.edges:
                parent[key(v)] = key(t.end)
        result = {}
        for v, p in self.variables.items():
            piece = result.setdefault(key(v), Piece({}, [], self.root))
            piece.allowed[v] = p
        for t in terms:
            result[key(t.end)].terms.append(t)
        return list(result.values())

    def replay(self, matching, window, trace=None):
        """Restore worker paths by propagating the ID of each original arrival."""
        assert set(matching) == set(self.pred) and len(set(matching.values())) == len(matching)
        owner = list(range(self.d))
        for v, p in self.pred.items():
            u = matching[v]
            assert v == len(owner) and type(u) is int and u in p
            owner.append(owner[u])
        trial = []
        for i, j in enumerate(self.jobs):
            p = owner[self.node[i, 0]]
            f = owner[self.node[i, 2]]
            assert self.release[p] <= j.assigned and self.release[f] <= j.pickup
            trial.append(replace(j, planner=p, finisher=f))
        gates.walk(trial, self.d, window, self.mass)
        if trace is not None:
            rows, width, lines = trace
            events = lines.copy()
            for e, (kind, i, w) in enumerate(gates.ordered(trial)):
                parts = events[e + 1].split()
                assert (int(parts[0]), int(parts[2])) == (kind, i)
                parts[1] = str(w)
                events[e + 1] = " ".join(parts)
            assert gates.r.verify(rows, width, events) == trial
        close = paths.observed(trial)
        same = empty = 0
        for i, (v, x) in enumerate(zip(trial, self.mass, strict=True)):
            assert close[i] == (matching[self.node[i, 2]] == self.node[i, 0])
            if v.planner == v.finisher:
                same += x
            if close[i]:
                empty += x
        assert empty <= same
        return (same, empty)

    def check(self, mode, record, window, trace=None):
        """Reconstruct one complete assignment and an exact integer upper bound."""
        fixed, possible, terms = self.rewards(mode)
        pieces = self.pieces(terms)
        matching = self.original.copy()
        counts = Counter()
        opt = fixed
        for group, pair in zip(pieces, record, strict=True):
            values, proof = pair
            x = dict(zip(group.allowed, values, strict=True))
            v = group.revenue(x)
            assert group.bound(proof, counts) == v
            opt += v
            matching.update(x)
        witness = self.replay(matching, window, trace)
        assert opt == witness[MODES.index(mode)] and opt <= possible
        return opt, possible, witness, len(pieces), counts["leaves"]


def report(root, archive):
    """Verify all exact maxima, cross-check individual bounds, and price the increment."""
    records = json.loads(lzma.decompress(archive.read_bytes()))
    paths_prior = (HERE / "paths.txt").read_text().splitlines()
    fixed_prior = (HERE / "certificate.txt").read_text().splitlines()
    stats = Counter()
    checks = Counter()
    print(
        "max layout arm file request mode observed possible achieved gain witness_any witness_immediate components leaves"
    )
    print(
        "compare layout arm file request joint_gain fixed_gain movable switched immediate_gain immediate_room"
    )
    print("sensitivity layout arm file request mode exposure gross net")

    def mark(name, ok):
        checks[name, "met" if ok else "miss"] += 1
        if not ok:
            print("miss", label, name)

    over = 0
    for label, d, rows, jobs in gates.cases(root):
        mass = list(map(gates.check.payload, rows))
        c = Cover(jobs, d, mass)
        layout, arm, name, width = label.split()
        logs = gates.r.trace_path(root, layout, arm, name, int(width)).read_text().splitlines()
        obs = c.replay(c.original, 4 * d)
        info = records.pop(label)
        assert set(info) == set(MODES)
        (f,) = [v for v in fixed_prior if v.startswith(f"input {label} ")]
        local, moved, fixed = map(int, f.split()[-3:])
        (s,) = [v for v in paths_prior if v.startswith(f"stock {label} seen ")]
        prev = dict(zip(paths.KEYS, map(int, s.split()[6:]), strict=True))
        assert local == prev["local"] == obs[0] and moved == prev["remote"]
        assert obs[1] == prev["local_clean"]
        limit = (local + prev["movable"], prev["local_idle"] + prev["remote_idle"])
        gains = []
        for k, mode in enumerate(MODES):
            opt, possible, revenue, pieces, leaves = c.check(
                mode, info[mode], 4 * d, (rows, int(width), logs)
            )
            assert obs[k] <= opt <= possible == limit[k]
            gain = opt - obs[k]
            gains.append(gain)
            print("max", label, mode, obs[k], possible, opt, gain, *revenue, pieces, leaves)
            stats["trials"] += 1
            stats["groups"] += pieces
            stats["leaves"] += leaves
        extra, close = gains
        assert extra >= fixed and obs[0] + extra >= obs[1] + close
        room = limit[1] - obs[1]
        print("compare", label, extra, fixed, prev["movable"], moved, close, room)
        stats["jobs"] += len(jobs)
        if d == 1:
            assert local == sum(mass) and not extra and not close
        if name == "wikidata-distinct":
            mark("long", 4 * extra < prev["movable"])
        if name != "wikidata-x4" or width != "10":
            continue
        mark("vs_fixed", 4 * extra >= 5 * fixed)
        mark("vs_paths", 5 * extra < 4 * prev["movable"])
        mark("half", 2 * close >= room)
        mark("later", close < extra)
        assert close < 21080000
        over += extra > 21080000
        for mode, value in zip(MODES, gains, strict=True):
            for scale in (1, 0.25):
                gross = scale * value / 34e6
                print("sensitivity", label, mode, scale, f"{gross:.8f}", f"{gross - 0.620:.8f}")
            mark("quarter_" + mode, value < 4 * 21080000)
    assert not records and stats["jobs"] == 52704 and stats["trials"] == 104
    print("over_debit", over, over >= 2)
    for (name, verdict), n in sorted(checks.items()):
        print("decision", name, verdict, n)
    print("verified", *stats.items())


if __name__ == "__main__":
    assert __debug__
    report(Path(sys.argv[1]), Path(sys.argv[2]) if len(sys.argv) > 2 else HERE / "joint.json.xz")
