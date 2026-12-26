#!/usr/bin/env python3
"""How many paired rounds the wall-time question needs, from the spread of earlier i9 runs.

SD is the standard deviation of ln(candidate / base) over paired rounds of fresh `decode_parallel` on
Wikidata x4, 10 unpinned threads, 2 s pause, 100 ms pre-spin, i9-10900K; every such pair in these bundles
on the `evidence` branch (and bench/release-decode-parallel-x4), whatever it showed.
"""

import math
import random
import statistics
import sys
import os

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from score import t_crit

SD = {
    "front-ranks/run-20261223T233056Z": [0.0220, 0.0287],
    "direct-prefault-128k-i9/run-20261222T203020Z": [
        0.0361,
        0.0338,
        0.0208,
        0.0338,
        0.0358,
        0.0435,
    ],
    "direct-prefault-r2/run-20261222T122812Z": [0.0350, 0.0315],
    "bench-wide-symbol-front-i9/20261225T031144Z-c46e440335e1": [0.0156],
    "release-scaling/decode-parallel-20261225T101037Z": [0.0212],
    "release-scaling/decode-parallel-20261225T233125Z": [0.0249],
}


def power(n, sd, true, bound, draws=20000):
    """P(upper end of the 95% t interval < bound) when the true ratio is `true`."""
    rng = random.Random(n)
    t, hit = t_crit(n - 1), 0
    for _ in range(draws):
        mean = rng.gauss(math.log(true), sd / math.sqrt(n))
        s = sd * math.sqrt(rng.gammavariate((n - 1) / 2, 2) / (n - 1))
        hit += mean + t * s / math.sqrt(n) < math.log(bound)
    return hit / draws


sds = [x for v in SD.values() for x in v]
pooled = math.sqrt(statistics.mean(x * x for x in sds))
print(
    f"{len(sds)} pairs of arms: SD {min(sds):.3f} to {max(sds):.3f}, median {statistics.median(sds):.3f}, pooled {pooled:.3f}\n"
)
print(
    "| rounds | SD | half-width | 0.978 read below 0.990 | 0.978 read below 1 | 0.990 read below 1 |"
)
print("|---:|---:|---:|---:|---:|---:|")
for n in (12, 24, 48, 96):
    for sd in (pooled, max(sds)):
        hw = t_crit(n - 1) * sd / math.sqrt(n)
        cells = [power(n, sd, *q) for q in ((0.978, 0.990), (0.978, 1.0), (0.990, 1.0))]
        print(f"| {n} | {sd:.3f} | {hw:.2%} | " + " | ".join(f"{c:.0%}" for c in cells) + " |")
