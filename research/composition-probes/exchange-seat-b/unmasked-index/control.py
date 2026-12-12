"""Packed primitive return for an unknown affine quotient and arbitrary pair switches."""

from itertools import permutations
from random import Random

from affine import Affine, AffineSamples, free_bits, parity


class Coordinates:
    """Low-column elimination supplies least representatives and ordered free increments."""
    def __init__(self, columns):
        self.pivots = {}
        self.kernel = []
        for j, column in enumerate(columns):
            y = 1 << j
            while column:
                lead = column.bit_length() - 1
                if lead not in self.pivots:
                    self.pivots[lead] = column, y
                    break
                add_col, add_y = self.pivots[lead]
                column ^= add_col
                y ^= add_y
            else:
                self.kernel.append(y)

    def solve(self, column):
        y = 0
        while column:
            add_col, add_y = self.pivots[column.bit_length() - 1]
            column ^= add_col
            y ^= add_y
        return y


def invert(mapping):
    coordinates = Coordinates(mapping.columns)
    b = len(mapping.columns)
    assert not coordinates.kernel
    return Affine(coordinates.solve(mapping.offset), [coordinates.solve(1 << j) for j in range(b)])


def reverse(x, n):
    answer = 0
    for _ in range(n):
        answer, x = 2 * answer + (x & 1), x >> 1
    return answer


class Packed:
    def __init__(self, bits, word):
        self.word = word
        self.words = [0] * ((bits + word - 1) // word)

    def at(self, i):
        return (self.words[i // self.word] >> (i % self.word)) & 1

    def flip(self, i):
        self.words[i // self.word] ^= 1 << (i % self.word)

    def rotate_last_pair(self, base, length):
        # All affected node lengths sum to less than 2m, including bitwise copies.
        tail = (self.at(base + length - 2), self.at(base + length - 1))
        for offset in reversed(range(2, length)):
            if self.at(base + offset) != self.at(base + offset - 2):
                self.flip(base + offset)
        for j, value in enumerate(tail):
            if self.at(base + j) != value:
                self.flip(base + j)


def packed_linear(b, constant, mask, word):
    """Build 2**b truth bits in O(2**b/word + b) word operations."""
    row = Packed(1 << b, word)
    low_bits = word.bit_length() - 1
    template = constant
    width = 1
    for j in range(low_bits):
        added = template ^ ((1 << width) - 1 if (mask >> j) & 1 else 0)
        template |= added << width
        width *= 2
    all_bits = (1 << word) - 1
    prefix = [0]
    for j in range(low_bits, b):
        prefix.append(prefix[-1] ^ ((mask >> j) & 1))
    flipped = 0
    for k in range(len(row.words)):
        if k:
            flipped ^= prefix[(k & -k).bit_length()]
        row.words[k] = template ^ (all_bits if flipped else 0)
    return row


def affine_tree(mapping, word):
    """Conventional MSB-first wavelet lists, each packed in numeric prefix order."""
    b = len(mapping.columns)
    rows = []
    for r in range(b):
        free_count = b - r
        coordinates = Coordinates([c >> free_count for c in mapping.columns])
        y0 = coordinates.solve(mapping.offset >> free_count)
        bit = lambda x: (x >> (free_count - 1)) & 1
        directions = coordinates.kernel + [coordinates.solve(1 << j) for j in range(r)]
        mask = sum(bit(mapping.linear(col)) << j for j, col in enumerate(directions))
        rows.append(packed_linear(b, bit(mapping(y0)), mask, word))
    return rows


def observe(rows):
    b = len(rows)
    q = b - 1
    sampler = AffineSamples(q)
    for r in range(q):
        n = 1 << (q - r)
        row = rows[r]
        sample = row.at(0)
        for j in range(q-r):
            sample |= row.at(2 * (1 << j)) << (j + 1)
        for j in range(r):
            prefix = reverse(1 << j, r)
            sample |= row.at(2 * n * prefix) << (1 + q - r + j)
        sampler.samples[r] = sample
    reversed_labels = sampler.decode()
    quotient = Affine(reverse(reversed_labels.offset, q),
                      [reverse(col, q) for col in reversed_labels.columns])
    hidden_parity = sum(rows[-1].at(2*j) for j in range(1 << q)) & 1
    return quotient, hidden_parity


def build_return(rows):
    """C(j,l)=(F^{-1}(j-1), l xor [j=0]*(1 xor parity))."""
    quotient, hidden_parity = observe(rows)
    inverse = invert(quotient)
    b = len(rows)
    base = Affine(2 * inverse.offset, [1] + [2*c for c in inverse.columns])
    result = affine_tree(base, rows[0].word)
    last = base((1 << b) - 1)
    for r in range(b-1):
        count = 1 << (b-r)
        start = (last >> (b-r)) * count
        row = result[r]
        row.rotate_last_pair(start, count)
    if not hidden_parity:
        result[-1].flip(last & ~1)
        result[-1].flip(last | 1)
    return quotient, hidden_parity, result


def raw_tree(values, word):
    """Independent literal stable partitions, used only by the checks."""
    m = len(values)
    b = m.bit_length()-1
    rows = []
    for r in range(b):
        bits = Packed(m, word)
        cursor = [0] * (1 << r)
        width = 1 << (b-r)
        for v in values:
            a = v >> (b-r)
            if (v >> (b-r-1)) & 1:
                bits.flip(a*width + cursor[a])
            cursor[a] += 1
        rows.append(bits)
    return rows


def check(b, exhaust):
    q = b - 1
    m, pairs = 1 << b, 1 << q
    word = 1 << (b.bit_length()-1)
    rng = Random(2399+b)
    if exhaust:
        private = (Affine(t, cols) for cols in permutations(range(1,pairs),q)
                   if not free_bits(cols,q) for t in range(pairs))
        settings = range(1 << pairs)
    else:
        private = []
        for _ in range(10):
            cols = [1 << j for j in range(q)]
            for _ in range(4*q):
                i,j = rng.sample(range(q),2)
                cols[i] ^= cols[j]
            private.append(Affine(rng.randrange(pairs), cols))
        settings = [rng.getrandbits(pairs) for _ in range(4)]
    checked = 0
    projections = 0
    for f in private:
        inv = invert(f)
        for k in range(1, q+1):
            size = 1 << k
            prediction = all(col < size for col in f.columns[:k])
            for start in range(0, pairs, size):
                reached = sorted(f(start+j) for j in range(size))
                aligned = (reached[0] % size == 0 and reached[-1]-reached[0]+1 == size)
                assert aligned == prediction
                projections += 1
        for mask in settings:
            p = [2*f(i//2) + ((i & 1) ^ ((mask >> (i//2)) & 1)) for i in range(m)]
            recovered, e, packed = build_return(raw_tree(p,word))
            assert recovered.columns == f.columns and recovered.offset == f.offset
            assert e == parity(mask)
            c = [2*inv((j//2-1) % pairs) + ((j & 1) ^ (j//2==0 and not e))
                 for j in range(m)]
            assert [r.words for r in packed] == [r.words for r in raw_tree(c,word)]
            seen = set()
            x = 0
            while x not in seen:
                seen.add(x)
                x = c[p[x]]
            assert x == 0 and len(seen) == m
            checked += 1
    print(f"primitive packed returns b={b}, quotient observations={q*(q+1)+1}, "
          f"hidden switches={pairs}, maps/settings={checked}, aligned block checks={projections}")


if __name__ == "__main__":
    check(2, True)
    check(3, True)
    check(6, False)
    check(9, False)
