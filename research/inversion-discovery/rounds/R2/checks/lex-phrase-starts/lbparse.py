"""Escape test: parse with certified-free LOWER BOUNDS on lcp (no lam refinement). ANALYSIS: sa/lcp only to build/check."""
import json, sys, time
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R2/lex-phrase-starts")
import blocks as B
from census import lex_parse, sparse_min, rmq

def parse_lb(LBP, n):
    st = 0; i = 0; lit = 0; P = LBP.tolist()
    while i < n:
        st += 1; l = min(P[i], n - i)
        if l <= 0: lit += 1
        i += l if l > 1 else 1
    return st, lit

for bid in map(int, sys.argv[1:]):
    t0 = time.time(); b = B.load(bid); n = b.n
    sa = b.sa.astype(np.int64); lcp = b.lcp.astype(np.int64); isa = b.isa()
    st, ln, by = b.runs(); r = len(st)
    run_of_row = np.repeat(np.arange(r), ln)
    hpos = np.sort(sa[st]); dlen = np.diff(np.append(hpos, hpos[0] + n))
    krow = isa[hpos]; k1 = np.roll(krow, -1)
    o = np.lexsort((st, by)); prev_tail = np.full(r, -1, np.int64)
    same = by[o][1:] == by[o][:-1]
    prev_tail[o[1:][same]] = (st[o[:-1]] + ln[o[:-1]] - 1)[same]
    pc = prev_tail[run_of_row[k1]]; has = pc >= 0
    zero = lcp == 0
    # iterate head-level lower bounds; non-head non-Z rows >= 1 ; Z rows 0
    LBh = dlen - 1 + 0  # start: d-1
    out = {}
    for it in range(6):
        row = np.where(zero, 0, 1).astype(np.int64)
        row[krow] = np.maximum(row[krow], LBh)
        lv = sparse_min(row)
        mu = np.zeros(len(hpos), np.int64)
        mu[has] = rmq(lv, pc[has] + 1, k1[has])
        new = dlen - 1 + has * (1 + mu)
        assert (new <= lcp[krow]).all()
        LBh = np.maximum(LBh, new)
        if it in (0, 5):
            # position-level PLCP lower bound: LBh(g) - offset
            g = np.searchsorted(hpos, np.arange(n), side="right") - 1
            off = np.arange(n) - np.where(g >= 0, hpos[np.maximum(g, 0)], hpos[-1] - n)
            LBP = LBh[g] - off
            assert (LBP <= lcp[isa]).all()
            P, lit = parse_lb(LBP, n)
            out[f"P_it{it}"] = P; out[f"lit_it{it}"] = lit
            out[f"exact_heads_it{it}"] = int((LBh == lcp[krow]).sum())
    v = len(lex_parse(lcp[isa], n))
    print(json.dumps(dict(id=bid, n=n, r=r, v=v, **out, secs=round(time.time()-t0,1))), flush=True)
