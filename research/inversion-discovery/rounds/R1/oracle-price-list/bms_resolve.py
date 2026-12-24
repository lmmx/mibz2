#!/usr/bin/env python3
"""Left-to-right resolution of the bidirectional parses: r(j) = first element of j's source chain that is
earlier than j or explicit (explicit bytes are written up front). T[j] = T[r(j)], so the pieces where
r(j+1) = r(j) + 1 form a valid one-pass copy parse; its piece count is >= the LZ factorisation's z (greedy
LZ77 is optimal among left-to-right copy parses). ANALYSIS ONLY. -> out/bms_resolve.jsonl"""
import json, os, sys
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/map/census-text')
import blocks as B  # noqa: E402
import ct  # noqa: E402
from census import hist_lc_dc  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))


def resolve(st, ln, q, ex, n, T):
    pidx = np.repeat(np.arange(len(st)), ln)
    pos = np.arange(n, dtype=np.int64)
    src = np.where(q[pidx] >= 0, (q[pidx] + pos - st[pidx]) % n, pos)
    src[ex] = pos[ex]
    cur = src.copy()
    act = np.flatnonzero((cur > pos) & ~ex[cur])
    it = 0
    while len(act) and it < 200000:
        cur[act] = src[cur[act]]
        act = act[(cur[act] > act) & ~ex[cur[act]]]
        it += 1
    assert len(act) == 0
    assert (T[cur] == T).all()
    lit = ex | (cur == pos)
    brk = np.ones(n, bool)
    brk[1:] = (cur[1:] != cur[:-1] + 1) | lit[1:] | lit[:-1]
    s = np.flatnonzero(brk)
    l = np.diff(np.append(s, n))
    cp = ~lit[s]
    d = np.where(cur[s] < s, s - cur[s], 1 << 30)  # explicit forward sources: L3 class
    h, exc = hist_lc_dc(l[cp], d[cp])
    return dict(pieces=int(len(s)), copies=int(cp.sum()), literals=int((~cp).sum()), iters=it, hist=h, long_excess=exc)


with open(os.path.join(HERE, 'out', 'bms_resolve.jsonl'), 'a') as f:
    for a in sys.argv[1:]:
        b = B.load(int(a)); n = b.n; isa = b.isa(); sa64 = b.sa.astype(np.int64)
        lst, lln = ct.lex_parse(b.sa, b.lcp, isa)
        lrow = isa[lst]
        llit = (lrow == 0) | (b.lcp[lrow] == 0)
        lq = np.where(llit, -1, sa64[np.maximum(lrow - 1, 0)])
        lex = np.zeros(n, bool); lex[lst[llit]] = True
        rst, _, _ = b.runs()
        pst = np.unique(np.append(sa64[rst], 0)); pln = np.diff(np.append(pst, n))
        prow = isa[pst]; pq = np.where(prow > 0, sa64[np.maximum(prow - 1, 0)], -1)
        C = b.C(); fh = np.zeros(n, bool); fh[np.unique(C[np.bincount(b.L, minlength=256)[:256] > 0])] = True
        pex = fh[isa[np.arange(n)]]
        o = dict(id=int(a), n=n, lex=resolve(lst, lln, lq, lex, n, b.T), phi=resolve(pst, pln, pq, pex, n, b.T))
        f.write(json.dumps(o) + '\n'); f.flush()
        print(o['id'], 'lex pieces', o['lex']['pieces'], 'iters', o['lex']['iters'], '| phi pieces', o['phi']['pieces'], 'iters', o['phi']['iters'], flush=True)
