"""Finite checks of window equivalence, using actual selector decisions by extent.rs."""

import csv
import sys
from collections import Counter
from fractions import Fraction
from itertools import groupby, pairwise
from math import comb

L = 900000
P = 4096
H = 18


def pairs(v, h):
    for i in range(len(v)):
        x = 0
        for j in range(i, max(-1, i - h), -1):
            x += v[j]
            yield j, i, x


def thresholds(v, h, b):
    t = 0
    r = 0
    for i, c in enumerate(v):
        t += c
        while t > b or i + 1 > r + h:
            t -= v[r]
            r += 1
        yield r  # i+1 means even the singleton is too large


def shapes(n, h, q=()):
    i = len(q)
    if i == n:
        yield q
        return
    for j in range(max(i + 1 - h, q[-1] if q else 0), i + 1):
        yield from shapes(n, h, q + (j,))


def realize(q):
    # strict version including clipped tests
    a = [Fraction(0)]
    for j in q:
        lo = max(a[-1], a[j - 1] + 1) if j else a[-1]
        hi = a[j] + 1
        s = (lo + hi) / 2
        while any(s % 1 == t % 1 for t in a):
            s = (s + hi) / 2
        assert lo < s < hi
        a.append(s)
    order = {d: i for i, d in enumerate(sorted(t % 1 for t in a))}
    b = len(a)
    return [v - u for u, v in pairwise([b * (t // 1) + order[t % 1] for t in a])]


def check_q():
    count = 0
    for n in range(1, 10):
        hists = Counter()
        for q in shapes(n, n):
            x = realize(q)
            assert min(x) > 0 and max(x) <= n + 1
            assert q == tuple(thresholds(x, n, n + 1))
            hists[max(i + 1 - j for i, j in enumerate(q))] += 1
            count += 1
        assert sum(hists.values()) == comb(2 * n, n) // (n + 1)
        for h in range(1, n + 1):
            assert sum(1 for _ in shapes(n, h)) == sum(
                v for k, v in hists.items() if k <= h
            )
    print("realized shapes", count)


def ends(a, mode):
    start = 0
    raw = 0
    for i, r in enumerate(a):
        if (
            mode == "next"
            and i > start
            and (r["large"] or r["stream"] != a[i - 1]["stream"])
        ):
            yield i
            start = i
        raw += r["raw"]
        if (
            mode == "single"
            or (mode == "raw" and raw >= L // 2)
            or (mode == "header" and r["large"])
        ):
            yield i + 1
            start = i + 1
            raw = 0
    if start < len(a):
        yield len(a)


def windows(a, mode, writer):
    g = [0] + list(ends(a, mode))
    w = [a[i:j] for i, j in pairwise(g)]
    actual = [sum(r["bytes"] for r in batch) for batch in w]
    pred = [sum(r["large"] for r in batch) for batch in w]
    pages = [sum((r["alloc"]) for r in batch) for batch in w]
    assert max(pred) == 1
    assert all(x <= y for x, y in zip(actual, pages))
    print(
        mode,
        len(w),
        "maxblocks",
        max(map(len, w)),
        "maxsize",
        max(actual),
        "maxallowance",
        max(pages),
    )
    z = []
    lows = [2**62] * (H + 2)
    highs = [0] * (H + 2)
    top = [0] * (H + 2)
    for (j, i, x), (k, l, y), (u, v, t) in zip(
        pairs(actual, H), pairs(pages, H), pairs(pred, H), strict=True
    ):
        assert j == k == u and i == l == v and 0 <= t <= H
        assert x <= y
        z.append((i, x, y, t))
        lows[t] = min(lows[t], x)
        highs[t] = max(highs[t], x)
        top[t] = max(top[t], y)
    for k in range(1, H + 2):
        top[k] = max(top[k - 1], top[k])
    for k in reversed(range(H + 1)):
        lows[k] = min(lows[k], lows[k + 1])
    intervals = []
    for _, x, y, _ in sorted(z, key=lambda e: e[1]):
        if x == y:
            continue
        if not intervals or intervals[-1][1] < x:
            intervals.append([x, y])
        else:
            intervals[-1][1] = max(intervals[-1][1], y)
    loss = sum(y - x for x, y in intervals)
    print(
        "comparisons",
        len(z),
        "bands disagreeing",
        len(intervals),
        "distinct integer caps",
        loss,
    )
    print(
        "conflicts above a single max", [(x, y) for x, y in intervals if y > max(pages)]
    )
    for k in range(1, H + 1):
        b = (k * L + L // 2) // P * P
        lo = top[k]
        hi = lows[k + 1]
        assert lo <= b < hi
        assert all((x <= b) == (y <= b) == (t <= k) for _, x, y, t in z)
        q = list(thresholds(actual, H, b))
        assert q == list(thresholds(pages, H, b)) == list(thresholds(pred, H, k))
        e = k * L
        changed = sum(x <= e < y for _, x, y, _ in z)
        diff = {i for i, x, y, _ in z if x <= e < y}
        assert len(diff) == sum(
            u != v for u, v in zip(thresholds(actual, H, e), thresholds(pages, H, e))
        )
        writer.writerow(
            (
                mode,
                k,
                len(z),
                lo,
                hi if hi < 2**62 else "inf",
                b,
                changed,
                len(diff),
                sum((x <= e) != (t <= k) for _, x, y, t in z),
                sum(t == k for _, x, y, t in z),
                min((x for _, x, y, t in z if t == k), default=0),
                highs[k],
            )
        )
    if mode == "next":
        return Counter(actual)


def measure(path, res):
    with open(path) as f:
        one = [{k: int(v) for k, v in row.items()} for row in csv.DictReader(f)]
    for b in (0, 1):
        a = [r for r in one if r["large"] == b]
        print(
            "large",
            b,
            len(a),
            [
                (min(r[k] for r in a), max(r[k] for r in a))
                for k in ("sel", "syms", "raw", "bytes")
            ],
        )
    for r in one:
        assert r["level"] == 9 and r["large"] == int(r["sel"] >= 64)
        r["alloc"] = ((L - 1) // P + 1) * P if r["large"] else P
        assert 0 < r["bytes"] <= r["alloc"]
    print(
        "header bits including magic",
        min(r["test"] - r["bit"] for r in one),
        max(r["test"] - r["bit"] for r in one),
    )
    print(
        "total bytes",
        sum(r["bytes"] for r in one),
        "total allocations",
        sum(r["alloc"] for r in one),
    )
    cs = Counter()
    for _, blocks in groupby(one, key=lambda r: r["stream"]):
        blocks = list(blocks)
        cuts = [0] + list(ends(blocks, "next"))
        for i, j in pairwise(cuts):
            k = sum(r["bytes"] for r in blocks[i:j])
            if blocks[i]["large"]:
                assert k == L and j - i <= 2
                cs[j - i] += 1
            else:
                assert i == 0 and j == 1
                cs[0] += 1
                cs["bytes"] += k
    print("look-ahead grouping per copy", cs)
    a = one * 4
    assert list(ends(a, "raw")) == list(ends(a, "header"))
    with open(res, "w", newline="") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow(
            [
                "mode",
                "big",
                "comparisons",
                "fit_at",
                "miss_at",
                "midpoint",
                "boundary_disagreement",
                "jobs_changed",
                "rank_disagreement",
                "windows_at_rank",
                "rank_min",
                "rank_max",
            ]
        )
        for mode in ("single", "header", "next"):
            windows(a, mode, writer)


if __name__ == "__main__":
    check_q()
    measure(*sys.argv[1:])
