"""Exactness check of the strand constructor + starts-only copy consumer (byte-level reconstruction).

The constructor walks each strand from its start pair on psiR (NOT on the tour): lam_s, bytes_s and the end
row come from the walk alone. The consumer follows the tour from p; a chased visit spells its word (the
oracle word T[t, t+l) stands in for Open's band-code spelling); at a strand-orbit START whose partner orbit
was entered earlier by a chased visit (record = output offset), it copies bytes_s bytes from the partner's
offset (forward, overlap-safe) and resumes at the constructor's end row (lower: end, upper: end + 1); the
check asserts that this row is the tour's next row, and at the end that the output equals T.
Usage: python3 check.py [ids...]
"""
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402


def run(i, lmin=1):
    b = B.load(i)
    n = b.n
    mask = b.open_retained()
    R = np.flatnonzero(mask)
    m = len(R)
    rank_of = np.full(n, -1, np.int64)
    rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask)
    trk = rank_of[tr]
    jof = np.empty(m, np.int64)
    jof[trk] = np.arange(m)
    ell = tl[jof]
    psiR = trk[(jof + 1) % m]
    prev = trk[(jof - 1) % m]
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)
    twin = np.zeros(m, bool)
    twin[: m - 1] = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1]) & (psiR[1:] == psiR[:-1] + 1)
    predtw = np.zeros(m, bool)
    ok = prev < m - 1
    predtw[ok] = twin[prev[ok]]
    start = twin & ~predtw
    # constructor: walk every strand on psiR
    st = np.flatnonzero(start)
    lam = {}
    byt = {}
    end = {}
    for a0 in st.tolist():
        a = a0
        k = 0
        s = 0
        while twin[a]:
            s += int(ell[a])
            a = int(psiR[a])
            k += 1
        lam[a0], byt[a0], end[a0] = k, s, a
    # consumer
    T = b.T
    out = np.zeros(n, np.uint8)
    rec = {}
    pos = 0
    j = 0
    copies = saved = 0
    t = 0
    while j < m:
        y = int(trk[j])
        done = False
        cands = []
        if start[y]:
            cands.append((y, 0))  # lower orbit start of strand y
        if y >= 1 and start[y - 1]:
            cands.append((y - 1, 1))  # upper orbit start of strand y-1
        best = None
        for a0, side in cands:
            if a0 in rec and lam[a0] >= lmin and (best is None or lam[a0] > lam[best[0]]):
                best = (a0, side)
        if best is not None:
            a0, side = best
            src = rec[a0]
            L = byt[a0]
            for q in range(L):  # forward overlap-safe copy
                out[pos + q] = out[src + q]
            pos += L
            j += lam[a0]
            copies += 1
            saved += lam[a0]
            nxt = end[a0] + side
            assert j < m and int(trk[j]) == nxt, (i, j, nxt)
            continue
        for a0, side in cands:
            if a0 not in rec:
                rec[a0] = pos
        l = int(tl[j])
        tj = int(tt[j])
        out[pos : pos + l] = T[tj : tj + l]
        pos += l
        j += 1
    assert pos == n
    eq = bool((out == T).all())
    print(f"block {i} m {m} strands {len(st)} copies {copies} saved {saved} ({saved/m:.4f} m) output==T {eq}")
    return eq


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1:]] or [47, 5, 1]
    assert all(run(i) for i in ids)
    assert all(run(i, lmin=4) for i in ids[:1])
    print("ALL EXACT")
