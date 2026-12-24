"""R6 hybrid-regions census: per-class counts of Open's work, seams between classes, and the event counts that
drive every alternative exact decoder, on captured blocks.  ANALYSIS ONLY: sa/T/isa are used to place visits in
time and to count; a decoder never has them.  Open's arena, right-end elimination and seal are replayed exactly
(mirror of map/open-structure/verify.py = dsl.py + out_scratch_flat.rs seal) and checked against block-costs.tsv.

Run classes (one per maximal L run, decided from runs alone + the 256 bucket starts C):
  T  thick: width > 16 (Open eliminates its rows; the primary row of a thick run is split out as a retained singleton)
  I  identifier: thin, L byte in A_id and the F byte of the run's first and last row in A_id   (identifier-core p1AA_id)
  N1 other thin, width 1
  N2 other thin, width 2..16
  (I2 = I with both L-neighbour runs thin and in A_id, reported for coverage only)

Per class: runs, records (127-cut), rows, retained rows = visits, literal/inline/long visits, spelled bytes,
identifier-streak visits (literal visits in maximal tour-order literal streaks >= 32: census-tour 2.2 'I').
Seams: class transitions between consecutive visits (tour order) and between consecutive rows (text order).
Open replay: steps by kind; gap-gap steps (both composed words empty); literal-only steps (steps whose composed
node feeds only empty-word final nodes, exact backward DAG pass); bands by kind and by class (pure / mixed);
maximal literal pieces and R-block x I-gap overlay pieces on literal rows (what a direct literal pass emits).
Skip-wiring K=2 (literal-streaks skipwire3/4 definitions) with candidate runs restricted per class subset.
Strip exclusivity: for every strip, the classes of the non-literal bands whose paths cross it.

usage: census.py IDS... > out.jsonl     (<= 8 blocks per call, ~5-10 s per block)
"""
from __future__ import annotations

import csv
import itertools
import json
import math
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

LIMIT = 16
INLINE = 16
CAP = 127
COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"
AID = np.zeros(256, bool)
for ch in b"0123456789abcdefABCDEF$-":
    AID[ch] = True
CL = ["I", "N1", "N2", "T"]
I_, N1_, N2_, T_ = range(4)
SUBSETS = [s for k in range(1, 4) for s in itertools.combinations((I_, N1_, N2_), k)]


def costs_row(i):
    for r in csv.DictReader(open(COSTS), delimiter="\t"):
        if int(r["block"]) == i:
            return {k: v for k, v in r.items()}
    raise KeyError(i)


def per_class(vals, cls, k=4):
    return [int(np.sum(vals[cls == c])) for c in range(k)]


