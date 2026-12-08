#!/usr/bin/env python3
"""Finite falsifier; composition itself never enumerates original rows."""

import itertools
import json
import math
import random
from dataclasses import dataclass


class Words:
    """Exact concatenation DAG; expansion is used only by the dense oracle."""

    def __init__(self):
        self.nodes = [b""]
        self.lengths = [0]
        self.ids = {b"": 0}

    def intern(self, node):
        if node not in self.ids:
            self.ids[node] = len(self.nodes)
            self.nodes.append(node)
            if isinstance(node, bytes):
                self.lengths.append(len(node))
            else:
                self.lengths.append(sum(self.lengths[i] for i in node))
        return self.ids[node]

    def concat(self, left, right):
        if left == 0:
            return right
        if right == 0:
            return left
        return self.intern((left, right))

    def expand(self, word):
        result = bytearray()
        stack = [word]
        while stack:
            node = self.nodes[stack.pop()]
            if isinstance(node, bytes):
                result.extend(node)
            else:
                stack.extend(reversed(node))
        return bytes(result)


@dataclass(frozen=True)
class Band:
    lo: int
    hi: int
    delta: int
    word: int


def validate(bands, n, words):
    if n < 1 or not bands:
        raise ValueError("nonempty domain required")
    next_row = 0
    for band in bands:
        if band.lo != next_row or not band.lo < band.hi <= n:
            raise ValueError("source intervals must partition [0,n)")
        if not 0 <= band.word < len(words.nodes):
            raise ValueError("invalid word id")
        next_row = band.hi
    if next_row != n:
        raise ValueError("incomplete source cover")
    images = sorted((b.lo + b.delta, b.hi + b.delta) for b in bands)
    next_row = 0
    for lo, hi in images:
        if lo != next_row or not lo < hi <= n:
            raise ValueError("image intervals must partition [0,n)")
        next_row = hi
    if next_row != n:
        raise ValueError("incomplete image cover")


def compose(first, second, n, words):
    """Return second(first(x)); emit first.word then second.word.

    Intersect sorted first images with sorted second domains. Bucket pieces by
    first source band to restore original order without sorting output rows.
    No word-content equality or semantic coalescing is assumed.
    """
    validate(first, n, words)
    validate(second, n, words)
    images = sorted((b.lo + b.delta, b.hi + b.delta, i) for i, b in enumerate(first))
    buckets = [[] for _ in first]
    j = 0
    for lo, hi, i in images:
        original = first[i]
        cursor = lo
        while cursor < hi:
            following = second[j]
            end = min(hi, following.hi)
            buckets[i].append(
                Band(
                    cursor - original.delta,
                    end - original.delta,
                    original.delta + following.delta,
                    words.concat(original.word, following.word),
                )
            )
            cursor = end
            if cursor == following.hi:
                j += 1
    result = [band for bucket in buckets for band in bucket]
    validate(result, n, words)
    assert len(result) <= min(n, len(first) + len(second) - 1)
    return result


def from_rows(permutation, labels, words):
    """Dense fixture adapter; explicitly outside the band-only operation."""
    bands = []
    for row, (destination, label) in enumerate(zip(permutation, labels, strict=True)):
        delta, word = destination - row, words.intern(label)
        if bands and (bands[-1].delta, bands[-1].word) == (delta, word):
            previous = bands.pop()
            bands.append(Band(previous.lo, row + 1, delta, word))
        else:
            bands.append(Band(row, row + 1, delta, word))
    validate(bands, len(permutation), words)
    return bands


def rows(bands, words):
    destinations, labels = [], []
    for band in bands:
        destinations.extend(x + band.delta for x in range(band.lo, band.hi))
        labels.extend([words.expand(band.word)] * (band.hi - band.lo))
    return destinations, labels


def canonical_count(permutation, labels):
    return 1 + sum(
        permutation[x] != permutation[x - 1] + 1 or labels[x] != labels[x - 1]
        for x in range(1, len(permutation))
    )


def cycle_lengths(permutation):
    unseen = set(range(len(permutation)))
    lengths = []
    while unseen:
        current = min(unseen)
        length = 0
        while current in unseen:
            unseen.remove(current)
            length += 1
            current = permutation[current]
        lengths.append(length)
    return sorted(lengths)


