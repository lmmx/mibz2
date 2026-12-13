"""Compute a chosen output byte in the compressed selector header. Audit only."""

import argparse
import bz2
import random
import subprocess
from hashlib import sha256
from itertools import product
from pathlib import Path

from fork_payload import answer_pair
from lastbit import crc

# Lengths of the unary moves (rank plus one).
PAIR = (((2, 3), (3, 2)), ((3, 3), (4, 2)), ((3, 1), (2, 2)), ((2, 3), (4, 1)))
I = tuple(range(5))


def apply(state, moves):
    a = list(state)
    for i in moves:
        a.insert(0, a.pop(i - 1))
    return tuple(a)


def unary(v):
    return "".join("1" * (i - 1) + "0" for i in v)


def check_small():
    for a, b in PAIR:
        assert sum(a) == sum(b)
        assert sum(p != q for p, q in zip(unary(a), unary(b))) == 2
    for x, y in product(range(2), repeat=2):
        v = tuple(i for j, row in enumerate(PAIR) for i in row[(x, y)[j % 2]])
        assert len(v) == 8 and sum(v) == 20
        assert apply(I, v) == ((1, 0, 3, 2, 4) if x * y else I)


def canonical(s):
    # s=0 makes symbol 151 the special seven-bit code, s=1 makes it 150.
    l = [8] * 256
    l[151 - s] = 7
    l[150 + s] = l[152] = 9
    header = f"{l[0]:05b}"
    prev = l[0]
    for z in l:
        header += ("10" if z > prev else "11") * abs(z - prev) + "0"
        prev = z
    lookup = [None] * 256
    k = 0
    for length in range(7, 10):
        for j, x in enumerate(l):
            if length == x:
                assert k % (1 << (9 - length)) == 0
                lookup[j] = format(k >> (9 - length), f"0{length}b")
                k += 1 << (9 - length)
    assert k == 512
    return header, lookup


