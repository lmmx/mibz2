"""Independent dense inverse LF checks both the reader and the one-orbit family."""

from array import array
from collections import Counter
from itertools import product
from random import Random
from reader import strict_count


def dense(last):
    zero = array('I', (i for i, bit in enumerate(last) if not bit))
    one = array('I', (i for i, bit in enumerate(last) if bit))
    perm = zero + one
    x = perm[0]
    period = 1
    while x:
        x = perm[x]
        period += 1
    if period != len(last):
        return None
    z = len(zero)
    heights = [0] * z
    returns = []
    for source in range(z):
        x = perm[source]
        age = 0
        while x >= z:
            age += 1
            x = perm[x]
        heights[x] = age
        returns.append(x)
    actual = sum(a > b for a, b in zip(heights, sorted(heights)))
    return heights, returns, actual


def tiny():
    total = 0
    capacities = set()
    for n in range(2, 16):
        for word in product((0, 1), repeat=n):
            last = bytes(word)
            output = dense(last)
            if not output:
                continue
            heights, _, exact = output
            z = len(heights)
            hist = sorted(Counter(heights).items())
            got, capacity = strict_count(iter(last[:z]), iter(last[z:]), hist)
            assert got == exact
            capacities.add(capacity)
            total += 1
    print(f'exhaustive binary through n=15: {total} primitive columns, '
          f'{len(capacities)} distinct packed capacities')


def family(digits, k, selected):
    """Each digit is duplicated. The selected data group has index 2*selected+1."""
    m = 1 + 2 * len(digits)
    D = 5 * m
    z = k * D
    select_group = 2 * selected + 1
    target = [None] * D  # One sorted list, of length k, per height.

    def block(b):
        return list(range(b * k, (b + 1) * k))

    for i in range(m):
        lo, bypass = 2 * i, 2 * i + 1
        left = 2 * m + 3 * i
        test, right = left + 1, left + 2
        prev = 2 * m + 3 * ((i - 1) % m)
        x, y = block(left), block(right)
        if i == 0:
            first = x[1:] + y[-1:]
            other = x[:1] + y[:-1]
        else:
            u = digits[(i - 1) // 2]
            first = x[:k-u] + y[:u]
            other = x[k-u:] + y[u:]
        target[lo] = first
        target[bypass] = block(test)
        if i == select_group:
            target[prev] = block(lo)
            target[prev + 2] = block(bypass)
            target[test] = other
        else:
            target[prev] = block(bypass)
            target[prev + 2] = other
            target[test] = block(lo)

    live = list(range(z))
    ys = bytearray()
    for removed in target:
        assert len(removed) == k and removed == sorted(removed)
        drop = set(removed)
        ys.extend(x not in drop for x in live)
        live = [x for x in live if x not in drop]
    assert not live
    prefix = sum(z - k * r for r in range(2 * m))
    return bytes([1]) * z, bytes(ys), prefix, [x for band in target for x in band]


def grid(g, k, samples=None):
    m, D = 2 * g + 1, 5 * (2 * g + 1)
    n = k * D * (D + 3) // 2
    hist = [(h, k) for h in range(1, D + 1)]
    rng = Random(452 + g * 19 + k)
    if samples is None:
        worlds = product(range(k + 1), repeat=g)
        selectors = list(range(g))
    else:
        worlds = [tuple(rng.randrange(k + 1) for _ in range(g)) for _ in range(samples)]
        selectors = sorted({0, g // 2, g - 1})
    suffix = {}
    trials = 0
    for digits in worlds:
        prefix = None
        for i in selectors:
            xs, ys, cut, want = family(digits, k, i)
            assert len(xs) + len(ys) == n
            if prefix is None:
                prefix = ys[:cut]
            assert prefix == ys[:cut]
            if i not in suffix:
                suffix[i] = ys[cut:]
            assert suffix[i] == ys[cut:]
            out = dense(xs + ys)
            assert out is not None
            heights, ret, exact = out
            assert ret == want and sorted(Counter(heights).items()) == hist
            assert exact == 2*m*k + k + digits[i]
            got, capacity = strict_count(iter(xs), iter(ys), hist)
            assert (got, capacity) == (exact, D * k.bit_length())
            trials += 1
    print(f'g={g} k={k} D={D} n={n}: {trials} primitive selector inputs, '
          f'packed counter bits={D*k.bit_length()}')


if __name__ == '__main__':
    tiny()
    for g, k in [(2, 1), (3, 2), (4, 2), (3, 4), (4, 3)]:
        grid(g, k)
    for g, k in [(12, 8), (32, 8), (5, 128)]:
        grid(g, k, samples=2)
