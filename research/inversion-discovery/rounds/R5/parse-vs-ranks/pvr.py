"""R5 parse-vs-ranks: forced phrase-end selects of the z-minimal LZ77 parse vs select-minimising parses.

usage: python3 pvr.py ID [ID ...] >> out/pvr.jsonl        (one JSON line per block; ~20-30 s per block)

ANALYSIS ORACLES (counting only): sa, lcp, isa, T. Nothing here is a decoder.

Frame (R1 phrase-end-ranks, Lemma X): a resuming copy decoder covers positions (t, t+l] of a phrase starting at a
held row x_t from an earlier source s on side sigma (below: x_s < x_t, above: x_s > x_t). Every target row x_{t+d}
(1 <= d <= l) that is a run HEAD (below) / run TAIL (above) forces a crossing = one select. A stepped position
(literal, psi step) costs one select. Width-1 rows are heads AND tails, so they force on either side (floor W1).
Whether side sigma is available for a phrase of length l at t depends only on t: Lp[t] (lcp with the nearest earlier
row below) >= l, or Ls[t] (nearest earlier row above) >= l. Reach t + Lp[t] is non-decreasing in t (asserted), so the
exact DP over all parses (boundaries, sides, steps) is a sliding-window minimum.

Parses per block:
  P0 lz77_r1   : greedy LZ77 (ct.lpf + ct.greedy), side = ct's nearest-in-rank choice (R1's accounting, R1 convention
                 position n -> row p, reproduces R1's lower_HT)
  P1 lz77_best : the same phrase boundaries, best available side per phrase
  P2 dodge     : local greedy: take the side whose flag-free reach (to the next side-only flag) is longest
  P3 dp0       : exact minimum of (forced + stepped) over ALL parses (lambda = 0 per phrase)
  P4 dpL       : exact minimum of (forced + stepped + LAM x copies), LAM = (hop 1.433 + le64 1.02) / select 1.33
  P5 dpc0/dpcL : the same DPs on per-position minimal ACTUAL-crossing costs c_sigma(q) (crossing at offset 1 of a
                 phrase started at q-1 from its nearest source); by interval nesting c_sigma(q) lower-bounds the
                 crossing at q of any sigma-phrase covering q, so dpc values lower-bound actual crossings + steps
  P6 dpcSL     : dpc with LAM_SL = LAM + 1 (one more L2 access per phrase for a minimal (S, Len))
First-visit law (proved in parse-vs-ranks.md): min over sides of c_sigma(q) = 1 exactly at the first time q >= 1 of
each maximal L run, so sum_q min_sigma c_sigma(q) = r - [primary row is a width-1 run] (key c_min_sum).
Each parse: copies, stepped, copied bytes, forced (+ by flag class), actual crossings with the nearest source on the
chosen side (the minimum for that side, by run interval nesting), and the Lemma X check on every offset.
"""
from __future__ import annotations

import json
import sys
import time
from collections import deque
from itertools import accumulate

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
import blocks as B  # noqa: E402
import ct  # noqa: E402

LAM = (1.433 + 1.02) / 1.33  # copy-body overhead per phrase in L2-MLP select units (map/prices.md s3/s4)
LAM_SL = (1.433 + 1.02 + 1.33) / 1.33  # ... plus the minimal conceivable (S, Len): one L2 MLP access per phrase


def one_sided(sa, lcp):
    """Lp, Ls: linear lcp with the nearest earlier row below / above (by text position), their source positions."""
    n = len(sa)
    sa32 = sa.astype(np.int32)
    lv = ct.sparse_table(sa32)
    psv, nsv = ct.psv_nsv(sa32, lv)
    del lv
    lvl = ct.sparse_table(lcp.astype(np.int32))
    k = np.arange(n, dtype=np.int64)
    l1 = np.zeros(n, np.int64)
    s = np.flatnonzero(psv >= 0)
    l1[s] = ct.rmq(lvl, psv[s] + 1, k[s]).astype(np.int64)
    l2 = np.zeros(n, np.int64)
    s = np.flatnonzero(nsv >= 0)
    l2[s] = ct.rmq(lvl, k[s] + 1, nsv[s]).astype(np.int64)
    del lvl
    a = sa.astype(np.int64)
    Lp = np.empty(n, np.int64)
    Lp[a] = np.minimum(l1, n - a)
    Ls = np.empty(n, np.int64)
    Ls[a] = np.minimum(l2, n - a)
    Sp = np.full(n, -1, np.int64)
    ok = psv >= 0
    Sp[a[ok]] = a[psv[ok]]
    Ss = np.full(n, -1, np.int64)
    ok = nsv >= 0
    Ss[a[ok]] = a[nsv[ok]]
    return Lp, Ls, Sp, Ss


