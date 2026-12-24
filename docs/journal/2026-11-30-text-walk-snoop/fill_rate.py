"""Derived aggregate L2-fill rate per cell of the text-walk-snoop bundle (no new measurement).

Usage: python3 fill_rate.py counters.jsonl
For each (arm, cores): median wall over all runs, median L2_RQSTS.MISS (24/3F, demand + RFO +
code + L1/software prefetch misses) per output byte from group 7, and their product as GB/s of
64-byte lines filled into L2 over the decode's wall time. Derived: wall includes the serial
prefix and the reader, so the rate understates the walks' own rate by the same factor in every cell.
"""

import json, statistics, sys
from collections import defaultdict

wall, l2m, out = defaultdict(list), defaultdict(list), {}
for line in open(sys.argv[1]):
    r = json.loads(line)
    key = (r["arm"], r["threads"])
    wall[key].append(r["wall"])
    out[key] = r["out"]
    c = r["counts"]
    if "l2_miss" in c:
        l2m[key].append(c["l2_miss"][0] / r["out"])
print(f"{'arm':16} {'cores':>5} {'wall ms':>8} {'L2m/B':>7} {'GB/s':>6}")
for key in sorted(wall):
    w = statistics.median(wall[key])
    m = statistics.median(l2m[key])
    gbs = m * 64 * out[key] / w / 1e9
    print(f"{key[0]:16} {key[1]:>5} {w * 1e3:8.2f} {m:7.3f} {gbs:6.1f}")
