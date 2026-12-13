"""Independent valid-stream audit of local switch choices. Requires lastbit.py."""

import argparse
import bz2
import random
import subprocess
from collections import Counter
from hashlib import sha256
from pathlib import Path

from lastbit import bwt, crc, encode


def eliminate(length, bits):
    """Eliminate the effects of low bits, including one trailing unmodified byte."""
    basis = {}
    base = crc(bytes(length + 1))
    for j in range(length):
        for k in range(bits):
            v = crc(bytes(j) + bytes([1 << k]) + bytes(length - j)) ^ base
            x = 1 << (8 * j + k)
            while v:
                h = v.bit_length()
                if h not in basis:
                    basis[h] = v, x
                    break
                v ^= basis[h][0]
                x ^= basis[h][1]
    assert len(basis) == 32

    def solve(v):
        x = 0
        while v:
            w, y = basis[v.bit_length()]
            v ^= w
            x ^= y
        return x

    return solve


def chunks(next_port):
    """Fixed bytes for every slot in slot order. Require a true permutation."""
    n = len(next_port)
    assert sorted(next_port) == list(range(n))
    width = 1
    while 120**width < n:
        width += 1
    fill = (251 + n - 1) // n
    ans = []
    repair = eliminate(6, 6)
    for j, p in enumerate(next_port):
        a = bytearray([253])
        for i in range(width):
            a.append((2 if i % 2 == 0 else 127) + (j // 120 ** (width - 1 - i)) % 120)
        for i in range(fill):
            a.append(2 + (fill * j + i) % 251)
        a += bytes([64, 128]) * 3
        a.append(p & 1)
        a[-7:-1] = (int.from_bytes(a[-7:-1], "little") ^ repair(crc(a))).to_bytes(
            6, "little"
        )
        assert crc(a) == 0 and min(a[1:-1]) >= 2 and max(a[1:-1]) <= 252
        assert not any(
            a[i] == a[i + 1] == a[i + 2] == a[i + 3] for i in range(len(a) - 3)
        )
        if ans:
            assert ans[-1][:-1] < a[:-1]
        ans.append(bytes(a))
    assert set(b"".join(ans)) == set(range(254))
    return ans


def inner(n):
    """Inner product of two n-bit vectors. Four wires addressed by (A,T)."""
    # Each layer uses either frame (T,A), to add x into A, or (A,T),
    # to add y*A into T. The low frame bit is the port number.
    fixed = (None, None)
    layers = [(False, fixed)]
    for _ in range(2):
        for i in range(n):
            layers += [(True, (i, i)), (False, (None, n + i))] * 2
        layers += [(False, fixed)] * (2 * n + 1)
    L = len(layers)
    assert L == 12 * n + 3
    straight, asks = [], []
    for t, (_, c) in enumerate(layers):
        for p, ctrl in enumerate(c):
            if ctrl is None:
                straight.append((t, p))
            else:
                asks.append((ctrl, t, p))
    # Adjoin a straight spacer after each choice. Put all x requests
    # contiguously before y requests. Sort *groups*, without changing time.
    assert len(straight) > len(asks)
    order = [straight[0]]
    label = [None]
    for i, (v, t, p) in enumerate(sorted(asks)):
        order.extend([(t, p), straight[i + 1]])
        label.extend([v, None])
    order += straight[len(asks) + 1 :]
    label += [None] * (len(order) - len(label))
    assert label[0] is None and len(order) == len(set(order)) == 2 * L
    assert Counter(label) == Counter(
        {**{i: 8 for i in range(n)}, **{n + i: 4 for i in range(n)}, None: 12 * n + 6}
    )
    groups = {p: k for k, p in enumerate(order)}

    def frame(t, j):
        return ((j & 1) << 1 | (j >> 1)) if layers[t][0] else j

    r = []
    for t, p in order:
        for j in (0, 1):
            lane = frame(t, 2 * p + j)
            u = (t + 1) % L
            lane = (lane + (u == 0)) % 4
            a = frame(u, lane)
            r.append(2 * groups[(u, a // 2)] + a % 2)
    start = 2 * groups[(0, 0)]
    return label, r, start, 1 + 6 * n


class Audit:
    def __init__(self, n, verify):
        self.n = n
        self.verify = verify
        label, self.r, self.start, step = inner(n)
        self.pieces = chunks(self.r)
        self.d = len(self.pieces[0])
        self.probe = step * self.d - 1
        self.m = len(self.pieces)
        self.label = label
        assert self.m * self.d <= 899981
        self.checks = 0
        self.digest = sha256()
        origin = self.walk(0)
        self.crc = crc(origin)
        self.L, self.p = bwt(origin)
        assert self.L[-self.m :] == bytes([0, 1]) * (self.m // 2)
        self.stream, self.header, self.symbols = encode(self.L, self.p, self.crc)
        assert self.symbols[-self.m + 2 :] == bytes([2]) * (self.m - 2)
        # None of the chosen bits are needed to make this list.
        self.pos = [[] for _ in range(2 * n)]
        for g, z in enumerate(label):
            if z is not None:
                assert g > 0 and label[g - 1] is None and label[g + 1] is None
                i = self.header + 8 * (len(self.symbols) - self.m + 2 * g) + 6
                self.pos[z] += [i, i + 16]
        assert [len(u) for u in self.pos] == [16] * n + [8] * n
        flat = [j for v in self.pos for j in v]
        assert flat == sorted(set(flat))
        self.stop = self.pos[n][0]
        self.row = origin
        self.hist = Counter(origin)

    def walk(self, x):
        order = []
        q = self.start
        seen = bytearray(self.m)
        for _ in range(self.m):
            assert not seen[q]
            seen[q] = 1
            order.append(self.pieces[q])
            p = self.r[q]
            z = self.label[p >> 1]
            q = p if z is None else p ^ ((x >> z) & 1)
        assert q == self.start and all(seen)
        return b"".join(order)

    def projected(self, x):
        """Create the actual file from the bits only, without following the path."""
        a = bytearray(self.stream)
        while x:
            low = x & -x
            for i in self.pos[low.bit_length() - 1]:
                a[i >> 3] ^= 128 >> (i & 7)
            x ^= low
        return bytes(a)

    def test(self, x):
        assert 0 <= x < 1 << (2 * self.n)
        compressed = self.projected(x)
        y = bz2.decompress(compressed)
        if self.verify:
            a = subprocess.run(
                [str(self.verify.resolve())],
                input=compressed,
                capture_output=True,
                check=True,
            ).stdout
            assert a == y
        assert y == self.walk(x)
        parity = (x & (x >> self.n) & ((1 << self.n) - 1)).bit_count() % 2
        assert y[self.probe] == parity
        assert crc(y) == self.crc and Counter(y) == self.hist
        # Actual cyclic ranks, primary, full byte image of the compressed file.
        l, p = bwt(y)
        s, header, _ = encode(l, p, self.crc)
        assert self.p == p and l[: -self.m] == self.L[: -self.m]
        assert header == self.header and s == compressed
        for g, v in enumerate(self.label):
            b = 0 if v is None else x >> v & 1
            assert tuple(l[-self.m + 2 * g : -self.m + 2 * g + 2 or None]) == (b, b ^ 1)
        self.checks += 1
        self.digest.update(compressed)
        self.digest.update(y)
        return compressed, y

    def report(self):
        print(
            f"dimension {self.n} slots {self.m} chunk {self.d} raw {self.m * self.d} "
            f"compressed {len(self.stream)} symbols {len(self.symbols)} header {self.header}"
        )
        print(
            f"primary {self.p} crc {self.crc:08x} output {self.probe} "
            f"x_first {self.pos[0][0]} cut {self.stop} y_last {self.pos[-1][-1]}"
        )
        print(f"files {self.checks} sha256 {self.digest.hexdigest()}")


def main(args):
    eliminate(32, 1)
    print("crc_ranks 32 32")
    gen = random.Random(442007)
    for n in [1, 2, 3, 4, 17, 128, args.largest]:
        a = Audit(n, args.verify)
        trials = (
            list(range(1 << (2 * n)))
            if n <= 4
            else [
                0,
                1 + (1 << n),
                (1 << (2 * n)) - 1,
                gen.getrandbits(2 * n),
                gen.getrandbits(2 * n),
            ]
        )
        for k, x in enumerate(trials):
            b, _y = a.test(x)
            if args.save and n == args.largest and k < 2:
                args.save.mkdir(exist_ok=True, parents=True)
                (args.save / f"switch-{n}-{k}.bz2").write_bytes(b)
        a.report()


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--save", type=Path)
    p.add_argument("--verify", type=Path)
    p.add_argument("--largest", type=int, default=1562)
    main(p.parse_args())
