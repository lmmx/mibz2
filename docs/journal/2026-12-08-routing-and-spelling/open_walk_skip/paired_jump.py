#!/usr/bin/env python3
"""Check paired Open jumps on the small primitive suite. Run with assertions."""

import json
import sys
from collections import Counter, defaultdict
from itertools import chain, cycle, product
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "selective_phi"))
from at1 import bwt, families, oracle_setup  # noqa: E402
from tail_jump import build, retained_walk, returns, tail_walk  # noqa: E402


def retained(geo, primary):
    psi, F, thin, _, _ = geo
    rows = sorted(thin | {primary})
    rank = {x: i for i, x in enumerate(rows)}
    graph = returns(psi, F, rank)
    f = [rank[graph[x][0]] for x in rows]
    return f, [graph[x][1] for x in rows], rank[primary]


def pairs(f, w, anchors):
    """Build both directions using only the forward graph. Charge this scan."""
    m = len(f)
    good = {x for x in range(m - 1) if w[x] == w[x + 1] and f[x + 1] == f[x] + 1}
    cut = set(range(m)) - good
    split = anchors | {a - 1 for a in anchors if a}
    starts = split | {f[x] for x in cut}
    table = defaultdict(list)
    steps = 0
    for s in starts & good:
        x, d, size = s, 0, 0
        while True:
            d += 1
            size += len(w[x])
            x = f[x]
            if x in split or x not in good:
                break
        steps += d
        if d >= 2:
            table[s].append((d, size, x, s + 1))
            table[s + 1].append((d, size, x + 1, s))
    assert steps == len(good)
    return table, cut


def check_mask(f, anchors, cut, table, count):
    """11:56 policy, whose good steps exclude right-hand anchor starts."""
    m = len(f)
    C = cut | {a - 1 for a in anchors if a}
    S = anchors | {f[x] for x in C}
    broad = {s + 1 for s in S if s + 1 < m}
    blocked = C | anchors
    Q = {s + 1 for s in S if s not in C and f[s] not in blocked}
    assert len(broad) == count["probes"] == len(S) - 1
    missing = len(Q) - count["published"] - len(anchors)
    assert 3 * missing <= count["skipped"] + 4 * count["jumps"]
    assert {x for x in table for *_, y in table[x] if y < x} <= Q | anchors


def play(f, w, primary, table, order, expected, prefix=()):
    """One dispatch at a time. Only assertions and the final audit see the oracle."""
    row = {a: a for a in order}
    buf = {a: [] for a in order}
    holes = {a: [] for a in order}
    assert primary in row and len(row) == len(order)
    end, offers, log = {}, {}, []
    counts = Counter(schedules=1)
    for a in chain(prefix, cycle(order)):
        if not row:
            break
        if a not in row:
            continue
        x, dst = row[a], len(buf[a])
        for d, size, land, other in sorted(table.get(x, ()), reverse=True):
            if other not in offers:
                continue
            b, src, h = offers[other]
            if a == b and src + size > dst:
                continue
            # The first subsequent hole in b suffices, even for a retired segment.
            if h < len(holes[b]) and holes[b][h] < src + size:
                counts["stale"] += 1
                continue
            assert None not in buf[b][src : src + size]
            counts["early"] += len(buf[b]) < src + size
            counts["cross"] += a != b
            counts["skipped"] += d
            counts["jumps"] += 1
            log.append((a, dst, b, src, size))
            holes[a].append(dst)
            buf[a].extend([None] * size)
            # Audit both paths, including the last edge and first unconsumed row.
            u, v, length = x, other, 0
            for i in range(d):
                assert not i or (u not in buf and v not in buf)
                assert v - u == other - x and w[u] == w[v]
                length += len(w[u])
                u, v = f[u], f[v]
            assert length == size and u == land and v == land + other - x
            row[a] = land
            break
        else:
            if x in table:
                offers[x] = a, dst, len(holes[a])
            buf[a].extend(w[x])
            counts["ordinary"] += 1
            row[a] = f[x]
        if row[a] in buf:
            end[a] = row.pop(a)
    assert counts["ordinary"] + counts["skipped"] == len(f)
    base, out, a = {}, [], primary
    for _ in order:
        assert a not in base
        base[a] = len(out)
        out.extend(buf[a])
        a = end[a]
    assert a == primary and len(out) == len(expected)
    jobs = [(base[a] + p, base[b] + q, k) for a, p, b, q, k in log]
    for p, q, k in jobs:
        assert max(p, q) + k <= len(out) and abs(p - q) >= k
        assert expected[p : p + k] == expected[q : q + k]
        counts["later_text"] += q > p
        counts["dependent"] += None in out[q : q + k]
    for p, q, k in reversed(jobs):
        assert out[p : p + k] == [None] * k and None not in out[q : q + k]
        out[p : p + k] = out[q : q + k]
    assert out == expected
    return counts, jobs


