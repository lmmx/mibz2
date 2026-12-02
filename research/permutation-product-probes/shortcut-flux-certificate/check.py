#!/usr/bin/env python3
"""Exact sparse event certificates for positive permutation-orbit shortcuts."""

import itertools
import json
import random
import resource
import time
from collections import Counter, defaultdict


def cycle_index(permutation):
    """Validate p and pay O(n) expected work/storage for original-row cycle ranks."""
    if not isinstance(permutation, dict):
        raise ValueError("permutation must be a dictionary")
    if any(type(x) is not int or x < 0 for x in permutation):
        raise ValueError("invalid original coordinate")
    if any(type(x) is not int for x in permutation.values()):
        raise ValueError("invalid image coordinate")
    if set(permutation.values()) != set(permutation):
        raise ValueError("not a permutation of the given coordinates")
    cycles, ranks = [], {}
    for root in permutation:
        if root in ranks:
            continue
        cycle, x = [], root
        while x not in ranks:
            ranks[x] = (len(cycles), len(cycle))
            cycle.append(x)
            x = permutation[x]
        cycles.append(cycle)
    return cycles, ranks


def certify(permutation, arcs):
    """Return flux segments and winding counts; do not traverse or expand arcs.

    arcs[x] = (destination, positive number of original permutation steps).
    The arc sources themselves define A. Every destination must belong to A.
    Words are deliberately absent: upstream certification must establish labels.
    """
    cycles, ranks = cycle_index(permutation)
    if not isinstance(arcs, dict):
        raise ValueError("arcs must be a dictionary")
    anchor_ranks = {x: ranks[x] for x in arcs if x in ranks}
    result = certify_ranked([len(cycle) for cycle in cycles], anchor_ranks, arcs)
    result["cycles"], result["ranks"] = cycles, ranks
    return result


