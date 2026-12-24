"""P8 screen 2: F-piece table size and move-structure scan length per forward-simulation step.
F-pieces: images LF(strip) of thick fragments, and maximal LF(R) blocks within a bucket.
A step from thick row z (in fragment s as an L-row) starts at pidx(pos_s) and scans to pidx(z)."""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

def run(i, limit=16):
    b = B.load(i); n = b.n
    sa = b.sa.astype(np.int64); isa = b.isa(); L = b.L; lf = b.lf()
    st, ln, ch = b.runs()
    R = b.open_retained(limit)
    # thick fragments (split at p): label rows of thick runs by fragment id
    thick = ~R
    fstart = np.flatnonzero(thick & ~np.concatenate(([False], thick[:-1])) | (thick & np.concatenate(([False], (L[1:] != L[:-1])))))
    frag = np.full(n, -1, np.int64)
    fid = np.cumsum(np.isin(np.arange(n), fstart)) - 1
    frag[thick] = fid[thick]
    # F-side label: lab[LF(x)] = frag[x]
    lab = np.empty(n, np.int64); lab[lf] = frag
    F = np.sort(L, kind='stable')
    newp = np.ones(n, bool)
    newp[1:] = (lab[1:] != lab[:-1]) | (F[1:] != F[:-1])
    pstart = np.flatnonzero(newp)
    pidx = np.cumsum(newp) - 1
    # band-start paths (maximal G-bands), as in band_sim.py
    rowsR = np.flatnonzero(R); m = len(rowsR)
    tR = sa[rowsR]; pos = np.sort(tR)
    k = np.searchsorted(pos, tR, side='right')
    nxt = np.where(k < m, pos[np.minimum(k, m - 1)], pos[0] + n)
    w = nxt - tR
    head = np.zeros(n, bool); head[st] = True
    Ht = head[isa].astype(np.int64); CH = np.concatenate(([0], np.cumsum(np.concatenate((Ht, Ht)))))
    a, a2 = rowsR[:-1], rowsR[1:]
    same = (a2 == a + 1) & (w[:-1] == w[1:]) & ((CH[tR[1:] + w[1:]] - CH[tR[1:] + 1]) == 0) & (F[a] == F[a2])
    bst = np.concatenate(([True], ~same))
    t0 = tR[bst]; ws = w[bst]
    # all path rows z_j = isa[t0+j], j = 1..w-1 (thick rows)
    tot = int((ws - 1).sum())
    rep = np.repeat(np.arange(len(ws)), ws - 1)
    off = np.arange(tot) - np.repeat(np.cumsum(ws - 1) - (ws - 1), ws - 1) + 1
    z = isa[(t0[rep] + off) % n]
    assert (frag[z] >= 0).all()
    fpos = np.empty(fid.max() + 1, np.int64); fpos[:] = -1
    fpos[fid[fstart]] = fstart
    sc = pidx[z] - pidx[fpos[frag[z]]]
    h = np.bincount(np.minimum(sc, 9), minlength=10)
    return dict(block=i, limit=limit, n=n, m=m, fpieces=int(len(pstart)), frags=int(len(fstart)), steps=tot,
                scan_hist_0to8_9plus=h.tolist(), scan_mean=float(sc.mean()), scan_max=int(sc.max()),
                frag_overlap_mean=float(np.mean(pidx[np.minimum(fstart + np.diff(np.append(fstart, n)) - 1, n - 1)] - pidx[fstart])))

if __name__ == '__main__':
    for a in sys.argv[1:]:
        print(json.dumps(run(int(a))), flush=True)
