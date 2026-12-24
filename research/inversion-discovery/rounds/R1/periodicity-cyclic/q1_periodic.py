"""R1 periodicity-cyclic, question 1: exact periodic-block construction, exhaustive check.

Build-free. Pure Python (+ the stdlib bz2 module, i.e. real libbzip2, for the tie-order/end-to-end check).

Reference semantics (bzip2's decoder and mibz2's `walk`): out[t] = F[x_t], x_0 = p, x_{t+1} = psi[x_t],
t < n, psi = stable standard permutation of L (F row j -> L row of the same occurrence).

Construction checked here (what any new mechanism must wrap itself in):
  1. g = gcd of MAXIMAL L-run widths (Open's 255-cut records merged), early exit at g == 1.
  2. if g > 1: reduce L'' = L with every maximal run width divided by g, p'' = p // g, n'' = n // g.
  3. decode one period: walk L'' from p'' until the walk returns to p'' (cycle length c <= n'').
  4. output = W^inf cut at n (W = the c bytes); for a valid block c == n'' and output = W^g.
Claims checked exhaustively:
  A stretch law      psi_{stretch_k(L)}(i) = k*psi_L(i//k) + i%k
  B primitive cycles every cycle word of psi_L is primitive, for EVERY string L
  C valid blocks     T = u^k (u primitive): gcd(max run widths of BWT(T)) == k == #cycles(psi);
                     each row of rotation 0's tie group decodes to T
  D construction     construct(L, p) == walk(L, p) for EVERY L (malformed included) and every p
  E necessity        malformed L with g == 1 but several cycles exist; and c not dividing n exists
  F real libbzip2    bz2.compress(X): origPtr parsed from the block header lies in rotation 0's tie
                     group (offset recorded = bzip2's tie order); construct + RLE1 + CRC == X / stored CRC
"""
from __future__ import annotations

import bz2
import itertools
import math
import sys
from collections import Counter


# ---------------------------------------------------------------- reference (bzip2 decoder semantics)
def psi_of(L):
    return sorted(range(len(L)), key=lambda i: (L[i], i))  # stable: F row j -> L row


def walk(L, p):
    n = len(L)
    if not 0 <= p < n:
        raise ValueError("bad origPtr")
    psi = psi_of(L)
    F = sorted(L)
    out, x = [], p
    for _ in range(n):
        out.append(F[x])
        x = psi[x]
    return out


# ---------------------------------------------------------------- the construction
def max_runs(L):
    """maximal runs (byte, width); Open's records are cut at 255 and must be merged first"""
    runs = []
    for c in L:
        if runs and runs[-1][0] == c:
            runs[-1][1] += 1
        else:
            runs.append([c, 1])
    return runs


def records_255(L):
    """Open-style records: maximal runs cut at width 255 (to exercise the merge)"""
    out = []
    for c, w in max_runs(L):
        while w > 255:
            out.append((c, 255))
            w -= 255
        out.append((c, w))
    return out


def gcd_widths(records):
    """gcd of MAXIMAL run widths from cut records, early exit at 1. Returns (g, records_read)."""
    g, cur_c, cur_w, read = 0, None, 0, 0
    for c, w in records:
        read += 1
        if c == cur_c:
            cur_w += w
            continue
        if cur_c is not None:
            g = math.gcd(g, cur_w)
            if g == 1:
                return 1, read
        cur_c, cur_w = c, w
    g = math.gcd(g, cur_w)
    return g, read


