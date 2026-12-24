#!/usr/bin/env python3
"""R4 check of simd-realisation: independent recount with the MECHANISM itself (not the glue law).

Own code (does not import the candidate's bal.py).  Inputs used by the mechanism: L (maximal runs) and p.
psi = stable argsort of L stands for the per-fragment LF bases a decoder gets from Pass-1 counters; it is
used only to lay out the F-piece table.  sa / isa / T / lcp are NOT used.  Open's per-block band counts
(block-costs.tsv) are the reference.

Per block:
 1. F-piece table: fragments = maximal thick L-runs (> 16) split at p; F-pieces = LF(fragment) images and
    maximal LF(R) blocks inside one F bucket.  Rigidity of every strip piece is asserted.
 2. K=3 balancing (P9.3 rule: an image with k >= 4 interior starts is cut at u_3, u_6, ...; sub-pieces keep
    translation, byte and ORIGINAL ends; LF(R) blocks never split).  Also the 'max-fill' variant (cut at
    u_4, u_8, ..., parts keep <= 3 interior starts) for comparison.
 3. K-T serial simulation, all R-components in parallel, exactly as the kernel would run:
    lane = component; band start x; per step: sub-piece s of y, ORIGINAL piece P = parent(s):
    dr = min(dr, end(P) - 1 - y), dl = min(dl, y - start(P)), one lookup; terminal if P is an LF(R) block;
    else next sub-piece must be tgt(s) + c with 0 <= c <= 3 (asserted), y += delta(P).
    On terminal: band = [x, x + dr]; next start x' = x + dr + 1 within the component.
    Checks: bands == Open's (count, short, long); sum(dr+1) == m; dl == 0 at every serial band start;
    window c in [0,3] on every executed step; restart sub-piece distance bpid[x'] - bpid[x].
 4. u16 field ranges of the 16-B record (tgt index, widths, g, s1..s3, mend, lst).
 5. Seeded starts (left-margin rule): every seed row s = c0 + X*t inside components longer than X is walked
    with (dl, dr); [s - dl, s + dr] must equal the serial band containing s.  Straddle walks counted.
 6. Lane drain, lanes own whole components (W1, no seeds), 8 and 16 lockstep lanes; per-band control base
    rates (literal, component end) for the refill mispredict model.
Usage: python3 ktsim.py ID [ID ...] -> one JSON line per block
"""
from __future__ import annotations

import csv
import heapq
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

LIMIT = 16
COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"


def open_row(i):
    for r in csv.DictReader(open(COSTS), delimiter="\t"):
        if int(r["block"]) == i:
            return r
    raise KeyError(i)


def fpiece_table(b):
    n, L, p = b.n, b.L, b.p
    st, ln, _ = b.runs()
    R = np.repeat(ln <= LIMIT, ln)
    R[p] = True
    thick = ~R
    # fragment id per L-row (thick rows only): new fragment at a run head or after a retained row
    fhead = thick.copy()
    fhead[1:] &= (L[1:] != L[:-1]) | ~thick[:-1]
    fid = np.where(thick, np.cumsum(fhead) - 1, -1)
    psi = np.argsort(L, kind="stable")
    F = L[psi]
    lab = fid[psi]
    newp = np.ones(n, bool)
    newp[1:] = (lab[1:] != lab[:-1]) | (F[1:] != F[:-1])
    ostart = np.flatnonzero(newp)
    oend = np.append(ostart[1:], n)
    otype = (lab[ostart] >= 0).astype(np.int8)            # 1 strip piece, 0 LF(R) block
    odelta = np.where(otype == 1, psi[ostart] - ostart, 0)
    obyte = F[ostart]
    # rigidity: psi(y) = y + delta on every strip piece; LF(R) block rows map into R
    pid = np.cumsum(newp) - 1
    strip_rows = otype[pid] == 1
    assert (psi[strip_rows] == np.arange(n)[strip_rows] + odelta[pid][strip_rows]).all()
    assert R[psi[~strip_rows]].all() and (~R[psi[strip_rows]]).all()
    return dict(R=R, F=F, ostart=ostart, oend=oend, otype=otype, odelta=odelta, obyte=obyte,
                nfrag=int(fhead.sum()))


