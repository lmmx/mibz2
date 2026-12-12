"""Pair of answers and the common table payload for the selector experiment."""

from lastbit import body, bwt, crc, emit_mtf, patch


def answer_pair(n):
    d = 512
    k = n - 3 * d - 150
    assert k >= 198
    words = [
        bytearray([102]) + body(3, 102, d - 2, 101),
        bytearray([103]) + body(3, 102, k, 413) + bytearray(range(105, 253)),
        bytearray([104]) + body(3, 102, d - 2, 33),
        bytearray([253]) + body(3, 102, d - 2, 47),
    ]
    t = ((0, 2, 1, 2), (0, 2, 1, 0))
    orders = ((2, 3, 0, 1), (3, 0, 2, 1))
    y, x, key = patch(words, orders, t, 2)
    assert len(x) == len(y) == n and crc(x) == crc(y) and x[0] == 0 and y[0] == 1
    a, p = bwt(x)
    b, q = bwt(y)
    assert p == q == 1 and a[:-1] == b[:-1]
    assert a[-1] == 0 and b[-1] == 2 and set(a) == set(b) == set(range(254))
    assert not any(
        w[i] == w[i + 1] == w[i + 2] == w[i + 3] for w in (x, y) for i in range(n - 3)
    )
    u, v = emit_mtf(a), emit_mtf(b)
    assert u[:-1] == v[:-1] and (u[-1], v[-1]) == (151, 150)
    assert not {150, 151}.intersection(u[:-149])
    assert not {150, 151}.intersection(u[-50:-1])
    return (x, y), u, key


if __name__ == "__main__":
    for n in (6000, 899978):
        pair, u, key = answer_pair(n)
        print(n, len(u), u[:10].hex(), list(u[-154:-135]), list(u[-5:]))
        print(
            [i for i, c in enumerate(u) if c in (150, 151)], hex(key), hex(crc(pair[0]))
        )
