"""Private stable switches on two consecutive halves of a binary last column."""

from cut_rank import rank2


def run(m):
    d = 1 << m

    def first(mask):
        return [(mask >> i & 1) ^ j for i in range(m) for j in range(2)]

    def g(p):
        return tuple(i for x in (0, 1) for i, y in enumerate(p) if y == x)

    def lap(z):
        i = z[0]
        n = 1
        while i:
            i = z[i]
            n += 1
        return n == 4 * m

    # Compare g directly with the two partial tables and evaluate
    # the rank on all mask pairs, including disallowed fixed points.
    red = [first(k) for k in range(d)]
    cols = [g(p) for p in red]
    rows = []
    for a in range(d):
        s = 0
        q = cols[a]
        for b in range(d):
            t = cols[b]
            v = (
                q[:m]
                + tuple(2 * m + i for i in t[:m])
                + q[m:]
                + tuple(2 * m + i for i in t[m:])
            )
            if m <= 6:
                assert v == g(red[a] + red[b])
            if lap(v):
                s |= 1 << b
        assert not s or a & 1
        rows.append(s)
    columns = 0
    for j in range(d):
        columns |= rows[j]
    assert not columns & ((1 << (1 << (m - 1))) - 1)
    count = sum(x.bit_count() for x in rows)
    rank = rank2(rows)
    assert rank == d // 2
    if m & (m - 1) == 0:
        assert count == d * d // (4 * m)
    print(
        m,
        "length",
        4 * m,
        "fixed masks per side",
        d // 2,
        "one laps",
        count,
        "rank",
        rank,
    )


if __name__ == "__main__":
    for m in range(1, 11):
        run(m)
