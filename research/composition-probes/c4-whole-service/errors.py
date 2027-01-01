"""Fresh whole-output parity, including precise failure location and speculative refusal."""

import bz2
import csv
import hashlib
import os
import random
import subprocess
import sys
import tempfile
from pathlib import Path

from collect import binary
from evidence import D, read


def member(src):
    # As in the #4232 verifier, derive a valid three-block member with its own combined CRC.
    starts = [32, 336, 333168, 683984]
    a, b, c, end = [bit // 8 for bit in starts]
    v = 0
    for off in (a, b, c):
        assert src[off : off + 6] == b"1AY&SY"
        v = (((v << 1) | (v >> 31)) & 0xFFFFFFFF) ^ int.from_bytes(src[off + 6 : off + 10], "big")
    z = src[:end] + bytes.fromhex("177245385090") + v.to_bytes(4, "big")
    assert len(bz2.decompress(z)) > 1790000
    return z, (a, b, c, end)


def flip(z, i, mask=1):
    r = bytearray(z)
    r[i] ^= mask
    return bytes(r)


def cases(src):
    z, (a, b, c, end) = member(src)
    yield "three", z
    yield "combined", flip(z, -1)
    yield "second-crc", flip(z, b + 6)
    yield "third-crc", flip(z, c + 9)
    yield "first-crc", flip(z, a + 6)
    yield "bad-level", b"BZh0" + z[4:]
    yield "bad-magic", flip(z, 1)
    yield "randomised", flip(z, b + 10, 128)
    yield "orig-ptr", flip(z, b + 10, 64)
    yield "third-marker", flip(z, c + 5)
    yield "end-marker", flip(z, end + 4)
    yield "next-header", z + b"BZx9"
    yield "late-crc", z + flip(z, b + 6)
    yield "late-header", z + b"BZh"
    yield "damage-then-short", flip(z[: c + 10], b + 9)
    for cut in (0, 1, 3, 4, 9, b, b + 10, b + 70, c - 1, c + 3, end, len(z) - 1):
        yield f"cut-{cut}", z[:cut]
    rng = random.Random(4219)
    for _ in range(24):
        off = rng.randrange(b + 10, c)
        mask = 1 << rng.randrange(8)
        yield f"bit-{off}-{mask}", flip(z, off, mask)
    for n in (0, 1, 3, 4, 5, 255, 259, 260, 8191, 8192, 8193, 65536):
        yield f"uniform-{n}", bz2.compress(b"x" * n)
    records = [
        b'{"numeric-id":%07d,"snaktype":"value","type":"item"},' % rng.randrange(1000000, 10000000)
        for _ in range(15000)
    ]
    yield "short-cycle", bz2.compress(b"".join(records[:3000]) * 8)
    yield "expansion", bz2.compress(b"".join(s + b" " * 259 for s in records))
    yield "mixed-members", bz2.compress(b"") + z + bz2.compress(b"x" * 260)
    yield "joined", z + z
    yield "late-combined", z + flip(z, -4, 128)
    yield "early-and-late", flip(z, b + 6) + flip(z, c + 7)
    yield "tail-without-header", z + z[4:]
    for i, magic in enumerate((b"1AY&SY", bytes.fromhex("177245385090"))):
        at = b + 2111
        yield f"false-inside-{i}", z[:at] + magic + z[at + 6 :]
        yield f"false-after-{i}", z + magic + bytes(19)
        yield f"false-late-{i}", z + z[:at] + magic + z[at:]
    yield "candidate-cap", b"BZh91AY&SY" + b"1AY&SY" * 16384
    # bzip2 encoder writes several bit-unaligned block starts.
    scatter = bz2.compress(rng.randbytes(356000), compresslevel=1)
    yield "unaligned", scatter
    yield "unaligned-cut", scatter[:199998]
    yield "unaligned-combined", flip(scatter, -3, 16)
    yield "unaligned-mixed", scatter + z
    yield "unaligned-mixed-error", scatter + flip(z, c + 9)
    for count in [3, 4, 5, 253, 254, 255, 256, 257, 258, 259, 260]:
        run = (b"a" * count + b"Z" + b"b" * (263 - count)) * 1173
        yield f"rle-boundary-{count}", bz2.compress(run, compresslevel=1)


def check(work, inputs, part):
    configs = [
        ("stock", "refuse", 0),
        ("stock", "public", 0),
        ("stock", "direct", 0),
        ("diagnostic", "direct", 0),
        ("diagnostic", "direct", 1),
    ]
    if part == "dose":
        configs = [("dose", "direct", 0), ("dose", "direct", 1)]
    else:
        assert part == "base"
    seen = {}
    if part == "dose":
        for r in read(D / "errors-base.tsv"):
            seen[r["case"]] = r["result"], r["sha256"]
    with (
        tempfile.TemporaryDirectory() as td,
        (D / f"errors-{part}.tsv").open("x", buffering=1) as f,
    ):
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow("case sha256 layout build mode extra fallback exact result".split())
        path = Path(td) / "input.bz2"
        expected = Path(td) / "expected"
        for case, z in cases((inputs / "wikidata.bz2").read_bytes()):
            digest = hashlib.sha256(z).hexdigest()
            path.write_bytes(z)
            try:
                ref = bz2.decompress(z)
            except (OSError, ValueError, EOFError):
                ref = None
            if ref is not None:
                expected.write_bytes(ref)
            for layout in "DJ":
                for build, mode, extra in configs:
                    env = os.environ.copy()
                    env.pop("C4_EXTRA", None)
                    env.pop("C4_PREP", None)
                    if extra:
                        env["C4_EXTRA"] = "1"
                    cmd = [str(binary(work, build, layout)), str(path), "4", mode]
                    if ref is not None:
                        cmd.append(str(expected))
                    p = subprocess.run(cmd, capture_output=True, env=env, timeout=60)
                    assert p.returncode == 0, (case, cmd, p.stderr[-600:])
                    s = p.stdout.decode().strip()
                    if s.startswith("ERROR"):
                        assert "kind:" in s and "block:" in s and "bit:" in s
                        result = s
                        fallback = "-"
                        exact = 0
                    else:
                        assert ref is not None, (case, s)
                        fields = s.split()
                        assert len(fields) == 9 and int(fields[6]) == len(ref)
                        fallback = "-" if mode == "public" else fields[7]
                        result = "OK " + fields[6] + " " + fields[8]
                        exact = 1
                    w.writerow((case, digest, layout, build, mode, extra, fallback, exact, result))
                    assert seen.setdefault(case, (result, digest)) == (result, digest), (
                        case,
                        seen[case],
                        result,
                    )
    print(part, len(seen), "cases", sum(x[0].startswith("ERROR") for x in seen.values()), "errors")


if __name__ == "__main__":
    check(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3])
