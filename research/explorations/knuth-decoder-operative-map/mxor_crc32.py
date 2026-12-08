"""Knuth pf1a eq. (182)-(183) (CRC-16 by two MXORs an octabyte) generalised to CRC-32/BZIP2.

Exact check, no timing. For a byte a, a(x) x^88 mod P = sum_j beta_j(a) x^(8j), j = 0..3, so
a(x) x^64 == sum_j beta_j(a) x^(8j - 24) (mod P; x is invertible mod P since P(0) = 1).
With U_j = t MXOR M_j (M_j applied to every byte of the octabyte t), the octabyte step is
  W = U_3 ^ (U_2 >> 8) ^ (U_1 >> 16) ^ (U_0 >> 24)   (as an 88-bit value, low 24 bits = carry)
  t' = D' ^ W_hi ^ (c << 40),  c' = W_lo
and the CRC is ~((t x^32 + c x^8) mod P) after the last octabyte.
"""
import os, random, sys

POLY = 0x04C11DB7
P = (1 << 32) | POLY

def pmod(a, m=P):
    dm = m.bit_length() - 1
    while a.bit_length() - 1 >= dm:
        a ^= m << (a.bit_length() - 1 - dm)
    return a

def crc_ref(data):
    s = 0xFFFFFFFF
    for b in data:
        s ^= b << 24
        for _ in range(8):
            s = ((s << 1) ^ POLY) & 0xFFFFFFFF if s & 0x80000000 else (s << 1) & 0xFFFFFFFF
    return s ^ 0xFFFFFFFF

# beta_j as 8x8 GF(2) matrices: column i of M_j = byte j of (x^i x^88 mod P)
COLS = [pmod(1 << (i + 88)) for i in range(8)]
def beta(j, a):
    r = 0
    for i in range(8):
        if a >> i & 1:
            r ^= COLS[i]
    return (r >> (8 * j)) & 0xFF

def mxor(t, j):
    """M_j applied to every byte of the octabyte t (what one MXOR / one GFNI affine lane does)"""
    return sum(beta(j, (t >> (8 * k)) & 0xFF) << (8 * k) for k in range(8))

def crc_mxor(data):
    assert len(data) % 8 == 0 and data
    words = [int.from_bytes(data[i:i + 8], 'big') for i in range(0, len(data), 8)]
    t, c = words[0] ^ (0xFFFFFFFF << 32), 0
    for d in words[1:]:
        w = (mxor(t, 3) << 24) ^ (mxor(t, 2) << 16) ^ (mxor(t, 1) << 8) ^ mxor(t, 0)
        t, c = d ^ (w >> 24) ^ (c << 40), w & 0xFFFFFF
    return pmod((t << 32) ^ (c << 8)) ^ 0xFFFFFFFF

if __name__ == '__main__':
    rng = random.Random(20261204)
    n = 0
    for L in [8, 16, 24, 64, 128, 8 * 37, 4096]:
        for _ in range(40 if L < 4096 else 5):
            d = bytes(rng.randrange(256) for _ in range(L))
            assert crc_mxor(d) == crc_ref(d), L
            n += 1
    for d in [bytes(64), b'\xff' * 64, b'abcdefgh' * 9]:
        assert crc_mxor(d) == crc_ref(d); n += 1
    print(f"{n}/{n} exact; matrices M_j (columns, bytes of x^(i+88) mod P):",
          [hex(x) for x in COLS])
