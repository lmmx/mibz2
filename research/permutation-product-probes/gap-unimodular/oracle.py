"""Exact finite oracle for weighted LF. Standard library only."""

from itertools import permutations, product


def lf(column):
    result = [None] * len(column)
    for rank, i in enumerate(sorted(range(len(column)), key=column.__getitem__)):
        result[i] = rank
    return result


def walk(t, words, p, count):
    """Forward first-return words, repeated and truncated even for other cycles."""
    psi = [None] * len(t)
    for i, j in enumerate(t):
        psi[j] = i
    raw = bytearray()
    while len(raw) < count:
        p = psi[p]
        raw.extend(words[p])
    return bytes(raw[:count])


def section(t, words, keep):
    ranks = {r: j for j, r in enumerate(keep)}
    u, labels = [], []
    for row in keep:
        chunks = [words[row]]
        row = t[row]
        while row not in ranks:
            chunks.append(words[row])
            row = t[row]
        u.append(ranks[row])
        labels.append(b"".join(reversed(chunks)))
    return u, labels


def integer_solve(rows, rhs):
    """Fraction-free Bareiss elimination. None iff singular, including a zero last pivot."""
    a = [row + [value] for row, value in zip(rows, rhs, strict=True)]
    k = len(a)
    prev = 1
    for j in range(k):
        h = next((h for h in range(j, k) if a[h][j]), None)
        if h is None:
            return None
        a[j], a[h] = a[h], a[j]
        pivot = a[j][j]
        for i in range(j + 1, k):
            for c in range(j + 1, k + 1):
                v = pivot * a[i][c] - a[i][j] * a[j][c]
                a[i][c], remainder = divmod(v, prev)
                assert not remainder
        prev = pivot
    assert abs(prev) == 1
    g = [0] * k
    for j in reversed(range(k)):
        v = a[j][-1] - sum(a[j][i] * g[i] for i in range(j + 1, k))
        g[j], remainder = divmod(v, a[j][j])
        assert not remainder
    return g


def solve(t, words, p):
    """Construct a reduced system without traversing the row orbit."""
    n = len(t)
    assert sorted(t) == list(range(n)) and 0 <= p < n
    assert len(words) == n and all(words)
    pred = {}
    ends = []
    starts = []
    for i in range(n):
        if i != p and (not i or ends and ends[-1] == i - 1):
            starts.append(i)
        if i + 1 == n:
            break
        if (p not in (i, i + 1) and t[i + 1] == t[i] + 1
                and len(words[i]) == len(words[i + 1])):
            pred[t[i]] = i
        else:
            ends.append(i)
    k = len(ends)
    assert k == len(starts)
    ids = [None] * (n - 1)
    for j, h in enumerate(ends):
        while h is not None:
            assert ids[h] is None
            ids[h] = j
            h = pred.get(h)
    if None in ids:  # adjacency cycle
        return None
    a = []
    for i in starts:
        lo, hi = sorted((i, t[i]))
        row = [0] * k
        for j in ids[lo:hi]:
            row[j] += 1 if i > t[i] else -1
        nz = sum(bool(v) for v in row)
        assert sum(lo <= e < hi for e in ends) <= nz <= min(k, hi - lo)
        a.append(row)
    g = integer_solve(a, [len(words[i]) for i in starts])
    if g is None:
        return None
    x = [0]
    for j in ids:
        x.append(x[-1] + g[j])
    return [v - x[p] for v in x]


def inverse(t, words, p, count):
    x = solve(t, words, p)
    if x is None:
        return walk(t, words, p, count), False
    m = sum(map(len, words))
    raw = bytearray(m)
    for i, j in enumerate(t):
        stop = x[i] if i != p else m
        assert 0 <= x[j] < stop <= m and stop - x[j] == len(words[i])
        raw[x[j]:stop] = words[i]
    return bytes((raw * ((count + m - 1) // m))[:count]), True


def settle(raw, expected=None):
    decoded = bytearray()
    i = 0
    while i < len(raw):
        if raw[i:i + 4] == raw[i:i + 1] * 4:
            if i + 4 == len(raw):
                return "unfinished"
            decoded.extend(raw[i:i + 1] * (4 + raw[i + 4]))
            i += 5
        else:
            decoded.append(raw[i])
            i += 1
    crc = 0xFFFFFFFF
    for c in decoded:
        crc ^= c << 24
        for _ in range(8):
            crc = ((crc << 1) ^ (0x04C11DB7 if crc >> 31 else 0)) & 0xFFFFFFFF
    crc ^= 0xFFFFFFFF
    return "crc" if expected not in (None, crc) else (bytes(decoded), crc)


def check(t, words, p, count):
    expected = walk(t, words, p, count)
    raw, used = inverse(t, words, p, count)
    at = t[p]
    period = 1
    while at != p:
        at = t[at]
        period += 1
    assert used == (period == len(t))
    assert expected == raw and settle(expected) == settle(raw)
    return raw, used


def main():
    assert settle(b"123456789") == (b"123456789", 0xFC891918)
    assert settle(b"aaaa") == "unfinished" and settle(b"aaa", 0) == "crc"
    assert settle(b"aaaa\xff")[0] == b"a" * 259
    for l, p in [(b"baa", 0), (b"bbaa", 0), (b"abb", 1), (b"aba", 2)]:
        words = [bytes([c]) for c in l]
        print(l, p, lf(l), solve(lf(l), words, p), check(lf(l), words, p, len(l)))
    tallies = {name: [0, 0] for name in ("binary", "section", "weighted")}
    for n in range(1, 9):
        for l in product(range(2), repeat=n):
            t = lf(l)
            words = [bytes([c]) for c in l]
            for p in range(n):
                raw, ok = check(t, words, p, n)
                tallies["binary"][ok] += 1
                keep = sorted(set(range(0, n, 2)) | {p})
                u, labels = section(t, words, keep)
                result, ok = check(u, labels, keep.index(p), n)
                assert result == raw
                tallies["section"][ok] += 1
    for n in range(1, 7):
        for t in permutations(range(n)):
            for p in range(n):
                words = [bytes([i, 1, 1])[:1 + (i // 2 + p) % 3] for i in range(n)]
                _, ok = check(t, words, p, sum(map(len, words)))
                tallies["weighted"][ok] += 1
    print("fallback, solved", tallies)


if __name__ == "__main__":
    main()
