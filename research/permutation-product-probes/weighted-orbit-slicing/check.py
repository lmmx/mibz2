#!/usr/bin/env python3
"""Independent dense oracles and structural guards; no timing comparisons."""

import bisect
import hashlib
import importlib.util
import itertools
import json
import pathlib
import random
import subprocess
import sys

from locator import Band, Location, Locator, from_rows, validate

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
COUNTS = dict(exhaustive_inputs=0, finite_traces=0, boundaries=0,
              slice_queries=0, emitted_bytes=0, random_inputs=0,
              invalid_refusals=0, max_lookup_bound_slack=0)


def dense(permutation, words, row, visits):
    prefixes, rows, parts = [0], [row], []
    for _ in range(visits):
        parts.append(words[row])
        prefixes.append(prefixes[-1] + len(words[row]))
        row = permutation[row]
        rows.append(row)
    return prefixes, rows, b"".join(parts)


def check_slice(locator, words, row, visits, begin, end, expected):
    chunks = list(locator.chunks(row, visits, begin, end))
    actual = b"".join(words[r][lo:hi] for r, lo, hi in chunks)
    assert actual == expected[begin:end], (row, visits, begin, end)
    assert all(0 <= lo < hi <= len(words[r]) for r, lo, hi in chunks)
    COUNTS["slice_queries"] += 1
    COUNTS["emitted_bytes"] += len(actual)


