"""Exact event planning on all radius-one c=1 certificates, using ordinary copies.

Run with Python 3. Verifies compressed charts at every coordinate, clips at
the physical text seam, and compares farthest-reach with a byte-position DP.
"""

from itertools import groupby, product
from random import Random


def rotations(text):
    n = len(text)
    order = sorted(range(n), key=lambda i: text[i:] + text[:i])
    return order


def clipped_chains(text, order):
    """Each (a,h,d) certifies T[x:y]=T[x-d:y-d] for a<=x<y<=h."""
    n = len(text)
    rank = [0] * n
    for k, p in enumerate(order):
        rank[p] = k
    incoming = set()
    next_gap = {}
    for g in range(1, n):
        p, q = order[g - 1 : g + 1]
        if text[p] != text[q] or max(p, q) + 1 == n:
            continue
        if rank[p + 1] + 1 == rank[q + 1]:
            next_gap[g] = rank[q + 1]
            incoming.add(next_gap[g])
    desc = []
    for g in range(1, n):
        if g in incoming:
            continue
        lo, hi = sorted(order[g - 1 : g + 1])
        terminal = g
        while terminal in next_gap:
            terminal = next_gap[terminal]
        p, q = order[terminal - 1 : terminal + 1]
        stop = max(p, q) + int(text[p] == text[q])
        if hi < stop:
            desc.append((hi, stop, hi - lo))
    r = sum(1 for _ in groupby(text[p - 1] for p in order))
    assert n - 1 - len(incoming) <= r + 1
    return desc


def direct_limits(text, order):
    n = len(text)
    rank = [0] * n
    for k, p in enumerate(order):
        rank[p] = k
    rows = [{} for _ in range(n)]
    for p in range(n):
        for k in (rank[p] - 1, rank[p] + 1):
            if not 0 <= k < n:
                continue
            q = order[k]
            if q >= p:
                continue
            u, v = p, q
            while (
                max(u, v) + 1 < n
                and text[u] == text[v]
                and rank[u + 1] - rank[v + 1] == rank[u] - rank[v]
            ):
                u += 1
                v += 1
            length = u - p + int(text[u] == text[v])
            if length:
                rows[p][p - q] = length
    return rows


def min_events(baseline, charts, restricted=False):
    """Baseline source offsets can be arbitrary; a baseline slice always costs one event."""
    n = baseline[-1]
    vertices = (
        sorted(set(baseline) | {s for a, b, _ in charts for s in (a, b)})
        if restricted
        else list(range(n + 1))
    )
    best = {n: 0}
    for p in reversed(vertices[:-1]):
        ends = [next(b for b in baseline if b > p)]
        ends.extend(min(b, p + d) for a, b, d in charts if a <= p < b)
        best[p] = 1 + min(best[q] for q in vertices if p < q <= max(ends))
    return best[0]


def greedy(baseline, charts):
    n = baseline[-1]
    p = 0
    plan = []
    while p < n:
        head = next(q for q in baseline if q > p)
        stop, distance = max([(head, 0)] + [(min(h, p + d), d) for a, h, d in charts if a <= p < h])
        plan.append((p, stop, distance))
        p = stop
    return plan


def check(text, rng):
    n = len(text)
    if any(text == text[s:] + text[:s] for s in range(1, n)):
        return 0
    order = rotations(text)
    charts = clipped_chains(text, order)
    direct = direct_limits(text, order)
    for p in range(n):
        from_charts = {d: b - p for a, b, d in charts if a <= p < b}
        assert direct[p] == from_charts
    for _ in range(4):
        baseline = [0] + [p for p in range(1, n) if rng.randrange(3)] + [n]
        plan = greedy(baseline, charts)
        assert len(plan) == min_events(baseline, charts)
        for p, q, d in plan:
            if d:
                assert 0 <= p - d <= q - d <= p and text[p:q] == text[p - d : q - d]
    return 1


if __name__ == "__main__":
    rng = Random(1729)
    total = sum(
        check(bytes(w), rng)
        for alphabet, limit in [(2, 10), (3, 7)]
        for n in range(1, limit + 1)
        for w in product(range(alphabet), repeat=n)
    )
    print(total, "primitive chart systems and", total * 4, "greedy vs byte-DP optima checked.")
    t = b"abaababa"
    c = [d for d in clipped_chains(t, rotations(t)) if d[1] - d[0] >= 2]
    assert sorted(c) == [(3, 6, 3), (5, 8, 5)]
    assert min_events(list(range(9)), c) == 5
    t = b"abababz"
    c = clipped_chains(t, rotations(t))
    tape = [0, 2, 3, 5, 6, 7]
    assert c == [(2, 6, 2)] and min_events(tape, c) == 4 and min_events(tape, c, True) == 5
    for m in range(2, 33):
        t = b"ab" * m + b"c"
        assert clipped_chains(t, rotations(t)) == [(2, 2 * m, 2)]
    print("All three witnesses checked.")
