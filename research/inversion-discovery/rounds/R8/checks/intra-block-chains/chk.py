#!/usr/bin/env python3
"""Independent check of R8 intra-block-chains: own line packing, own decode orders, nearest-decoded-row census,
and the ACTUAL greedy-LZ source pre-row at each first-visit select (seq order and M2-like list schedule).
ANALYSIS ORACLES sa, isa, lcp used for counting only.  usage: python3 chk.py ID... (<= 4)"""
import json, sys, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/map/census-text')
import blocks as B
import ct

def lines_F4(b):
    st, ln, by = b.runs()
    ford = np.argsort(by, kind='stable')
    w = ln[ford].astype(np.int64); Fs = np.concatenate(([0], np.cumsum(w)[:-1])); Ls = st[ford].astype(np.int64)
    k = np.repeat(np.arange(len(Fs)), w); y = np.arange(b.n)
    assert (Ls[k] + y - Fs[k] == b.psi()).all()
    # sub-pieces <= 511, then pack <= 4 slots, same byte, width <= 511, L-delta <= 65535
    sF = []; sL = []; sw = []; sb = []
    for f, l, ww, bb in zip(Fs.tolist(), Ls.tolist(), w.tolist(), by[ford].tolist()):
        o = 0
        while o < ww:
            c = min(511, ww - o); sF.append(f + o); sL.append(l + o); sw.append(c); sb.append(bb); o += c
    lstart = []; i = 0; m = len(sF)
    while i < m:
        lstart.append(sF[i]); f0, l0, b0 = sF[i], sL[i], sb[i]; j = i + 1
        while j < m and j - i < 4 and sb[j] == b0 and sF[j] + sw[j] - f0 <= 511 and sL[j] - l0 <= 65535:
            j += 1
        i = j
    return np.array(sF), np.array(lstart, np.int64), len(st)

def nearest_smaller(key):
    n = len(key); L = np.full(n, -1, np.int64); R = np.full(n, -1, np.int64)
    kl = key.tolist(); s = []
    for i in range(n):
        while s and kl[s[-1]] > kl[i]: R[s.pop()] = i
        L[i] = s[-1] if s else -1; s.append(i)
    return L, R

