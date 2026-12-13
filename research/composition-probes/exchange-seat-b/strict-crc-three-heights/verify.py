"""Dense inverse LF, streaming CRC, and per-bit certificates for the lower bound."""

from collections import Counter, defaultdict
from itertools import combinations, product
from pathlib import Path
import sys

from three_height import crc, crc_byte, selector, strict_crc_two_heights

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'strict-second-count'))
from check import dense as dense_inverse


def small_reader():
    tested = gaps = with_zeros = 0
    for n in range(2, 16):
        for word in product(range(2), repeat=n):
            column = bytes(word)
            oracle = dense_inverse(column)
            if oracle is None:
                continue
            heights = oracle[0]
            hist = sorted(Counter(heights).items())
            positive = [h for h, c in hist if h > 0]
            if len(positive) > 2:
                continue
            z = len(heights)
            expected = crc(int(h > k) for h, k in zip(heights, sorted(heights)))
            assert strict_crc_two_heights(iter(column[:z]), iter(column[z:]), hist) == expected
            tested += 1
            gaps += any(b-a > 1 for a,b in zip([0]+positive, positive))
            with_zeros += hist[0][0] == 0
    print(f'two-height reader: {tested} primitive columns through n=15, '
          f'{gaps} with gaps, {with_zeros} with height zero')


def gf2_rank(values):
    pivots = {}
    for v in values:
        while v:
            p = v.bit_length()-1
            if p not in pivots:
                pivots[p] = v
                break
            v ^= pivots[p]
    return len(pivots)


def adjacent_rank():
    assert crc(b'123456789') == 0xFC891918
    v = crc(b'\x00\x01') ^ crc(b'\x01\x00')
    vectors = []
    for _ in range(64):
        vectors.append(v)
        v = crc_byte(crc_byte(v, 0), 0)
    ranks = [gf2_rank(vectors[i:i+32]) for i in range(33)]
    assert set(ranks) == {32}
    print(f'CRC-32/BZIP2 check vector fc891918, adjacent delta {vectors[0]:08x}, '
          '32 consecutive two-byte shifts have GF(2) rank 32')


def verify_selector(inner, s):
    m = len(inner)//2
    xs, sweeps, heights = selector(inner, s)
    dense = dense_inverse(xs + b''.join(sweeps))
    assert dense is not None and bytes(dense[0]) == heights
    assert dense[2] == m+s
    expected = bytes([1])*m + bytes(h == 3 for h in heights[m:3*m]) + bytes(m)
    flags = bytes(h > k for h, k in zip(dense[0], sorted(dense[0])))
    assert flags == expected
    return sweeps[0], b''.join(sweeps[1:]), crc(flags)


def grid(m):
    m2 = 2*m
    suffix, pool = {}, defaultdict(list)
    inputs = 0
    for ones in combinations(range(m2), m):
        inner = bytearray(m2)
        for i in ones:
            inner[i] = 1
        if dense_inverse(inner) is None:
            continue
        prefix, receipts = None, []
        for s in range(1, m+1):
            first, last, value = verify_selector(inner, s)
            if prefix is not None:
                assert first == prefix
            prefix = first
            assert last == suffix.setdefault(s, last)
            receipts.append(value)
        counts = tuple(inner[i]+inner[i+1] for i in range(0, m2, 2))
        pool[counts].append((ones, receipts))
        inputs += 1
    compared = 0
    # Difference induced by moving a single flag across an adjacent middle pair.
    delta = crc(b"\x01\x00") ^ crc(b"\x00\x01")
    for _ in range(m):
        delta = crc_byte(delta, 0)
    pair_delta = [0] * m
    for pair in reversed(range(m)):
        pair_delta[pair] = delta
        delta = crc_byte(crc_byte(delta, 0), 0)
    for candidates in pool.values():
        for (left, l_crc), (right, r_crc) in combinations(candidates, 2):
            i = max(i for i, (a, b) in enumerate(zip(left,right)) if a!=b)
            assert abs(left[i] - right[i]) == 1
            observed = l_crc[m-i-1] ^ r_crc[m-i-1]
            assert observed == pair_delta[left[i]//2] != 0
            compared += 1
    print(f'm={m}: {inputs} primitive inner columns, {inputs*m} selector worlds, '
          f'{compared} equal-pair-count comparisons')


if __name__ == '__main__':
    small_reader()
    adjacent_rank()
    for m in range(1, 9):
        grid(m)
    # The two increasing target lists for this inner form a single explicit cycle.
    m = 74_999
    inner = bytes([1])+bytes(m-1)+bytes([1])*(m-1)+bytes([0])
    assert dense_inverse(inner) is not None
    for s in (1, m//2, m):
        verify_selector(inner, s)
    print(f'large primitive check: n={12*m}, selectors 1, {m//2}, {m}')