def open_replay(b, R, cls_row):
    """exact arena + right-end elimination + seal (verify.py mirror), instrumented."""
    n, p, L = b.n, b.p, b.L
    st, ln, by = b.runs()
    pieces = []
    for s, w, c in zip(st.tolist(), ln.tolist(), by.tolist()):
        if w <= LIMIT:
            pieces.append((s, c, w, True))
        elif s <= p < s + w:
            if s < p:
                pieces.append((s, c, p - s, False))
            pieces.append((p, c, 1, True))
            if p + 1 < s + w:
                pieces.append((p + 1, c, s + w - p - 1, False))
        else:
            pieces.append((s, c, w, False))
    m = int(R.sum())
    thin = np.bincount(L[R], minlength=256)
    thin_base = np.concatenate(([0], np.cumsum(thin)))[:256]
    strips = []
    seen = [0] * 256
    for s, c, w, k in pieces:
        if k:
            seen[c] += w
        else:
            strips.append((s, c, w, seen[c]))
    ns = len(strips)
    width = [0] + [s[2] for s in strips]
    word = [b""] + [bytes([s[1]]) for s in strips]
    kindnode = [0] + [1] * ns          # 1 strip, 2 domain gap, 3 image gap
    top_dom, bot_dom = [], []
    x = 0
    for si, (s, c, w, tb) in enumerate(strips):
        if x < s:
            width.append(s - x); word.append(b""); kindnode.append(2); g = len(width) - 1
            top_dom.append(g); bot_dom.append(g)
        top_dom.append(si + 1)
        x = s + w
    if x < n:
        width.append(n - x); word.append(b""); kindnode.append(2); g = len(width) - 1
        top_dom.append(g); bot_dom.append(g)
    img = sorted(range(ns), key=lambda j: (strips[j][1], j))
    top_img, bot_img = [], []
    x = 0
    for j in img:
        s, c, w, tb = strips[j]
        rank = int(thin_base[c]) + tb
        if x < rank:
            width.append(rank - x); word.append(b""); kindnode.append(3); g = len(width) - 1
            top_img.append(g); bot_img.append(g)
        bot_img.append(j + 1)
        x = rank
    if x < m:
        width.append(m - x); word.append(b""); kindnode.append(3); g = len(width) - 1
        top_img.append(g); bot_img.append(g)
    top = top_img + top_dom
    bot = bot_dom + bot_img
    N = len(width)
    init_nodes = N - 1
    prv = [[0] * N, [0] * N]
    nxt = [[0] * N, [0] * N]
    for side, lst in ((0, top), (1, bot)):
        prev = 0
        for u in lst:
            nxt[side][prev] = u; prv[side][u] = prev; prev = u
        nxt[side][prev] = 0; prv[side][0] = prev

    def pop_tail(u, side):
        q = prv[side][u]; nxt[side][q] = 0; prv[side][0] = q

    def insert(at, u, side):
        nx = nxt[side][at]
        prv[side][u] = at; nxt[side][u] = nx; nxt[side][at] = u; prv[side][nx] = u

    def cut(u, side):
        a, z = prv[side][u], nxt[side][u]
        nxt[side][a] = z; prv[side][z] = a

    cnt = dict(steps=0, self_close=0, bot_wins=0, top_wins=0, equal=0)
    log = []       # (kind, xx, yy) for the backward literal-only pass
    gg = 0         # gap-gap steps: both composed words empty
    left = n
    while left:
        xx, yy = prv[0][0], prv[1][0]
        aw, bw = width[xx], width[yy]
        w = min(aw, bw)
        cnt["steps"] += 1
        left -= w
        if xx == yy:
            cnt["self_close"] += 1
            pop_tail(xx, 0); pop_tail(xx, 1)
            log.append((2, xx, yy))
            continue
        wx, wy = word[xx], word[yy]
        if not wx and not wy:
            gg += 1
        nw = wx + wy
        if aw <= bw:
            pop_tail(xx, 0); insert(yy, xx, 0); word[xx] = nw
            if aw == bw:
                cnt["equal"] += 1
                cut(yy, 0); pop_tail(yy, 1)
                log.append((3, xx, yy))
            else:
                cnt["bot_wins"] += 1
                width[yy] = bw - w
                log.append((0, xx, yy))
        else:
            cnt["top_wins"] += 1
            pop_tail(yy, 1); insert(xx, yy, 1); word[yy] = nw
            width[xx] = aw - w
            log.append((1, xx, yy))
    final_top = []
    u = nxt[0][0]
    while u:
        final_top.append(u); u = nxt[0][u]
    bot_start = {}
    acc = 0
    u = nxt[1][0]
    while u:
        bot_start[u] = acc; acc += width[u]; u = nxt[1][u]
    assert acc == m
    # backward pass: F[u] = node u's current state feeds a non-literal (non-empty word) final node
    F = [False] * N
    for u in final_top:
        F[u] = len(word[u]) > 0
    lit_only = 0
    for kind, xx, yy in reversed(log):
        if kind == 2:
            continue
        if kind == 3:          # equal: xx composed, yy absorbed into xx
            c = xx; F[yy] = F[xx]
        elif kind == 0:        # bot wins: xx composed (wx+wy), yy survives with its word; yy's past feeds both
            c = xx; F[yy] = F[yy] or F[xx]
        else:                  # top wins: yy composed, xx survives
            c = yy; F[xx] = F[xx] or F[yy]
        if not F[c]:
            lit_only += 1
    # seal
    bands = []
    it = iter(final_top)
    nid = next(it); in_node = 0; k = 0
    for a in range(256):
        end = k + int(thin[a])
        while k < end:
            wdt = min(end - k, width[nid] - in_node)
            bands.append((k, wdt, bot_start[nid] + in_node, nid, a))
            in_node += wdt; k += wdt
            if in_node == width[nid]:
                nid = next(it, None); in_node = 0
    wl = np.array([len(word[bd[3]]) for bd in bands])
    ref = costs_row(b.id)
    mine = dict(m=m, strips=ns, init_nodes=init_nodes, final_nodes=len(final_top), steps=cnt["steps"],
                bot_wins=cnt["bot_wins"], top_wins=cnt["top_wins"], equal=cnt["equal"], bands=len(bands),
                bands_short=int(((wl > 0) & (wl < INLINE)).sum()), bands_long=int((wl >= INLINE).sum()))
    diff = {kk: (v, int(ref[kk])) for kk, v in mine.items() if int(ref[kk]) != v}
    gaps = sum(1 for q in kindnode if q in (2, 3))
    return dict(cnt=cnt, gg=gg, lit_only=lit_only, bands=bands, wl=wl, diff=diff, init_nodes=init_nodes,
                gap_nodes=gaps, final_nodes=len(final_top), strips=strips, final_empty=sum(1 for u in final_top if not word[u]))