def check_trace(locator, permutation, words, row, visits, exhaustive=True, rng=None):
    prefix, rows, output = dense(permutation, words, row, visits)
    assert locator.advance(row, visits) == (rows[-1], len(output))
    offsets = range(len(output) + 1) if exhaustive else sorted(
        {0, len(output), *(rng.randrange(len(output) + 1) for _ in range(12))})
    for q in offsets:
        before = locator.lookups
        actual = locator.locate(row, visits, q)
        used = locator.lookups - before
        assert used <= 2 * visits.bit_length() + 1
        COUNTS["max_lookup_bound_slack"] = max(
            COUNTS["max_lookup_bound_slack"], 2 * visits.bit_length() + 1 - used)
        i = bisect.bisect_right(prefix, q) - 1
        expected = Location(i, rows[i], 0 if i == visits else q - prefix[i])
        assert actual == expected, (permutation, words, row, visits, q, actual, expected)
        COUNTS["boundaries"] += 1
        if q < len(output):
            check_slice(locator, words, row, visits, q, q + 1, output)
    intervals = {(0, len(output)), (0, 0), (len(output), len(output)),
                 (len(output) // 3, 2 * len(output) // 3)}
    if len(permutation) <= 3 and exhaustive:
        intervals.update((a, b) for a in range(len(output) + 1)
                         for b in range(a, len(output) + 1))
    elif rng:
        for _ in range(12):
            a, b = sorted((rng.randrange(len(output) + 1), rng.randrange(len(output) + 1)))
            intervals.add((a, b))
    for a, b in intervals:
        check_slice(locator, words, row, visits, a, b, output)
    COUNTS["finite_traces"] += 1


def exhaustive():
    for n in range(1, 5):
        for permutation in itertools.permutations(range(n)):
            for weights in itertools.product(range(3), repeat=n):
                words = tuple(bytes([65 + i]) * w for i, w in enumerate(weights))
                locator = Locator(from_rows(permutation, weights), n, 2 * n + 1)
                for row in range(n):
                    for visits in range(2 * n + 2):
                        check_trace(locator, permutation, words, row, visits)
                COUNTS["exhaustive_inputs"] += 1


def random_cases():
    rng = random.Random(812731)
    for _ in range(500):
        n = rng.randint(1, 32)
        permutation = list(range(n))
        rng.shuffle(permutation)
        words = tuple(bytes(rng.randrange(256) for _ in range(rng.randrange(21)))
                      for _ in range(n))
        visits = rng.randrange(4 * n + 1)
        locator = Locator(from_rows(permutation, tuple(map(len, words))), n, visits)
        check_trace(locator, permutation, words, rng.randrange(n), visits, False, rng)
        COUNTS["random_inputs"] += 1


def invalid_cases():
    good = (Band(0, 2, 0, 1),)
    locator = Locator(good, 2, 5)
    cases = [lambda: Locator((), 0, 0),
             lambda: Locator((Band(1, 2, 0, 1),), 2, 0),
             lambda: Locator((Band(0, 2, 1, 1),), 2, 0),
             lambda: Locator((Band(0, 1, 1, 1), Band(1, 2, 0, 1)), 2, 0),
             lambda: Locator((Band(0, 2, 0, -1),), 2, 0),
             lambda: Locator((Band(0, 2, 0, True),), 2, 0),
             lambda: Locator(good, 2, -1),
             lambda: from_rows((0,), ()),
             lambda: locator.locate(-1, 2, 0),
             lambda: locator.locate(2, 2, 0),
             lambda: locator.locate(0, 6, 0),
             lambda: locator.locate(0, 2, -1),
             lambda: locator.locate(0, 2, 3),
             lambda: locator.locate(0, 2, True),
             lambda: list(locator.chunks(0, 2, 2, 1)),
             lambda: list(locator.chunks(0, 2, 0, 3))]
    for action in cases:
        try:
            action()
        except ValueError:
            COUNTS["invalid_refusals"] += 1
        else:
            raise AssertionError("invalid input accepted")


def structural():
    path = HERE.parent / "labelled-band-composition" / "check.py"
    spec = importlib.util.spec_from_file_location("labelled_reference", path)
    labelled = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = labelled
    spec.loader.exec_module(labelled)
    records = []
    for n in range(2, 65):
        permutation = tuple((x + 1) % n for x in range(n))
        for name, labels in (
            ("equal_length_distinct_label", (b"a",) * (n - 1) + (b"b",)),
            ("all_empty", (b"",) * n),
            ("unequal_length_runs", (b"",) * (n // 2) + (b"abc",) * (n - n // 2)),
        ):
            arena = labelled.Words()
            full = labelled.from_rows(permutation, labels, arena)
            locator = Locator(from_rows(permutation, tuple(map(len, labels))), n, 2 * n)
            for j, weighted in enumerate(locator.tables):
                if j:
                    full = labelled.compose(full, full, n, arena)
                # Compare every weighted destination and sum with independently expanded words.
                for b in weighted:
                    for row in range(b.lo, b.hi):
                        f = next(x for x in full if x.lo <= row < x.hi)
                        assert (row + b.delta, b.weight) == (row + f.delta, len(arena.expand(f.word)))
                if name == "equal_length_distinct_label":
                    assert len(weighted) == (1 if (1 << j) % n == 0 else 2)
                if n in (8, 32, 64):
                    records.append(dict(n=n, family=name, visits=1 << j,
                                        weighted_bands=len(weighted), full_raw_bands=len(full)))
    # A singleton-run zero plateau cannot force the query to walk the empty rows.
    n, horizon = 257, 1 << 40
    permutation = tuple((x + 1) % n for x in range(n))
    weights = (0,) * (n - 1) + (10**12,)
    locator = Locator(from_rows(permutation, weights), n, horizon)
    cycles, remainder = divmod(horizon, n)
    assert locator.advance(0, horizon) == (remainder, cycles * 10**12)
    large = []
    for q in (0, 10**12 - 1, 10**12, cycles * 10**12 - 1, cycles * 10**12):
        before = locator.lookups
        at = locator.locate(0, horizon, q)
        if q == cycles * 10**12:
            expected = Location(horizon, remainder, 0)
        else:
            k, off = divmod(q, 10**12)
            expected = Location(k * n + n - 1, n - 1, off)
        assert at == expected
        large.append(dict(offset=q, visits=at.visits, row=at.row,
                          inner=at.offset, table_lookups=locator.lookups - before))
    # Equal weights do not certify equal emitted labels.
    assert from_rows((0, 1), (1, 1)) == (Band(0, 2, 0, 1),)
    assert b"a" != b"b"
    return dict(rotation=records, zero_plateau=dict(
        n=n, horizon=horizon, base_label_length=10**12,
        total_weight=cycles * 10**12, table_bands=[len(t) for t in locator.tables],
        queries=large), equal_weight_emission_counterexample="identity rows 0/1 emit a/b")


def main():
    exhaustive()
    random_cases()
    invalid_cases()
    result = dict(counts=COUNTS, structural=structural(), failures=0,
                  seed=812731, registration_commit="9935780f",
                  source_sha256={p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                                 for p in (HERE / "locator.py", HERE / "check.py")},
                  source_commit=subprocess.check_output(
                      ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip())
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
