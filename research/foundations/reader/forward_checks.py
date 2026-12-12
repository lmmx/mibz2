"""Prefix-compatible writing and successive physical reads."""

from itertools import combinations, permutations, chain, product
from collections import defaultdict
from random import Random


def cuts(v):
    return 1 + sum(x + 1 != y for x, y in zip(v, v[1:]))


def ceil(a, b):
    return (a + b - 1) // b


def forward(x, b, s, j):
    k = len(x)
    if j < 4 * k:
        d = min(k, j)
        # d-1 singleton groups and a remaining group
        step = s // d + 1
        totals = tuple(ceil(a, step) for a in x[: d - 1])
        return (totals, tuple(x[d - 1 : -1]))
    step = s // k + 1
    chunks = [ceil(a, step) for a in x]
    total = sum(chunks)
    groups = tuple(sum(chunks[i : i + 2]) for i in range(0, k, 2))
    width = ceil(total, j // (2 * k))
    residue = tuple(a % width for a in chunks[1::2])
    return (groups, residue)


def address(i, n, advice, k, b, s, j):
    group, marks = advice
    if j < 4 * k:
        d = min(k, j)
        step = s // d + 1
        a = step * sum(group[:i]) + sum(marks[: max(0, i - d + 1)])
        return a + n
    step = s // k + 1
    start = step * sum(group[: i // 2])
    if not i % 2:
        return start + n
    end = start + step * group[i // 2]
    width = step * ceil(sum(group), j // (2 * k))
    r = step * marks[i // 2]
    if n < r:
        return end - r + n
    z, t = divmod(n - r, width)
    return end - r - (z + 1) * width + t


def splits(b, k):
    for r in combinations(range(1, b), k - 1):
        yield tuple(h - l for h, l in zip(r + (b,), (0,) + r))


def exercise(k, b, s, j, items):
    count = 0
    book = defaultdict(list)
    for x in items:
        count += 1
        a = forward(x, b, s, j)
        book[a].append(x)
        line = [address(i, z, a, k, b, s, j) for i, w in enumerate(x) for z in range(w)]
        assert 0 <= min(line) <= max(line) < b + s and len(set(line)) == b
        assert cuts(line) <= j
    # Check both restrictions used by the converse, by exposing maximal prefixes
    for a, seq in book.items():
        pos = set([b + s])
        streams = []
        for i, v in enumerate(zip(*seq)):
            p = [address(i, z, a, k, b, s, j) for z in range(max(v))]
            assert cuts(p) <= j
            pos.update(p[i] for i in range(len(p)) if not i or p[i - 1] + 1 != p[i])
            streams.append(p)
        assert len(pos) <= k * j + 1
        cells = sorted(pos)
        from bisect import bisect_right

        for x in seq:
            ends = [p[t - 1] for p, t in zip(streams, x)]
            assert all(cells[bisect_right(cells, y)] - y <= s + 1 for y in ends)
            assert sum(end + 1 != p[0] for end, p in zip(ends, streams[1:])) < j
    return count


def two():
    n = 0
    for p in range(1, 8):
        # unit sets, every storage order. A=0, Z=p+1, U_i=i.
        def route(j):
            return tuple(range(j + 1)) + tuple(range(p + 1, j, -1))

        mid = route(p // 2)
        pos = {x: i for i, x in enumerate(mid)}
        for j in range(p + 1):
            price = cuts([pos[x] for x in route(j)])
            assert price == (2 + abs(j - p // 2) if j != p // 2 else 1)
        best = 100
        for order in permutations(range(p + 2)):
            best = min(best, max(cuts([order[x] for x in route(j)]) for j in (0, p)))
            n += 1
        assert best == 2 + ceil(p, 2)
    return n


def witnesses():
    # Exhaust all maximum address sequences at small sizes, including slack.
    n = 0
    for b, k, s in [(5, 2, 0), (4, 2, 1), (4, 3, 1), (5, 3, 0)]:
        demands = list(splits(b, k))
        for full in product(list(permutations(range(b + s), b - k + 1)), repeat=k):
            legal = defaultdict(list)
            for x in demands:
                y = list(chain(*(p[:t] for p, t in zip(full, x))))
                if len(set(y)) == b:
                    legal[cuts(y)].append(x)
            seq = []
            for j in sorted(legal):
                seq.extend(legal[j])
                n += 1
                if k == 2 and not s:
                    assert len(seq) <= max(1, 2 * j - 3)
                u = {b + s}
                for i, lens in enumerate(zip(*seq)):
                    p = full[i][: max(lens)]
                    assert cuts(p) <= j
                    u.update(
                        p[h] for h in range(len(p)) if not h or p[h - 1] + 1 != p[h]
                    )
                for x in seq:
                    for i, t in enumerate(x):
                        y = full[i][t - 1]
                        assert any(y < h <= y + s + 1 for h in u)
    return n


if __name__ == "__main__":
    print("two endpoints, all storage orders", two())
    print("arbitrary maximum address lists, class caps", witnesses())
    n = 0
    for k in range(2, 6):
        for b in range(k, 14):
            for s in {0, 1, b // 2, b}:
                for j in range(1, b + 1):
                    n += exercise(k, b, s, j, splits(b, k))
    print("small constructed layouts", n)
    g = Random(934802)
    large = 0
    for _ in range(2000):
        k = g.randrange(2, 12)
        b = g.randrange(6 * k, 1200)
        s = g.choice([0, 1, g.randrange(b + 1)])
        j = g.choice([1, k - 1, k, 4 * k, b, g.randrange(1, b + 1)])
        r = sorted(g.sample(range(1, b), k - 1))
        x = tuple(h - l for h, l in zip(r + [b], [0] + r))
        large += exercise(k, b, s, j, [x])
    print("large constructed layouts", large)
