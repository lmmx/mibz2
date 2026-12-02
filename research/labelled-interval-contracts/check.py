#!/usr/bin/env python3
"""Independent explicit-row conformance and the named application adapter."""

import ast
import hashlib
import itertools
import json
import random
from dataclasses import asdict
from pathlib import Path

from first_return import Band, Domain, Words, first_return, query, sparse
from top3gram import column_map, construct, replay, top_interval


ROOT = Path(__file__).resolve().parent


def oracle(p, labels, anchors):
    result, steps = {}, 0
    for start in sorted(anchors):
        row, word = start, bytearray()
        while True:
            word.extend(labels[row])
            row = p[row]
            steps += 1
            if row in anchors:
                result[start] = (row, bytes(word))
                break
    return result, steps


def cycle_lists(p):
    unseen, result = set(p), []
    while unseen:
        start, cycle = min(unseen), []
        row = start
        while row in unseen:
            unseen.remove(row)
            cycle.append(row)
            row = p[row]
        assert row == start
        result.append(cycle)
    return result


def check_case(coords, targets, labels, chosen, n):
    p, lab = dict(zip(coords, targets)), dict(zip(coords, labels))
    words = Words()
    domain = Domain(n, sparse.cover((x, x + 1) for x in coords))
    anchors = Domain(n, sparse.cover((x, x + 1) for x in sorted(chosen)))
    bands = sparse.from_rows(coords, targets, labels, words)
    result, counts = first_return(bands, domain, anchors, words)
    expected, steps = oracle(p, lab, chosen)
    starts = [b.lo for b in result]
    actual = {x: query(result, starts, x, words) for x in chosen}
    assert actual == expected
    assert counts.weighted_steps == steps
    expected_cycles = []
    for cycle in cycle_lists(p):
        filtered = [x for x in cycle if x in chosen]
        if filtered:
            offset = filtered.index(min(filtered))
            expected_cycles.append(filtered[offset:] + filtered[:offset])
    assert cycle_lists({x: target for x, (target, _) in actual.items()}) == sorted(expected_cycles)
    # Existing rank adapters must accept the resulting first-return permutation.
    compact = sparse.compress(result, anchors, words)
    lifted = sparse.lift(compact, anchors, words)
    assert sparse.rows(lifted, words) == expected
    return counts, len(result), len(words.nodes)


def finite():
    totals = {}
    for n in range(1, 6):
        count = 0
        for p in itertools.permutations(range(n)):
            for values in itertools.product((b"a", b"b"), repeat=n):
                for mask in range(1, 1 << n):
                    chosen = {x for x in range(n) if mask >> x & 1}
                    check_case(list(range(n)), p, values, chosen, n)
                    count += 1
        totals[str(n)] = count
    return totals


def seeded():
    rng = random.Random(20261202)
    for _ in range(1000):
        n = rng.randrange(1, 65)
        coords = sorted(rng.sample(range(n), rng.randrange(1, n + 1)))
        targets = rng.sample(coords, len(coords))
        labels = [rng.choice((b"", b"a", b"bc", b"\x00\xff\x01")) for _ in coords]
        chosen = set(rng.sample(coords, rng.randrange(1, len(coords) + 1)))
        check_case(coords, targets, labels, chosen, n)
    return 1000


