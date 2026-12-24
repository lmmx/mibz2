#!/usr/bin/env python3
"""Plan two executable copy waves from just the placed run-head certificates.

Forward, cyclic, encoded coordinates. Exact mode walks two rank streams at
each positive residual and charges them. One-letter mode never walks a link.
The planner works on intervals and never opens a spelling rule.
"""

from bisect import bisect_right
from collections import Counter
from sparse_ports import contract


def union(pieces):
    out = []
    for a, b in sorted(pieces):
        if a < b:
            if out and a <= out[-1][1]:
                out[-1] = out[-1][0], max(out[-1][1], b)
            else:
                out.append((a, b))
    return out


def subtract(pieces, mask):
    """Sorted disjoint [a,b, ...] minus a sorted disjoint interval mask."""
    j = 0
    out = []
    for a, b, *suffix in pieces:
        while j < len(mask) and mask[j][1] <= a:
            j += 1
        while j < len(mask) and mask[j][0] < b:
            l, r = mask[j]
            if l > a:
                out.append((a, l, *suffix))
            a = max(a, r)
            if a >= b:
                break
            j += 1
        if a < b:
            out.append((a, b, *suffix))
    return out


def rank(cert, owner, primary):
    q = {}
    i = k = 0
    while i not in q:
        q[i] = k
        c, _, i = cert[i]
        k += c
    assert i == 0 and len(q) == len(cert)
    a, j = owner[primary]
    base = q[a] + j
    for h in q:
        q[h] = (q[h] - base) % k
    return q, k


def charts(cert, owner, q, n, end, exact, stats):
    """Each piece has a constant displacement and an absolute match end."""
    E = list(end)
    assert E[0] == 0 and all(a < b for a, b in zip(E, E[1:]))
    index = {e: i for i, e in enumerate(E)}

    def residual(e):
        i = index[e]
        if end[E[i - 1]][1] != end[e][1]:
            return 0
        if not exact:
            return 1
        x, y = e - 1, e
        a, b = i - 1, i
        steps = 0
        while end[E[a]][1] == end[E[b]][1]:
            x = end[E[a]][0] + x - E[a]
            y = end[E[b]][0] + y - E[b]
            a, b = bisect_right(E, x) - 1, bisect_right(E, y) - 1
            steps += 1
            assert steps < n
        stats["psi"] += 2 * steps
        return steps

    sides = [], []
    for h, (c, e, _) in cert.items():
        if not h:
            continue
        a, j = owner[h - 1]
        dest, src = q[h], (q[a] + j) % n
        extent = c - 1 + residual(e)
        k = 0
        while k < c:
            x, y = (dest + k) % n, (src + k) % n
            length = min(c - k, n - x, n - y)
            for side, p, t in ((sides[0], x, y), (sides[1], y, x)):
                side.append((p, p + length, t - p, p + extent - k))
            k += length
    for side in sides:
        side.sort()
        assert sum(b - a for a, b, _, _ in side) == n - 1
        assert all(a[1] <= b[0] for a, b in zip(side, side[1:]))
    return sides


def greedy(sides, n, L):
    assert L > 0
    i = [0, 0]
    p = 0
    first = []
    while p < n:
        best = 0
        skip = n
        for d, side in enumerate(sides):
            while i[d] < len(side) and side[i[d]][1] <= p:
                i[d] += 1
            if i[d] == len(side):
                continue
            l, r, delta, H = side[i[d]]
            if p < l:
                skip = min(skip, l)
                continue
            skip = min(skip, r)
            if delta < 0 and min(n, H) - p > best:
                best, shift = min(n, H) - p, delta
        if best >= L:
            first.append((p, p + best, shift))
            p += best
        else:
            assert skip > p
            p = skip
    return first


def donors(side, written):
    """Pull back written intervals. Chart images are pairwise disjoint."""
    image = sorted((a + d, min(b, H) + d, d) for a, b, d, H in side if a < H)
    j = 0
    out = []
    for a, b, d in image:
        while j < len(written) and written[j][1] <= a:
            j += 1
        while j < len(written) and written[j][0] < b:
            l, r = written[j]
            out.append((max(a, l) - d, min(b, r) - d, d))
            if r >= b:
                break
            j += 1
    return sorted(out)


def plan(sides, n, L):
    first = greedy(sides, n, L)
    written = union((a, b) for a, b, d in first)
    reads = [(a + d, min(b + d, a)) for a, b, d in first]
    busy = union(written + reads)
    second = []
    for side in sides:  # prefer the rank predecessor
        take = subtract(donors(side, written), busy)
        second.extend(take)
        busy = union(busy + [(l, r) for l, r, d in take])
    second.sort()
    filled = union(written + [(l, r) for l, r, d in second])
    return first, second, subtract([(0, n)], filled)


