"""R4 offset-rule-visits, part 4: RIF families measured with one function measure(Y).

Families (all bookkeeping-free; the chase is Open's, it just meets fewer rows):
  static(Wmin): F = rows of units (maximal D-runs of fusable pairs) of width >= Wmin, Y = succ(F) - {mark}.
  adapt(g):     the static(2) interval walk truncated where the strand interval narrows below g:
                Y = rows of glued intervals of width >= g (widths never grow along a chain, so the cut is final).
measure(Y): removed visits, heads (kept rows whose successor is removed), interval-walk events (glued intervals
over all depths), removed rows walked, code groups (maximal D-runs of heads with an equal composite word),
flat composite bytes (16 B per inline group), word-class changes, near-reuse of removed visits (link line touched
within the previous 4096 visits), selected units (range sets), twin pairs (C2 lookups), literal share of removed.

usage: python3 rif3.py ID [ID ...]
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R4/offset-rule-visits")
import common as C  # noqa: E402
from rif import runs_of_true, reuse_gap  # noqa: E402

B = C.B


def walk(Ym, succ, pred, m):
    """interval walk from the heads: returns depth, glued, list of (start rows, widths) per event"""
    heads = np.flatnonzero(~Ym & Ym[succ])
    depth = np.full(m, -1, np.int64)
    depth[heads] = 0
    glued = np.zeros(m, bool)
    fr = heads
    k = 0
    ev_start, ev_w = [], []
    while len(fr):
        k += 1
        nx = succ[fr]
        nx = nx[Ym[nx]]
        if not len(nx):
            break
        depth[nx] = k
        y = np.sort(nx)
        g = np.zeros(len(y), bool)
        ok = y >= 1
        yy = y[ok]
        q = yy - 1
        cond = Ym[q] & (depth[q] == k) & (pred[q] == pred[yy] - 1)
        if k >= 2:
            cond &= glued[pred[yy]]
        g[ok] = cond
        glued[y] = g
        s_idx = np.flatnonzero(~g)
        ev_start.append(y[s_idx])
        ev_w.append(np.diff(np.append(s_idx, len(y))))
        fr = y
    if ev_w:
        return heads, depth, np.concatenate(ev_start), np.concatenate(ev_w), k
    return heads, depth, np.zeros(0, np.int64), np.zeros(0, np.int64), 0


def measure(Ym, Tr, lc, gap_all, b):
    m, succ, ell = Tr.m, Tr.succ, Tr.ell
    pred = np.empty(m, np.int64)
    pred[succ] = np.arange(m)
    heads, depth, es, ew, kmax = walk(Ym, succ, pred, m)
    keep_t = ~Ym[Tr.trk]
    kt = np.flatnonzero(keep_t)
    tk = Tr.t[Tr.trk[kt]]
    ell_s = np.diff(np.append(tk, b.n))
    merged = np.diff(np.append(kt, m))
    a_k = Tr.trk[kt]
    fused = merged > 1
    ellD = np.zeros(m, np.int64)
    ellD[a_k] = ell_s
    fusD = np.zeros(m, bool)
    fusD[a_k[fused]] = True
    same = fusD[:-1] & fusD[1:] & (ellD[:-1] == ellD[1:]) & (lc >= ellD[:-1])
    first = fusD.copy()
    first[1:] &= ~same
    gl = ellD[first]
    rem_t = np.flatnonzero(~keep_t)
    removed = int(Ym.sum())
    lit_removed = int((ell[Ym] == 1).sum())
    return dict(removed=removed, heads=len(heads), events=int(len(ew)), max_depth=int(kmax),
                groups=int(first.sum()), groups_long=int((gl > 16).sum()),
                dict_bytes=int(gl[gl > 16].sum() + 16 * (gl <= 16).sum()),
                long_after=int((ell_s > 16).sum()), lit_removed=lit_removed,
                near_removed=int((gap_all[rem_t] <= 4096).sum()),
                event_w_mean=round(float(ew.mean()), 3) if len(ew) else 0.0)


def analyse(i):
    t0 = time.time()
    b = B.load(i)
    Tr = C.Tour(b)
    m, succ, ell, dp = Tr.m, Tr.succ, Tr.ell, Tr.dp
    pred = np.empty(m, np.int64)
    pred[succ] = np.arange(m)
    lc = Tr.lcp_adj()
    eqw = (ell[:-1] == ell[1:]) & (lc >= ell[:-1])
    tw = (succ[1:] == succ[:-1] + 1) & eqw
    f2 = tw & (succ[:-1] < m - 1) & eqw[np.minimum(succ[:-1], m - 2)]
    us, ul = runs_of_true(f2)
    uw = ul + 1
    gap_all = reuse_gap(Tr.trk // 16)
    ts_, tl_ = runs_of_true(tw)                                     # twin runs (P_1 pieces of width >= 2)
    twrun = {str(w): [int((tl_ + 1 >= w).sum()), int((tl_ + 1)[tl_ + 1 >= w].sum())] for w in (2, 3, 4, 6, 8, 12)}
    rec = dict(id=i, n=b.n, m=m, twins=int(tw.sum()), f2=int(f2.sum()), units=len(us), twin_runs=twrun,
               base_long=int((ell > 16).sum()), base_lit=int((ell == 1).sum()),
               near_all=int((gap_all <= 4096).sum()))
    fam = {}

    def static_Y(wmin):
        sel = uw >= wmin
        st, ln = us[sel], uw[sel]
        Fm = np.zeros(m, bool)
        Fm[np.repeat(st, ln) + (np.arange(ln.sum()) - np.repeat(np.cumsum(ln) - ln, ln))] = True
        Ym = np.zeros(m, bool)
        Ym[succ[Fm]] = True
        Ym[dp] = False
        return Ym, int(sel.sum())

    for wmin in (2, 3, 4, 6, 8, 12):
        Ym, nunits = static_Y(wmin)
        r = measure(Ym, Tr, lc, gap_all, b)
        r["units_sel"] = nunits
        fam[f"static{wmin}"] = r
    # adaptive: truncate the static(2) walk where intervals narrow below g
    Y2, _ = static_Y(2)
    heads, depth, es, ew, _ = walk(Y2, succ, pred, m)
    for g in (2, 3, 4, 6, 8):
        sel = ew >= g
        Ym = np.zeros(m, bool)
        st, ln = es[sel], ew[sel]
        if len(st):
            Ym[np.repeat(st, ln) + (np.arange(ln.sum()) - np.repeat(np.cumsum(ln) - ln, ln))] = True
        Ym[dp] = False
        r = measure(Ym, Tr, lc, gap_all, b)
        r["units_sel"] = int((uw >= g).sum())
        fam[f"adapt{g}"] = r
    rec["fam"] = fam
    rec["secs"] = round(time.time() - t0, 1)
    return rec


if __name__ == "__main__":
    for i in map(int, sys.argv[1:]):
        print(json.dumps(analyse(i)), flush=True)
