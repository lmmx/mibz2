"""Boolean transitions for complete canonical profiles."""

from collections import deque, Counter
from math import gcd
from functools import reduce


def profiles(n, limit):
    def walk(m, h, p, room):
        if m == 0:
            yield p
        elif h < n and 2 * m <= room:
            for k in range(min(room - 2 * m, 2 * m) + 1):
                yield from walk(k, h + 1, p + (2 * m - k,), room - (2 * m - k))

    yield from walk(1, 0, (), limit)


def transitions(counts):
    parents = 1
    offset = 0
    step = [[], []]
    for c in counts:
        for i in range(parents):
            for b in [0, 1]:
                j = i * 2 + b
                step[b].append(0 if j < c else offset + parents + j - c)
        offset += parents
        parents = 2 * parents - c
    assert parents == 0
    return step


def breadth(D):
    a, b = D
    start = frozenset(range(len(a)))
    q = deque([(start, "")])
    seen = {start}
    best = (len(a), "")
    while q:
        z, w = q.popleft()
        if len(z) < best[0]:
            best = (len(z), w)
            if len(z) == 1:
                return best
        for i, t in enumerate(D):
            x = frozenset(t[j] for j in z)
            if x not in seen:
                seen.add(x)
                q.append((x, w + str(i)))
    return best


if __name__ == "__main__":
    for h in range(1, 13):
        cases = 0
        counts = Counter()
        bad = []
        ceiling = 14
        for v in profiles(h, ceiling):
            if len(v) < h:
                continue
            d = reduce(gcd, (j + 1 for j, w in enumerate(v) if w))
            n, seed = breadth(transitions(v))
            counts[d, n] += 1
            if d != n:
                bad.append((v, d, n, seed))
            cases += 1
        print(h, cases, dict(counts), bad[:2])
