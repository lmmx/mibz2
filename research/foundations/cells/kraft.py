"""Exhaust raw-window contribution theorem on small prefix trees."""

from functools import lru_cache
from collections import Counter, defaultdict
from itertools import product


@lru_cache(None)
def trees(n):
    return (
        (None,)
        if n == 1
        else tuple((s, t) for k in range(1, n) for s in trees(k) for t in trees(n - k))
    )


@lru_cache(None)
def words(t):
    if t is None:
        return ("",)
    return tuple(str(b) + w for b, v in enumerate(t) for w in words(v))


def check(t, b, canonical):
    L = words(t)
    steps = {w[:k] for w in L for k in range(len(w))}

    def rank(s):
        return sum(w < s for w in L)

    out = defaultdict(set)
    exact = defaultdict(set)
    pending = defaultdict(set)
    symbols = set()
    key = {}
    letters = dict(zip(L, range(len(L))))
    for i in steps:
        for u in map("".join, product("01", repeat=b)):
            s = i
            v = []
            w = ""
            for bit in u:
                s += bit
                if s not in steps:
                    v.append(letters[s] - (rank(i) if not v else 0))
                    if len(v) > 1:
                        w += s
                    s = ""
            a = tuple(v)
            z = a + (rank(s) - (0 if v else rank(i)),)
            n = len(v)
            q = tuple(w[len(s) :] for w in L if w.startswith(s))
            symbols.add(z)
            pending[n].add(z)
            if v:
                out[n].add(a)
                exact[n, q].add(z)
                if canonical:
                    for more in (0, 1):
                        p = w + (s if more else "")
                        y = z if more else a
                        x = (
                            n,
                            q if more else None,
                            p + format(v[0], f"0{b - len(p)}b"),
                        )
                        assert len(x[-1]) == b and key.setdefault(x, y) == y
    return (
        max(map(len, out.values())),
        max(map(len, exact.values())),
        max(len(a) for n, a in pending.items() if n),
        len(symbols),
    )


def main():
    tab = Counter()
    for n in range(2, 10):
        for t in trees(n):
            L = words(t)
            d = list(map(len, L))
            canonical = d == sorted(d)
            for b in range(1, 7):
                if not canonical and b > 3:
                    continue
                z = check(t, b, canonical)
                tab[canonical] += 1
                if canonical:
                    assert max(z[:2]) <= 2**b and z[3] <= b * 2**b + n
                for j, x in enumerate(z[:3]):
                    if x > 2**b and not tab[j + 10, canonical]:
                        print(
                            "first failure",
                            canonical,
                            "category",
                            j,
                            "b",
                            b,
                            "words",
                            L,
                            "maxima",
                            z,
                        )
                        tab[j + 10, canonical] += 1
    for c in (False, True):
        print("cases", c, tab[c])


if __name__ == "__main__":
    main()
