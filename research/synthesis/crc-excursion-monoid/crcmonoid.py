#!/usr/bin/env python3
"""A CRC-carrying normal form for RLE1 pieces entered in an unknown state.

Reference, standard library only. It extends the two-counter normal form of
research/synthesis/cut-cocycle-decoder (imported unmodified as `cg`) with the bzip2 CRC of
everything a piece emits, for every entering state, composing in constant work.

CRC algebra (non-reflected CRC-32, P = x^32 + 0x04C11DB7). The register after bytes s from
register R is R x^(8|s|) + C0(s) mod P, where C0 is the zero-seeded remainder. Two facts carry
the whole construction:

* a run of byte b has C0(b^n) = b K (x^(8n) + 1), with K = x^32 / (x^8 + 1) mod P
  (x + 1 does not divide P, so x^8 + 1 = (x + 1)^8 is invertible): the CRC of a run is a
  function of its shift x^(8n), which a length-carrying summary must hold anyway;
* hence for any word Z, C0(b^k Z) + b K x^(8 (k + |Z|)) = C0(Z) + b K x^(8 |Z|) does not
  depend on k. That normalised remainder is what a track stores: the head run's length, which
  differs between the five entering cases, drops out of it.

Normal forms (shifts are cached functions of the integer lengths, so that composition needs
no exponentiation):

    ('run', b, m, s)                               word = b^m;  s = x^(8 n), n = m + (b-1)(m // 5)
    ('brk', b, m5, A, B, N, D, sA, sB, CA, CB)     word = b^m d v, d != b

The 'brk' integers and states are #2774's; sA = x^(8 N), sB = x^(8 (N + D)), and CA, CB are
the normalised remainders of tracks A and B: case i emits C0 = b K x^(8 L_i) + C_track(i).
A pending entering state (c, 4) writes its first b bytes as c instead of b, which adds
(c xor b) K (1 + x^(-8 b)) x^(8 L_4).
"""
from __future__ import annotations

import sys
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "cut-cocycle-decoder"))
import cutglue as cg  # noqa: E402

IDLE = cg.IDLE
MASK = cg.MASK
POLY = cg.POLY
FULL = (1 << 32) | POLY


# ---------------------------------------------------------------- GF(2)[x] / P

def _red(a):
    """Reduce a polynomial of any degree modulo P."""
    while a.bit_length() > 32:
        a ^= FULL << (a.bit_length() - 33)
    return a


def clmul(a, b):
    r = 0
    while b:
        low = b & -b
        r ^= a << (low.bit_length() - 1)
        b ^= low
    return r


def mul(a, b):
    """a * b mod P."""
    return _red(clmul(a, b))


def _pdivmod(a, b):
    q = 0
    db = b.bit_length()
    while a.bit_length() >= db:
        s = a.bit_length() - db
        q ^= 1 << s
        a ^= b << s
    return q, a


def inverse(a):
    """a^-1 mod P by the extended Euclidean algorithm (a coprime to P)."""
    r0, r1, s0, s1 = FULL, a, 0, 1
    while r1:
        q, r = _pdivmod(r0, r1)
        r0, r1 = r1, r
        s0, s1 = s1, s0 ^ clmul(q, s1)
    assert r0 == 1, "not invertible"
    return _red(s0)


X8 = 1 << 8
X8INV = inverse(X8)
K = mul(_red(1 << 32), inverse(X8 ^ 1))


def xpow8(n):
    """x^(8 n) mod P for any integer n (x is invertible: P(0) = 1)."""
    base, e, r = (X8, n, 1) if n >= 0 else (X8INV, -n, 1)
    while e:
        if e & 1:
            r = mul(r, base)
        base = mul(base, base)
        e >>= 1
    return r


T = tuple(xpow8(b - 1) for b in range(256))           # head-run carry, x^(8 (b - 1))
BK = tuple(mul(b, K) for b in range(256))              # b K
U = tuple(mul(K, 1 ^ xpow8(-b)) for b in range(256))   # K (1 + x^(-8 b))


# ---------------------------------------------------------------- byte CRC (independent)

_REV8 = bytes(int(f"{x:08b}"[::-1], 2) for x in range(256))


def _rev32(v):
    return int(f"{v:032b}"[::-1], 2)


def c0_fast(data):
    """Zero-seeded non-reflected remainder via zlib's reflected CRC-32 (same polynomial)."""
    r = zlib.crc32(bytes(data).translate(_REV8), MASK) ^ MASK
    return _rev32(r)


def c0_table(data):
    return cg.crc_update(0, data)


# ---------------------------------------------------------------- normal form

