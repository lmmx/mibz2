"""Independent cyclic and binary inverse LF checks for the two-party strict CRC family."""

from collections import Counter
from itertools import product
from pathlib import Path
from random import Random
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'strict-crc-three-heights'))
from three_height import crc, crc_byte
sys.path.insert(0, str(HERE.parent / 'strict-second-count'))
from check import dense
from rewind_reader import strict_crc_two_pass


def swap(label, low, enabled):
    if enabled and label in (low, low+1):
        return 2*low+1-label
    return label


def route(vertex, lane, left, right):
    i, gate = divmod(vertex, 3)
    if gate == 0:
        return swap(swap(lane, 2, right[i]), 1, left[i])
    if gate == 1:
        return swap(lane, 1, left[i])
    return swap(lane, 2, right[i])


class Layout:
    def __init__(self, m):
        self.m = m
        count = 3*m
        width = (count-1).bit_length()
        names = [bytes([2,3,3,3,1] + [1+((v >> j) & 1)
                        for j in reversed(range(width))] + [1]) for v in range(count)]
        self.edge = {}
        records = []
        for v, name in enumerate(names):
            dest = (v+1) % count
            for lane in (1,2,3):
                incoming = lane if dest else 1+lane%3
                block = name+bytes([lane,incoming])
                self.edge[v,lane] = block
                for offset in range(len(block)):
                    key = block[offset:]+names[dest]
                    records.append((key, v, lane, offset))
        records.sort()
        assert all(not b[0].startswith(a[0]) for a,b in zip(records,records[1:]))
        self.template = bytearray()
        self.threshold = bytearray()
        self.starts = [[0]*3 for _ in names]
        for index, (key,v,lane,offset) in enumerate(records):
            self.threshold.append(key[0])
            block = self.edge[v,lane]
            self.template.append(block[offset-1] if offset else 0)
            if offset == 0:
                self.starts[v][lane-1] = index
        origin = self.starts[0][0]
        assert all(p[0] == origin+3*v for v,p in enumerate(self.starts))
        for a,b,c in self.starts:
            assert a+1 == b and b+1 == c and self.threshold[a] == 2

        # All byte effects are advanced by the number of trailing bytes.
        by_position = {}
        for i in range(m):
            by_position[self.starts[3*i][1]] = i
        effect = crc(b'\x01\x00') ^ crc(b'\x00\x01')
        self.delta = [0]*m
        for j in reversed(range(len(self.template))):
            if j in by_position:
                self.delta[by_position[j]] = effect
            effect = crc_byte(effect, 0)
        assert all(self.delta)

    def heights(self, left, right):
        column = self.template.copy()
        for v, positions in enumerate(self.starts):
            for h in (1,2,3):
                out = route(v,h,left,right)
                column[positions[out-1]] = h
        return column

    def text(self, left, right):
        v, h = 0, 1
        pieces = []
        for _ in range(9*self.m):
            out = route(v,h,left,right)
            block = self.edge[v,out]
            pieces.append(block)
            h = block[-1]
            v = (v+1) % (3*self.m)
        assert (v,h) == (0,1)
        return b''.join(pieces)


def binary_parts(heights):
    z = len(heights)
    first = bytes(h > 1 for h in heights)
    rest = bytes(h > 2 for h in heights if h >= 2) + bytes(heights.count(3))
    return bytes([1])*z, first, rest


def one_world(layout, x, y, brute_text=False):
    g = layout.heights(x,y)
    assert sorted(g) == list(layout.threshold)
    xs, first, rest = binary_parts(g)
    actual = dense(xs+first+rest)
    assert actual is not None and bytes(actual[0]) == g
    if brute_text:
        word = layout.text(x,y)
        rotations = sorted(range(len(word)), key=lambda i: word[i:]+word[:i])
        assert bytes(word[i-1] for i in rotations) == g
    flags = bytes(h > t for h,t in zip(g,layout.threshold))
    expected = crc(flags)
    def heads():
        return iter(xs), iter(first+rest)
    got = strict_crc_two_pass(heads, sorted(Counter(g).items()))[0]
    assert got == expected
    return first,rest,expected,len(xs)+len(first)+len(rest)


