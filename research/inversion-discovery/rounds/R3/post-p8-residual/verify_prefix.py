"""Explicit check of the prefix-reuse identity and counts (oracle sa/isa for checking only).
For every consecutive band pair (B, B') in row order with shift g = x' - x_last(B), reuse r = number of leading
steps i = 1..r taken from B's cached path:
  (a) psi^i(x') == psi^i(x_last) + g             for i = 1..r      (rows reused exactly)
  (b) F[psi^i(x')] == F[psi^i(x_last)]            for i = 0..r-1    (word bytes reused exactly)
  (c) psi^i(x') is not retained                   for i = 1..r, i < w'  (no band end inside the reused prefix)
  (d) r <= w_B - 1 (cached path suffices) and r <= w' - 1; tightness: if r < min(w'-1, w_B-1) then (a) fails at r+1
Cap: r = min(j*-1, w'-1, w_B-1) with j* = first step with an L-run head in (P_i, P_i+g] or p in (P_i, P_i+g]."""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

def run(bid, limit=16):
    b = B.load(bid); n = b.n
    sa = b.sa.astype(np.int64); isa = b.isa(); L = b.L
    st, ln, ch = b.runs()
    R = b.open_retained(limit)
    rowsR = np.flatnonzero(R); m = len(rowsR)
    tR = sa[rowsR]; pos = np.sort(tR)
    k = np.searchsorted(pos, tR, side='right')
    nxt = np.where(k < m, pos[np.minimum(k, m - 1)], pos[0] + n)
    w = nxt - tR
    head = np.zeros(n, bool); head[st] = True
    Ht = head[isa].astype(np.int64)
    CH = np.concatenate(([0], np.cumsum(np.concatenate((Ht, Ht)))))
    F = np.sort(L, kind='stable')
    a, a2 = rowsR[:-1], rowsR[1:]
    same = (a2 == a + 1) & (w[:-1] == w[1:]) & ((CH[tR[1:] + w[1:]] - CH[tR[1:] + 1]) == 0) & (F[a] == F[a2])
    bst = np.flatnonzero(np.concatenate(([True], ~same)))
    bend = np.append(bst[1:], m) - 1
    x0 = rowsR[bst]; wB = w[bst]
    xl = rowsR[bend[:-1]]; xp = x0[1:]; g = xp - xl; wn = wB[1:]; wprev = wB[:-1]
    tl = sa[xl]; tp = sa[xp]
    HR = np.concatenate(([0], np.cumsum(head.astype(np.int64))))
    prim = int(b.p)
    cap = np.minimum(wn - 1, wprev - 1)
    r = np.zeros(len(xp), np.int64)
    active = np.flatnonzero(cap > 0); i = 1
    while len(active):
        P = isa[(tl[active] + i) % n]; hi = P + g[active]
        bad = (hi >= n)
        hic = np.minimum(hi, n - 1)
        bad |= (HR[hic + 1] - HR[P + 1]) > 0
        if prim is not None:
            bad |= (prim > P) & (prim <= hic)
        good = active[~bad]
        r[good] = i
        active = good[i < cap[good]]
        i += 1
    # explicit checks
    idx = np.repeat(np.arange(len(xp)), r); off = np.arange(r.sum()) - np.repeat(np.cumsum(r) - r, r) + 1
    Pn = isa[(tp[idx] + off) % n]; Po = isa[(tl[idx] + off) % n]
    ok_a = bool(np.all(Pn == Po + g[idx]))
    Fn = F[isa[(tp[idx] + off - 1) % n]]; Fo = F[isa[(tl[idx] + off - 1) % n]]
    ok_b = bool(np.all(Fn == Fo))
    ok_c = bool(np.all(~R[Pn] | (off == wn[idx])))
    # tightness: where r < cap, step r+1 is not a rigid shift
    t = np.flatnonzero(r < cap)
    P1n = isa[(tp[t] + r[t] + 1) % n]; P1o = isa[(tl[t] + r[t] + 1) % n]
    tight = float(np.mean(P1n != P1o + g[t])) if len(t) else 1.0
    steps0 = int((wB - 1).sum()); own = int((wB[0] - 1) + ((wn - 1) - r).sum())
    return dict(block=bid, n=int(n), m=int(m), bands=int(len(bst)), steps_p8=steps0, steps_own=own,
                ratio=own / max(steps0, 1), reused=int(r.sum()), bands_with_reuse=int((r > 0).sum()),
                bands_full_reuse=int(((wn - 1) == r).sum() - ((wn - 1) == 0).sum()),
                ok_rows=ok_a, ok_bytes=ok_b, ok_no_end_inside=ok_c, tight_frac=tight,
                primary_known=prim is not None)

if __name__ == '__main__':
    for a in sys.argv[1:]:
        print(json.dumps(run(int(a))), flush=True)
