"""Produce genuine one-bit pairs and verify them. Python 3 + NumPy, optional Rust verifier."""

from pathlib import Path
from itertools import groupby
from collections import Counter
from hashlib import sha256
import argparse
import bz2
import binascii
import subprocess
import numpy as np

REV = bytes(int(f"{c:08b}"[::-1], 2) for c in range(256))


def crc(x):
    return int.from_bytes(
        binascii.crc32(x.translate(REV)).to_bytes(4, "little").translate(REV), "big"
    )


assert crc(b"123456789") == 0xFC891918


def body(lo, hi, n, seed):
    """Use many prescribed bits without adjacent repeats, include every requested byte."""
    assert hi - lo >= 4 and n >= 2 * (hi - lo)
    a = bytearray(range(lo, hi))
    mask = (1 << 64) - 1
    v = seed
    while len(a) < n:
        v ^= (v << 13) & mask
        v ^= v >> 7
        v ^= (v << 17) & mask
        c = lo + v % (hi - lo - 1)
        a.append(c + (c >= a[-1]))
    return a


def bwt(x):
    """Cyclic doubling with true lexicographic ranks. Require primitive."""
    n = len(x)
    t = np.frombuffer(x, dtype=np.uint8).astype(np.int64)
    a = t
    r = 1
    while r < n:
        pair = a * n + np.roll(a, -r)
        o = np.argsort(pair, kind="stable")
        distinct = pair[o[:-1]] != pair[o[1:]]
        if distinct.all():
            return t[o - 1].astype(np.uint8).tobytes(), int(np.nonzero(o == 0)[0][0])
        a = np.empty_like(pair)
        a[o] = np.cumsum(np.r_[0, distinct])
        r *= 2
    raise ValueError("not primitive")


def emit_mtf(L):
    q = bytearray(range(254))
    t = bytearray()
    for c, g in groupby(L):
        s = q.index(c)
        w = sum(1 for _ in g)
        if s:
            t.append(s + 1)
            w -= 1
            q.insert(0, q.pop(s))
        while w:
            w -= 1
            t.append(w & 1)
            w >>= 1
    return bytes(t)


def encode(L, p, check):
    assert set(L) == set(range(254))
    a = emit_mtf(L)
    selectors = (len(a) + 1 + 49) // 50
    assert 1 <= selectors <= 18002
    # Identical complete 8-bit tables. Select the first one in every group of 50.
    h = (
        f"{0x425A6839:032b}{0x314159265359:048b}{check:032b}0{p:024b}"
        + "1" * (16 + 254)
        + "00"
    )
    h += f"010{selectors:015b}" + "0" * selectors + ("01000" + "0" * 256) * 2
    s = f"{0x177245385090:048b}{check:032b}"
    # Join three independently sized bit strings, alignment only at end.
    top = (int(h, 2) << (8 * (len(a) + 1))) | (int.from_bytes(a, "big") << 8) | 255
    value = top << len(s) | int(s, 2)
    size = len(h) + 8 * (len(a) + 1) + len(s)
    return (value << (-size % 8)).to_bytes((size + 7) // 8, "big"), len(h), a


def patch(words, orders, targets, knob):
    """Apply the same toggles to a shared movable word in both messages."""

    def plain(o):
        return b"".join(bytes([targets[o][j]]) + words[j] for j in orders[o])

    def diff():
        return crc(plain(0)) ^ crc(plain(1))

    base = words[knob]
    a = 300
    base[a : a + 32] = bytes([92, 96]) * 16
    rhs = diff()
    cols = []
    for j in range(32):
        base[a + j] ^= 1
        cols.append(diff() ^ rhs)
        base[a + j] ^= 1
    basis = {}
    for j, d in enumerate(cols):
        coeff = 1 << j
        while d:
            k = d.bit_length() - 1
            if k not in basis:
                basis[k] = d, coeff
                break
            b, c = basis[k]
            d ^= b
            coeff ^= c
    assert len(basis) == 32
    solution = 0
    while rhs:
        b, c = basis[rhs.bit_length() - 1]
        rhs ^= b
        solution ^= c
    for j in range(32):
        base[a + j] ^= solution >> j & 1
    assert not diff()
    return plain(0), plain(1), solution


def run(fixed, d, save, verify):
    if not fixed:
        lab = "first"
        words = [
            bytearray([250]) + body(3, 85, d - 2, 171),
            bytearray([251]),
            bytearray([252]) + body(85, 167, d - 2, 991),
            bytearray([253]) + body(167, 250, d - 2, 91),
        ]
        orders = ((2, 3, 0, 1), (3, 0, 2, 1))
        targets = ((0, 2, 1, 2), (0, 2, 1, 0))
        p = 1
        knob = 2
    else:
        lab = "second"
        # [0,A,1,B,2,P] vs [0,B,2,A,1,P], tail A,B,P.
        words = [
            bytearray([251]) + body(3, 126, d - 2, 171),
            bytearray([252]) + body(126, 251, d - 2, 991),
            bytearray([253]),
        ]
        orders = ((0, 1, 2), (1, 0, 2))
        targets = ((0, 1, 2), (2, 0, 1))
        p = 0
        knob = 0
    x, y, solution = patch(words, orders, targets, knob)
    n = len(x)
    assert len(y) == n and 0 < n <= 899981
    assert (Counter(x) == Counter(y)) == fixed
    assert not any(
        a == b == c == d
        for msg in (x, y)
        for a, b, c, d in zip(msg, msg[1:], msg[2:], msg[3:])
    )
    L, i = bwt(x)
    M, j = bwt(y)
    k = len(words)
    assert (
        i == j == p
        and L[:-k] == M[:-k]
        and tuple(L[-k:]) == targets[0]
        and tuple(M[-k:]) == targets[1]
    )
    h = crc(x)
    u, header, S = encode(L, p, h)
    v, h2, T = encode(M, p, h)
    assert h2 == header and len(u) == len(v) and len(S) == len(T)
    mask = int.from_bytes(u, "big") ^ int.from_bytes(v, "big")
    assert mask.bit_count() == 1
    index = 8 * len(u) - mask.bit_length()
    distance = header + len(S) * 8 - index
    assert distance == (18 if fixed else 1)
    count = sum(a != b for a, b in zip(x, y))
    assert next(j for j, (a, b) in enumerate(zip(x, y)) if a != b) == int(fixed)
    assert count == n - 2
    print(
        f"{lab} n={n} differing={count} origPtr={p} rank=32 solution={solution:08x} crc={h:08x}"
    )
    print(
        f"size={len(u)} header_bits={header} symbols_before_EOB={len(S)} bit0={index} distance_to_EOB={distance}"
    )
    print("tail", list(S[-k:]), list(T[-k:]), "prefix L", len(L) - k)
    for b, w, a in [(0, u, x), (1, v, y)]:
        assert bz2.decompress(w) == a
        if verify:
            z = subprocess.run(
                [str(verify.resolve())], input=w, capture_output=True, check=True
            ).stdout
            assert z == a
        print(
            "  compressed", b, sha256(w).hexdigest(), "decoded", sha256(a).hexdigest()
        )
        if save:
            save.mkdir(exist_ok=True, parents=True)
            (save / f"{lab}-{b}.bz2").write_bytes(w)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--save", type=Path)
    p.add_argument("--verify", type=Path)
    p.add_argument("--small", action="store_true")
    args = p.parse_args()
    run(False, 1000 if args.small else 299992, args.save, args.verify)
    run(True, 1000 if args.small else 449989, args.save, args.verify)