def dp_parse(fH, fT, Rp, Rs, n, lam, step=1.0):
    """exact min over parses of sum(flags on chosen side) + step * stepped + lam * copies. fH/fT: lists over
    positions 0..n (index 0 unused = 0). Rp/Rs: reach lists over starts 0..n-1. Returns value and phrase list."""
    PH = list(accumulate(fH))
    PT = list(accumulate(fT))
    dp = [0.0] * (n + 1)
    bk = [0] * (n + 1)
    bi = [0] * (n + 1)
    vp = [0.0] * (n + 1)
    vs = [0.0] * (n + 1)
    dqp = deque()
    dqs = deque()
    for j in range(1, n + 1):
        i = j - 1
        di = dp[i]
        if Rp[i] > i:
            v = di - PH[i]
            vp[i] = v
            while dqp and vp[dqp[-1]] > v:
                dqp.pop()
            dqp.append(i)
        if Rs[i] > i:
            v = di - PT[i]
            vs[i] = v
            while dqs and vs[dqs[-1]] > v:
                dqs.pop()
            dqs.append(i)
        while dqp and Rp[dqp[0]] < j:
            dqp.popleft()
        while dqs and Rs[dqs[0]] < j:
            dqs.popleft()
        best = di + step
        kind = 0
        src = i
        if dqp:
            k = dqp[0]
            c = PH[j] + vp[k] + lam
            if c <= best:
                best, kind, src = c, 1, k
        if dqs:
            k = dqs[0]
            c = PT[j] + vs[k] + lam
            if c < best or (c == best and kind != 1):
                best, kind, src = c, 2, k
        dp[j] = best
        bk[j] = kind
        bi[j] = src
    ph = []
    j = n
    while j > 0:
        i = bi[j]
        ph.append((i, j - i, bk[j]))
        j = i
    ph.reverse()
    return dp[n], ph


def dodge_parse(Lp, Ls, nHo, nTo, n):
    """local greedy: at t take the side with the longest reach free of side-only flags; if both sides hit a
    side-only flag at t+1, pay it on the side reaching furthest past it; step when no copy exists."""
    Lpl, Lsl, nH, nT = Lp.tolist(), Ls.tolist(), nHo.tolist(), nTo.tolist()
    ph = []
    t = 0
    while t < n:
        best = 0
        kind = 0
        bl = 0
        for sd, Lx, nx in ((1, Lpl[t], nH), (2, Lsl[t], nT)):
            if Lx >= 1:
                free = min(Lx, nx[t] - 1 - t)
                if free > best or (free == best and free > 0 and Lx > bl):
                    best, kind, bl = free, sd, Lx
        if best == 0:
            for sd, Lx, nx in ((1, Lpl[t], nH), (2, Lsl[t], nT)):
                if Lx >= 1:
                    g2 = min(Lx, nx[t + 1] - 1 - t) if t + 1 < n else 1
                    g2 = max(g2, 1)
                    if g2 > best:
                        best, kind = g2, sd
        if kind == 0:
            ph.append((t, 1, 0))
            t += 1
        else:
            ph.append((t, best, kind))
            t += best
    return ph


