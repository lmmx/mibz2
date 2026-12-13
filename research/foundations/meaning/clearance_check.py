"""Finite adversarial checks for carrier refresh and saturation in a different implementation."""

import itertools as it
from functools import lru_cache


def monotone(a):
    return tuple(it.accumulate(a, max))


def order(q):
    return all(a < b for a, b in zip(q, q[1:]))


def hidden():
    queries = 0
    edits = 0
    for m in range(1, 6):
        # Along one side from the outer edge. The complementary direction follows by reflection.
        for a in [
            tuple(2 * i + 1 for i in range(m)),
            tuple(i + i // 2 for i in range(m)),
        ]:
            for p in it.permutations(range(m)):
                for b in it.product((1, 2, 3), repeat=m):
                    r = monotone(b[i] for i in p)
                    t = [r[0]] * m
                    v = [None] * m
                    for z in range(m):
                        if b[z] <= r[0]:
                            v[z] = a[z]

                    def base(y):
                        return [
                            i
                            + max(
                                [0]
                                + [
                                    w - j
                                    for j, w in enumerate(y[: i + 1])
                                    if w is not None
                                ]
                            )
                            for i in range(m)
                        ]

                    s = base(v)
                    for i, limit in zip(p[1:], r[1:]):
                        obligations = [
                            z for z in range(i, m) if min(b[i : z + 1]) > t[z]
                        ]
                        charged = []
                        for z in range(i, m):
                            if v[z] is not None:
                                break
                            charged.append(z)
                            if b[z] <= limit:
                                v[z] = a[z]
                        assert obligations == charged
                        nx = base(v)
                        for z in reversed(charged):
                            s[z] = nx[z]
                            t[z] = limit
                            assert order(s) and all(w <= f for w, f in zip(s, a))
                            edits += 1
                        assert s == nx and s[i] == a[i]
                        for j in range(m):
                            assert max(
                                [-1] + [h for h in range(j + 1) if v[h] is not None]
                            ) == max([-1] + [h for h in range(j + 1) if b[h] <= t[j]])
                    assert tuple(s) == a
                    queries += 1
    print("reveal cases", queries, "ordered edits", edits)


@lru_cache(None)
def price(one, r):
    # All subsets of deadlines to perform a write after the mandatory initial one.
    n = len(r)
    choices = []
    for bits in it.product((0, 1), repeat=n - 1):
        w = (1,) + bits
        stored = 0
        for u, v, x in zip(r, one, w):
            if x:
                stored = u
            if stored < v:
                break
        else:
            choices.append(tuple(it.accumulate(w)))
    best = tuple(map(min, zip(*choices)))
    assert best in choices
    return best


def direct(request, r):
    m = len(r)
    bills = []
    for q in range(2):
        bills.append(price(tuple(req if j == q else 0 for j, req in request), r))
    return tuple(sum(x) for x in zip(*bills))


def test(request, s, f, available, start):
    n = len(request)
    r = (f,) * n
    for iteration in range(n * f + 2):
        used = 2
        last = [r[0], r[0]]
        y = []
        ws = []
        for t, (cell, need), amt in zip(r, request, available):
            if last[cell] < need:
                last[cell] = t
                used += 1
            y.append((start + amt - used) // 2)
            ws.append(used)
        assert direct(request, r) == tuple(ws)
        z = tuple(it.accumulate((min(x, f) for x in reversed(y)), min))[::-1]
        if any(x < l for x, l in zip(z, s)):
            return None, iteration + 1
        if z == r:
            return r, iteration + 1
        r = z
    raise ArithmeticError


def all_cases():
    trials = profs = longest = 0
    for n in range(1, 5):
        f = 3
        choices = list(it.combinations_with_replacement(range(1, f + 1), n))
        inputs = [(i, x) for i in (0, 1) for x in (1, 2, 3)]
        for request in it.product(inputs, repeat=n):
            s = monotone(x for i, x in request)
            menu = []
            for r in choices:
                if any(i < j for i, j in zip(r, s)):
                    continue
                w = direct(request, r)
                menu.append((r, tuple(2 * a + b for a, b in zip(r, w))))
                profs += 1
            for delta in it.product((0, 1, 4), repeat=n - 1):
                amt = tuple(it.accumulate((0,) + delta))
                ls = [max(a - b for a, b in zip(c, amt)) for r, c in menu]
                value = min(ls)
                opt, steps = test(request, s, f, amt, value)
                assert opt == tuple(
                    map(max, zip(*(r for z, (r, c) in zip(ls, menu) if z == value)))
                )
                fail, k = test(request, s, f, amt, value - 1)
                assert fail is None
                trials += 1
                longest = max(longest, steps, k)
    print(
        "deadline instances",
        trials,
        "viable profiles before prices",
        profs,
        "largest fixed point evaluations",
        longest,
    )


if __name__ == "__main__":
    hidden()
    all_cases()
