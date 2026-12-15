"""Legal BZh9 programs whose first byte depends on motion of the two clocks.
NumPy for independent primitive cyclic BWT of each complete output.
"""

from itertools import groupby
from hashlib import sha256
import subprocess, bz2
from lastbit import bwt, crc, emit_mtf
from pulse import Tape, N, P, Q, R, S, HEAD


def solve(cols):
    basis = {}
    for i, a in enumerate(cols):
        b = 1 << i
        while a:
            h = a.bit_length()
            if h not in basis:
                basis[h] = a, b
                break
            v, w = basis[h]
            a ^= v
            b ^= w
    assert len(basis) == 32

    def invert(a):
        b = 0
        while a:
            v, w = basis[a.bit_length()]
            a ^= v
            b ^= w
        return b

    return invert


def specials(t):
    # High words 0,1,2,3. The optional extra bytes are isolated in L.
    inner = lambda m: bytearray([m]) + bytearray([107, 108]) * 255
    g = bytearray([250, 109, 105]) + bytearray(range(5, 55))
    for i in range(50):
        g.append(55 + i)
        if i < t:
            g.append(5 + i)
    g.append(106)
    g.extend(range(107, 249))
    h = [inner(249), g, inner(251), inner(253)]
    h[2][300:332] = bytes([116, 118]) * 16

    def packed(order, s):
        return b"".join(bytes([a]) + h[j] for j, a in zip(order, s))

    def both():
        return packed([3, 0, 2, 1], [0, 0, 1, 2]), packed([2, 3, 0, 1], [1, 2, 0, 2])

    def delta():
        a, b = both()
        return crc(a) ^ crc(b)

    z = delta()
    cols = []
    for i in range(32):
        h[2][300 + i] ^= 1
        cols.append(z ^ delta())
        h[2][300 + i] ^= 1
    u = solve(cols)(z)
    for i in range(32):
        h[2][300 + i] ^= (u >> i) & 1
    assert not delta()
    return both(), u


