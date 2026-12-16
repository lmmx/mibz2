"""Replay the registered 9 paired CPU and wall screen."""

import math
import statistics as stats
import sys
from pathlib import Path


def read(f):
    rows = [tuple(map(int, t.split())) for t in f.read_text().splitlines()]
    if len(rows) != 30:
        raise ValueError("wrong sample count")
    data = {}
    for i, (r, a, cpu, wall) in enumerate(rows):
        if not (
            r == i // 3 and 0 <= a < 3 and (r, a) not in data and cpu > 0 and wall > 0
        ):
            raise ValueError("unexpected observation")
        j = i % 3
        if a != (j if r == 0 else (r - 1 + (2 - j if (r - 1) // 3 == 1 else j)) % 3):
            raise ValueError("wrong order")
        data[r, a] = (cpu, wall)
    for measure in (0, 1):
        for base in (0, 1):
            d = [
                math.log(data[i, 2][measure] / data[i, base][measure])
                for i in range(1, 10)
            ]
            m = stats.mean(d)
            w = 2.306004135 * stats.stdev(d) / 3
            print(
                f.stem,
                ("cpu", "wall")[measure],
                ("stock", "ramp")[base],
                *(f"{math.exp(z):.5f}" for z in [m, m - w, m + w]),
            )


if __name__ == "__main__":
    for p in sys.argv[1:]:
        read(Path(p))