def analyse(i):
    t0 = time.time()
    b = B.load(i)
    n, p, L = b.n, b.p, b.L
    st, ln, by = b.runs()
    r = len(st)
    C = b.C()
    thin = ln <= LIMIT
    fb0 = np.searchsorted(C, st, side="right") - 1
    fb1 = np.searchsorted(C, st + ln - 1, side="right") - 1
    ident = thin & AID[by] & AID[fb0] & AID[fb1]
    prev_ok = np.r_[False, thin[:-1] & AID[by[:-1]]]
    next_ok = np.r_[thin[1:] & AID[by[1:]], False]
    ident2 = ident & prev_ok & next_ok
    cls_run = np.where(~thin, T_, np.where(ident, I_, np.where(ln == 1, N1_, N2_)))
    cls_row = np.repeat(cls_run, ln)
    runid = np.repeat(np.arange(r), ln)
    prun = runid[p]
    if not thin[prun]:
        cls_row[p] = N1_                       # primary split out of a thick run: a retained singleton
    R = b.open_retained(LIMIT)
    m = int(R.sum())
    rows_d = np.flatnonzero(R)
    D = np.full(n, -1, np.int64); D[rows_d] = np.arange(m)
    rows, t, lens = b.tour(R)                  # visits in time order
    cv = cls_row[rows]
    lit = lens == 1
    inl = (lens > 1) & (lens <= INLINE)
    lng = lens > INLINE
    # identifier reference: literal visits in maximal tour-order literal streaks >= 32
    edges = np.flatnonzero(np.diff(np.r_[0, lit.astype(np.int8), 0]))
    s0, s1 = edges[0::2], edges[1::2]
    streak = np.zeros(m, bool)
    for a, z in zip(s0.tolist(), s1.tolist()):
        if z - a >= 32:
            streak[a:z] = True
    out = dict(block=i, n=n, m=m, r=r)
    recs = (ln + CAP - 1) // CAP
    out["runs"] = per_class(np.ones(r, np.int64), cls_run)
    out["records"] = per_class(recs, cls_run)
    out["rows"] = per_class(ln, cls_run)
    out["visits"] = per_class(np.ones(m, np.int64), cv)
    out["lit"] = per_class(lit.astype(np.int64), cv)
    out["inline"] = per_class(inl.astype(np.int64), cv)
    out["long"] = per_class(lng.astype(np.int64), cv)
    out["bytes"] = per_class(lens, cv)
    out["long_bytes"] = per_class(np.where(lng, lens, 0), cv)
    out["streak_visits"] = per_class(streak.astype(np.int64), cv)
    out["streak_total"] = int(streak.sum())
    vis_i2 = ident2[runid[rows]] & (cv == I_)
    out["I2_visits"] = int(vis_i2.sum()); out["I2_streak"] = int((vis_i2 & streak).sum())
    out["w1_visits"] = per_class((ln[runid[rows]] == 1).astype(np.int64), cv)
    # seams: consecutive visits (cyclic tour) and consecutive rows (text order)
    nv = np.roll(cv, -1)
    sv = np.zeros((4, 4), np.int64)
    np.add.at(sv, (cv, nv), 1)
    out["seam_visits"] = sv.tolist()
    isa = b.isa()
    ct = cls_row[isa]
    sr = np.zeros((4, 4), np.int64)
    np.add.at(sr, (ct, np.roll(ct, -1)), 1)
    out["seam_rows"] = sr.tolist()
    # ---- Open replay ----------------------------------------------------------------------------------
    o = open_replay(b, R, cls_row)
    out["open_diff"] = o["diff"]
    out["steps"] = o["cnt"]["steps"]; out["gg_steps"] = o["gg"]; out["lit_only_steps"] = o["lit_only"]
    out["init_nodes"] = o["init_nodes"]; out["gap_nodes"] = o["gap_nodes"]; out["final_nodes"] = o["final_nodes"]
    out["final_empty"] = o["final_empty"]
    bands = o["bands"]; wl = o["wl"]
    nb = len(bands)
    bdst = np.array([bd[2] for bd in bands], np.int64); bw_ = np.array([bd[1] for bd in bands], np.int64)
    cD = cls_row[rows_d]                       # class per D-rank
    chg = np.r_[0, np.cumsum(cD[1:] != cD[:-1])]
    mixed = chg[bdst + bw_ - 1] != chg[bdst]
    bcls = np.where(mixed, 4, cD[bdst])
    kinds = np.where(wl == 0, 0, np.where(wl < INLINE, 1, 2))   # literal / short / long
    bt = np.zeros((3, 5), np.int64)
    np.add.at(bt, (kinds, bcls), 1)
    out["bands_by_kind_class"] = bt.tolist()   # rows: literal, short, long; cols: I N1 N2 T(=0) mixed
    # extra band pieces if a decoder boundary must cut mixed bands: class changes strictly inside bands
    inside = chg[bdst + bw_ - 1] - chg[bdst]
    out["band_cuts_inside"] = int(inside.sum()); out["band_cuts_inside_literal"] = int(inside[kinds == 0].sum())
    # ---- literal rows: maximal literal pieces and overlay pieces (what a direct literal pass emits) -------
    psi = b.psi()
    jmask = R[psi]                              # F-row x with psi(x) retained (x in J = LF(R))
    litD = jmask[rows_d]                        # literal retained rows, D order
    Fb = np.searchsorted(C, rows_d, side="right") - 1
    rows_i = rows_d[np.argsort(L[rows_d], kind="stable")]
    I = np.full(n, -1, np.int64); I[rows_i] = np.arange(m)
    tau = np.where(litD, I[psi[rows_d]] - np.arange(m), -10**12)
    same_piece = litD[1:] & litD[:-1] & (tau[1:] == tau[:-1]) & (Fb[1:] == Fb[:-1])
    out["lit_rows"] = int(litD.sum())
    out["lit_rows_by_class"] = per_class(litD.astype(np.int64), cD)
    out["max_lit_pieces"] = int(litD.sum() - same_piece.sum())
    rowadj = rows_d[1:] == rows_d[:-1] + 1
    ov_same = litD[1:] & litD[:-1] & rowadj & (Fb[1:] == Fb[:-1])
    out["overlay_lit_pieces"] = int(litD.sum() - ov_same.sum())
    out["R_blocks"] = int(1 + np.count_nonzero(~rowadj))
    jr = np.flatnonzero(jmask)
    out["I_gaps_rows"] = int(1 + np.count_nonzero(np.diff(jr) != 1))
    # ---- skip-wiring K=2 (skipwire3/4 definitions), candidate runs restricted to class subsets -------------
    anc = np.zeros(n, bool); anc[rows_d[(D[p] + (np.arange(96) * m) // 96) % m]] = True
    wrow = np.repeat(ln, ln)
    Lrow = np.repeat(by.astype(np.int64), ln)
    Frow = np.searchsorted(C, np.arange(n), side="right") - 1
    y = np.roll(rows, -1)
    base_skp = (wrow >= 2) & (wrow <= LIMIT) & jmask & (np.arange(n) != p) & ~anc
    sk_res = {}
    for sub in [(I_, N1_, N2_)] + [s for s in SUBSETS if s != (I_, N1_, N2_)]:
        allow = np.zeros(4, bool); allow[list(sub)] = True
        skp = base_skp & allow[cls_row]
        s1 = (lit & skp[y]).tolist()
        i_ = 0; dead_by = [0, 0, 0, 0]
        while i_ < m:
            if i_ + 1 < m and s1[i_]:
                dead_by[cv[i_ + 1]] += 1; i_ += 2
            else:
                i_ += 1
        cand_rows = (wrow >= 2) & (wrow <= LIMIT) & allow[cls_row]
        pre = cand_rows & jmask
        name = "".join(CL[c] for c in sub)
        sk_res[name] = dict(dead=sum(dead_by), dead_by=dead_by, j_rows=int(np.sum(s1)),
                            pre_rows=int(pre.sum()), pre_runs=int(np.unique(runid[pre]).size),
                            cand_runs=int(np.sum((ln >= 2) & (ln <= LIMIT) & allow[cls_run])),
                            comp2=int(np.unique(Lrow[skp] * 256 + Frow[skp]).size), skp_rows=int(skp.sum()))
    out["skip"] = sk_res
    # ---- strip exclusivity: classes of non-literal bands crossing each strip --------------------------------
    strips = o["strips"]
    srun = np.full(n, -1, np.int64)
    for si, (s, c, w, tb) in enumerate(strips):
        srun[s:s + w] = si
    cross = [set() for _ in strips]
    steps_by = [0] * 5
    pre_c = np.zeros((3, m + 1), np.int64)
    for c_ in range(3):
        pre_c[c_, 1:] = np.cumsum(cD == c_)
    bmask = np.zeros(nb, np.int64)
    for c_ in range(3):
        bmask |= np.where(pre_c[c_][bdst + bw_] - pre_c[c_][bdst] > 0, 1 << c_, 0)
    steps_mask = [0] * 8; nonlit_mask = [0] * 8; lit_mask = [0] * 8
    for bm, wlen in zip(bmask.tolist(), wl.tolist()):
        (lit_mask if wlen == 0 else nonlit_mask)[bm] += 1
    for (k0, wdt, dst, nid, a), wlen, bc_, bm in zip(bands, wl.tolist(), bcls.tolist(), bmask.tolist()):
        if wlen == 0:
            continue
        xrow = int(rows_d[dst])
        z = int(psi[xrow])
        nst = 0
        while not R[z]:
            cross[srun[z]].add(bc_)
            z = int(psi[z]); nst += 1
        steps_by[bc_] += nst
        steps_mask[bm] += nst
    excl = [0] * 5; multi = 0; excl_rows = [0] * 5; multi_rows = 0
    for si, sset in enumerate(cross):
        w = strips[si][2]
        if len(sset) == 1:
            c_ = next(iter(sset)); excl[c_] += 1; excl_rows[c_] += w
        elif len(sset) > 1:
            multi += 1; multi_rows += w
    out["sim_steps_by_band_class"] = steps_by
    out["sim_steps_by_mask"] = steps_mask; out["nonlit_bands_by_mask"] = nonlit_mask; out["lit_bands_by_mask"] = lit_mask
    out["strips_exclusive_by_band_class"] = excl; out["strips_multi"] = multi
    out["strip_rows_exclusive"] = excl_rows; out["strip_rows_multi"] = multi_rows
    out["strips_uncrossed"] = sum(1 for sset in cross if not sset)
    out["secs"] = round(time.time() - t0, 1)
    return out


if __name__ == "__main__":
    ids = [int(a) for a in sys.argv[1:]]
    assert 1 <= len(ids) <= 8
    for i in ids:
        print(json.dumps(analyse(i)), flush=True)