def make_slots(m, twist):
    n = m * 2
    k = 1
    while 64**k < n:
        k += 1
    base = crc(bytes(8))
    fix = solve(
        [
            crc(bytes(i) + bytes([1 << j]) + bytes(7 - i)) ^ base
            for i in range(7)
            for j in range(5)
        ]
    )
    h = []
    for i in range(n):
        item = bytearray([252])
        for j in reversed(range(k)):
            item.append(111 + 64 * (j % 2) + ((i >> (6 * j)) & 63))
        item += bytes([128, 160, 128, 160, 128, 160, 128])
        low = 3 + ((i & 1) ^ (twist if i // 2 == m - 1 else 0))
        change = fix(crc(item + bytes([low])))
        for j in range(7):
            item[-7 + j] ^= (change >> (5 * j)) & 31
        assert not crc(item + bytes([low]))
        assert not h or h[-1] < item
        h.append(bytes(item))
    return h


def unary(seq):
    y = []
    q = list(range(5))
    for t in seq:
        k = q.index(t)
        q.insert(0, q.pop(k))
        y.append("1" * k + "0")
    return "".join(y)


def pack(s):
    return (int(s, 2) << (-len(s) % 8)).to_bytes((len(s) + 7) // 8, "big")


class Program:
    def __init__(self, width, gates, wide=False, header=False):
        self.t = Tape(width, gates, wide, header)
        self.gates = gates
        self.width = width
        m = self.t.m
        self.twist = self.t.phase ^ 1
        assert 2 * m * 10 < 900000
        self.h = make_slots(m, self.twist)
        (self.pair, key) = specials(0)
        initial = bytearray(m)
        initial[-1] = self.t.phase
        assert initial[0] == 0
        self.crc = None
        self.before = self.prepare(initial)
        self.tune = (-self.before) % 50
        if self.tune:
            (self.pair, key2) = specials(self.tune)
            assert key2 == key
            assert self.prepare(initial) == self.before + self.tune
        self.filler = key
        assert len(self.initial) % 50 == 0
        k = len(self.initial) // 50
        count = k + self.t.groups + 1
        assert self.n <= 900000 and count <= 18002
        self.count = count
        self.top = (
            f"{0x425A6839:032b}{0x314159265359:048b}{self.crc:032b}0{1:024b}"
            + "1" * (16 + 254)
            + "00"
            + f"101{count:015b}"
        )
        self.basebits = HEAD + format(
            int.from_bytes(self.initial, "big"), f"0{8 * len(self.initial)}b"
        )
        self.end = f"{0x177245385090:048b}{self.crc:032b}"
        self.nt = k
        self.sel = unary([N] * k + self.t.tables(0))
        self.payload = self.t.bits(0)
        self.static = self.make(0)
        self.vars = sorted({abs(k) for _, k in gates if type(k) != bool})
        # Construct the image of each literal directly from the alternative locations.
        self.changes = self.variables()
        self.checked = 0
        self.digest = sha256()

    def walk(self, swaps, lane):
        assert sum(swaps) % 2 == self.t.phase and not swaps[0]
        seen = bytearray(2 * len(swaps))
        j = v = 0
        raw = bytearray(self.pair[lane])
        for _ in range(len(seen)):
            raw.append(v + 3)
            k = 2 * j + (v ^ swaps[j])
            assert not seen[k]
            seen[k] = 1
            raw.extend(self.h[k])
            v = k & 1
            j += 1
            if j == len(swaps):
                j = 0
                v ^= self.twist
        assert not (j or v) and all(seen)
        return bytes(raw)

    def prepare(self, swaps):
        baseline = self.walk(swaps, 0)
        assert set(baseline) == set(range(254)) and len(baseline) < 900000
        assert not any(
            a == b == c == d
            for a, b, c, d in zip(baseline, baseline[1:], baseline[2:], baseline[3:])
        )
        L, p = bwt(baseline)
        assert p == 1
        self.n = len(L)
        self.crc = crc(baseline)
        self.high = L[: -2 * len(swaps) - 1]
        assert self.high[-3:] == bytes([0, 2, 1])
        self.initial = emit_mtf(self.high + bytes([3, 4]))
        return len(self.initial)

    def make(self, x):
        s = unary([N] * self.nt + self.t.tables(x))
        v = self.t.bits(x)
        assert len(s) == len(self.sel) and len(v) == len(self.payload)
        if self.t.header:
            assert v == self.payload
        else:
            assert s == self.sel
        return pack(self.top + s + self.basebits + v + self.end)

    def variables(self):
        rules = {a: [] for a in self.vars}
        if self.t.header:
            for k in self.vars:
                arg = 1 << (k - 1)
                choice = unary([N] * self.nt + self.t.tables(arg))
                assert len(choice) == len(self.sel)
                rules[k] = [
                    len(self.top) + j
                    for j, (a, b) in enumerate(zip(choice, self.sel))
                    if a != b
                ]
        else:
            base = len(self.top) + len(self.sel) + len(self.basebits)
            for i, (a, b, k) in enumerate(self.t.points):
                if type(k) != bool:
                    rules[abs(k)] += [base + i + a, base + i + b]
        spots = [j for l in rules.values() for j in l]
        assert len(set(spots)) == len(spots)
        return rules

    def project(self, x):
        temp = bytearray(self.static)
        for k, v in self.changes.items():
            if x >> (k - 1) & 1:
                for i in v:
                    temp[i >> 3] ^= 128 >> (i & 7)
        return bytes(temp)

    def check(self, x, verify=None):
        blob = self.project(x)
        assert blob == self.make(x)
        symbols, swaps, lane = self.t.parse(x)
        raw = self.walk(swaps, lane)
        assert len(raw) == self.n and raw[0] == lane and crc(raw) == self.crc
        L, p = bwt(raw)
        assert p == 1 and L[: -len(swaps) * 2 - 1] == self.high and L[-1] == lane * 2
        assert L[-len(swaps) * 2 - 1 : -1] == b"".join(
            bytes([3 + b, 4 - b]) for b in swaps
        )
        assert emit_mtf(L) == self.initial + symbols
        direct = bz2.decompress(blob)
        assert direct == raw
        if verify:
            assert (
                subprocess.run(
                    [str(verify)], input=blob, capture_output=True, check=True
                ).stdout
                == raw
            )
        self.digest.update(blob)
        self.digest.update(raw)
        self.checked += 1
        return blob

    def report(self):
        k = self.t
        print(
            "variant",
            int(k.header),
            int(k.wide),
            "width",
            k.width,
            "gates",
            len(self.gates),
            "commands",
            k.commands,
            "groups",
            k.groups,
            "program_bits",
            len(self.payload),
            "points",
            len(k.points),
            "selector_bits",
            len(self.sel),
        )
        print(
            "n",
            self.n,
            "bytes",
            len(self.static),
            "crc",
            f"{self.crc:08x}",
            "H2",
            f"{self.filler:08x}",
            "phase",
            k.phase,
            "tune",
            self.tune,
            "prefix",
            len(self.initial),
            "selectors",
            self.count,
            "literals",
            sum(map(len, self.changes.values())),
        )
        print("checked", self.checked, "digest", self.digest.hexdigest(), flush=True)
