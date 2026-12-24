"""Source distance of tour-level translated copies (TLZ_R, |d| <= 16): bytes back in the output from the copy
target to its source (t_target - t_source), and the one-literal-per-piece law.  ANALYSIS ONLY.
usage: python3 tlz_srcdist.py ID [ID ...]"""
import sys, json
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R1/compressed-permutation-ops')
import numpy as np
import blocks as B
from segments import run_from

tot = dict(copies=0, le32k=0, le256k=0, le2m=0, bytes=0, bytes_le256k=0, lits=0, P1=0, first_visits=0)
for i in map(int, sys.argv[1:]):
    b = B.load(i); n = b.n
    sa = b.sa.astype(np.int64)
    R = np.flatnonzero(b.open_retained()).astype(np.int64); m = len(R)
    tR = sa[R]; o = np.argsort(tR, kind='stable')
    tpos = np.empty(m, np.int64); tpos[o] = np.arange(m)
    psiR = np.empty(m, np.int64); psiR[o] = np.roll(o, -1)
    l = (tR[psiR] - tR) % n; l[l == 0] = n
    lcpR = np.minimum.reduceat(np.append(b.lcp.astype(np.int64), 0), R + 1)[:m - 1]
    ar = np.arange(m)
    Lmax = np.zeros(m, np.int64); Smax = np.full(m, -1, np.int64)
    W = None
    for d in range(1, 17):
        W = lcpR[:m - d] if d == 1 else np.minimum(W[:m - d], lcpR[d - 1:m - 1])
        Dd = np.zeros(m, bool)
        Dd[:m - d] = (psiR[d:] == psiR[:-d] + d) & (l[d:] == l[:-d]) & (W >= l[:-d])
        cot = run_from(Dd[o])
        y = o - d; ok = y >= 0
        s = np.where(ok, tpos[np.maximum(y, 0)], m)
        c1 = np.where(ok & (s < ar), cot[np.minimum(s, m - 1)], 0)
        y2 = o + d; ok2 = y2 < m
        s2 = np.where(ok2, tpos[np.minimum(y2, m - 1)], m)
        c2 = np.where(ok2 & (s2 < ar), cot, 0)
        for c, src in ((c1, s), (c2, s2)):
            better = c > Lmax
            Lmax = np.where(better, c, Lmax); Smax = np.where(better, src, Smax)
    Lmax = np.minimum(Lmax, m - ar)
    # greedy parse with sources
    t = 0; Lm = Lmax.tolist(); dist = []; nby = []
    lw = l[o]; cum = np.concatenate(([0], np.cumsum(lw))).tolist()
    tvis = tR[o].tolist()
    lits = 0
    while t < m:
        L = Lm[t]
        if L >= 1:
            s = int(Smax[t]); dist.append(tvis[t] - tvis[s]); nby.append(cum[t + L] - cum[t]); t += L
        else:
            lits += 1; t += 1
    dist = np.array(dist); nby = np.array(nby)
    # twin pieces P1 and the first-visited row of each piece
    weq = (l[:-1] == l[1:]) & (lcpR >= l[:-1])
    twin = weq & (psiR[1:] == psiR[:-1] + 1)
    pid = np.concatenate(([0], np.cumsum(~twin)))
    P1 = int(pid[-1] + 1)
    tot['copies'] += len(dist); tot['le32k'] += int((dist <= 32768).sum()); tot['le256k'] += int((dist <= 262144).sum())
    tot['le2m'] += int((dist <= 2 << 20).sum()); tot['bytes'] += int(nby.sum()); tot['bytes_le256k'] += int(nby[dist <= 262144].sum())
    tot['lits'] += lits; tot['P1'] += P1
    print(json.dumps(dict(id=i, copies=len(dist), dist_q50=float(np.median(dist)), dist_q10=float(np.quantile(dist, .1)),
                          le256k=round(float((dist <= 262144).mean()), 4), lits=lits, P1=P1)), flush=True)
print('TOTAL', json.dumps(tot))
print('share of copies with source <= 32 KiB / 256 KiB back:', round(tot['le32k'] / tot['copies'], 4), round(tot['le256k'] / tot['copies'], 4),
      ' bytes from <= 256 KiB:', round(tot['bytes_le256k'] / tot['bytes'], 4), ' lits - P1 =', tot['lits'] - tot['P1'])
