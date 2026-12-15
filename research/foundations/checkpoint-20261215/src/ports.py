"""A source with movable recipients and fixed bzip2 clocks.
The control generator has no access to decoded messages at their recipients.
The independent oracle routines use explicit permutations.
"""

from functools import lru_cache

import numpy as np

from lastbit import crc, emit_mtf

S = 10
T = np.uint32


def tag(r):
    return (2 * (r % 2)).astype(np.uint8)


def iprod(x, y):
    v = 0
    while y:
        if y & 1:
            v ^= x
        y >>= 1
        x = (x << 1) ^ ((x >> 31) * 0x104C11DB7)
    return v


def power(e):
    v = 1
    x = 2
    while e:
        if e & 1:
            v = iprod(v, x)
        e >>= 1
        x = iprod(x, x)
    return v


class Basis:
    def __init__(self, cols):
        self.p = {}
        self.kernel = []
        for i, x in enumerate(cols):
            a = 1 << i
            while x:
                j = x.bit_length() - 1
                if j not in self.p:
                    self.p[j] = x, a
                    break
                y, b = self.p[j]
                x ^= y
                a ^= b
            if not x:
                self.kernel.append(a)

    def solve(self, x):
        a = 0
        while x:
            y, b = self.p[x.bit_length() - 1]
            x ^= y
            a ^= b
        return a


def relation(L, Q):
    c = [power(8 * L * Q * s) for s in range(33)]
    w = Basis(c).kernel[0]
    x = 0
    for i, v in enumerate(c):
        if (w >> i) & 1:
            x ^= v
    assert x == 0 and w
    return tuple(s for s in range(33) if (w >> s) & 1)


def columns(h, b, u0, repeat):
    L = S * (h + 1)
    B = 1 << b
    start = B - 64 if repeat else B * u0
    v = power(32 + 8 * (L * start + 3 * h + 1))
    v = iprod(v, 1 ^ power(16) ^ power(8 * (h + 3)))
    v = iprod(v, 1 ^ power(8 * L))
    if repeat:
        step = power(8 * L * B)
        for _ in range(h - b):
            v ^= iprod(v, step)
            step = iprod(step, step)
    y = [iprod(v, power(16 * L * j)) for j in range(32)]
    assert len(Basis(y).p) == 32
    return y


@lru_cache(None)
def reverse(k):
    x = np.arange(1 << k, dtype=T)
    y = 0 * x
    for j in range(k):
        y = 2 * y + ((x >> j) & 1)
    return y


