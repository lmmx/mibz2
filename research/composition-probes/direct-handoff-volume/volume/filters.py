#!/usr/bin/env python3
"""Compare two discovery filters on the actual input and check every offset after scanning."""

from collections import Counter
from pathlib import Path
import subprocess as sp
import sys
import tempfile

from regrow import certified, inputs, local, stage
import barrier
import ledger as l

HERE = Path(__file__).resolve().parent
COLUMNS = "pieces probes windows positive tail slow matches foreign blocks".split()
WORKERS = (1, 8, 10)
FILTERS = ("scalar", "vector")
M = 65536
RUST = "58cf8f9c35b355199727627d07ae34a4e2846d67"


def identity():
    """Pin the old scanner, current scanner, comparison harness and compiler."""
    version = sp.check_output(["rustc", "-Vv"], text=True)
    assert f"commit-hash: {RUST}" in version
    print("compiler", RUST)
    names = ("src/pooled.rs", "src/placed/contiguous.rs", "src/block.rs", "Cargo.toml")
    common = "e7ae1d7ccc72a3f81cf34c26105ea8d308beeffb"
    ids = {
        l.BASE: (
            "2b476371e973c682fe50b4de4eacea905c28f3c8",
            "c550245c91f654cdf368451823ca5d5e38a87655",
            common,
            stage.INPUTS["Cargo.toml"],
            "c8ceb18a263f03a05b315d55b1f872ab981e7d1b",
        ),
        barrier.PIN: (
            "c2a3ba2dabf6a2d04b5e6613db59edffbba671a4",
            "89525c8f502d66c4a49cb207ee6f18a72e78ea87",
            common,
            "b8819dd4a7d6d2ad43b2983c03441b812ad89fab",
        ),
    }
    pieces = []
    for pin, blobs in ids.items():
        paths = names if len(blobs) == 4 else names + ("src/magic_avx2.rs",)
        actual = sp.check_output(["git", "rev-parse", *(pin + ":" + p for p in paths)], text=True)
        assert actual.split() == list(blobs)
        src = l.blob(pin, names[1]).decode()
        chunks = src.split("fn candidates(", 1)[1].split("\n}", 1)[0]
        assert "let width = last.div_ceil(workers).div_ceil(4).max(1) * 4;" in chunks
        assert "(start + (64 << 10)).min(stop)" in chunks
        pieces.append(chunks)
    assert pieces[0] == pieces[1]
    assert (
        '"atlas-magic-avx2"'
        in l.blob(l.BASE, names[3]).decode().split("default = [", 1)[1].split("]", 1)[0]
    )


def build(d, layout):
    """Use both original branch placements even for the standalone count."""
    target = d / layout
    args = local.JCC.split() if layout == "jcc32" else []
    sp.run(
        [
            "rustc",
            "--edition",
            "2021",
            "-Dwarnings",
            "-Copt-level=3",
            "-Coverflow-checks=yes",
            *args,
            HERE / "filters.rs",
            "-o",
            target,
        ],
        check=True,
    )
    return target


