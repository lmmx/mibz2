"""One preparation sweep stores local polynomial coefficients and sparse residuals."""

from array import array
from itertools import combinations
from math import comb

from local import Bits


class GapStream:
    def __init__(self):
        self.data = bytearray()
        self.bits = 0

    def push(self, bit):
        if self.bits % 8 == 0:
            self.data.append(0)
        self.data[self.bits >> 3] |= bit << (self.bits & 7)
        self.bits += 1

    def at(self, pos):
        return (self.data[pos >> 3] >> (pos & 7)) & 1

    def append_gap(self, gap):
        n = gap.bit_length()
        for _ in range(n-1):
            self.push(0)
        for j in reversed(range(n)):
            self.push((gap >> j) & 1)

    def positions(self, start, end):
        t = -1
        while start < end:
            extra = 0
            while self.at(start) == 0:
                extra += 1
                start += 1
            start += 1
            gap = 1
            for _ in range(extra):
                gap = 2*gap + self.at(start)
                start += 1
            t += gap
            yield t
        assert start == end


class LocalPolynomial:
    def __init__(self, b, degree, order_key):
        self.b = b
        self.degree = degree
        self.key = order_key
        self.gaps = GapStream()
        self.base = []
        self.len_base = []
        self.degree_base = []
        self.fields = []
        full = meta = 0
        for r in range(b):
            j = b-r
            offsets = []
            width = 0
            for k in range(min(degree, j)+1):
                offsets.append(width)
                width += comb(j, k)
            self.base.append(full)
            self.len_base.append(meta)
            self.degree_base.append(offsets)
            self.fields.append(width)
            full += (1 << r) * width
            meta += (1 << r) * (j+2)
        self.coefficients = Bits(full)
        self.lengths = Bits(meta)
        self.previous_key = None
        self.errors = 0

    def slot(self, r, monomial):
        return self.degree_base[r][len(monomial)] + sum(
            comb(i,k) for k,i in enumerate(monomial,1)
        )

    def evaluate(self, r, coeff, t):
        places = [i for i in range(t.bit_length()) if (t >> i) & 1]
        value = 0
        for k in range(min(len(places), self.degree)+1):
            for monomial in combinations(places,k):
                value ^= (coeff >> self.slot(r,monomial)) & 1
        return value

    def absorb(self, r, a, word):
        key = self.key(r,a)
        assert self.previous_key is None or self.previous_key < key
        self.previous_key = key
        start = self.gaps.bits
        last = -1
        coeff = 0
        for t, bit in enumerate(word):
            if self.evaluate(r, coeff, t) == bit:
                continue
            if t.bit_count() <= self.degree:
                monomial = tuple(i for i in range(t.bit_length()) if (t >> i) & 1)
                coeff |= 1 << self.slot(r,monomial)
            else:
                self.gaps.append_gap(t-last)
                last = t
                self.errors += 1
        w = self.fields[r]
        self.coefficients.put(self.base[r] + a*w, w, coeff)
        k = self.b-r+2
        self.lengths.put(self.len_base[r]+a*k, k, self.gaps.bits-start)

    def length(self, r, a):
        k = self.b-r+2
        return self.lengths.get(self.len_base[r]+a*k, k)

    def word(self, r, a):
        # A public schedule can be re-enumerated. No address-sized word per node.
        start = 0
        target = self.key(r,a)
        for s in range(self.b):
            for c in range(1 << s):
                if self.key(s,c) < target:
                    start += self.length(s,c)
        w = self.fields[r]
        coeff = self.coefficients.get(self.base[r]+a*w,w)
        errors = self.gaps.positions(start,start+self.length(r,a))
        next_error = next(errors,None)
        for t in range(1 << (self.b-r)):
            bit = self.evaluate(r,coeff,t)
            if t == next_error:
                bit ^= 1
                next_error = next(errors,None)
            yield bit
        assert next_error is None

    def scalar(self, left, right):
        data = array("I",left)
        for r in range(self.b):
            n = 1 << (self.b-r)
            dest = array("I",[0])*len(data)
            for a in range(1 << r):
                cursor = [a*n//2, (a+(1 << r))*n//2]
                for t, bit in enumerate(self.word(r,a)):
                    dest[cursor[bit]] = data[a*n+t]
                    cursor[bit] += 1
            data = dest
        result = 0
        for value,flag in zip(data,right,strict=True):
            if flag:
                result ^= value
        return result
