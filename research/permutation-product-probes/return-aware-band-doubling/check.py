#!/usr/bin/env python3
"""Band-only absorbing composition; dense adapters/oracles are test-only."""

import argparse
import bisect
import itertools
import json
import random
from dataclasses import dataclass
from pathlib import Path


class Words:
    """Exact structural DAG (not semantic string interning)."""

    def __init__(self):
        self.nodes = [b""]
        self.lengths = [0]
        self.ids = {b"": 0}

    def intern(self, node):
        if node not in self.ids:
            self.ids[node] = len(self.nodes)
            self.nodes.append(node)
            self.lengths.append(len(node) if isinstance(node, bytes)
                                else sum(self.lengths[i] for i in node))
        return self.ids[node]

    def concat(self, left, right):
        if left == 0:
            return right
        if right == 0:
            return left
        return self.intern((left, right))

    def expand(self, word):
        output, stack = bytearray(), [word]
        while stack:
            node = self.nodes[stack.pop()]
            if isinstance(node, bytes):
                output.extend(node)
            else:
                stack.extend(reversed(node))
        return bytes(output)


@dataclass(frozen=True)
class Band:
    lo: int
    hi: int
    delta: int
    word: int
    steps: int = 1
    hit: bool = False


def validate_cover(bands, n, words):
    if n < 1 or not bands:
        raise ValueError("nonempty domain required")
    end = 0
    for band in bands:
        if band.lo != end or not band.lo < band.hi <= n:
            raise ValueError("source must partition domain")
        if not 0 <= band.lo + band.delta < band.hi + band.delta <= n:
            raise ValueError("image outside domain")
        if not 0 <= band.word < len(words.nodes) or band.steps < 1:
            raise ValueError("invalid word or step count")
        end = band.hi
    if end != n:
        raise ValueError("incomplete source cover")


def validate_permutation(bands, n, words):
    validate_cover(bands, n, words)
    end = 0
    for lo, hi in sorted((b.lo + b.delta, b.hi + b.delta) for b in bands):
        if lo != end:
            raise ValueError("image must partition domain")
        end = hi
    if end != n or any(b.steps != 1 or b.hit for b in bands):
        raise ValueError("expected an unmarked one-step permutation")


def anchor_partition(anchors, n):
    result, end = [], 0
    for lo, hi in anchors:
        if not end <= lo < hi <= n:
            raise ValueError("anchors must be sorted disjoint domain intervals")
        if end < lo:
            result.append((end, lo, False))
        result.append((lo, hi, True))
        end = hi
    if end < n:
        result.append((end, n, False))
    return result


def initialise(base, anchors, n, words):
    """Split one-step image bands at anchor boundaries, without row enumeration."""
    validate_permutation(base, n, words)
    partition = anchor_partition(anchors, n)
    buckets = [[] for _ in base]
    j = 0
    for lo, hi, i in sorted((b.lo + b.delta, b.hi + b.delta, i)
                            for i, b in enumerate(base)):
        b, cursor = base[i], lo
        while cursor < hi:
            _, end, hit = partition[j]
            stop = min(hi, end)
            buckets[i].append(Band(cursor - b.delta, stop - b.delta,
                                   b.delta, b.word, 1, hit))
            cursor = stop
            if cursor == end:
                j += 1
    result = [b for bucket in buckets for b in bucket]
    assert len(result) <= min(n, len(base) + len(partition) - 1)
    return result


