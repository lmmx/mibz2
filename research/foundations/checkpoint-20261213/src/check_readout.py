"""Check §§232–233. Synthetic ordinary bzip2. No reference source needed."""

import bz2
from hashlib import sha256
from functools import lru_cache
import numpy as np
from lastbit import crc, bwt, emit_mtf
from ports import Basis, reverse, first, power

H, S = 11, 34
M = 1 << H
L = H + 1
N = S * L * M
P = N - S * M
G = 0x104C11DB7


def squarefree():
    p = G
    q = sum((p >> i & 1) << (i - 1) for i in range(1, 33, 2))
    while q:
        while p.bit_length() >= q.bit_length():
            p ^= q << (p.bit_length() - q.bit_length())
        p, q = q, p
    assert p == 1


@lru_cache(None)
def coeff(t, k):
    return power(8 * (t * L + k))


def residues(verbal=True):
    # Fix the control functions before seeing the programmed permutation.
    s = [np.zeros(M, np.uint32) for i in range(S)]
    x = np.arange(M, dtype=np.uint32)
    b = H // 2
    for t_list, source, target in [
        (range(3, 15, 2), range(b), range(b, H)),
        (range(15, 29, 2), range(b, H), range(b)),
    ]:
        positions = [(t, k) for t in t_list for k in target]
        B = Basis([coeff(t, k) for t, k in positions])
        if verbal:
            print("source", source, "targets", len(positions), "rank", len(B.p))
        assert len(B.p) == 32
        for j in source:
            D = 0
            for t in range(2, 29):
                D ^= coeff(t, j)
            D ^= coeff(29, H - 1 - j) ^ coeff(30, H - 1 - j)
            if j < b:
                D ^= coeff(29, j)
            v = B.solve(D)
            for i, (t, k) in enumerate(positions):
                if v >> i & 1:
                    s[t] ^= (x >> j & 1) << k
                    D ^= coeff(t, k)
            assert D == 0
    # Check every candidate y on the *actual bytes* of the variable subsequence.
    y = [x] + [x ^ s[t] for t in range(3, 29)] + [first(x, H), reverse(H)]
    patch = np.zeros((M, 29, L), np.uint8)
    patch[:, :, :H] = (np.stack(y, axis=1)[:, :, None] >> np.arange(H) & 1) + 2 * (
        np.arange(H) % 2
    )
    patch[:, :, H] = 4 + np.arange(3, 32)
    R = {crc(w.tobytes()[::-1]) for w in patch}
    assert len(R) == 1
    print("all", M, "candidate results, variable part CRC", hex(R.pop()))
    return s


def keys():
    v = []
    for d in range(L):
        for i in range(1 << d):
            key = tuple(2 * (j & 1) + (i >> j & 1) for j in range(d - 1, -1, -1)) + (4,)
            v.append((key, d, i))
    return sorted(v)


