"""Finite differential check of RLE1 length from sparse four-equal-byte starts.

Run with Python 3.10+. No dependencies, external inputs or timings. FL advances
one byte; the first byte at the selected row is F[row]. Results are JSON.
"""

from bisect import bisect_left
from itertools import product
import json
import random


def row_maps(last):
    """Stable sorting gives FL; invert this permutation to obtain LF."""
    forward = sorted(range(len(last)), key=last.__getitem__)
    backward = [0] * len(last)
    for source, target in enumerate(forward):
        backward[target] = source
    return bytes(last[row] for row in forward), forward, backward


def ordered_orbit(forward, mark):
    """Reference-only orbit membership and row order; never passed to the kernel."""
    rows = [mark]
    row = forward[mark]
    while row != mark:
        rows.append(row)
        row = forward[row]
    return rows


def cyclic_quartets(last, first):
    """Use FM backward search on c^4, including ties and intervals of width zero."""
    hits = set()
    for byte in set(last):
        positions = [i for i, symbol in enumerate(last) if symbol == byte]
        base = bisect_left(first, byte)
        lo, hi = base, base + len(positions)
        for _ in range(3):
            lo = base + bisect_left(positions, lo)
            hi = base + bisect_left(positions, hi)
        hits.update(range(lo, hi))
    return hits


def sparse_length(first, forward, backward, cyclic, mark):
    """Return finite candidates, accepted starts and length (None for unfinished).

    Precondition for n >= 4: the marked cycle covers every row. Components
    can be visited in any order because separate components cannot block each
    other's first candidate. Row addresses are the only coordinates used here.
    """
    size = len(first)
    if size < 4:
        return set(), set(), size

    candidates = set(cyclic)
    tail = mark
    for _ in range(3):
        tail = backward[tail]
        candidates.discard(tail)
    terminal = backward[tail]

    following = {}
    nonheads = set()
    counts = {}
    for start in candidates:
        row = start
        for distance in range(1, 5):
            row = forward[row]
            if row == mark:
                break
            if row in candidates and start not in following:
                following[start] = row, distance
                assert row not in nonheads
                nonheads.add(row)
            if distance == 4:
                counts[start] = first[row]
        assert (start in counts) == (start != terminal)

    accepted = set()
    visited = set()
    for row in candidates - nonheads:
        cooldown = 0
        while True:
            assert row not in visited
            visited.add(row)
            if cooldown == 0:
                accepted.add(row)
                cooldown = 5
            if row not in following:
                break
            row, distance = following[row]
            cooldown = max(0, cooldown - distance)

    assert visited == candidates
    length = None if terminal in accepted else size + sum(counts[r] - 1 for r in accepted)
    return candidates, accepted, length


def scalar(text):
    """Direct finite-text token parser, including the missing-count branch."""
    candidates = {i for i in range(len(text) - 3) if text[i : i + 4] == bytes([text[i]]) * 4}
    accepted = set()
    i = length = 0
    while i < len(text):
        if i + 3 < len(text) and text[i] == text[i + 1] == text[i + 2] == text[i + 3]:
            accepted.add(i)
            if i + 4 == len(text):
                return candidates, accepted, None
            length += 4 + text[i + 4]
            i += 5
        else:
            length += 1
            i += 1
    return candidates, accepted, length


def project(reference, ordered_rows):
    candidates, accepted, length = reference
    return ({ordered_rows[i] for i in candidates}, {ordered_rows[i] for i in accepted}, length)