def certify_ranked(lengths, ranks, arcs):
    """Certify using upstream-certified sparse cycle coordinates only.

    lengths[c] is the base cycle length; ranks[x]=(c, rank) for exactly x in A.
    The caller certifies that these ranks describe p, and separately certifies
    the emitted words. This function validates the sparse scalar contract.
    """
    if not isinstance(lengths, (list, tuple)) or any(type(v) is not int or v < 1 for v in lengths):
        raise ValueError("invalid cycle lengths")
    if not isinstance(ranks, dict) or not isinstance(arcs, dict) or set(ranks) != set(arcs):
        raise ValueError("ranks must describe exactly the arc sources")
    coordinates = set()
    for x, entry in ranks.items():
        if type(x) is not int or x < 0 or not isinstance(entry, tuple) or len(entry) != 2:
            raise ValueError("invalid sparse rank record")
        ci, rank = entry
        if type(ci) is not int or type(rank) is not int or not 0 <= ci < len(lengths):
            raise ValueError("invalid sparse cycle or rank")
        if not 0 <= rank < lengths[ci] or entry in coordinates:
            raise ValueError("rank outside cycle or duplicated")
        coordinates.add(entry)
    events, full_turns = defaultdict(Counter), Counter()
    indegree, touched = Counter(), set()
    for x, arc in arcs.items():
        if type(x) is not int or x not in ranks:
            raise ValueError("source outside domain")
        if not isinstance(arc, tuple) or len(arc) != 2:
            raise ValueError("invalid arc record")
        y, steps = arc
        if type(y) is not int or y not in arcs:
            raise ValueError("destination outside anchors")
        if type(steps) is not int or steps <= 0:
            raise ValueError("steps must be a positive integer")
        ci, start = ranks[x]
        if y not in ranks or ranks[y][0] != ci:
            raise ValueError("destination on another base cycle")
        length = lengths[ci]
        turns, remainder = divmod(steps, length)
        if (start + remainder) % length != ranks[y][1]:
            raise ValueError("destination disagrees with orbit step count")
        touched.add(ci)
        indegree[y] += 1
        full_turns[ci] += turns
        if remainder:
            end = start + remainder
            events[ci][start] += 1
            if end <= length:
                events[ci][end] -= 1
            else:
                events[ci][length] -= 1
                events[ci][0] += 1
                events[ci][end - length] -= 1
    flux = {}
    for ci in sorted(touched):
        length = lengths[ci]
        event = events[ci]
        points = sorted(set(event) | {0, length})
        value, segments = full_turns[ci], []
        for left, right in zip(points, points[1:]):
            value += event[left]
            if segments and segments[-1][2] == value:
                segments[-1] = (segments[-1][0], right, value)
            else:
                segments.append((left, right, value))
        assert value + event[length] == full_turns[ci]
        flux[ci] = segments
    bijective = all(indegree[x] == 1 for x in arcs)
    assert bijective == all(len(parts) == 1 for parts in flux.values())
    first_return = all(parts == [(0, lengths[ci], 1)] for ci, parts in flux.items())
    winding_cycles, winding_totals = [], Counter()
    if bijective:
        seen = set()
        for root in arcs:
            if root in seen:
                continue
            x, rows, steps = root, [], 0
            while x not in seen:
                seen.add(x)
                rows.append(x)
                target, count = arcs[x]
                steps += count
                x = target
            assert x == root
            ci = ranks[root][0]
            length = lengths[ci]
            assert steps % length == 0 and steps >= length
            winding_cycles.append((ci, rows, steps // length))
            winding_totals[ci] += steps // length
        for ci, parts in flux.items():
            assert winding_totals[ci] == parts[0][2]
    return {
        "flux": flux,
        "bijective": bijective,
        "first_return": first_return,
        "winding_cycles": winding_cycles,
        "event_positions": sum(len(e) for e in events.values()),
    }


# Below here, dense walking is an independent test oracle, never the certificate.
def check_case(permutation, arcs, labels=None):
    """Compare full edge visits, first-return semantics, labels and winding."""
    result = certify(permutation, arcs)
    ranked = certify_ranked(
        [len(c) for c in result["cycles"]], {x: result["ranks"][x] for x in arcs}, arcs
    )
    assert all(result[key] == value for key, value in ranked.items())
    coverage, endpoints = Counter(), []
    actual_first = True
    for x, (expected, steps) in arcs.items():
        y = x
        for j in range(steps):
            coverage[y] += 1
            y = permutation[y]
            if j + 1 < steps and y in arcs:
                actual_first = False
        assert y == expected
        endpoints.append(y)
    assert result["bijective"] == (set(endpoints) == set(arcs) and len(set(endpoints)) == len(arcs))
    assert result["first_return"] == actual_first
    for ci, cycle in enumerate(result["cycles"]):
        expected = [coverage[x] for x in cycle]
        actual = [0] * len(cycle)
        for left, right, value in result["flux"].get(ci, []):
            actual[left:right] = [value] * (right - left)
        assert actual == expected
        for i, x in enumerate(cycle):
            assert expected[i] - expected[i - 1] == int(x in arcs) - endpoints.count(x)
    if labels is not None:
        for ci, rows, winding in result["winding_cycles"]:
            root = rows[0]
            one_lap, x = bytearray(), root
            while True:
                one_lap.extend(labels[x])
                x = permutation[x]
                if x == root:
                    break
            expanded = bytearray()
            for source in rows:
                x = source
                for _ in range(arcs[source][1]):
                    expanded.extend(labels[x])
                    x = permutation[x]
            assert bytes(expanded) == bytes(one_lap) * winding
    return result


def exhaustive():
    """All compatible maps on all subsets through n=4; 0/1 extra full turns."""
    count, first, bijective = 0, 0, 0
    for n in range(5):
        for values in itertools.permutations(range(n)):
            p = dict(enumerate(values))
            cycles, ranks = cycle_index(p)
            for mask in range(1 << n):
                anchors = [x for x in p if mask & (1 << x)]
                choices = []
                for x in anchors:
                    ci, rank = ranks[x]
                    length = len(cycles[ci])
                    choices.append(
                        [
                            (y, (ranks[y][1] - rank - 1) % length + 1 + wrap * length)
                            for y in anchors
                            if ranks[y][0] == ci
                            for wrap in range(2)
                        ]
                    )
                for values in itertools.product(*choices):
                    arcs = dict(zip(anchors, values))
                    r = check_case(p, arcs)
                    count += 1
                    first += r["first_return"]
                    bijective += r["bijective"]
    return {"cases": count, "first_return": first, "bijective": bijective}


def seeded():
    """Sparse original coordinates; mixed labels and bounded independent walks."""
    rng = random.Random(2026120219)
    count = 0
    for _ in range(1000):
        n = rng.randint(1, 64)
        rows = rng.sample(range(10000), n)
        targets = rows[:]
        rng.shuffle(targets)
        p = dict(zip(rows, targets))
        cycles, ranks = cycle_index(p)
        anchors = {x for x in rows if rng.randrange(3)}
        grouped = defaultdict(list)
        for x in anchors:
            grouped[ranks[x][0]].append(x)
        arcs = {}
        for x in anchors:
            ci, rank = ranks[x]
            length = len(cycles[ci])
            y = rng.choice(grouped[ci])
            k = (ranks[y][1] - rank - 1) % length + 1 + length * rng.randrange(3)
            arcs[x] = (y, k)
        labels = {x: rng.choice([b"", b"a", b"ab", bytes([x % 256])]) for x in p}
        check_case(p, arcs, labels)
        # Each base cycle also has a bijective q, to exercise word/winding checks.
        for group in grouped.values():
            destinations = group[:]
            rng.shuffle(destinations)
            for x, y in zip(group, destinations):
                ci, rank = ranks[x]
                length = len(cycles[ci])
                k = (ranks[y][1] - rank - 1) % length + 1 + length * rng.randrange(3)
                arcs[x] = (y, k)
        check_case(p, arcs, labels)
        count += 2
    return count


def witnesses():
    """Same flux, different shortcut topology; missed cycle; giant word-free arc."""
    p = {x: (x + 1) % 6 for x in range(6)}
    split = {x: ((x + 2) % 6, 2) for x in p}
    order = [0, 2, 1, 3, 4, 5]
    single = {x: (y, (y - x - 1) % 6 + 1) for x, y in zip(order, order[1:] + order[:1])}
    a, b = check_case(p, split), check_case(p, single)
    assert a["flux"] == b["flux"] == {0: [(0, 6, 2)]}
    assert [w for _, _, w in a["winding_cycles"]] == [1, 1]
    assert [w for _, _, w in b["winding_cycles"]] == [2]
    assert not a["first_return"] and not b["first_return"]
    collision = check_case(p, {0: (2, 2), 2: (2, 6)})
    assert not collision["bijective"]
    true_return = check_case(p, {0: (2, 2), 2: (0, 4)})
    assert true_return["first_return"]
    missed = check_case({0: 1, 1: 0, 7: 7}, {0: (0, 2)})
    assert missed["first_return"] and 1 not in missed["flux"]
    giant = 2**80 + 1
    huge = certify(p, {0: (0, 6 * giant)})
    assert huge["flux"] == {0: [(0, 6, giant)]}
    assert huge["event_positions"] == 0
    assert huge["winding_cycles"] == [(0, [0], giant)]
    length = 2**80
    implicit = certify_ranked(
        [length], {100: (0, 0), 900: (0, length - 1)}, {100: (900, length - 1), 900: (100, 1)}
    )
    assert implicit["first_return"] and implicit["flux"] == {0: [(0, length, 1)]}
    assert implicit["winding_cycles"] == [(0, [100, 900], 1)]
    return {
        "implicit_cycle_length": length,
        "implicit_anchors": 2,
        "implicit_event_positions": implicit["event_positions"],
        "equal_flux": a["flux"],
        "split_windings": [1, 1],
        "single_windings": [2],
        "collision_flux": collision["flux"],
        "giant_steps": 6 * giant,
        "giant_events": huge["event_positions"],
        "missed_cycle_count": 1,
    }


def invalid():
    """Malformed maps, arc coordinates, lengths and endpoint claims fail closed."""
    p = {0: 1, 1: 0, 3: 3}
    cases = [
        ([], {}),
        ({0: 1}, {}),
        ({0: 1, 1: 1}, {}),
        ({-1: -1}, {}),
        ({True: True}, {}),
        ({0: False}, {}),
        (p, []),
        (p, {9: (9, 1)}),
        (p, {0: (1, 1)}),
        (p, {0: (0, 0)}),
        (p, {0: (0, -2)}),
        (p, {0: (0, True)}),
        (p, {0: (0, 2.0)}),
        (p, {0: (0, 1)}),
        (p, {0: (3, 1), 3: (3, 1)}),
        (p, {0: (0,)}),
        (p, {0: [0, 2]}),
        (p, {False: (0, 2)}),
        (p, {0: (False, 2)}),
    ]
    for permutation, arcs in cases:
        try:
            certify(permutation, arcs)
        except ValueError:
            continue
        raise AssertionError((permutation, arcs))
    rank_cases = [
        ([], {0: (0, 0)}, {0: (0, 1)}),
        ([0], {}, {}),
        ([True], {}, {}),
        ([2], {0: (0, 2)}, {0: (0, 2)}),
        ([2], {0: (-1, 0)}, {0: (0, 2)}),
        ([2], {0: (0, 0), 1: (0, 0)}, {0: (0, 2), 1: (1, 2)}),
        ([2], {}, {0: (0, 2)}),
        ([2], {0: [0, 0]}, {0: (0, 2)}),
        ([2], {0: (0, True)}, {0: (0, 2)}),
        ([2], {0: (0, 0)}, []),
    ]
    for lengths, ranks, arcs in rank_cases:
        try:
            certify_ranked(lengths, ranks, arcs)
        except ValueError:
            continue
        raise AssertionError((lengths, ranks, arcs))
    return len(cases) + len(rank_cases)


def main():
    """Run the frozen bounded falsifier; output exact counts and budget evidence."""
    started = time.process_time()
    output = {
        "exhaustive": exhaustive(),
        "seeded": seeded(),
        "witnesses": witnesses(),
        "invalid_rejections": invalid(),
        "failures": 0,
    }
    output["cpu_seconds"] = time.process_time() - started
    output["peak_rss_kib"] = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    print(json.dumps(output, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
