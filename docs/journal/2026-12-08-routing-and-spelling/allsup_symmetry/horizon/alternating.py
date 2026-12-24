"""A linear-work counterexample for the route-chain metric, with tiny BWT oracles."""

from itertools import product


def inverse(L, p):
    m = len(L) // 2
    assert len(L) == 2 * m and 0 <= p < 2 * m
    assert all(x in "def" for x in L[:m]) and all(x in "abc" for x in L[m:])

    # Each cursor is one of three counters. Both scatters have fixed stream count.
    def starts(alphabet, letters):
        t = 0
        cursors = {}
        for a in alphabet:
            cursors[a] = t
            t += letters.count(a)
        assert t == m
        return cursors

    bottom = starts("def", L[:m])
    top = starts("abc", L[m:])
    q = [0] * m
    for i in range(m):
        b = L[i]
        q[bottom[b]] = (i, b)
        bottom[b] += 1
    table = [None] * m
    first = p
    for j in range(m):
        i, b = q[j]
        a = L[m + j]
        k = top[a]
        top[a] += 1
        table[k] = (i, a + b)
        if m + j == p:
            first = k
    # For a B start we begin one letter earlier. Wrap only that letter.
    res = [""] * (2 * m)
    x = first
    pos = -int(p >= m)
    for i in range(m):
        assert not i or x != first
        x, w = table[x]
        res[pos], res[pos + 1] = w
        pos += 2
    assert x == first
    return "".join(res), table


def check(t, both=True):
    n = len(t)
    rows = sorted((t + t)[j : j + n] for j in range(n))
    if any(a == b for a, b in zip(rows, rows[1:])):
        return 0
    L = "".join(a[-1] for a in rows)
    for start in range(2 if both else 1):
        w = (t + t)[start : start + n]
        p = rows.index(w)
        text, table = inverse(L, p)
        assert text == w
    return 1 + sum(a != b for a, b in zip(L, L[1:]))


word = "bfadaeafcd"
assert check(word) == 10
print("T", word, "L fdedfacaba, primary 3, table", inverse("fdedfacaba", 3)[1])
assert inverse("fdedfacaba", 3)[0] == word
for m in range(1, 6):
    ok = below = 0
    for z in product("012", repeat=2 * m):
        t = "".join(chr(ord("a") + 3 * (j % 2) + int(c)) for j, c in enumerate(z))
        r = check(t)
        ok += bool(r)
        below += m < r
    print(f"m={m} primitive={ok} marks={2 * ok} m<r={below}")