def double(bands, horizon, n, words):
    """Freeze hits; compose only unfinished, equal-horizon, disjoint images."""
    validate_cover(bands, n, words)
    active = sorted((b.lo + b.delta, b.hi + b.delta, i)
                    for i, b in enumerate(bands) if not b.hit)
    previous_end = 0
    for lo, hi, i in active:
        if lo < previous_end or bands[i].steps != horizon:
            raise ValueError("unfinished images overlap or have unequal horizons")
        previous_end = hi
    buckets = [[b] if b.hit else [] for b in bands]
    j, pieces = 0, 0
    for lo, hi, i in active:
        b, cursor = bands[i], lo
        while bands[j].hi <= cursor:
            j += 1
        while cursor < hi:
            q = bands[j]
            stop = min(hi, q.hi)
            buckets[i].append(Band(cursor - b.delta, stop - b.delta,
                                   b.delta + q.delta,
                                   words.concat(b.word, q.word),
                                   b.steps + q.steps, q.hit))
            pieces += 1
            cursor = stop
            if cursor == q.hi:
                j += 1
    result = [b for bucket in buckets for b in bucket]
    assert pieces <= (len(active) + len(bands) - 1 if active else 0)
    assert len(result) <= min(n, 2 * len(bands) - 1)
    return result, pieces


def build(base, anchors, n, words):
    bands, horizon = initialise(base, anchors, n, words), 1
    history = [(horizon, bands, 0)]
    while horizon < n and any(not b.hit for b in bands):
        bands, pieces = double(bands, horizon, n, words)
        horizon *= 2
        history.append((horizon, bands, pieces))
    return history


def restrict(bands, anchors):
    """Restrict the final table to original anchor coordinates, without row scans."""
    ends = [b.hi for b in bands]
    result = []
    for lo, hi in anchors:
        j, cursor = bisect.bisect_right(ends, lo), lo
        while cursor < hi:
            b = bands[j]
            stop = min(hi, b.hi)
            if not b.hit:
                raise ValueError("anchor return missing")
            result.append(Band(cursor, stop, b.delta, b.word, b.steps, True))
            cursor, j = stop, j + 1
    return result


# Everything below is fixture construction or an independent row oracle.
def from_rows(p, labels, words):
    result = []
    for x, y in enumerate(p):
        b = Band(x, x + 1, y - x, words.intern(labels[x]))
        if result and (result[-1].delta, result[-1].word) == (b.delta, b.word):
            old = result.pop()
            b = Band(old.lo, b.hi, b.delta, b.word)
        result.append(b)
    return result


def intervals(mask):
    result = []
    for x, bit in enumerate(mask):
        if bit:
            if result and result[-1][1] == x:
                result[-1] = (result[-1][0], x + 1)
            else:
                result.append((x, x + 1))
    return result


def oracle(p, labels, mask, x, horizon):
    out, y = bytearray(), x
    for step in range(1, horizon + 1):
        out.extend(labels[y])
        y = p[y]
        if mask[y]:
            return y, bytes(out), step, True
    return y, bytes(out), horizon, False


def check_case(p, labels, mask):
    n, words = len(p), Words()
    base = from_rows(p, labels, words)
    anchors = intervals(mask)
    history = build(base, anchors, n, words)
    checks = 0
    for horizon, bands, _ in history:
        for b in bands:
            word = words.expand(b.word)
            for x in range(b.lo, b.hi):
                assert (x + b.delta, word, b.steps, b.hit) == oracle(
                    p, labels, mask, x, horizon)
                checks += 1
        assert len(bands) <= min(n, 1 + horizon * (len(history[0][1]) - 1))
    final = history[-1][1]
    sparse = restrict(final, anchors)
    actual = {}
    for b in sparse:
        for x in range(b.lo, b.hi):
            actual[x] = (x + b.delta, words.expand(b.word), b.steps)
    assert sorted(v[0] for v in actual.values()) == sorted(actual)
    # Every marked cycle is traversed once, in original order, with exact words.
    unseen, cycles = set(range(n)), 0
    while unseen:
        start, cycle = min(unseen), []
        y = start
        while y in unseen:
            unseen.remove(y)
            cycle.append(y)
            y = p[y]
        retained = [x for x in cycle if mask[x]]
        if not retained:
            for x in cycle:
                b = next(b for b in final if b.lo <= x < b.hi)
                assert not b.hit
            continue
        start, emitted, count, order = retained[0], bytearray(), 0, []
        y = start
        while not order or y != start:
            order.append(y)
            y, word, steps = actual[y]
            emitted.extend(word)
            count += steps
            assert len(order) <= len(retained)
        assert order == retained and count == len(cycle)
        y, expected = start, bytearray()
        for _ in cycle:
            expected.extend(labels[y])
            y = p[y]
        assert emitted == expected
        cycles += 1
    return checks, cycles, [len(b) for _, b, _ in history], len(words.nodes)


