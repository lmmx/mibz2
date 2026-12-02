#!/usr/bin/env python3
"""Exact point first-hit queries by arithmetic homogeneous-band excursions.

Standard library only. Dense permutations occur in the differential oracle,
never in BandMap, first_hit, or their validation.
"""

from bisect import bisect_left, bisect_right
from dataclasses import dataclass
from itertools import permutations
import json
import random


def integer(x):
    return type(x) is int


@dataclass(frozen=True)
class Band:
    lo: int
    hi: int
    delta: int
    word: bytes
    weight: int = 1


class BandMap:
    def __init__(self, n, bands):
        if not integer(n) or n < 1:
            raise ValueError("positive integer domain required")
        self.n = n
        self.bands = tuple(bands)
        cursor = 0
        images = []
        for b in self.bands:
            if not isinstance(b, Band) or not all(
                integer(x) for x in (b.lo, b.hi, b.delta, b.weight)
            ):
                raise ValueError("integer band fields required")
            if b.lo != cursor or not b.lo < b.hi <= n:
                raise ValueError("ordered source partition required")
            if type(b.word) is not bytes or b.weight <= 0:
                raise ValueError("byte word and positive original-step weight required")
            images.append((b.lo + b.delta, b.hi + b.delta))
            cursor = b.hi
        if cursor != n:
            raise ValueError("source partition does not cover domain")
        cursor = 0
        for lo, hi in sorted(images):
            if lo != cursor or hi > n:
                raise ValueError("images must partition the same domain")
            cursor = hi
        if cursor != n:
            raise ValueError("image partition does not cover domain")
        self.starts = tuple(b.lo for b in self.bands)


