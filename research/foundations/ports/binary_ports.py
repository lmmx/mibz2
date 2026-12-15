"""Independent primitive binary tests for the seven-segment construction."""

from hashlib import sha256

import numpy as np

from lastbit import bwt
from ports import T, first, reverse

C = [f"0001{z >> 3 & 1}1{z >> 2 & 1}1{z >> 1 & 1}1{z & 1}1" for z in range(9)]
codes = np.array([list(map(int, x)) for x in C], dtype=np.uint8)
suffixes = sorted({x[j:] for x in C for j in range(1, 12)})


def binary(L):
    full = [np.ones(len(L), dtype=np.uint8)]
    for t in suffixes:
        label = np.array(
            [int(x[-len(t) - 1]) if x.endswith(t) else 2 for x in C], dtype=np.uint8
        )
        row = label[L]
        full.append(row[row != 2])
    out = np.concatenate(full)
    assert len(out) == 12 * len(L)
    return out


def expand(h, tape):
    M = 1 << h
    x = np.arange(M, dtype=T)
    key = np.arange(h - 1, -1, -1)
    J = reverse(h)
    letters = np.zeros((7, h + 1, M), np.uint8)
    y = x
    for d in range(h):
        q = h - 1 - d
        letters[0, d] = (x & 1) ^ tape[d, x >> 1]
        letters[3, d] = (x & 1) ^ tape[q, reverse(h - 1)[x >> 1]]
        bit = (x >> ((q - d) % h)) & 1
        for z in (1, 4):
            letters[z, d] = x & 1 if d == q else (x & 1) ^ bit
            letters[z + 1, d] = (x & 1) ^ bit if d < q else x & 1
        letters[6, d] = (x & 1) ^ ((x >> (h - d)) == 0)
        y = (y >> 1) | (letters[0, d, y].astype(T) << (h - 1))
    sep = 2 + (np.arange(7) + 1) % 7
    letters[:, h, :] = sep[:, None]
    rows = []
    for d in range(h + 1):
        for j in range(1 << d):
            w = M >> d
            k = tuple(map(int, f"{j:0{d}b}")) if d else ()
            rows.append((k + (2,), letters[:, d, j * w : j * w + w].ravel()))
    L = np.concatenate([r for _, r in sorted(rows, key=lambda pair: pair[0])])
    out = [y, first(y, h), J[y], J[x], first(J[x], h), x, (x + 1) % M]
    f = np.zeros((M, 7, h + 1), dtype=np.uint8)
    f[:, :, :h] = np.transpose(out)[:, :, None] >> key[::-1] & 1
    f[:, :, h] = sep
    raw = f.ravel()[::-1]
    mark = L.size - 7 * M
    assert bwt(raw.tobytes()) == (L.tobytes(), mark)
    z = codes[raw].tobytes()
    U = binary(L)
    assert bwt(z) == (U.tobytes(), mark)
    return U


def main():
    rng = np.random.default_rng(6675089)
    digest = sha256()
    count = n = 0
    for h in range(1, 11):
        shape = h, 1 << (h - 1)
        zero = np.zeros(shape, np.uint8)
        basis = expand(h, zero)
        count += 1
        n += len(basis)
        for _ in range(3 if h <= 7 else 1):
            a, b = rng.integers(2, size=(2,) + shape, dtype=np.uint8)
            u, v, z = [expand(h, q) for q in (a, b, a ^ b)]
            assert np.array_equal(u ^ v ^ z, basis)
            for value in (u, v, z):
                count += 1
                n += len(value)
                digest.update(value.tobytes())
    print("binary", count, "positions", n, digest.hexdigest())


if __name__ == "__main__":
    main()
