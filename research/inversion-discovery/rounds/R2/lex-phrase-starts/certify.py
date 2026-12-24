"""Route I lambda obligations with certification (ANALYSIS ONLY; oracles sa, lcp).

L3: for a head k with Phi-successor head k1 (next head in text order) and pc = pc(k1) >= 0,
    lcp[k] = d(k) - 1 + 1 + lam(k1),  lam(k1) = min lcp over rows (pc, k1] = runs ja..jb (whole runs ja..jb-1, plus row k1).
To evaluate lam(k1) = m exactly an algorithm must (a) know the value at an argmin exactly and (b) certify every other row
in the range >= m.  Free certificates: a head y has lcp[y] >= d(y) - 1 (positions known after the boundary tour); every
row that is not an F-bucket start has lcp >= 1.  Hence obligations:
  heads y in the range with d(y) - 1 < m   -> y needs its own lam (recursion; y joins the closure);
  runs of width >= 2 wholly inside the range, when m >= 2 -> one interior lower bound mu(run) (rows u+1..w; via the
                                                              LF-image interval: one range-min), counted once per run.
Closure: start from the needed heads (heads of stretches holding a lex phrase start), iterate to a fixed point.
usage: python3 certify.py ID ..."""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R2/lex-phrase-starts")
import blocks as B  # noqa: E402
from census import lex_parse, sparse_min, rmq  # noqa: E402


def range_chmax(nrun, a, b, val):
    """M[j] = max val over intervals [a, b] (run indices, inclusive) containing j; -1 if none (sparse-table push-down)"""
    if nrun == 0:
        return np.zeros(0, np.int64)
    LOG = max(1, int(np.floor(np.log2(nrun))) + 1)
    T = [np.full(nrun, -1, np.int64) for _ in range(LOG)]
    ok = b >= a
    a, b, val = a[ok], b[ok], val[ok]
    ln = b - a + 1
    j = np.floor(np.log2(ln)).astype(np.int64)
    for jj in np.unique(j):
        m = j == jj
        np.maximum.at(T[jj], a[m], val[m])
        np.maximum.at(T[jj], b[m] - (1 << jj) + 1, val[m])
    for jj in range(LOG - 1, 0, -1):
        h = 1 << (jj - 1)
        T[jj - 1] = np.maximum(T[jj - 1], T[jj])
        T[jj - 1][h:] = np.maximum(T[jj - 1][h:], T[jj][:nrun - h])
    return T[0]


for bid in map(int, sys.argv[1:]):
    t0 = time.time()
    b = B.load(bid)
    n = b.n
    sa = b.sa.astype(np.int64)
    lcp = b.lcp.astype(np.int64)
    isa = b.isa()
    st, ln, by = b.runs()
    r = len(st)
    run_of_row = np.repeat(np.arange(r), ln)
    hpos = np.sort(sa[st])
    dlen = np.diff(np.append(hpos, hpos[0] + n))
    krow = isa[hpos]                           # head rows in text order
    k1 = np.roll(krow, -1)
    o = np.lexsort((st, by))
    prev_tail = np.full(r, -1, np.int64)
    same = by[o][1:] == by[o][:-1]
    prev_tail[o[1:][same]] = (st[o[:-1]] + ln[o[:-1]] - 1)[same]
    pc = prev_tail[run_of_row[k1]]
    has = pc >= 0
    lam = np.full(len(hpos), -1, np.int64)
    lv = sparse_min(lcp)
    lam[has] = rmq(lv, pc[has] + 1, k1[has])
    del lv
    # per stretch (text index i): range in run indices ja..jb (jb = run of k1)
    ja = np.where(has, run_of_row[np.maximum(pc, 0)] + 1, 0)
    jb = run_of_row[k1]
    # d per head, indexed by run index of the head row
    # free lower bound per head (rank-space flags + positions): d - 1 + [pc(k1) exists] * (1 + [no F-bucket start in (pc, k1]])
    zrow = np.flatnonzero(lcp == 0)                     # F-bucket starts (and row 0)
    zc = np.zeros(n + 1, np.int64)
    zc[zrow + 1] = 1
    zc = np.cumsum(zc)                                  # zc[x] = number of lcp-0 rows < x
    nz = np.zeros(len(hpos), bool)
    nz[has] = (zc[k1[has] + 1] - zc[pc[has] + 1]) == 0  # no lcp-0 row in (pc, k1]
    lb = dlen - 1 + has * (1 + nz)
    d_run = np.zeros(r, np.int64)
    d_run[run_of_row[krow]] = lb + 1                    # so that "M > d_run - 1" reads "M > lb"
    stretch_of_run = np.zeros(r, np.int64)
    stretch_of_run[run_of_row[krow]] = np.arange(len(hpos))
    PL = lcp[isa]
    S = lex_parse(PL, n)
    sidx = np.searchsorted(hpos, S, side="right") - 1
    sidx = np.where(sidx >= 0, sidx, len(hpos) - 1)
    need = np.unique(sidx)
    inC = np.zeros(len(hpos), bool)
    inC[need] = True
    frontier = need
    rounds = 0
    while len(frontier):
        rounds += 1
        cur = np.flatnonzero(inC & has)
        M = range_chmax(r, ja[cur], jb[cur], lam[cur])      # strongest demand on each run's head row
        # heads (run index j) whose free lower bound d - 1 is below the demand need refinement
        bad_runs = np.flatnonzero(M > d_run - 1)
        cand = stretch_of_run[bad_runs]
        cand = cand[~inC[cand]]
        inC[cand] = True
        frontier = cand
        if rounds > 200:
            break
    cur = np.flatnonzero(inC & has)
    Mh = range_chmax(r, ja[cur], jb[cur], lam[cur])
    # interior obligations: whole runs ja..jb-1 of width >= 2, demand m >= 2
    sel = cur[lam[cur] >= 2]
    Mi = range_chmax(r, ja[sel], jb[sel] - 1, lam[sel])
    interior_runs = int(((Mi >= 2) & (ln >= 2)).sum())
    # true interior minima (oracle) vs demand: how many interior certificates FAIL (interior attains below demand)
    imin = np.full(r, 1 << 40, np.int64)
    w2 = np.flatnonzero(ln >= 2)
    lvx = sparse_min(lcp)
    imin[w2] = rmq(lvx, st[w2] + 1, st[w2] + ln[w2] - 1)
    del lvx
    rec = dict(id=bid, n=n, r=r, lb_exact=int((lb == lcp[krow]).sum()), needed=int(len(need)), closure=int(inC.sum()), closure_rounds=rounds,
               heads_demanded=int((Mh >= 0).sum()), heads_demand_gt_free=int((Mh > d_run - 1).sum()),
               runs_w2=int(len(w2)), interior_obligations=interior_runs,
               interior_cert_fail=int(((Mi >= 2) & (ln >= 2) & (imin < Mi)).sum()),
               range_runs_closure=int((jb[cur] - ja[cur] + 1).sum()), secs=round(time.time() - t0, 1))
    print(json.dumps(rec), flush=True)
