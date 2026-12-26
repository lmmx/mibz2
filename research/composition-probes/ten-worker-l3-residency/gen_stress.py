#!/usr/bin/env python3
"""Generate synthetic valid and malformed .bz2 stress cases in target/stress/."""
import os
import random
import subprocess
from pathlib import Path

OUT = Path("target/stress")
OUT.mkdir(parents=True, exist_ok=True)


def bz2(name: str, payload: bytes, level: int = 9) -> bytes:
    proc = subprocess.run(
        ["bzip2", f"-{level}", "-c"], input=payload, capture_output=True, check=True
    )
    (OUT / name).write_bytes(proc.stdout)
    return proc.stdout


def main() -> None:
    rng = random.Random(0x5EED_2026)

    # 1. Valid corner & distribution cases
    bz2("01_empty.bz2", b"")
    bz2("02_one_byte.bz2", b"Z")
    bz2("03_tiny_4b.bz2", b"abcd")
    # Single block with >900 KB RLE1 expansion (3 MB of 'A' compresses to 1 block)
    bz2("04_rle1_gt900k.bz2", b"A" * 3_000_000)
    # Mixed runs (alternating long/short runs spanning multiple blocks)
    runs_buf = bytearray()
    for i in range(4000):
        runs_buf.extend(bytes([i % 256]) * (1 + (i * 37) % 900))
    bz2("05_runs_multi.bz2", bytes(runs_buf))
    # Pseudo-random incompressible blocks (fallback / non-Open stress)
    bz2("06_random_2mb.bz2", rng.randbytes(2_000_000))
    # Repetitive structured records (high Open-route density, ~3 MB)
    rec = b'{"id":"Q12345","lang":"en","label":"Example item","val":987654}\n'
    rec_buf = b"".join(
        rec.replace(b"12345", str(i).encode()) for i in range(48_000)
    )
    bz2("07_records_3mb.bz2", rec_buf)
    # Text-like patterned blocks (~2.5 MB, level 1 small blocks + level 9 large blocks)
    pat = (b"the quick brown fox jumps over the lazy dog 0123456789.\n" * 40000)
    bz2("08_pattern_l1.bz2", pat, level=1)
    b9 = bz2("09_pattern_l9.bz2", pat, level=9)
    # Mixed concatenation: tiny + rle1_gt900k + random + records (tests worker reuse across routes)
    mix = (
        (OUT / "02_one_byte.bz2").read_bytes()
        + (OUT / "04_rle1_gt900k.bz2").read_bytes()
        + (OUT / "06_random_2mb.bz2").read_bytes()
        + (OUT / "07_records_3mb.bz2").read_bytes()
    )
    (OUT / "10_concat_mixed.bz2").write_bytes(mix)
    # Single-byte-shift RLE1 boundary: 250..260 identical bytes repeated
    rle_edge = b"".join(bytes([i % 251]) * (250 + (i % 12)) for i in range(8000))
    bz2("11_rle_boundary.bz2", rle_edge)
    # 128 KiB-aligned + unaligned payload for C2 tile boundary check
    bz2("12_tile_edge.bz2", rng.randbytes(32767) + b"B" * 65536 + rng.randbytes(32769))
    # Many tiny concatenated streams (tests empty/fallback-heavy scheduling + C1 wakeups)
    tiny_many = b"".join((OUT / "03_tiny_4b.bz2").read_bytes() for _ in range(32))
    (OUT / "13_tiny_concat32.bz2").write_bytes(tiny_many)

    # 2. Malformed streams (must match Error { kind, block, bit } exactly)
    (OUT / "90_empty_file.bz2").write_bytes(b"")
    (OUT / "91_bad_magic.bz2").write_bytes(b"BZh8notbz2")
    (OUT / "92_truncated_mid.bz2").write_bytes(b9[: len(b9) // 2])
    corrupt_crc = bytearray(b9)
    corrupt_crc[len(corrupt_crc) // 3] ^= 0x55
    (OUT / "93_corrupt_mid.bz2").write_bytes(bytes(corrupt_crc))
    corrupt_end = bytearray(b9)
    corrupt_end[-2] ^= 0x01
    (OUT / "94_corrupt_stream_crc.bz2").write_bytes(bytes(corrupt_end))
    (OUT / "95_trailing_garbage.bz2").write_bytes(b9 + b"GARBAGE")
    # False block magic inside payload -> normal or corrupted depending on bit alignment
    (OUT / "96_bad_level.bz2").write_bytes(b"BZh0" + b9[4:])

    # 3. Also test single-block fallback-heavy stream: 256-byte alphabet uniform across 2 MB
    uni = bytes((i * 131 + (i >> 3) * 17) & 0xFF for i in range(500_000))
    bz2("14_uniform_mod.bz2", uni)

    files = sorted(OUT.glob("*.bz2"))
    print(f"Generated {len(files)} stress cases in {OUT} (total {sum(f.stat().st_size for f in files)} B)")


if __name__ == "__main__":
    main()
