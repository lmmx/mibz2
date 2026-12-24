#!/usr/bin/env python3
"""R4 simd-realisation: lane drain of the lockstep P8 kernel after splitting wide R-components.
A lane started at any row s of a component computes the band containing s exactly if it carries a LEFT margin
(min over steps of y - original piece start) besides the right margin, so a component can be cut at seed rows
every X rows. Segment j owns the bands whose start lies in [seed_j, seed_j+1); its lane first walks the band
containing seed_j (a duplicate walk when that band starts before seed_j) and then continues serially.
Jobs = segments in row order, taken greedily by G groups x 8 lockstep lanes; W blocks in flight.
Paid = 8 x busy-group ticks; useful = unsplit lane-steps (non-literal band lookups). Literal bands use no lane.
Usage: python3 split.py ID ...  (prints per-X pooled waste for G=1,2 and W=1,2, seeds and duplicate steps)"""
import sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/simd-realisation")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import bal, drain, blocks as B  # noqa: E402


def band_table(b, T):
    R = T["R"]
    rows = np.flatnonzero(R)
    m = len(rows)
    cont = np.zeros(m, bool); cont[1:] = rows[1:] == rows[:-1] + 1
    comp_of_row = np.cumsum(~cont) - 1
    cstart = np.flatnonzero(~cont)                       # index of each component's first row
    cend = np.append(cstart[1:], m)
    compb, w = drain.bands_by_component(b, T)
    # band start indices: recompute via the same glue law (bands_by_component returns them in row order)
    # bands are in row order, so the k-th band start index is found by cumulative widths: rebuild from comp ids
    return rows, comp_of_row, cstart, cend, compb, w


def bands_with_starts(b, T):
    """Return band start indices (into the R-row list), word lengths, component ids, component bounds."""
    R = T["R"]; pidx, ptype, pdelta = T["pidx"], T["ptype"], T["pdelta"]
    rows = np.flatnonzero(R); m = len(rows)
    cont = np.zeros(m, bool); cont[1:] = rows[1:] == rows[:-1] + 1
    comp = np.cumsum(~cont) - 1
    y = rows.copy(); alive = np.ones(m, bool); glued = cont.copy(); steps = np.zeros(m, np.int64)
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
    cstart = np.flatnonzero(~cont); cend = np.append(cstart[1:], m)
    return bs, steps[bs] + 1, comp[bs], cstart, cend


def jobs_for(bs, w, bc, cstart, cend, X, nodup=False):
    lane_w = np.where(w > 1, w, 0)
    jobs = []; seeds = 0; dup = 0
    for c in range(len(cstart)):
        lo, hi = np.searchsorted(bc, c, "left"), np.searchsorted(bc, c, "right")
        if lo == hi:
            continue
        c0, c1 = cstart[c], cend[c]
        if X is None or c1 - c0 <= X:
            jobs.append(int(lane_w[lo:hi].sum())); continue
        sd = np.arange(c0, c1, X)
        cuts = np.searchsorted(bs[lo:hi], sd, "left") + lo        # first band starting at/after each seed
        for j in range(len(sd)):
            a = cuts[j]; z = cuts[j + 1] if j + 1 < len(sd) else hi
            wk = int(lane_w[a:z].sum())
            if j > 0:
                seeds += 1
                k = np.searchsorted(bs[lo:hi], sd[j], "right") - 1 + lo   # band containing seed
                if bs[k] < sd[j] and not nodup:
                    wk += int(lane_w[k]); dup += int(lane_w[k])
            if wk:
                jobs.append(wk)
    return jobs, seeds, dup


def sched(block_jobs, G, W):
    lanes = 8 * G
    jobs = [(k, x) for k, js in enumerate(block_jobs) for x in js]
    left = np.array([len(js) for js in block_jobs])
    cur = [None] * lanes; rem = np.zeros(lanes, np.int64); q = 0; oldest = 0; paid = 0
    while oldest < len(left) and left[oldest] == 0:
        oldest += 1
    while True:
        for l in range(lanes):
            if cur[l] is None and q < len(jobs) and jobs[q][0] < oldest + W:
                cur[l] = jobs[q][0]; rem[l] = jobs[q][1]; q += 1
        busy = [l for l in range(lanes) if cur[l] is not None]
        if not busy:
            break
        dt = int(min(rem[l] for l in busy))
        paid += dt * 8 * len({l // 8 for l in busy})
        for l in busy:
            rem[l] -= dt
            if rem[l] == 0:
                left[cur[l]] -= 1; cur[l] = None
        while oldest < len(left) and left[oldest] == 0:
            oldest += 1
    return paid


if __name__ == "__main__":
    ids = [int(a) for a in sys.argv[1:]]
    per = []
    for i in ids:
        b = B.load(i); T = bal.piece_table(b)
        per.append(bands_with_starts(b, T))
    useful = sum(int(np.where(w > 1, w, 0).sum()) for _, w, _, _, _ in per)
    maxw = max(int(w.max()) for _, w, _, _, _ in per)
    print(f"blocks {ids} useful lane-steps {useful:,} longest single band {maxw}")
    nodup = len(sys.argv) > 1 and False
    for X, nd in [(None, False), (256, False), (64, False), (32, False), (16, False), (256, True), (64, True), (32, True), (16, True), (8, True)]:
        bj = []; S = D = 0
        for bs, w, bc, cs, ce in per:
            js, s, d = jobs_for(bs, w, bc, cs, ce, X, nd); bj.append(js); S += s; D += d
        res = []
        for G in (1, 2):
            for W in (1, 2):
                p = sched(bj, G, W); res.append(f"G{G}W{W} waste {p/useful-1:.3f}")
        print(f"X={X} {'published-start (no dup)' if nd else 'dup'}: seeds {S:,} dup steps {D:,} ({D/useful:.3%}) | " + " | ".join(res), flush=True)
