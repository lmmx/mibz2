#!/usr/bin/env python3
"""R4 simd-realisation: G lockstep groups of 8 lanes share one component queue (row order within a block,
blocks in sequence); at most W blocks in flight (W piece tables resident). A group pays 8 lane-steps per tick in
which any of its lanes is busy; a group with all lanes idle pays nothing. Unit: lane-steps (lookups).
Usage: python3 pipe2.py G W ID ...  -> useful, paid, waste = paid/useful - 1"""
import sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/simd-realisation")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import bal, drain, blocks as B  # noqa: E402

G, W = int(sys.argv[1]), int(sys.argv[2])
ids = [int(a) for a in sys.argv[3:]]
jobs = []
for k, i in enumerate(ids):
    b = B.load(i); T = bal.piece_table(b)
    comp, w = drain.bands_by_component(b, T)
    work = np.bincount(comp, weights=np.where(w > 1, w, 0)).astype(np.int64)
    jobs += [(k, int(x)) for x in work if x > 0]
left = np.bincount([k for k, _ in jobs], minlength=len(ids))
lanes = 8 * G
cur = [None] * lanes; rem = np.zeros(lanes, np.int64); q = 0; oldest = 0; paid = 0
useful = sum(x for _, x in jobs)
while True:
    for l in range(lanes):
        if cur[l] is None and q < len(jobs) and jobs[q][0] < oldest + W:
            cur[l] = jobs[q][0]; rem[l] = jobs[q][1]; q += 1
    busy = [l for l in range(lanes) if cur[l] is not None]
    if not busy:
        if q >= len(jobs):
            break
        raise RuntimeError("deadlock")
    dt = int(min(rem[l] for l in busy))
    groups_busy = len({l // 8 for l in busy})
    paid += dt * 8 * groups_busy
    for l in busy:
        rem[l] -= dt
        if rem[l] == 0:
            left[cur[l]] -= 1; cur[l] = None
    while oldest < len(ids) and left[oldest] == 0:
        oldest += 1
print(f"groups {G} (lanes {lanes}) window {W}: useful {useful:,} paid {paid:,} waste {paid/useful-1:.4f}")