def first(x, h):
    """J first segment as a direct transform on complete lanes."""
    J = reverse(h)[x]
    t = (1 << (h // 2)) - 1
    return J ^ (x & t)


def render(h, pi):
    """Oracle for all ten output segments given result of third in x order."""
    M = 1 << h
    x = np.arange(M, dtype=T)
    inc = (x + 1) % M
    J = reverse(h)
    y = [first(x, h), J[x], pi, first(pi, h), J[pi], x] + [inc] * 4
    t = np.arange(h, dtype=T)
    out = np.empty((M, S, h + 1), dtype=np.uint8)
    out[:, :, :h] = (np.transpose(y)[:, :, None] >> t & 1) + tag(t)
    out[:, :, h] = 4 + (np.arange(S) + 1) % S
    return out.tobytes()[::-1]


def pack(tokens, p, crc_target):
    """Four-bit full trees, no alignment except at file end."""
    assert len(tokens) <= 899981 and not len(tokens) % 2
    z = np.frombuffer(tokens, dtype=np.uint8)
    assert z.max() < 15
    payload = ((z[::2] << 4) | z[1::2]).tobytes()
    sel = (len(tokens) + 1 + 49) // 50
    assert 0 < sel <= 18002
    H = (
        f"{0x425A6839:032b}{0x314159265359:048b}{crc_target:032b}0{p:024b}"
        + "1"
        + "0" * 15
        + "1" * 14
        + "00"
        + f"010{sel:015b}"
        + "0" * sel
        + ("00100" + "0" * 16) * 2
    )
    t = f"1111{0x177245385090:048b}{crc_target:032b}"
    n = len(H) + 4 * len(tokens) + len(t)
    buff = (int(H, 2) << (8 * len(payload))) | int.from_bytes(payload, "big")
    buff = (buff << len(t)) | int(t, 2)
    return (buff << (-n % 8)).to_bytes((n + 7) // 8, "big"), len(H)


class Layout:
    """All shapes and switch addresses are determined just by h."""

    def __init__(self, h):
        M = 1 << h
        self.h = h
        self.M = M
        self.n = M * S * (h + 1)
        self.p = self.n - M * S
        order = []
        lines = np.arange(self.n, dtype=T).reshape(S, h + 1, M)
        for d in range(h + 1):
            w = M >> d
            for i in range(1 << d):
                key = tuple(
                    2 * (t % 2) + ((i >> t) & 1) for t in range(d - 1, -1, -1)
                ) + (4,)
                order.append((key, d, i * w, (i + 1) * w))
        self.layout = np.concatenate(
            [lines[:, d, i:j].ravel() for _, d, i, j in sorted(order)]
        )
        assert len(self.layout) == self.n and self.layout[self.p] == 0
        t = np.arange(h, dtype=T)
        self.tags = tag(t)[None, :, None]
        self.base = np.zeros((S, h, M // 2), np.uint8)
        even = np.arange(0, M, 2, dtype=T)
        for d in range(h):
            j = h - 1 - d
            if j != d:
                bit = (even >> ((j - d) % h)) & 1
                self.base[[0, 3], d, :] = bit
                if d < j:
                    self.base[[1, 4], d, :] = bit
            self.base[6, d] = (even >> (h - d)) == 0
        # compile constants of the affine MTF projection on a canonical orientation
        const = self.last(np.zeros_like(self.base))
        self.canonical = np.frombuffer(emit_mtf(const), dtype=np.uint8)
        letters = np.frombuffer(const, dtype=np.uint8)
        self.places = []
        for k in (0, 2):
            I = np.flatnonzero(letters == k)
            assert np.all(letters[I + 1] == k + 1)
            m = self.canonical[I + 1] - 2
            assert np.all(m <= 12)
            self.places.append((I, m))

    def last(self, table):
        x = np.empty((S, self.h + 1, self.M), np.uint8)
        x[:, : self.h, ::2] = table + self.tags
        x[:, : self.h, 1::2] = (table ^ 1) + self.tags
        x[:, self.h, :] = (4 + (np.arange(S) + 1) % S)[:, None]
        return x.ravel()[self.layout].tobytes()

    def entropy(self, col):
        L = np.frombuffer(col, dtype=np.uint8)
        x = self.canonical.copy()
        for I, m in self.places:
            t = L[I] & 1
            z = np.r_[np.uint8(0), t[:-1] ^ 1]
            r = m + (t ^ z)
            x[I] = r + (r != 0)
        return x.tobytes()


class Family:
    """wire assignment for one arbitrary first butterfly and its reflection"""

    def __init__(self, layout, b, repeat=True, target=0x13B7752A):
        self.layout = layout
        h = layout.h
        a = h - b
        self.a, self.b, self.h = a, b, h
        assert a >= 1 and b >= (8 if repeat else 6)
        self.repeat = repeat
        k = b - 6 if repeat else b
        self.k = k
        A, B, Q = 1 << a, 1 << b, 1 << k
        self.A, self.B, self.Q = A, B, Q
        self.shape = A, Q // 2
        self.target = target
        self.sectors = relation(S * (h + 1), Q) if repeat else (0,)
        self.mirror = reverse(h - 1)
        self.adjust_j = reverse(b - 1)[np.arange(32) + (B // 2 - 32 if repeat else 0)]
        self.splits = []
        # An explicit wire for every switch on the variable layers.
        for d in range(b):
            w = b - d
            even = np.arange(0, 1 << b, 2, dtype=T)[None, :]
            lab = np.arange(A, dtype=T)[:, None]
            pair = (
                ((even >> w) << (h - d)) + (lab << w) + (even & ((1 << w) - 1))
            ) >> 1
            self.splits.append(pair)
        self.keys = {}
        # all unused local controls are zero
        self.constpi = reverse(h)
        self.zerocrc = crc(render(h, self.constpi))
        if repeat:
            self.fix = Basis(columns(h, b, 0, True))
            # derive the correction as an affine map of c, from constants only
            self.bias = self.fix.solve(self.target ^ self.zerocrc)
            self.keys = {0: self.bias}
            for s in range(a):
                e = 1 << s
                delta = crc(render(h, self.constpi ^ e)) ^ self.zerocrc
                self.keys[e] = self.fix.solve(delta) ^ self.bias

    def local(self, X, adjust):
        L = np.zeros((self.A, self.b, self.B // 2), np.uint8)
        if self.repeat:
            for d in range(self.k):
                # local rotating register = [d new | sector reversed | k-d low]
                t = self.k - d
                base = np.arange(0, self.Q, 2, dtype=T)
                for s in self.sectors:
                    bit = (
                        ((base >> t) << (t + 6))
                        | (reverse(6)[s] << t)
                        | (base & ((1 << t) - 1))
                    )
                    L[:, d + 6, bit >> 1] = (X >> d) & 1
        else:
            assert not X[0].any()
            for d in range(self.b):
                L[:, d, :] = (X >> d) & 1
        bits = np.fromiter(((adjust >> j) & 1 for j in range(32)), dtype=np.uint8)
        if self.repeat:
            L[:, -1, self.adjust_j] = bits
        else:
            L[0, -1, self.adjust_j] = bits
        return L

    def source_image(self, local, c):
        # Labels arriving at short output switches, computed locally at *source*.
        # Only needed to compile a dense program. Also used for testing.
        pos = np.arange(self.B, dtype=T)
        cur = np.tile(pos, (self.A, 1))
        for d in range(self.b):
            change = local[:, d, :]
            r0, r1 = cur[:, ::2], cur[:, 1::2]
            cur = np.concatenate(
                [np.where(change, r1, r0), np.where(change, r0, r1)], axis=1
            )
        # Calculate in v order from delivered identities.
        image = np.zeros_like(cur)
        image[np.arange(self.A)[:, None], cur] = pos[None, :]
        g = reverse(self.a) ^ c
        return ((image[g][:, reverse(self.b)] << self.a) + g[:, None]).ravel()

    def adjust(self, X, c):
        if not self.repeat:
            free = self.source_image(self.local(X, 0), c)
            cols = columns(self.h, self.b, int(reverse(self.a)[c]), False)
            return Basis(cols).solve(crc(render(self.h, free)) ^ self.target)
        z = self.bias
        for i in range(self.a):
            if c >> i & 1:
                z ^= self.keys[1 << i] ^ self.bias
        return z

    def compile(self, X, c):
        assert X.shape == self.shape and X.max() < self.Q and c < self.A
        adjust = self.adjust(X, c)
        l = self.local(X, adjust)
        x = self.layout.base.copy()
        for i in range(self.a):
            x[2, i, :] = c >> i & 1
        for j in range(self.b):
            x[2, self.a + j, self.splits[j]] = l[:, j, :]
        x[5, :, :] = x[2, ::-1, :][:, self.mirror]
        last = self.layout.last(x)
        entropy = self.layout.entropy(last)
        file, offset = pack(entropy, self.layout.p, self.target)
        return file, offset, last, entropy, adjust

    def recover(self, text):
        # All recipients work with identical graphs, no c.
        h = self.h
        p = np.frombuffer(text[::-1], dtype=np.uint8).reshape(self.A, self.B, S, h + 1)
        s = self.sectors[0]
        y = p[:, s * self.Q : (s + 1) * self.Q, 2, self.h - self.k : h] & 1
        y = y[:, reverse(self.k)]
        # Route k-bit labels layer by layer using fixed pairings.
        got = np.zeros(self.shape, T)
        for d in range(self.k):
            flag = y[:, ::2, d]
            assert np.all(flag != y[:, 1::2, d])
            got |= flag.astype(T) << d
            change = flag[:, :, None]
            r0, r1 = y[:, ::2], y[:, 1::2]
            y = np.concatenate(
                [np.where(change, r1, r0), np.where(change, r0, r1)], axis=1
            )
        return got

    def check_recovered(self, text, X, c):
        Y = self.recover(text)
        g = reverse(self.a) ^ c
        if self.repeat:
            assert np.array_equal(Y, X[g])
        else:
            assert np.array_equal(Y[g != 0], X[g[g != 0]])
