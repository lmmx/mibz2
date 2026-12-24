"""Exact reference: inline birth-depth tails with append-only full chunks.
Uses first_target_spelling_events.py for LF and independent event oracle.
Logical operation counts only, not physical timing or Rust layout.
"""

from itertools import product
from random import Random
from collections import Counter
import json
from first_target_spelling_events import (
    lf,
    cyclic_bwt,
    acquire as event_acquire,
    spell as event_spell,
)


def acquire(L, lo, hi, K):
    assert 1 <= K <= 32
    p = lf(L)
    n = len(L)
    ends = [0] * n
    a = 0
    while a < n:
        b = a + 1
        while b < n and L[b] == L[a]:
            b += 1
        ends[a:b] = [b] * (b - a)
        a = b
    initial = {}
    for i in range(lo, hi):
        c = L[i]
        y = p[i]
        if c not in initial:
            initial[c] = [y, y + 1]
        else:
            assert initial[c][1] == y
            initial[c][1] += 1
    arena = []
    floor = []
    exits = []
    sub = 0
    letters = 0

    # Owner: birth depth, last full-chunk index, number of full chunks,
    # little-endian packed tail, number of inline bytes.
    def empty(depth):
        return (depth, -1, 0, 0, 0)

    def append(owner, c):
        nonlocal letters
        birth, link, nfull, tail, count = owner
        if count == K:
            arena.append((link, tail))
            link = len(arena) - 1
            nfull += 1
            tail = 0
            count = 0
        letters += 1
        return (birth, link, nfull, tail | (c << (8 * count)), count + 1)

    def cut(x, w, o, d, owner, dst):
        first = True
        while w:
            t = min(w, lo - x if x < lo else hi - x if x < hi else w)
            u = owner if first else empty(d)
            if lo <= x < hi:
                exits.append((o, t, x, d, u))
            else:
                dst.append((x, t, o, u))
            first = False
            x += t
            o += t
            w -= t

    for c, (a, b) in sorted(initial.items()):
        cut(a, b - a, a, 1, append(empty(0), c), floor)
    d = 1
    while floor:
        d += 1
        buckets = {}
        for x, w, o, owner in floor:
            first = True
            while w:
                t = min(w, ends[x] - x)
                c = L[x]
                u = owner if first else empty(d - 1)
                assert u[0] + K * u[2] + u[4] == d - 1
                cut(p[x], t, o, d, append(u, c), buckets.setdefault(c, []))
                sub += 1
                first = False
                x += t
                o += t
                w -= t
        floor = [v for c in sorted(buckets) for v in buckets[c]]
        assert all(x + w <= y for (x, w, _, _), (y, _, _, _) in zip(floor, floor[1:]))
    assert letters == sub + len(initial)
    assert sum(K * u[2] + u[4] for *_, u in exits) == letters
    assert sum(u[2] for *_, u in exits) == len(arena)
    assert len(arena) <= letters // K
    return p, exits, arena, letters, sub


def spell(exits, arena, K):
    history = []
    out = []
    seen = set()
    for o, w, x, h, (birth, link, nfull, tail, count) in sorted(exits):
        assert birth <= len(history) and birth + nfull * K + count == h
        # Fill only the changed suffix, in reverse depth order. A link is
        # followed once per full chunk, never once per letter. The retained
        # prefix stays in the same history scratch.
        del history[birth:]
        history.extend([0] * (h - birth))
        pos = h - count
        for i in range(count):
            history[pos + i] = (tail >> (8 * i)) & 255
        for _ in range(nfull):
            assert link not in seen and 0 <= link < len(arena)
            seen.add(link)
            prev, bits = arena[link]
            pos -= K
            for i in range(K):
                history[pos + i] = (bits >> (8 * i)) & 255
            link = prev
        assert pos == birth and link == -1
        out.append((o, w, x, tuple(reversed(history))))
    assert len(seen) == len(arena)
    return out


def check(L, lo, hi, K, ref=None):
    p, g, a, W, sub = acquire(L, lo, hi, K)
    out = spell(g, a, K)
    if ref is None:
        _, ev, exits, s, _ = event_acquire(L, lo, hi)
        ref = event_spell(ev, exits)
        assert W == len(ev) and s == sub
    assert out == ref
    # Separate scalar LF walk for the reference semantics.
    got = {}
    for o, w, x, word in out:
        for i in range(w):
            got[o + i] = (x + i, word)
    for b in range(lo, hi):
        x = b
        word = []
        while True:
            word.append(L[x])
            x = p[x]
            if lo <= x < hi:
                break
        assert got[p[b]] == (x, tuple(reversed(word)))
    tails = [u[2] * K + u[4] for *_, u in g]
    assert len(a) == sum(max(0, (t - 1) // K) for t in tails)
    return dict(
        K=K,
        letters=W,
        groups=len(g),
        chunks=len(a),
        groups_overflow=sum(t > K for t in tails),
        full_chunk_bytes=K * len(a),
        inline_bytes=sum(u[4] for *_, u in g),
        max_chunks=max(u[2] for *_, u in g),
        word_bytes=sum(h for _, _, _, h, _ in g),
    )


def main():
    cases = 0
    for k, top in [(2, 8), (3, 5)]:
        for n in range(1, top + 1):
            for L in product(range(k), repeat=n):
                for lo in range(n):
                    for hi in range(lo + 1, n + 1):
                        check(L, lo, hi, 8)
                        cases += 1
    rng = Random(20261208)
    for _ in range(2000):
        n = rng.randint(2, 300)
        L = tuple(rng.randrange(rng.randint(2, 10)) for _ in range(n))
        lo = rng.randrange(n)
        hi = rng.randint(lo + 1, n)
        for K in (4, 8, 16):
            check(L, lo, hi, K)
    print(
        "exhaustive cases", cases, "random columns", 2000, "random comparisons", 6000, "failures 0"
    )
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
    L = tuple(map(ord, L))
    print("synthetic bytes", len(L), "base", hi - lo)
    for K in (4, 8, 16, 32):
        print(check(L, lo, hi, K))


if __name__ == "__main__":
    main()
