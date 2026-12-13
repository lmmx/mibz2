"""Untimed, local check of lookup counts and symbol equality. Never run inside the recipe."""

import bz2
import collections
import hashlib
import os
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
PACKED = "6b31a07f0af87cdd2af86a308d07a8a891824e70"
SINGLE = "1f5dd5236f10df18effff74220bad26d4a45be6b"
FILE = Path("corpora/wikidata.bz2")
sys.path.insert(0, str(HERE.parent / "prefix-cursor-debt"))
import instrument  # noqa: E402


def get(*args, **kw):
    return subprocess.check_output(args, **kw)


def parse(f):
    with f.open("rb") as src:
        while head := src.read(44):
            start, end, alpha, groups, runs, n, retry, *counts = struct.unpack("<11I", head)
            assert n == sum(counts) + counts[2] + 2 * counts[3]
            extent = alpha * groups + 3 * runs + 2 * n
            body = src.read(extent)
            assert len(body) == extent
            yield (start, end, n, hashlib.sha256(body).digest()), (retry, *counts)


def main():
    source = FILE.read_bytes()
    assert hashlib.sha256(source).hexdigest() == (
        "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
    )
    raw = bz2.decompress(source)
    get("git", "diff", "--exit-code", PACKED, "--", "src")
    delta = get("git", "diff", "--name-only", PACKED, SINGLE, "--", "src")
    assert delta == b"src/block.rs\n"
    a = b"const PAIR_GATE_SEL: usize = 64;"
    b = b"const PAIR_GATE_SEL: usize = 8192;"
    old = Path("src/block.rs").read_bytes()
    assert old.count(a) == 1
    assert old.replace(a, b) == get("git", "show", SINGLE + ":src/block.rs")
    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp)
        instrument.BASE, instrument.SRC = d, d / "src"
        instrument.build()
        lib = d / "libmibz2.rlib"
        rust = ["rustc", "--edition=2021", "-O", "-Ccodegen-units=1"]
        block = d / "src/block.rs"
        for arm in ("packed", "single"):
            if arm == "single":
                data = block.read_bytes()
                assert data.count(a) == 1
                block.write_bytes(data.replace(a, b))
                get(*rust, "--crate-type=rlib", "--crate-name=mibz2", d / "src/lib.rs", "-o", lib)
            get(*rust, "--extern", f"mibz2={lib}", HERE / "observe.rs", "-o", d / arm)
            event = d / (arm + ".bin")
            assert get(d / arm, env=dict(os.environ, METER_FILE=str(event))) == raw
            keys, counts = zip(*parse(event), strict=True)
            assert len(keys) == 431 and sum(k[2] for k in keys) == 24_979_299
            totals = list(map(sum, zip(*counts, strict=True)))
            print(arm, "retry special single pair triple", *totals, "total", sum(totals))
            if arm == "packed":
                original, before = keys, counts
            else:
                assert keys == original and totals[-2:] == [0, 0]
                changed = collections.Counter(x[3:] != y[3:] for x, y in zip(before, counts, strict=True))
                print("changed blocks", changed[True], "unchanged", changed[False])
                assert changed[True] == 233


if __name__ == "__main__":
    main()
