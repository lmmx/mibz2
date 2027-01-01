"""Finite checks on all last columns, including those invalid as one full BWT cycle."""

from collections import Counter
from itertools import product


def check(column, S, counts):
    """Check LF first returns, labels, cycle length and every possible mark."""
    n = len(column)
    order = sorted(range(n), key=column.__getitem__)
    f = [order.index(x) for x in range(n)]
    B = {f[x] for x in S}
    T = set(range(n)) - S
    E = B & T
    # Partition adjacent thick rows by character. Artificial cuts are checked by
    # the captured-strip oracle. Adjacent thin rows form a gap regardless of label.
    group = [None if x in S else column[x] for x in range(n)]

    def right(x):
        i = x + 1
        while i < n and group[i] == group[x]:
            i += 1
        return i - x

    def path(e):
        w = []
        x = e
        while x in T:
            w.append(x)
            x = f[x]
            assert len(w) <= n
        return tuple(w), x

    images = {x: ((), x) for x in B & S}
    removed = set()
    todo = set(E)
    while todo:
        e = min(todo)
        chain, z = path(e)
        d = min(right(a) for a in (*chain, z))
        j = 1
        while e + j in E:
            j += 1
        d = min(d, j)
        assert d > 0
        for i in range(d):
            w, y = path(e + i)
            assert w == tuple(x + i for x in chain) and y == z + i
            assert not removed.intersection(w)
            removed.update(w)
            assert y in S - B
            images[e + i] = (tuple(column[x] for x in w), y)
            todo.remove(e + i)
        if len(set(column[z : z + d])) > 1:
            counts["mixed_families"] += 1

    assert set(images) == B
    assert {z for _, z in images.values()} == S
    assert {f[z] for _, z in images.values()} == B
    left = T - removed
    assert {f[x] for x in left} == left
    assert sum(1 + len(w) for w, _ in images.values()) == n - len(left)
    counts["sections"] += 1
    counts["disconnected"] += bool(left)
    for p in sorted(S):
        counts["marks"] += 1
        counts["relocated_marks"] += p not in B
        x = p
        raw = []
        for _ in range(n):
            raw.append(column[x])
            x = f[x]
        b = f[p]
        emitted = [column[p]]
        visits = 0
        while True:
            w, z = images[b]
            emitted.extend(w)
            emitted.append(column[z])
            b = f[z]
            visits += 1
            assert visits <= len(S)
            if b == f[p]:
                break
        period = len(emitted) - 1
        assert emitted[0] == emitted[-1]
        assert (visits == len(S) and not left) == (period == n)
        counts["short"] += period < n
        counts["truncated"] += n % period != 0
        # A short cycle must retire. Even if repeated to n bytes by the reference,
        # origin and order must agree, including partial last words.
        got = (emitted[:-1] * ((n + period - 1) // period))[:n]
        assert got[::-1] == raw[::-1]
        if period == n:
            assert raw == emitted[:-1]


def run():
    """Enumerate all nonempty retained sets for the two finite column families."""
    total = Counter()
    for radix, limit in ((2, 9), (3, 6)):
        for n in range(1, limit + 1):
            c = Counter()
            for col in product(range(radix), repeat=n):
                c["columns"] += 1
                for mask in range(1, 1 << n):
                    check(col, {x for x in range(n) if mask >> x & 1}, c)
            print(radix, n, dict(sorted(c.items())))
            total.update(c)
    print("All", dict(sorted(total.items())))
    assert all(
        total[k]
        for k in ("short", "truncated", "mixed_families", "disconnected", "relocated_marks")
    )


if __name__ == "__main__":
    run()