def evaluate(name, ph, n, fH, fT, Bf, Lp, Ls, Sp, Ss, isa, runid, head, tail, fvpos=None):
    """counts for a parse given as (start, length, kind) with kind 0 step, 1 below, 2 above."""
    P = np.array(ph, np.int64)
    st, ln, kd = P[:, 0], P[:, 1], P[:, 2]
    assert st[0] == 0 and np.all(st[1:] == st[:-1] + ln[:-1]) and st[-1] + ln[-1] == n, name
    cp = kd > 0
    assert np.all(ln[kd == 0] == 1), name
    assert np.all(Lp[st[kd == 1]] >= ln[kd == 1]) and np.all(Ls[st[kd == 2]] >= ln[kd == 2]), name
    fHa = np.asarray(fH, np.int64)
    fTa = np.asarray(fT, np.int64)
    PH = np.cumsum(fHa)
    PT = np.cumsum(fTa)
    PB = np.cumsum(np.asarray(Bf, np.int64))
    e = st + ln
    fl = np.where(kd == 1, PH[e] - PH[st], np.where(kd == 2, PT[e] - PT[st], 0))
    forced = int(fl[cp].sum())
    stepped = int((~cp).sum())
    bpaid = int((PB[e] - PB[st])[cp].sum())
    # actual crossings with the nearest earlier source on the chosen side, Lemma X check at every offset
    cst, cln, ckd = st[cp], ln[cp], kd[cp]
    src = np.where(ckd == 1, Sp[cst], Ss[cst])
    assert np.all(src >= 0) and np.all(src < cst), name
    tot = int(cln.sum())
    idx = np.repeat(np.arange(len(cst)), cln)
    off = np.arange(tot) - np.repeat(np.cumsum(cln) - cln, cln) + 1  # d = 1..l
    tp = cst[idx] + off
    sp = src[idx] + off
    keep = tp < n  # position n is the block end (row p, not needed)
    tp, sp, idx = tp[keep], sp[keep], idx[keep]
    gt, gs = isa[tp], isa[sp]
    below = ckd[idx] == 1
    assert np.all((gs < gt) == below), name  # side preserved along the copy (shared prefix)
    cross = runid[gt] != runid[gs]
    xh = head[gt] & below
    xt = tail[gt] & ~below
    lawX = bool(np.all(cross[xh]) and np.all(cross[xt]))
    lawFV = bool(np.all(cross[fvpos[tp]])) if fvpos is not None else None  # first visit of a run => crossing
    fv_in_copies = int(fvpos[tp].sum()) if fvpos is not None else None
    ncross = int(cross.sum())
    lens = cln
    held = np.zeros(n + 1, bool)
    held[st] = True
    held[n] = True
    pos = np.arange(n + 1)
    pc = np.maximum.accumulate(np.where(held, pos, -1))
    q = sp[cross]
    dif = np.zeros(n + 2, np.int64)
    np.add.at(dif, pc[q], 1)
    np.add.at(dif, q + 1, -1)
    walk = int(np.count_nonzero(np.cumsum(dif)[:n] > 0))
    # two-sided min cover (R1 phrase-end-ranks convention): per gap [a, b) between consecutive held positions,
    # psi forward from a and LF backward from b; cost = (b - a + 1) - max spacing of a-1 < q_1 <= .. <= q_k < b
    cutpos = np.flatnonzero(held)
    qs = np.unique(q)
    walk2 = 0
    if len(qs):
        gi = np.searchsorted(cutpos, qs, side="right") - 1
        a = cutpos[gi]
        bnext = cutpos[np.minimum(gi + 1, len(cutpos) - 1)]
        first = np.r_[True, gi[1:] != gi[:-1]]
        last = np.r_[gi[1:] != gi[:-1], True]
        prev = np.where(first, a - 1, np.r_[0, qs[:-1]])
        spb = qs - prev
        spa = bnext - qs
        gid = np.cumsum(first) - 1
        mx = np.zeros(int(gid[-1]) + 1, np.int64)
        np.maximum.at(mx, gid, spb)
        np.maximum.at(mx, gid[last], spa[last])
        walk2 = int(((bnext[first] - a[first] + 1) - mx).sum())
    return dict(name=name, copies=int(cp.sum()), stepped=stepped, copied=int(cln.sum()), forced=forced,
                selects_lb=forced + stepped, B_paid=bpaid, side_only_paid=forced - bpaid,
                below=int((ckd == 1).sum()), above=int((ckd == 2).sum()), cross_actual=ncross + stepped,
                lawX=lawX, lawFV=lawFV, fv_in_copies=fv_in_copies, walk_union=walk, walk_2sided=walk2, len_le4=int((lens <= 4).sum()), len_ge64=int((lens >= 64).sum()),
                bytes_ge64=int(lens[lens >= 64].sum()))


