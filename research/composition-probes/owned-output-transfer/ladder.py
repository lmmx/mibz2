"""Build log-like multiblock streams with varying expansion factors."""

# A single multiblock stream with periodically changing sequence numbers.
import bz2
import sys
from pathlib import Path

root = Path(sys.argv[1])
for name, width, n in [("logs", 96, 640000), ("events", 128, 700000), ("dense", 64, 1000000)]:
    out = root / (name + ".raw")
    with out.open("wb") as raw, bz2.open(root / (name + ".bz2"), "wb") as compressed:
        for start in range(0, n, 10000):
            chunk = b"".join(
                (
                    f"service requested update at {i * 2654435761 % 1000000000:09d} for key {i % 151:03d} ".encode()
                    + b"data recorded " * 8
                )[: width - 1]
                + b"\n"
                for i in range(start, start + 10000)
            )
            raw.write(chunk)
            compressed.write(chunk)
    print(name, out.stat().st_size, (root / (name + ".bz2")).stat().st_size, flush=True)
