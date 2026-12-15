#!/usr/bin/env python3
"""Generate deterministic synthetic edge & malformed bzip2 test streams."""
from __future__ import annotations

import bz2
import random
import sys
from pathlib import Path


def compress(data: bytes, level: int = 9) -> bytes:
    return bz2.compress(data, compresslevel=level)


def main() -> None:
    out_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/tmp/bwt-rle1-peer1/edge")
    vdir = out_dir / "valid"
    mdir = out_dir / "malformed"
    vdir.mkdir(parents=True, exist_ok=True)
    mdir.mkdir(parents=True, exist_ok=True)

    rng = random.Random(20261215)

    valid_cases: list[tuple[str, bytes, bytes]] = []

    def add(name: str, raw: bytes, level: int = 9) -> None:
        valid_cases.append((name, raw, compress(raw, level)))

    # 1. Empty
    add("01_empty", b"")
    # 2. 1-byte
    add("02_one_byte", b"X")
    # 3. Single long run (triggers RLE1 count=255 repeatedly)
    add("03_single_run", b"A" * 200_000)
    # 4. Alternating short cycle (tests short-cycle repeat)
    add("04_alternating", b"ab" * 150_000)
    # 5. Periodic mixed levels (level 1 + level 9 concatenated)
    p1 = (b"alpha,beta,gamma,0000111122223333\n" * 4000)
    p2 = (b"Q12345{\"claims\":{\"P31\":[{\"mainsnak\":true}]}}\n" * 4000)
    valid_cases.append(("05_multistream", p1 + p2, compress(p1, 1) + compress(p2, 9)))
    # 6. Exact count==0 quartets (4 identical bytes followed by different byte -> count=0)
    q0 = b"".join(bytes([65 + (i % 26)]) * 4 + bytes([97 + (i % 26)]) for i in range(40_000))
    add("06_count_zero_quartets", q0)
    # 7. Exact count==255 & 259+ runs (triggers max count=255 and back-to-back quartets)
    q255 = b"".join(bytes([48 + (i % 10)]) * (259 + (i % 7)) + b"|" for i in range(1000))
    add("07_count_255_runs", q255)
    # 8. Overlapping / dense quartets (runs of length 4..12 with adjacent same-letter counts)
    qov = bytearray()
    for i in range(15_000):
        ch = 65 + (i % 8)
        qov.extend([ch] * (4 + (i % 9)))
        qov.append(65 + ((i + 1) % 8))
    add("08_overlapping_quartets", bytes(qov))
    # 9. Next-door quartet where count byte starts a quartet (e.g. 'a'*4 + 'b'*0 + 'b'*4 -> count=0, etc.,
    #    and raw 'a'*70 -> RLE1 'a'*4 + 66 ('B') followed by 'B'*4 -> count byte 'B' starts quartet!)
    nd = bytearray()
    for _ in range(2000):
        nd.extend(b"a" * (4 + ord("B")))
        nd.extend(b"B" * 4)
        nd.extend(b"xyz123")
    add("09_count_starts_quartet", bytes(nd))
    # 10. Off-cycle thick strip pattern (long constant blocks interspersed with thin transitions)
    off = (b"0" * 500 + b"1" * 3 + b"2" * 500 + b"3" * 2) * 300
    add("10_off_cycle_thick", off)
    # 11. All 256 byte values with runs of lengths 1..8
    all256 = bytearray()
    for rep in range(1, 9):
        for b in range(256):
            all256.extend([b] * rep)
    add("11_all_256_bytes", bytes(all256) * 20)
    # 12. High-entropy random 300 KiB
    add("12_random_300k", rng.randbytes(300_000), level=9)
    # 13. Wikidata-shaped JSON with long repeats & quartets (level 9, ~850 KiB -> Open admitted)
    wiki_like = bytearray()
    for i in range(12_000):
        wiki_like.extend(
            f'{{"id":"Q{i:06d}","type":"item","labels":{{"en":"item_{i % 97:04d}"}},"pad":"{"0" * (i % 7)}"}}\n'.encode()
        )
    add("13_wiki_shaped", bytes(wiki_like), level=9)
    # 14. Exact 5-byte and 4-byte boundary blocks
    add("14_boundary_4_5", b"aaaa")

    for name, raw, comp in valid_cases:
        (vdir / f"{name}.raw").write_bytes(raw)
        (vdir / f"{name}.bz2").write_bytes(comp)

    # Generate 48 deterministic malformed streams (truncations + payload bit-flips)
    seeds = [
        ("wiki_shaped", valid_cases[12][2]),
        ("count_zero", valid_cases[5][2]),
        ("overlapping", valid_cases[7][2]),
        ("random_300k", valid_cases[11][2]),
    ]
    idx = 0
    for sname, blob in seeds:
        n = len(blob)
        # 4 truncations per seed = 16
        for frac in (0.15, 0.45, 0.75, 0.995):
            cut = max(4, int(n * frac))
            idx += 1
            (mdir / f"{idx:02d}_{sname}_trunc_{cut}.bz2").write_bytes(blob[:cut])
        # 8 single-bit flips inside payload per seed = 32 (total = 48)
        for k in range(8):
            pos = rng.randint(14, max(15, n - 12))
            bit = 1 << rng.randint(0, 7)
            mut = bytearray(blob)
            mut[pos] ^= bit
            idx += 1
            (mdir / f"{idx:02d}_{sname}_flip_{pos}_{bit}.bz2").write_bytes(bytes(mut))

    print(f"Generated {len(valid_cases)} valid and {idx} malformed streams in {out_dir}")


if __name__ == "__main__":
    main()
