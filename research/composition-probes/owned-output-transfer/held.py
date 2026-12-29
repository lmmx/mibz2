"""New mixed-member and regular stream guards, never used for fitting."""

import bz2
import sys
from pathlib import Path

root = Path(sys.argv[1])
# Different field widths, sequence and byte alphabet.
with bz2.open(root / "alerts.bz2", "wb") as f:
    for start in range(0, 500000, 5000):
        f.write(
            b"".join(
                (
                    f"update {i * 104729 % 1000000007:010d} at unit {i % 181:03d} ".encode()
                    + b"event with repeated fields for the next batch " * 4
                )[:133]
                + b"\n"
                for i in range(start, start + 5000)
            )
        )
# Delayed underestimation. The single-block suffix does not repeat a stream.
with (root / "trail.bz2").open("wb") as f:
    f.write((root / "dense.bz2").read_bytes())
    for i in range(192):
        pattern = f"batch-{i:04d} stream entry.".encode()
        f.write(bz2.compress((pattern * 41000)[: 800000 - (i % 8) * 2000]))
# A near-empty member avalanche, including lengths on each side of the packet size.
with (root / "boundary.bz2").open("wb") as f:
    for i in range(500):
        n = [0, 1, 63, 64, 65, 191, 192, 193, 255, 1024][i % 10]
        f.write(bz2.compress(bytes((i + j) % 251 for j in range(n))))
