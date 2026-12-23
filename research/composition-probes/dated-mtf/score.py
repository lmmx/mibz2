"""Compare within-round CPU and wall. Mode 0 is stock, 1 is #3505, 2 is the probe."""

import math
import statistics as st
import sys
from pathlib import Path


def score(path):
    samples = [line.split() for line in Path(path).read_text().splitlines()]
    vals = {(int(r), int(m)): (int(c), int(w)) for r, m, c, w in samples}
    n = len(samples) // 3 - 1
    critical = {9: 2.3060, 15: 2.1448}[n]
    assert len(samples) == len(vals) == 3 * (n + 1)
    assert set(vals) == {(i, j) for i in range(n + 1) for j in range(3)}
    for k, name in enumerate(["cpu", "wall"]):
        series = [[vals[r, m][k] / 1e6 for r in range(1, n + 1)] for m in range(3)]
        stats = [f"{st.median(v):.2f}" for v in series]
        for base in [1, 0]:
            logs = [math.log(x / y) for x, y in zip(series[2], series[base])]
            avg = st.mean(logs)
            d = critical * st.stdev(logs) / math.sqrt(n)
            stats.append(
                f"v{base} {math.exp(avg):.4f} [{math.exp(avg - d):.4f}, {math.exp(avg + d):.4f}]"
            )
        print(Path(path).stem, name, *stats)


if __name__ == "__main__":
    for p in sys.argv[1:]:
        score(p)
