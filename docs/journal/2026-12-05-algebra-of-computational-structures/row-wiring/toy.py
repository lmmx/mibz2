"""A full marked BWT lap with movable cuts and an order obstruction in a single byte bucket."""

from collections import Counter
from itertools import accumulate, permutations


def returning_words(last, kept, mark):
    # FL maps a row in first-column order to the stable occurrence in L.
    fl = sorted(range(len(last)), key=last.__getitem__)
    row = mark
    spelling = []
    lap = []
    arrivals = {}
    for step in range(1, len(last) + 1):
        row = fl[row]
        spelling.append(last[row])
        if row in kept:
            assert row not in arrivals
            arrivals[row] = "".join(spelling)
            lap.append(arrivals[row])
            spelling = []
        assert (row == mark) == (step == len(last))
    assert not spelling and arrivals.keys() == kept
    return lap, [arrivals[r] for r in sorted(kept)]


def check(h):
    native = ["10", "20", "0", "00"] + ["10", "20"] * (h - 1)
    text = "".join(native)
    n = len(text)
    rotations = [text[i:] + text[:i] for i in range(n)]
    assert len(set(rotations)) == n
    offsets = sorted(range(n), key=rotations.__getitem__)
    last = "".join(text[(i - 1) % n] for i in offsets)
    gaps = {i % n for i in accumulate(map(len, native))}
    kept = {r for r, offset in enumerate(offsets) if offset in gaps}
    mark = offsets.index(0)
    lap, tape = returning_words(last, kept, mark)
    assert lap == native
    # Circular occurrences counted by valid start positions, including the seam.
    for word in ("10", "20"):
        assert sum((text * 2).startswith(word, i) for i in range(n)) == lap.count(word) == h
    demand = [w for w in lap if w in {"10", "20"}]
    wire = [w for w in tape if w in {"10", "20"}]
    assert demand == ["10", "20"] * h and wire == ["20"] * h + ["10"] * h
    # Any fragment with three demands contains ABA or BAB. Neither is a
    # subsequence of the projection, in either reading direction.
    for first in (0, 1):
        for direction in (wire, wire[::-1]):
            source = iter(direction)
            assert not all(any(v == w for v in source) for w in demand[first : first + 3])
    alternate = lap[:2] + ["00", "0"] + lap[4:]
    assert "".join(alternate) == text and Counter(alternate) == Counter(lap)
    other = {i % n for i in accumulate(map(len, alternate))}
    assert gaps - other == {5} and other - gaps == {6}
    if h == 2:
        assert (last, kept, mark) == ("20020110000", {1, 2, 7, 8, 9, 10}, 7)
        assert tape == ["20", "0", "20", "00", "10", "10"]
        # Enumerate every circular parse using the whole physical inventory.
        found = set()
        for order in set(permutations(native)):
            for origin, reading in enumerate(rotations):
                if "".join(order) == reading:
                    found.add(frozenset((origin + i) % n for i in accumulate(map(len, order))))
        assert found == {frozenset(gaps), frozenset(other)}


if __name__ == "__main__":
    for h in range(2, 33):
        check(h)
    print("31 full marked laps checked; h=17 forces at least 17 fragments on 71 bytes")
