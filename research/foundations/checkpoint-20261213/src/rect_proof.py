"""Standalone bit-parallel proof of mixed rank on the rectangular subfamily.

Ordinary Python only. No solver, numpy, or prior ranks. Supply the true answer
file and the expanded-length table, positions and two mask alphabets.
"""

from pathlib import Path
from binascii import crc32
from itertools import accumulate
from collections import Counter
from weave import instances, book
from weave_basis import controls
from weave_spacing import entries
import json, sys

rev = bytes(int(f"{i:08b}"[::-1], 2) for i in range(256))


def checksum(word):
    return int.from_bytes(
        crc32(word.translate(rev)).to_bytes(4, "little").translate(rev), "big"
    )


def compact(a, s, order):
    t = [0]
    x = 0
    for i, j in zip(order, order[1:]):
        x += a.w[i]
        if a.pos[i] + a.w[i] != a.pos[j]:
            t.append(x)
    return t + [len(s)]


def side(a, w, sites):
    # Remove untouched edges. Connect head j to the next entry port.
    edge = {
        x: 1 + 2 * i + r
        for i, k in enumerate(sites)
        for r, x in enumerate([2 * k + 1, 2 * k + 2])
    }
    edge[0] = 0
    at = sorted((a.pos[x], y) for x, y in edge.items())
    go = {y: t for (_, y), (_, t) in zip(at, at[1:] + at[:1])}
    part = {y: w[p:q] for (p, y), (q, _) in zip(at, at[1:] + [(len(w), None)])}
    assert len(edge) == 193 and sum(map(len, part.values())) == len(w)

    def walk(z, marker):
        assert 0 <= z < (1 << 96)
        r = []
        for i in range(193):
            if not r:
                x = 0
            else:
                x = go[x]
                assert x
                if z >> ((x - 1) // 2) & 1:
                    x = 1 + ((x - 1) ^ 1)
            r.append(x)
        assert not go[x] and len(set(r)) == 193
        k = next(j for j in range(193) if j == 192 or at[j + 1][0] > marker)
        t = marker - at[k][0] + sum(len(part[h]) for h in r[: r.index(at[k][1])])
        return b"".join(part[x] for x in r), t

    return walk


def insert(table, y):
    while y:
        low = (y & -y).bit_length() - 1
        x = table.get(low)
        if x is None:
            table[low] = y
            return True
        y ^= x
    return False


def leaders(proj, shifts):
    # Each source v is a nonzero leading-byte vector. Compute where
    # this vector can be offered to a separate echelon basis at each
    # answer byte. All positions in one Python integer, no bit hashing.
    m = 0
    for t in shifts:
        m |= 1 << t
    m ^= 1 << (m.bit_length() - 1)
    lines = {}
    for i, x in proj.items():
        r = i // 8
        v = (x >> (8 * r)) & 255
        lines[v] = lines.get(v, 0) | (m << r)
    a = [[0] * 8 for i in range(8)]
    for v, h in lines.items():
        b = [h if v >> i & 1 else 0 for i in range(8)]
        for i in range(8):
            new = b[i] & ~a[i][i]
            for j in range(i, 8):
                a[i][j] |= b[j] & new
                if j > i:
                    b[j] ^= a[i][j] & b[i]
            assert not (b[i] & ~a[i][i])
    size = [a[i][i].bit_count() for i in range(8)]
    print("ranks by low bit", *size, "total", sum(size))
    return sum(size)


def run(root, truth, offset, width, saved=None):
    root = Path(root)
    d = json.load(open(root / "rect270.json"))
    k = d["id"]
    L, R = d["L"], d["R"]
    data = controls(root / "rect270.masks")
    p, q = next((p, q) for i, p, q in entries(root / "weave_span.tsv") if i == k)
    alpha, beta = d["inside"], d["outside"]
    assert len(set(alpha)) == len(set(beta)) == 96 and not set(alpha) & set(beta)
    a = next(a for a in instances(0, root) if a.k == k)
    assert min(p[i] for i in alpha) - max(q[i] for i in beta) == d["bits_gap"] > 131072
    assert all(L < a.pos[x] < R for i in alpha for x in [a.head[i], a.tail[i]])
    assert all(
        a.pos[x] < L or a.pos[x] > R for i in beta for x in [a.head[i], a.tail[i]]
    )
    with open(truth, "rb") as f:
        f.seek(offset)
        w = f.read(a.size)
    assert checksum(w) == d["crc"] and checksum(w[L:R]) == d["inner_crc"]
    for rr in data.values():
        assert len(set(rr)) == len(rr) == 8192 and min(rr) > 0
    one = side(a, w, alpha)
    two = side(a, w, beta)
    H = {}
    ref = int.from_bytes(w[L : L + width], "little")
    for h in data[0]:
        y, t = one(h, L)
        assert t == L and y[:L] == w[:L] and y[R:] == w[R:] and y != w
        assert checksum(y[L:R]) == d["inner_crc"]
        insert(H, ref ^ int.from_bytes(y[L : L + width], "little"))
    assert 0 < width <= R - L
    print("prefix", width, "rank", len(H), flush=True)
    if saved:
        with open(saved, "w") as f:
            for i, v in sorted(H.items()):
                r = i // 8
                z = (v >> (8 * r)).to_bytes(width - r, "little")[:128]
                print(i, z.hex(), file=f)
    S = {L}
    for h in data[1]:
        y, t = two(h, L)
        assert y[t : t + R - L] == w[L:R] and y != w and checksum(y) == d["crc"]
        S.add(t)
    print("offsets", len(S), min(S), max(S))
    leaders(H, S)


if __name__ == "__main__":
    run(
        sys.argv[1],
        sys.argv[2],
        int(sys.argv[3]),
        int(sys.argv[4]),
        sys.argv[5] if len(sys.argv) > 5 else None,
    )
