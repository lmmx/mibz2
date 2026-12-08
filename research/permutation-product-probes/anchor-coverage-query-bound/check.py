#!/usr/bin/env python3
"""Exact cycle coverage reference; no decoder integration or timing claims."""
from bisect import bisect_right
from itertools import permutations
import json


def cycle_oracle(p, anchors):
    """Independent dense cycle decomposition, used only by the falsifier."""
    unseen = set(range(len(p)))
    while unseen:
        x = min(unseen)
        cycle = set()
        while x not in cycle:
            cycle.add(x)
            unseen.remove(x)
            x = p[x]
        if not cycle & anchors:
            return False
    return True


def point_coverage(n, anchors, query):
    """Promised bijection; queries each non-anchor once and returns distances."""
    outside = {x for x in range(n) if x not in anchors}
    edges = {x: query(x) for x in outside}
    distances = {}
    for root in outside:
        path, positions = [], set()
        x = root
        while x not in anchors and x not in distances:
            if x in positions:
                return None
            positions.add(x)
            path.append(x)
            x = edges[x]
        d = 0 if x in anchors else distances[x]
        for x in reversed(path):
            d += 1
            distances[x] = d
    return distances


def validate_partition(n, intervals):
    end = 0
    for lo, hi, *_ in intervals:
        if lo != end or not lo < hi <= n:
            raise ValueError("not a partition")
        end = hi
    if end != n:
        raise ValueError("incomplete partition")


def certify(n, bands, ranking):
    """Band-only coverage check. Returns refinement size; raises ValueError.

    bands: (lo, hi, delta), an explicit total permutation of integer rows.
    ranking: (lo, hi, is_anchor, slope, intercept), full source partition.
    Non-anchor D(x)=slope*x+intercept is required positive integral and decreases
    by exactly one until an anchor. Anchors carry slope=intercept=0.
    The caller's anchor set is exactly the ranking intervals marked is_anchor.
    """
    if type(n) is not int or n < 1:
        raise ValueError("invalid n")
    if any(type(v) is not int for b in bands for v in b):
        raise ValueError("noninteger map")
    if any(type(v) is not int for r in ranking for v in (r[0], r[1], r[3], r[4])):
        raise ValueError("noninteger rank")
    if any(type(r[2]) is not bool for r in ranking):
        raise ValueError("invalid anchor flag")
    validate_partition(n, bands)
    validate_partition(n, ranking)
    validate_partition(n, sorted((lo + d, hi + d) for lo, hi, d in bands))
    if not any(anchor for _, _, anchor, _, _ in ranking):
        raise ValueError("no anchors")
    for lo, hi, anchor, s, t in ranking:
        if anchor and (s != 0 or t != 0):
            raise ValueError("nonzero anchor rank")
        if not anchor and min(s * lo + t, s * (hi - 1) + t) < 1:
            raise ValueError("nonpositive rank")
    boundaries = [r[0] for r in ranking] + [n]
    pieces = 0
    for lo, hi, delta in bands:
        cuts = {lo, hi}
        # Only range-local boundaries: no scan over rows or every other band.
        i = bisect_right(boundaries, lo)
        while boundaries[i] < hi:
            cuts.add(boundaries[i])
            i += 1
        i = bisect_right(boundaries, lo + delta)
        while boundaries[i] < hi + delta:
            cuts.add(boundaries[i] - delta)
            i += 1
        cuts = sorted(cuts)
        pieces += len(cuts) - 1
        for left, right in zip(cuts, cuts[1:]):
            src = ranking[bisect_right(boundaries, left) - 1]
            if src[2]:
                continue
            dst = ranking[bisect_right(boundaries, left + delta) - 1]
            for x in (left, right - 1):
                actual = src[3] * x + src[4]
                wanted = 1 if dst[2] else 1 + dst[3] * (x + delta) + dst[4]
                if actual != wanted:
                    raise ValueError("rank recurrence fails")
    assert pieces <= min(n, len(bands) + 2 * len(ranking) - 2)
    return pieces


def dense_bands(p):
    bands = []
    for x, y in enumerate(p):
        d = y - x
        if bands and bands[-1][2] == d:
            lo, _, _ = bands.pop()
            bands.append((lo, x + 1, d))
        else:
            bands.append((x, x + 1, d))
    return bands


def dense_ranking(n, anchors, distances):
    """Test-only greedy affine packing, not an online constructor claim."""
    records = []
    x = 0
    while x < n:
        lo, anchor = x, x in anchors
        if anchor:
            while x < n and x in anchors:
                x += 1
            records.append((lo, x, True, 0, 0))
        else:
            slope = distances[x + 1] - distances[x] if x + 1 < n and x + 1 not in anchors else 0
            intercept = distances[x] - slope * x
            x += 1
            while x < n and x not in anchors and distances[x] == slope * x + intercept:
                x += 1
            records.append((lo, x, False, slope, intercept))
    return records


