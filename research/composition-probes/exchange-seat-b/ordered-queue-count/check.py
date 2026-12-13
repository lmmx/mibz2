"""Replay with python3 check.py. Only the independent oracles store a full P."""

from collections import Counter
from itertools import permutations, product
from random import Random

from reader import read_paths, surviving_counts


def dense(column):
    n = len(column)
    perm = sorted(range(n), key=column.__getitem__)
    first = sorted(column)
    paths = []
    for source in range(n):
        rows = [source]
        for _ in range(4):
            rows.append(perm[rows[-1]])
        if all(first[i] == first[source] for i in rows[1:4]):
            paths.append((first[source], rows))
    visited = set()
    cycles = 0
    for i in range(n):
        if i not in visited:
            cycles += 1
            while i not in visited:
                visited.add(i)
                i = perm[i]
    return paths, cycles


def check_reader(alphabet, stop):
    totals = Counter()
    orientations = Counter()
    for n in range(5, stop + 1):
        for column in product(range(alphabet), repeat=n):
            if len(set(column)) != alphabet:
                continue
            paths, cycles = dense(column)
            if cycles != 1 or not 1 <= len(paths) <= 5:
                continue
            marks = []
            for primary in range(n):
                survivors = [(a, path) for a, path in paths if primary not in path[1:]]
                if len(survivors) == 1:
                    marks.append((primary, *survivors[0]))
            if not marks:
                continue
            totals['columns'] += 1
            totals['multiple_cyclic'] += len(paths) > 1
            positions = [[x for x in range(n) if column[x] == a] for a in range(alphabet)]
            histogram = list(map(len, positions))
            by_byte = {}
            for target in {a for _, a, _ in marks}:
                by_byte[target], _ = read_paths(histogram, list(map(iter, positions)), target)
            if alphabet == 2:
                binary, _ = read_paths(histogram, list(map(iter, positions)), 1, binary=True)
            for primary, target, path in marks:
                assert surviving_counts(by_byte[target], primary) == [path[4]]
                if alphabet == 2:
                    assert surviving_counts(binary, primary) == [path[4]]
                orientations['up' if path[0] < path[1] else 'down'] += 1
                totals['marks'] += 1
    print(f'primitive alphabet={alphabet} through n={stop}: {dict(totals)}, {dict(orientations)}')


PAIRS = ((1, 2), (1, 3), (2, 3))


def family(tapes, p, q, j):
    m = len(tapes[0])
    head = 6 * m + 6
    width = 4 * m + 4
    column = []
    for (a, b), tape in zip(PAIRS, tapes):
        for bit in tape:
            column.extend((b, a) if bit else (a, b))
    column.extend((1, 2, 3))  # Immutable guards.
    column.extend((1, 2, 3))  # One donor of each colour.
    for z in (1, 2, 3):
        start = len(column)
        assert start == head + (z - 1) * width
        earlier = column.count(z)
        assert earlier == (z + 1) * m + 2
        for a, b in PAIRS:
            if z in (a, b):
                column.extend([6 - a - b] * m)
        column.extend([0] * (start + width - len(column)))
        column[start + earlier - 1] = column[start + earlier] = z
    pair = tuple(sorted((p, q)))
    offset = [edge for edge in PAIRS if q in edge].index(pair) * m
    slot = head + (q - 1) * width + offset + j
    donor = 6 * m + 3 + q - 1
    assert column[slot] == 6 - p - q and column[donor] == q
    column[slot], column[donor] = column[donor], column[slot]
    edge = PAIRS.index(pair)
    bit = tapes[edge][j]
    count = 2 * m * edge + 2 * j + (bit if q == pair[0] else 1 - bit)
    start = head + (q - 1) * width + (q + 1) * m + 3
    return column, [start, start - 1, start - 2, slot, count]


def check_lower():
    for m in (1, 2, 3):
        histogram = [6 * m + 6] + [4 * m + 4] * 3
        orbits = Counter()
        for bits in product((0, 1), repeat=3 * m):
            tapes = [bits[i:i + m] for i in range(0, 3 * m, m)]
            for p, q in permutations((1, 2, 3), 2):
                for j in range(m):
                    column, expected = family(tapes, p, q, j)
                    assert [column.count(a) for a in range(4)] == histogram
                    paths, cycles = dense(column)
                    assert paths == [(q, expected)] and 6 * m + 5 not in expected
                    orbits[cycles] += 1
        print(f'adaptive family m={m} n={sum(histogram)}: unique exact paths={sum(orbits.values())}, '
              f'single-orbit={orbits[1]}, orbit count range={min(orbits)}..{max(orbits)}')


def cyclic_column(word):
    n = len(word)
    order = list(range(n))
    rank = list(word)
    step = 1
    while step < n:
        keys = [(rank[x], rank[(x + step) % n]) for x in range(n)]
        order.sort(key=keys.__getitem__)
        nr = [0] * n
        for i in range(1, n):
            nr[order[i]] = nr[order[i - 1]] + (keys[order[i]] != keys[order[i - 1]])
        rank = nr
        if rank[order[-1]] == n - 1:
            break
        step *= 2
    assert rank[order[-1]] == n - 1
    return [word[(x - 1) % n] for x in order], rank[0]


def check_large():
    rng = Random(138)
    word = [1] * 4
    for _ in range(16000):
        word.extend([0] * rng.randrange(1, 4))
        word.extend([1] * rng.randrange(1, 4))
    word.append(0)
    for flip in (0, 1):
        column, primary = cyclic_column([a ^ flip for a in word])
        expected, cycles = dense(column)
        assert cycles == 1 and len(expected) == 1
        positions = [[i for i, symbol in enumerate(column) if symbol == a] for a in (0, 1)]
        result, (cells, wanted) = read_paths(list(map(len, positions)), list(map(iter, positions)),
                                             1, binary=True)
        assert surviving_counts(result, primary) == [expected[0][1][4]]
        print(f'primitive binary n={len(word)} target={1 ^ flip}: '
              f'count={expected[0][1][4]} cells={cells} stored exact ranks={wanted}')


if __name__ == '__main__':
    check_reader(2, 13)
    check_reader(3, 10)
    check_lower()
    check_large()
