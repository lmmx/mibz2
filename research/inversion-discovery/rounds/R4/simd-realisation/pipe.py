#!/usr/bin/env python3
"""R4 simd-realisation: cross-block lane pipeline for the lockstep P8 kernel.
Components of consecutive blocks form one queue (row order within a block, blocks in sequence). At most W
blocks are in flight (W piece tables resident); a lane that finds the next component's block outside the
window idles until the oldest in-flight block completes. Groups of 8 lanes run in lockstep, so the paid cost of
a group-step is 8 lane-steps whether or not every lane is busy. Event-driven, unit = group-step.
Usage: python3 pipe.py LANES W ID ...   (prints useful, paid, waste)"""
import sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/simd-realisation")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import bal, drain, blocks as B  # noqa: E402

lanes, W = int(sys.argv[1]), int(sys.argv[2])
ids = [int(a) for a in sys.argv[3:]]
jobs = []                         # (block index, work)
for k, i in enumerate(ids):
    b = B.load(i); T = bal.piece_table(b)
    comp, w = drain.bands_by_component(b, T)
    work = np.bincount(comp, weights=np.where(w > 1, w, 0)).astype(np.int64)
    jobs += [(k, int(x)) for x in work if x > 0]
left = np.zeros(len(ids), np.int64)
for k, x in jobs:
    left[k] += 1
# time-stepped in chunks: each lane has remaining work on its current job; free lanes take next admissible job
cur = [None] * lanes; rem = np.zeros(lanes, np.int64); q = 0; t = 0; done_blocks = 0
oldest = 0  # oldest block not yet completed
useful = sum(x for _, x in jobs); idle = 0
while q < len(jobs) or any(c is not None for c in cur):
    for l in range(lanes):
        if cur[l] is None and q < len(jobs) and jobs[q][0] < oldest + W:
            cur[l] = jobs[q][0]; rem[l] = jobs[q][1]; q += 1
    busy = [l for l in range(lanes) if cur[l] is not None]
    if not busy:
        break
    dt = int(min(rem[l] for l in busy))           # advance to the next lane completion
    t += dt
    idle += dt * (lanes - len(busy))
    for l in busy:
        rem[l] -= dt
        if rem[l] == 0:
            left[cur[l]] -= 1; cur[l] = None
    while oldest < len(ids) and left[oldest] == 0:
        oldest += 1
paid = t * lanes
print(f"lanes {lanes} window {W} blocks {len(ids)}: useful {useful:,} paid {paid:,} waste {paid/useful-1:.4f}")
