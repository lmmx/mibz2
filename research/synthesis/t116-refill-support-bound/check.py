"""Finite paging certificates; no decoder or hardware timing model."""

import itertools
import json
from collections import Counter
from fractions import Fraction
from functools import lru_cache


def belady(trace, ways):
    """Return optimal cold fills by furthest-next-use eviction."""
    cache = set()
    misses = 0
    for i, line in enumerate(trace):
        if line in cache:
            continue
        misses += 1
        if len(cache) == ways:
            future = trace[i + 1 :]
            cache.remove(max(cache, key=lambda x: future.index(x) if x in future else len(trace)))
        cache.add(line)
    return misses


def optimum(trace, ways):
    """Independent exhaustive eviction DP; cache initially empty."""

    @lru_cache(None)
    def go(i, cache):
        if i == len(trace):
            return 0
        line = trace[i]
        residents = set(cache)
        if line in residents:
            return go(i + 1, cache)
        if len(cache) < ways:
            return 1 + go(i + 1, tuple(sorted(residents | {line})))
        return 1 + min(go(i + 1, tuple(sorted((residents - {x}) | {line}))) for x in cache)

    return go(0, ())


def merges(left, right):
    """Enumerate all order-preserving two-trace merges."""
    for positions in itertools.combinations(range(len(left) + len(right)), len(left)):
        slots = set(positions)
        a, b = iter(left), iter(right)
        yield tuple(next(a) if i in slots else next(b) for i in range(len(left) + len(right)))


def certify(traces, certificates, ways):
    """(segment, support, rational weight); one cache set per invocation."""
    coverage = Counter()
    value = Fraction(0)
    for segment, support, weight in certificates:
        support = frozenset(support)
        weight = Fraction(weight)
        assert weight >= 0 and support <= set(traces[segment])
        projection = tuple(x for x in traces[segment] if x in support)
        extra = belady(projection, ways) - len(support)
        value += weight * extra
        for line in support:
            coverage[line] += weight
    assert all(weight <= 1 for weight in coverage.values())
    return (value.numerator + value.denominator - 1) // value.denominator


def replay(events, ways=4, sets=8):
    """Charge each synthetic event to a fixed-layout LRU cache."""
    caches = [[] for _ in range(sets)]
    seen = set()
    counts = {kind: Counter() for _, kind, _ in events}
    lane = {}
    for line, kind, owner in events:
        c = counts[kind]
        c["requests"] += 1
        cache = caches[line % sets]
        miss = line not in cache
        c["compulsory" if line not in seen else "refills"] += int(miss)
        if line in cache:
            cache.remove(line)
        cache.append(line)
        del cache[:-ways]
        seen.add(line)
        if owner is not None:
            lane.setdefault(owner, Counter())["misses" if miss else "hits"] += 1
    return {
        "by_kind": counts,
        "lane_serial_cost_H_plus_M": lane,
        "requests": sum(c["requests"] for c in counts.values()),
        "compulsory": sum(c["compulsory"] for c in counts.values()),
        "refills": sum(c["refills"] for c in counts.values()),
    }


def mixed(k):
    """Synthetic ordered paths; line addresses fixed, not a Rust control model."""
    tracks = [tuple(8 * x for x in range(5)) * 2, tuple(8 * x for x in range(5, 10)) * 2]
    events = []
    for t in tracks:
        events.append((t[0], "tag_setup", None))
    groups = [list(range(2))] if k == 2 else [[0], [1]]
    for group in groups:
        for s in group:
            events.append((tracks[s][0], "startup", s))
        for i in range(10):
            for s in group:
                edge = tracks[s][i]
                events.extend(
                    [
                        (edge, "edge", s),
                        (80 + s * 8, "dictionary_length", s),
                        (96 + (i % 2) * 8, "dictionary_payload", s),
                        (113 + s * 8, "slab_write_allocate", s),
                    ]
                )
        for s in group:
            events.extend([(tracks[s][-1], "retry", s), (tracks[s][0], "lane_refill", s)])
    for t in tracks:
        events.append((t[0], "tag_restore", None))
    return tracks, events


def main():
    """Verify certificates and emit the deterministic evidence ledger."""
    binary = 0
    for n in range(9):
        for trace in itertools.product(range(2), repeat=n):
            for ways in (1, 2):
                assert belady(trace, ways) == optimum(trace, ways)
                binary += 1
    ternary = 0
    for n in range(8):
        for trace in itertools.product(range(3), repeat=n):
            for ways in (2, 4):
                assert belady(trace, ways) == optimum(trace, ways)
                ternary += 1
    small = 0
    words = list(itertools.product(range(3), repeat=3))
    for a in words:
        for b in words:
            supports = [set(a), set(b)]
            certificates = [(0, supports[0], Fraction(1, 2)), (1, supports[1], Fraction(1, 2))]
            bound = certify([a, b], certificates, 2)
            for t in merges(a, b):
                assert len(set(t)) + bound <= optimum(t, 2)
                small += 1
    a, b = tuple(range(5)) * 2, tuple(range(5, 10)) * 2
    bound = certify([a, b], [(0, set(a), 1), (1, set(b), 1)], 4)
    old_bound = max(belady(a, 4) - len(set(a)), belady(b, 4) - len(set(b)))
    hist = Counter(belady(t, 4) for t in merges(a, b))
    assert min(hist) == 10 + bound > 10 + old_bound
    assert optimum(a + b, 4) == min(hist)
    # The same support counted twice is rejected even though the individual
    # projection statements are valid. Half-weight duplicates are accepted.
    try:
        certify([a, a], [(0, set(a), 1), (1, set(a), 1)], 4)
    except AssertionError:
        pass
    else:
        raise AssertionError("overlapping certificate accepted")
    assert (
        certify([a, a], [(0, set(a), Fraction(1, 2)), (1, set(a), Fraction(1, 2))], 4) == old_bound
    )
    mixed_results = {}
    for k in (1, 2):
        tracks, events = mixed(k)
        result = replay(events)
        bound = certify(tracks, [(s, set(t), 1) for s, t in enumerate(tracks)], 4)
        edge_refills = sum(
            c["refills"]
            for kind, c in result["by_kind"].items()
            if kind in ("edge", "startup", "tag_setup", "tag_restore", "retry", "lane_refill")
        )
        assert edge_refills >= bound
        result["certified_edge_refills"] = bound
        result["edge_family_refills"] = edge_refills
        mixed_results[k] = result
    print(
        json.dumps(
            {
                "binary_dp_checks": binary,
                "ternary_dp_checks": ternary,
                "small_merge_dp_checks": small,
                "four_way_witness": {
                    "interleavings": sum(hist.values()),
                    "optimal_fills_histogram": hist,
                    "compulsory": 10,
                    "old_refill_floor": old_bound,
                    "new_refill_floor": bound,
                },
                "fixed_layout_mixed": mixed_results,
                "verdict": "CERTIFIED-REFILL-BOUND; runtime UNSEPARATED",
            },
            indent=2,
            sort_keys=True,
        )
    )


if __name__ == "__main__":
    main()