def construct(records, p, n):
    if not 0 <= p < n:
        raise ValueError("bad origPtr")
    g, _ = gcd_widths(records)
    # reduced column (only built when g > 1); widths are maximal so all divisible by g
    if g > 1:
        L2 = []
        for c, w in max_runs([c for c, w in records for _ in range(w)]):
            L2 += [c] * (w // g)
        p2, n2 = p // g, n // g
    else:
        L2 = [c for c, w in records for _ in range(w)]
        p2, n2 = p, n
    psi2 = psi_of(L2)
    F2 = sorted(L2)
    W, x = [], p2
    for _ in range(n2):  # decode one period: stop when the primary's cycle closes
        W.append(F2[x])
        x = psi2[x]
        if x == p2:
            break
    reps = -(-n // len(W))
    return (W * reps)[:n], g, len(W)


# ---------------------------------------------------------------- helpers
def cycles(perm):
    seen = [False] * len(perm)
    out = []
    for s in range(len(perm)):
        if seen[s]:
            continue
        cyc, x = [], s
        while not seen[x]:
            seen[x] = True
            cyc.append(x)
            x = perm[x]
        out.append(cyc)
    return out


def primitive(w):
    m = len(w)
    return all(w != w[d:] + w[:d] for d in range(1, m) if m % d == 0)


def root(T):
    n = len(T)
    for d in range(1, n + 1):
        if n % d == 0 and T[:d] * (n // d) == T:
            return d
    return n


def bwt_rot(T):
    """cyclic BWT: sorted rotations (ties broken by index; any tie order gives the same L)"""
    n = len(T)
    rot = sorted(range(n), key=lambda i: (T[i:] + T[:i], i))
    L = [T[(i - 1) % n] for i in rot]
    return L, rot


def stretch(L, k):
    return [c for c in L for _ in range(k)]


# ---------------------------------------------------------------- RLE1 + bzip2 CRC (MSB-first)
def rle1_encode(X):
    out, i = bytearray(), 0
    while i < len(X):
        j = i
        while j < len(X) and X[j] == X[i] and j - i < 255:
            j += 1
        w = j - i
        if w >= 4:
            out += bytes([X[i]]) * 4 + bytes([w - 4])
        else:
            out += X[i:j]
        i = j
    return bytes(out)


def rle1_decode(T):
    out, run, last, i = bytearray(), 0, None, 0
    while i < len(T):
        c = T[i]
        out.append(c)
        run = run + 1 if c == last else 1
        last = c
        i += 1
        if run == 4:
            if i >= len(T):
                break  # bzip2 accepts a trailing 4-run (count byte would be next block-less)
            out += bytes([c]) * T[i]
            i += 1
            run, last = 0, None
    return bytes(out)


CRC_TABLE = []
for b in range(256):
    c = b << 24
    for _ in range(8):
        c = ((c << 1) ^ 0x04C11DB7) & 0xFFFFFFFF if c & 0x80000000 else (c << 1) & 0xFFFFFFFF
    CRC_TABLE.append(c)


def crc_bz(X):
    c = 0xFFFFFFFF
    for b in X:
        c = ((c << 8) & 0xFFFFFFFF) ^ CRC_TABLE[((c >> 24) ^ b) & 0xFF]
    return c ^ 0xFFFFFFFF


def parse_first_block(stream: bytes):
    """block header of the first block: (stored CRC, randomised, origPtr)"""
    assert stream[:3] == b"BZh"
    assert stream[4:10] == bytes.fromhex("314159265359")
    crc = int.from_bytes(stream[10:14], "big")
    bits = int.from_bytes(stream[14:18], "big")  # 32 bits: 1 randomised + 24 origPtr + 7 more
    rnd = bits >> 31
    orig = (bits >> 7) & 0xFFFFFF
    return crc, rnd, orig


# ---------------------------------------------------------------- checks
def check_alphabet(sigma, nmax):
    stats = Counter()
    alpha = list(range(sigma))
    for n in range(1, nmax + 1):
        for Lt in itertools.product(alpha, repeat=n):
            L = list(Lt)
            psi = psi_of(L)
            F = sorted(L)
            cyc = cycles(psi)
            # B: every cycle word primitive
            for cy in cyc:
                w = [F[x] for x in cy]
                assert primitive(w), (L, cy)
            g, _ = gcd_widths(records_255(L))
            stats["L"] += 1
            if len(cyc) > 1:
                stats["multi_cycle"] += 1
                if g == 1:
                    stats["multi_cycle_g1"] += 1  # E: gcd alone cannot certify a single cycle
            # D: construction == reference walk for every primary
            for p in range(n):
                ref = walk(L, p)
                out, gg, c = construct(records_255(L), p, n)
                assert out == ref, (L, p, out, ref)
                stats["Lp"] += 1
                if (n // gg) % c != 0:
                    stats["c_not_dividing_n"] += 1  # E: output is W^inf cut, not a power
                else:
                    # does c | n'' always hold when the n-step walk reaches its closure ?
                    pass
            # A: stretch law for k = 2, 3 (small n only)
            if n <= 5:
                for k in (2, 3):
                    Lk = stretch(L, k)
                    pk = psi_of(Lk)
                    assert all(pk[i] == k * psi[i // k] + i % k for i in range(len(Lk)))
                    stats["stretch_checked"] += 1
    return stats


def check_valid(sigma, nmax):
    stats = Counter()
    alpha = list(range(sigma))
    for n in range(1, nmax + 1):
        for Tt in itertools.product(alpha, repeat=n):
            T = list(Tt)
            q = root(T)
            k = n // q
            L, rot = bwt_rot(T)
            psi = psi_of(L)
            ncyc = len(cycles(psi))
            g, _ = gcd_widths(records_255(L))
            assert g == k == ncyc, (T, g, k, ncyc)
            # L is the stretch of BWT(u)
            Lu, rotu = bwt_rot(T[:q])
            assert L == stretch(Lu, k)
            # tie group of rotation 0: rows whose rotation equals T
            grp = [r for r in range(n) if T[rot[r]:] + T[:rot[r]] == T]
            assert len(grp) == k and grp == list(range(grp[0], grp[0] + k))
            assert grp[0] == k * rotu.index(0)
            for p in grp:  # any tie order: every row of the group decodes to T
                assert walk(L, p) == T
                out, gg, c = construct(records_255(L), p, n)
                assert out == T and gg == k and c == q
            stats["T"] += 1
            stats["periodic"] += k > 1
    return stats


def check_libbzip2():
    rows = []
    cases = [
        (b"ab", 120), (b"ab", 64), (b"abc", 5), (b"abac", 1000), (b"aab", 7), (b"ba", 3),
        (b"abcdefghij", 500), (b"abc", 5000), (b"abcab", 3001), (b"xyz" * 7 + b"x", 600),
        (b"a", 1), (b"a", 3), (b"a", 4), (b"a", 5), (b"a", 1000), (b"aaaab", 50), (b"aaaaab", 2000),
        (b"hello world ", 4000), (b"q", 255 * 2000), (b"q", 1000),
    ]
    for u, k in cases:
        X = u * k
        s = bz2.compress(X, 9)
        crc, rnd, orig = parse_first_block(s)
        T = list(rle1_encode(X))
        n = len(T)
        if root(T) < n and n > 1500:
            # keep the pure-python rotation sort small: L by the stretch law (law A/C are checked
            # exhaustively elsewhere); the decisive checks here are origPtr, output, RLE1 and CRC
            q = root(T)
            assert n % q == 0
            kk = n // q
            Lu, rotu = bwt_rot(T[:q])
            L = stretch(Lu, kk)
            grp0 = kk * rotu.index(0)
        else:
            assert n <= 1500
            L, rot = bwt_rot(T)
            q = root(T)
            kk = n // q
            Lu, rotu = bwt_rot(T[:q])
            assert L == stretch(Lu, kk)
            grp0 = kk * rotu.index(0)
        assert grp0 <= orig < grp0 + kk, (u, k, orig, grp0, kk)
        out, g, c = construct(records_255(L), orig, n)
        assert out == T and g == kk and c == q
        Xd = rle1_decode(bytes(out))
        assert Xd == X
        assert crc_bz(Xd) == crc, (hex(crc_bz(Xd)), hex(crc))
        rows.append((u.decode()[:12], k, len(X), n, q, kk, orig, orig - grp0, rnd))
    return rows


def shipped_vectors():
    # src/read.rs miri_sequential_default_cells_route: libbzip2 blocks of (ab)^120 and (ab)^64
    v1 = bytes([66, 90, 104, 57, 49, 65, 89, 38, 83, 89, 253, 139, 191, 147, 0, 0, 59, 129])
    v2 = bytes([66, 90, 104, 57, 49, 65, 89, 38, 83, 89, 35, 29, 169, 162, 0, 0, 31, 129])
    return [parse_first_block(v) for v in (v1, v2)]


if __name__ == "__main__":
    print("shipped libbzip2 vectors (crc, randomised, origPtr):", shipped_vectors())
    for sigma, nmax in ((2, 12), (3, 8), (4, 6)):
        print(f"all L over {sigma} symbols, n<= {nmax}:", dict(check_alphabet(sigma, nmax)))
        sys.stdout.flush()
    for sigma, nmax in ((2, 14), (3, 9), (4, 7)):
        print(f"all T over {sigma} symbols, n<= {nmax}:", dict(check_valid(sigma, nmax)))
        sys.stdout.flush()
    print("libbzip2 (u, k, |X|, n, q, k', origPtr, offset in tie group, randomised):")
    for r in check_libbzip2():
        print("  ", r)
    print("ALL CHECKS PASSED")