def grid(m, samples=None):
    layout = Layout(m)
    zero = (0,)*m
    if samples is None:
        words = list(product(range(2),repeat=m))
        worlds = product(words, repeat=2)
    else:
        rng = Random(311+m)
        def word():
            return tuple(rng.randrange(2) for _ in range(m))
        worlds = [(word(),word()) for _ in range(samples)]
    trials = 0
    for x,y in worlds:
        first,rest,answer,n = one_world(layout,x,y,brute_text=m<=3)
        left_first = binary_parts(layout.heights(x,zero))[1]
        base_g = layout.heights(zero,y)
        right_rest = binary_parts(base_g)[2]
        assert (first,rest) == (left_first,right_rest)
        base = crc(int(h>t) for h,t in zip(base_g,layout.threshold))
        correction = 0
        for i, (a,b) in enumerate(zip(x,y)):
            if a and b:
                correction ^= layout.delta[i]
        assert answer == base ^ correction
        trials += 1
    counts = [sum((d >> q)&1 for d in layout.delta) for q in range(32)]
    assert min(counts) >= m//32
    print(f'm={m}, retained={len(layout.template)}, n={n}, tested={trials}, '
          f'CRC-bit support {min(counts)}..{max(counts)} of {m} products')


def stride_certificate(stride):
    delta = crc(bytes([1,0])) ^ crc(bytes([0,1]))
    basis = {}
    for _ in range(32):
        v = delta
        while v and v.bit_length() in basis:
            v ^= basis[v.bit_length()]
        if v:
            basis[v.bit_length()] = v
        for _ in range(stride):
            delta = crc_byte(delta, 0)
    assert len(basis) == 32
    print(f'{stride}-byte stride: first 32 adjacent-flag differences have rank 32')

def unrestricted(m):
    """Drop only the one-orbit condition and put every gate directly in band two."""
    words = list(product(range(2),repeat=m))
    prefix, suffix = {}, {}
    primitive = 0
    for x,y in product(words,repeat=2):
        middle = bytearray()
        flags = bytearray()
        for i in range(m):
            triple = bytearray(3)
            for h in (1,2,3):
                triple[route(3*i,h,x,y)-1] = h
            middle.extend(triple)
            flags.extend(h == 3 for h in triple)
        g = bytes([2])*m + middle + bytes([2])*m
        xs, first, rest = binary_parts(g)
        assert prefix.setdefault(x,first) == first and suffix.setdefault(y,rest) == rest
        expected = crc(bytes([1])*m+flags+bytes(m))
        got = strict_crc_two_pass(lambda: (iter(xs),iter(first+rest)),[(1,m),(2,3*m),(3,m)])[0]
        assert expected == got
        primitive += dense(xs+first+rest) is not None
    print(f'unrestricted triple control: m={m}, n={15*m}, worlds={4**m}, '
          f'primitive={primitive}')

def small_reader():
    tests = gapped = zero_band = empty = 0
    for n in range(2,16):
        for bits in product(range(2), repeat=n):
            column = bytes(bits)
            oracle = dense(column)
            if oracle is None:
                continue
            heights = oracle[0]
            hist = sorted(Counter(heights).items())
            positive = [h for h,k in hist if h > 0]
            if len(positive) != 3:
                continue
            z = len(heights)
            def heads():
                return iter(column[:z]), iter(column[z:])
            got,width,_,_ = strict_crc_two_pass(heads,hist)
            expected = crc(int(h>t) for h,t in zip(heights,sorted(heights)))
            assert got == expected
            tests += 1
            gapped += any(y-x>1 for x,y in zip([0]+positive,positive))
            zero_band += hist[0][0] == 0
            empty += width == 0
    print(f'two-pass reader: {tests} primitive three-height columns through n=15, '
          f'{gapped} with gaps, {zero_band} with zero band, {empty} empty middle tapes')


if __name__ == '__main__':
    small_reader()
    stride_certificate(3)
    stride_certificate(9)
    unrestricted(4)
    for m in (1,2,3,4):
        grid(m)
    for m in (16,64,512,1024):
        grid(m,samples=2)
