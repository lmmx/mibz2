"""Audit both realizations on the whole unrestricted bottom-layer envelope."""

import argparse
import bz2
import subprocess
from collections import defaultdict
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np

from lastbit import bwt, crc, emit_mtf
from ports import Family, Layout, T, pack, render


def test(exe, verify, folder):
    rng = np.random.default_rng(733860597)
    valid = refused = 0
    outside = refiled = 0
    fold = sha256()
    rows = folder / "prices"
    g = defaultdict(set)

    def check(h, b, file, y=None):
        nonlocal valid, refused
        t = subprocess.run(
            [exe, str(h), str(b), rows], input=file, capture_output=True, check=False
        )
        if y is not None:
            assert t.returncode == 0 and t.stdout == y, (
                t.returncode,
                h,
                b,
                t.stderr[:100],
            )
            valid += 1
            fold.update(file)
            fold.update(y)
        else:
            assert t.returncode == 1 and t.stdout == b"", (
                t.returncode,
                h,
                b,
                t.stderr[:100],
            )
            refused += 1

    def change(file, i):
        x = bytearray(file)
        x[i >> 3] ^= 128 >> (i & 7)
        return x

    for h in range(7, 13):
        l = Layout(h)
        for b in range(6, h):
            f = Family(l, b, False)
            for index in range(7 if (h, b) != (12, 6) else 64):
                if h != 12 or b != 6:
                    c = [f.A - 1, 0][index] if index < 2 else int(rng.integers(f.A))
                else:
                    c = index
                local = rng.integers(0, 2, (f.A, b, 1 << (b - 1)), dtype=np.uint8)
                if index < 2:
                    local[:] = index
                if index == 2:
                    local[:, :, ::2] = 0
                    local[:, :, 1::2] = 1
                if index == 3:
                    local[:] = 0
                    local[f.A - 1, 0, 2] = 1
                # Use all groups, including the previously reserved group 0.
                x = l.base.copy()
                for i in range(f.a):
                    x[2, i, :] = c >> i & 1
                for i in range(f.b):
                    x[2, f.a + i, f.splits[i]] = local[:, i, :]
                x[5, :, :] = x[2, ::-1, :][:, f.mirror]
                base = l.last(x)
                e = l.entropy(base)
                y = render(h, f.source_image(local, c))
                file, offset = pack(e, l.p, crc(y))
                assert bz2.decompress(file) == y
                if index == 3:
                    assert bwt(y) == (base, l.p)
                    assert emit_mtf(base) == e
                if verify and index < 7:
                    z = subprocess.run(
                        [verify], input=file, capture_output=True, check=True
                    )
                    assert z.stdout == y
                check(h, b, file, y)
                if index in (3, 5) and b > 6:
                    # A valid file outside the more restrictive envelope.
                    check(h, b - 1, file)
                    outside += 1
                if index == 4:
                    # Header, CRC, either book, selector, entropy fields, footer.
                    for bit in [
                        0,
                        50,
                        80,
                        112,
                        114,
                        140,
                        152,
                        171,
                        175,
                        194,
                        offset - 40,
                        offset - 2,
                        offset + 1,
                        offset + 4 * l.n,
                        offset + 4 * l.n + 52,
                        8 * len(file) - 1,
                    ]:
                        check(h, b, change(file, bit))
                    for _ in range(20):
                        i = int(rng.integers(4 * l.n))
                        check(h, b, change(file, offset + i))
                    check(h, b, file[:-1])
                    check(h, b, file + b"\0")
                    # Both stored checksums are equal but incorrect.
                    both = pack(e, l.p, crc(y) ^ 1)[0]
                    check(h, b, both)
                    refiled += 1
                if index == 0 and b >= 8:
                    # Exercise affine, steered, fixed-CRC occurrence in each geometry.
                    k = Family(l, b, True)
                    z = rng.integers(0, k.Q, k.shape, dtype=T)
                    special = k.compile(z, c)[0]
                    check(h, b, special, bz2.decompress(special))

    columns = rows.read_text().splitlines()
    assert len(columns) == valid
    for row in columns:
        h, b, c, n, keys, takes, turns, batch, fixed = map(int, row.split())
        assert keys + 1 == 1 << h
        assert batch == (1 << h) // (8 if b <= 8 else 4)
        assert fixed == (h - b) * batch
        assert turns == batch * b
        g[h, b].add((n, keys, takes, turns, batch, fixed))
    print("h b output keys reads turns batch fixed")
    for (h, b), pairs in g.items():
        assert len(pairs) == 1
        print(h, b, *next(iter(pairs)))
    print(
        "valid",
        valid,
        "refused",
        refused,
        "outside",
        outside,
        "bad crc",
        refiled,
        "digest",
        fold.hexdigest(),
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("exe", type=Path)
    p.add_argument("--verify", type=Path)
    args = p.parse_args()
    with TemporaryDirectory() as d:
        test(
            args.exe.resolve(), args.verify.resolve() if args.verify else None, Path(d)
        )
