"""Generate deterministic edge, periodic, RLE1-boundary-straddle, and malformed .bz2 streams."""

import bz2
import hashlib
import random
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parents[2]
OUT = ROOT / "target" / "affix-nostitch" / "edge_corpus"


def save_valid(name: str, raw: bytes, level: int = 9) -> bytes:
    """Compress raw bytes and verify round-trip parity with stdlib bz2."""
    comp = bz2.compress(raw, compresslevel=level)
    assert bz2.decompress(comp) == raw
    (OUT / f"valid_{name}.raw").write_bytes(raw)
    (OUT / f"valid_{name}.bz2").write_bytes(comp)
    return comp


def main() -> None:
    """Generate valid and damaged edge corpus streams."""
    OUT.mkdir(parents=True, exist_ok=True)
    rng = random.Random(20261212)

    save_valid("00_empty", b"")
    save_valid("01_one_byte", b"A")
    save_valid("02_single_run_500k", b"Z" * 500_000)
    save_valid("03_alternating_400k", b"AB" * 200_000)
    save_valid("04_all_256_bytes_rep", bytes(range(256)) * 2000)

    # Fibonacci word (~500 KiB)
    a, b = b"a", b"ab"
    while len(b) < 500_000:
        a, b = b, b + a
    save_valid("05_fibonacci_500k", b[:500_000])

    # RLE1 heavy boundary-straddling stream (runs of length 3, 4, 5, 6, 259, 260 across 8 KiB)
    rle_chunks = []
    for i in range(6000):
        ch = bytes([ord("a") + (i % 26)])
        rlen = [1, 2, 3, 4, 5, 6, 7, 15, 16, 17, 255, 259, 260][i % 13]
        rle_chunks.append(ch * rlen)
    rle_raw = b"".join(rle_chunks)[:750_000]
    save_valid("06_rle1_straddles_750k_l9", rle_raw, level=9)
    save_valid("07_rle1_straddles_300k_l1", rle_raw[:300_000], level=1)

    # Periodic mixed JSON-like records crossing 8 KiB / 16 KiB slices
    rec = b'{"id":"Q123456","type":"item","labels":{"en":{"language":"en","value":"AAAA_BBBB_CCCC_12345"}}}\n'
    recs = bytearray()
    for i in range(9500):
        recs.extend(rec.replace(b"123456", f"{i:06d}".encode()))
    comp_json = save_valid("08_json_like_900k_l9", bytes(recs[:890_000]), level=9)
    save_valid("09_json_like_300k_l1", bytes(recs[:300_000]), level=1)

    # Doubling / spiral-triggering pattern
    dbl = bytearray()
    for k in range(1, 35):
        dbl.extend(b"x" * (k * 100) + b"y" * 7 + b"z" * (k * 50) + b"w" * 3)
    save_valid("10_spiral_mixed_500k", (bytes(dbl) * 4)[:500_000])

    # High-entropy random 300 KiB
    save_valid("11_random_300k", rng.randbytes(300_000))

    # Multi-stream concatenated valid .bz2
    ms_raw = b"hello world! " * 1000 + b"AAAA" * 5000 + bytes(recs[:120_000])
    ms_bz2 = (
        bz2.compress(b"hello world! " * 1000, compresslevel=9)
        + bz2.compress(b"AAAA" * 5000, compresslevel=1)
        + bz2.compress(bytes(recs[:120_000]), compresslevel=9)
    )
    assert bz2.decompress(ms_bz2) == ms_raw
    (OUT / "valid_12_multistream.raw").write_bytes(ms_raw)
    (OUT / "valid_12_multistream.bz2").write_bytes(ms_bz2)

    # 50 damaged / truncated / bit-flipped streams (verified rejected by Python bz2)
    damaged_count = 0
    for cut in [1, 2, 3, 4, 10, 15, 32, 64, 256, 1024, len(comp_json) // 2, len(comp_json) - 1]:
        bad = comp_json[:cut]
        try:
            bz2.decompress(bad)
            continue
        except (OSError, ValueError, EOFError):
            pass
        (OUT / f"damaged_{damaged_count:02d}_trunc_{cut}.bz2").write_bytes(bad)
        damaged_count += 1

    # Single-bit flips across header, tables, body, CRC
    nbytes = len(comp_json)
    offsets = [0, 3, 4, 9, 10, 12, 13, 14, 15, 20, 40, 80, 150, 300, 600, 1200]
    for step in range(25):
        offsets.append((step * 997 + 17) % nbytes)
    for pos in offsets:
        if damaged_count >= 50:
            break
        ba = bytearray(comp_json)
        ba[pos] ^= 1 << (pos % 8)
        bad = bytes(ba)
        try:
            bz2.decompress(bad)
            continue
        except (OSError, ValueError, EOFError):
            pass
        (OUT / f"damaged_{damaged_count:02d}_flip_{pos}.bz2").write_bytes(bad)
        damaged_count += 1

    sha = hashlib.sha256(comp_json).hexdigest()[:12]
    print(f"Generated 13 valid + {damaged_count} damaged streams in {OUT} (json_sha={sha})")


if __name__ == "__main__":
    main()