def pack(s):
    return (int(s, 2) << (-len(s) % 8)).to_bytes((len(s) + 7) // 8, "big")


def simulate(bits, count):
    state = list(range(6))
    out = []
    j = 0
    for _ in range(count):
        k = bits.index("0", j)
        state.insert(0, state.pop(k - j))
        out.append(state[0])
        j = k + 1
    assert j == len(bits)
    return out


class File:
    def __init__(self, n, verify):
        self.verify = verify
        self.n = n
        self.answer, self.data, self.key = answer_pair(n)
        self.crc = crc(self.answer[0])
        self.count = (len(self.data) + 50) // 50
        assert self.count <= 18002
        self.decide = (len(self.data) - 1) // 50
        h0, c0 = canonical(0)
        h1, c1 = canonical(1)
        assert [i for i in range(256) if c0[i] != c1[i]] == [150, 151]
        assert c0[151] == c1[150] == "0000000"
        self.pre = (
            f"{0x425A6839:032b}{0x314159265359:048b}{self.crc:032b}0{1:024b}"
            + "1" * (16 + 254)
            + "00"
            + f"110{self.count:015b}"
        )
        self.suf = h0 + h1 + h0 * 4
        self.symbols = self.data + bytes([255])
        self.c0, self.c1 = c0, c1
        self.payload = "".join(c0[i] for i in self.symbols)
        self.suf += self.payload + f"{0x177245385090:048b}{self.crc:032b}"
        self.unsafe = {i // 50 for i, k in enumerate(self.data) if k in (150, 151)}
        self.first = min(self.unsafe)
        assert self.first < self.decide
        self.hash = sha256()
        self.checks = 0

    def suffix(self, used):
        assert used <= self.first
        return (
            "111110"
            + "0" * (self.decide - used - 1)
            + "10"
            + "0" * (self.count - 1 - self.decide)
        )

    def form(self, bits):
        data = self.pre + bits + self.suf
        return pack(data)

    def test(self, bits, expected, projected=None):
        choices = simulate(bits, self.count)
        assert all(
            (choices[i] == 5 if i < self.decide else choices[i] == expected)
            for i in self.unsafe
        )
        assert choices[self.decide] == expected
        encoded = self.form(bits)
        if projected is not None:
            assert encoded == projected
        plain = bz2.decompress(encoded)
        assert plain == self.answer[expected] and plain[0] == expected
        if self.verify:
            raw = subprocess.run(
                [str(self.verify.resolve())],
                input=encoded,
                capture_output=True,
                check=True,
            ).stdout
            assert raw == plain
        self.hash.update(encoded)
        self.hash.update(plain)
        self.checks += 1
        return encoded

    def report(self):
        print(
            f"raw {self.n} crc {self.crc:08x} knob {self.key:08x} "
            f"symbols {len(self.data)} selectors {self.count} rare {sorted(self.unsafe)}"
        )
        print(
            f"fixed_payload_bits {len(self.payload)} sha256 {sha256(pack(self.payload)).hexdigest()}"
        )
        print(f"files {self.checks} sha256 {self.hash.hexdigest()}")


def controls(x, y):
    return "".join(unary(row[(x, y)[j % 2]]) for j, row in enumerate(PAIR))


def direct_first(blob, m):
    # Projected family only. No table, dictionary, or cached output.
    parity = 0
    for i in range(0, m, 3):
        start, offset = divmod(428 + 20 * i, 8)
        word = (int.from_bytes(blob[start : start + 8], "big") << offset) & (
            (1 << 64) - 1
        )
        mask = ((1 << 57) | (1 << 37) | (1 << 17)) & ~(
            (1 << (57 - 20 * min(2, m - i - 1))) - 1
        )
        parity ^= (word & (word >> 6) & mask).bit_count() & 1
    return parity


def family(f, m, save, gen):
    assert 8 * m <= f.first
    suffix = f.suffix(8 * m)
    zero = controls(0, 0) * m + suffix
    template = f.form(zero)
    positions = []
    for v in (controls(1, 0), controls(0, 1)):
        a = [j for j, z in enumerate(v) if z != zero[j]]
        assert len(a) == 4
        positions.append(a)
    assert not set(positions[0]) & set(positions[1])
    batch = (
        list(range(1 << (2 * m)))
        if m <= 4
        else [
            0,
            (1 << m) + 1,
            1,
            1 << m,
            (1 << (2 * m)) - 1,
            *[gen.getrandbits(2 * m) for _ in range(9)],
        ]
    )
    print(
        f"dimension {m} first {len(f.pre)} stride 20 relative {positions} "
        f"protected {len(f.pre) + 20 * m} bytes {len(template)}"
    )
    for k, v in enumerate(batch):
        x = v & ((1 << m) - 1)
        y = v >> m
        expected = (x & y).bit_count() % 2
        # Actual production of a test instance with only input literals.
        a = bytearray(template)
        for j in range(m):
            for u, w in enumerate([x, y]):
                if w >> j & 1:
                    for h in positions[u]:
                        i = len(f.pre) + 20 * j + h
                        a[i >> 3] ^= 128 >> (i & 7)
        bits = "".join(controls((x >> j) & 1, (y >> j) & 1) for j in range(m)) + suffix
        assert direct_first(a, m) == expected
        s = f.test(bits, expected, a)
        if f.n > 6000 and k < 2:
            if save:
                save.mkdir(exist_ok=True, parents=True)
                (save / f"selectors-{m}-{k}.bz2").write_bytes(s)
            print(f"answer {expected} file_digest {sha256(s).hexdigest()}")


def even_words():
    # Find an equal-width, equal-weight expression for every even permutation.
    v = {(I, 0): ()}
    for t in range(1, 21):
        v = {
            (apply(p, (r,)), w + r): q + (r,)
            for (p, w), q in v.items()
            for r in range(1, 6)
        }
        for s in range(t, 5 * t + 1, 2):
            a = {p: k for (p, w), k in v.items() if w == s}
            if len(a) == 60:
                for p, k in a.items():
                    assert apply(I, k) == p and len(k) == t and len(unary(k)) == s
                    assert (
                        sum(p[i] > p[j] for i in range(5) for j in range(i + 1, 5)) % 2
                        == 0
                    )
                return t, s, a
    raise AssertionError()


def main(args):
    check_small()
    t, s, a = even_words()
    print(
        f"all_even {len(a)} moves {t} bits {s} max_rank {max(max(k) for k in a.values()) - 1}"
    )
    gen = random.Random(155026)
    f = File(6000, args.verify)
    for m in range(1, 5):
        family(f, m, None, gen)
    # Check all sixty programs on whole real files. Apply a fixed read
    # selecting the slot containing either original table 0 or 1.
    for p, k in sorted(a.items()):
        for b in (0, 1):
            suffix = f.suffix(t)
            j = 1 + p.index(b)
            bits = (
                unary(k)
                + suffix[: 6 + f.decide - t - 1]
                + "1" * j
                + "0"
                + "0" * (f.count - 1 - f.decide)
            )
            f.test(bits, b)
    f.report()
    f = File(899978, args.verify)
    family(f, f.first // 8, args.save, gen)
    f.report()


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--save", type=Path)
    p.add_argument("--verify", type=Path)
    main(p.parse_args())
