"""Reference cache-tiled evaluation of family tapes; counts, not timings.
Requires family_tape_check.py from the preceding experiment in the same directory.
"""

from collections import deque
from itertools import product
from random import Random
import json
from family_tape_check import std, induce_lazy, Arena, tape, induce_direct, cyclic_bwt


def lengths_weights(m, events):
    d = [0] * (m + 1)
    c = [0] * (m + 1)
    for r, w, x in events:
        d[r] += 1
        d[r + w] -= 1
        if w > 1:
            c[r + 1] += 1
            c[r + w] -= 1
    lens = []
    weights = []
    v = z = 0
    for i in range(m):
        v += d[i]
        z += c[i]
        lens.append(v)
        weights.append(z)
    return lens, weights + [0]


def partition(lens, weights, cap, penalty=0):
    # Shortest path with a sliding minimum; charge boundary i except final.
    n = len(lens)
    p = [0]
    for v in lens:
        p.append(p[-1] + v)
    assert max(lens, default=0) <= cap
    dp = [0] * (n + 1)
    prev = [-1] * (n + 1)
    q = deque([0])
    for i in range(1, n + 1):
        while p[i] - p[q[0]] > cap:
            q.popleft()
        prev[i] = q[0]
        dp[i] = dp[q[0]] + weights[i] + penalty
        while q and dp[q[-1]] >= dp[i]:
            q.pop()
        q.append(i)
    cuts = [n]
    while cuts[-1]:
        cuts.append(prev[cuts[-1]])
    return cuts[::-1], dp[-1] - penalty * (len(cuts) - 1)


def greedy(lens, cap):
    cuts = [0]
    s = 0
    for i, v in enumerate(lens):
        if s + v > cap:
            cuts.append(i)
            s = 0
        s += v
    return cuts + [len(lens)]


def tiled(L, events, lens, cuts, order):
    m = len(lens)
    which = [0] * m
    for k, (a, b) in enumerate(zip(cuts, cuts[1:])):
        which[a:b] = [k] * (b - a)
    queues = [[] for _ in cuts[1:]]
    for r, w, x in events:
        end = r + w
        u = r
        while u < end:
            k = which[u]
            v = min(end, cuts[k + 1])
            queues[k].append((u, v - u, x + u - r))
            u = v
    out = [None] * sum(lens)
    offs = [0] * m
    z = 0
    for j in order:
        offs[j] = z
        z += lens[j]
    for k, (a, b) in enumerate(zip(cuts, cuts[1:])):
        local = []
        z = 0
        for i in range(a, b):
            local.append(z)
            z += lens[i]
        start = local[:]
        scratch = [None] * z
        for r, w, x in queues[k]:
            for i in range(w):
                p = local[r + i - a]
                assert scratch[p] is None
                scratch[p] = L[x + i]
                local[r + i - a] += 1
        assert all(v is not None for v in scratch)
        for i in range(a, b):
            j = i - a
            assert local[j] == start[j] + lens[i]
            out[offs[i] : offs[i] + lens[i]] = scratch[start[j] : local[j]]
    assert all(v is not None for v in out)
    return tuple(out), sum(map(len, queues))


def test(L, l, h, rng, nested=False):
    ar = Arena()
    p = std(L)
    q, lay, _, _ = induce_lazy(p, None, l, h, ar, raw=L)
    if nested and h - l > 1:
        k = max(1, (h - l) // 2)
        q, lay, _, _ = induce_lazy(q, lay, 0, k, ar)
        h = l + k
    events, _ = tape(ar, lay)
    lens, c = lengths_weights(len(q), events)
    direct, words = induce_direct(p, [(x,) for x in L], l, h)
    assert q == direct
    assert lens == list(map(len, words))
    cap = max(max(lens), rng.randrange(1, max(2, sum(lens) + 1)))
    penalty = rng.randrange(0, 10)
    cuts, cost = partition(lens, c, cap, penalty)
    # Independent quadratic optimum on bounded cases.
    dp = [0] + [10**9] * len(lens)
    for i in range(1, len(dp)):
        s = 0
        for j in range(i - 1, -1, -1):
            s += lens[j]
            if s > cap:
                break
            dp[i] = min(dp[i], dp[j] + c[i] + penalty)
    assert cost + penalty * (len(cuts) - 1) == dp[-1]
    order = list(range(len(q)))
    rng.shuffle(order)
    out, frags = tiled(L, events, lens, cuts, order)
    assert frags == len(events) + cost
    assert out == tuple(x for j in order for x in words[j])


def main():
    rng = Random(20261208)
    cases = 0
    for n in range(1, 8):
        for L in product(range(2), repeat=n):
            for l in range(n):
                for h in range(l + 1, n + 1):
                    test(L, l, h, rng)
                    cases += 1
                    if h - l > 1:
                        test(L, l, h, rng, True)
                        cases += 1
    for _ in range(500):
        n = rng.randint(2, 100)
        L = tuple(rng.randrange(5) for _ in range(n))
        l = rng.randrange(n)
        h = rng.randint(l + 1, n)
        test(L, l, h, rng, True)
        cases += 1
    print("exact comparisons", cases, "zero failures")
    rng = Random(42)
    t = json.dumps(
        [
            {
                "id": "Q" + str(i),
                "claim": "Q"
                + str(i % 13)
                + "$"
                + "".join(rng.choice("0123456789abcdef") for _ in range(32)),
                "type": "statement",
            }
            for i in range(350)
        ],
        separators=(",", ":"),
    )
    L = cyclic_bwt(t)
    lo = sum(c < '"' for c in L)
    hi = sum(c < "2" for c in L)
    qhi = sum(c == '"' for c in L)
    p = std(L)
    for name, nested in [("direct", False), ("nested", True)]:
        ar = Arena()
        q, lay, _, _ = induce_lazy(p, None, lo, hi if nested else lo + qhi, ar, raw=L)
        if nested:
            q, lay, _, _ = induce_lazy(q, lay, 0, qhi, ar)
        events, _ = tape(ar, lay)
        lens, c = lengths_weights(len(q), events)
        print(
            name, "bytes", sum(lens), "words", len(q), "events", len(events), "maxword", max(lens)
        )
        for cap in [256, 512, 1024, 4096, 8192]:
            if max(lens) > cap:
                continue
            g = greedy(lens, cap)
            cuts, cost = partition(lens, c, cap)
            order = list(range(len(q)))
            rng.shuffle(order)
            out, f = tiled(L, events, lens, cuts, order)
            assert f == len(events) + cost
            pen, pc = partition(lens, c, cap, 8)
            assert pc == sum(c[i] for i in pen[1:-1])
            print(
                "cap",
                cap,
                "greedy tiles",
                len(g) - 1,
                "greedy extra",
                sum(c[i] for i in g[1:-1]),
                "opt tiles",
                len(cuts) - 1,
                "opt extra",
                cost,
                "penalty8 tiles",
                len(pen) - 1,
                "penalty8 extra",
                pc,
            )


if __name__ == "__main__":
    main()