def witnesses():
    def run(L, order, prefix):
        col = list(map(int, L))
        f, w, p = retained(build(col, order[0], 16), order[0])
        table, _ = pairs(f, w, set(order))
        sa = oracle_setup(col)[0]
        text = [w[x][0] for x in sorted(sa, key=lambda x: (sa[x] - sa[p]) % len(f))]
        return play(f, w, p, table, order, text, prefix)

    # Start 2 and 4, jump at 3, advance 7, jump at 5 before walking 0.
    c, jobs = run("111001100", [3, 2, 4], [2, 4, 3, 2, 2])
    assert jobs == [(0, 3, 3), (5, 7, 2)]
    assert c["later_text"] == c["early"] == 2 and c["dependent"] == 1
    # Without invalidation, (1,4,3) would read the destination of (5,0,2)
    # and supply its last byte. Both copies would wait for each other.
    c, jobs = run("101111000", [1, 5], [1, 5, 5, 1])
    assert c["stale"] == 1 and jobs == [(5, 0, 2)]
    # The same starts, words and first transitions do not fix the landing.
    lands = []
    for L in ("122011", "221011"):
        col = list(map(int, L))
        assert oracle_setup(col)
        f, w, p = retained(build(col, 2, 16), 2)
        table, cut = pairs(f, w, {2, 3})
        assert w == [[0], [1], [1], [1], [2], [2]] and f[2:4] == [4, 5]
        assert cut == {0, 1, 3, 5}
        lands.append(table[3][0][2])
    assert lands == [2, 1]

    text = list("abcabcxabcabcy")
    L, p = bwt(text)
    geo = build(L, p, 16)
    for walk in (tail_walk, retained_walk):
        out, c = walk(geo, p, {p})
        assert out == text and c["core"] == 6 and c["jumps"] == 1

    # The skipped path reaches line 1 (rank 17) before its donor visits rank 16.
    text = list(range(32)) * 2 + [32]
    L, p = bwt(text)
    f, w, mark = retained(build(L, p, 16), p)
    table, _ = pairs(f, w, {0, 1})
    c, jobs = play(f, w, mark, table, [0, 1], text)
    assert c["early"] == 1 and jobs == [(32, 0, 31)]


def check(col, primaries, total):
    data = oracle_setup(col)
    if not data:
        return
    sa = data[0]
    for limit in (1, 4, 16):
        geo = build(col, 0, limit)
        for primary in primaries:
            f, w, p = retained(geo, primary)
            m = len(f)
            anchors = {p, m // 3, 2 * m // 3}
            table, cut = pairs(f, w, anchors)
            expected = [None] * len(col)
            for x, t in sa.items():
                expected[(t - sa[primary]) % len(col)] = geo[1][x]
            rows = sorted(geo[2] | {primary})
            ref, counts = retained_walk(geo, primary, {rows[a] for a in anchors})
            assert ref == expected
            check_mask(f, anchors, cut, table, counts)
            total["mask_checks"] += 1
            for reverse in (False, True):
                c, _ = play(f, w, p, table, sorted(anchors, reverse=reverse), expected)
                total.update(c)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions must be enabled")
    witnesses()
    total = Counter()
    for sigma, bound in ((2, 14), (3, 9)):
        for n in range(1, bound + 1):
            for col in product(range(sigma), repeat=n):
                check(col, range(n), total)
    for _, col, primary in families():
        check(col, [primary], total)
    print(json.dumps(total, indent=2, sort_keys=True))
