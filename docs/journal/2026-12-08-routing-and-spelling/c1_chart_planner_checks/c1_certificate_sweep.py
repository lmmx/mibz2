"""Minimum-event planner for c=1 chart certificates on encoded W16 proxy tapes.

A record (start,end,delta) certifies all subintervals of [start,end).
A finite positive delta is the distance to a matching earlier source.
Only ordinary, nonoverlapping output copies are allowed. A None delta
represents a literal/arena span. Choose the furthest end on each step.
"""

from argparse import ArgumentParser
from itertools import accumulate, product
from pathlib import Path
from w16_all_chart_census import adjacent, certificate
from w16_mixed_plan import native
from ordinary_tape_plan import ordinary_lpf, rle1


def chart_lists(t):
    """Construct sorted records from a cyclic SA (test oracle for acquisition)."""
    n = len(t)
    if n <= 1:
        return ([], [])
    sa, _ = adjacent(t)
    isa = [0] * n
    for i, p in enumerate(sa):
        isa[p] = i
    psi = [isa[(p + 1) % n] for p in sa]
    succ = [0] * n
    has_pred = [False] * n
    for v in range(1, n):
        l, r = sa[v - 1], sa[v]
        if max(l, r) < n - 1 and t[l] == t[r] and psi[v] == psi[v - 1] + 1:
            succ[v] = psi[v]
            has_pred[succ[v]] = True
    charts = ([], [])
    visited = 0
    for v in range(1, n):
        if has_pred[v]:
            continue
        l, r = sa[v - 1], sa[v]
        q, p = sorted((l, r))
        term = v
        w = 0
        while succ[term]:
            w += 1
            term = succ[term]
        visited += w + 1
        w += int(t[sa[term - 1]] == t[sa[term]])
        if w:
            charts[int(l < r)].append((p, p + w, p - q))
    assert visited == n - 1
    for group in charts:
        group.sort()
        assert all(e[1] <= f[0] for e, f in zip(group, group[1:]))
    return charts


def base_spans(events, packed):
    blocks = []
    p = 0
    for w, _, kind, delta in events:
        signature = (kind, None if packed and kind == "arena" else delta)
        if blocks and blocks[-1][2] == signature:
            blocks[-1] = (blocks[-1][0], p + w, signature)
        else:
            blocks.append((p, p + w, signature))
        p += w
    return [(a, b, None if kind == "arena" else -delta) for a, b, (kind, delta) in blocks]


def token_spans(events, min_certificate):
    offsets = [0, *accumulate(e[0] for e in events)]
    lengths, sources = ordinary_lpf([e[1] for e in events])
    return [
        (offsets[i], offsets[i + h], offsets[i] - offsets[src])
        for i, (h, src) in enumerate(zip(lengths, sources))
        if h and offsets[i + h] - offsets[i] >= min_certificate
    ]


def sweep(n, base, charts, tokens=()):
    # In each chart direction, destination intervals are disjoint. Token
    # interval ends can be maximised over every start seen so far: every
    # complete token certificate is already an ordinary copy.
    groups = (base, *charts)
    cursor = [0] * len(groups)
    best_token = (0, 0, None)
    j = p = 0
    events = []
    while p < n:
        best = p
        for k, group in enumerate(groups):
            i = cursor[k]
            while i < len(group) and group[i][1] <= p:
                i += 1
            cursor[k] = i
            if i == len(group):
                continue
            a, b, dist = group[i]
            if a <= p:
                end = b if dist is None else min(b, p + dist)
                if end > best:
                    best, source, kind = (
                        end,
                        None if dist is None else p - dist,
                        "base" if k == 0 else "chart",
                    )
        while j < len(tokens) and tokens[j][0] <= p:
            if tokens[j][1] > best_token[1]:
                best_token = tokens[j]
            j += 1
        if best_token[1] > best:
            best, source, kind = best_token[1], p - best_token[2], "token"
        assert p < best <= n
        events.append((p, best, source, kind))
        p = best
    return events


def replay(t, plan):
    out = bytearray()
    for a, b, src, _ in plan:
        assert a == len(out)
        if src is None:
            out.extend(t[a:b])
        else:
            assert 0 <= src and src + b - a <= a
            out.extend(out[src : src + b - a])
    assert bytes(out) == t


def check():
    cases = 0
    for sigma, maxn in ((2, 10), (3, 7)):
        for n in range(1, maxn + 1):
            for v in product(range(sigma), repeat=n):
                t = bytes(v)
                if (t + t).find(t, 1) != n:
                    continue
                # Direct all-rank cyclic adjacency is an independent check
                # on both the extents and splitting at the linear seam.
                c = chart_lists(t)
                expected = certificate(t)
                best = [p for p in range(n)]
                for group in c:
                    for a, b, d in group:
                        assert t[a:b] == t[a - d : b - d]
                        for p in range(a, b):
                            best[p] = max(best[p], min(b, p + d))
                assert best == [v[0] for v in expected]
                # Small byte-grid reference, including interval starts inside
                # an ordinary-copy cap, arbitrary base seams and token slices.
                base = []
                tokens = []
                for p in range(n):
                    if p == 0 or ((v[p] + p) % 3):
                        base.append((p, p + 1, None))
                    else:
                        a, _, d = base[-1]
                        base[-1] = (a, p + 1, d)
                    for q in range(p):
                        h = 0
                        while q + h < p and p + h < n and t[q + h] == t[p + h]:
                            h += 1
                        if h and (p + q) % 2 == 0:
                            tokens.append((p, p + h, p - q))
                for extra in ([], tokens):
                    dp = [0] + [n + 1] * n
                    for p in range(n):
                        choices = [
                            b if d is None else min(b, p + d)
                            for a, b, d in [*base, *c[0], *c[1], *extra]
                            if a <= p < b
                        ]
                        for j in range(p + 1, max(choices) + 1):
                            dp[j] = min(dp[j], dp[p] + 1)
                    plan = sweep(n, base, c, extra)
                    assert len(plan) == dp[-1]
                    replay(t, plan)
                cases += 1
    print(cases, "primitive words: chart extents, two shortest-path comparisons and replays each")


def price(path):
    t = rle1(Path(path).read_bytes()[:200000])
    events = native(t)
    c = chart_lists(t)
    tok = token_spans(events, 8)
    print(path, "encoded", len(t), "positive oriented chart records", sum(map(len, c)))
    for packed in (False, True):
        base = base_spans(events, packed)
        counts = []
        for charts, tokens in (([[], []], []), (c, []), ([[], []], tok), (c, tok)):
            plan = sweep(len(t), base, charts, tokens)
            replay(t, plan)
            counts.append(len(plan))
        print("packed", packed, "baseline, c=1, token slices, both", counts, flush=True)


if __name__ == "__main__":
    ap = ArgumentParser(description=__doc__)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("paths", nargs="*")
    a = ap.parse_args()
    if a.check:
        check()
    for p in a.paths:
        price(p)
