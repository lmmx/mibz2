#!/usr/bin/env python3
"""R4 simd-realisation: lane schedule / drain of a 2 x 8-lane lockstep P8 kernel (K-T16), per block.

Bands come from bal.py's glue-law simulation (L, p only; equal to Open's bands).  Lanes take whole R
components dynamically in row order (a component's bands are serial: the next band start depends on the
previous margin); literal bands are finished in the scalar refill path and occupy no lane-step.
A group of 8 lanes advances in lockstep, so a group costs 8 x (its last lane's finish time).
Reports useful lane-steps, lockstep group-steps x 8, and the waste fraction (block-end drain), plus the
largest single component (serial chain) and the K = 32 (4 groups) case.
Usage: python3 drain.py ID ...
"""
import heapq
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/simd-realisation")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import bal  # noqa: E402
import blocks as B  # noqa: E402


def bands_by_component(b, T):
    R = T["R"]
    pidx, ptype, pdelta = T["pidx"], T["ptype"], T["pdelta"]
    rows = np.flatnonzero(R)
    m = len(rows)
    cont = np.zeros(m, bool)
    cont[1:] = rows[1:] == rows[:-1] + 1
    comp = np.cumsum(~cont) - 1
    y = rows.copy()
    alive = np.ones(m, bool)
    glued = cont.copy()
    steps = np.zeros(m, np.int64)
    act = np.arange(m)
    while len(act):
        P = pidx[y[act]]
        kk = act[glued[act]]
        if len(kk):
            glued[kk] = (pidx[y[kk]] == pidx[y[kk - 1]]) & alive[kk - 1]
        strip = ptype[P] == 1
        alive[act[~strip]] = False
        go = act[strip]
        y[go] = y[go] + pdelta[P[strip]]
        steps[go] += 1
        act = go
    bs = np.flatnonzero(~glued)
    return comp[bs], steps[bs] + 1           # component of each band, word length w_B (lookups)


def schedule(comp, w, lanes, group=8):
    work = np.bincount(comp, weights=np.where(w > 1, w, 0)).astype(np.int64)  # lane-steps per component
    free = [(0, l) for l in range(lanes)]
    heapq.heapify(free)
    fin = np.zeros(lanes, np.int64)
    for c in range(len(work)):
        if work[c] == 0:
            continue
        t, l = heapq.heappop(free)
        t += int(work[c])
        fin[l] = t
        heapq.heappush(free, (t, l))
    useful = int(work.sum())
    g = fin.reshape(-1, group).max(axis=1)
    paid = int(g.sum() * group)
    return dict(useful=useful, paid=paid, waste=round(paid / useful - 1, 4), max_comp=int(work.max()),
                ideal_per_lane=round(useful / lanes, 1))


if __name__ == "__main__":
    tot = {}
    for a in sys.argv[1:]:
        i = int(a)
        b = B.load(i)
        T = bal.piece_table(b)
        comp, w = bands_by_component(b, T)
        out = dict(block=i, bands=int(len(w)), lookups=int(w.sum()))
        for L in (8, 16, 32):
            out[f"lanes{L}"] = schedule(comp, w, L)
        print(json.dumps(out), flush=True)
        for L in (8, 16, 32):
            d = out[f"lanes{L}"]
            tot.setdefault(L, [0, 0])
            tot[L][0] += d["useful"]; tot[L][1] += d["paid"]
    for L, (u, p) in tot.items():
        print(f"POOLED lanes={L}: useful {u:,} paid {p:,} waste {p/u-1:.4f}")