def analyse(bid):
    t0 = time.time()
    b = B.load(bid)
    n = b.n
    isa = b.isa()
    st, ln, ch = b.runs()
    r = len(st)
    head = np.zeros(n, bool)
    head[st] = True
    tail = np.zeros(n, bool)
    tail[st + ln - 1] = True
    runid = np.repeat(np.arange(r), ln)
    Hf = head[isa]
    Tf = tail[isa]
    # positions 0..n: index j = target position; j = 0 unused; j = n (block end) carries no flag
    fH = np.zeros(n + 1, np.int64)
    fT = np.zeros(n + 1, np.int64)
    fH[1:n] = Hf[1:]
    fT[1:n] = Tf[1:]
    Bf = fH & fT
    W1 = int(Bf.sum())
    Lp, Ls, Sp, Ss = one_sided(b.sa, b.lcp)
    LPF, SRC, _ = ct.lpf(b.sa, b.lcp)
    assert np.array_equal(LPF, np.maximum(Lp, Ls))
    Rp = np.arange(n) + Lp
    Rs = np.arange(n) + Ls
    assert np.all(np.diff(Rp) >= 0) and np.all(np.diff(Rs) >= 0)  # reach monotone (Lp[t+1] >= Lp[t] - 1)
    res = dict(id=bid, n=int(n), r=int(r), m=int(b.open_retained().sum()), W1_runs=int((ln == 1).sum()), W1_pos=W1,
               heads_pos=int(fH.sum()), tails_pos=int(fT.sum()))
    parses = {}
    # P0: greedy LZ77, R1 side choice
    pst, pln = ct.greedy(LPF)
    iscp = LPF[pst] > 0
    kd0 = np.zeros(len(pst), np.int64)
    srow = isa[np.maximum(SRC[pst], 0)]
    kd0[iscp] = np.where(srow[iscp] < isa[pst[iscp]], 1, 2)
    ph0 = list(zip(pst.tolist(), pln.tolist(), kd0.tolist()))
    # literals in greedy have length 1 (LPF = 0): kind 0
    res["z"] = int(len(pst))
    # R1-convention forced (position n -> row p) for reproduction of R1's lower_HT
    tpos_end = pst + pln
    PHr = np.concatenate(([0], np.cumsum(np.append(Hf[1:], Hf[0]))))
    PTr = np.concatenate(([0], np.cumsum(np.append(Tf[1:], Tf[0]))))
    r1 = np.where(kd0 == 1, PHr[tpos_end] - PHr[pst], PTr[tpos_end] - PTr[pst])[iscp]
    res["r1_lower_HT"] = int(r1.sum())
    # first visit (time >= 1) of every maximal L run
    tt = np.arange(1, n)
    first_t = np.full(r, n, np.int64)
    np.minimum.at(first_t, runid[isa[tt]], tt)
    fvpos = np.zeros(n + 1, bool)
    fvpos[first_t[first_t < n]] = True
    res["first_visits"] = int(fvpos.sum())
    ev = lambda nm, ph: evaluate(nm, ph, n, fH, fT, Bf, Lp, Ls, Sp, Ss, isa, runid, head, tail, fvpos)
    parses["lz77_r1"] = ev("lz77_r1", ph0)
    # P1: same boundaries, best available side
    ab = Lp[pst] >= pln
    aa = Ls[pst] >= pln
    PH = np.cumsum(fH)
    PT = np.cumsum(fT)
    ch_ = PH[tpos_end] - PH[pst]
    ct_ = PT[tpos_end] - PT[pst]
    kd1 = np.where(ab & (~aa | (ch_ <= ct_)), 1, 2)
    kd1[~iscp] = 0
    parses["lz77_best"] = ev("lz77_best", list(zip(pst.tolist(), pln.tolist(), kd1.tolist())))
    # unconstrained per-phrase min(H, T) on the LZ77 boundaries (R1 check point 4 quantity)
    res["lz77_min_HT_unconstrained"] = int(np.minimum(ch_, ct_)[iscp].sum() + (~iscp).sum())
    # P2: dodge greedy
    Ho = (fH & (1 - fT)).astype(bool)
    To = (fT & (1 - fH)).astype(bool)
    pos = np.arange(n + 1)

    def next_after(mask):
        idx = np.where(mask, pos, n + 1)
        suf = np.minimum.accumulate(idx[::-1])[::-1]
        nx = np.empty(n + 1, np.int64)
        nx[:-1] = suf[1:]
        nx[-1] = n + 1
        return nx

    parses["dodge"] = ev("dodge", dodge_parse(Lp, Ls, next_after(Ho), next_after(To), n))
    # per-position minimal actual-crossing costs (lower bound for any phrase covering q on that side)
    cB = np.ones(n + 1, np.int64)
    cA = np.ones(n + 1, np.int64)
    qq = np.arange(1, n)
    okb = Lp[qq - 1] >= 1
    sb = Sp[qq - 1] + 1
    cB[qq[okb]] = (runid[isa[qq[okb]]] != runid[isa[sb[okb]]]).astype(np.int64)
    oka = Ls[qq - 1] >= 1
    sa_ = Ss[qq - 1] + 1
    cA[qq[oka]] = (runid[isa[qq[oka]]] != runid[isa[sa_[oka]]]).astype(np.int64)
    cB[0] = cA[0] = 0
    cB[n] = cA[n] = 0
    assert np.all(cB[1:n][Hf[1:] & okb] == 1) and np.all(cA[1:n][Tf[1:] & oka] == 1)  # flags force c = 1
    cmin_mask = np.minimum(np.where(np.r_[False, okb, False], cB, 1), np.where(np.r_[False, oka, False], cA, 1))
    cmin_mask[0] = cmin_mask[n] = 0
    res["fv_pointwise"] = bool(np.array_equal(cmin_mask.astype(bool), fvpos))
    res["c_min_sum"] = int(np.minimum(np.where(np.r_[False, okb, False], cB, 1), np.where(np.r_[False, oka, False], cA, 1))[1:n].sum())
    # P3/P4: exact DP
    fHl, fTl = fH.tolist(), fT.tolist()
    Rpl, Rsl = Rp.tolist(), Rs.tolist()
    t1 = time.time()
    v0, ph3 = dp_parse(fHl, fTl, Rpl, Rsl, n, 0.0)
    e3 = ev("dp0", ph3)
    assert abs(v0 - e3["selects_lb"]) < 1e-6, (v0, e3["selects_lb"])
    parses["dp0"] = e3
    vL, ph4 = dp_parse(fHl, fTl, Rpl, Rsl, n, LAM)
    e4 = ev("dpL", ph4)
    assert abs(vL - (e4["selects_lb"] + LAM * e4["copies"])) < 1e-4
    parses["dpL"] = e4
    cBl, cAl = cB.tolist(), cA.tolist()
    v5, ph5 = dp_parse(cBl, cAl, Rpl, Rsl, n, 0.0)
    e5 = ev("dpc0", ph5)
    e5["dp_value"] = v5
    parses["dpc0"] = e5
    v6, ph6 = dp_parse(cBl, cAl, Rpl, Rsl, n, LAM)
    e6 = ev("dpcL", ph6)
    e6["dp_value"] = v6
    parses["dpcL"] = e6
    v7, ph7 = dp_parse(cBl, cAl, Rpl, Rsl, n, LAM_SL)
    e7 = ev("dpcSL", ph7)
    e7["dp_value"] = v7
    parses["dpcSL"] = e7
    res["dp_sec"] = round(time.time() - t1, 1)
    res["parses"] = parses
    res["sec"] = round(time.time() - t0, 1)
    return res


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(analyse(int(a))), flush=True)
