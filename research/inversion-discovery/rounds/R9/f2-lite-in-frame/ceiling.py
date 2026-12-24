"""Pair-level ceiling for neighbour (D-adjacent twin) copying on the >= 64 B LZ77 visit set (oracle counts)."""
import json, os, sys
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, HERE)
from census1 import tour_D, ROOT
from census2 import twins
import blocks as B
for bid in map(int, sys.argv[1:]):
    b = B.load(bid)
    mask, rows, tD, order, nxD, wlD = tour_D(b)
    m = len(rows); tw = twins(b, rows, nxD, wlD)
    t_ret = tD[order]; wl = wlD[order]
    z = np.load(os.path.join(ROOT, 'rounds', 'R1', 'checks', 'oracle-price-list', 'out', f'lz77_b{bid:03d}.npz'))
    st, ln, sr = z['st'], z['ln'], z['sr']
    idx = np.flatnonzero(ln >= 64)
    newg = np.ones(len(idx), bool); newg[1:] = idx[1:] != idx[:-1] + 1
    gid = np.cumsum(newg) - 1; gs = st[idx[newg]]; ge = np.zeros(gid[-1] + 1, np.int64)
    np.maximum.at(ge, gid, st[idx] + ln[idx])
    g = np.searchsorted(gs, t_ret, side='right') - 1; gg = np.where(g >= 0, g, 0)
    in64 = (g >= 0) & (t_ret >= gs[gg]) & (t_ret + wl <= ge[gg])
    a = order  # D rank per tour index
    twU = np.zeros(m, bool); twL = np.zeros(m, bool)
    twU[:m-1] = tw[:m-1]; twL[1:] = tw[:m-1]
    tU = np.full(m, np.iinfo(np.int64).max); tL = np.full(m, np.iinfo(np.int64).max)
    tU[:m-1] = tD[1:]; tL[1:] = tD[:-1]
    eU = twU & (tU < tD); eL = twL & (tL < tD)        # twin partner earlier in text
    anyt = (twU | twL)[a]; earl = (eU | eL)[a]
    # LZ77 source row D-adjacent to the target row (both retained) at each in64 visit
    ph = np.searchsorted(st, t_ret, side='right') - 1
    q = sr[ph] + (t_ret - st[ph])
    isa = b.isa(); srow = isa[np.clip(q, 0, b.n - 1)]
    Dof = np.full(b.n, -1, np.int64); Dof[rows] = np.arange(m)
    sd = Dof[srow]; dd = np.where(sd >= 0, np.abs(sd - a), -1)
    sel = in64 & (ln[ph] >= 64)
    # cable ceiling: partners within +-15 D-ranks linked to a by an unbroken run of twin pairs, earlier in text
    INF = np.iinfo(np.int64).max
    best = np.full(m, INF)
    for side in (1, -1):
        ok = np.ones(m, bool)
        for d in range(1, 16):
            # pair between a+(d-1)*side and a+d*side must be twin
            if side == 1:
                pi = np.arange(m) + d - 1
                good = pi < m - 1
                t = np.zeros(m, bool); t[good] = tw[pi[good]]
                nb = np.arange(m) + d
            else:
                pi = np.arange(m) - d
                good = pi >= 0
                t = np.zeros(m, bool); t[good] = tw[pi[good]]
                nb = np.arange(m) - d
            ok &= t
            tt = np.full(m, INF); v = ok & (nb >= 0) & (nb < m); tt[v] = tD[nb[v]]
            best = np.minimum(best, tt)
    cable_earlier = (best < tD)[a]
    out = dict(id=bid, in64=int(in64.sum()), in64_twin_any=int((in64 & anyt).sum()), in64_twin_earlier=int((in64 & earl).sum()),
               visits_in_long_phrase=int(sel.sum()), src_row_retained=int((sel & (sd >= 0)).sum()),
               src_D_adjacent=int((sel & (dd == 1)).sum()), src_D_le4=int((sel & (dd >= 1) & (dd <= 4)).sum()),
               src_D_le16=int((sel & (dd >= 1) & (dd <= 16)).sum()), in64_cable_earlier=int((in64 & cable_earlier).sum()),
               m=m, twins=int(tw.sum()))
    print(json.dumps(out))
