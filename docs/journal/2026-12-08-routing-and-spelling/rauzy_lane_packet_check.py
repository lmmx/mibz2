"""Check the change in the union of run ends across a packet of disjoint
right-handed Rauzy moves. Coordinates stay fixed when a move leaves a hole.
"""

from collections import Counter
from dataclasses import dataclass, replace
from itertools import groupby, product


@dataclass(frozen=True)
class Band:
    top: int
    bottom: int
    width: int


def geometry(column):
    groups = [(a, len(tuple(items))) for a, items in groupby(column)]
    starts = []
    row = 0
    for _, width in groups:
        starts.append(row)
        row += width
    bands = {}
    row = 0
    for i in sorted(range(len(groups)), key=lambda i: groups[i][0]):
        width = groups[i][1]
        bands[i] = Band(starts[i], row, width)
        row += width
    lf = [None] * row
    for b in bands.values():
        for j in range(b.width):
            lf[b.top + j] = b.bottom + j
    i = lf[0]
    length = 1
    while i:
        i = lf[i]
        length += 1
    return bands if length == len(column) else None


def ends(bands):
    return (
        {b.top + b.width: i for i, b in bands.items()},
        {b.bottom + b.width: i for i, b in bands.items()},
    )


def moves(bands):
    top, bottom = ends(bands)
    return [(top[c], bottom[c]) for c in sorted(top.keys() & bottom.keys()) if top[c] != bottom[c]]


def landing(bands, move):
    a, b = (bands[i] for i in move)
    if a.width > b.width:
        return a.bottom + a.width - b.width
    if b.width > a.width:
        return b.top + b.width - a.width
    return None


def step(bands, move):
    i, j = move
    a, b = bands[i], bands[j]
    assert a.top + a.width == b.bottom + b.width
    p = landing(bands, move)
    if a.width > b.width:
        bands[i] = replace(a, width=a.width - b.width)
        bands[j] = replace(b, bottom=p)
    elif b.width > a.width:
        bands[j] = replace(b, width=b.width - a.width)
        bands[i] = replace(a, top=p)
    else:
        del bands[i]
        bands[j] = replace(b, bottom=a.bottom)


def packets(available, used=frozenset(), prefix=()):
    if len(prefix) >= 2:
        yield prefix
    for i, move in enumerate(available):
        if used.isdisjoint(move):
            yield from packets(available[i + 1 :], used.union(move), prefix + (move,))


def footprint(bands):
    top, bottom = ends(bands)
    return top.keys() | bottom.keys()


def check(bands, counts):
    before = footprint(bands)
    for packet in packets(moves(bands)):
        targets = [landing(bands, m) for m in packet]
        missing = [p for p in targets if p is not None and p not in before]
        assert max(Counter(missing).values(), default=0) <= 2
        forward, backward = bands.copy(), bands.copy()
        for m in packet:
            step(forward, m)
        for m in reversed(packet):
            step(backward, m)
        assert forward == backward
        assert len(footprint(forward)) == len(before) - len(packet) + len(set(missing))
        counts["packets"] += 1
        counts["shared_landings"] += len(missing) > len(set(missing))


if __name__ == "__main__":
    counts = Counter()
    for alphabet, limit in [(2, 11), (3, 7)]:
        for n in range(2, limit + 1):
            for col in product(range(alphabet), repeat=n):
                bands = geometry(col)
                if bands:
                    counts["input_columns"] += 1
                    check(bands, counts)
    example = geometry("dddaacbb")
    assert example and len(moves(example)) == 2
    assert all(landing(example, m) == 1 for m in moves(example))
    assert 1 not in footprint(example)
    check(example, counts)
    # The parked candidate at 5 changes its own prospective landing after
    # the free tie at 2. Inspect the right-end scheduler's two fresh rows.
    parked = geometry("bbcaacccb")
    top, bottom = ends(parked)
    assert sorted(top.keys() & bottom.keys()) == [2, 5, 9]
    assert landing(parked, (top[5], bottom[5])) == 1
    assert landing(parked, (top[9], bottom[9])) == 7
    assert not {1, 7} & footprint(parked)
    a, b = parked[top[2]], parked[bottom[2]]
    assert a.width == b.width
    assert (2 - a.width, a.bottom + a.width) == (0, 4)
    step(parked, (top[2], bottom[2]))
    top, bottom = ends(parked)
    assert sorted(top.keys() & bottom.keys()) == [5, 9]
    assert landing(parked, (top[5], bottom[5])) == 3 and 3 in footprint(parked)
    assert landing(parked, (top[9], bottom[9])) == 7 and 7 not in footprint(parked)
    assert all(min(parked[top[c]].width, parked[bottom[c]].width) == 1 for c in (5, 9))
    print(dict(counts))
