#!/usr/bin/env python3
"""Generate reproducible local corpora in corpora/ (gitignored) for inmem-lent-delivery.

Uses:
  - corpora/wikidata.bz2 (241 blocks, 209,700,196 decoded B, repeated x4 = 964 blocks)
  - corpora/wikidata-distinct.bz2 (3,532 distinct blocks)
  - bzip2 -9 / -1 for small, distinct/repeated, and breadth/adversarial corpora.
"""
from __future__ import annotations

import hashlib
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CORP = ROOT / "corpora"
CUT = ROOT / "target/release/examples/cut"


def bzip2_bytes(data: bytes, level: str = "-9") -> bytes:
    p = subprocess.run(["bzip2", "-c", level], input=data, capture_output=True, check=True)
    return p.stdout


def cut_blocks(src: Path, dst: Path, n: int) -> None:
    subprocess.run([str(CUT), str(src), str(dst), str(n)], check=True, stdout=subprocess.DEVNULL)


def make_text(n: int) -> bytes:
    rng_s = 0x1234_5678_9ABC_DEF0
    words = [
        b"the", b"quick", b"brown", b"fox", b"jumps", b"over", b"lazy", b"dog",
        b"decoder", b"block", b"parallel", b"memory", b"cache", b"worker", b"buffer",
        b"stream", b"return", b"matrix", b"symbol", b"length", b"offset", b"prefix",
    ]
    out = bytearray()
    i = 0
    while len(out) < n:
        rng_s = (rng_s * 6364136223846793005 + 1442695040888963407) & ((1 << 64) - 1)
        w1 = words[(rng_s >> 16) % len(words)]
        w2 = words[(rng_s >> 24) % len(words)]
        w3 = words[(rng_s >> 32) % len(words)]
        line = w1 + b" " + w2 + b" " + w3 + b" " + str((rng_s >> 40) % 99991).encode() + b"\n"
        out.extend(line)
        i += 1
    return bytes(out[:n])


def make_records(n: int) -> bytes:
    out = bytearray()
    i = 0
    while len(out) < n:
        v = (i * 2654435761) & 0xFFFF_FFFF
        out.extend(f'{{"id":{i},"k":"r{i % 251}","v":{v % 9973},"t":"{i % 37}"}}\n'.encode())
        i += 1
    return bytes(out[:n])


def make_random(n: int, seed: int = 0x9E37_79B9_7F4A_7C15) -> bytes:
    s = seed
    out = bytearray(n)
    for i in range(n):
        s ^= (s << 13) & ((1 << 64) - 1)
        s ^= s >> 7
        s ^= (s << 17) & ((1 << 64) - 1)
        out[i] = s & 0xFF
    return bytes(out)


def make_pattern(n: int) -> bytes:
    pat = b"ABCD1234efgh5678ijkl9012mnop3456\n"
    return (pat * ((n // len(pat)) + 1))[:n]


def make_runs(n: int) -> bytes:
    out = bytearray()
    b = 0
    while len(out) < n:
        run_len = 50 + ((b * 37) % 400)
        out.extend(bytes([65 + (b % 26)]) * run_len)
        b += 1
    return bytes(out[:n])


def sha256(p: Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        while chunk := f.read(1 << 22):
            h.update(chunk)
    return h.hexdigest()[:16]


def main() -> None:
    CORP.mkdir(parents=True, exist_ok=True)
    wd = CORP / "wikidata.bz2"
    wdd = CORP / "wikidata-distinct.bz2"
    if not wd.exists() or not wdd.exists():
        sys.exit("wikidata.bz2 and wikidata-distinct.bz2 must exist first")

    # Small repeated and distinct slices from wikidata
    b1 = CORP / "wd-1b.bz2"
    if not b1.exists():
        cut_blocks(wdd, b1, 1)
    for n in (1, 2, 4, 8):
        rep = CORP / f"wd-rep-{n}b.bz2"
        if not rep.exists():
            rep.write_bytes(b1.read_bytes() * n)
        dist = CORP / f"wd-dist-{n}b.bz2"
        if not dist.exists():
            cut_blocks(wdd, dist, n)

    # Matched-size distinct slice (431 blocks = same count as wikidata x1) and 1724 blocks (= x4)
    for n in (431, 1724):
        dst = CORP / f"wd-dist-{n}b.bz2"
        if not dst.exists():
            cut_blocks(wdd, dst, n)

    # Empty and tiny 1-block
    specs = [
        ("empty.bz2", lambda: bzip2_bytes(b"", "-9")),
        ("tiny-1b.bz2", lambda: bzip2_bytes(make_text(16 * 1024), "-1")),
        ("text.bz2", lambda: bzip2_bytes(make_text(12 * 1024 * 1024), "-9")),
        ("records.bz2", lambda: bzip2_bytes(make_records(16 * 1024 * 1024), "-9")),
        ("random.bz2", lambda: bzip2_bytes(make_random(6 * 1024 * 1024), "-9")),
        ("runs.bz2", lambda: bzip2_bytes(make_runs(32 * 1024 * 1024), "-9")),
        ("pattern.bz2", lambda: bzip2_bytes(make_pattern(32 * 1024 * 1024), "-9")),
        # Single-byte expansion bomb: ~46 MB decoded from ~1.5 KiB compressed
        ("onebyte.bz2", lambda: bzip2_bytes(b"A" * (46 * 1024 * 1024), "-9")),
    ]
    for name, fn in specs:
        p = CORP / name
        if not p.exists():
            p.write_bytes(fn())

    # Print manifest
    for p in sorted(CORP.glob("*.bz2")):
        print(f"{p.name:24s} {p.stat().st_size:12d} B  sha256={sha256(p)}")


if __name__ == "__main__":
    main()
