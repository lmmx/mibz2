"""Knuth's MXOR CRC (pf1a 7.1.3 eqs. (179)-(183)) generalised from CRC-16 (p = x^16+x^15+x^2+1)
to CRC-32/BZIP2 (P = 0x04C11DB7, MSB-first, init and final XOR 0xFFFFFFFF), checked bit-exactly.

Knuth: for every byte alpha, alpha(x) x^64 = (alpha A)(x) + (alpha B)(x) x^-8 (mod p), so one
8x8 GF(2) matrix product per byte position (MXOR applies the same matrix to all eight bytes of
an octabyte) folds an unreduced 64-bit state forward by 64 bits, with one carried byte.
For a degree-32 P the same identity needs FOUR matrices A0..A3:
    alpha(x) x^64 = (alpha A0) + (alpha A1) x^-8 + (alpha A2) x^-16 + (alpha A3) x^-24 (mod P),
where (A0..A3 applied to alpha) are the four bytes of alpha(x) x^88 mod P (x invertible mod P).
State: S = t(x) + c(x) with t a 64-bit polynomial and c the three carried bytes at x^-8..x^-24.
Step:  t' = W xor (t A0) xor ((t A1) >> 8) xor ((t A2) >> 16) xor ((t A3) >> 24) xor (c << 40),
       c' = the bytes shifted out below position 0 (the x^-8, x^-16, x^-24 coefficients).
CRC = (t x^32 + c' x^32) mod P, final XOR.  Usage: python3 mxor_crc32.py [N_RANDOM_CASES]
"""
import bz2
import os
import random
import sys

P = 0x104C11DB7  # with the x^32 term


def pmod(a: int, m: int = P) -> int:
    dm = m.bit_length() - 1
    while a and a.bit_length() - 1 >= dm:
        a ^= m << (a.bit_length() - 1 - dm)
    return a


def crc_ref(data: bytes) -> int:
    """CRC-32/BZIP2 bit by bit (MSB-first register)."""
    r = 0xFFFFFFFF
    for b in data:
        r ^= b << 24
        for _ in range(8):
            r = ((r << 1) ^ 0x04C11DB7) & 0xFFFFFFFF if r & 0x80000000 else (r << 1) & 0xFFFFFFFF
    return r ^ 0xFFFFFFFF


# Byte tables of the four 8x8 matrices: TAB[j][alpha] = byte j (0 = highest) of alpha x^88 mod P.
TAB = [[0] * 256 for _ in range(4)]
for a in range(256):
    r = pmod(a << 88)
    for j in range(4):
        TAB[j][a] = (r >> (24 - 8 * j)) & 0xFF


def as_matrix(tab):
    """The 8x8 GF(2) matrix (rows = images of the unit bytes) and a linearity check."""
    rows = [tab[1 << i] for i in range(8)]
    for a in range(256):
        acc = 0
        for i in range(8):
            if a >> i & 1:
                acc ^= rows[i]
        assert acc == tab[a], "table is not GF(2)-linear"
    return rows


MATS = [as_matrix(t) for t in TAB]


def mxor(t: int, tab) -> int:
    """MMIX MXOR t,A with the same 8x8 matrix applied to each of the eight bytes of t."""
    out = 0
    for k in range(8):
        out |= tab[(t >> (8 * k)) & 0xFF] << (8 * k)
    return out


def crc_mxor(data: bytes) -> int:
    data = bytearray(data)
    if len(data) < 4:
        return crc_ref(bytes(data))
    for i in range(4):  # the init value is the first four bytes XORed with 0xFF
        data[i] ^= 0xFF
    data = bytes((-len(data)) % 8) + bytes(data)  # leading zeros are harmless once init is 0
    words = [int.from_bytes(data[i:i + 8], "big") for i in range(0, len(data), 8)]
    t, c = words[0], 0
    mats = 0
    for w in words[1:]:
        u0, u1, u2, u3 = (mxor(t, TAB[j]) for j in range(4))
        mats += 4
        wide = (u0 << 24) ^ (u1 << 16) ^ (u2 << 8) ^ u3  # 88 bits: t x^64 at offset 24
        t = w ^ (wide >> 24) ^ (c << 40)
        c = wide & 0xFFFFFF  # coefficients of x^-8 .. x^-24 (bit 23 = x^-1 ... bit 0 = x^-24)
    # S = t + c x^-24; CRC register = S x^32 mod P = (t x^32 + c x^8) mod P
    crc = pmod((t << 32) ^ (c << 8))
    return crc ^ 0xFFFFFFFF, mats


def block_crc_from_bz2(raw: bytes) -> int:
    """The first block's stored CRC: byte-aligned after 'BZh9' and the 48-bit block magic."""
    assert raw[4:10] == bytes.fromhex("314159265359")
    return int.from_bytes(raw[10:14], "big")


def main():
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 2000
    rng = random.Random(20261204)
    cases = [b"", b"a", b"abc", b"abcd", b"123456789", bytes(64), b"\xff" * 33]
    cases += [bytes(rng.randrange(256) for _ in range(rng.randrange(0, 300))) for _ in range(n)]
    assert crc_ref(b"123456789") == 0xFC891918  # the catalogued CRC-32/BZIP2 check value
    for d in cases:
        got = crc_mxor(d)
        got = got[0] if isinstance(got, tuple) else got
        assert got == crc_ref(d), (d, hex(got), hex(crc_ref(d)))
    # independent check against libbzip2's own stored block CRCs
    for size in (1, 7, 8, 9, 1000, 65537):
        d = os.urandom(size) if size % 2 else bytes(rng.randrange(97, 123) for _ in range(size))
        got = crc_mxor(d)
        got = got[0] if isinstance(got, tuple) else got
        assert got == block_crc_from_bz2(bz2.compress(d, 9)), size
    print(f"PASS: {len(cases)} random/edge cases == bitwise CRC-32/BZIP2; 6/6 == libbzip2 block CRCs")
    print("matrices (rows = image of bit i, i=0..7):")
    for j, m in enumerate(MATS):
        print(f"  A{j}: " + " ".join(f"{r:02x}" for r in m))
    d = bytes(rng.randrange(256) for _ in range(8 * 1000 + 4))
    print(f"8x8 GF(2) matrix products (MXORs) per 8 bytes: {crc_mxor(d)[1] / 1000:.2f} (Knuth's CRC-16: 2)")


if __name__ == "__main__":
    main()
