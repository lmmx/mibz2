"""Exhaustive dense oracles, existing labelled consumer, and symbolic witness."""

import importlib.util
import json
import sys
from collections import Counter
from pathlib import Path

from anchors import AnchorSet, construct, minimum_components, optimum

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "labelled-interval-contracts/first_return.py"
spec = importlib.util.spec_from_file_location("labelled_first_return", SOURCE)
reference = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = reference
spec.loader.exec_module(reference)


def intervals(rows):
    result = []
    for row in sorted(rows):
        if result and result[-1][1] == row:
            result[-1] = (result[-1][0], row + 1)
        else:
            result.append((row, row + 1))
    return tuple(result)


def dense(n, chosen, row, labels=None):
    dest, steps, word = row, 0, bytearray()
    while True:
        if labels is not None:
            word.extend(labels[dest])
        dest = (dest + 1) % n
        steps += 1
        if dest in chosen:
            return dest, steps, bytes(word)


def main():
    groups = {}
    counts = Counter()
    for n in range(1, 13):
        for mask in range(1, 1 << n):
            chosen = {i for i in range(n) if mask & (1 << i)}
            anchors = AnchorSet(n, intervals(chosen))
            times = []
            for row in chosen:
                target, steps, _ = dense(n, chosen, row)
                assert anchors.next_return(row) == (target, steps)
                times.append(steps)
                counts["return_queries"] += 1
            assert anchors.histogram() == dict(sorted(Counter(times).items()))
            assert sum(times) == n
            key = n, len(chosen), anchors.components
            observed = max(times), sum(t * t for t in times)
            if key not in groups:
                groups[key] = [observed[0], observed[1], observed[0]]
            else:
                old = groups[key]
                old[0], old[1], old[2] = min(old[0], observed[0]), min(old[1], observed[1]), max(old[2], observed[0])
            counts["anchor_sets"] += 1
            if n <= 7:
                for labels in (
                    [bytes([i]) for i in range(n)],
                    [b"" if i % 2 else b"xy" for i in range(n)],
                ):
                    words = reference.Words()
                    base = [reference.Band(i, i + 1, (i + 1) % n - i, words.intern(labels[i])) for i in range(n)]
                    contracted, stats = reference.first_return(base, reference.Domain(n, [(0, n)]), reference.Domain(n, anchors.intervals), words)
                    starts = [b.lo for b in contracted]
                    assert stats.weighted_steps == n
                    for row in chosen:
                        dest, _, word = dense(n, chosen, row, labels)
                        assert reference.query(contracted, starts, row, words) == (dest, word)
                        counts["labelled_queries"] += 1

    for (n, m, c), expected in groups.items():
        predicted = optimum(n, m, c)
        assert list(predicted.values()) == expected
        for skew in (False, True):
            anchors = construct(n, m, c, skew=skew)
            histogram = anchors.histogram()
            assert anchors.m == m and anchors.components == c
            assert len(anchors.intervals) == c
            assert max(histogram) == predicted["max_max" if skew else "min_max"]
            if not skew:
                assert sum(t * t * count for t, count in histogram.items()) == predicted["min_square_sum"]
            counts["constructed_witnesses"] += 1
        counts["extrema_groups"] += 1

    for n in range(1, 13):
        for m in range(1, n + 1):
            for horizon in range(1, n + 2):
                feasible = [c for (nn, mm, c), values in groups.items() if (nn, mm) == (n, m) and values[0] <= horizon]
                actual = minimum_components(n, m, horizon)
                assert actual == (min(feasible) if feasible else None)
                counts["horizon_queries"] += 1

    bad = [
        lambda: construct(0, 1, 1), lambda: construct(3, 0, 1),
        lambda: construct(3, 4, 1), lambda: construct(4, 2, 0),
        lambda: construct(4, 2, 3), lambda: construct(4, 4, 2),
        lambda: construct(True, 1, 1), lambda: construct(4, 2.0, 1),
        lambda: construct(4, 2, True), lambda: construct(4, 2, 1, skew=1),
        lambda: minimum_components(4, 2, 0), lambda: minimum_components(4, 2, True),
        lambda: AnchorSet(4, ()), lambda: AnchorSet(4, ((0, 2), (2, 3))),
        lambda: AnchorSet(4, ((2, 4), (0, 1))), lambda: AnchorSet(4, ((0, 5),)),
        lambda: AnchorSet(4, ((True, 2),)), lambda: construct(4, 2, 1).next_return(3),
        lambda: construct(4, 2, 1).next_return(True), lambda: construct(4, 2, 1).next_return(-1),
    ]
    for call in bad:
        try:
            call()
        except ValueError:
            counts["malformed_rejections"] += 1
        else:
            raise AssertionError("malformed input accepted")

    paired = []
    for c in (2, 4, 8, 16, 64):
        n, m = c ** 3 + c, c
        records = {"n": n, "m": m, "c": c, "mean_numerator": n, "mean_denominator": m}
        for skew in (False, True):
            anchors = construct(n, m, c, skew=skew)
            histogram = anchors.histogram()
            assert sum(t * count for t, count in histogram.items()) == n
            records["skew" if skew else "balanced"] = histogram
        paired.append(records)

    n, m, c = 10 ** 18, 10 ** 9, 1000
    large = construct(n, m, c)
    histogram = large.histogram()
    assert large.m == m and large.components == c
    assert sum(t * count for t, count in histogram.items()) == n
    assert max(histogram) == optimum(n, m, c)["min_max"]
    assert minimum_components(n, m, max(histogram)) == c
    endpoints = [large.next_return(hi - 1) for _, hi in large.intervals]
    assert sum(steps - 1 for _, steps in endpoints) == n - m
    result = {"counts": dict(counts), "paired": paired, "huge": {"n": n, "m": m, "c": c, "intervals": len(large.intervals), "histogram": histogram, "minimum_components": c}, "failures": 0}
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
