#!/usr/bin/env python3
"""Band-only absorbing composition with independent dense finite falsification.

Only fixture adapters and the oracle enumerate rows. Production operations
validate and intersect intervals; they never expand word DAGs or store row maps.
"""

import itertools
import json
import random
from dataclasses import dataclass, replace
from pathlib import Path


class Words:
    def __init__(self):
        self.nodes = [b""]
        self.lengths = [0]
        self.ids = {b"": 0}

    def intern(self, node):
        if node not in self.ids:
            self.ids[node] = len(self.nodes)
            self.nodes.append(node)
            self.lengths.append(
                len(node) if isinstance(node, bytes)
                else self.lengths[node[0]] + self.lengths[node[1]]
            )
        return self.ids[node]

    def concat(self, left, right):
        if not left:
            return right
        if not right:
            return left
        return self.intern((left, right))

    def expand(self, word):
        result, stack = bytearray(), [word]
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
    done: bool


def validate(bands, n, words):
    if n < 1 or not bands:
        raise ValueError("nonempty domain required")
    end = 0
    active_images = []
    for band in bands:
        if band.lo != end or not band.lo < band.hi <= n:
            raise ValueError("source must partition [0,n)")
        if not 0 <= band.lo + band.delta < band.hi + band.delta <= n:
            raise ValueError("image outside domain")
        if not 0 <= band.word < len(words.nodes):
            raise ValueError("invalid word id")
        if type(band.done) is not bool:
            raise ValueError("done must be boolean")
        if not band.done:
            active_images.append((band.lo + band.delta, band.hi + band.delta))
        end = band.hi
    if end != n:
        raise ValueError("incomplete source cover")
    previous_end = 0
    for lo, hi in sorted(active_images):
        if lo < previous_end:
            raise ValueError("active images overlap")
        previous_end = hi


def compose(first, second, n, words):
    """Keep done first bands; append second only to active first bands.

    Inputs need a common domain and arena, plus injective active restrictions.
    They need not be permutations and their stopped images may overlap freely.
    """
    validate(first, n, words)
    validate(second, n, words)
    buckets = [[b] if b.done else [] for b in first]
    images = sorted(
        (b.lo + b.delta, b.hi + b.delta, i)
        for i, b in enumerate(first) if not b.done
    )
    j = 0
    for lo, hi, i in images:
        original = first[i]
        cursor = lo
        while cursor < hi:
            while second[j].hi <= cursor:
                j += 1
            following = second[j]
            end = min(hi, following.hi)
            buckets[i].append(Band(
                cursor - original.delta, end - original.delta,
                original.delta + following.delta,
                words.concat(original.word, following.word), following.done,
            ))
            cursor = end
    result = [b for bucket in buckets for b in bucket]
    validate(result, n, words)
    assert len(result) <= min(n, len(first) + len(second) - 1)
    return result


def components(mask):
    result = []
    for x, present in enumerate(mask):
        if present:
            if result and result[-1][1] == x:
                result[-1] = (result[-1][0], x + 1)
            else:
                result.append((x, x + 1))
    return result


def extract(bands, anchors, n, words):
    """Intersect with sorted anchor intervals; require every retained row done.

    The caller supplies a valid sorted nonoverlapping anchor interval list.
    Empty anchor set returns no map. Does not claim arbitrary-start coverage.
    """
    validate(bands, n, words)
    previous = 0
    for lo, hi in anchors:
        if not previous <= lo < hi <= n:
            raise ValueError("invalid anchors")
        previous = hi
    result, i = [], 0
    for lo, hi in anchors:
        cursor = lo
        while cursor < hi:
            while bands[i].hi <= cursor:
                i += 1
            band = bands[i]
            if not band.done:
                raise ValueError("unfinished anchor")
            end = min(hi, band.hi)
            result.append(replace(band, lo=cursor, hi=end))
            cursor = end
    return result


