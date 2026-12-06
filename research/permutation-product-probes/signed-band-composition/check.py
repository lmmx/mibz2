"""Deterministic finite falsifier. Run from any working directory."""

import hashlib
import itertools
import json
import pathlib
import resource
import time

from bands import Band, compose, from_dense, query, validate

ROOT = pathlib.Path(__file__).resolve().parent


def test_composition(p, u, a, q, v, b):
    n = len(p)
    result = compose(n, a, b)
    common = len({hi for _, hi in (x.image() for x in a) if hi < n}
                 & {x.hi for x in b if x.hi < n})
    assert len(result) == len(a) + len(b) - 1 - common
    assert len(result) <= min(n, len(a) + len(b) - 1)
    for x in range(n):
        assert query(result, x) == (q[p[x]], u[x] + v[p[x]])
    return sum(x.sign == -1 and x.hi - x.lo > 1 for x in result)


def bwt_map(last):
    # Inverse stable rank map: FL[j] is the original row of the jth sorted byte.
    p = tuple(sorted(range(len(last)), key=lambda i: (last[i], i)))
    f = tuple(last[i] for i in p)
    return p, f


def assert_word_order(rows):
    previous = {}
    for x, y, word in rows:
        if word in previous:
            old_x, old_y = previous[word]
            assert old_x < x and old_y < y, (rows, word)
        previous[word] = (x, y)


def cycle_list(p):
    unseen = set(range(len(p)))
    cycles = []
    while unseen:
        start = min(unseen)
        cycle, x = [], start
        while x in unseen:
            unseen.remove(x)
            cycle.append(x)
            x = p[x]
        assert x == start
        cycles.append(cycle)
    return cycles


def main():
    resource.setrlimit(resource.RLIMIT_CPU, (600, 600))
    resource.setrlimit(resource.RLIMIT_AS, (512 * 1024**2, 512 * 1024**2))
    started = time.process_time()
    counts = dict(composition_pairs=0, reflected_output_bands=0,
                  singleton_orientation_pairs=0, bwt_columns=0,
                  bwt_power_maps=0, bwt_power_queries=0, return_maps=0,
                  return_queries=0, anchor_cycle_checks=0, invalid_rejected=0)
    for n in range(1, 5):
        cases = []
        for p in itertools.permutations(range(n)):
            for labels in itertools.product(range(2), repeat=n):
                u = tuple((c,) for c in labels)
                cases.append((p, u, from_dense(p, u)))
        for p, u, a in cases:
            for q, v, b in cases:
                counts["reflected_output_bands"] += test_composition(p, u, a, q, v, b)
                counts["composition_pairs"] += 1
    # Every orientation of each singleton, independently on both inputs.
    # Empty and two-byte words make accidental word reversal observable.
    for n in range(1, 4):
        cases = []
        for p in itertools.permutations(range(n)):
            for signs in itertools.product((-1, 1), repeat=n):
                u = tuple(() if x % 2 == 0 else (x, x + 1) for x in range(n))
                a = [Band(x, x + 1, signs[x], p[x] - signs[x] * x, u[x])
                     for x in range(n)]
                cases.append((p, u, a))
        for p, u, a in cases:
            for q, v, b in cases:
                test_composition(p, u, a, q, v, b)
                counts["singleton_orientation_pairs"] += 1
    # Non-singleton reflected pieces with non-palindromic words.
    p = (3, 2, 1, 0)
    a = [Band(0, 4, -1, 3, (1, 2))]
    b = [Band(0, 2, 1, 2, (3, 4)), Band(2, 4, 1, -2, ())]
    test_composition(p, ((1, 2),) * 4, a, (2, 3, 0, 1),
                     ((3, 4), (3, 4), (), ()), b)

    for alphabet, max_n, anchor_n in ((2, 8, 6), (3, 6, 5)):
        for n in range(1, max_n + 1):
            for last in itertools.product(range(alphabet), repeat=n):
                p, f = bwt_map(last)
                counts["bwt_columns"] += 1
                y = list(range(n))
                words = [() for _ in range(n)]
                for _k in range(1, 2 * n + 1):
                    for x in range(n):
                        words[x] += (f[y[x]],)
                        y[x] = p[y[x]]
                    assert_word_order(list(zip(range(n), y, words)))
                    signed = from_dense(y, words)
                    ordinary = from_dense(y, words, signed=False)
                    assert signed == ordinary
                    counts["bwt_power_maps"] += 1
                    counts["bwt_power_queries"] += n
                if n > anchor_n:
                    continue
                cycles = cycle_list(p)
                for mask in range(1, 1 << n):
                    anchors = {x for x in range(n) if mask & (1 << x)}
                    rows = []
                    for start in sorted(anchors):
                        word, y = (), start
                        for _ in range(n):
                            word += (f[y],)
                            y = p[y]
                            if y in anchors:
                                break
                        else:
                            raise AssertionError("return did not terminate")
                        rows.append((start, y, word))
                    assert_word_order(rows)
                    assert {y for _, y, _ in rows} == anchors
                    returns = {x: y for x, y, _ in rows}
                    for cycle in cycles:
                        selected = [x for x in cycle if x in anchors]
                        for i, x in enumerate(selected):
                            assert returns[x] == selected[(i + 1) % len(selected)]
                        counts["anchor_cycle_checks"] += 1
                    counts["return_maps"] += 1
                    counts["return_queries"] += len(rows)

    invalid = [
        (0, []), (2, []), (2, [Band(1, 2, 1, 0, ())]),
        (2, [Band(0, 0, 1, 0, ()), Band(0, 2, 1, 0, ())]),
        (2, [Band(0, 2, 0, 0, ())]),
        (2, [Band(0, 2, -1, 0, ())]),
        (2, [Band(0, 1, 1, 0, ()), Band(1, 2, 1, -1, ())]),
        (2, [Band(0, 2, 1, 1, ())]),
        (2, [Band(0, 2, 1, 0, (256,))]),
        (2, [Band(0, 2, 1, 0, [0])]),
        (2, [Band(0, 2, True, 0, ())]),
        (2, [Band(0, 1.5, 1, 0, ()), Band(1.5, 2, 1, 0, ())]),
    ]
    for n, bands in invalid:
        try:
            validate(n, bands)
        except ValueError:
            counts["invalid_rejected"] += 1
        else:
            raise AssertionError((n, bands))
    witnesses = []
    for n in (2, 4, 8, 16, 32, 64):
        p = tuple(reversed(range(n)))
        words = [(0,)] * n
        signed = from_dense(p, words)
        ordinary = from_dense(p, words, signed=False)
        assert len(signed) == 1 and len(ordinary) == n
        witnesses.append(dict(n=n, signed_bands=1, translation_bands=n))
    # Dropping words really can reveal a reflection in a valid stable FL map.
    p, f = bwt_map((1, 0))
    assert p == (1, 0) and f == (0, 1)
    assert len(from_dense(p, [()] * 2)) == 1
    assert len(from_dense(p, [(x,) for x in f])) == 2
    result = dict(status="PASS", failures=0, counts=counts,
                  generic_reflection_witnesses=witnesses,
                  unlabelled_bwt_escape=dict(L=[1, 0], FL=list(p), F=list(f)),
                  checker_sha256=hashlib.sha256(pathlib.Path(__file__).read_bytes()).hexdigest(),
                  implementation_sha256=hashlib.sha256((ROOT / "bands.py").read_bytes()).hexdigest(),
                  cpu_seconds=round(time.process_time() - started, 3),
                  max_rss_kib=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