def balance(T, maxfill=False, K=3):
    ostart, oend, otype, odelta = T["ostart"], T["oend"], T["otype"], T["odelta"]
    sp = np.flatnonzero(otype == 1)
    a = ostart[sp].copy()
    w = (oend[sp] - ostart[sp]).copy()
    par = sp.copy()
    S = ostart.copy()
    rounds = 0
    while True:
        lo = a + odelta[par]
        li = np.searchsorted(S, lo, side="right")
        k = np.searchsorted(S, lo + w, side="left") - li
        heavy = np.flatnonzero(k >= K + 1)
        if len(heavy) == 0:
            break
        rounds += 1
        assert rounds < 1000
        step = K + 1 if maxfill else K
        nc = k[heavy] // step                    # cuts at u_step, u_2step, ... (t*step <= k)
        assert (nc >= 1).all()
        hj = np.repeat(heavy, nc)
        t = np.arange(nc.sum()) - np.repeat(np.cumsum(nc) - nc, nc) + 1
        u = S[li[hj] + t * step - 1]
        off = u - lo[hj]
        assert (off > 0).all() and (off < w[hj]).all()
        newa = a[hj] + off
        # rebuild sub-piece list: old starts plus new starts, sorted; widths from next start of same parent
        A = np.concatenate((a, newa))
        P = np.concatenate((par, par[hj]))
        o = np.lexsort((A, P))
        A, P = A[o], P[o]
        last = np.ones(len(A), bool)
        last[:-1] = P[1:] != P[:-1]
        E = np.empty_like(A)
        E[~last] = A[1:][~last[:-1]]
        E[last] = oend[P[last]]
        a, par, w = A, P, E - A
        S = np.sort(np.concatenate((S, newa)))
    return a, w, par, S, rounds


def subtable(T, a, w, par, S):
    """sub-piece arrays in S order (strip sub-pieces + LF(R) blocks)."""
    ostart, oend, otype, odelta = T["ostart"], T["oend"], T["otype"], T["odelta"]
    ns = len(S)
    spar = np.empty(ns, np.int64)
    lfr = np.flatnonzero(otype == 0)
    pos_l = np.searchsorted(S, ostart[lfr])
    assert (S[pos_l] == ostart[lfr]).all()
    spar[pos_l] = lfr
    pos_s = np.searchsorted(S, a)
    assert (S[pos_s] == a).all()
    spar[pos_s] = par
    swid = np.append(S[1:], len(T["F"])) - S
    stype = otype[spar]
    tgt = np.full(ns, -1, np.int64)
    kint = np.zeros(ns, np.int64)
    lo = S[pos_s] + odelta[par]
    tgt[pos_s] = np.searchsorted(S, lo, side="right") - 1
    kint[pos_s] = np.searchsorted(S, lo + w, side="left") - np.searchsorted(S, lo, side="right")
    g = np.zeros(ns, np.int64)
    g[pos_s] = lo - S[tgt[pos_s]]
    mend = oend[spar] - S - 1                      # ORIGINAL end - sub start - 1
    lst = S - ostart[spar]                          # sub start - ORIGINAL start
    # s1..s3 relative to the image start
    smax = np.zeros(ns, np.int64)
    for c in (1, 2, 3):
        ok = (tgt >= 0) & (kint >= c)
        idx = np.flatnonzero(ok)
        smax[idx] = np.maximum(smax[idx], S[tgt[idx] + c] - lo[np.searchsorted(pos_s, idx)])
    return dict(spar=spar, swid=swid, stype=stype, tgt=tgt, kint=kint, g=g, mend=mend, lst=lst, smax=smax)


def walk(T, ST, S, starts, c0, c1, maxit=10_000_000):
    """K-T walk of one band per lane from rows `starts` (component bounds c0..c1).  Returns dr, dl, w, the
    window positions seen, and per-lane band-start sub-piece."""
    ostart, oend, otype, odelta = T["ostart"], T["oend"], T["otype"], T["odelta"]
    spar, tgt = ST["spar"], ST["tgt"]
    nl = len(starts)
    y = starts.copy()
    dr = c1 - 1 - starts
    dl = starts - c0
    wv = np.zeros(nl, np.int64)
    act = np.arange(nl)
    whist = np.zeros(4, np.int64)
    it = 0
    while len(act):
        it += 1
        assert it < maxit
        yy = y[act]
        s = np.searchsorted(S, yy, side="right") - 1
        P = spar[s]
        dr[act] = np.minimum(dr[act], oend[P] - 1 - yy)
        dl[act] = np.minimum(dl[act], yy - ostart[P])
        wv[act] += 1
        strip = otype[P] == 1
        go = act[strip]
        s_go = s[strip]
        ny = yy[strip] + odelta[P[strip]]
        c = np.searchsorted(S, ny, side="right") - 1 - tgt[s_go]
        assert (c >= 0).all() and (c <= 3).all(), (int(c.min()), int(c.max()))
        whist += np.bincount(c, minlength=4)[:4]
        y[go] = ny
        act = go
    return dr, dl, wv, whist


