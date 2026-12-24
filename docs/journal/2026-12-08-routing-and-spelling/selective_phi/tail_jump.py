#!/usr/bin/env python3
"""Online source-tail certificates for forward, encoded first-return walks.

Scalar first-return *oracle*, no claims on the cost of refining Open. The
consumers see no inverse SA, chain length, or destination supplied by a
reference walk. Check-only assertions inspect the oracle independently.
"""

from collections import Counter
from itertools import product
import json
from at1 import families, oracle_setup
from selective_phi import runs, charts


def build(col, rho, limit):
    n, strips = charts(runs(col))
    psi = [0] * n
    thin = set()
    heads = set()
    follow = {}
    for i, (e, h, w, c) in enumerate(strips):
        heads.add(h)
        if w <= limit:
            thin.update(range(h, h + w))
        psi[e : e + w] = range(h, h + w)
        _, nxt, _, letter = strips[(i + 1) % len(strips)]
        follow[h + w - 1] = (nxt, letter)
    return psi, sorted(col), thin, heads, follow


def returns(psi, F, keep):
    edges = {}
    for row in keep:
        i = row
        w = []
        while True:
            w.append(F[i])
            i = psi[i]
            if i in keep:
                break
        edges[row] = i, w
    return edges


def audit_tail(psi, F, heads, follow, cert):
    # All source intervals, including those crossing the primary seam.
    for b in heads - {0}:
        i, j, k = b - 1, b, 0
        while True:
            assert j == i + 1
            u, v = psi[i], psi[j]
            k += 1
            if u in follow:
                assert follow[u] == (v, F[j])
                assert cert[b] == (k, j, v)
                break
            assert v not in heads and F[i] == F[j]
            i, j = u, v


def tail_walk(geo, rho, anchors, threshold=1):
    psi, F, thin, heads, follow = geo
    n = len(F)
    base = thin | {rho}
    # Extra marker for a shifted anchor, even when the anchor is in a thick run.
    keep = base | heads | set(follow) | {a - 1 for a in anchors if a}
    graph = returns(psi, F, keep)
    count = Counter(base=len(base), extra=len(keep) - len(base))
    table = {}
    row, opening = rho, None
    out = []
    while len(out) < n:
        pos = len(out)
        if row in anchors:
            table.clear()
            opening = None
        if row in follow:
            if opening is not None:
                s, p, visits, blocked = opening
                c = pos - p
                if not blocked and c - 1 >= threshold and visits > 0:
                    table[s + 1] = (p, c, *follow[row], visits)
                    count["published"] += 1
            opening = (row, pos, 0, False) if row + 1 < n else None
        elif opening is not None:
            s, p, visits, blocked = opening
            opening = s, p, visits + (row in thin), blocked or row + 1 in anchors
        if row in heads:
            count["probes"] += 1
        if row in table:
            p, c, land, last, predicted = table.pop(row)
            assert p + c <= pos and c + pos <= n
            out.extend(out[p : p + c - 1])
            out.append(last)
            count["jumps"] += 1
            count["core"] += c - 1
            count["predicted"] += predicted
            # Independent audit only. The jumping consumer does no such traversal.
            x = row
            interior = 0
            for j in range(c):
                assert out[pos + j] == F[x]
                if j:
                    assert x not in anchors and x not in heads
                    interior += x in base
                    count["extra_inside"] += x in keep - base
                x = psi[x]
            assert x == land and interior == predicted
            row = land
            opening = None  # cannot certify an interval across a skipped tail
        else:
            row, w = graph[row]
            count["visits"] += 1
            out.extend(w)
    assert len(out) == n and row == rho
    assert (
        count["base"] - count["visits"] - count["jumps"]
        == count["predicted"] + count["extra_inside"] - count["extra"]
    )
    assert 2 * count["predicted"] <= count["base"]
    return out, count