class Anchors:
    def __init__(self, n, intervals):
        if not integer(n) or n < 1:
            raise ValueError("positive integer domain required")
        self.n = n
        self.intervals = tuple(tuple(pair) for pair in intervals)
        last = -1
        for pair in self.intervals:
            if len(pair) != 2 or not all(integer(x) for x in pair):
                raise ValueError("integer anchor endpoints required")
            lo, hi = pair
            if not 0 <= lo < hi <= n or lo <= last:
                raise ValueError("disjoint maximal ordered anchor intervals required")
            last = hi
        self.starts = tuple(lo for lo, _ in self.intervals)
        self.ends = tuple(hi for _, hi in self.intervals)

    def contains(self, x):
        j = bisect_right(self.starts, x) - 1
        return j >= 0 and x < self.ends[j]

    def first_progression_hit(self, x, delta, cap):
        """Smallest j in [1,cap] with x+j*delta in anchors, plus work count."""
        if delta == 0:
            return (1 if self.contains(x) else None), 1
        checks = 0
        if delta > 0:
            first, last = x + delta, x + cap * delta
            j = bisect_right(self.ends, first)
            while j < len(self.intervals) and self.starts[j] <= last:
                lo, hi = self.intervals[j]
                checks += 1
                lower = max(1, -((x - lo) // delta))
                upper = min(cap, (hi - 1 - x) // delta)
                if lower <= upper:
                    return lower, checks
                j += 1
        else:
            stride = -delta
            first, last = x - stride, x - cap * stride
            j = bisect_right(self.starts, first) - 1
            while j >= 0 and self.ends[j] > last:
                lo, hi = self.intervals[j]
                checks += 1
                lower = max(1, -((hi - 1 - x) // stride))
                upper = min(cap, (x - lo) // stride)
                if lower <= upper:
                    return lower, checks
                j -= 1
        return None, checks


@dataclass(frozen=True)
class Result:
    dest: int
    transitions: int
    original_steps: int
    hit: bool
    chunks: tuple
    excursions: int
    anchor_checks: int

    @property
    def output_bytes(self):
        return sum(len(word) * copies for word, copies in self.chunks)

    def expand(self, budget=1_000_000):
        if self.output_bytes > budget:
            raise ValueError("output expansion budget exceeded")
        return b"".join(word * copies for word, copies in self.chunks)


def first_hit(mapping, anchors, start, horizon=None):
    """Query validated inputs; horizon counts map transitions, not word bytes."""
    if mapping.n != anchors.n:
        raise ValueError("map and anchor domains differ")
    if not integer(start) or not 0 <= start < mapping.n:
        raise ValueError("start outside domain")
    if horizon is None:
        horizon = mapping.n
    if not integer(horizon) or horizon < 1:
        raise ValueError("positive transition horizon required")
    x = start
    taken = steps = excursions = checks = 0
    chunks = []
    hit = False
    while taken < horizon:
        band = mapping.bands[bisect_right(mapping.starts, x) - 1]
        cap = horizon - taken
        if band.delta > 0:
            cap = min(cap, (band.hi - 1 - x) // band.delta + 1)
        elif band.delta < 0:
            cap = min(cap, (x - band.lo) // -band.delta + 1)
        arrival, examined = anchors.first_progression_hit(x, band.delta, cap)
        count = cap if arrival is None else arrival
        excursions += 1
        checks += examined
        if band.word:
            # References to validated source words; no output transcript.
            if chunks and chunks[-1][0] == band.word:
                chunks[-1] = (band.word, chunks[-1][1] + count)
            else:
                chunks.append((band.word, count))
        x += count * band.delta
        taken += count
        steps += count * band.weight
        if arrival is not None:
            hit = True
            break
    return Result(x, taken, steps, hit, tuple(chunks), excursions, checks)


def compress(p, words, weights):
    """Dense test helper, excluded from operation and its cost claim."""
    bands = []
    for x, target in enumerate(p):
        signature = target - x, words[x], weights[x]
        if bands and (bands[-1].delta, bands[-1].word, bands[-1].weight) == signature:
            b = bands[-1]
            bands[-1] = Band(b.lo, x + 1, *signature)
        else:
            bands.append(Band(x, x + 1, *signature))
    return BandMap(len(p), bands)


def anchor_intervals(n, points):
    out = []
    for x in sorted(points):
        if out and out[-1][1] == x:
            out[-1] = (out[-1][0], x + 1)
        else:
            out.append((x, x + 1))
    return Anchors(n, out)


def oracle(p, words, weights, points, start, horizon):
    x, steps, out = start, 0, bytearray()
    for count in range(1, horizon + 1):
        out.extend(words[x])
        steps += weights[x]
        x = p[x]
        if x in points:
            return x, count, steps, True, bytes(out)
    return x, horizon, steps, False, bytes(out)


def compare(p, words, weights, points, start, horizon):
    result = first_hit(compress(p, words, weights), anchor_intervals(len(p), points), start, horizon)
    expected = oracle(p, words, weights, points, start, horizon)
    actual = (result.dest, result.transitions, result.original_steps, result.hit, result.expand())
    assert actual == expected, (p, words, weights, points, start, horizon, actual, expected)
    assert result.excursions <= result.transitions
    return result


def suite():
    counts = {"exhaustive_queries": 0, "seeded_queries": 0, "malformed_rejections": 0}
    for n in range(1, 6):
        for p in permutations(range(n)):
            for mask in range(1 << n):
                points = {x for x in range(n) if mask >> x & 1}
                for mode in range(2):
                    words = [b"x" if mode == 0 else (b"", b"ab", b"c")[x % 3] for x in range(n)]
                    weights = [1 if mode == 0 else x % 3 + 1 for x in range(n)]
                    for start in range(n):
                        for horizon in {n, max(1, n // 2)}:
                            compare(p, words, weights, points, start, horizon)
                            counts["exhaustive_queries"] += 1
    rng = random.Random(20261202)
    for trial in range(500):
        n = rng.randrange(1, 129)
        p = list(range(n))
        rng.shuffle(p)
        # Rotation instances retain long homogeneous bands; shuffled maps
        # exercise arbitrary cycles, which label refinement may fragment.
        if trial % 3 == 0:
            shift = rng.randrange(n)
            p = [(x + shift) % n for x in range(n)]
        words = [rng.choice((b"", b"a", b"ab", b"xyz")) for _ in range(n)]
        if trial % 3 == 0:
            words = [b"ab"] * n
        weights = [1] * n if trial % 3 == 0 else [rng.randrange(1, 8) for _ in range(n)]
        points = {x for x in range(n) if rng.randrange(5) == 0}
        for _ in range(8):
            compare(p, words, weights, points, rng.randrange(n), rng.randrange(1, 2 * n + 1))
            counts["seeded_queries"] += 1

    good = BandMap(2, [Band(0, 1, 1, b"a"), Band(1, 2, -1, b"b")])
    a = Anchors(2, [(0, 1)])
    bad = [
        lambda: BandMap(0, []),
        lambda: BandMap(True, [Band(0, 1, 0, b"")]),
        lambda: BandMap(2, [Band(1, 2, 0, b"")]),
        lambda: BandMap(2, [Band(0, 1, 0, b"")]),
        lambda: BandMap(2, [Band(0, 1, 0, b""), Band(1, 2, -1, b"")]),
        lambda: BandMap(2, [Band(0, 2, 1, b"")]),
        lambda: BandMap(2, [Band(0, 2, 0, b"", 0)]),
        lambda: BandMap(2, [Band(0, 2, 0, "bad")]),
        lambda: BandMap(2, [Band(0, 2, False, b"")]),
        lambda: Anchors(2, [(0, 2), (1, 2)]),
        lambda: Anchors(2, [(0, 1), (1, 2)]),
        lambda: Anchors(2, [(-1, 1)]),
        lambda: Anchors(2, [(1, 1)]),
        lambda: Anchors(2, [(0, True)]),
        lambda: first_hit(good, a, -1),
        lambda: first_hit(good, a, 0, 0),
        lambda: first_hit(good, Anchors(3, []), 0),
    ]
    for invalid in bad:
        try:
            invalid()
        except ValueError:
            counts["malformed_rejections"] += 1
        else:
            raise AssertionError("malformed input accepted")

    huge = []
    n = 1 << 60
    for direction in (1, -1):
        bands = ([Band(0, n - 1, 1, b"ab", 3), Band(n - 1, n, 1 - n, b"z", 2)]
                 if direction == 1 else
                 [Band(0, 1, n - 1, b"z", 2), Band(1, n, -1, b"ab", 3)])
        result = first_hit(BandMap(n, bands), Anchors(n, [(0, 1)]), 0)
        assert (result.dest, result.transitions, result.original_steps, result.hit) == (0, n, 3 * n - 1, True)
        assert result.excursions == 2 and len(result.chunks) == 2
        assert result.output_bytes == 2 * n - 1
        try:
            result.expand()
        except ValueError:
            pass
        else:
            raise AssertionError("unbounded output expansion accepted")
        huge.append({"n": n, "direction": direction, "excursions": result.excursions,
                     "transitions": result.transitions, "original_steps": result.original_steps,
                     "output_bytes": result.output_bytes, "word_records": len(result.chunks)})
    bad_rotations = []
    for n in (31, 127, 511):
        d = (n - 1) // 2
        p = [(x + d) % n for x in range(n)]
        result = compare(p, [b"a"] * n, [1] * n, {0}, 0, n)
        assert result.transitions == n and result.excursions >= n / 2
        bad_rotations.append({"n": n, "shift": d, "excursions": result.excursions})

    # All anchors are odd, all queried rows even; geometric crossings alone
    # must not produce a hit. The two residue cycles remain separate.
    n = 256
    points = set(range(1, n, 2))
    residue = compare([(x + 2) % n for x in range(n)], [b"a"] * n, [1] * n, points, 0, n)
    assert not residue.hit and residue.anchor_checks >= n // 2
    counts.update(huge=huge, alternating_rotations=bad_rotations,
                  residue_miss={"excursions": residue.excursions, "anchor_checks": residue.anchor_checks},
                  failures=0)
    return counts


if __name__ == "__main__":
    print(json.dumps(suite(), indent=2, sort_keys=True))
