"""Independent optimum over interactive protocols for a private output to site II."""

from functools import cache
from itertools import product


def simplify(matrix):
    # Equivalent rows or columns can be replaced by representatives.
    m = sorted(set(matrix))
    c = sorted(set(zip(*m)))
    return tuple(sorted(zip(*c)))


@cache
def cost(matrix):
    if len(matrix) <= 1:
        return 0
    result = 100
    for transpose in (False, True):
        v = tuple(zip(*matrix)) if transpose else matrix
        for subset in range(1, 1 << (len(v) - 1)):
            a, b = [], []
            for i, row in enumerate(v):
                (b if (subset >> i) & 1 else a).append(row)

            def solve(r, transpose=transpose):
                return cost(simplify(zip(*r) if transpose else r))

            result = min(result, 1 + max(solve(a), solve(b)))
    return result


def bits(indices):
    return [
        sum(1 << j for i, j in enumerate(indices) if (v >> i) & 1)
        for v in range(1 << len(indices))
    ]


def test(m, choices):
    sets = [[j for j, s in enumerate(choices) if s == u] for u in range(3)]
    a, b, c = map(bits, sets)

    def value(x):
        return ((x & (x >> m)) & ((1 << m) - 1)).bit_count() & 1

    answer = max(
        cost(simplify([tuple(value(x | y | z) for y in b) for x in a])) for z in c
    )
    k = h = 0
    for u, v in zip(choices[:m], choices[m:]):
        if {u, v} == {0, 1}:
            k += 1
        elif 0 in (u, v):
            h = 1
    assert answer == k + h
    return answer, len(c)


if __name__ == "__main__":
    for m in range(1, 4):
        out = [test(m, u) for u in product(range(3), repeat=2 * m)]
        print(
            "dimension",
            m,
            "placements",
            len(out),
            "conditional",
            sum(n for _, n in out),
            "sum_of_optima",
            sum(q for q, _ in out),
        )
