#!/usr/bin/env python3
"""Interval-only nested first returns; dense oracles are confined to fixtures."""

import bisect
import itertools
import json
import random
from dataclasses import dataclass


class Words:
    """Exact acyclic concatenation DAG; no expanded output in construction."""

    def __init__(self):
        self.nodes = [b""]
        self.ids = {b"": 0}

    def intern(self, value):
        """Intern a literal or existing-node pair."""
        if value not in self.ids:
            self.ids[value] = len(self.nodes)
            self.nodes.append(value)
        return self.ids[value]

    def concat(self, left, right):
        """Append an ordered concatenation without expanding its words."""
        if not left:
            return right
        if not right:
            return left
        return self.intern((left, right))

    def expand(self, node):
        """Materialize a word for the independent output checker."""
        out, stack = bytearray(), [node]
        while stack:
            value = self.nodes[stack.pop()]
            if isinstance(value, bytes):
                out.extend(value)
            else:
                stack.extend(reversed(value))
        return bytes(out)


@dataclass(frozen=True)
class Band:
    """A constant translation, emitted word and base-step weight."""

    lo: int
    hi: int
    delta: int
    word: int
    steps: int


def cover(intervals):
    """Validate an ordered interval partition and merge adjacent pieces."""
    result = []
    for lo, hi in intervals:
        if type(lo) is not int or type(hi) is not int or lo < 0 or lo >= hi:
            raise ValueError("invalid interval")
        if result and lo < result[-1][1]:
            raise ValueError("overlapping or unsorted intervals")
        if result and lo == result[-1][1]:
            result[-1] = (result[-1][0], hi)
        else:
            result.append((lo, hi))
    return result


def validate(bands, domain, words):
    """Check sparse source and image covers and scalar fields."""
    if not domain or cover(domain) != domain:
        raise ValueError("domain must have maximal nonempty components")
    if cover((b.lo, b.hi) for b in bands) != domain:
        raise ValueError("wrong source cover")
    for b in bands:
        if type(b.delta) is not int or type(b.word) is not int:
            raise ValueError("invalid displacement or word")
        if not 0 <= b.word < len(words.nodes) or type(b.steps) is not int or b.steps < 1:
            raise ValueError("invalid word or positive step count")
    if cover(sorted((b.lo + b.delta, b.hi + b.delta) for b in bands)) != domain:
        raise ValueError("wrong image cover")


def induce(bands, domain, anchors, words):
    """Restrict first returns to anchors, consulting bands and intervals only."""
    validate(bands, domain, words)
    if not anchors or cover(anchors) != anchors:
        raise ValueError("anchors must have maximal nonempty components")
    domain_starts = [lo for lo, _ in domain]
    for lo, hi in anchors:
        i = bisect.bisect_right(domain_starts, lo) - 1
        if i < 0 or hi > domain[i][1]:
            raise ValueError("anchors outside domain")
    starts = [b.lo for b in bands]
    boundaries = [x for pair in anchors for x in pair]
    active = [(lo, hi, 0, 0, 0, 0) for lo, hi in anchors]
    result, work, max_hops = [], 0, 0
    limit = sum(hi - lo for lo, hi in domain)
    while active:
        lo, hi, delta, word, steps, hops = active.pop()
        if hops >= limit:
            raise ValueError("return bound violated")
        cursor = lo
        while cursor < hi:
            band = bands[bisect.bisect_right(starts, cursor + delta) - 1]
            end = min(hi, band.hi - delta)
            new_delta = delta + band.delta
            new_word = words.concat(word, band.word)
            new_steps = steps + band.steps
            work += 1
            cuts = (
                [cursor]
                + [
                    x - new_delta
                    for x in boundaries[
                        bisect.bisect_right(boundaries, cursor + new_delta) : bisect.bisect_left(
                            boundaries, end + new_delta
                        )
                    ]
                ]
                + [end]
            )
            for left, right in zip(cuts, cuts[1:]):
                target = left + new_delta
                inside = bisect.bisect_right(boundaries, target) % 2 == 1
                if inside:
                    result.append(Band(left, right, new_delta, new_word, new_steps))
                    max_hops = max(max_hops, hops + 1)
                else:
                    active.append((left, right, new_delta, new_word, new_steps, hops + 1))
            cursor = end
    result.sort(key=lambda b: b.lo)
    validate(result, anchors, words)
    return result, {"interval_steps": work, "max_hops": max_hops}


# Everything below is a deliberately dense independent test oracle/fixture adapter.
def components(rows):
    """Convert dense fixture coordinates into maximal intervals."""
    return cover((x, x + 1) for x in sorted(rows))


def oracle(permutation, labels, anchors):
    """Walk base rows directly until the first positive anchor return."""
    result = {}
    for x in anchors:
        y, word, steps = x, bytearray(), 0
        while True:
            word.extend(labels[y])
            y = permutation[y]
            steps += 1
            if y in anchors:
                result[x] = (y, bytes(word), steps)
                break
    return result


def pack(rows, words):
    """Compress dense oracle entries into constant certified bands."""
    result = []
    for x, (y, word, steps) in sorted(rows.items()):
        key = (y - x, words.intern(word), steps)
        if (
            result
            and result[-1].hi == x
            and (result[-1].delta, result[-1].word, result[-1].steps) == key
        ):
            old = result.pop()
            result.append(Band(old.lo, x + 1, *key))
        else:
            result.append(Band(x, x + 1, *key))
    return result