def from_rows(permutation, labels, mask, words):
    if sorted(permutation) != list(range(len(permutation))):
        raise ValueError("fixture must be a permutation")
    result = []
    for x, destination in enumerate(permutation):
        key = (destination - x, words.intern(labels[x]), mask[destination])
        if result and (result[-1].delta, result[-1].word, result[-1].done) == key:
            result[-1] = replace(result[-1], hi=x + 1)
        else:
            result.append(Band(x, x + 1, *key))
    validate(result, len(permutation), words)
    return result


def rows(bands, words):
    return {
        x: (x + b.delta, words.expand(b.word), b.done)
        for b in bands for x in range(b.lo, b.hi)
    }


def oracle(p, labels, mask, depth):
    result = {}
    for x in range(len(p)):
        y, word, done = x, bytearray(), False
        for _ in range(depth):
            word.extend(labels[y])
            y = p[y]
            if mask[y]:
                done = True
                break
        result[x] = (y, bytes(word), done)
    return result


def cycles(p):
    unseen, result = set(range(len(p))), []
    while unseen:
        x, cycle = min(unseen), []
        while x in unseen:
            unseen.remove(x)
            cycle.append(x)
            x = p[x]
        result.append(cycle)
    return result


def run_case(p, labels, mask, all_depths=True):
    n, words = len(p), Words()
    one = from_rows(p, labels, mask, words)
    identity = [Band(0, n, 0, 0, False)]
    depth_maps = {0: identity, 1: one}
    tests = 0
    targets = range(2 * n + 1) if all_depths else sorted({0, 1, n, 2 * n})
    # Binary composition also tests unequal horizon lengths.
    for depth in targets:
        if depth not in depth_maps:
            current, total, power, size = identity, 0, one, 1
            while size <= depth:
                if depth & size:
                    current = compose(current, power, n, words)
                    total += size
                    assert rows(current, words) == oracle(p, labels, mask, total)
                    tests += 1
                if size * 2 <= depth:
                    power = compose(power, power, n, words)
                size *= 2
            depth_maps[depth] = current
        assert rows(depth_maps[depth], words) == oracle(p, labels, mask, depth)
        tests += 1
    # Zero at either side and a non-power mixed horizon, with ordered labels.
    for left, right in [(0, n), (n, 0), (1, n), (n, 1)]:
        result = compose(depth_maps[left], depth_maps[right], n, words)
        assert rows(result, words) == oracle(p, labels, mask, left + right)
        tests += 1
    doubled, depth = one, 1
    while depth < n:
        doubled = compose(doubled, doubled, n, words)
        depth *= 2
        assert rows(doubled, words) == oracle(p, labels, mask, depth)
        tests += 1
    retained = rows(extract(doubled, components(mask), n, words), words)
    expected = oracle(p, labels, mask, n)
    assert retained == {x: expected[x] for x in range(n) if mask[x]}
    assert sorted(value[0] for value in retained.values()) == sorted(retained)
    for cycle in cycles(p):
        anchors = [x for x in cycle if mask[x]]
        for i, anchor in enumerate(anchors):
            assert retained[anchor][0] == anchors[(i + 1) % len(anchors)]
            # Two complete marked-cycle laps, at every possible retained mark.
            actual, x = bytearray(), anchor
            for _ in range(2 * len(anchors)):
                x, word, done = retained[x]
                assert done
                actual.extend(word)
            reference, y = bytearray(), anchor
            for _ in range(2 * len(cycle)):
                reference.extend(labels[y])
                y = p[y]
            assert actual == reference and x == y == anchor
    return tests


