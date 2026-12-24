"""Acquire the two ends of each long run from FM intervals, then compute offsets.

This reference substitutes the exact suffix-array rank for the marked-orbit
primitive. The represented coordinate function is a list of disjoint
arithmetic progressions of exceptional byte positions. All coordinates are
physical encoded positions with a fresh decoder at zero.
"""

from bisect import bisect_right
from itertools import groupby, product
from random import Random


def endpoints(column, psi, mark_position):
    n = len(column)
    alphabet = sorted(set(column))
    if len(alphabet) == 1:
        return [(0, n, alphabet[0], None)] if n >= 4 else []
    physical = []
    for x in alphabet:
        base = sum(y < x for y in column)
        lo, hi = 0, n
        for _ in range(4):
            lo, hi = base + column[:lo].count(x), base + column[:hi].count(x)
        lo5, hi5 = base + column[:lo].count(x), base + column[:hi].count(x)
        starts = [mark_position(j) for j in range(lo, hi) if column[j] != x]
        ends = []
        for j in (*range(lo, lo5), *range(hi5, hi)):
            row = j
            for _ in range(5):
                row = psi[row]
            # L[Psi(e)] is the byte at e, four steps beyond the mark.
            ends.append(((mark_position(j) + 4) % n, column[row]))
        ends.sort()
        assert len(starts) == len(ends)
        ends_at = [p for p, _ in ends]
        for s in starts:
            e, next_byte = ends[bisect_right(ends_at, s) % len(ends)]
            if s < e:
                physical.append((s, e, x, next_byte))
            else:
                if n - s >= 4:
                    physical.append((s, n, x, None))
                if e >= 4:
                    physical.append((0, e, x, next_byte))
    return sorted(physical)


def progressions(n, runs):
    result = []
    previous_end = -1
    previous_pending = False
    for index, (s, e, x, following) in enumerate(runs):
        pending = previous_end == s and previous_pending
        phase = 4 if pending else 0
        first = s + 4 - phase
        if first < e and x != 1:
            result.append((first, (e - 1 - first) // 5 + 1, x - 1))
        previous_end, previous_pending = e, (phase + e - s) % 5 == 4
        next_long = index + 1 < len(runs) and runs[index + 1][0] == e
        if previous_pending and e < n and not next_long and following != 1:
            result.append((e, 1, following - 1))
    return result


def oracle(word):
    gains = []
    phase = 0
    previous = None
    for x in word:
        if phase == 4:
            gains.append(x)
            previous, phase = None, 0
        else:
            gains.append(1)
            phase = phase + 1 if x == previous else 1
            previous = x
    return gains


def check(word):
    n = len(word)
    rotations = [word[j:] + word[:j] for j in range(n)]
    if len(set(rotations)) != n and len(set(word)) != 1:
        return 0
    sa = sorted(range(n), key=rotations.__getitem__)
    isa = {p: j for j, p in enumerate(sa)}
    column = tuple(word[p - 1] for p in sa)
    psi = [isa[(p + 1) % n] for p in sa]
    marks = endpoints(column, psi, sa.__getitem__)
    actual_runs = []
    s = 0
    for x, group in groupby(word):
        e = s + sum(1 for _ in group)
        if e - s >= 4:
            actual_runs.append((s, e, x, word[e] if e < n else None))
        s = e
    assert marks == actual_runs
    aps = progressions(n, marks)
    starts = [p for p, _, _ in aps]
    correction = [0]
    for _, count, delta in aps:
        correction.append(correction[-1] + count * delta)
    total = 0
    for p, gain in enumerate([0, *oracle(word)]):
        total += gain
        i = bisect_right(starts, p - 1) - 1
        value = p
        if i >= 0:
            first, count, delta = aps[i]
            value += correction[i] + min(count, (p - 1 - first) // 5 + 1) * delta
        assert value == total
    return 1


def main():
    checked = sum(
        check(word)
        for alphabet, depth in [((0, 2), 10), ((0, 1, 2), 7)]
        for size in range(1, depth + 1)
        for word in product(alphabet, repeat=size)
    )
    rng = Random(6157)
    for _ in range(600):
        word = tuple(
            x for _ in range(8) for x in [rng.choice((0, 1, 2, 7, 255))] * rng.randint(1, 20)
        )
        seam = rng.randrange(len(word))
        checked += check(word[seam:] + word[:seam])
    print(f"{checked} anchored blocks: every long interval and every prefix offset matched.")


if __name__ == "__main__":
    main()
