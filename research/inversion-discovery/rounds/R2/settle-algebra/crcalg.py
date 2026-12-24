"""settle-algebra core: bzip2 block CRC-32 (MSB-first, poly 0x04C11DB7, init/xorout all-ones) as GF(2)[x]/P
algebra, RLE1 greedy parse, and the word-level (position-indexed) CRC construction.  Build-free, Python 3 + numpy.

Conventions: a byte string M of N bytes is the polynomial M(x) = int.from_bytes(M, 'big') (first byte's MSB is
the top coefficient).  P(x) = x^32 + 0x04C11DB7.  C_raw(M) := M(x) * x^32 mod P (register after M from 0).
bzip2 CRC(M) = (0xFFFFFFFF * x^(8N) + C_raw(M)) mod P  XOR 0xFFFFFFFF.
Concatenation law: C_raw(A || B) = C_raw(A) * x^(8|B|) + C_raw(B)  (mod P).
"""
from __future__ import annotations

import functools
import os
import random
import zlib

import numpy as np

POLY = 0x104C11DB7          # P(x) with the x^32 term
MASK32 = 0xFFFFFFFF
_REV8 = np.array([int(f"{i:08b}"[::-1], 2) for i in range(256)], np.uint8)


def rev32(v: int) -> int:
    return int(f"{v:032b}"[::-1], 2)


def crc_raw(data) -> int:
    """C_raw(M) = M(x) x^32 mod P via zlib (reflected engine on bit-reversed bytes)."""
    b = _REV8[np.frombuffer(bytes(data), np.uint8)].tobytes() if not isinstance(data, np.ndarray) else _REV8[data].tobytes()
    r = zlib.crc32(b, MASK32) ^ MASK32          # reflected register from init 0, no xorout
    return rev32(r)


def crc_bzip2(data) -> int:
    b = _REV8[np.frombuffer(bytes(data), np.uint8)].tobytes() if not isinstance(data, np.ndarray) else _REV8[data].tobytes()
    return rev32(zlib.crc32(b))                  # init all-ones, xorout all-ones, symmetric under reversal


def clmul(a: int, b: int) -> int:
    r = 0
    while b:
        if b & 1:
            r ^= a
        a <<= 1
        b >>= 1
    return r


def pmod(a: int) -> int:
    """a mod P for a polynomial of any degree (bit i = coefficient of x^i)."""
    while a.bit_length() > 32:
        a ^= POLY << (a.bit_length() - 33)
    return a


def mulmod(a: int, b: int) -> int:
    return pmod(clmul(a, b))


@functools.lru_cache(maxsize=None)
def xpow(k: int) -> int:
    """x^k mod P for k >= 0 (square-and-multiply)."""
    r, base = 1, 2
    while k:
        if k & 1:
            r = mulmod(r, base)
        base = mulmod(base, base)
        k >>= 1
    return r


# x is a unit mod P (P(0) = 1): x^-1 = (P - 1)/x = 0x04C11DB7 >> 1 | x^31
XINV = (POLY ^ 1) >> 1


@functools.lru_cache(maxsize=None)
def xpow_neg(k: int) -> int:
    """x^-k mod P."""
    r, base = 1, XINV
    while k:
        if k & 1:
            r = mulmod(r, base)
        base = mulmod(base, base)
        k >>= 1
    return r


def crc_from_raw(raw: int, N: int) -> int:
    """full bzip2 CRC of an N-byte message whose C_raw is raw."""
    return pmod(clmul(MASK32, xpow(8 * N)) ^ raw) ^ MASK32


