"""Executable test of the projection, steering, checksum and full answers."""

import argparse
import bz2
import itertools
import subprocess
from hashlib import sha256
from pathlib import Path

import numpy as np

from lastbit import bwt, crc, emit_mtf
from ports import Basis, Family, Layout, S, T, columns, render, reverse


def xor(rows):
    v = bytearray(rows[0])
    a = np.frombuffer(v, dtype=np.uint8)
    for r in rows[1:]:
        assert len(r) == len(v)
        a ^= np.frombuffer(r, dtype=np.uint8)
    return bytes(v)


def audit_columns():
    # Compare analytic polynomial changes with individual flips using
    # a separate CRC implementation for every possible repair bit.
    total = 0
    for h in range(7, 13):
        y = render(h, reverse(h))
        L = (h + 1) * S
        for repeat in [False, True] if h >= 9 else [False]:
            b = 8 if repeat else 6
            A = 1 << (h - b)
            B = 1 << b
            c = 1
            u0 = int(reverse(h - b)[c])
            cols = columns(h, b, u0, repeat)
            for j in range(32):
                z = bytearray(y)
                for u in range(A) if repeat else [u0]:
                    first = (B - 64 if repeat else 0) + 2 * j
                    for r in (first, first + 1):
                        start = L * (B * u + r)
                        for offset in (3 * h + 1, 3 * h + 3, 4 * h + 4):
                            z[-1 - start - offset] ^= 1
                assert crc(z) ^ crc(y) == cols[j]
                total += 1
            assert len(Basis(cols).p) == 32
    print("crc columns", total)


def run(verify, save):
    rng = np.random.default_rng(659122463)
    count = 0
    trials = 0
    nbits = 0
    bytes_out = 0
    fold = sha256()
    for h in range(7, 13):
        l = Layout(h)
        for b in range(6, h):
            for repeat in [False, True] if b >= 8 else [False]:
                f = Family(l, b, repeat)
                A = f.A

                def random(f=f, repeat=repeat):
                    w = rng.integers(0, f.Q, f.shape, dtype=T)
                    if not repeat:
                        w[0] = 0
                    return w

                p, q = random(), random()
                c, d = 1, A - 1
                samples = [(p, c), (q, d)]
                if repeat:
                    samples.extend([(p ^ q, c ^ d), (p ^ p, 0)])
                codes = []
                for j, (X, choice) in enumerate(samples):
                    file, offset, last, entropy, adj = f.compile(X, choice)
                    codes.append(file)
                    assert emit_mtf(last) == entropy and len(entropy) == l.n
                    # A second computation of the desired answer directly on
                    # each group, using the literal controls through all layers.
                    image = f.source_image(f.local(X, adj), choice)
                    y = render(h, image)
                    assert crc(y) == f.target and all(
                        a != b for a, b in itertools.pairwise(y)
                    )
                    assert bwt(y) == (last, l.p)
                    assert bz2.decompress(file) == y
                    if verify:
                        ret = subprocess.run(
                            [str(verify.resolve())],
                            input=file,
                            capture_output=True,
                            check=True,
                        )
                        assert ret.stdout == y
                    f.check_recovered(y, X, choice)
                    nbits += (A - 1 + int(repeat)) * (f.Q // 2) * f.k
                    bytes_out += len(y)
                    fold.update(file)
                    fold.update(y)
                    count += 1
                    if save and h == 12 and (b == 6 or repeat):
                        save.mkdir(exist_ok=True, parents=True)
                        path = save / f"t{h:02}-{b:02}-{j}.bz2"
                        path.write_bytes(file)
                if repeat:
                    assert not any(xor(codes))
                    # Vary both destination and message, independently:
                    # cancellation test on a fifth combination held fixed.
                    a = f.compile(p, 0)[0]
                    z = f.compile(q, c)[0]
                    assert not any(xor([a, z, codes[0], f.compile(q, 0)[0]]))
                    trials += 2
                print(
                    "h b rep form",
                    h,
                    b,
                    int(repeat),
                    "size",
                    len(codes[0]),
                    "start",
                    offset,
                    "output",
                    l.n,
                    "messages",
                    (A - 1 + int(repeat)) * f.Q // 2,
                    "width",
                    f.k,
                    "copies",
                    len(f.sectors),
                    flush=True,
                )
    print(
        "files",
        count,
        "decoded",
        bytes_out,
        "message bits",
        nbits,
        "affine",
        trials,
        fold.hexdigest(),
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--save", type=Path)
    p.add_argument("--verify", type=Path)
    args = p.parse_args()
    audit_columns()
    run(args.verify, args.save)
