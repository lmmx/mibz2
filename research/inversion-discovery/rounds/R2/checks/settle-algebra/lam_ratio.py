"""Per-LAM ratio (Open LONG entries / content-distinct kept words, and bytes) on the 12 map blocks; used to scale
the candidate's 233-block content-distinct precompute counts to dictionary entries for the LAM sweep."""
import json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
LAMS = (16, 24, 32, 48, 64)
tot = {l: [0, 0, 0, 0] for l in LAMS}
for i in (47, 120, 194, 85, 5, 41, 359, 367, 305, 321, 399, 387):
    b = B.load(i); n = b.n; T = b.T; Tb = T.tobytes()
    mask = b.open_retained(16); rows, t, lens = b.tour(mask); m = len(t)
    sa = b.sa.astype(np.int64); isa = b.isa(); st, ln, _ = b.runs()
    rowsR = np.flatnonzero(mask); tR = sa[rowsR]; vis = np.sort(tR)
    k = np.searchsorted(vis, tR, side="right"); nxt = np.where(k < m, vis[np.minimum(k, m - 1)], vis[0] + n); w = nxt - tR
    head = np.zeros(n, bool); head[st] = True; Ht = head[isa].astype(np.int64)
    CH = np.concatenate(([0], np.cumsum(np.concatenate((Ht, Ht))))); F = np.sort(b.L, kind="stable")
    a_, a2 = rowsR[:-1], rowsR[1:]; same = (a2 == a_ + 1) & (w[:-1] == w[1:]) & ((CH[tR[1:] + w[1:]] - CH[tR[1:] + 1]) == 0) & (F[a_] == F[a2])
    bs = np.concatenate(([True], ~same)); bw = w[bs]
    q = np.zeros(n, bool); q[:n-3] = (T[:n-3] == T[1:n-2]) & (T[1:n-2] == T[2:n-1]) & (T[2:n-1] == T[3:])
    cq = np.concatenate(([0], np.cumsum(q))); noninert = (cq[np.maximum(t, t + lens - 3)] - cq[t]) > 0
    for lam in LAMS:
        sel = bw > lam
        kept = (lens > lam) & ~noninert
        cont = set(Tb[a:a + l] for a, l in zip(t[kept].tolist(), lens[kept].tolist()))
        tot[lam][0] += int(sel.sum()); tot[lam][1] += int(bw[sel].sum())
        tot[lam][2] += len(cont); tot[lam][3] += sum(len(x) for x in cont)
for lam in LAMS:
    e, eb, c, cb = tot[lam]
    print(json.dumps(dict(lam=lam, entries=e, entry_bytes=eb, content=c, content_bytes=cb, r_entries=round(e / c, 4), r_bytes=round(eb / cb, 4))))
