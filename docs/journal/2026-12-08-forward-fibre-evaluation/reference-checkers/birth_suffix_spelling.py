"""Reference: first-target wavefront with birth-depth suffixes.
Run beside first_target_spelling_events.py. No physical timing claims.
"""

from itertools import product
from random import Random
from collections import Counter
import json
from first_target_spelling_events import lf, cyclic_bwt, acquire as event_acquire


def acquire(L, lo, hi):
    P = lf(L)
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
        y = P[i]
        if c not in initial:
            initial[c] = [y, y + 1]
        else:
            assert initial[c][1] == y
            initial[c][1] += 1
    exits = []
    floor = []
    sub = 0
    appends = 0

    # Owner is (birth depth, list of letters since birth).
    # The leftmost child takes ownership; later children start empty.
    def cut(x, w, o, d, owner, dst):
        first = True
        while w:
            t = min(w, lo - x if x < lo else hi - x if x < hi else w)
            assert t > 0
            u = owner if first else (d, [])
            if lo <= x < hi:
                exits.append((o, t, x, d, u))
            else:
                dst.append((x, t, o, u))
            first = False
            x += t
            o += t
            w -= t

    for c, (a, b) in sorted(initial.items()):
        cut(a, b - a, a, 1, (0, [c]), floor)
        appends += 1
    d = 1
    while floor:
        d += 1
        buckets = {}
        for x, w, o, owner in floor:
            first = True
            while w:
                t = min(w, ends[x] - x)
                c = L[x]
                u = owner if first else (d - 1, [])
                assert u[0] + len(u[1]) == d - 1
                u[1].append(c)
                appends += 1
                sub += 1
                cut(P[x], t, o, d, u, buckets.setdefault(c, []))
                first = False
                x += t
                o += t
                w -= t
        floor = [p for c in sorted(buckets) for p in buckets[c]]
        assert all(x + w <= y for (x, w, _, _), (y, _, _, _) in zip(floor, floor[1:]))
    assert appends == sub + len(initial) == sum(len(u[1]) for *_, u in exits)
    return P, exits, appends, sub


def spell(exits):
    history = []
    out = []
    for o, w, x, h, (birth, tail) in sorted(exits, key=lambda e: e[0]):
        assert birth <= len(history)
        assert birth + len(tail) == h
        history[birth:] = tail
        out.append((o, w, x, tuple(reversed(history))))
    return out


def check(L, lo, hi):
    P, g, appends, sub = acquire(L, lo, hi)
    out = spell(g)
    got = {}
    ref = {}
    for b in range(lo, hi):
        x = b
        word = []
        while True:
            word.append(L[x])
            x = P[x]
            if lo <= x < hi:
                break
        ref[P[b]] = (x, tuple(reversed(word)))
    for o, w, x, word in out:
        for i in range(w):
            assert o + i not in got
            got[o + i] = (x + i, word)
    assert got == ref
    _, events, old, oldsub, _ = event_acquire(L, lo, hi)
    assert appends == len(events) and sub == oldsub
    assert [(o, w, x, h) for o, w, x, h, _ in sorted(g)] == sorted(old)
    tails = [len(u[1]) for *_, u in g]
    # Statistics refer to logical payloads, not Python object size.
    return dict(
        events=appends,
        groups=len(g),
        word_bytes=sum(h for _, _, _, h, _ in g),
        tail_bytes=sum(tails),
        max_tail=max(tails),
        empty_tails=tails.count(0),
        tails_le4=sum(t <= 4 for t in tails),
        tails_le8=sum(t <= 8 for t in tails),
        tails_le16=sum(t <= 16 for t in tails),
        overflow_bytes_8=sum(max(0, t - 8) for t in tails),
    )


def main():
    cases = 0
    for k, top in [(2, 9), (3, 6)]:
        for n in range(1, top + 1):
            for L in product(range(k), repeat=n):
                for lo in range(n):
                    for hi in range(lo + 1, n + 1):
                        check(L, lo, hi)
                        cases += 1
    rng = Random(20261208)
    for _ in range(2000):
        n = rng.randint(2, 300)
        L = tuple(rng.randrange(rng.randint(2, 10)) for _ in range(n))
        lo = rng.randrange(n)
        hi = rng.randint(lo + 1, n)
        check(L, lo, hi)
    print("exhaustive cases", cases, "random cases", 2000, "mismatches 0")
    rng = Random(42)
    text = json.dumps(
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
    L = cyclic_bwt(text)
    lo = sum(c < '"' for c in L)
    hi = sum(c < "2" for c in L)
    print("synthetic n", len(L), "base", hi - lo, check(L, lo, hi))


if __name__ == "__main__":
    main()
