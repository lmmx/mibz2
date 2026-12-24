"""RLE1 floor-convex coarsening: exact finite witnesses and bounded checks.
The full-byte theorem for d >= 8 uses the three interval certificates below,
monotone prefix/suffix embeddings, and the extremal-count proof in the text.
No timings or corpus data. Standard library only.
"""

from itertools import product
from random import Random


def run(state, w):
    n = 0
    for x in w:
        if state is not None and state[1] == 4:
            state, delta = None, x
        else:
            state, delta = (x, state[1] + 1 if state is not None and state[0] == x else 1), 1
        n += delta
    return state, n


def semantic(w):
    """Exact sparse representation over the entire byte alphabet, not just letters in w."""
    b = w[0]
    base = run(None, w)
    pending = run((b, 4), w)
    return (base, pending, tuple((b, i, r) for i in range(1, 4) if (r := run((b, i), w)) != base))


def full(w):
    return tuple(run(s, w) for s in [None] + [(x, k) for x in range(256) for k in range(1, 5)])


def normal(w):
    b = w[0]
    m = next((j for j, x in enumerate(w) if x != b), len(w))
    if m == len(w):
        return ("run", b, m)
    c = w[m]
    A, LA = run((c, 1), w[m + 1 :])
    B, LB = run(None, w[m + 1 :])
    return ("break", b, m % 5, A, B, m + (b - 1) * (m // 5) + 1 + LA, c - 1 + LB - LA)


def tag(w):
    t = normal(w)
    return ("run", t[1], t[2] % 5) if t[0] == "run" else t[:-2]


def components(keys):
    last = {k: i for i, k in enumerate(keys)}
    out, i = [], 0
    while i < len(keys):
        j, end = i, last[keys[i]]
        while j <= end:
            end = max(end, last[keys[j]])
            j += 1
        out.append((i, end))
        i = end + 1
    return out


def expect(q, d):
    n = q**d
    return [(i, i) for i in range(q)] + [(q, n - q - 1)] + [(i, i) for i in range(n - q, n)]


def expect_tag(q, d):
    n = q ** (d - 1)
    out = [(0, 0), (1, n - 1)]
    out.extend((i * n, (i + 1) * n - 1) for i in range(1, q - 1))
    out.extend(((q - 1) * n, q * n - 2) for _ in range(1))
    return out + [(q * n - 1, q * n - 1)]


def main():
    a = dict(zip("abcd", (0, 1, 254, 255)))
    word = lambda s: tuple(a[x] for x in s)
    witnesses = [
        ("aaaaaaba", "abddddaa"),
        ("abaaaadc", "ddddd adc".replace(" ", "")),
        ("dcaaaadd", "ddddddcd"),
    ]
    previous = None
    for u, v in witnesses:
        u, v = word(u), word(v)
        assert len(u) == len(v) == 8 and u < v
        assert full(u) == full(v) and semantic(u) == semantic(v)
        if previous is not None:
            assert u <= previous <= v
        previous = v
        print("equal endpoint summaries", u, v, semantic(u))
    assert word(witnesses[0][0]) == (0,) * 6 + (1, 0)
    assert previous == (255,) * 6 + (254, 255)
    # The obstruction is even stronger than losing the first byte: same tail,
    # both genuine counters and tracks, different head residue, same convex class.
    u, v, x, y = map(lambda s: tuple(map(int, s)), ("00000010", "01222200", "00000012", "00000102"))
    assert u < x < v and u < y < v and full(u) == full(v) and normal(u) == normal(v)
    assert normal(x)[2] != normal(y)[2] and normal(x)[:2] == normal(y)[:2]
    assert normal(x)[3:] == normal(y)[3:] and x[-2:] != y[-2:] and x[-1] == y[-1] == 2
    assert x[-2] != 2 and y[-2] != 2 and full(x) != full(y)
    print("residual witness", x, y, normal(x), normal(y))
    # Five genuinely distinct head phases, with identical tail and counters.
    U, V = map(lambda s: tuple(map(int, s)), ("10111122", "12222202"))
    assert normal(U) == normal(V) and full(U) == full(V)
    residues = ["11111001", "10222121", "11022201", "11102221", "11110221"]
    values = set()
    for r, s in enumerate(residues):
        w = tuple(map(int, s))
        assert U < w < V and w[-1] == 1 and w[-2] != 1
        assert normal(w) == ("break", 1, r, (1, 1), (1, 1), 8, -1)
        values.add(full(w))
        print(
            "five-way head residue",
            r,
            s,
            [run(z, w)[1] for z in (None, (1, 1), (1, 2), (1, 3), (1, 4))],
        )
    assert len(values) == 5
    # A quotient of the ungraded evaluation cannot separate central classes
    # by length. Appending any common suffix preserves equality and centrality.
    U, V = map(lambda s: tuple(map(int, s)), ("00122210", "000000010"))
    assert full(U) == full(V) and len(U) == 8 and len(V) == 9
    assert len(set(U[:-1])) > 1 and len(set(V[:-1])) > 1
    print("adjacent-depth bridge", U, V, semantic(U))
    # Small alphabets contain both unit byte 1 and their extremal letters.
    # These checks concern the full entry-state domain through semantic().
    total = 0
    finite_total = 0
    for A, depths in [
        ((0, 1), range(7, 13)),
        ((0, 1, 2), range(7, 11)),
        ((0, 1, 2, 3), range(7, 10)),
        ((0, 1, 254, 255), range(7, 9)),
    ]:
        for d in depths:
            ws = list(product(A, repeat=d))
            q = len(A)
            assert components([tag(w) for w in ws]) == expect_tag(q, d)
            finite_total += len(ws)
            if d >= 8:
                p = components([semantic(w) for w in ws])
                assert p == expect(q, d), (A, d, p[:20])
                total += len(ws)
                print("floor", A, d, "words", len(ws), "components", len(p))
    # For the mathematical singleton proof, inspect the phase potential law
    # and compare sparse semantic equality with the full entry-state domain.
    rng = Random(20261208)
    for _ in range(300):
        w = tuple(rng.randrange(256) for _ in range(rng.randrange(1, 30)))
        base, pending, overrides = semantic(w)
        ov = {(b, k): r for b, k, r in overrides}
        rec = tuple(
            pending if k == 4 else ov.get((b, k), base) for b, k in product(range(256), range(1, 5))
        )
        assert (base,) + rec == full(w)
    print(
        "finite tag word checks",
        finite_total,
        "semantic floor word checks",
        total,
        "full-domain sparse checks",
        300,
    )


if __name__ == "__main__":
    main()
