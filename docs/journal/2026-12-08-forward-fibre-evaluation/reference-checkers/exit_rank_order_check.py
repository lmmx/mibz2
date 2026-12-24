"""Sort-free exit ordering for first-target clock fibres.
Reference semantics and operation counts, not a physical benchmark.
Requires chunked_birth_spelling.py and first_target_spelling_events.py.
"""

from itertools import product
from random import Random
import json
from chunked_birth_spelling import acquire, spell
from first_target_spelling_events import cyclic_bwt, acquire as event_acquire, spell as event_spell


def rank_order(L, lo, hi, p, exits):
    # Dense first-target coordinate q = number of base-row LF targets < y.
    # In each letter bucket the targets form a consecutive interval. The
    # dense origin is affine in y, with a different bias per letter bucket.
    intervals = {}
    for i in range(lo, hi):
        c, y = L[i], p[i]
        if c not in intervals:
            intervals[c] = [y, y + 1]
        else:
            assert intervals[c][1] == y
            intervals[c][1] += 1
    # For the reference, identify the source letter by original F bucket.
    # In the real wavefront a letter or dense origin can travel with pieces;
    # alternatively binary-search the initial interval directory at exit.
    from bisect import bisect_right

    starts, stops, biases = [], [], []
    m = 0
    for c in sorted(intervals):
        a, b = intervals[c]
        starts.append(a)
        stops.append(b)
        biases.append(m - a)
        m += b - a
    assert m == hi - lo
    bits = [0] * ((m + 63) // 64)
    coords = []
    for g in exits:
        o, w = g[:2]
        j = bisect_right(starts, o) - 1
        assert j >= 0 and o + w <= stops[j]
        q = o + biases[j]
        z, k = divmod(q, 64)
        assert not (bits[z] >> k) & 1
        bits[z] |= 1 << k
        coords.append(q)
    ranks = [0]
    for word in bits:
        ranks.append(ranks[-1] + word.bit_count())
    assert ranks[-1] == len(exits)
    ordered = [None] * len(exits)
    for q, g in zip(coords, exits):
        z, k = divmod(q, 64)
        r = ranks[z] + (bits[z] & ((1 << k) - 1)).bit_count()
        assert ordered[r] is None
        ordered[r] = g
    # Every dense interval is covered once, with no hole or overlap.
    end = 0
    for g in ordered:
        o, w = g[:2]
        j = bisect_right(starts, o) - 1
        q = o + biases[j]
        assert q == end
        end += w
    assert end == m
    return ordered, len(bits), len(starts)


def check(L, lo, hi):
    p, g, arena, W, sub = acquire(L, lo, hi, 8)
    ordered, bitmap_words, letters = rank_order(L, lo, hi, p, g)
    assert ordered == sorted(g)
    # Existing spell sorts its input as a reference; verify a genuinely
    # sort-free sequential spelling loop over the rank-ordered records.
    hist = []
    seen = set()
    out = []
    for o, w, x, h, (birth, link, nfull, tail, count) in ordered:
        assert birth <= len(hist) and birth + nfull * 8 + count == h
        del hist[birth:]
        hist.extend([0] * (h - birth))
        pos = h - count
        for i in range(count):
            hist[pos + i] = (tail >> (8 * i)) & 255
        for _ in range(nfull):
            assert link not in seen and 0 <= link < len(arena)
            seen.add(link)
            prev, bits = arena[link]
            pos -= 8
            for i in range(8):
                hist[pos + i] = (bits >> (8 * i)) & 255
            link = prev
        assert pos == birth and link == -1
        out.append((o, w, x, tuple(reversed(hist))))
    assert len(seen) == len(arena)
    _, events, exits, _, _ = event_acquire(L, lo, hi)
    assert out == event_spell(events, exits)
    return dict(
        base=hi - lo,
        groups=len(g),
        bitmap_words=bitmap_words,
        initial_intervals=letters,
        bitmap_bytes=8 * bitmap_words,
        rank_directory_bytes=4 * (bitmap_words + 1),
        dense_origin_bytes=4 * len(g),
    )


def main():
    count = 0
    for k, top in ((2, 8), (3, 5)):
        for n in range(1, top + 1):
            for L in product(range(k), repeat=n):
                for lo in range(n):
                    for hi in range(lo + 1, n + 1):
                        check(L, lo, hi)
                        count += 1
    rng = Random(20261208)
    for _ in range(2000):
        n = rng.randint(2, 300)
        k = rng.randint(2, 10)
        L = tuple(rng.randrange(k) for _ in range(n))
        lo = rng.randrange(n)
        hi = rng.randint(lo + 1, n)
        check(L, lo, hi)
    print("exhaustive", count, "random", 2000, "failures 0")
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
    print("synthetic n", len(L), check(tuple(map(ord, L)), lo, hi))


if __name__ == "__main__":
    main()
