"""Price all c=1 radius-one ordinary matches in the marked W16 first-open tape.

Uses an explicit cyclic suffix array to supply the charts independently of the
acquisition implementation. All lengths and positions are RLE1-encoded bytes.
An optional whole-token repeat has minimum length 8 by default. The dynamic
program is a byte-grid reference for the compressed planning algorithm.
"""

import argparse
from bisect import bisect_left
from collections import deque
from itertools import accumulate
from pathlib import Path
import numpy as np

from w16_mixed_plan import native
from ordinary_tape_plan import ordinary_lpf, rle1
from w16_proxy_overlay_check import sa_doubling


def adjacent(t):
    n = len(t)
    sa = sa_doubling(t, True)
    isa = np.empty(n, dtype=np.int64)
    isa[sa] = np.arange(n)
    psi = isa[(sa + 1) % n]
    f = np.frombuffer(t, dtype=np.uint8)[sa]
    nxt = np.full(n, -1, dtype=np.int64)
    keep = (f[1:] == f[:-1]) & (psi[1:] == psi[:-1] + 1)
    nxt[1:][keep] = psi[1:][keep]
    result = np.full(n, -1, dtype=np.int64)
    result[0] = 0
    for i in range(1, n):
        if result[i] >= 0:
            continue
        j = i
        path = []
        while result[j] < 0 and nxt[j] >= 0:
            path.append(j)
            j = nxt[j]
        if result[j] < 0:
            result[j] = int(f[j] == f[j - 1])
        for old in reversed(path):
            result[old] = result[nxt[old]] + 1
    return sa.tolist(), result.tolist()


def certificate(t):
    # Each extent is a lower bound on the physical linear LCE. Include every
    # earlier ordinary source at radius one, no wrapping and no SA 0/-1 join.
    n = len(t)
    reaches = [(p, None) for p in range(n)]
    sa, h = adjacent(t)
    for j in range(1, n):
        q, p = sorted((sa[j - 1], sa[j]))
        b = min(n, p + h[j], p + p - q)
        if b > reaches[p][0]:
            reaches[p] = (b, q)
    return reaches


def intervals(t, ev, packed):
    ends = [0, *accumulate(e[0] for e in ev)]
    blocks = []
    for i, e in enumerate(ev):
        kind, delta = e[2:]
        if packed and kind == "arena":
            delta = None
        if blocks and blocks[-1][2:] == (kind, delta):
            blocks[-1] = (blocks[-1][0], ends[i + 1], kind, delta)
        else:
            blocks.append((ends[i], ends[i + 1], kind, delta))
    for a, b, k, delta in blocks:
        for p in range(a, b):
            yield (b, None) if k == "arena" else (min(b, p - delta), p + delta)


def greedy_set(reach, L):
    n = len(reach)
    out = [(p, None) for p in range(n)]
    p = 0
    while p < n:
        b, src = reach[p]
        if b - p >= L:
            out[p] = (b, src)
            p = b
        else:
            p += 1
    return out


def oracle(t, ev, base, reach, lpf, sources, token_min=8, whole_charts=False):
    # Edges for a native copy or a chart form intervals in endpoint order.
    # A token edge similarly reaches every token boundary in a contiguous
    # range, starting at its threshold. Use queues retaining nondominated
    # active items; priorities are kept in a heap for independently delayed
    # token edges and for the whole-interval chart control.
    from heapq import heappush, heappop

    n = len(t)
    ends = [0, *accumulate(e[0] for e in ev)]
    at = {x: i for i, x in enumerate(ends)}
    waiting = {}
    active = []
    active_tok = []
    d = [0] * (n + 1)
    back = [None] * (n + 1)
    for p in range(n + 1):
        for task in waiting.pop(p, []):
            cost, b, i, src, kind = task
            heappush(active_tok if kind == "token" else active, task)
        if p:
            while active and active[0][1] < p:
                heappop(active)
            assert active
            opt = active[0]
            if p in at:
                while active_tok and active_tok[0][1] < p:
                    heappop(active_tok)
                if active_tok and active_tok[0] < opt:
                    opt = active_tok[0]
            d[p], _, i, src, kind = opt
            back[p] = (i, src, kind)
        if p == n:
            break
        for vec, kind in ((base, "baseline"), (reach, "chart")):
            b, src = vec[p]
            if b <= p:
                continue
            # Use a homogeneous sortable integer field for source sentinel.
            task = (d[p] + 1, b, p, (-1 if src is None else src), kind)
            if kind == "chart" and whole_charts:
                waiting.setdefault(b, []).append(task)
            else:
                heappush(active, task)
        if lpf and p in at:
            i = at[p]
            lo = bisect_left(ends, p + token_min, i + 1)
            hi = i + lpf[i]
            if lo <= hi:
                waiting.setdefault(ends[lo], []).append(
                    (d[p] + 1, ends[hi], p, ends[sources[i]], "token")
                )
    p = n
    ops = []
    while p:
        a, src, kind = back[p]
        ops.append((a, p, src, kind))
        p = a
    out = bytearray()
    for a, b, src, kind in reversed(ops):
        assert len(out) == a
        if src < 0:
            out.extend(t[a:b])
        else:
            assert src + b - a <= a
            out.extend(out[src : src + b - a])
    assert out == t
    return len(ops)


