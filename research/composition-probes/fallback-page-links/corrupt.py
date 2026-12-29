"""Small byte-exact stream controls including corruption before and after valid blocks."""

import bz2
from pathlib import Path
import random
import sys

root = Path(sys.argv[1])
root.mkdir(exist_ok=True, parents=True)
rng = random.Random(3923)
streams = [
    (bytes(range(251)) * 7301),
    b"xyz" * 380000,
    (b"efg" * 110000) + b"a" * 2500000 + b"end",
    b"a" * 1700000,
    bytes(rng.randrange(32, 126) for _ in range(140000)),
    b"".join(bytes([i]) * 255 + b"xyz" for i in range(256)) * 8,
]
for i, raw in enumerate(streams):
    good = bz2.compress(raw)
    # The last 80 significant bits hold the end marker and combined CRC.
    end = (len(good) - 10) * 8

    def flip(bit):
        """Make one fresh bit mutation of the original compressed stream."""
        c = bytearray(good)
        c[bit // 8] ^= 128 >> (bit % 8)
        return c

    cases = [
        good,
        good[:-1],
        good[:-9],
        good[: len(good) // 2],
        good[:14],
        good + b"BZh9",
        flip(80),
        flip(111),
        flip(112),
        flip(113),
        flip(135),
        flip(end + 55),
        flip(end + 68),
        good + flip(91),
        good + flip(end + 61),
    ]
    for _ in range(10):
        cases.append(flip(rng.randrange(137, end)))
    for j, data in enumerate(cases):
        (root / f"{i}-{j:02}.bz2").write_bytes(data)
