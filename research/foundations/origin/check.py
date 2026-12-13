"""Check the rectangle and the 4,135,213 lower bound from the pinned bytes.

Python 3.11+, standard library. Intended only for the pinned file with
assertions enabled. The first 96 sites are inner, the second 96 outer.
"""

import argparse
import bz2
import random
from base64 import b64decode
from binascii import crc32
from hashlib import sha256
from itertools import accumulate
from pathlib import Path

ROOT = Path(__file__).resolve().parent
START, END = 57732208, 58604240
L, R = 440010, 710333
GOAL = 2380574304
WIDTH = 65536
N = 899981
rev = bytes(int(f"{i:08b}"[::-1], 2) for i in range(256))


def checksum(word):
    return int.from_bytes(
        crc32(word.translate(rev)).to_bytes(4, "little").translate(rev), "big"
    )


class Block:
    def __init__(self, file):
        assert (
            sha256(file).hexdigest()
            == "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
        )
        assert START % 8 == END % 8 == 0
        self.raw = file[START // 8 : END // 8]
        self.bits = "".join(format(x, "08b") for x in self.raw)
        self.pos = 0
        get = self.get
        assert get(48) == 0x314159265359 and get(32) == GOAL and get(1) == 0
        self.root = get(24)
        top = get(16)
        seq = []
        for k in range(16):
            if top & (32768 >> k):
                z = get(16)
                seq.extend(16 * k + j for j in range(16) if z & (32768 >> j))
        self.alpha = seq
        tables = list(range(get(3)))
        sel = []
        for _ in range(get(15)):
            j = 0
            while get(1):
                j += 1
            v = tables.pop(j)
            tables.insert(0, v)
            sel.append(v)
        books = []
        stop = len(seq) + 1
        for _ in tables:
            w = get(5)
            length = []
            for _ in range(stop + 1):
                while get(1):
                    w += 1 - 2 * get(1)
                assert 1 <= w <= 20
                length.append(w)
            codes = {}
            k = 0
            for w in range(1, max(length) + 1):
                k <<= 1
                for j, d in enumerate(length):
                    if d == w:
                        assert k < 1 << w
                        codes[j] = format(k, f"0{w}b")
                        k += 1
            books.append((codes, {s: x for x, s in codes.items()}))
        self.s = []
        self.table = []
        self.at = []
        while True:
            enc, dec = books[sel[len(self.s) // 50]]
            t = self.pos
            self.at.append(t)
            self.table.append(enc)
            w = 1
            while self.bits[t : t + w] not in dec:
                w += 1
                assert w <= 20
            x = dec[self.bits[t : t + w]]
            self.pos += w
            if x == stop:
                break
            self.s.append(x)
        assert self.pos == len(self.bits)

    def get(self, n):
        k = self.pos
        self.pos += n
        return int(self.bits[k : self.pos], 2)

    def column(self, sites):
        seq = self.alpha[:]
        rows = {}
        changed = {}
        t = 1
        v = bytearray()
        for i, x in enumerate(self.s):
            if i in sites:
                rows[i] = len(v)
                x, y, z, d = self.s[i : i + 4]
                assert x >= 2 and y >= 3 and z >= 3 and d in (2, 3)
                alt = [y - (x >= y), x + (x < y), z, 5 - d]
                assert min(alt) >= 2

                def simulate(m):
                    a = seq[:]
                    word = []
                    for j in m:
                        a.insert(0, a.pop(j - 1))
                        word.append(a[0])
                    return a, word

                old, one = simulate([x, y, z, d])
                new, two = simulate(alt)
                assert old == new and one[0] != one[1] and one == two[1::-1] + two[2:]
                support = []
                for j, b in enumerate(alt, i):
                    prev = self.table[j][self.s[j]]
                    now = self.table[j][b]
                    assert len(prev) == len(now)
                    support.extend(
                        self.at[j] + r
                        for r, (x0, y0) in enumerate(zip(prev, now))
                        if x0 != y0
                    )
                assert support
                changed[i] = support
            if x < 2:
                v.extend([seq[0]] * ((x + 1) * t))
                t *= 2
            else:
                t = 1
                seq.insert(0, seq.pop(x - 1))
                v.append(seq[0])
        self.change = [changed[j] for j in sites]
        return v, [rows[j] for j in sites]

    def verify(self, a, b):
        bits = bytearray(self.raw)
        for k, t in enumerate((a, b)):
            while t:
                i = (t & -t).bit_length() - 1
                t &= t - 1
                for j in self.change[96 * k + i]:
                    bits[j // 8] ^= 128 >> (j % 8)
        return bz2.decompress(
            b"BZh9" + bits + bytes.fromhex("177245385090") + GOAL.to_bytes(4, "big")
        )


def reference(block, sites):
    assert len(sites) == 192 and all(
        b >= a + 4 for a, b in zip(sorted(sites), sorted(sites)[1:])
    )
    col, rows = block.column(sites)
    n = len(col)
    count = [0] * 257
    for b in col:
        count[b + 1] += 1
    cur = list(accumulate(count))
    go = [0] * n
    label = bytearray(n)
    for j, b in enumerate(col):
        k = cur[b]
        cur[b] += 1
        go[k] = j
        label[k] = b
    marks = {block.root}
    for y in rows:
        assert label[y] == label[y + 1] and col[y] != col[y + 1]
        marks.update([y, y + 1])
    assert len(marks) == 385
    text = bytearray()
    pos = {}
    x = block.root
    last = -1
    run = 0
    for _ in range(n):
        b = label[x]
        if x in marks:
            assert x not in pos and run < 4 and b != last
            pos[x] = len(text)
        if run == 4:
            text.extend([last] * b)
            run = 0
            last = -1
        else:
            run = run + 1 if last == b else 1
            last = b
            text.append(b)
        x = go[x]
    assert x == block.root and run < 4 and set(pos) == marks
    assert len(text) == N and text == block.verify(0, 0) and checksum(text) == GOAL
    pairs = [(pos[y], pos[y + 1]) for y in rows]
    assert all(L < x < R for pair in pairs[:96] for x in pair)
    assert all(x < L or x > R for pair in pairs[96:] for x in pair)
    distance = min(min(t) for t in block.change[:96]) - max(
        max(t) for t in block.change[96:]
    )
    assert distance == 149636
    print(
        "tape",
        len(block.raw),
        "bytes",
        len(block.s),
        "symbols before EOB",
        n,
        "rows",
        len(text),
        "expanded, gap",
        distance,
        flush=True,
    )
    return bytes(text), pairs


def worker(word, pairs, start=0, marker=0):
    # Split one fixed word at the two heads of each switch.
    at = sorted(
        [(0, 0)]
        + [
            (x - start, 1 + i * 2 + j)
            for i, pair in enumerate(pairs)
            for j, x in enumerate(pair)
        ]
    )
    assert len(at) == 193 and at[0] == (0, 0) and at[1][0] > 0 and at[-1][0] < len(word)
    go = {y: t for (_, y), (_, t) in zip(at, at[1:] + at[:1])}
    part = {y: word[p:q] for (p, y), (q, _) in zip(at, at[1:] + [(len(word), None)])}
    assert min(map(len, part.values())) > 0 and sum(map(len, part.values())) == len(
        word
    )
    mark = next(j for j in range(193) if j == 192 or at[j + 1][0] > marker)

    def walk(z):
        x = 0
        r = []
        for _ in range(193):
            r.append(x)
            x = go[x]
            if x and z >> ((x - 1) // 2) & 1:
                x = 1 + ((x - 1) ^ 1)
        assert not x and len(set(r)) == 193
        t = marker - at[mark][0] + sum(len(part[h]) for h in r[: r.index(at[mark][1])])
        return b"".join(part[x] for x in r), t

    return walk


def masks(name):
    words = [
        b64decode(s, validate=True)
        for s in (ROOT / (name + ".txt")).read_text().splitlines()
    ]
    assert len(words) == len(set(words)) == 8192 and all(
        len(s) == 12 and any(s) for s in words
    )
    return [int.from_bytes(s, "little") for s in words]


def insert(H, y):
    while y:
        low = (y & -y).bit_length() - 1
        x = H.get(low)
        if x is None:
            H[low] = y
            return
        y ^= x


def leaders(proj, shifts):
    # Each source v is a nonzero leading-byte vector. Compute where
    # this vector can be offered to a separate echelon basis at each
    # answer byte. All positions in one Python integer, no bit hashing.
    m = 0
    for t in shifts:
        m |= 1 << t
    m ^= 1 << (m.bit_length() - 1)
    lines = {}
    for i, x in proj.items():
        r = i // 8
        v = (x >> (8 * r)) & 255
        lines[v] = lines.get(v, 0) | (m << r)
    a = [[0] * 8 for i in range(8)]
    for v, h in lines.items():
        b = [h if v >> i & 1 else 0 for i in range(8)]
        for i in range(8):
            new = b[i] & ~a[i][i]
            for j in range(i, 8):
                a[i][j] |= b[j] & new
                if j > i:
                    b[j] ^= a[i][j] & b[i]
            assert not (b[i] & ~a[i][i])
    size = [a[i][i].bit_count() for i in range(8)]
    print("ranks by low bit", *size, "total", sum(size), flush=True)
    return sum(size)


def run(args):
    block = Block(Path(args.input).read_bytes())
    sites = [int(k) for k in (ROOT / "sites.txt").read_text().split()]
    text, pairs = reference(block, sites)
    atom = text[L:R]
    target = checksum(atom)
    A, B = masks("inner"), masks("outer")
    inside = worker(atom, pairs[:96], L)
    outside = worker(text, pairs[96:], marker=L)
    H = {}
    ref = int.from_bytes(atom[:WIDTH], "little")
    for i, h in enumerate(A):
        y, _ = inside(h)
        assert y != atom and checksum(y) == target
        insert(H, ref ^ int.from_bytes(y[:WIDTH], "little"))
        if args.all or not i:
            assert block.verify(h, 0) == text[:L] + y + text[R:]
    assert len(H) == 8152
    print("atom", len(atom), "prefix", WIDTH, "rank", len(H), flush=True)
    S = {L}
    shifts = []
    for i, h in enumerate(B):
        y, t = outside(h)
        assert y[t : t + R - L] == atom and y != text and checksum(y) == GOAL
        if args.all or not i:
            assert block.verify(0, h) == y
        S.add(t)
        shifts.append(t)
    assert len(S) == 6817 and min(S) == 11882 and max(S) == 614744
    print("offsets", len(S), min(S), max(S), flush=True)
    assert leaders(H, S) == 4135213
    if args.emit:
        where = Path(args.emit)
        where.mkdir()
        with (where / "leading").open("w") as f:
            for i, v in sorted(H.items()):
                r = i // 8
                z = (v >> (8 * r)).to_bytes(WIDTH - r, "little")[:128]
                print(i, z.hex(), file=f)
        with (where / "shifts").open("w") as f:
            for t in shifts:
                print(t, file=f)
    rng = random.Random(98413)
    for i in range(args.pairs):
        a = rng.choice(A)
        b = rng.choice(B)
        w, _ = inside(a)
        z, t = outside(b)
        assert block.verify(a, b) == z[:t] + w + z[t + R - L :]
    print(
        "libbz2 checks",
        1 + (16384 if args.all else 2) + args.pairs,
        "including reference",
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("input")
    p.add_argument("--all", action="store_true")
    p.add_argument("--pairs", type=int, default=12)
    p.add_argument("--emit")
    run(p.parse_args())