def serial_bands(T, ST, S):
    """All components in parallel, event-driven: a lane that terminates its band restarts at once at
    x' = x + dr + 1 inside its component (the kernel's serial dependence), so the loop length equals the
    heaviest component's lookups."""
    ostart, oend, otype, odelta = T["ostart"], T["oend"], T["otype"], T["odelta"]
    spar, tgt = ST["spar"], ST["tgt"]
    R = T["R"]
    rows = np.flatnonzero(R)
    br = np.ones(len(rows), bool)
    br[1:] = rows[1:] != rows[:-1] + 1
    cs = rows[br]
    ce = np.append(rows[np.flatnonzero(br)[1:] - 1], rows[-1]) + 1
    ncomp = len(cs)
    x = cs.copy(); y = cs.copy(); dr = ce - 1 - cs; dl = np.zeros(ncomp, np.int64); wv = np.zeros(ncomp, np.int64)
    act = np.arange(ncomp)
    rec = []
    whist = np.zeros(4, np.int64)
    it = 0
    while len(act):
        it += 1
        yy = y[act]
        s = np.searchsorted(S, yy, side="right") - 1
        P = spar[s]
        dr[act] = np.minimum(dr[act], oend[P] - 1 - yy)
        dl[act] = np.minimum(dl[act], yy - ostart[P])
        wv[act] += 1
        strip = otype[P] == 1
        go = act[strip]
        ny = yy[strip] + odelta[P[strip]]
        c = np.searchsorted(S, ny, side="right") - 1 - tgt[s[strip]]
        assert (c >= 0).all() and (c <= 3).all(), (int(c.min()), int(c.max()))
        whist += np.bincount(c, minlength=4)[:4]
        y[go] = ny
        tm = act[~strip]
        if len(tm):
            rec.append(np.stack((x[tm], dr[tm], dl[tm], wv[tm], tm)))
            nx = x[tm] + dr[tm] + 1
            assert (nx <= ce[tm]).all()
            cont = tm[nx < ce[tm]]
            nx = nx[nx < ce[tm]]
            x[cont] = nx; y[cont] = nx; dr[cont] = ce[cont] - 1 - nx; dl[cont] = nx - cs[cont]; wv[cont] = 0
            act = np.sort(np.concatenate((go, cont)))
        else:
            act = go
    rec = np.concatenate(rec, axis=1)
    o = np.argsort(rec[0], kind="stable")
    rec = rec[:, o]
    return dict(x=rec[0], dr=rec[1], dl=rec[2], w=rec[3], comp=rec[4], cs=cs, ce=ce, whist=whist,
                serial_rounds=it)


def drain(comp, w, ncomp, lanes):
    work = np.bincount(comp, weights=np.where(w > 1, w, 0), minlength=ncomp).astype(np.int64)
    heap = [(0, l) for l in range(lanes)]
    heapq.heapify(heap)
    fin = np.zeros(lanes, np.int64)
    for c in range(ncomp):
        if work[c] == 0:
            continue
        t, l = heapq.heappop(heap)
        t += int(work[c]); fin[l] = t
        heapq.heappush(heap, (t, l))
    paid = int(fin.reshape(-1, 8).max(axis=1).sum() * 8)
    useful = int(work.sum())
    return dict(useful=useful, paid=paid, waste=round(paid / useful - 1, 4), max_comp=int(work.max()),
                max_comp_share=round(int(work.max()) / useful, 4))


