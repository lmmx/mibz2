"""Tour-level translated-copy LZ (TLZ_R), all blocks, with the test counts a decoder without an oracle pays.
ANALYSIS ONLY. usage: python3 tlz_R233.py OUTFILE ID [ID ...]
Copy class: at tour step j (R-rank a_j) a copy of L visits from an earlier step s and R-offset d (1<=|d|<=16)
with a_{j+i} = a_{s+i} + d and W(a_{j+i}) = W(a_{s+i}) for i < L (co-travel of the pair, word equality).
Greedy longest phrase (suffix-closed class => minimum phrase count).  tests_bits = at each phrase start, the
number of (d, side) whose local co-travel bit D_d holds (each needs a visit-time gather to learn s < j);
tests_valid = those whose partner was visited earlier (s < j).
"""
import sys, json, time
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R1/compressed-permutation-ops')
import numpy as np
import blocks as B
from segments import run_from, greedy


def block(i, D=16):
    b = B.load(i)
    n = b.n
    sa = b.sa.astype(np.int64)
    R = np.flatnonzero(b.open_retained()).astype(np.int64)
    m = len(R)
    tR = sa[R]
    o = np.argsort(tR, kind='stable')
    tpos = np.empty(m, np.int64); tpos[o] = np.arange(m)
    psiR = np.empty(m, np.int64); psiR[o] = np.roll(o, -1)
    l = (tR[psiR] - tR) % n; l[l == 0] = n
    lcpR = np.minimum.reduceat(np.append(b.lcp.astype(np.int64), 0), R + 1)[:m - 1]
    ar = np.arange(m)
    Lmax = np.zeros(m, np.int64)
    bits = np.zeros(m, np.int64)   # per step: (d, side) with D_d set
    valid = np.zeros(m, np.int64)
    W = None
    res = dict(id=i, n=n, m=m)
    for d in range(1, D + 1):
        W = lcpR[:m - d] if d == 1 else np.minimum(W[:m - d], lcpR[d - 1:m - 1])
        Dd = np.zeros(m, bool)
        Dd[:m - d] = (psiR[d:] == psiR[:-d] + d) & (l[d:] == l[:-d]) & (W >= l[:-d])
        cot = run_from(Dd[o])
        y = o - d; ok = y >= 0
        s = np.where(ok, tpos[np.maximum(y, 0)], m)
        bit1 = ok & Dd[np.maximum(y, 0)]
        v1 = bit1 & (s < ar)
        c1 = np.where(v1, cot[np.minimum(s, m - 1)], 0)
        y2 = o + d; ok2 = y2 < m
        s2 = np.where(ok2, tpos[np.minimum(y2, m - 1)], m)
        bit2 = ok2 & Dd[o]
        v2 = bit2 & (s2 < ar)
        c2 = np.where(v2, cot, 0)
        Lmax = np.maximum(Lmax, np.maximum(c1, c2))
        bits += bit1.astype(np.int64) + bit2.astype(np.int64)
        valid += v1.astype(np.int64) + v2.astype(np.int64)
        if d in (1, 16):
            cp, li, cd, starts = greedy(Lmax)
            Ls = np.minimum(Lmax, m - ar)[starts]
            cover = np.zeros(m + 1, np.int64)
            cs = starts[Ls >= 1]; ce = cs + Ls[Ls >= 1]
            np.add.at(cover, cs, 1); np.add.at(cover, ce, -1)
            cm = np.cumsum(cover)[:m] > 0
            lw = l[o]
            cum = np.concatenate(([0], np.cumsum(lw)))
            res[f'D{d}'] = dict(copies=cp, lits=li, copied=cd, copied_bytes=int(lw[cm].sum()),
                                tests_bits=int(bits[starts].sum()), tests_valid=int(valid[starts].sum()),
                                starts=int(len(starts)),
                                long_copies=int(np.count_nonzero((cum[ce] - cum[cs]) > 16)),
                                copy_bytes_q50=float(np.median(cum[ce] - cum[cs])) if len(cs) else 0.0)
    return res


if __name__ == '__main__':
    dst = sys.argv[1]
    with open(dst, 'a') as f:
        for i in map(int, sys.argv[2:]):
            t0 = time.time(); o = block(i); o['wall_s'] = round(time.time() - t0, 2)
            f.write(json.dumps(o) + '\n'); f.flush()
