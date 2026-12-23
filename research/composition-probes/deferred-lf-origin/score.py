"""Check the balanced order and replay total and construction pairs."""

import math
import statistics
import sys
from pathlib import Path

ORDER = ((0, 1, 3, 2), (1, 2, 0, 3), (2, 3, 1, 0), (3, 0, 2, 1))


def report(root, arm, setname):
    n = 20 if setname == "hold" else 12
    for name in ("random", "records"):
        data = {}
        lines = (root / f"{arm}-{name}-{setname}.tsv").read_text().splitlines()
        for line in lines:
            m, r, k, c, w = line.split()
            r, k, c, w = map(int, (r, k, c, w))
            if (m, r, k) in data or c <= 0 or w <= 0:
                raise ValueError("duplicate or invalid time")
            data[m, r, k] = (c, w)
        seq = [
            (m, r, k)
            for m in ("all", "build")
            for r in range(n + 1)
            for k in ORDER[(r - 1) % 4]
        ]
        if list(data) != seq:
            raise ValueError("incomplete rotation")
        for m in ("all", "build"):
            for j, label in enumerate(("cpu", "wall")):
                for i, base in enumerate(("stock", "dated32", "dated16")):
                    x, y = (
                        [data[m, r, k][j] / 1e6 for r in range(1, n + 1)]
                        for k in (3, i)
                    )
                    d = [math.log(a / b) for a, b in zip(x, y)]
                    log = statistics.mean(d)
                    half = (
                        {12: 2.20098516, 20: 2.09302405}[n]
                        * statistics.stdev(d)
                        / math.sqrt(n)
                    )
                    print(
                        name,
                        m,
                        label,
                        base,
                        *(
                            f"{z:.5f}"
                            for z in (
                                statistics.median(x),
                                statistics.median(y),
                                math.exp(log),
                                math.exp(log - half),
                                math.exp(log + half),
                            )
                        ),
                    )


if __name__ == "__main__":
    report(Path(sys.argv[1]), sys.argv[2], sys.argv[3])