def loads(lb_of_row, Lb, y, ysrc):
    """interp predictor of the candidate: from source line [Fb,Fe) predict, then step; dependent loads"""
    ls = lb_of_row(ysrc); lt = lb_of_row(y)
    Fb = Lb[ls]; Fe = np.where(ls + 1 < len(Lb), Lb[np.minimum(ls + 1, len(Lb) - 1)], N[0]); W = Fe - Fb
    fw = y >= Fe; bw = y < Fb
    lp = np.where(fw, ls + (-(-(y - Fe + 1) // W)), np.where(bw, ls - (-(-(Fb - y) // W)), ls))
    lp = np.clip(lp, 0, len(Lb) - 1); e = np.abs(lt - lp)
    g = np.where(e <= 3, e, 2 * np.ceil(np.log2(np.maximum(e, 1))))
    return np.where(fw | bw, 1 + g, 1).astype(float), lt, ls
N = [0]

def run(i, C=16, K=1024):
    b = B.load(i); n = b.n; N[0] = n; sa = b.sa.astype(np.int64); isa = b.isa().astype(np.int64)
    sF, Lb, r = lines_F4(b)
    lb_of_row = lambda rows: np.searchsorted(Lb, rows, side='right') - 1
    st, ln, by = b.runs(); run_of_L = np.repeat(np.arange(len(st)), ln)
    out = dict(block=i, n=n, r=r, KiB=16 * len(Lb) / 1024, Bpr=16 * len(Lb) / r)
    # decode orders
    orders = {'seq': (np.arange(n, dtype=np.int64), np.array([0]))}
    w1 = st[ln == 1]; tg = (np.arange(1, K) * n) // K
    rows = np.unique(w1[np.clip(np.searchsorted(w1, tg), 0, len(w1) - 1)]); rows = rows[rows != b.p]
    rows = np.concatenate(([b.p], rows)); tp = sa[rows]; assert tp[0] == 0
    a = np.sort(tp); segidx = np.searchsorted(a, tp)          # anchor (row order) -> text segment
    lens = np.diff(np.append(a, n)); free = [0] * C; start = np.zeros(len(a), np.int64)
    for s_ in segidx.tolist():
        li = int(np.argmin(free)); start[s_] = free[li]; free[li] += int(lens[s_])
    seg = np.searchsorted(a, np.arange(n), side='right') - 1; loc = np.arange(n) - a[seg]
    orders['M2'] = ((start[seg] + loc) * len(a) + seg, a)
    out['K'] = int(len(a))
    for nm, (tau, a_) in orders.items():
        t0 = time.time()
        segt = np.searchsorted(a_, np.arange(n), side='right') - 1
        ends = np.append(a_[1:], n)
        key = tau[sa]
        PL, PR = nearest_smaller(key)          # nearest decoded-before rows by rank, each side
        # restricted greedy LZ (decode-order sources), own implementation via lcp RMQ
        lv = ct.sparse_table(b.lcp.astype(np.int32)); kk = np.arange(n)
        l1 = np.zeros(n, np.int64); l2 = np.zeros(n, np.int64)
        m = PL >= 0; l1[m] = ct.rmq(lv, PL[m] + 1, kk[m])
        m = PR >= 0; l2[m] = ct.rmq(lv, kk[m] + 1, PR[m])
        use1 = l1 >= l2; Lr = np.maximum(l1, l2); Sr = np.where(use1, PL, PR)
        Lpos = np.zeros(n, np.int64); Spos = np.full(n, -1, np.int64)
        Lpos[sa] = Lr; Spos[sa] = np.where(Sr >= 0, sa[np.maximum(Sr, 0)], -1)
        cap = ends[segt] - np.arange(n)
        okS = Spos >= 0
        capS = np.where(okS, ends[segt[np.maximum(Spos, 0)]] - Spos, n) if nm != 'seq' else n
        Lpos = np.minimum(np.minimum(Lpos, cap), capS); Lpos[~okS] = 0
        # greedy per segment
        Ll = Lpos.tolist(); ph = []; t = 0; cut = set(a_.tolist())
        cov_src = np.full(n, -1, np.int64); remv = np.zeros(n, np.int64)
        while t < n:
            L_ = max(1, Ll[t]); ph.append(t)
            if Ll[t] > 0:
                cov_src[t:t + L_] = Spos[t] + np.arange(L_)
                remv[t:t + L_] = L_ - np.arange(L_)
            t += L_
        out[f'{nm}_z'] = len(ph)
        # first visits in decode order
        order = np.argsort(tau, kind='stable'); Rt = run_of_L[isa]
        _, fi = np.unique(Rt[order], return_index=True); fv = order[fi]
        fv = fv[~np.isin(fv, a_)]
        out[f'{nm}_events'] = int(len(fv))
        y = isa[fv - 1]
        # nearest decoded rows each side of y (decoded before tau[fv]): use PL/PR of rank y? need tau < tau[fv];
        # tau[fv-1] < tau[fv] inside a segment, and the nearest-smaller of key at y is relative to key[y]=tau[fv-1]
        res = {}
        for side, P in (('lo', PL), ('hi', PR)):
            ok = P[y] >= 0
            ld, lt, ls = loads(lb_of_row, Lb, y, np.where(ok, P[y], y))
            res[side] = (ld, ok)
        (al, ol), (ah, oh) = res['lo'], res['hi']
        both = ol & oh
        mn = np.where(both, np.minimum(al, ah), np.where(ol, al, ah))
        bl = np.where(both, 0.5 * (al + ah), np.where(ol, al, ah))
        mx = np.where(both, np.maximum(al, ah), np.where(ol, al, ah))
        out[f'{nm}_loads_min'] = float(mn.mean()); out[f'{nm}_loads_blind'] = float(bl.mean()); out[f'{nm}_loads_max'] = float(mx.mean())
        # actual parse source pre-row at the select x_{q-1} -> source x_{s'}
        sp = cov_src[fv - 1]; inc = sp >= 0
        out[f'{nm}_select_in_copy'] = float(inc.mean())
        ys = isa[np.maximum(sp, 0)]
        assert (tau[np.maximum(sp, 0)][inc] < tau[fv - 1][inc]).all()
        ld, lt, ls = loads(lb_of_row, Lb, y[inc], ys[inc])
        Fr = b.F()
        assert (Fr[y[inc]] == Fr[ys[inc]]).all()          # source and target pre-rows carry the same byte
        out[f'{nm}_loads_actual'] = float(ld.mean())
        dl = np.abs(lt - ls)
        out[f'{nm}_actual_dline_hist'] = np.bincount(np.minimum(dl, 9), minlength=10).tolist()
        out[f'{nm}_actual_dline_median'] = float(np.median(dl))
        # tier-2 directory (2 B per 512 rows, priced as 1 extra load), chosen when the predicted jump >= 4 lines
        G = 512; nb_ = (n + G - 1) // G
        dirL = np.clip(np.searchsorted(Lb, np.arange(nb_ + 1) * G, side='right') - 1, 0, len(Lb) - 1)
        yy = y[inc]; kq = yy // G; l0 = dirL[kq]; l1_ = dirL[np.minimum(kq + 1, nb_)]
        lp2 = np.clip(l0 + ((yy - kq * G) * (l1_ - l0 + 1)) // G, l0, l1_); e2 = np.abs(lt - lp2)
        g2 = np.where(e2 <= 3, e2, 2 * np.ceil(np.log2(np.maximum(e2, 1))))
        out[f'{nm}_loads_actual_t2best'] = float(np.minimum(ld, 2 + g2).mean())
        for G_ in (128, 64):
            nb2 = (n + G_ - 1) // G_
            dL = np.clip(np.searchsorted(Lb, np.arange(nb2 + 1) * G_, side='right') - 1, 0, len(Lb) - 1)
            kq2 = yy // G_; a0 = dL[kq2]; a1 = dL[np.minimum(kq2 + 1, nb2)]
            lq = np.clip(a0 + ((yy - kq2 * G_) * (a1 - a0 + 1)) // G_, a0, a1); e3 = np.abs(lt - lq)
            g3 = np.where(e3 <= 3, e3, 2 * np.ceil(np.log2(np.maximum(e3, 1))))
            out[f'{nm}_loads_actual_dir{G_}best'] = float(np.minimum(ld, 2 + g3).mean())
            out[f'{nm}_loads_actual_dir{G_}free'] = float(np.minimum(ld, 1 + g3).mean())
            out[f'{nm}_dir{G_}_KiB'] = 2 * (nb2 + 1) / 1024
        # remaining-copy-length at the select (phrase tail) vs distance
        rq = remv[fv - 1][inc]
        out[f'{nm}_rem_le2_share'] = float((rq <= 2).mean()); out[f'{nm}_rem_eq1_share'] = float((rq == 1).mean()); out[f'{nm}_loads_actual_rem_eq1'] = float(ld[rq == 1].mean())
        out[f'{nm}_loads_actual_rem_le2'] = float(ld[rq <= 2].mean()) if (rq <= 2).any() else None
        out[f'{nm}_loads_actual_rem_gt8'] = float(ld[rq > 8].mean()) if (rq > 8).any() else None
        out[f'{nm}_actual_same_line'] = float((lt == ls).mean())
        out[f'{nm}_actual_1load'] = float((ld == 1).mean())
        # for selects in literals / phrase starts: nearest-side min loads
        out[f'{nm}_loads_mixed'] = float((ld.sum() + mn[~inc].sum()) / len(fv))
        out[f'{nm}_sec'] = round(time.time() - t0, 1)
    print(json.dumps(out), flush=True)

for i in [int(x) for x in sys.argv[1:5]]:
    run(i)