def completions(paths, anchors):
    """Agreeing positive/negative permutation completions of path transcript."""
    def close(groups):
        p = [None] * sum(map(len, paths))
        for group in groups:
            cycle = [x for path in group for x in path]
            for x, y in zip(cycle, cycle[1:] + cycle[:1]):
                p[x] = y
        return p
    positive = close([paths])
    unanchored = next(path for path in paths if not set(path) & anchors)
    rest = [path for path in paths if path is not unanchored]
    negative = close([[unanchored], rest])
    return positive, negative


def adversary_check(n, anchors):
    k = n - len(anchors)
    count = 0
    def visit(paths, answers):
        nonlocal count
        if len(answers) >= k:
            return
        assert sum(not set(path) & anchors for path in paths) >= k - len(answers)
        yes, no = completions(paths, anchors)
        assert sorted(yes) == sorted(no) == list(range(n))
        assert cycle_oracle(yes, anchors) and not cycle_oracle(no, anchors)
        assert all(yes[x] == y == no[x] for x, y in answers.items())
        count += 1
        # Every possible new query is a tail of a current path. Repeated queries
        # add no information and need no branch. Deterministic adversary joins
        # the queried tail to the smallest head belonging to a different path.
        if len(answers) + 1 < k:
            for i, path in enumerate(paths):
                j = min((j for j in range(len(paths)) if j != i), key=lambda j: paths[j][0])
                joined = path + paths[j]
                remaining = [p for z, p in enumerate(paths) if z not in (i, j)]
                visit(remaining + [joined], answers | {path[-1]: paths[j][0]})
    if k:
        visit([[x] for x in range(n)], {})
    return count


def main():
    result = {"permutation_anchor_cases": 0, "positive_certificates": 0,
              "negative_cases": 0, "query_adversary_transcripts": 0,
              "mutated_certificates_rejected": 0, "malformed_rejected": 0}
    for n in range(1, 7):
        anchor_sets = [{x for x in range(n) if mask >> x & 1} for mask in range(1, 1 << n)]
        for anchors in anchor_sets:
            result["query_adversary_transcripts"] += adversary_check(n, anchors)
        for p in permutations(range(n)):
            bands = dense_bands(p)
            for anchors in anchor_sets:
                calls = []
                def query(x):
                    calls.append(x)
                    return p[x]
                distances = point_coverage(n, anchors, query)
                expected = cycle_oracle(p, anchors)
                assert (distances is not None) == expected
                assert len(calls) == len(set(calls)) == n - len(anchors)
                result["permutation_anchor_cases"] += 1
                if expected:
                    ranking = dense_ranking(n, anchors, distances)
                    certify(n, bands, ranking)
                    result["positive_certificates"] += 1
                    if distances:
                        bad = [(lo, hi, a, s, t if a else t + 1) for lo, hi, a, s, t in ranking]
                        try:
                            certify(n, bands, bad)
                        except ValueError:
                            result["mutated_certificates_rejected"] += 1
                        else:
                            raise AssertionError("bad distance accepted")
                else:
                    result["negative_cases"] += 1
                    # Even all-positive fake distances cannot certify a missed cycle.
                    bad = dense_ranking(n, anchors, {x: 1 for x in range(n) if x not in anchors})
                    try:
                        certify(n, bands, bad)
                    except ValueError:
                        pass
                    else:
                        raise AssertionError("missed cycle accepted")
    large_n = 10**12
    result["large_rotation"] = {"n": large_n, "map_records": 2, "rank_records": 2,
        "refinement_pieces": certify(large_n, [(0, large_n - 1, 1), (large_n - 1, large_n, 1-large_n)],
            [(0, large_n - 1, False, -1, large_n - 1), (large_n - 1, large_n, True, 0, 0)])}
    base = (3, [(0, 2, 1), (2, 3, -2)], [(0, 2, False, -1, 2), (2, 3, True, 0, 0)])
    malformed = [
        (0, [], []),
        (3, [(0, 1, 1), (2, 3, -2)], base[2]),
        (3, [(0, 2, 1), (1, 3, -1)], base[2]),
        (3, [(0, 2, 2), (2, 3, -2)], base[2]),
        (3, [(0, 2, 0), (2, 3, -2)], base[2]),
        (3, base[1], [(0, 3, False, 0, 1)]),
        (3, base[1], [(0, 2, False, 0, 0), (2, 3, True, 0, 0)]),
        (3, base[1], [(0, 2, False, -1, 2), (2, 3, True, 0, 1)]),
        (3, base[1], [(0, 1, False, 0, 2), (2, 3, True, 0, 0)]),
        (3, base[1], [(0, 2, False, -1, 1), (2, 3, True, 0, 0)]),
        (3, base[1], [(0, 2, False, -0.5, 2), (2, 3, True, 0, 0)]),
        (3, [(0, 2, 1.0), (2, 3, -2)], base[2]),
    ]
    for args in malformed:
        try:
            certify(*args)
        except ValueError:
            result["malformed_rejected"] += 1
        else:
            raise AssertionError("malformed input accepted")
    result["failures"] = 0
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
