"""Exhaust the registered finite domain for labelled first-return bands."""

from itertools import groupby, permutations, product


def cycles(rows, successor):
    """Canonical cycle words, rotated to begin at their smallest row."""
    remaining = set(rows)
    result = []
    while remaining:
        start = min(remaining)
        cycle = [start]
        row = successor[start]
        while row != start:
            cycle.append(row)
            row = successor[row]
        remaining.difference_update(cycle)
        result.append(cycle)
    return result


def verify(p, labels, anchors, original_cycles):
    starts = sorted(anchors)
    words = {}
    dest = {}
    for start in starts:
        row = start
        word = []
        while True:
            word.append(labels[row])
            row = p[row]
            if row in anchors:
                break
        words[start] = tuple(word)
        dest[start] = row

    def band_key(item):
        index, row = item
        # Consecutive original rows have equal row - index.
        return row - index, dest[row] - row, words[row]

    bands = []
    for (_, shift, word), entries in groupby(enumerate(starts), band_key):
        members = [row for _, row in entries]
        bands.append((members[0], members[-1] + 1, shift, word))
    decoded = {
        row: (row + shift, word)
        for lo, hi, shift, word in bands
        for row in range(lo, hi)
    }
    assert decoded == {row: (dest[row], words[row]) for row in starts}
    filtered = []
    for original in original_cycles:
        subset = [row for row in original if row in anchors]
        if subset:
            index = subset.index(min(subset))
            filtered.append(subset[index:] + subset[:index])
    assert cycles(starts, dest) == sorted(filtered)
    a = sum(row - 1 not in anchors for row in starts)
    d = sum(
        p[row] != p[row - 1] + 1 or labels[row] != labels[row - 1]
        for row in range(1, len(p))
    )
    e = sum((row in anchors) != (row - 1 in anchors) for row in range(1, len(p)))
    assert len(bands) <= a + d + e, (p, labels, anchors, bands, a, d, e)
    return len(bands)


def main():
    for n in range(1, 6):
        cases = 0
        largest = 0
        rows = range(n)
        for p in permutations(rows):
            original_cycles = cycles(rows, p)
            for labels in product(range(2), repeat=n):
                for mask in range(1, 1 << n):
                    anchors = {row for row in rows if mask & (1 << row)}
                    largest = max(largest, verify(p, labels, anchors, original_cycles))
                    cases += 1
        print(f"n={n} cases={cases} max_bands={largest}")


if __name__ == "__main__":
    main()
