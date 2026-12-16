#!/usr/bin/env python3
"""Differential correctness, malformed-input, positive-growth, and guard verification for monoid-direct."""
from __future__ import annotations

import argparse
import bz2
import hashlib
import random
import subprocess as sp
import tempfile
from pathlib import Path

from stage_monoid import ARMS, DEST, OUTPUT, ROOT, WIKI, X4, dump, sha

GUARD_FILES = {
    "text-x8": ROOT / "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2",
    "runs": ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
    "pattern": ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2",
    "records": ROOT / "research/pooled-division/corpora/records.bz2",
    "random": ROOT / "research/pooled-division/corpora/random.bz2",
}


def dangling() -> bytes:
    """Single-symbol BZh1 block with raw AAAA and no fifth count byte (RunUnfinished)."""
    block = f"{0x314159265359:048b}" + "0" * (32 + 1 + 24)
    alphabet = f"{1 << 11:016b}{1 << 14:016b}"
    tables = f"{2:03b}{1:015b}0" + ("00010" + "000") * 2
    data = "01" + "00" + "10"
    bits = block + alphabet + tables + data + f"{0x177245385090:048b}" + "0" * 32
    bits += "0" * (-len(bits) % 8)
    return b"BZh1" + int(bits, 2).to_bytes(len(bits) // 8, "big")


def positive_growth_stream() -> tuple[bytes, bytes]:
    """Heterogeneous 2.5 MB real-text + repeated-byte runs (4, 5, 6, 129, 255) for positive RLE1 growth."""
    rng = random.Random(20261216)
    base = b"The quick brown fox jumps over the lazy dog 0123456789.\n"
    chunks = []
    for i in range(4200):
        chunks.append(base)
        if i % 7 == 0:
            chunks.append(bytes([65 + (i % 26)]) * 4)
        if i % 11 == 0:
            chunks.append(bytes([97 + (i % 26)]) * 5)
        if i % 17 == 0:
            chunks.append(bytes([48 + (i % 10)]) * 6)
        if i % 43 == 0:
            chunks.append(b"Q" * 129)
        if i % 79 == 0:
            chunks.append(b"Z" * 255)
        if i % 13 == 0:
            chunks.append(rng.randbytes(17))
    raw = b"".join(chunks)
    enc = bz2.compress(raw, compresslevel=9)
    assert bz2.decompress(enc) == raw
    return raw, enc


def fixtures() -> tuple[dict[str, bytes], dict[str, bytes]]:
    rng = random.Random(36431)
    text = (b"current quick text\n" * 4352 + b"Z" * 4 + b"x") * 12
    guards = {
        "text": text,
        "records": b"".join(b"row\t" + rng.randbytes(35) + b"\n" for _ in range(4500)),
        "pattern": bytes(range(245)) * 1532,
        "random": rng.randbytes(310_000),
        "runs": b"x" * 910_000 + b"y" * 130_000 + b"z" * 4,
        "signed": (b"01234" + b"x" * 4 + b"01234" + b"y" * 255) * 1200,
        "empty": b"",
    }
    good = {name: bz2.compress(raw, compresslevel=9) for name, raw in guards.items()}
    good["multi"] = good["text"] + bz2.compress(guards["random"], 1) + good["signed"]
    _, pg_enc = positive_growth_stream()
    good["pos_growth"] = pg_enc
    good["pos_growth_multi"] = good["text"] + pg_enc
    for name, enc in good.items():
        _ = bz2.decompress(enc)

    enc = good["text"]

    def flip(data: bytes, at: int) -> bytes:
        b = bytearray(data)
        b[at] ^= 0x80
        return bytes(b)

    ptr = bytearray(enc)
    ptr[14] |= 0x7F
    ptr[15:17] = b"\xff\xff"
    ptr[17] |= 0x80
    bad = {
        "empty-input": b"",
        "header": b"BZh0",
        "truncated": enc[:-4],
        "block-crc": flip(enc, 10),
        "stream-crc": flip(enc, -3),
        "orig-ptr": bytes(ptr),
        "junk": enc + b"junk",
        "quartet": dangling(),
        "second-block-crc": enc + flip(enc, 10),
        "second-pg-block-crc": enc + flip(pg_enc, 10),
        "second-pg-stream-crc": enc + flip(pg_enc, -3),
    }
    return good, bad


def run_error(exe: Path, path: Path, route: str) -> str:
    return sp.check_output([str(exe), str(path), route, "error"], text=True).strip()


def verify_all(arms: list[str]) -> None:
    good, bad = fixtures()
    ref = DEST / "stock" / "probe"
    assert ref.exists(), f"Missing reference binary {ref}"
    with tempfile.TemporaryDirectory(dir=DEST) as tmp:
        p = Path(tmp) / "stream.bz2"
        for route in ("service", "native"):
            for name, data in bad.items():
                p.write_bytes(data)
                expect = run_error(ref, p, route)
                if name == "quartet":
                    assert "RunUnfinished" in expect, expect
                for arm in arms:
                    got = run_error(DEST / arm / "probe", p, route)
                    assert got == expect, f"Error mismatch ({route}, {name}, {arm}): {got} != {expect}"
                print(f"BAD\t{route}\t{name}\t{expect}", flush=True)
            for name, data in good.items():
                p.write_bytes(data)
                expect_sha = hashlib.sha256(bz2.decompress(data)).hexdigest()
                widths = []
                for arm in arms:
                    got_sha, counts = dump(DEST / arm / "probe", p, route)
                    assert got_sha == expect_sha, f"Byte mismatch ({route}, {name}, {arm})"
                    widths.append(counts["width"])
                assert len(set(widths)) == 1, f"Width divergence ({route}, {name}): {widths}"
                print(f"GOOD\t{route}\t{name}\t{expect_sha[:16]}\twidth={widths[0]}", flush=True)

    # Repo guard corpora
    for name, gpath in GUARD_FILES.items():
        expect_sha = hashlib.sha256(bz2.decompress(gpath.read_bytes())).hexdigest()
        for route in ("service", "native"):
            widths = []
            for arm in arms:
                got_sha, counts = dump(DEST / arm / "probe", gpath, route)
                assert got_sha == expect_sha, f"Guard mismatch ({route}, {name}, {arm})"
                widths.append(counts["width"])
            assert len(set(widths)) == 1, f"Guard width divergence ({route}, {name}): {widths}"
            print(f"GUARD\t{route}\t{name}\t{expect_sha[:16]}\twidth={widths[0]}", flush=True)

    # Wikidata x4 (service 10W) and x1 (native 4T)
    for route, path, want_w in (("service", X4, 10), ("native", WIKI, 0)):
        for arm in arms:
            exe = DEST / arm / "probe"
            got_sha, counts = dump(exe, path, route)
            assert got_sha == OUTPUT[path], f"Wiki mismatch ({route}, {arm})"
            assert counts["width"] == want_w, f"Wiki width ({route}, {arm}): {counts}"
            print(f"WIKI\t{route}\t{arm}\t{sha(exe)[:16]}\twidth={want_w}\t{got_sha[:16]}", flush=True)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("arms", nargs="+", choices=ARMS)
    args = ap.parse_args()
    verify_all(args.arms)