def consumer():
    cases, outside, multicycle = 0, 0, 0
    for n in range(1, 8):
        for column in itertools.product((0, 1), repeat=n):
            fl, labels = column_map(column)
            # Independently construct LF by occurrence counting, then invert it.
            positions = [sum(c < value for c in column) for value in column]
            lf = [positions[x] + column[:x].count(column[x]) for x in range(n)]
            assert all(fl[lf[x]] == x for x in range(n))
            keys = [b"".join(labels[y] for y in (x, fl[x], fl[fl[x]])) for x in range(n)]
            assert keys == sorted(keys)
            unique = sorted(set(keys))
            best_key = max(unique, key=lambda key: keys.count(key))
            wanted_interval = (keys.index(best_key), keys.index(best_key) + keys.count(best_key))
            assert top_interval(fl, labels) == wanted_interval
            for mark in range(n):
                bands, anchors, words, _, interval = construct(column, mark)
                chosen = {x for lo, hi in anchors.intervals for x in range(lo, hi)}
                expected, _ = oracle(dict(enumerate(fl)), dict(enumerate(labels)), chosen)
                assert sparse.rows(bands, words) == expected
                row, decoded = mark, bytearray()
                for _ in range(n):
                    decoded.extend(labels[row])
                    row = fl[row]
                assert replay(bands, words, mark, n) == bytes(decoded)
                cases += 1
                outside += not interval[0] <= mark < interval[1]
                multicycle += len(cycle_lists(dict(enumerate(fl)))) > 1
    return {"cases": cases, "mark_outside_top_interval": outside, "multicycle_cases": multicycle}


def invalid():
    count = sparse.invalid_cases()
    words = Words()
    full, gap = Domain(4, [(0, 4)]), Domain(4, [(0, 1), (3, 4)])
    identity = [Band(0, 4, 0, 0)]
    cases = [
        lambda: first_return([], full, full, words),
        lambda: first_return([Band(0, 4, 1, 0)], full, full, words),
        lambda: first_return([Band(0, 4, 0, 99)], full, full, words),
        lambda: first_return(identity, full, Domain(5, [(0, 4)]), words),
        lambda: first_return([Band(0, 1, 0, 0), Band(3, 4, 0, 0)], gap, full, words),
        lambda: first_return([Band(0, 1, 0, 0), Band(3, 4, 0, 0)], gap, Domain(4, [(1, 2)]), words),
        lambda: query([Band(1, 2, 0, 0)], [1], 0, words),
        lambda: query([Band(1, 2, 0, 0)], [1], 2, words),
        lambda: construct([], 0),
        lambda: construct([0], 1),
        lambda: replay(identity, words, 0, 4),
    ]
    for case in cases:
        try:
            case()
        except ValueError:
            count += 1
            continue
        raise AssertionError("invalid input accepted")
    return count


def structural_examples():
    examples = {}
    for name, n, p, labels, chosen in [
        ("rotation_one_anchor", 1024, list(range(1, 1024)) + [0], [b"a"] * 1024, {0}),
        ("rotation_full_anchor", 1024, list(range(1, 1024)) + [0], [b"a"] * 1024, set(range(1024))),
        ("missed_cycle", 8, [1, 2, 3, 0, 5, 6, 7, 4], [b"a", b"bc"] * 4, {1, 3}),
        ("empty_words", 4, [1, 2, 3, 0], [b""] * 4, {0, 2}),
    ]:
        counts, records, nodes = check_case(list(range(n)), p, labels, chosen, n)
        examples[name] = {**asdict(counts), "return_records": records, "retained_word_nodes": nodes}
    tree = ast.parse((ROOT / "first_return.py").read_text())
    operation = next(node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name == "first_return")
    assert not any(isinstance(node, ast.Call) and isinstance(node.func, ast.Name)
                   and node.func.id in {"range", "rows", "from_rows"} for node in ast.walk(operation))
    return examples


def main():
    result = {
        "finite": finite(), "seeded": seeded(), "consumer": consumer(),
        "invalid_rejected": invalid(), "examples": structural_examples(), "failures": 0,
        "source_sha256": {
            path.name if path.parent == ROOT else str(path.relative_to(ROOT.parents[1])):
            hashlib.sha256(path.read_bytes()).hexdigest()
            for path in [ROOT / "first_return.py", ROOT / "top3gram.py", ROOT / "check.py",
                         ROOT.parents[0] / "permutation-product-probes/sparse-labelled-coordinates/check.py"]
        },
    }
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
