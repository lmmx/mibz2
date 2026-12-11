"""Exercise a single packed table across periodic, growing and shrinking blocks."""
from itertools import permutations
from random import Random

EXCLUDED = 1 << 20
MASK = (1 << 32) - 1
MAX_BLOCK = 900_000


def check(table, successor, order, mark, words):
    """All assertions use the explicit successor walk as an independent oracle."""
    m = len(successor)
    n = sum(map(len, words))
    assert 0 < m <= n <= MAX_BLOCK
    if len(table) < m:
        table.extend([0] * (m - len(table)))
    assert all(value <= EXCLUDED for value in table)
    for x in order:
        if x == mark:
            continue
        target = successor[x]
        cursor = (len(words[x]) << 32) + target
        while table[cursor & MASK] > EXCLUDED:
            cursor += table[cursor & MASK]
        table[x] = cursor - x
        assert table[x] > EXCLUDED

    cursor = (len(words[mark]) << 32) + successor[mark]
    while cursor & MASK != mark:
        cursor += table[cursor & MASK]
    period = cursor >> 32
    assert len(words[mark]) <= period <= n

    table[mark] = period
    output = bytearray(period)
    output[:len(words[mark])] = words[mark]
    for x in reversed(order):
        if x == mark:
            continue
        packed = table[x] + x
        y, length = packed & MASK, packed >> 32
        if x == y or table[y] == EXCLUDED:
            table[x] = EXCLUDED
        else:
            at = table[y] - length
            assert 0 <= at <= period - len(words[x])
            output[at:at + len(words[x])] = words[x]
            table[x] = at

    expected = bytearray(words[mark])
    x = successor[mark]
    while x != mark:
        assert table[x] == len(expected)
        expected.extend(words[x])
        x = successor[x]
    assert output == expected and len(expected) == period
    assert table[mark] == period and max(table) <= EXCLUDED
    return period < n


def main():
    total = 0
    short = 0
    rng = Random(12345)
    table = [EXCLUDED] * 2
    # Change the largest assigned / excluded slot and leave the suffix untouched
    # on every shrinking block. Long encoded words and the largest legal block
    # exercise the upper limit of settled offsets.
    for lengths in ([1, 2, 3], [1, 899_999], [900_000], [1, 2, 3, 4, 5],
                    [15, 16, 17, 31, 32, 33, 4095, 4096, 4097, 32_769, 65_537]):
        m = len(lengths)
        words = [bytes([i]) * size for i, size in enumerate(lengths)]
        for successor in (list(range(m)), list(range(1, m)) + [0]):
            for mark in range(m):
                order = rng.sample(range(m), m)
                short += check(table, successor, order, mark, words)
                total += 1
    for m in (5, 2, 4, 1, 3):
        words = [bytes([i]) * (1 + i % 3) for i in range(m)]
        for successor in permutations(range(m)):
            for mark in range(m):
                for order in (list(range(m)), list(reversed(range(m))), rng.sample(range(m), m)):
                    short += check(table, successor, order, mark, words)
                    total += 1
    print(f'{total} consecutive blocks, {short} with off-cycle rows, one reused table, all exact')


if __name__ == '__main__':
    main()
