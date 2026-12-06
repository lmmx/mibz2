"""Bounded falsifier. Print deterministic evidence; never overwrite prior data."""

import hashlib
import itertools
import json
from pathlib import Path
import random
import resource
import subprocess
import time

from dispatch import Oracle, Shortcut, certify


def dense(p, labels, records, start, horizon):
    """Independent forward shortest-path DP on explicit orbit offsets."""
    options = [[1] for _ in p]
    for record in records:
        options[record.source].append(record.length)
    rows = [start]
    for _ in range(horizon):
        rows.append(p[rows[-1]])
    costs = [horizon + 1] * (horizon + 1)
    costs[0] = 0
    for position in range(horizon):
        for length in options[rows[position]]:
            end = min(horizon, position + length)
            costs[end] = min(costs[end], costs[position] + 1)
    return costs[-1], bytes(labels[row] for row in rows[:-1]), rows[-1]


def main():
    started = time.process_time()
    counts = dict(exhaustive_instances=0, starts=0, queries=0, consumers=0,
                  seeded_instances=0, malformed_rejections=0, bwt_instances=0)

    def case(p, labels, records, horizons, consume):
        for start in range(len(p)):
            oracle = Oracle(p, labels, start, records)
            counts['starts'] += 1
            for horizon in horizons:
                expected, word, endpoint = dense(p, labels, records, start, horizon)
                got, length, actual_endpoint = oracle.query(horizon)
                assert (got, actual_endpoint) == (expected, endpoint)
                if horizon:
                    advance = min(length, horizon)
                    row = start
                    for _ in range(advance):
                        row = p[row]
                    tail = dense(p, labels, records, row, horizon - advance)[0]
                    assert got == 1 + tail
                else:
                    assert length == 0
                counts['queries'] += 1
                if consume:
                    assert oracle.consume(horizon) == (word, endpoint, expected)
                    counts['consumers'] += 1

    for n in range(1, 5):
        for p in itertools.permutations(range(n)):
            labels = bytes(range(n))
            for choices in itertools.product((0, 2, 3, 4), repeat=n):
                records = [certify(p, labels, i, d) for i, d in enumerate(choices) if d]
                case(p, labels, records, range(2 * n + 4), n <= 3)
                counts['exhaustive_instances'] += 1

    rng = random.Random(20261202)
    for _ in range(300):
        n = rng.randint(1, 20)
        p = rng.sample(range(n), n)
        labels = bytes(rng.randrange(4) for _ in range(n))
        records = [certify(p, labels, row, length) for row in range(n)
                   for length in range(2, 9) if rng.randrange(5) == 0]
        horizons = sorted({0, 1, n, 2 * n + 1, rng.randint(0, 80)})
        case(p, labels, records, horizons, True)
        counts['seeded_instances'] += 1

    # Valid periodic cyclic BWTs: derive LF by stable sorting, invert for FL,
    # use sorted F departure labels. The rotation matrix is independent input.
    for word in (b'a', b'abab', b'abcabcabc', b'abaaba', b'aaaa', b'abac'):
        rotations = sorted(word[i:] + word[:i] for i in range(len(word)))
        last = bytes(rotation[-1] for rotation in rotations)
        first = bytes(sorted(last))
        lf_order = sorted(range(len(word)), key=lambda row: (last[row], row))
        fl = tuple(lf_order)
        records = [certify(fl, first, row, 2 + row % 4) for row in range(len(word))]
        case(fl, first, records, range(3 * len(word) + 1), True)
        counts['bwt_instances'] += 1

    invalid = [
        lambda: Oracle((), b'', 0),
        lambda: Oracle((0, 0), b'ab', 0),
        lambda: Oracle((True,), b'a', 0),
        lambda: Oracle((0,), b'', 0),
        lambda: Oracle((0,), b'a', 1),
        lambda: Oracle((0,), b'a', -1),
        lambda: Oracle((0,), b'a', True),
        lambda: Oracle((0,), b'a', 0, max_length=0),
        lambda: Oracle((0,), b'a', 0, [Shortcut(0, 0, 0, b'')]),
        lambda: Oracle((0,), b'a', 0, [Shortcut(1, 1, 0, b'a')]),
        lambda: Oracle((0,), b'a', 0, [Shortcut(0, 1, 1, b'a')]),
        lambda: Oracle((0,), b'a', 0, [Shortcut(0, 2, 0, b'ab')]),
        lambda: Oracle((0,), b'a', 0, [Shortcut(0, 2, 0, b'a')]),
        lambda: Oracle((1, 0), b'ab', 0, [Shortcut(0, 2, 1, b'ab')]),
        lambda: Oracle((0,), b'a', 0, [Shortcut(0, 33, 0, b'a' * 33)]),
        lambda: Oracle((0,), b'a', 0).query(-1),
        lambda: Oracle((0,), b'a', 0).query(1.5),
        lambda: Oracle((0,), b'a', 0).query(1, 1),
    ]
    for operation in invalid:
        try:
            operation()
        except (ValueError, MemoryError):
            counts['malformed_rejections'] += 1
        else:
            raise AssertionError('invalid fixture accepted')

    huge = []
    horizon = 10**18
    for n, length in ((1, 1), (1, 7), (3, 4), (7, 3)):
        p = tuple((row + 1) % n for row in range(n))
        labels = bytes(range(n))
        records = [certify(p, labels, row, length) for row in range(n)]
        oracle = Oracle(p, labels, 0, records)
        answer = oracle.query(horizon)
        assert answer[0] == (horizon + length - 1) // length
        assert answer[2] == horizon % n
        huge.append(dict(n=n, length=length, horizon=horizon, answer=answer,
                         matrix_products=oracle.matrix_products,
                         cached_matrices=sum(map(len, oracle.powers.values())),
                         dimension=oracle.size))

    p, labels = (1, 2, 0), b'aab'
    records = [certify(p, labels, 0, 2), certify(p, labels, 1, 3)]
    oracle = Oracle(p, labels, 0, records)
    assert oracle.query(2)[:2] == (1, 2)
    assert oracle.query(4)[:2] == (2, 1)
    k = 10**15
    assert oracle.query(3 * k + 2)[0] == k + 2
    witness = dict(permutation=p, labels=list(labels),
                   horizon2=oracle.query(2), horizon4=oracle.query(4),
                   huge_horizon=3 * k + 2, exact_cost=k + 2,
                   rounded_asymptotic_cost=k + 1)

    here = Path(__file__).parent
    hashes = {name: hashlib.sha256((here / name).read_bytes()).hexdigest()
              for name in ('dispatch.py', 'check.py', 'INVESTIGATION.md')}
    result = dict(seed=20261202, counts=counts, huge=huge, witness=witness,
                  source_sha256=hashes,
                  tested_commit=subprocess.check_output(
                      ['git', 'rev-parse', 'HEAD'], text=True).strip(),
                  failures=0)
    print(json.dumps(result, indent=2, sort_keys=True))
    cpu = time.process_time() - started
    rss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    assert cpu <= 180 and rss <= 256 * 1024, (cpu, rss)
    print(json.dumps(dict(cpu_seconds=cpu, max_rss_kib=rss)), file=__import__('sys').stderr)


if __name__ == '__main__':
    main()