def exercise(last, stats):
    first, forward, backward = row_maps(last)
    cyclic = cyclic_quartets(last, first)
    all_rows = ordered_orbit(forward, 0)
    stats["columns"] += 1
    full = len(all_rows) == len(last)
    if full:
        stats["full_orbit_columns"] += 1
    if not full and len(last) >= 4:
        return

    for mark in range(len(last)):
        orbit = ordered_orbit(forward, mark)
        ordered_rows = (orbit * ((len(last) + len(orbit) - 1) // len(orbit)))[: len(last)]
        text = bytes(first[row] for row in ordered_rows)
        expected = project(scalar(text), ordered_rows)
        actual = sparse_length(first, forward, backward, cyclic, mark)
        assert actual == expected, (last.hex(), mark, text.hex(), actual, expected)
        if full:
            stats["full_orbit_marks"] += 1
            if len(last) >= 4:
                cyclic_ref = {
                    ordered_rows[i]
                    for i in range(len(text))
                    if all(text[(i + k) % len(text)] == text[i] for k in (1, 2, 3))
                }
                assert cyclic == cyclic_ref
        else:
            stats["short_multicycle_marks"] += 1
        stats["error_marks"] += expected[2] is None
        stats["marks_with_blocked_candidates"] += len(expected[0]) != len(expected[1])


def bwt(text):
    """Construct a marked column independently by sorting entire cyclic rotations."""
    order = sorted(range(len(text)), key=lambda i: text[i:] + text[:i])
    return bytes(text[i - 1] for i in order), order.index(0)


def witnesses():
    text = bytes([0, 0, 0, 0, 0, 255])
    last, mark = bwt(text)
    first, forward, backward = row_maps(last)
    assert len(ordered_orbit(forward, mark)) == len(last)
    cyclic = cyclic_quartets(last, first)
    records = []
    for offset in (0, 2, 5):
        rotated = text[offset:] + text[:offset]
        rotated_last, start = bwt(rotated)
        assert last == rotated_last
        candidates, accepted, length = scalar(rotated)
        blind = (
            None
            if len(rotated) - 4 in candidates
            else (len(rotated) + sum(rotated[i + 4] - 1 for i in candidates))
        )
        rows = ordered_orbit(forward, start)
        assert bytes(first[row] for row in rows) == rotated
        assert sparse_length(first, forward, backward, cyclic, start) == project(
            (candidates, accepted, length), rows
        )
        records.append(
            dict(
                mark=start,
                encoded=rotated.hex(),
                candidates=sorted(candidates),
                accepted=sorted(accepted),
                length=length,
                blind_length=blind,
            )
        )
    assert [(r["length"], r["blind_length"]) for r in records] == [(5, 259), (6, 6), (5, None)]

    # Both marks have a one-row orbit, so treating every row as one visit fails.
    multi = bytes([0, 255, 255, 255, 255, 255])
    first, forward, _ = row_maps(multi)
    assert forward == list(range(len(multi)))
    lengths = [scalar(bytes([first[start]]) * len(multi))[2] for start in (0, 1)]
    assert lengths == [5, 260]
    return {
        "full_cycle_column": last.hex(),
        "rotations": records,
        "multicycle_column": multi.hex(),
        "multicycle_marks": [0, 1],
        "multicycle_lengths": lengths,
    }


def blank_stats():
    return dict(
        columns=0,
        full_orbit_columns=0,
        full_orbit_marks=0,
        short_multicycle_marks=0,
        error_marks=0,
        marks_with_blocked_candidates=0,
    )


def main():
    if not __debug__:
        raise RuntimeError("Run without -O so the differential checks execute.")
    results = {}
    for name, alphabet, maximum in (("binary", (0, 255), 10), ("ternary", (0, 1, 255), 7)):
        stats = blank_stats()
        for n in range(1, maximum + 1):
            for column in product(alphabet, repeat=n):
                exercise(bytes(column), stats)
        results[name] = stats

    rng = random.Random(71)
    stats = blank_stats()
    for _ in range(96):
        # A unique delimiter certifies primitiveness. Stress overlapping starts,
        # adjacency at distance 4 vs 5, high counts and both ends of each cut.
        text = bytearray([42])
        for _ in range(rng.randrange(2, 8)):
            text.extend([rng.choice((0, 1, 17, 255))] * rng.randrange(1, 13))
        column, _ = bwt(bytes(text))
        exercise(column, stats)
    assert stats["full_orbit_columns"] == 96
    results["seeded"] = stats
    results["witnesses"] = witnesses()
    print(json.dumps(results, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
