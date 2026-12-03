"""Independent dense differential falsifier; dense work is test scaffolding."""

import hashlib
import itertools
import json
import math
from pathlib import Path
import random
import sys

from conjugacy import Band, ChainLimit, Label, MultiCycle, build, chain_count

ROOT = Path(__file__).resolve().parent
COUNTS = dict(permutations=0, single_cycles=0, multicycle_rejections=0,
              rank_phases=0, power_queries=0, labelled_queries=0,
              rejected_bad_candidates=0, nonunit_rotations=0,
              structured_cases=0, malformed_rejections=0)


def bands_of(p):
    result = []
    for i, target in enumerate(p):
        d = target - i
        if result and result[-1].delta == d:
            old = result.pop()
            result.append(Band(old.lo, i + 1, d))
        else:
            result.append(Band(i, i + 1, d))
    return tuple(result)


def cycle_from(p, start=0):
    rows, x = [], start
    while x not in rows:
        rows.append(x)
        x = p[x]
    assert x == start
    return rows


def check_permutation(p, phases=True):
    n, bands = len(p), bands_of(p)
    cycle = cycle_from(p)
    COUNTS['permutations'] += 1
    if len(cycle) != n:
        try:
            build(n, bands)
        except MultiCycle:
            COUNTS['multicycle_rejections'] += 1
            return
        raise AssertionError('multicycle accepted')
    COUNTS['single_cycles'] += 1
    ranker = build(n, bands)
    expected_k = 1 + sum(p[x] != x + 1 for x in range(n - 1))
    assert len(ranker.q) == expected_k == ranker.endpoint_queries
    assert ranker.rank(n - 1) == n - 1
    assert ranker.rank(p[n - 1]) == 0
    assert ranker.certify(ranker.q)
    if phases:
        phase_counts = []
        base_rank = [cycle.index(x) for x in range(n)]
        for phase in range(n):
            q = [(v + phase) % n for v in base_rank]
            phase_counts.append(len(bands_of(q)))
            assert ranker.certify(bands_of(q))
            wrap = q.index(n - 1)
            extra = int(wrap < n - 1 and p[wrap] == wrap + 1)
            assert len(bands_of(q)) == expected_k + extra
            COUNTS['rank_phases'] += 1
        assert min(phase_counts) == expected_k
        # Independently enumerate every candidate bijection for n<=4.
        if n <= 4:
            for candidate in itertools.permutations(range(n)):
                good = all(candidate[p[x]] == (candidate[x] + 1) % n
                           for x in range(n))
                assert ranker.certify(bands_of(candidate)) == good
                COUNTS['rejected_bad_candidates'] += int(not good)
    words = [b'', b'a', b'bc', b'a', bytes([0, 255])]
    labels = [Label(x, x + 1, words[x % len(words)]) for x in range(n)]
    transported = ranker.transport(labels)
    assert transported.raw_pieces <= len(ranker.q) + len(labels) - 1
    for start in range(n):
        orbit = cycle_from(p, start)
        for exponent in (-n - 1, -1, 0, 1, n - 1, n, n + 2):
            assert ranker.power(start, exponent) == orbit[exponent % n]
            COUNTS['power_queries'] += 1
        for length in (0, 1, n, n + 3):
            endpoint, emitted = transported.emit(start, length)
            oracle = b''.join(labels[orbit[i % n]].word for i in range(length))
            assert endpoint == orbit[length % n] and emitted == oracle
            COUNTS['labelled_queries'] += 1


def must_reject(action, exc=ValueError):
    try:
        action()
    except exc:
        COUNTS['malformed_rejections'] += 1
    else:
        raise AssertionError('invalid input accepted')