def invalid_cases():
    words = Words()
    valid = [Band(0, 2, 0, 0, False)]
    fixtures = [
        ([], 2), (valid, 0), ([Band(1, 2, 0, 0, False)], 2),
        ([Band(0, 0, 0, 0, False)], 2), ([Band(0, 1, 0, 0, False)], 2),
        ([Band(0, 3, 0, 0, False)], 2), ([Band(0, 2, -1, 0, False)], 2),
        ([Band(0, 2, 1, 0, True)], 2), ([Band(0, 2, 0, 99, False)], 2),
        ([Band(0, 2, 0, 0, 1)], 2),
        ([Band(0, 1, 0, 0, False), Band(1, 2, -1, 0, False)], 2),
    ]
    for bands, n in fixtures:
        try:
            validate(bands, n, words)
        except ValueError:
            pass
        else:
            raise AssertionError("accepted invalid fixture")
    for anchors in [[(1, 3)], [(1, 2), (0, 1)], [(0, 1)]]:
        try:
            extract(valid, anchors, 2, words)
        except ValueError:
            pass
        else:
            raise AssertionError("accepted invalid extraction")
    # Overlap is legal when either predecessor has already stopped.
    accepted = [Band(0, 1, 0, 0, True), Band(1, 2, -1, 0, False)]
    validate(accepted, 2, words)
    assert compose(accepted, valid, 2, words) == accepted
    return len(fixtures) + 3


def guards():
    count = 0
    for n in range(1, 65):
        p = list(range(1, n)) + [0]
        for mask in [[False] * n, [x == 0 for x in range(n)], [True] * n]:
            count += run_case(p, [b"a"] * (n - 1) + [b"b"], mask, False)
        # Fixed points include entire cycles with no anchor.
        count += run_case(list(range(n)), [b""] * n, [x % 2 == 0 for x in range(n)], False)
    return count


def variable_depth_obstruction():
    # A nonuniform power of rotation on 9 rows: depths 0, 6, 3 by triples.
    # Empty first words; second labels are independent operation inputs.
    words = Words()
    first = [Band(3 * i, 3 * i + 3, -3 * i, 0, False) for i in range(3)]
    second = [Band(i, i + 1, 0, words.intern(bytes([i])), False) for i in range(3)]
    second.append(Band(3, 9, 0, 0, False))
    raw_pieces = sum(
        max(b.lo + b.delta, q.lo) < min(b.hi + b.delta, q.hi)
        for b in first for q in second
    )
    assert raw_pieces == 9 > len(first) + len(second) - 1 == 6
    try:
        compose(first, second, 9, words)
    except ValueError as error:
        assert str(error) == "active images overlap"
    else:
        raise AssertionError("variable-depth collision accepted")
    return {"n": 9, "first_bands": 3, "second_bands": 4, "raw_pieces": 9,
            "invalid_additive_bound": 6, "active_depths_by_triple": [0, 6, 3]}


def main():
    counts = {"exhaustive_binary": 0, "distinct_word_cases": 0, "seeded_cases": 0}
    queries = 0
    for n in range(1, 5):
        for p in itertools.permutations(range(n)):
            for bits in itertools.product(range(2), repeat=n):
                labels = [bytes([b]) for b in bits]
                for mask in itertools.product([False, True], repeat=n):
                    queries += run_case(p, labels, mask)
                    counts["exhaustive_binary"] += 1
    for n in range(1, 6):
        for p in itertools.permutations(range(n)):
            for mask in itertools.product([False, True], repeat=n):
                queries += run_case(p, [bytes([x, 255 - x]) for x in range(n)], mask)
                counts["distinct_word_cases"] += 1
    rng = random.Random(20261202)
    for _ in range(1000):
        n = rng.randrange(1, 65)
        p = list(range(n))
        rng.shuffle(p)
        labels = [bytes(rng.randrange(4) for _ in range(rng.randrange(4))) for _ in p]
        mask = [bool(rng.randrange(2)) for _ in p]
        queries += run_case(p, labels, mask, False)
        counts["seeded_cases"] += 1
    counts["guard_horizon_checks"] = guards()
    counts["map_comparisons"] = queries
    counts["invalid_rejected"] = invalid_cases()
    counts["variable_depth_obstruction"] = variable_depth_obstruction()
    counts["failures"] = 0
    target = Path(__file__).with_name("data") / "finite.json"
    target.write_text(json.dumps(counts, indent=2, sort_keys=True) + "\n")
    print(json.dumps(counts, sort_keys=True))


if __name__ == "__main__":
    main()