def constants():
    table = np.zeros((S, H, M // 2), dtype=np.uint8)
    s = residues()
    even = np.arange(0, M, 2, dtype=np.uint32)
    for d in range(H):
        j = H - 1 - d
        if j != d:
            c = even >> ((j - d) % H) & 1
            table[[0, 29], d] = c
            if d < j:
                table[[1, 30], d] = c
        table[32, d] = even >> (H - d) == 0
        # Coordinate d is low. Fixed sources for target d have not changed.
        v = ((even << d) | (even >> (H - d))) & (M - 1)
        for t in range(3, 29, 2):
            table[[t, t + 1], d] = s[t][v] >> d & 1
    return table


def spelling(table):
    # An independent explicit simulation of each lane, including the increment.
    x = np.arange(M, dtype=np.uint32)
    u = x.copy()
    p = np.empty((M, S, L), np.uint8)
    for t in range(S):
        for d in range(H):
            c = (u & 1) ^ table[t, d, u >> 1]
            p[:, t, d] = c + 2 * (d & 1)
            u = (u >> 1) | (c << (H - 1))
        p[:, t, H] = 4 + (t + 1) % S
        if t == 31:
            assert np.array_equal(u, x)
    assert np.array_equal(u, (x + 1) % M)
    return p.tobytes()[::-1]


def column(table):
    a = np.empty((S, L, M), np.uint8)
    tag = 2 * (np.arange(H) % 2)
    a[:, :H, ::2] = table + tag[None, :, None]
    a[:, :H, 1::2] = (1 ^ table) + tag[None, :, None]
    a[:, H, :] = (4 + (np.arange(S) + 1) % S)[:, None]
    return b"".join(
        a[:, d, i * (M >> d) : (i + 1) * (M >> d)].tobytes() for _, d, i in keys()
    )


def file(last, checksum):
    tokens = emit_mtf(last)
    assert len(tokens) == N
    groups = (N + 50) // 50
    tree = "00101" + "0" * 24 + "10" + "0" * 16
    prefix = (
        f"{0x425A6839:032b}{0x314159265359:048b}{checksum:032b}0{P:024b}"
        + "111"
        + "0" * 13
        + "1" * 38
        + "0" * 10
        + f"010{groups:015b}"
        + "0" * groups
        + tree * 2
    )
    book = [format(i, "05b") if i < 24 else format(24 + i, "06b") for i in range(40)]
    bits = (
        prefix
        + "".join(map(book.__getitem__, tokens))
        + book[39]
        + f"{0x177245385090:048b}{checksum:032b}"
    )
    return int(bits + "0" * (-len(bits) % 8), 2).to_bytes(
        (len(bits) + 7) // 8, "big"
    ), len(prefix)


def read_direct(raw):
    # Promise only. Reconstruct π controls from the raw bit positions of
    # the first codes, without simulating any of the unknown states of π.
    p = 32 + 48 + 32 + 1 + 24 + 16 + 48 + 3 + 15 + (N + 50) // 50 + 2 * (5 + 40 + 2)
    stack = list(range(2 + S))
    prev = [0, 0]

    def move(k):
        m = sum(1 + (v < 2) for v in stack[: stack.index(k)])
        stack.remove(k)
        stack.insert(0, k)
        return m

    pi = np.empty((H, M // 2), np.uint8)

    def control(d, j, second):
        q = H - 1 - d
        if d == q or (second and d >= q):
            return 0
        return 2 * j >> ((q - d) % H) & 1

    for _, d, i in keys():
        if d == H:
            for j in range(S):
                m = move(2 + (j + 1) % S)
                p += 5 + (m + 1 >= 24)
            continue
        m = move(d & 1)
        v = M >> (d + 1)
        base = i * v
        r = m + (prev[d & 1] ^ control(d, base, False))
        prev[d & 1] = 1
        extra = (r + 1 >= 24) + (m + 2 >= 24)
        pos = p + 20 * v + extra + 3
        c = control(d, base + v - 1, True)
        for j in range(v):
            c ^= 1 ^ (raw[pos // 8] >> (7 - pos % 8) & 1)
            pi[d, base + j] = c
            pos += 10
        p += 10 * v * S + extra
    assert 0 <= len(raw) * 8 - (p + 6 + 48 + 32) < 8
    a = pi[0 : H - 1 : 2, ::2]
    b = pi[1:H:2]
    v = b[:, : M // 4] ^ (a & (b[:, : M // 4] ^ b[:, M // 4 :]))
    return int(v.sum()) % 2, pi


def observe(text):
    a = reverse(H)
    y = np.frombuffer(text[::-1], np.uint8).reshape(M, S, L)
    return sum(int(y[a >> d & 3 == 0, 2, d + 1].sum()) for d in range(0, H - 1, 2)) % 2


def run():
    squarefree()
    table = constants()
    zero = spelling(table)
    check = crc(zero)
    print(
        "n",
        N,
        "primary",
        P,
        "fixed crc",
        hex(check),
        "bits per owner",
        (H // 2) * (M // 4),
    )

    def trial(pi, certify=False):
        table[2] = pi
        table[31] = pi[::-1][:, reverse(H - 1)]
        last = column(table)
        body, off = file(last, check)
        dec = bz2.decompress(body)
        assert dec == spelling(table)
        assert crc(dec) == check
        if certify:
            assert bwt(dec) == (last, P)
        z, c = read_direct(body)
        assert np.array_equal(c, pi)
        assert z == observe(dec)
        print(
            "code start",
            off,
            "bytes",
            len(body),
            "Z",
            z,
            "bwt checked",
            certify,
            "sha256",
            sha256(body).hexdigest(),
        )
        return int.from_bytes(body, "big"), z

    rng = np.random.default_rng(79012)
    n = (H // 2, M // 4)
    x, y = rng.integers(0, 2, (2, *n), np.uint8)
    first_program, second_program = np.zeros((2, H, M // 2), np.uint8)
    first_program[: H - 1 : 2, ::2] = x
    second_program[1::2, M // 4 :] = y
    zero, z0 = trial(first_program * 0)
    a, z1 = trial(first_program)
    b, z2 = trial(second_program)
    c, z3 = trial(first_program ^ second_program, True)
    assert z0 == z1 == z2 == 0 and z3 == int((x * y).sum()) % 2
    assert (a ^ zero) & (b ^ zero) == 0 and a ^ b ^ zero == c
    print("disjoint changed bits", (a ^ zero).bit_count(), (b ^ zero).bit_count())
    one = np.zeros_like(first_program)
    one[0, 0] = one[1, M // 4] = 1
    assert trial(one)[1] == 1
    for j in range(3):
        trial(rng.integers(0, 2, (H, M // 2), np.uint8), j == 0)
    print("passed")


if __name__ == "__main__":
    run()
