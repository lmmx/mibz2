"""Ordinary bzip2 witnesses with only one live bit per visible output byte.
Requires lastbit.py and ports.py from the previous checkpoint.
"""

from functools import lru_cache
from hashlib import sha256
import bz2
import sys
from pathlib import Path
import numpy as np
from lastbit import emit_mtf, bwt, crc
from ports import Basis, power, first, reverse

H, h, S = 10, 5, 72
M, L = 1 << H, H + 1
N = S * M * L
P = N - S * M
U = np.uint32
V = np.uint8
AX = np.arange(M, dtype=U)
TAG = 2 * (np.arange(H) % 2)
SLOT = S - 3  # reflected inverse
assert SLOT == 69


@lru_cache(None)
def coeff(t, j):
    return power(8 * (L * t + j))


def constants():
    # 32 pairs of shears. Each active coordinate pays only with its
    # own inactive targets. No byte combines two programmable bits.
    s = np.zeros((S, M), U)
    for j in range(h):
        v = 0
        for t in range(2, SLOT - 2):
            v ^= coeff(t, j)
        v ^= (
            coeff(SLOT - 2, j) ^ coeff(SLOT - 2, H - 1 - j) ^ coeff(SLOT - 1, H - 1 - j)
        )
        slots = list(range(3, SLOT - 2, 2))
        assert len(slots) == 32
        b = Basis([coeff(t, h + j) for t in slots])
        assert len(b.p) == 32
        z = b.solve(v)
        for k, t in enumerate(slots):
            if z >> k & 1:
                s[t] ^= (AX >> j & 1) << (h + j)
                v ^= coeff(t, h + j)
        assert v == 0
    y = [AX] + [AX ^ s[t] for t in range(3, SLOT - 2)] + [first(AX, H), reverse(H)]
    patch = np.empty((M, len(y), L), V)
    patch[:, :, :H] = (np.stack(y, axis=1)[:, :, None] >> np.arange(H) & 1) + TAG
    patch[:, :, H] = 4 + np.arange(3, SLOT + 1)
    a = {crc(w.tobytes()[::-1]) for w in patch[: 1 << h]}
    assert len(a) == 1
    # The same holds independently of the frozen high half.
    for i in range(0, M, 1 << h):
        q = patch[i : i + (1 << h)]
        assert len({crc(w.tobytes()[::-1]) for w in q}) == 1
        # Each byte's truth table on active coordinates equals a
        # constant, a positive projection or its complement.
        bits = (np.arange(1 << h)[:, None] >> np.arange(h)) & 1
        allowed = {bytes(c.astype(V)) for c in bits.T}
        allowed.add(bytes(1 << h))
        x = q.reshape((1 << h, -1)).copy()
        x ^= x[:1].copy()
        assert all(c.tobytes() in allowed for c in x.T)
    print(
        "verified all",
        M,
        "variable patches for projection and constant CRC in each fibre",
    )
    table = np.zeros((S, H, M // 2), V)
    even = AX[::2]
    for d in range(H):
        j = H - 1 - d
        if j != d:
            control = even >> ((j - d) % H) & 1
            table[[0, SLOT - 2], d] = control
            if d < j:
                table[[1, SLOT - 1], d] = control
        table[SLOT + 1, d] = (even >> (H - d)) == 0
        v = ((even << d) | (even >> (H - d))) & (M - 1)
        for t in range(3, SLOT - 2, 2):
            table[[t, t + 1], d] = s[t][v] >> d & 1
    return table, s


def spelling(table):
    u = AX.copy()
    p = np.empty((M, S, L), V)
    for t in range(S):
        for d in range(H):
            v = (u & 1) ^ table[t, d, u >> 1]
            p[:, t, d] = v + TAG[d]
            u = (u >> 1) | (v << (H - 1))
        p[:, t, H] = 4 + (t + 1) % S
        if t == SLOT:
            assert np.array_equal(u, AX)
    assert np.array_equal(u, (AX + 1) % M)
    return p.tobytes()[::-1]


def keys():
    v = []
    for d in range(L):
        for i in range(1 << d):
            key = tuple(2 * (j & 1) + (i >> j & 1) for j in range(d - 1, -1, -1)) + (4,)
            v.append((key, d, i))
    return sorted(v)


def column(table):
    a = np.empty((S, L, M), V)
    a[:, :H, ::2] = table + TAG[None, :, None]
    a[:, :H, 1::2] = (1 ^ table) + TAG[None, :, None]
    a[:, H, :] = (4 + (np.arange(S) + 1) % S)[:, None]
    return b"".join(
        a[:, d, i * (M >> d) : (i + 1) * (M >> d)].tobytes() for _, d, i in keys()
    )


def file(last, checksum):
    tokens = emit_mtf(last)
    assert len(tokens) == N
    groups = (N + 50) // 50
    # 76 distinct letters, positive token numbers 2..76, EOB 77.
    tree = "00110" + "0" * 50 + "10" + "0" * 28
    prefix = (
        f"{0x425A6839:032b}{0x314159265359:048b}{checksum:032b}0{P:024b}"
        + "1" * 5
        + "0" * 11
        + "1" * 76
        + "0" * 4
        + f"010{groups:015b}"
        + "0" * groups
        + tree * 2
    )
    book = [format(i, "06b") if i < 50 else format(50 + i, "07b") for i in range(78)]
    bits = (
        prefix
        + "".join(map(book.__getitem__, tokens))
        + book[77]
        + f"{0x177245385090:048b}{checksum:032b}"
    )
    return int(bits + "0" * (-len(bits) % 8), 2).to_bytes(
        (len(bits) + 7) // 8, "big"
    ), len(prefix)


def programme(c):
    # Independent tables on mixed coordinates (emitted prefix below d,
    # unchanged suffix above d). Rotated access in the actual spelling.
    pi = np.zeros((H, M // 2), V)
    even = AX[::2]
    for d in range(h):
        a = ((even << d) | (even >> (H - d))) & (M - 1)
        index = ((a >> (d + 1)) << d) | (a & ((1 << d) - 1))
        pi[d] = c[d, index]
    return pi


def read(raw):
    # Find actual compressed bit positions of active switches, independent
    # of unknown assignments. See §232. Group switches have identical books.
    p = 32 + 48 + 32 + 1 + 24 + 16 + 80 + 3 + 15 + (N + 50) // 50 + 2 * (5 + 78 + 2)
    stack = list(range(2 + S))
    prev = [0, 0]
    pi = np.empty((H, M // 2), V)

    def move(k):
        m = sum(1 + (v < 2) for v in stack[: stack.index(k)])
        stack.remove(k)
        stack.insert(0, k)
        return m

    def control(d, j, second):
        q = H - 1 - d
        if d == q or (second and d >= q):
            return 0
        return 2 * j >> ((q - d) % H) & 1

    for _, d, i in keys():
        if d == H:
            for j in range(S):
                m = move(2 + (j + 1) % S)
                p += 6 + (m + 1 >= 50)
            continue
        m = move(d & 1)
        v = M >> (d + 1)
        base = i * v
        r = m + (prev[d & 1] ^ control(d, base, False))
        prev[d & 1] = 1
        extra = (r + 1 >= 50) + (m + 2 >= 50)
        pos = p + 24 * v + extra + 4
        c = control(d, base + v - 1, True)
        for j in range(v):
            c ^= 1 ^ (raw[pos // 8] >> (7 - pos % 8) & 1)
            pi[d, base + j] = c
            pos += 12
        p += 12 * v * S + extra
    assert 0 <= len(raw) * 8 - (p + 7 + 48 + 32) < 8
    return pi


def decode_window(raw, k):
    pi = read(raw)
    tables = []
    for d in range(h):
        s = max(0, d - k + 1)
        z = AX.copy()
        # simulate only [s,d] from every possible mixed entrance
        for t in range(s, d + 1):
            a = ((z >> t) | (z << (H - t))) & (M - 1)
            z ^= pi[t, a >> 1].astype(U) << t
        tables.append((z >> d) & 1)
    a = reverse(H)
    z = a.copy()
    for d, w in enumerate(tables):
        mask = (1 << max(0, d + 1 - k)) - 1
        x = (a & ~U(mask)) | (z & U(mask))
        z = (z & ~U(1 << d)) | (w[x] << d)
    return z


def direct(raw, k, s):
    """Full promise-specific reader. X, Y and coordinate expressions only."""
    z = decode_window(raw, k)
    inc = (AX + 1) % M
    expressions = [first(AX, H), reverse(H), z]
    expressions.extend(z ^ s[t, z] for t in range(3, SLOT - 2))
    expressions.extend([first(z, H), reverse(H)[z], AX, inc, inc])
    p = np.empty((M, S, L), V)
    p[:, :, :H] = (np.stack(expressions, axis=1)[:, :, None] >> np.arange(H) & 1) + TAG
    p[:, :, H] = 4 + (np.arange(S) + 1) % S
    out = p.tobytes()[::-1]
    assert crc(out) == int.from_bytes(raw[10:14], "big")
    return out


def main():
    fixed, s = constants()
    check = crc(spelling(fixed))
    print("N", N, "primary", P, "constant crc", hex(check), "live switches", h * M // 2)

    def trial(tag, c, sort=False):
        table = fixed.copy()
        pi = programme(c)
        table[2] = pi
        table[SLOT] = pi[::-1][:, reverse(H - 1)]
        last = column(table)
        raw, off = file(last, check)
        dec = bz2.decompress(raw)
        assert spelling(table) == dec and crc(dec) == check
        if sort:
            assert bwt(dec) == (last, P)
        assert np.array_equal(read(raw), pi)
        truth = np.frombuffer(dec[::-1], V).reshape(M, S, L)[:, 2, :H] & 1
        z = truth.astype(U) @ (1 << np.arange(H, dtype=U))
        for k in range(1, h + 1):
            assert np.array_equal(decode_window(raw, k), z)
            assert direct(raw, k, s) == dec
        if len(sys.argv) > 1:
            (Path(sys.argv[1]) / (tag + ".bz2")).write_bytes(raw)
        print(
            tag,
            "bits to codes",
            off,
            "bytes",
            len(raw),
            "sort",
            sort,
            "sha256",
            sha256(raw).hexdigest(),
        )
        return int.from_bytes(raw, "big"), dec

    c = np.zeros((h, M // 2), V)
    base, _ = trial("zero", c)
    c[-1] = [int(i % 16).bit_count() & 1 for i in range(M // 2)]
    x, a = trial("parity", c, True)
    c[-1] ^= 1
    y, b = trial("complement", c)
    assert x != y and a != b
    print(
        "answer delta bytes",
        sum(p != q for p, q in zip(a, b)),
        "stream delta bits",
        (x ^ y).bit_count(),
    )
    rng = np.random.default_rng(10571)
    mix = base
    seen = 0
    c = rng.integers(0, 2, (h, M // 2), V)
    for d in range(h):
        e = np.zeros_like(c)
        e[d] = c[d]
        code, _ = trial("layer" + str(d), e)
        change = code ^ base
        assert seen & change == 0
        seen |= change
        mix ^= change
    assert trial("all", c, True)[0] == mix
    print("disjoint layer change check passed", seen.bit_count())


if __name__ == "__main__":
    main()
