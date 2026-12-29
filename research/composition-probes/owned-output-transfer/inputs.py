"""Generate training and guard inputs and independent full references."""

import bz2
import hashlib
import sys
from pathlib import Path

root = Path(sys.argv[1])
root.mkdir(parents=True, exist_ok=True)


def member(i, n):
    """Encode one highly compressible level-nine member."""
    # Highly compressible multistream, each member fits a level-9 block.
    return bz2.compress((f"{i:08d}/owned-result!".encode() * (n // 10 + 1))[:n])


def make(name, stream):
    """Store a complete compressed stream."""
    (root / (name + ".bz2")).write_bytes(stream)


make("compact", b"".join(member(i, 700000) for i in range(128)))
make("huge_run", bz2.compress(b"Z" * 64_000_000))
make(
    "stair",
    b"".join(
        member(i, n)
        for i, n in enumerate([4095, 4096, 4097, 8192, 17000, 60000, 180000, 890000] * 24)
    ),
)
make(
    "mixed",
    bz2.compress(bytes(range(256)) * 16000) + bz2.compress(b"Q" * 31_000_001) + member(999, 840000),
)
for name in sys.argv[2:]:
    src = root / (name + ".bz2")
    out = root / (name + ".raw")
    with bz2.open(src, "rb") as f, out.open("wb") as dst:
        for block in iter(lambda: f.read(1 << 20), b""):
            dst.write(block)
    print(name, hashlib.sha256(src.read_bytes()).hexdigest(), out.stat().st_size, flush=True)