def run_form(b, m):
    return ("run", b, m, xpow8(m + (b - 1) * (m // 5)))


def emit(s, word):
    out = []
    s = cg.run_bytes(s, word, out)
    return s, out


def nf_direct(word):
    """CRC-carrying normal form from the word: head run, break, two tracks run on bytes."""
    b, n = word[0], len(word)
    m = 1
    while m < n and word[m] == b:
        m += 1
    if m == n:
        return run_form(b, m)
    d, v = word[m], word[m + 1:]
    A, outA = emit((d, 1), v)
    B, outB = emit(IDLE, v)
    trackA = [d] + outA          # what the cases other than i* emit after the head run
    trackB = [b] * d + outB      # what i* emits after the head run: the count d expands b
    N = m + (b - 1) * (m // 5) + len(trackA)
    D = len(trackB) - len(trackA)
    CA = mul(BK[b], xpow8(len(trackA))) ^ c0_fast(trackA)
    CB = mul(BK[b], xpow8(len(trackB))) ^ c0_fast(trackB)
    return ("brk", b, m % 5, A, B, N, D, xpow8(N), xpow8(N + D), CA, CB)


def evaluate(nf, s):
    """(exit state, emitted length, shift x^(8 L), zero-seeded remainder) from state s."""
    b = nf[1]
    i = cg.classify(s, b)
    if nf[0] == "run":
        _, _, m, sh = nf
        bump = (m % 5) + i >= 5
        L = m + (b - 1) * (m // 5 + bump)
        if bump:
            sh = mul(sh, T[b])
        exit_state = cg.phase_state(b, (i + m) % 5)
        crc = mul(BK[b], sh) ^ BK[b]
    else:
        _, _, m5, A, B, N, D, sA, sB, CA, CB = nf
        bump = m5 + i >= 5
        if i == (4 - m5) % 5:
            exit_state, L, sh, C = B, N + D, sB, CB
        else:
            exit_state, L, sh, C = A, N, sA, CA
        if bump:
            L += b - 1
            sh = mul(sh, T[b])
        crc = mul(BK[b], sh) ^ C
    if i == 4 and s[0] != b:
        crc ^= mul(mul(s[0] ^ b, U[b]), sh)
    return exit_state, L, sh, crc


def compose(x, y):
    """Normal form of the concatenation from the two forms alone: constant work."""
    if x[0] == "run":
        _, b, m, s = x
        if y[1] == b:
            carry = (m % 5) + (y[2] % 5) >= 5
            ts = mul(s, T[b]) if carry else s
            if y[0] == "run":
                return ("run", b, m + y[2], mul(ts, y[3]))
            _, _, m5y, A, B, N, D, sA, sB, CA, CB = y
            return ("brk", b, (m + m5y) % 5, A, B,
                    N + m + (b - 1) * (m // 5 + carry), D, mul(sA, ts), mul(sB, ts), CA, CB)
        tA, lA, shA, cA = evaluate(y, IDLE)        # case 0 of y
        tB, lB, shB, cB = evaluate(y, (b, 4))      # case 4 of y, pending byte b
        n = m + (b - 1) * (m // 5)
        return ("brk", b, m % 5, tA, tB, n + lA, lB - lA, mul(s, shA), mul(s, shB),
                mul(BK[b], shA) ^ cA, mul(BK[b], shB) ^ cB)
    _, b, m5, A, B, N, D, sA, sB, CA, CB = x
    tA, lA, shA, cA = evaluate(y, A)
    tB, lB, shB, cB = evaluate(y, B)
    return ("brk", b, m5, tA, tB, N + lA, D + lB - lA, mul(sA, shA), mul(sB, shB),
            mul(CA, shA) ^ cA, mul(CB, shB) ^ cB)


def fold(forms):
    acc = forms[0]
    for f in forms[1:]:
        acc = compose(acc, f)
    return acc


def tree(forms):
    if len(forms) == 1:
        return forms[0]
    h = len(forms) // 2
    return compose(tree(forms[:h]), tree(forms[h:]))


def block_check(form):
    """From one summary of a whole block: (verdict, output length, bzip2 CRC or partial register).

    No byte is written. On RunUnfinished the decoder's partial output drops the last four
    bytes c c c c; their contribution is removed from the remainder and the register.
    """
    exit_state, L, sh, crc = evaluate(form, IDLE)
    reg = mul(MASK, sh) ^ crc
    if exit_state is not IDLE and exit_state[1] == 4:
        c = exit_state[0]
        reg = mul(reg ^ c0_table([c] * 4), xpow8(-4))
        return "RunUnfinished", L - 4, reg
    return None, L, reg ^ MASK
