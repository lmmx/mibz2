#!/usr/bin/env python3
"""Band-only sparse composition/adapters, checked against dense finite oracles."""

import bisect
import itertools
import json
import random
from dataclasses import dataclass


class Words:
    def __init__(self):
        self.nodes = [b""]
        self.ids = {b"": 0}

    def intern(self, value):
        if value not in self.ids:
            self.ids[value] = len(self.nodes)
            self.nodes.append(value)
        return self.ids[value]

    def concat(self, left, right):
        if not left:
            return right
        if not right:
            return left
        return self.intern((left, right))

    def expand(self, word):
        output, stack = bytearray(), [word]
        while stack:
            value = self.nodes[stack.pop()]
            if isinstance(value, bytes):
                output.extend(value)
            else:
                stack.extend(reversed(value))
        return bytes(output)


@dataclass(frozen=True)
class Band:
    lo: int
    hi: int
    delta: int
    word: int


class Domain:
    """Maximal original intervals and their compact starting ranks."""

    def __init__(self, n, intervals):
        if n < 1 or not intervals:
            raise ValueError("empty or invalid domain")
        self.n, self.intervals = n, list(intervals)
        self.starts, self.ranks, self.m = [], [], 0
        previous = -1
        for lo, hi in self.intervals:
            if not 0 <= lo < hi <= n or lo <= previous:
                raise ValueError("components must be ordered, disjoint and maximal")
            self.starts.append(lo)
            self.ranks.append(self.m)
            self.m += hi - lo
            previous = hi

    def rank(self, x):
        i = bisect.bisect_right(self.starts, x) - 1
        if i < 0 or x >= self.intervals[i][1]:
            raise ValueError("coordinate outside domain")
        return self.ranks[i] + x - self.starts[i]

    def select(self, x):
        if not 0 <= x < self.m:
            raise ValueError("rank outside domain")
        i = bisect.bisect_right(self.ranks, x) - 1
        return self.starts[i] + x - self.ranks[i]


def cover(intervals):
    result = []
    for lo, hi in intervals:
        if lo >= hi or (result and lo < result[-1][1]):
            raise ValueError("invalid interval partition")
        if result and lo == result[-1][1]:
            result[-1] = (result[-1][0], hi)
        else:
            result.append((lo, hi))
    return result


def validate(bands, domain, words):
    if cover((b.lo, b.hi) for b in bands) != domain.intervals:
        raise ValueError("incorrect source cover")
    if any(not 0 <= b.word < len(words.nodes) for b in bands):
        raise ValueError("invalid word id")
    images = sorted((b.lo + b.delta, b.hi + b.delta) for b in bands)
    if cover(images) != domain.intervals:
        raise ValueError("incorrect image cover")


def compose(first, second, domain, words):
    """q(p(x)), with no dense rank/row table or enumeration of coordinates."""
    validate(first, domain, words)
    validate(second, domain, words)
    images = sorted((b.lo + b.delta, b.hi + b.delta, i) for i, b in enumerate(first))
    buckets = [[] for _ in first]
    j = 0
    for lo, hi, i in images:
        b = first[i]
        cursor = lo
        while cursor < hi:
            c = second[j]
            end = min(hi, c.hi)
            buckets[i].append(
                Band(cursor - b.delta, end - b.delta, b.delta + c.delta,
                     words.concat(b.word, c.word))
            )
            cursor = end
            if cursor == c.hi:
                j += 1
    result = [b for bucket in buckets for b in bucket]
    validate(result, domain, words)
    assert len(result) <= min(domain.m, len(first) + len(second) - len(domain.intervals))
    return result


def compress(bands, domain, words):
    validate(bands, domain, words)
    result = []
    for b in bands:
        lo, target = domain.rank(b.lo), domain.rank(b.lo + b.delta)
        result.append(Band(lo, lo + b.hi - b.lo, target - lo, b.word))
    validate(result, Domain(domain.m, [(0, domain.m)]), words)
    return result


def interior(boundaries, lo, hi):
    return boundaries[bisect.bisect_right(boundaries, lo):bisect.bisect_left(boundaries, hi)]


def lift(bands, domain, words):
    validate(bands, Domain(domain.m, [(0, domain.m)]), words)
    boundaries = domain.ranks[1:]
    result = []
    for b in bands:
        cuts = sorted(set([b.lo, b.hi] + interior(boundaries, b.lo, b.hi) + [
            x - b.delta for x in interior(boundaries, b.lo + b.delta, b.hi + b.delta)
        ]))
        for lo, hi in zip(cuts, cuts[1:]):
            source, target = domain.select(lo), domain.select(lo + b.delta)
            result.append(Band(source, source + hi - lo, target - source, b.word))
    validate(result, domain, words)
    assert len(result) <= min(domain.m, len(bands) + 2 * (len(domain.intervals) - 1))
    return result


def from_rows(coords, destinations, labels, words):
    """Dense fixture adapter only; canonical by byte-string semantics."""
    result = []
    for x, target, label in zip(coords, destinations, labels, strict=True):
        delta, word = target - x, words.intern(label)
        if result and result[-1].hi == x and (result[-1].delta, result[-1].word) == (delta, word):
            b = result.pop()
            result.append(Band(b.lo, x + 1, delta, word))
        else:
            result.append(Band(x, x + 1, delta, word))
    return result


def rows(bands, words):
    return {
        x: (x + b.delta, words.expand(b.word))
        for b in bands for x in range(b.lo, b.hi)
    }