def census(path):
    t = rle1(Path(path).read_bytes()[:200000])
    ev = native(t)
    h = certificate(t)
    z = [(p, None) for p in range(len(t))]
    gd = greedy_set(h, 8)
    lens, src = ordinary_lpf([e[1] for e in ev])
    print(path, len(t), len(ev), flush=True)
    for pack in [False, True]:
        base = list(intervals(t, ev, pack))
        for token in [False, True]:
            f = lens if token else []
            a = oracle(t, ev, base, z, f, src)
            b = oracle(t, ev, base, gd, f, src, whole_charts=True)
            c = oracle(t, ev, base, h, f, src)
            print(f"packed={pack}, token={token}: {a}, {b}, {c}", flush=True)


def self_check():
    """Compare every clipped extent and every event count to direct oracles."""
    from itertools import product
    from random import Random

    rng = Random(2582379)
    counts = [0, 0, 0]
    for q, max_n in ((2, 9), (3, 6)):
        for n in range(1, max_n + 1):
            for word in product(range(q), repeat=n):
                t = bytes(word)
                rots = [t[i:] + t[:i] for i in range(n)]
                if len(set(rots)) != n:
                    continue
                sa = sorted(range(n), key=rots.__getitem__)
                isa = [sa.index(p) for p in range(n)]
                direct = [p for p in range(n)]
                for i, j in zip(sa, sa[1:]):
                    a, b = i, j
                    h = 0
                    while t[a] == t[b]:
                        h += 1
                        a = (a + 1) % n
                        b = (b + 1) % n
                        if isa[b] != isa[a] + 1:
                            break
                        assert h < n
                    low, high = sorted((i, j))
                    direct[high] = max(direct[high], min(n, high + h, 2 * high - low))
                reach = certificate(t)
                assert direct == [b for b, _ in reach]
                counts[0] += 1
                counts[1] += n
                if rng.randrange(3):
                    continue
                # A random literal staging arrangement lets nonsingleton packed
                # native events coexist with clipped chart and long-token edges.
                part = [(p, bytes([v])) for p, v in enumerate(word)]
                tape = [(1, v[0], "arena", rng.randrange(7) - p) for p, v in part]
                lens, sources = ordinary_lpf([v[0] for _, v in part])
                for pack in (False, True):
                    base = list(intervals(t, tape, pack))
                    for use_tok in (False, True):
                        threshold = 2
                        dp = [0] + [n + 1] * n
                        for i in range(n):
                            for j in range(i + 1, n + 1):
                                okay = j <= max(base[i][0], direct[i])
                                if use_tok and j - i >= threshold:
                                    okay |= any(
                                        t[s : s + j - i] == t[i:j] for s in range(i - (j - i) + 1)
                                    )
                                if okay:
                                    dp[j] = min(dp[j], dp[i] + 1)
                        f = lens if use_tok else []
                        assert oracle(t, tape, base, reach, f, sources, threshold) == dp[-1]
                        counts[2] += 1
    print("direct tests: words, c=1 pointwise extents, whole plans:", *counts)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("paths", nargs="*")
    config = parser.parse_args()
    if config.check:
        self_check()
    for p in config.paths:
        census(p)
