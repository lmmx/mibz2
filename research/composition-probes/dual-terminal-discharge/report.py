"""Per-stage diagnostic, sum of per-block medians over all nine rounds."""

import statistics as st
import sys
from pathlib import Path

names = ["flat", "pop", *sys.argv[2:]]
obs = {}
for l in Path(sys.argv[1]).read_text().splitlines():
    b, r, a, t, g, h, j, z = map(int, l.split())
    obs[b, r, a] = (t, g, h, j, z, t - (g + h + j + z))
assert len(obs) == 233 * 10 * len(names)
for a, name in enumerate(names):
    agg = [
        sum(st.median(obs[b, r, a][i] for r in range(1, 10)) for b in range(233)) / 1e6
        for i in range(6)
    ]
    print(name, *[round(x, 3) for x in agg])