def jobs(paths, cert, q, n):
    queue = []
    for h, (start, stop, e) in paths.items():
        a = q[h]
        length = cert[h][0]
        queue.append((a, min(a + length, n), h, 0))
        if a + length > n:
            queue.append((0, a + length - n, h, n - a))
    return sorted(queue)


def emit(words, paths, cert, end, q, n, waves):
    first, second, seeds = waves
    out = [None] * n
    count = Counter()
    cache = {}
    opened = set()
    factor_ids = set()
    E = list(end)

    def short(i):
        op, a, b = words.ops[i]
        if op == "literal":
            return [a]
        if i not in cache:
            assert op != "tag" and words.length[i] <= 15
            cache[i] = short(a) * b if op == "power" else short(a) + short(b)
            count["payload_bytes"] += words.length[i]
            count["short_" + op] += 1
        return cache[i]

    def extract(i, l, r, to):
        # The boolean distinguishes port tags from binary internal words.
        stack = [(i, l, r, True)]
        cursor = to
        while stack:
            v, x, y, tag = stack.pop()
            assert 0 <= x < y <= words.length[v]
            op, a, b = words.ops[v]
            opened.add(v)
            count["visits"] += 1
            if x or y != words.length[v]:
                count["partial"] += 1
            if tag and op in ("literal", "internal"):
                count["factor_slices"] += 1
                factor_ids.add(v)
                tag = False
            if not tag and words.length[v] <= 15:
                out[cursor : cursor + y - x] = short(v)[x:y]
                cursor += y - x
                count["dispatch"] += 1
            elif op == "power":
                w = words.length[a]
                for j in range((y - 1) // w, x // w - 1, -1):
                    stack.append((a, max(0, x - j * w), min(w, y - j * w), tag))
            else:
                assert op == ("tag" if tag else "internal")
                cut = words.length[a]
                if y > cut:
                    stack.append((b, max(0, x - cut), y - cut, tag))
                if x < cut:
                    stack.append((a, x, min(cut, y), tag))
        assert cursor == to + r - l

    j = 0
    for l, r, h, off in jobs(paths, cert, q, n):
        start, stop, e = paths[h]
        c = cert[h][0]
        while j < len(seeds) and seeds[j][1] <= l:
            j += 1
        while j < len(seeds) and seeds[j][0] < r:
            a, b = seeds[j]
            lo, hi = max(l, a) - l + off, min(r, b) - l + off
            pos = l - off
            if lo == 0:
                out[pos] = end[E[bisect_right(E, h) - 1]][1]
                count["head_bytes"] += 1
                lo += 1
            if lo < hi and hi == c:
                hi -= 1
                out[pos + hi] = end[e][1]
                count["terminal_bytes"] += 1
            for root, base in ((start, 0), (stop, words.length[start])):
                x, y = max(lo, base), min(hi, base + words.length[root])
                if x < y:
                    count["slices"] += 1
                    count["core_bytes"] += y - x
                    extract(root, x - base, y - base, pos + x)
            if b >= r:
                break
            j += 1

    for wave in (first, second):
        for a, b, d in wave:
            # Scalar forward copy, including self-overlap in wave 1.
            for x in range(a, b):
                assert out[x] is None and out[x + d] is not None
                out[x] = out[x + d]
    assert None not in out
    count["opened"] = len(opened)
    count["distinct_factors"] = len(factor_ids)
    count["needed_internal"] = sum(words.ops[i][0] == "internal" for i in opened | cache.keys())
    count["seeds"] = sum(b - a for a, b in seeds)
    assert count["seeds"] == count["head_bytes"] + count["terminal_bytes"] + count["core_bytes"]
    return out, count


def solve(records, primary, L=16, exact=False):
    words, paths, cert, owner, end = contract(records, primary)
    q, n = rank(cert, owner, primary)
    stats = Counter()
    sides = charts(cert, owner, q, n, end, exact, stats)
    waves = plan(sides, n, L)
    result, work = emit(words, paths, cert, end, q, n, waves)
    stats.update(work)
    stats.update(words.count)
    return result, waves, stats


if __name__ == "__main__":
    import json
    import sys

    request = json.load(sys.stdin)
    output, (first, second, seeds), stats = solve(
        request["records"], request["primary"], request.get("L", 16), request.get("exact", False)
    )
    print(
        json.dumps(
            dict(encoded=output, first=first, second=second, seeds=seeds, counts=stats),
            indent=2,
            sort_keys=True,
        )
    )
