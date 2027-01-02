#!/usr/bin/env python3
"""Build local verification and guard corpora without requiring lbzip2.

Uses Python's libbzip2 (`bz2`) for decompression verification and `bzip2` CLI
for synthetic guard corpora. Extracts exact whole blocks from `bench-data`
windows (`w00..w11.bin`, `c00.bin`, `c04.bin`) using the repo's `bz2ref.py`.
"""
import bz2
import hashlib
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CORPORA = ROOT / "corpora"
CORPORA.mkdir(exist_ok=True)


def sha256_bytes(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()


def build_synthetic_guards() -> None:
    def bzip2_bytes(data: bytes, level: str = "-9") -> bytes:
        res = subprocess.run(
            ["bzip2", "-c", level], input=data, capture_output=True, check=True
        )
        return res.stdout

    # High-expansion guards
    (CORPORA / "onebyte.bz2").write_bytes(bzip2_bytes(b"a" * (4 << 20), "-9"))
    runs_data = bytearray()
    for i in range(64):
        runs_data.extend(bytes([65 + (i % 26)]) * (64 << 10))
    (CORPORA / "runs.bz2").write_bytes(bzip2_bytes(bytes(runs_data), "-9"))
    pat = (b"abcdefghij" * 90_000)[:900_000]
    (CORPORA / "pattern-gen.bz2").write_bytes(bzip2_bytes(pat, "-1") * 8)

    # Small-file guards (54 KiB single block, 1 KiB, empty)
    seed = 0x9E37_79B9_7F4A_7C15
    txt = bytearray()
    i = 0
    while len(txt) < 54_000:
        txt.extend(f"<page><id>{i}</id><title>Item_{i % 997}</title></page>\n".encode())
        i += 1
    (CORPORA / "small-54k.bz2").write_bytes(bzip2_bytes(bytes(txt[:54_000]), "-9"))
    (CORPORA / "tiny-1k.bz2").write_bytes(bzip2_bytes(bytes(txt[:1024]), "-1"))
    (CORPORA / "empty.bz2").write_bytes(bzip2_bytes(b"", "-9"))

    # Multi-stream guard
    ms = bzip2_bytes(bytes(txt[:50_000]), "-1") + bzip2_bytes(b"", "-9") + bzip2_bytes(b"Z" * 100_000, "-2")
    (CORPORA / "multi-stream.bz2").write_bytes(ms)

    # All-256-byte alphabet guard (declines front-ranks, tests fallback handoff)
    a256 = bytearray()
    for k in range(5):
        raw = bytearray(bytes(txt))
        raw.extend(bytes(range(256)))
        raw.extend(bytes((j * 37 + k * 13) & 0xFF for j in range(100_000)))
        a256.extend(bzip2_bytes(bytes(raw), "-9"))
    (CORPORA / "all256.bz2").write_bytes(bytes(a256))

    for name in [
        "onebyte.bz2", "runs.bz2", "pattern-gen.bz2",
        "small-54k.bz2", "tiny-1k.bz2", "empty.bz2",
        "multi-stream.bz2", "all256.bz2",
    ]:
        p = CORPORA / name
        raw = bz2.decompress(p.read_bytes())
        print(f"  {name:18s}: in={p.stat().st_size:9d} B  out={len(raw):9d} B  ratio={len(raw)/max(1,p.stat().st_size):.1f}x")


def main() -> None:
    print("Building synthetic guard corpora...")
    build_synthetic_guards()
    wbz = CORPORA / "wikidata.bz2"
    spec = json.loads((ROOT / "bench/wikidata.json").read_text())
    if wbz.exists() and sha256_bytes(wbz.read_bytes()) == spec["corpus_sha256"]:
        data = wbz.read_bytes()
        (CORPORA / "wikidata-x4.bz2").write_bytes(data * 4)
        print(f"  wikidata.bz2 verified ({len(data)} B) and wikidata-x4.bz2 written ({len(data)*4} B)")


if __name__ == "__main__":
    main()