def unpack(bands, words):
    """Expand result bands solely for oracle comparison."""
    return {
        x: (x + b.delta, words.expand(b.word), b.steps) for b in bands for x in range(b.lo, b.hi)
    }


def cycle_partition(permutation, keep):
    """Return canonical cycles with non-selected rows removed."""
    seen, result = set(), set()
    for root in permutation:
        if root in seen:
            continue
        path, x = [], root
        while x not in seen:
            seen.add(x)
            if x in keep:
                path.append(x)
            x = permutation[x]
        if path:
            i = path.index(min(path))
            result.add(tuple(path[i:] + path[:i]))
    return result


def check_case(permutation, labels, a, b):
    """Compare nested induction with base traversal and the structural bound."""
    words = Words()
    first = pack(oracle(permutation, labels, a), words)
    output, _ = induce(first, components(a), components(b), words)
    actual = unpack(output, words)
    assert actual == oracle(permutation, labels, b)
    assert cycle_partition({x: t[0] for x, t in actual.items()}, b) == cycle_partition(
        permutation, b
    )
    e = sum((x in b) != (x - 1 in b) for x in a if x - 1 in a)
    bound = len(components(b)) + len(first) - len(components(a)) + e
    assert len(output) <= min(len(b), bound), (permutation, a, b, output, bound)
    return len(output) == bound


def nested_sets(n):
    """Enumerate every nonempty B subset A subset the dense domain."""
    # 0 outside A, 1 in A minus B, 2 in B.
    for states in itertools.product(range(3), repeat=n):
        if 2 in states:
            yield (
                {i for i, s in enumerate(states) if s},
                {i for i, s in enumerate(states) if s == 2},
            )


def invalid_checks():
    """Require malformed band and anchor contracts to fail."""
    w = Words()
    good = [Band(0, 2, 0, 0, 1)]
    cases = [
        (good, [], [(0, 1)]),
        (good, [(0, 1), (1, 2)], [(0, 1)]),
        (good, [(0, 2)], []),
        (good, [(0, 2)], [(0, 1), (1, 2)]),
        (good, [(0, 2)], [(0, 3)]),
        (good, [(0, 2)], [(-1, 1)]),
        ([], [(0, 2)], [(0, 1)]),
        ([Band(0, 2, 1, 0, 1)], [(0, 2)], [(0, 1)]),
        ([Band(0, 2, 0, 1, 1)], [(0, 2)], [(0, 1)]),
        ([Band(0, 2, 0, 0, 0)], [(0, 2)], [(0, 1)]),
        ([Band(0, 2, 0, 0, -1)], [(0, 2)], [(0, 1)]),
        ([Band(0, 1, 0, 0, 1), Band(0, 2, 0, 0, 1)], [(0, 2)], [(0, 1)]),
    ]
    for bands, domain, anchors in cases:
        try:
            induce(bands, domain, anchors, w)
        except ValueError:
            continue
        raise AssertionError("accepted invalid input")
    return len(cases)


def main():
    """Run the frozen finite families and emit deterministic evidence."""
    exhaustive, tight = {}, 0
    for n in range(1, 6):
        count = 0
        for p in itertools.permutations(range(n)):
            permutation = dict(enumerate(p))
            label_sets = itertools.product(range(2), repeat=n) if n <= 4 else [tuple([0] * n)]
            for raw in label_sets:
                labels = {i: bytes([c]) for i, c in enumerate(raw)}
                for a, b in nested_sets(n):
                    tight += check_case(permutation, labels, a, b)
                    count += 1
        exhaustive[str(n)] = count
    rng = random.Random(20261202)
    for _ in range(1000):
        n = rng.randint(1, 128)
        coords = sorted(rng.sample(range(n * 4), n))
        images = rng.sample(coords, n)
        permutation = dict(zip(coords, images, strict=True))
        labels = {x: bytes(rng.randrange(4) for _ in range(rng.randrange(5))) for x in coords}
        a = set(rng.sample(coords, rng.randint(1, n)))
        b = set(rng.sample(sorted(a), rng.randint(1, len(a))))
        tight += check_case(permutation, labels, a, b)
    rotations = []
    for m in (16, 64, 256, 1024):
        w = Words()
        label = w.intern(b"x")
        bands = [Band(0, m - 1, 1, label, 1), Band(m - 1, m, 1 - m, label, 1)]
        before = len(w.nodes)
        out, stats = induce(bands, [(0, m)], [(0, 1)], w)
        assert unpack(out, w) == {0: (0, b"x" * m, m)}
        assert len(out) == 1 and stats["interval_steps"] == m
        rotations.append(
            {
                "m": m,
                "input_bands": 2,
                "output_bands": len(out),
                "new_dag_nodes": len(w.nodes) - before,
                **stats,
            }
        )
    print(
        json.dumps(
            {
                "seed": 20261202,
                "exhaustive": exhaustive,
                "random_cases": 1000,
                "tight_bound_cases": tight,
                "invalid_rejections": invalid_checks(),
                "failures": 0,
                "rotations": rotations,
            },
            indent=2,
            sort_keys=True,
        )
    )


if __name__ == "__main__":
    main()