# ---------------------------------------------------------------- RLE1 (bzip2 decode semantics)
def rle1_frames(T: np.ndarray):
    """greedy RLE1 parse of pre-RLE1 T: frame starts s (quartet s..s+3, count byte s+4) and counts k.
    Sequential reference over equal-byte stretches (only stretches of >= 4 can start a frame).
    Raises ValueError('RunUnfinished') if T ends inside a quartet's count position."""
    n = len(T)
    head = np.ones(n, bool)
    head[1:] = T[1:] != T[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    starts, counts = [], []
    # walk with explicit state: position j where the parse is 'fresh' (no pending run);
    # only positions inside stretches of length >= 4 matter, handle them in order.
    Tl = T
    resume = 0                      # first position not consumed by a previous frame
    for x in np.flatnonzero(ln >= 4).tolist():
        s0, l0 = int(st[x]), int(ln[x])
        a = max(s0, resume)         # a count byte of the previous frame may have eaten the first byte
        while a + 4 <= s0 + l0:     # a quartet fits inside this stretch
            if a + 4 >= n:
                raise ValueError("RunUnfinished")
            starts.append(a)
            counts.append(int(Tl[a + 4]))
            a += 5
            resume = a
        # bytes a..s0+l0-1 (< 4 of them) are plain
    return np.array(starts, np.int64), np.array(counts, np.int64)


def rle1_decode(T: np.ndarray, starts, counts):
    """post-RLE1 output bytes and the map from pre-RLE1 position to post-RLE1 position (for every t)."""
    n = len(T)
    if len(starts) == 0:
        return T.copy(), np.arange(n + 1, dtype=np.int64)
    rep = np.ones(n, np.int64)
    rep[starts + 4] = counts          # count byte becomes k copies of the run byte
    val = T.copy()
    val[starts + 4] = T[starts]
    out = np.repeat(val, rep)
    pos = np.concatenate(([0], np.cumsum(rep)))   # pos[t] = post-RLE1 offset of pre-RLE1 byte t
    return out, pos


def selftest(seed=1):
    rnd = random.Random(seed)
    assert crc_bzip2(b"123456789") == 0xFC891918, hex(crc_bzip2(b"123456789"))
    for _ in range(300):
        a = bytes(rnd.randrange(256) for _ in range(rnd.randrange(0, 40)))
        b = bytes(rnd.randrange(256) for _ in range(rnd.randrange(0, 40)))
        # C_raw definition
        assert crc_raw(a) == pmod(int.from_bytes(a, "big") << 32) if a else crc_raw(a) == 0
        # concatenation law
        assert crc_raw(a + b) == pmod(clmul(crc_raw(a), xpow(8 * len(b))) ^ crc_raw(b))
        # affine part
        assert crc_bzip2(a + b) == crc_from_raw(crc_raw(a + b), len(a + b))
        # negative powers
        k = rnd.randrange(0, 5000)
        assert mulmod(xpow(k), xpow_neg(k)) == 1
    # unreduced accumulation: XOR of 94-bit products C*B*A then one reduction == XOR of reduced products
    for _ in range(200):
        terms = [(rnd.getrandbits(32), rnd.getrandbits(32), rnd.getrandbits(32)) for _ in range(rnd.randrange(1, 50))]
        acc = 0
        red = 0
        for c, b_, a_ in terms:
            p = clmul(clmul(c, b_), a_)
            assert p.bit_length() <= 94
            acc ^= p
            red ^= mulmod(mulmod(c, b_), a_)
        assert acc.bit_length() <= 94 and pmod(acc) == red
    # 64-bit chunk x 32 x 32 -> <= 127 bits
    for _ in range(200):
        ch, b_, a_ = rnd.getrandbits(64), rnd.getrandbits(32), rnd.getrandbits(32)
        assert clmul(clmul(ch, b_), a_).bit_length() <= 127
    # RLE1 parse against a byte-at-a-time reference on adversarial strings
    def ref(T):
        st, ct = [], []
        i, n = 0, len(T)
        run, prev = 0, None
        while i < n:
            c = T[i]
            run = run + 1 if c == prev else 1
            prev = c
            if run == 4:
                if i + 1 >= n:
                    raise ValueError("RunUnfinished")
                st.append(i - 3)
                ct.append(T[i + 1])
                i += 2
                run, prev = 0, None
                continue
            i += 1
        return st, ct
    for _ in range(3000):
        n = rnd.randrange(1, 30)
        T = np.array([rnd.choice([97, 97, 97, 98]) for _ in range(n)], np.uint8)
        try:
            r = ref(T.tolist())
        except ValueError:
            try:
                rle1_frames(T)
            except ValueError:
                continue
            raise AssertionError("unfinished not detected")
        s, c = rle1_frames(T)
        assert s.tolist() == r[0] and c.tolist() == r[1], (T.tolist(), s, r)
    print("selftest OK: crc check value, concatenation law, affine part, x^-1, unreduced 94/127-bit accumulation, RLE1 parse")


if __name__ == "__main__":
    selftest()
