"""Whole public-Read byte equality plus structured prefix and error comparison."""

import bz2
import csv
import filecmp
import hashlib
import random
import subprocess
import sys
import tempfile
from pathlib import Path

# Cases and public reader reused from ae624fb3 (#4219).
from physical import DATA as RES

graphs = []
FIELDS = "layout case place n m bands pieces probes free roots joins peak overflow longs visits accepted".split()


def table(name, fields, rows):
    with (RES / name).open("w") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow(fields.split() if isinstance(fields, str) else fields)
        w.writerows(rows)


def member(src):
    # Keep precisely the first three data blocks. Derive a separate combined CRC.
    starts = [32, 336, 333168, 683984]
    assert all(x % 8 == 0 for x in starts)
    end = starts[3] // 8
    crc = 0
    for at in starts[:3]:
        h = at // 8
        assert src[h : h + 6] == b"1AY&SY"
        crc = (((crc << 1) | (crc >> 31)) & 0xFFFFFFFF) ^ int.from_bytes(src[h + 6 : h + 10], "big")
    z = src[:end] + bytes.fromhex("177245385090") + crc.to_bytes(4, "big")
    assert len(bz2.decompress(z)) > 1_790_000
    return z, [x // 8 for x in starts]


def flip(src, offset, mask=1):
    dst = bytearray(src)
    dst[offset] ^= mask
    return bytes(dst)


def cases(raw):
    z, (a, b, c, end) = member(raw)
    yield "three", z, None
    yield "combined", flip(z, -1), None
    yield "second-crc", flip(z, b + 6), None
    yield "third-crc", flip(z, c + 9), None
    yield "first-crc", flip(z, a + 6), None
    yield "bad-level", b"BZh0" + z[4:], None
    yield "bad-magic", flip(z, 1), None
    yield "randomised", flip(z, b + 10, 128), None
    yield "orig-ptr", flip(z, b + 10, 64), None
    yield "third-marker", flip(z, c + 5), None
    yield "end-marker", flip(z, end + 4), None
    yield "next-header", z + b"BZx9", None
    yield "late-crc", z + flip(z, b + 6), None
    yield "late-header", z + b"BZh", None
    yield "damage-then-short", flip(z[: c + 10], b + 9), None
    for cut in (0, 1, 3, 4, 9, b, b + 10, b + 70, c - 1, c + 3, end, len(z) - 1):
        yield "cut-" + str(cut), z[:cut], None
    for pos in (0, b + 7, c + 20, end + 2):
        yield "io-" + str(pos), z, pos
    # Deterministic mixed Huffman, selectors, MTF and payload damage.
    rng = random.Random(4219)
    for i in range(24):
        off = rng.randrange(b + 10, c)
        mask = 1 << rng.randrange(8)
        yield f"bit-{off}-{mask}", flip(z, off, mask), None
    for n in (0, 1, 3, 4, 5, 255, 259, 260, 8191, 8192, 8193, 65536):
        yield "uniform-" + str(n), bz2.compress(b"x" * n), None
    records = [
        b'{"numeric-id":%07d,"snaktype":"value","type":"item"},' % rng.randrange(1000000, 10000000)
        for _ in range(15000)
    ]
    yield "short-cycle", bz2.compress(b"".join(records[:3000]) * 8), None
    yield "expansion", bz2.compress(b"".join(s + b" " * 259 for s in records)), None
    yield "mixed-members", bz2.compress(b"") + z + bz2.compress(b"x" * 260), None


def run(case, exe, src, dest, threads, chunk, piece, fail=None):
    cmd = [exe, src, str(threads), str(chunk), str(piece)]
    if fail is not None:
        cmd.append(str(fail))
    with dest.open("wb") as f:
        p = subprocess.run(cmd, stdout=f, stderr=subprocess.PIPE, check=True, timeout=120)
    lines = p.stderr.decode().splitlines()
    for line in lines:
        if line.startswith("GRAPH "):
            assert exe.parents[2].name.startswith("sweep-")
            row = [exe.parents[2].name[-1], case, *line.split()[1:]]
            assert len(row) == len(FIELDS)
            graphs.append(row)
    e = "\n".join(x for x in lines if not x.startswith("GRAPH "))
    assert not e or e.startswith("ERROR ")
    return e


def checksum(out):
    with out.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def verify(w, name, tmp):
    corpus = w.parent / "corpus"
    exes = [
        w / (arm + "-" + layout) / "release/examples/reader"
        for layout in ("D", "J")
        for arm in ("control", name)
    ]
    for exe in exes:
        print(exe, checksum(exe), flush=True)
    out, ref, alt = tmp / "out", tmp / "ref", tmp / "lbzip2"
    checked = []
    for line in (RES / "inputs.tsv").read_text().splitlines():
        key, digest, n, expected = line.split("\t")
        src, raw = corpus / (key + ".bz2"), corpus / key
        assert (
            checksum(src) == digest and checksum(raw) == expected and raw.stat().st_size == int(n)
        )
        with alt.open("wb") as f:
            subprocess.run(["lbzip2", "-n", "2", "-dc", src], stdout=f, check=True)
        assert filecmp.cmp(alt, raw, shallow=False)
        for exe in exes:
            assert not run(key, exe, src, out, 10, 65536, 1 << 24)
            assert filecmp.cmp(out, raw, shallow=False), (key, exe)
        checked.append([key, 10, 65536, 1 << 24, n, expected, "ok"])
        print("verified", key, flush=True)
    src = tmp / "damaged.bz2"
    for i, (case, data, fail) in enumerate(cases((corpus / "wikidata.bz2").read_bytes())):
        src.write_bytes(data)
        threads = (10, 4, 2)[i % 3]
        chunk = (257, 8191, 65536, 4096)[i % 4]
        piece = (16777216, 4096, 1009)[i % 3]
        if case.startswith("uniform"):
            chunk, piece = 1, 1
        expected = run(case, exes[0], src, ref, threads, chunk, piece, fail)
        for exe in exes[1:]:
            actual = run(case, exe, src, out, threads, chunk, piece, fail)
            assert actual == expected, (case, exe, expected, actual)
            assert filecmp.cmp(out, ref, shallow=False), (
                case,
                exe,
                out.stat().st_size,
                ref.stat().st_size,
            )
        if fail is not None:
            assert "injected source error" in expected, (case, expected)
        if case in ("short-cycle", "expansion", "mixed-members", "three") or case.startswith(
            "uniform"
        ):
            assert not expected and bz2.decompress(data) == ref.read_bytes()
        checked.append(
            [case, threads, chunk, piece, ref.stat().st_size, checksum(ref), expected or "ok"]
        )
    table("graphs.tsv", FIELDS, sorted(graphs, key=lambda x: (x[0], x[1], int(x[2]))))
    table(f"{name}-exact.tsv", "input threads read_piece source_piece bytes sha256 result", checked)
    print(f"{len(checked)} cases, {sum(r[-1] != 'ok' for r in checked)} errors, four executables")


if __name__ == "__main__":
    work = Path(sys.argv[1])
    with tempfile.TemporaryDirectory(dir=work) as scratch:
        verify(work, sys.argv[2], Path(scratch))
