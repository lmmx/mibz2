"""Verify fractional refill certificates; standard library only.

The input is an offline collection of unavoidable ordered address traces.
It is not a trace collector, predictor, or implementation of Open.
"""

import argparse
from fractions import Fraction
from functools import lru_cache
from itertools import combinations, product
import json
from pathlib import Path
import random


def minimum_fills(trace, ways):
    """Belady's cold-cache optimum for one set; future information is free."""
    future = [len(trace)] * len(trace)
    seen = {}
    for i in range(len(trace) - 1, -1, -1):
        future[i] = seen.get(trace[i], len(trace))
        seen[trace[i]] = i
    resident = {}
    fills = 0
    for i, line in enumerate(trace):
        if line not in resident:
            fills += 1
            if len(resident) == ways:
                del resident[max(resident, key=resident.get)]
        resident[line] = future[i]
    return fills


def certificate(streams, ways, sets, weights=None):
    """Return exact rational certificate. Addresses already are physical lines.

    Default candidates are each singleton and uniform weights on every stream;
    the latter weight is 1 / maximum line-incidence multiplicity. These are
    inexpensive valid candidates, not a claim to solve the optimal dual.
    Explicit weights are a dict keyed by set number, with one rational per
    stream. They are independently checked, never trusted as solver output.
    """
    assert ways > 0 and sets > 0 and streams
    rows = []
    for s in range(sets):
        traces = [[x for x in t if x % sets == s] for t in streams]
        support = [set(t) for t in traces]
        union = set().union(*support)
        refills = [minimum_fills(t, ways) - len(u) for t, u in zip(traces, support)]
        if weights is None:
            degree = max((sum(x in u for u in support) for x in union), default=1)
            uniform = [Fraction(1, degree)] * len(streams)
            singleton = [Fraction(int(i == max(range(len(streams)), key=refills.__getitem__)))
                         for i in range(len(streams))]
            y = max((uniform, singleton), key=lambda w: sum(a*b for a, b in zip(w, refills)))
        else:
            y = [Fraction(v) for v in weights[str(s)]]
        assert len(y) == len(streams) and all(v >= 0 for v in y)
        for x in union:
            assert sum(v for v, u in zip(y, support) if x in u) <= 1, (s, x)
        value = sum(v*r for v, r in zip(y, refills))
        # Every set's refill total is integral, so round only after the exact sum.
        rounded = -(-value.numerator // value.denominator)
        rows.append({"set": s, "compulsory": len(union), "single_refills": refills,
                     "weights": [str(v) for v in y], "dual_refills": str(value),
                     "refill_floor": rounded, "old_refill_floor": max(refills)})
    return {"compulsory": sum(r["compulsory"] for r in rows),
            "refill_floor": sum(r["refill_floor"] for r in rows),
            "old_refill_floor": sum(r["old_refill_floor"] for r in rows),
            "sets": rows}


def exhaustive_minimum(streams, ways, sets):
    """Tiny validation only: enumerate interleaving AND every eviction choice.

    Independent of Belady and dual construction. Large inputs are rejected.
    """
    assert sum(map(len, streams)) <= 18
    streams = tuple(map(tuple, streams))

    @lru_cache(None)
    def visit(positions, cache):
        if all(p == len(t) for p, t in zip(positions, streams)):
            return 0
        best = 10**9
        for i, (p, t) in enumerate(zip(positions, streams)):
            if p == len(t):
                continue
            x = t[p]
            nxt = list(positions)
            nxt[i] += 1
            nxt = tuple(nxt)
            if x in cache:
                best = min(best, visit(nxt, cache))
                continue
            same = [v for v in cache if v % sets == x % sets]
            victims = same if len(same) == ways else [None]
            for victim in victims:
                after = tuple(sorted((set(cache) - {victim}) | {x}))
                best = min(best, 1 + visit(nxt, after))
        return best

    return visit((0,) * len(streams), ())


def self_test():
    count = 0
    words = [list(t) for n in range(1, 4) for t in product(range(3), repeat=n)]
    for ways in (1, 2):
        for a in words:
            for b in words:
                result = certificate([a, b], ways, 1)
                assert result["compulsory"] + result["refill_floor"] <= exhaustive_minimum([a, b], ways, 1)
                count += 1
    rng = random.Random(116)
    for _ in range(256):
        streams = [[rng.randrange(6) for _ in range(rng.randrange(1, 5))] for _ in range(3)]
        ways, sets = rng.randrange(1, 3), rng.randrange(1, 4)
        result = certificate(streams, ways, sets)
        assert result["compulsory"] + result["refill_floor"] <= exhaustive_minimum(streams, ways, sets)
        count += 1
    triangle = [[0, 1, 0, 1], [1, 2, 1, 2], [2, 0, 2, 0]]
    assert all(set(a) & set(b) for a, b in combinations(triangle, 2))
    result = certificate(triangle, 1, 1)
    assert result["refill_floor"] > result["old_refill_floor"]
    rejected = False
    try:
        certificate(triangle, 1, 1, {"0": ["1", "1", "1"]})
    except AssertionError:
        rejected = True
    assert rejected
    return {"finite_cases": count, "triangle": result,
            "triangle_exact_minimum": exhaustive_minimum(triangle, 1, 1),
            "invalid_double_count_rejected": rejected}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path, nargs="?")
    args = parser.parse_args()
    if args.input:
        doc = json.loads(args.input.read_text())
        regions = doc["regions"]
        events = doc["streams"]
        labels = {"edge", "dictionary", "startup", "tag", "refill_control", "retry"}
        for t in events:
            assert all(e["kind"] in labels and e["region"] in regions and e["offset"] >= 0 for e in t)
        assert doc["line_bytes"] > 0 and all(v >= 0 for v in regions.values())
        streams = []
        for t in events:
            lines = []
            for e in t:
                size = e.get("size", 1)
                assert size > 0
                address = regions[e["region"]] + e["offset"]
                lines.extend(range(address // doc["line_bytes"],
                                   (address + size - 1) // doc["line_bytes"] + 1))
            streams.append(lines)
        out = certificate(streams, doc["ways"], doc["sets"], doc.get("weights"))
        out["requests_by_kind"] = {k: sum(e["kind"] == k for t in events for e in t) for k in sorted(labels)}
        out["total_requests"] = sum(map(len, streams))
        out["address_operations"] = sum(map(len, events))
        out["complete_traffic_claim"] = False
        # Dictionary-only requests are not assumed to miss; they compete in the same cache.
        out["verdict"] = "CACHE LOWER BOUND; DEPENDENT COST UNSEPARATED"
    else:
        out = self_test()
    print(json.dumps(out, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
