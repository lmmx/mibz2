#!/usr/bin/env python3
"""region.py TRACE LO HI: one worker's non-output lines a block, by 64 KiB-clustered region:
distinct lines, and how many have a store as their first access in that block (their old bytes are
dead: fetching them was waste). Blocks are cut where the output front crosses 900,000 B."""

import sys, numpy as np

r = np.fromfile(sys.argv[1], dtype=np.uint64)
lo, hi = int(sys.argv[2], 16) >> 6, int(sys.argv[3], 16) >> 6
l = (r >> np.uint64(2)).astype(np.int64)
w = (r & np.uint64(1)).astype(bool)
o = (l >= lo) & (l < hi)
front = np.maximum.accumulate(np.where(o & w, l, lo)) - lo
blk = front * 64 // 900000
# a block's work ends when its output is complete: plan(i) runs at front == end of block i-1
res = {}
for b in range(3, int(blk.max()) - 1):
    s = np.searchsorted(front, (b * 900000) // 64 - 40, "right")
    e = np.searchsorted(front, ((b + 1) * 900000) // 64 - 40, "right")
    q = ~o[s:e]
    L = l[s:e][q]
    Wr = w[s:e][q]
    u, i = np.unique(L, return_index=True)
    for reg, dead, n in zip(
        *(
            lambda k: (
                np.unique(k),
                [Wr[i][k == x].sum() for x in np.unique(k)],
                [(k == x).sum() for x in np.unique(k)],
            )
        )(u >> 10)
    ):
        a = res.setdefault(int(reg), [])
        a.append((n, dead))
nb = int(blk.max()) - 4
# merge adjacent 64 KiB regions
rows = []
for reg in sorted(res):
    n = sum(x for x, _ in res[reg]) / nb
    d = sum(y for _, y in res[reg]) / nb
    if rows and reg - rows[-1][1] <= 1:
        rows[-1][1] = reg
        rows[-1][2] += n
        rows[-1][3] += d
    else:
        rows.append([reg, reg, n, d])
T = D = 0
for a, b, n, d in rows:
    T += n
    D += d
    if n > 60:
        print(
            f"{a << 16:x}..{(b + 1) << 16:x} {(b - a + 1) * 64:6d} KiB span  {n:7.0f} lines/block  {d:7.0f} store-first ({d / n:.0%})"
        )
print(
    f"total {T:.0f} lines ({T * 64 / 1024:.0f} KiB), store-first {D:.0f} ({D / T:.0%}), blocks {nb}"
)