def manufactured(d, k):
    """Check all 32 residues across piece boundaries. End exactly on a magic as well."""
    n = M * 3 + 128 + (k % 8)
    raw = bytearray(n)
    start = [k, 8 * M - 32 + k, 8 * M + 64 + k, 16 * M - 64 + k, 16 * M + 32 + k, 8 * n - 48]

    def put(bit, magic):
        for j in range(48):
            p = bit + j
            raw[p // 8] |= ((magic >> (47 - j)) & 1) << (7 - p % 8)

    for bit in start:
        put(bit, 0x314159265359)
    put(8 * M - 256 + k, 0x177245385090)
    put(8 * M + 256 + k, 0x314159265358)
    path = d / f"fixture-{k}"
    path.write_bytes(raw)
    return path, start


def scan(tools, path, name, reference):
    """Read only bytes in the Rust process. Match ordered bits from its stdout in memory."""
    x, y = (sp.check_output([tool, path]) for tool in tools)
    assert x == y
    lines = iter(x.decode().splitlines())
    n = path.stat().st_size
    last = (n - 2) // 4 * 4
    for w in WORKERS:
        width = ((last + 4 * w - 1) // (4 * w)) * 4
        totals = {k: Counter() for k in FILTERS}
        bits = {k: [] for k in FILTERS}
        main = {}
        for i in range(w):
            lo = width * i
            hi = min(last, lo + width)
            for kind in FILTERS:
                rec = next(lines).split()
                assert rec[:5] == list(map(str, (w, i, kind, lo, hi)))
                bucket = Counter(
                    dict(zip(COLUMNS, map(int, rec[5 : 5 + len(COLUMNS)]), strict=True))
                )
                found = list(map(int, rec[5 + len(COLUMNS) :]))
                assert bucket["blocks"] == len(found)
                assert all(lo < (1 + b // 32) * 4 <= hi for b in found)
                bits[kind].extend(found)
                lanes = 8 if kind == "scalar" else 16
                assert bucket["pieces"] == (hi - lo + M - 1) // M
                assert bucket["windows"] * lanes + bucket["tail"] == bucket["probes"]
                assert bucket["positive"] <= min(bucket["slow"], bucket["windows"])
                assert bucket["matches"] >= bucket["blocks"] + bucket["foreign"]
                assert kind == "vector" or bucket["foreign"] == 0
                totals[kind].update(bucket)
                if i == 0:
                    main[kind] = bucket["slow"]
                if name:
                    print("stripe", name, *rec[:5], *bucket.values())
        for kind, t in totals.items():
            assert bits[kind] == reference
            unique = last // 4 if kind == "scalar" else (n - 3) // 2
            copies = t["probes"] - unique
            assert copies == (0 if kind == "scalar" else (t["pieces"] - 1) * 2)
            if not name:
                continue
            share = copies / t["probes"]
            ratio = (w - 1) * main[kind] / (t["slow"] - main[kind]) if w > 1 else None
            print(
                "sum",
                name,
                w,
                kind,
                *t.values(),
                copies,
                f"{share:.9f}",
                "-" if ratio is None else f"{ratio:.6f}",
            )
            if kind == "vector":
                print("condition", name, w, "duplicates", share < 0.0005)
            if name == l.X and w == 10:
                limit = 0.15 if kind == "scalar" else 0.25
                print("condition", name, w, kind, abs(ratio - 1) <= limit)
                if kind == "vector":
                    print(
                        "condition",
                        name,
                        w,
                        "less_than_half",
                        t["slow"] * 2 < totals["scalar"]["slow"],
                    )
    assert next(lines, None) is None


def report(root, corpora, inputs_dir):
    """Check synthetic and corpus fixtures without feeding a coordinate to discovery."""
    identity()
    rows = [
        line.split()
        for line in (HERE.parent / "results-S/manifest.txt").read_text().splitlines()[1:]
    ]
    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp)
        tools = [build(d, layout) for layout in local.LAYOUTS]
        for k in range(32):
            path, reference = manufactured(d, k)
            scan(tools, path, None, reference)
        print("synthetic", 32, "cases", 32 * 6, "true markers per width and filter, both builds")
        print("stripe input width worker variant begin end", *COLUMNS)
        print("sum input width variant", *COLUMNS, "duplicates share caller_slow_ratio")
        for name in inputs.PRIMARY:
            path = inputs.compressed(corpora, None, inputs_dir, name)
            (manifest,) = [row for row in rows if row[0] == name]
            assert inputs.digest(path) == manifest[3] and path.stat().st_size == int(manifest[1])
            expected = [row["bit"] for row in certified(root, name)]
            scan(tools, path, name, expected)


if __name__ == "__main__":
    assert __debug__
    report(*map(Path, sys.argv[1:]))