def retained_walk(geo, rho, anchors, threshold=1):
    # Work entirely in retained rank. A maximal strip has identical
    # forward word and consecutive destinations. Here equality of the
    # spelled word is an oracle proxy for equality of dictionary codes.
    psi, F, thin, _, _ = geo
    keep = thin | {rho}
    graph = returns(psi, F, keep)
    rows = sorted(keep)
    rr = {h: i for i, h in enumerate(rows)}
    graph = [(rr[graph[h][0]], graph[h][1]) for h in rows]
    m = len(graph)
    barriers = {rr[h] for h in anchors}
    cut = {
        i
        for i, (j, w) in enumerate(graph)
        if i + 1 == m or i + 1 in barriers or graph[i + 1] != (j + 1, w)
    }
    # Every full new source interval begins just after a cut.
    probe = {graph[i][0] + 1 for i in cut if graph[i][0] + 1 < m}
    probe.update(i + 1 for i in barriers if i + 1 < m)
    table = {}
    x = rr[rho]
    run = None
    out = []
    n = len(F)
    count = Counter(base=m, cuts=len(cut))
    while len(out) < n:
        if x in barriers:
            table.clear()
            run = (x, len(out), 0)
        if x in cut and run is not None:
            s, p, d = run
            if d > 1 and len(out) - p >= threshold:
                table[s + 1] = p, len(out) - p, x + 1, d
                count["published"] += 1
            run = None
        count["probes"] += x in probe
        if x in table:
            p, size, land, d = table.pop(x)
            assert x in probe and p + size <= len(out) and len(out) + size <= n
            out.extend(out[p : p + size])
            count["jumps"] += 1
            count["core"] += size
            count["skipped"] += d
            # Audit only, not part of the landing mechanism.
            u = x
            word = []
            for j in range(d):
                if j:
                    assert u not in barriers
                u, w = graph[u]
                word.extend(w)
            assert u == land and word == out[-size:]
            x = land
            run = None
        else:
            y, w = graph[x]
            out.extend(w)
            count["visits"] += 1
            if x in cut:
                run = (y, len(out), 0)
            elif run is not None:
                run = run[0], run[1], run[2] + 1
            x = y
    assert len(out) == n and x == rr[rho]
    assert count["base"] == count["visits"] + count["skipped"]
    assert count["skipped"] <= count["visits"]
    return out, count


def test(col, primaries, limits, threshold, tally):
    data = oracle_setup(col)
    if not data:
        return
    sa, _, cert = data
    n = len(col)
    geo = build(col, 0, 0)
    audit_tail(geo[0], geo[1], geo[3], geo[4], cert)
    tally["columns"] += 1
    for limit in limits:
        geo = build(col, 0, limit)
        for p in primaries:
            expect = [None] * n
            for x, i in sa.items():
                expect[(i - sa[p]) % n] = geo[1][x]
            rows = sorted(geo[2] | {p})
            anchors = {p, rows[len(rows) // 3], rows[2 * len(rows) // 3]}
            for kind, a in [("ordered", {p}), ("local", anchors)]:
                for name, walk in [("tail", tail_walk), ("retained", retained_walk)]:
                    result, count = walk(geo, p, a, threshold)
                    assert result == expect, (col, p, limit, kind, name)
                    tally["walks"] += 1
                    tally[name + "_" + kind + "_jumps"] += count["jumps"]


if __name__ == "__main__":
    result = {}
    for sigma, limit in ((2, 14), (3, 9)):
        tally = Counter()
        for n in range(1, limit + 1):
            for col in product(range(sigma), repeat=n):
                test(col, range(n), [0, 1, 2, 4, 16], 1, tally)
        result[str(sigma)] = tally
    tally = Counter()
    for name, col, rho in families():
        test(col, [rho], [1, 4, 16], 2, tally)
    result["families"] = tally
    for k in [4, 8, 16, 64, 128, 255]:
        col = [k, k - 1] + [i for i in range(k - 1) for _ in range(2)] + [k - 1]
        text = list(range(k)) * 2 + [k]
        geo = build(col, 0, 16)
        for name, walk in [("tail", tail_walk), ("retained", retained_walk)]:
            data, cost = walk(geo, 0, {0})
            assert data == text and cost["core"] == k - 1 and cost["jumps"] == 1
            assert cost["visits"] == k + (1 if name == "tail" else 2)
    result["double_prefix"] = 6
    print(json.dumps(result, indent=2, sort_keys=True))
