"""Deterministic finite falsifier; dense traversal appears only in the oracle."""

import hashlib
import itertools
import json
from pathlib import Path
import random
import resource
import sys
import time

from union import Edge, merge_union


def direct(p, labels, keep):
    result = {}
    for x in keep:
        row, steps, word = x, 0, b""
        while True:
            word += labels[row]
            steps += 1
            row = p[row]
            if row in keep:
                result[x] = (row, steps, word)
                break
    return result


def inputs(p, labels, a, b):
    words = {}
    maps = []
    for keep in (a, b):
        edges = {}
        for row, (target, steps, word) in direct(p, labels, keep).items():
            wid = len(words)
            words[wid] = word
            edges[row] = Edge(target, steps, wid)
        maps.append(edges)
    return *maps, words


def covered(p, union, common):
    for x in union:
        row = x
        while row not in common:
            row = p[row]
            if row == x:
                return False
    return True


def case(p, labels, a, b):
    left, right, words = inputs(p, labels, a, b)
    expected = covered(p, a | b, a & b)
    try:
        out, counts = merge_union(left, right, {k: len(v) for k, v in words.items()})
    except ValueError:
        assert not expected, (p, labels, a, b)
        return False
    assert expected
    actual = {x: (v.target, v.steps, words[v.word][:v.prefix_bytes]) for x, v in out.items()}
    oracle = direct(p, labels, a | b)
    assert actual == oracle, (p, labels, a, b, actual, oracle)
    assert counts == {"input_edges_scanned": len(a) + len(b), "output_edges": len(a | b)}
    # Every marked union row emits the same two laps, including periodic words.
    for start in out:
        x = y = start
        for _ in range(2 * len(out)):
            assert actual[x] == oracle[y]
            x, y = actual[x][0], oracle[y][0]
    return True


def masks(n):
    return [{x for x in range(n) if mask >> x & 1} for mask in range(1 << n)]


def negative_fixtures():
    def fails(a, b, lengths):
        try:
            merge_union(a, b, lengths)
        except ValueError:
            return
        raise AssertionError((a, b, lengths))

    good = {0: Edge(0, 2, 0)}
    for bad in ({-1: Edge(-1, 2, 0)}, {0: Edge(1, 2, 0)},
                {0: Edge(0, 0, 0)}, {0: Edge(0, -1, 0)},
                {0: Edge(0, True, 0)}, {0: Edge(0, 2, 9)},
                {0: Edge(False, 2, 0)}, {0: Edge(0, 2, False)}):
        fails(bad, good, {0: 3})
    fails(good, good, {0: -1})
    fails(good, good, {0: True})
    fails(good, {0: Edge(0, 3, 0)}, {0: 3})
    fails(good, {0: Edge(0, 2, 1)}, {0: 3, 1: 4})
    fails({0: Edge(1, 1, 0), 1: Edge(0, 2, 0)},
          {0: Edge(2, 1, 0), 2: Edge(0, 2, 0)}, {0: 1})
    fails({0: Edge(1, 2, 0), 1: Edge(0, 1, 1)},
          {0: Edge(2, 1, 1), 2: Edge(0, 2, 0)}, {0: 1, 1: 3})
    fails({0: Edge(0, 2, 0)}, {1: Edge(1, 2, 0)}, {0: 0})
    return 15


def counterexamples():
    # Even complete weights and words do not resolve uncovered cycle connectivity.
    p = dict(enumerate([2, 3, 0, 1]))
    q = dict(enumerate([1, 0, 3, 2]))
    labels = {i: b"" for i in range(4)}
    a, b = {0}, {1}
    assert direct(p, labels, a) == direct(q, labels, a)
    assert direct(p, labels, b) == direct(q, labels, b)
    assert direct(p, labels, a | b) != direct(q, labels, a | b)
    # With overlap but no step counts, empty words leave interleaving ambiguous.
    p = dict(enumerate([1, 2, 3, 0]))
    q = dict(enumerate([2, 3, 1, 0]))
    a, b = {0, 1, 3}, {0, 2, 3}
    strip = lambda m: {x: (t, w) for x, (t, _, w) in m.items()}
    assert strip(direct(p, labels, a)) == strip(direct(q, labels, a))
    assert strip(direct(p, labels, b)) == strip(direct(q, labels, b))
    assert direct(p, labels, a | b) != direct(q, labels, a | b)
    return {"uncovered_cycle_rows": 4, "unweighted_interleaving_rows": 4}


def symbolic():
    huge = 10**100
    a = {0: Edge(0, huge, 0)}
    b = {0: Edge(7, huge - 1, 1), 7: Edge(0, 1, 2)}
    out, counts = merge_union(a, b, {0: huge**2, 1: huge**2 - 3, 2: 3})
    assert out[0].steps == huge - 1 and out[0].prefix_bytes == huge**2 - 3
    assert out[7].steps == 1 and out[7].prefix_bytes == 3
    assert counts == {"input_edges_scanned": 3, "output_edges": 2}
    return {"step_decimal_digits": 101, "word_decimal_digits": 201, **counts}


def main():
    start = time.process_time()
    total = accepted = 0
    for n in range(1, 5):
        labelings = itertools.product((b"", b"a", b"bc"), repeat=n) if n <= 3 else [(b"", b"a", b"bc", b"a")]
        labelings = list(labelings)
        for perm in itertools.permutations(range(n)):
            p = dict(enumerate(perm))
            for labels in labelings:
                labels = dict(enumerate(labels))
                for a in masks(n):
                    for b in masks(n):
                        accepted += case(p, labels, a, b)
                        total += 1
    rng = random.Random(2026120204)
    for _ in range(1000):
        n = rng.randint(1, 96)
        ids = sorted(rng.sample(range(10000), n))
        targets = ids[:]
        rng.shuffle(targets)
        p = dict(zip(ids, targets))
        labels = {x: rng.choice((b"", b"a", b"bc", b"abcde")) for x in ids}
        a = {x for x in ids if rng.randrange(2)}
        b = {x for x in ids if rng.randrange(2)}
        accepted += case(p, labels, a, b)
    result = {
        "exhaustive_cases": total, "seeded_cases": 1000,
        "accepted_cases": accepted, "coverage_rejections": total + 1000 - accepted,
        "invalid_fixtures": negative_fixtures(), "counterexamples": counterexamples(),
        "symbolic": symbolic(), "seed": 2026120204, "failures": 0,
        "code_sha256": {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in (Path(__file__), Path(__file__).with_name("union.py"))},
        "cpu_seconds": round(time.process_time() - start, 6),
        "max_rss_kib": resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
    }
    assert result["cpu_seconds"] < 180 and result["max_rss_kib"] < 256 * 1024
    if len(sys.argv) > 1:
        target = Path(sys.argv[1])
        with target.open("x") as output:
            output.write(json.dumps(result, indent=2, sort_keys=True) + "\n")
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