def run(i, seedX=(64, 256)):
    t0 = time.time()
    b = B.load(i)
    o = open_row(i)
    T = fpiece_table(b)
    out = dict(block=i, n=b.n, m=int(T["R"].sum()), open_m=int(o["m"]), fragments=T["nfrag"],
               open_strips=int(o["strips"]), fpieces=len(T["ostart"]), strip_pieces=int(T["otype"].sum()))
    owid = T["oend"] - T["ostart"]
    out["max_strip_piece_w"] = int(owid[T["otype"] == 1].max())
    out["max_lfr_block_w"] = int(owid[T["otype"] == 0].max())
    # balancing, both rules
    a, w, par, S, rounds = balance(T)
    out["K3"] = dict(pieces=len(S), new=len(S) - len(T["ostart"]), growth=round(len(S) / len(T["ostart"]), 4),
                     rounds=rounds)
    a2, w2, par2, S2, r2 = balance(T, maxfill=True)
    out["K3_maxfill"] = dict(pieces=len(S2), new=len(S2) - len(T["ostart"]), rounds=r2)
    ST = subtable(T, a, w, par, S)
    assert ST["kint"].max() <= 3
    out["u16"] = dict(max_tgt_index=int(ST["tgt"].max()), n_sub=len(S), max_sub_w=int(ST["swid"].max()),
                      max_g=int(ST["g"].max()), max_mend=int(ST["mend"].max()), max_lst=int(ST["lst"].max()),
                      max_s_rel=int(ST["smax"].max()), max_orig_w=int(owid.max()))
    out["u16"]["fits"] = bool(max(out["u16"][k] for k in ("max_tgt_index", "max_sub_w", "max_g", "max_mend",
                                                           "max_lst", "max_s_rel")) <= 65534)
    # serial K-T simulation
    SB = serial_bands(T, ST, S)
    bx, bdr, bdl, bw, bc = SB["x"], SB["dr"], SB["dl"], SB["w"], SB["comp"]
    nb = len(bx)
    lit = int((bw == 1).sum()); short = int(((bw > 1) & (bw <= 16)).sum()); lng = int((bw > 16).sum())
    out["bands"] = dict(bands=nb, open_bands=int(o["bands"]), lit=lit, short=short, open_short=int(o["bands_short"]),
                        long=lng, open_long=int(o["bands_long"]), lookups=int(bw.sum()),
                        lanesteps=int(bw[bw > 1].sum()), steps=int((bw - 1).sum()),
                        cover_eq_m=bool(int((bdr + 1).sum()) == out["m"]), dl0_all=bool((bdl == 0).all()),
                        comps=len(SB["cs"]), serial_rounds=SB["serial_rounds"], max_w=int(bw.max()))
    out["bands"]["eq_open"] = bool(nb == int(o["bands"]) and lng == int(o["bands_long"])
                                   and short == int(o["bands_short"]))
    out["window_hist"] = SB["whist"].tolist()
    # restart sub-piece distance between consecutive band starts of the same component
    same = bc[1:] == bc[:-1]
    sx = np.searchsorted(S, bx, side="right") - 1
    d = (sx[1:] - sx[:-1])[same]
    out["restart_dist_hist_0_1_2_3_4p"] = [int((d == 0).sum()), int((d == 1).sum()), int((d == 2).sum()),
                                          int((d == 3).sum()), int((d >= 4).sum())]
    out["restart_dist_max"] = int(d.max()) if len(d) else 0
    # per-band control base rates (row order): literal, last band of its component
    last = np.ones(nb, bool); last[:-1] = ~same
    islit = bw == 1
    def mm(v):
        p = v.mean(); return round(float(min(p, 1 - p)), 4)
    def markov(v):  # min-error first-order predictor on the row-order sequence
        a_, b_ = v[:-1], v[1:]
        err = 0
        for s_ in (False, True):
            sel = a_ == s_
            if sel.any():
                q = b_[sel].mean(); err += sel.sum() * min(q, 1 - q)
        return round(float(err / len(b_)), 4)
    out["control"] = dict(p_lit=round(float(islit.mean()), 4), p_last=round(float(last.mean()), 4),
                          minerr_lit=mm(islit), minerr_last=mm(last), markov_lit=markov(islit),
                          markov_last=markov(last))
    # seeds
    out["seeds"] = {}
    cs, ce = SB["cs"], SB["ce"]
    for X in seedX:
        wide = np.flatnonzero(ce - cs > X)
        reps = (ce[wide] - cs[wide] - 1) // X
        cj = np.repeat(wide, reps)
        tt = np.arange(reps.sum()) - np.repeat(np.cumsum(reps) - reps, reps) + 1
        sd = cs[cj] + X * tt
        if len(sd) == 0:
            out["seeds"][X] = dict(seeds=0); continue
        dr, dl, wv, _ = walk(T, ST, S, sd, cs[cj], ce[cj])
        k = np.searchsorted(bx, sd, side="right") - 1
        ok = (bx[k] == sd - dl) & (bx[k] + bdr[k] == sd + dr) & (bw[k] == wv)
        strad = (sd - dl) < sd
        out["seeds"][X] = dict(seeds=int(len(sd)), exact=bool(ok.all()), straddle=int(strad.sum()),
                               straddle_lanesteps=int(wv[strad & (wv > 1)].sum()))
    for Lx in (8, 16):
        out[f"drain{Lx}"] = drain(bc, bw, len(cs), Lx)
    term = nb - lit
    ls = out["bands"]["lanesteps"]
    out["p_any_terminal_8"] = round(1 - (1 - term / ls) ** 8, 4)
    out["p_any_terminal_16"] = round(1 - (1 - term / ls) ** 16, 4)
    out["secs"] = round(time.time() - t0, 1)
    return out


if __name__ == "__main__":
    for a_ in sys.argv[1:]:
        print(json.dumps(run(int(a_))), flush=True)