def invalid_cases():
    words = Words()
    word = words.intern(b"x")
    valid = [Band(0, 2, 0, word)]
    fixtures = [([], [], 2), ([Band(1, 2, 0, word)], [], 2),
                ([Band(0, 3, 0, word)], [], 2),
                ([Band(0, 1, 0, word), Band(1, 2, -1, word)], [], 2),
                ([Band(0, 2, 1, word)], [], 2),
                ([Band(0, 2, 0, 99)], [], 2),
                (valid, [(0, 0)], 2), (valid, [(-1, 1)], 2),
                (valid, [(0, 3)], 2), (valid, [(1, 2), (0, 1)], 2),
                (valid, [(0, 2), (1, 2)], 2), (valid, [], 0)]
    for base, anchors, n in fixtures:
        try:
            build(base, anchors, n, words)
        except ValueError:
            pass
        else:
            raise AssertionError("accepted malformed input")
    bad_states = [[Band(0, 1, 0, word), Band(1, 2, -1, word)],
                  [Band(0, 2, 0, word, 2)]]
    for bands in bad_states:
        try:
            double(bands, 1, 2, words)
        except ValueError:
            pass
        else:
            raise AssertionError("accepted invalid active state")
    return len(fixtures) + len(bad_states)


def run():
    summary = {"seed": 20261202, "exhaustive_by_n": [], "row_round_checks": 0,
               "anchored_cycles": 0, "seeded_cases": 400, "invalid_rejected": invalid_cases()}
    for n in range(1, 6):
        cases = 0
        for p in itertools.permutations(range(n)):
            for bits in itertools.product(range(2), repeat=n):
                labels = [bytes([x]) for x in bits]
                for mask in itertools.product((False, True), repeat=n):
                    checks, cycles, _, _ = check_case(p, labels, mask)
                    summary["row_round_checks"] += checks
                    summary["anchored_cycles"] += cycles
                    cases += 1
        summary["exhaustive_by_n"].append({"n": n, "cases": cases})
    rng = random.Random(summary["seed"])
    for _ in range(400):
        n = rng.randrange(1, 65)
        p = list(range(n))
        rng.shuffle(p)
        labels = [bytes(rng.randrange(4) for _ in range(rng.randrange(4))) for _ in p]
        mask = [rng.choice((False, True)) for _ in p]
        checks, cycles, _, _ = check_case(p, labels, mask)
        summary["row_round_checks"] += checks
        summary["anchored_cycles"] += cycles
    summary["rotation_families"] = []
    for n in (8, 16, 32, 64):
        p = list(range(1, n)) + [0]
        for label_kind in ("constant", "unique"):
            labels = [b"x" if label_kind == "constant" else bytes([x]) for x in p]
            for anchor_kind in ("none", "one", "all"):
                mask = [anchor_kind == "all" or (anchor_kind == "one" and x == 0)
                        for x in range(n)]
                checks, cycles, counts, nodes = check_case(p, labels, mask)
                summary["row_round_checks"] += checks
                summary["anchored_cycles"] += cycles
                if label_kind == "constant" and anchor_kind == "one":
                    assert counts == [min(n, 2**k + 1) for k in range(n.bit_length())]
                summary["rotation_families"].append(
                    {"n": n, "labels": label_kind, "anchors": anchor_kind,
                     "bands_by_round": counts, "retained_dag_nodes": nodes})
    summary["failures"] = 0
    return summary


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    encoded = json.dumps(run(), indent=2, sort_keys=True) + "\n"
    destination = Path(__file__).with_name("finite.json")
    if args.check:
        assert encoded == destination.read_text()
        print("finite.json reproduced exactly")
    else:
        print(encoded, end="")