def cycles(permutation):
    unseen, result = set(permutation), []
    while unseen:
        x, length = min(unseen), 0
        while x in unseen:
            unseen.remove(x)
            length += 1
            x = permutation[x]
        result.append(length)
    return sorted(result)


def fixture(n, mask):
    coords = [x for x in range(n) if mask >> x & 1]
    return coords, Domain(n, cover((x, x + 1) for x in coords))


def check_adapter(coords, domain, p, labels):
    words = Words()
    compact = from_rows(range(domain.m), p, labels, words)
    original = from_rows(coords, [coords[y] for y in p], labels, words)
    compressed = compress(original, domain, words)
    lifted = lift(compact, domain, words)
    assert rows(compressed, words) == rows(compact, words)
    assert rows(lifted, words) == rows(original, words)
    assert rows(lift(compressed, domain, words), words) == rows(original, words)
    assert cycles(dict(enumerate(p))) == cycles({x: coords[y] for x, y in zip(coords, p)})
    # Lifting a semantically canonical rank partition remains canonical here;
    # check rather than assume this when selecting the tight example.
    tight = len(lifted) == len(original) == len(compact) + 2 * (len(domain.intervals) - 1)
    if len(domain.intervals) == 2 and len(compact) == 2 and tight:
        return {"n": domain.n, "coordinates": coords, "rank_permutation": p,
                "labels_hex": [x.hex() for x in labels], "rank_bands": len(compact),
                "original_bands": len(lifted)}
    return None


def check_pair(coords, domain, p, q, left, right):
    words = Words()
    first = from_rows(coords, [coords[y] for y in p], left, words)
    second = from_rows(coords, [coords[y] for y in q], right, words)
    result = compose(first, second, domain, words)
    assert rows(result, words) == {
        x: (coords[q[p[i]]], left[i] + right[p[i]]) for i, x in enumerate(coords)
    }
    assert rows(compress(result, domain, words), words) == rows(
        compose(compress(first, domain, words), compress(second, domain, words),
                Domain(domain.m, [(0, domain.m)]), words), words)
    # Exact raw count: shared internal cuts in each component count once.
    outer = set(domain.starts)
    image_cuts = {b.lo + b.delta for b in first} - outer
    source_cuts = {b.lo for b in second} - outer
    assert len(result) == len(first) + len(second) - len(domain.intervals) - len(image_cuts & source_cuts)


def invalid_cases():
    words = Words()
    cases = [
        lambda: Domain(1, []),
        lambda: Domain(2, [(0, 1), (1, 2)]),
        lambda: Domain(3, [(0, 2), (1, 3)]),
        lambda: Domain(2, [(-1, 1)]),
        lambda: Domain(2, [(0, 3)]),
        lambda: Domain(3, [(2, 3), (0, 1)]),
    ]
    d = Domain(4, [(0, 1), (2, 4)])
    cases += [lambda: d.rank(1), lambda: d.select(3)]
    for bands in (
        [], [Band(0, 4, 0, 0)], [Band(0, 1, 0, 0)],
        [Band(0, 1, 0, 0), Band(2, 4, -2, 0)],
        [Band(0, 1, 1, 0), Band(2, 4, 0, 0)],
        [Band(0, 1, 0, 9), Band(2, 4, 0, 0)],
        [Band(0, 1, 0, 0), Band(2, 2, 0, 0), Band(2, 4, 0, 0)],
    ):
        cases.append(lambda bands=bands: validate(bands, d, words))
    for case in cases:
        try:
            case()
        except ValueError:
            continue
        raise AssertionError("invalid fixture accepted")
    return len(cases)


def main():
    result = {"adapter_cases_by_n": {}, "composition_cases_by_n": {}, "tight_witness": None}
    for n in range(1, 6):
        count = 0
        for mask in range(1, 1 << n):
            coords, domain = fixture(n, mask)
            for p in itertools.permutations(range(domain.m)):
                for labels in itertools.product((b"0", b"1"), repeat=domain.m):
                    witness = check_adapter(coords, domain, p, labels)
                    if witness and result["tight_witness"] is None:
                        result["tight_witness"] = witness
                    count += 1
        result["adapter_cases_by_n"][n] = count
    assert result["tight_witness"] is not None
    for n in range(1, 5):
        count = 0
        for mask in range(1, 1 << n):
            coords, domain = fixture(n, mask)
            permutations = list(itertools.permutations(range(domain.m)))
            labels = list(itertools.product((b"0", b"1"), repeat=domain.m))
            for p, q in itertools.product(permutations, repeat=2):
                for left, right in itertools.product(labels, repeat=2):
                    check_pair(coords, domain, p, q, left, right)
                    count += 1
        result["composition_cases_by_n"][n] = count
    rng = random.Random(20261201)
    for _ in range(1000):
        n = rng.randrange(1, 129)
        coords, domain = fixture(n, rng.randrange(1, 1 << n))
        p, q = list(range(domain.m)), list(range(domain.m))
        rng.shuffle(p)
        rng.shuffle(q)
        left = [rng.choice((b"", b"a", b"bb", b"aba")) for _ in p]
        right = [rng.choice((b"", b"a", b"bb", b"aba")) for _ in q]
        check_adapter(coords, domain, p, left)
        check_pair(coords, domain, p, q, left, right)
    result.update(seeded_cases=1000, invalid_cases_rejected=invalid_cases(), failures=0)
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
