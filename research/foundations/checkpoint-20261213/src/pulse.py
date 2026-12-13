"""Compiling adjacent literal tests into isolated pulses. One means an RLE2 A.
A positive literal is a one-based variable number, a negative literal its
negation. A constant True activates a command. The bit ordering is little
endian on variable assignments, big endian on the compressed stream.
"""


def test(key, x):
    if type(key) == bool:
        return key
    assert key
    return bool(x >> (abs(key) - 1) & 1) ^ (key < 0)


def negate(key):
    return not key if type(key) == bool else -key


def book(special, nines):
    d = [None] * 256
    for i, z in special:
        d[i] = z
    if nines is None:
        d = [8] * 256
    else:
        for i in range(len(d)):
            if d[i] is None:
                d[i] = 9 if nines > 0 else 10
                nines -= 1
    a = f"{d[0]:05b}"
    prev = d[0]
    for v in d:
        a += ("10" if v > prev else "11") * abs(v - prev) + "0"
        prev = v
    c = [None] * 256
    cursor = 0
    for i in sorted(range(256), key=d.__getitem__):
        b = 1 << (10 - d[i])
        assert cursor % b == 0
        c[i] = format(cursor // b, f"0{d[i]}b")
        cursor += b
    assert cursor == 1024
    return a, c


N, P, Q, R, S = range(5)
books = [book([], None)]
for k, z in enumerate((2, 194, 242)):
    books.append(book([(2, 1), (0, 2 + 2 * k)], z))
    assert books[-1][1][2] == "0" and books[-1][1][0] == "1" + "0" * (1 + 2 * k)
books.append(book([(4, 1), (6, 4), (5, 7)], 187))
assert books[S][1][4:7] == ["0", "1001000", "1000"]
HEAD = "".join(z for z, _ in books)
CODE = [c for _, c in books]
END = CODE[S][255]


def ceiling(z):
    return -(-z // 50)


class Tape:
    def __init__(self, width, gates, wide=False, header=False):
        self.gates = gates
        self.width = width
        self.wide = wide
        self.header = header
        assert width >= 2 and (wide or width <= 10)
        self.frames = []
        self.points = []
        self.barrier = 0
        self.base = 0
        self.free = 0
        self.commands = 0
        # v[i] is the peak address over the current representation,
        # starting at lane i, with two possible settings of this literal.
        for r, key in gates:
            assert 0 <= r < width - 1
            d = 52 if wide else 2
            origin = [self.base + j * d for j in range(width)]
            self.status = [origin[:], origin[:]]
            self.key = key
            if wide:
                self.sparse(r)
                self.base += 52
            else:
                self.compact(r)
                self.base += 4
            for side in (0, 1):
                expected = [self.base + i * d for i in range(width)]
                if side:
                    expected[r], expected[r + 1] = expected[r + 1], expected[r]
                assert self.status[side] == expected
        self.status = [[self.base, self.base + (52 if wide else 2)]] * 2
        self.key = True
        if wide:
            self.by(self.base, 46, False)
        else:
            self.step(self.base + 2 + 48, 4)
        lo, hi = self.status[0]
        assert hi == lo + 6
        self.q = self.step(lo, 2, single=True)
        lo, hi = self.status[0]
        assert hi == lo + 4
        self.lo = lo
        self.groups = max(self.free, ceiling(self.barrier - lo + 16))
        self.tokens = 50 * self.groups
        self.span = self.tokens + lo
        self.phase = (self.groups - self.q) & 1
        self.m = self.tokens // 2 + 1
        self.check()

    def limits(self):
        return min(map(min, self.status)), max(map(max, self.status))

    def step(self, t, k, toggle=None, single=False):
        assert k in (2, 4)
        table = Q if k == 2 else R
        lo, hi = self.limits()
        assert not t % 2 and lo <= t <= hi + 48
        key = True if toggle is None else self.key if toggle else negate(self.key)
        # Leave a P interval before every activation.
        j = max(self.free, ceiling(self.barrier + 24 - lo))
        prepare = -1
        alternate = -1
        if self.header and type(key) != bool:
            prepare = max(self.free, ceiling(self.barrier - lo))
            j = max(j, prepare + 1 + ceiling(hi - lo + 24))
        p = 50 * j + t
        lower = 50 * j + lo
        off = lower - 10 + (p - (lower - 10)) % 4
        dummy = off - 8
        assert dummy >= self.barrier and off + 8 <= p
        if not single:
            self.points.append((dummy, dummy, True))
        self.points.append((p, p, True) if self.header else (off, p, key))
        self.barrier = 50 * (j + 1) + hi + 4
        if self.header and type(key) != bool:
            alternate = max(j + 2, ceiling(self.barrier - lo))
            self.barrier = 50 * (alternate + 1) + hi + 4
            self.free = alternate + 2
        else:
            self.free = j + 1
        self.frames.append((j, table, key, prepare, alternate))
        for side in (0, 1):
            if toggle is None or toggle == bool(side):
                self.status[side] = [
                    a + k * (0 <= t - a < 50) for a in self.status[side]
                ]
        self.commands += 1
        return j

    def by(self, a, delta, right):
        while delta:
            k = min(4, delta)
            self.step(a + (48 if right else 0), k)
            a += k
            delta -= k

    def sparse(self, r):
        a = self.base + 52 * r
        b = a + 52
        for i in reversed(range(r + 2, self.width)):
            self.by(self.base + 52 * i, 52, True)
        self.by(a, 50, False)
        self.step(b - 2, 4, True)
        self.step(b, 2, False)
        self.by(b + 2, 50, True)
        for i in reversed(range(r)):
            self.by(self.base + 52 * i, 52, True)

    def compact(self, r):
        a = self.base + 2 * r
        self.step(a + 48, 2)
        if r + 2 < self.width:
            self.step(a + 6 + 48, 2)
        self.step(a + 2, 4, True)
        self.step(a + 4, 2, False)
        if r:
            self.step(a, 2, False)

    def pulses(self, x):
        return [b if test(k, x) else a for a, b, k in self.points]

    def bits(self, x):
        # Raw index of pulse h is its P coordinate plus h.
        raw = bytearray(b"0" * (self.span + len(self.points)))
        for h, p in enumerate(self.pulses(x)):
            raw[p + h] = 49
        return raw.decode() + "1001000" + END

    def tables(self, x):
        z = [P] * self.groups
        for j, t, k, i, m in self.frames:
            if i >= 0:
                z[i] = t
                z[j if test(k, x) else m] = t
            elif self.header:
                if test(k, x):
                    z[j] = t
            else:
                z[j] = t
        return z + [S]

    def lane(self, x):
        a = 0
        for r, key in self.gates:
            if a in (r, r + 1) and test(key, x):
                a = r + (a == r)
        return a

    def check(self):
        prev = -8
        for a, b, _ in self.points:
            assert a >= prev + 8 and a % 2 == b % 2 == 0 and a % 4 == b % 4 and b >= a
            prev = b
        assert self.span >= prev + 8
        assert self.groups > self.q

    def parse(self, x):
        # Independent greedy decoding of the bulk, including the final table.
        i = 0
        raw = self.bits(x)
        tables = self.tables(x)
        row = bytearray()
        phase = 0
        for j, t in enumerate(tables[:-1]):
            for _ in range(50):
                if raw[i] == "0":
                    row.append(2)
                    i += 1
                else:
                    v = CODE[t][0]
                    assert raw.startswith(v, i)
                    row.append(0)
                    i += len(v)
        assert tables[-1] == S and len(row) == self.tokens
        last = 4 if raw[i] == "0" else 5
        assert raw[i:] == CODE[S][last] + END
        lane = self.lane(x)
        assert lane < 2 and last == 5 - lane
        assert not row[1::2].count(0)
        z = 0
        swaps = bytearray([0])
        for a in row[::2]:
            z ^= a == 0
            swaps.append(z)
        assert len(swaps) == self.m and (sum(swaps) & 1) == self.phase
        return row + bytes([last]), swaps, lane