def main():
    for n in range(1, 8):
        for p in itertools.permutations(range(n)):
            check_permutation(p)
    rng = random.Random(202612025)
    for _ in range(300):
        n = rng.randrange(1, 81)
        p = list(range(n))
        rng.shuffle(p)
        check_permutation(p)
    for _ in range(100):
        # Shuffle a bounded set of consecutive chains into one cycle.
        n = rng.randrange(5, 100)
        cuts = [0] + sorted(rng.sample(range(1, n), rng.randrange(1, min(n, 12)))) + [n]
        order = list(range(len(cuts) - 1))
        rng.shuffle(order)
        orbit = [x for i in order for x in range(cuts[i], cuts[i + 1])]
        p = [None] * n
        for i, x in enumerate(orbit):
            p[x] = orbit[(i + 1) % n]
        check_permutation(p)
        COUNTS['structured_cases'] += 1
    for n in range(3, 102):
        for s in range(2, n):
            if math.gcd(s, n) == 1:
                p = tuple((x + s) % n for x in range(n))
                assert len(bands_of(p)) == 2
                ranker = build(n, bands_of(p))
                assert len(ranker.q) == n
                COUNTS['nonunit_rotations'] += 1
    small = build(3, bands_of((1, 2, 0)))
    for n, bands in [(0, []), (True, [Band(0, 1, 0)]), (2, []),
                     (2, [Band(1, 2, 0)]), (2, [Band(0, 1, 0)]),
                     (2, [Band(0, 0, 0), Band(0, 2, 0)]),
                     (2, [Band(0, 2, 1)]),
                     (2, [Band(0, 1, 1), Band(1, 2, 0)]),
                     (2, [Band(0, 2, 0.0)]),
                     (2, [Band(0, 1, 0), Band(0, 2, 0)])]:
        must_reject(lambda: build(n, bands))
    for cap in (0, -1, False, 1.5):
        must_reject(lambda: build(1, [Band(0, 1, 0)], cap))
    must_reject(lambda: build(3, bands_of((2, 0, 1)), 2), ChainLimit)
    for x in (-1, 3, True, 1.5):
        must_reject(lambda: small.rank(x))
        must_reject(lambda: small.unrank(x))
    must_reject(lambda: small.power(0, 1.5))
    for labels in ([], [Label(0, 2, b'a')], [Label(0, 3, 'a')],
                   [Label(0, 2, b'a'), Label(1, 3, b'b')]):
        must_reject(lambda: small.transport(labels))
    emitter = small.transport([Label(0, 3, b'ab')])
    for length in (-1, True, 1.5):
        must_reject(lambda: emitter.emit(0, length))
    for cap in (-1, True, 1.5):
        must_reject(lambda: emitter.emit(0, 1, cap))
    must_reject(lambda: emitter.emit(0, 2, 3))
    must_reject(lambda: small.certify([Band(0, 3, 1)]))

    n, a, b = 10**12 + 1, 200_000_000_000, 700_000_000_000
    huge_bands = (Band(0, a - 1, 1), Band(a - 1, a, b - a + 1),
                  Band(a, b - 1, 1), Band(b - 1, b, 1 - b),
                  Band(b, n - 1, 1), Band(n - 1, n, a - n + 1))
    huge = build(n, huge_bands, 3)
    assert len(huge.q) == huge.endpoint_queries == 3
    expected = (Band(0, a, b - a), Band(a, b, -a), Band(b, n, 0))
    assert huge.q == expected
    for start in (0, a - 1, a, b - 1, b, n - 1):
        for exponent in (-10**30, -1, 0, 1, n, 10**30 + 7):
            y = next(start + r.delta for r in expected if r.lo <= start < r.hi)
            target = (y + exponent) % n
            oracle = next(target - r.delta for r in expected
                          if r.lo + r.delta <= target < r.hi + r.delta)
            assert huge.power(start, exponent) == oracle
    # Three label ranges are transported without visiting trillion-row interiors.
    labels = [Label(0, a, b'A'), Label(a, b, b''), Label(b, n, b'BC')]
    emitted = huge.transport(labels)
    assert emitted.raw_pieces == 3
    assert emitted.emit(a, b - a + 3) == (3, b'AAA')
    rotation2 = [Band(0, n - 2, 2), Band(n - 2, n, 2 - n)]
    assert chain_count(n, rotation2) == n
    must_reject(lambda: build(n, rotation2, 3), ChainLimit)
    # Empty payloads still support step counts beyond Python's repeat index.
    immense = 10**30
    empty_ranker = build(immense, [Band(0, immense - 1, 1),
                                   Band(immense - 1, immense, 1 - immense)])
    assert empty_ranker.transport([Label(0, immense, b'')]).emit(0, immense) == (0, b'')
    # Redundant input cuts must not change the optimum.
    noncanonical = build(5, [Band(x, x + 1, 1 if x < 4 else -4) for x in range(5)])
    assert noncanonical.q == (Band(0, 5, 0),)
    manifest = {name: hashlib.sha256((ROOT / name).read_bytes()).hexdigest()
                for name in ('conjugacy.py', 'check.py', 'INVESTIGATION.md')}
    result = dict(seed=202612025, counts=COUNTS, failures=0, source_sha256=manifest,
                  huge=dict(n=n, input_bands=len(huge_bands), chains=len(huge.q),
                            endpoint_queries=huge.endpoint_queries,
                            transported_label_pieces=emitted.raw_pieces,
                            nonunit_rotation_required_chains=n,
                            empty_original_steps=immense))
    encoded = json.dumps(result, indent=2, sort_keys=True) + '\n'
    if '--check' in sys.argv:
        assert encoded == (ROOT / 'data/finite.json').read_text()
        print('exact finite result reproduced')
    else:
        print(encoded, end='')


if __name__ == '__main__':
    main()