def check_pair(p, q, left, right):
    words = Words()
    first = from_rows(p, left, words)
    second = from_rows(q, right, words)
    actual = compose(first, second, len(p), words)
    assert rows(actual, words) == (
        [q[y] for y in p],
        [left[x] + right[y] for x, y in enumerate(p)],
    )


def check_powers(p, labels, max_power):
    n = len(p)
    words = Words()
    base = from_rows(p, labels, words)
    result = [Band(0, n, 0, 0)]
    expected_p, expected_labels = list(range(n)), [b""] * n
    original_cycles = cycle_lengths(p)
    counts = []
    for power in range(max_power + 1):
        actual_p, actual_labels = rows(result, words)
        assert (actual_p, actual_labels) == (expected_p, expected_labels)
        assert len(result) <= min(n, 1 + power * (len(base) - 1))
        expected_cycles = sorted(
            length // math.gcd(length, power)
            for length in original_cycles
            for _ in range(math.gcd(length, power))
        )
        assert cycle_lengths(actual_p) == expected_cycles
        counts.append((len(result), canonical_count(actual_p, actual_labels)))
        if power < max_power:
            result = compose(result, base, n, words)
            expected_labels = [
                expected_labels[x] + labels[y] for x, y in enumerate(expected_p)
            ]
            expected_p = [p[y] for y in expected_p]
    return counts


def invalid_cases():
    words = Words()
    cases = [
        ([], 1),
        ([Band(0, 0, 0, 0)], 1),
        ([Band(1, 2, 0, 0)], 2),
        ([Band(0, 1, 0, 0)], 2),
        ([Band(0, 2, 0, 0), Band(1, 2, 0, 0)], 2),
        ([Band(0, 1, 0, 0), Band(1, 2, -1, 0)], 2),
        ([Band(0, 2, 1, 0)], 2),
        ([Band(0, 2, -1, 0)], 2),
        ([Band(0, 2, 0, 7)], 2),
    ]
    for bands, n in cases:
        try:
            validate(bands, n, words)
        except ValueError:
            continue
        raise AssertionError((bands, n))
    return len(cases)


def main():
    summary = {"composition_by_n": {}, "power_inputs_by_n": {}}
    for n in range(1, 5):
        permutations = list(itertools.permutations(range(n)))
        labellings = list(itertools.product((b"\x00", b"\x01"), repeat=n))
        count = 0
        for p, q in itertools.product(permutations, repeat=2):
            for left, right in itertools.product(labellings, repeat=2):
                check_pair(p, q, left, right)
                count += 1
        summary["composition_by_n"][n] = count
    power_queries = 0
    for n in range(1, 6):
        count = 0
        for p in itertools.permutations(range(n)):
            for labels in itertools.product((b"\x00", b"\x01"), repeat=n):
                check_powers(p, labels, 2 * n)
                count += 1
                power_queries += 2 * n + 1
        summary["power_inputs_by_n"][n] = count
    summary["power_queries"] = power_queries
    rotation_queries = 0
    rotation_examples = {}
    for n in range(2, 65):
        p = [(x + 1) % n for x in range(n)]
        labelled = check_powers(p, [b"\x00"] * (n - 1) + [b"\x01"], 2 * n)
        control = check_powers(p, [b"\x00"] * n, 2 * n)
        for k, ((_, canon), (_, plain)) in enumerate(zip(labelled, control, strict=True)):
            assert canon == min(n, k + 1)
            assert plain == (1 if k % n == 0 else 2)
            rotation_queries += 2
        if n in (8, 64):
            rotation_examples[n] = {
                k: {"labelled": labelled[k], "control": control[k]}
                for k in (0, 1, n // 2, n - 1, n, 2 * n)
            }
    summary["rotation_queries"] = rotation_queries
    summary["rotation_examples_raw_canonical"] = rotation_examples
    rng = random.Random(20261201)
    for _ in range(1000):
        n = rng.randrange(1, 65)
        p, q = list(range(n)), list(range(n))
        rng.shuffle(p)
        rng.shuffle(q)
        left = [bytes([rng.randrange(2)]) for _ in range(n)]
        right = [bytes([rng.randrange(2)]) for _ in range(n)]
        check_pair(p, q, left, right)
        check_powers(p, left, rng.randrange(1, 2 * n + 1))
    summary["seeded_cases"] = 1000
    summary["invalid_rejections"] = invalid_cases()
    summary["failures"] = 0
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
