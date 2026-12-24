#!/usr/bin/env python3
"""R2 cut-orbit-bands: cost-structure census of the backward tower (fast, vectorised; ANALYSIS ONLY).

Same tower as cob.py (roots = image gaps, pieces split at component boundaries, LF per strip), without
the Open replay and without per-band Python word checks (cob.py verified exactness on 9 blocks). Counts
what a charged body would execute:
  - floors (piece x strip overlaps), bands (piece x R-block overlaps), roots, pieces;
  - per piece: is its producing strip NESTED (LF(S) inside one strip: component known, no search) or not
    (search among the s components overlapped by LF(S): span s, linear-scan index, binary steps);
  - chain compression: nested-forest chain lengths; jumps = chain entries;
  - band words (lengths by class, distinct words by 64-bit rolling hash of the tower path);
  - cut traces (break sources, landed, dead, crossings) and their split nested / non-nested.
Usage: cob_cost.py ID ... (or a range spec "k/K" = every K-th chunk k of all 233 ids)
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

MULT = np.uint64(0x9E3779B97F4A7C15)


def analyse(i):
    T0 = time.time()
    b = B.load(i)
    n, L, p = b.n, b.L, b.p
    st, ln, by = b.runs()
    r = len(st)
    R = b.open_retained()
    thick = ~R
    psi = b.psi()
    lf = b.lf()
    F = L[psi]
    runidx = np.repeat(np.arange(r, dtype=np.int64), ln)
    inLFR = R[psi]
    m = int(R.sum())
    Dcum = np.concatenate(([0], np.cumsum(R)))
    Icum = np.concatenate(([0], np.cumsum(inLFR)))
    cb = np.empty(n, bool)
    cb[0] = True
    cb[1:] = (R[1:] != R[:-1]) | (thick[1:] & thick[:-1] & (runidx[1:] != runidx[:-1]))
    cstart = np.flatnonzero(cb).astype(np.int64)
    cend = np.append(cstart[1:], n)
    cR = R[cstart]
    n_comp = len(cstart)
    c_lf = lf[cstart]
    c_byte = L[cstart].astype(np.int64)
    c_D = Dcum[cstart]
    sidx = np.flatnonzero(~cR)
    n_strips = len(sidx)
    s_w = cend[sidx] - cstart[sidx]
    s_f = c_lf[sidx]
    s_first = np.searchsorted(cstart, s_f, side="right") - 1
    s_last = np.searchsorted(cstart, s_f + s_w - 1, side="right") - 1
    s_span = s_last - s_first + 1
    span_c = np.zeros(n_comp, np.int64)
    span_c[sidx] = s_span
    first_c = np.full(n_comp, -1, np.int64)
    first_c[sidx] = s_first
    nested_c = np.zeros(n_comp, bool)
    nested_c[sidx] = (s_span == 1) & (~cR[s_first])
    # nested forest chain length (hops until a non-nested strip): pointer jumping
    par = np.where(nested_c, first_c, -1)
    chain = nested_c.astype(np.int64)  # hops from this strip while nested
    cur = par.copy()
    while True:
        act = (cur >= 0) & nested_c[np.maximum(cur, 0)]
        if not act.any():
            break
        chain[act] += 1
        cur = np.where(act, par[np.maximum(cur, 0)], -1)
    # roots
    g_head = inLFR.copy()
    g_head[1:] &= ~(inLFR[:-1] & (F[1:] == F[:-1]))
    g_start = np.flatnonzero(g_head).astype(np.int64)
    brk = np.ones(n + 1, bool)
    brk[1:n] = ~(inLFR[1:] & inLFR[:-1] & (F[1:] == F[:-1]))
    nxt = np.flatnonzero(brk)
    g_end = np.minimum(nxt[np.searchsorted(nxt, g_start, side="right")], n)
    n_roots = len(g_start)
    # ---- tower BFS with cost counters ----
    pf = g_start.copy()
    pw = g_end - g_start
    pI = Icum[g_start]
    ph = F[g_start].astype(np.uint64)  # rolling hash of the word suffix (path) for distinct-word count
    pS = np.full(n_roots, -1, np.int64)
    depth = 0
    cnt_ = dict(pieces=0, floors=0, bands=0, searches=0, search_span_sum=0, search_log2_sum=0,
                search_linear_sum=0, search_span_le2=0, search_span_le4=0, search_span_le8=0,
                search_span_gt16=0, multi=0, overlaps_multi=0, nested_pieces=0, root_overlaps=0,
                jumps=0, floors_in_nested_chain=0, floors_nested_comp=0, floor_width_sum=0,
                search_log16_sum=0, search_span_max=0)
    band_len = []
    band_hash = []
    band_w = []
    band_D = []
    band_I = []
    search_depth = []
    floors_depth = []
    while len(pf):
        k = len(pf)
        cnt_["pieces"] += k
        first = np.searchsorted(cstart, pf, side="right") - 1
        last = np.searchsorted(cstart, pf + pw - 1, side="right") - 1
        cnt = last - first + 1
        if depth == 0:
            cnt_["root_overlaps"] += int(cnt.sum())
            cnt_["searches"] += k
        else:
            nst = nested_c[pS]
            cnt_["nested_pieces"] += int(nst.sum())
            srch = ~nst
            search_depth.append((depth, int(srch.sum())))
            cnt_["searches"] += int(srch.sum())
            sp = span_c[pS[srch]]
            cnt_["search_span_sum"] += int(sp.sum())
            cnt_["search_log2_sum"] += int(np.ceil(np.log2(np.maximum(sp, 1))).sum())
            cnt_["search_linear_sum"] += int((first[srch] - first_c[pS[srch]] + 1).sum())
            cnt_["search_log16_sum"] += int(np.ceil(np.log2(np.maximum(sp, 1)) / 4).sum())
            if len(sp):
                cnt_["search_span_max"] = max(cnt_["search_span_max"], int(sp.max()))
            cnt_["search_span_le2"] += int((sp <= 2).sum())
            cnt_["search_span_le4"] += int((sp <= 4).sum())
            cnt_["search_span_le8"] += int((sp <= 8).sum())
            cnt_["search_span_gt16"] += int((sp > 16).sum())
        cnt_["multi"] += int((cnt > 1).sum())
        cnt_["overlaps_multi"] += int(cnt[cnt > 1].sum())
        tot = int(cnt.sum())
        rep = np.repeat(np.arange(k), cnt)
        offs = np.arange(tot) - np.repeat(np.cumsum(cnt) - cnt, cnt)
        comp = first[rep] + offs
        os_ = np.maximum(pf[rep], cstart[comp])
        oe_ = np.minimum(pf[rep] + pw[rep], cend[comp])
        isR = cR[comp]
        bR = np.flatnonzero(isR)
        cnt_["bands"] += len(bR)
        band_len.append(np.full(len(bR), depth + 1, np.int64))
        band_hash.append(ph[rep[bR]])
        band_w.append(oe_[bR] - os_[bR])
        band_D.append(c_D[comp[bR]] + (os_[bR] - cstart[comp[bR]]))
        band_I.append(pI[rep[bR]] + (os_[bR] - pf[rep[bR]]))
        cS = np.flatnonzero(~isR)
        cnt_["floors"] += len(cS)
        cnt_["floor_width_sum"] += int((oe_[cS] - os_[cS]).sum())
        floors_depth.append((depth, len(cS)))
        cc = comp[cS]
        # chain entries: floor lands in a nested strip while its producing context was a search/root
        if depth == 0:
            ent = nested_c[cc]
        else:
            ent = nested_c[cc] & ~nested_c[pS[rep[cS]]]
        cnt_["jumps"] += int(ent.sum())
        cnt_["floors_nested_comp"] += int(nested_c[cc].sum())
        pI = pI[rep[cS]] + (os_[cS] - pf[rep[cS]])
        pf = c_lf[cc] + (os_[cS] - cstart[cc])
        pw = oe_[cS] - os_[cS]
        ph = (ph[rep[cS]] * MULT + c_byte[cc].astype(np.uint64) + np.uint64(1)) & np.uint64(0xFFFFFFFFFFFFFFFF)
        pS = cc
        depth += 1
    band_len = np.concatenate(band_len)
    band_hash = np.concatenate(band_hash)
    band_w = np.concatenate(band_w)
    assert int(band_w.sum()) == m
    band_D = np.concatenate(band_D)
    band_I = np.concatenate(band_I)
    # ---- oracle verification of every band (sa/tour used ONLY here) ----
    R_rows = np.flatnonzero(R)
    tr, tt, tl = b.tour(R)
    rank_of = np.full(n, -1, np.int64)
    rank_of[R_rows] = np.arange(m)
    trk = rank_of[tr]
    jof = np.empty(m, np.int64)
    jof[trk] = np.arange(m)
    ell = tl[jof]
    psiR = trk[(jof + 1) % m]
    order = np.lexsort((R_rows, L[R_rows]))
    qrank = np.empty(m, np.int64)
    qrank[order] = np.arange(m)
    off = np.arange(m) - np.repeat(np.cumsum(band_w) - band_w, band_w)
    a_all = np.repeat(band_D, band_w) + off
    j_all = np.repeat(band_I, band_w) + off
    ok_tile = bool(np.array_equal(np.sort(a_all), np.arange(m)))
    ok_map = bool((qrank[psiR[a_all]] == j_all).all())
    ok_len = bool((ell[a_all] == np.repeat(band_len, band_w)).all())
    sd = np.array(search_depth, np.int64) if search_depth else np.zeros((0, 2), np.int64)
    res = dict(id=i, ok_tile=ok_tile, ok_map=ok_map, ok_len=ok_len, p_in_thick=bool(not ((ln[runidx[p]] <= 16))), n=n, m=m, r=r, n_comp=n_comp, n_strips=n_strips, n_rblocks=int(cR.sum()),
               n_roots=n_roots, max_depth=depth - 1, **cnt_)
    res["strips_nested"] = int(nested_c.sum())
    res["strip_span_sum"] = int(s_span.sum())
    res["chain_len_sum_nested"] = int(chain[nested_c].sum())
    res["chain_len_max"] = int(chain.max())
    # band classes and word bytes
    res["bands_literal"] = int((band_len == 1).sum())
    res["bands_short"] = int(((band_len >= 2) & (band_len <= 16)).sum())
    res["bands_long"] = int((band_len > 16).sum())
    res["band_word_bytes"] = int(band_len.sum())
    res["band_word_bytes_long"] = int(band_len[band_len > 16].sum())
    key = band_hash * np.uint64(1315423911) ^ band_len.astype(np.uint64)
    u, ui = np.unique(key, return_index=True)
    ul = band_len[ui]
    res["distinct_words"] = int(len(u))
    res["distinct_word_bytes"] = int(ul.sum())
    res["distinct_long_words"] = int((ul > 16).sum())
    res["distinct_long_bytes"] = int(ul[ul > 16].sum())
    res["distinct_short_words"] = int(((ul >= 2) & (ul <= 16)).sum())
    fd = np.array(floors_depth, np.int64)
    res["floors_depth_ge16"] = int(fd[fd[:, 0] >= 16, 1].sum())
    res["floors_depth_ge64"] = int(fd[fd[:, 0] >= 64, 1].sum())
    res["floors_depth_ge256"] = int(fd[fd[:, 0] >= 256, 1].sum())
    res["levels"] = int(depth)
    res["floor_width_eq_n_minus_m"] = bool(cnt_["floor_width_sum"] == n - m)
    res["bands_eq_rblocks_plus_landed"] = None
    res["searches_depth_ge16"] = int(sd[sd[:, 0] >= 16, 1].sum())
    res["searches_depth_ge64"] = int(sd[sd[:, 0] >= 64, 1].sum())
    res["searches_depth_ge256"] = int(sd[sd[:, 0] >= 256, 1].sum())
    # ---- cut traces ----
    A_ = inLFR[:-1]
    B_ = inLFR[1:]
    sameF = F[:-1] == F[1:]
    pid = runidx[psi]
    merge = A_ & B_ & sameF
    cont = (~A_) & (~B_) & (pid[:-1] == pid[1:])
    brk_src = ~(merge | cont)
    sameRun = runidx[:-1] == runidx[1:]
    bothR = R[:-1] & R[1:]
    thickInt = thick[:-1] & thick[1:] & sameRun
    srcs = np.flatnonzero(brk_src) + 1
    reach = bothR[srcs - 1] | thickInt[srcs - 1]
    cur = srcs[reach]
    res["break_sources_all"] = int(len(srcs))
    res["break_sources_reachable"] = int(reach.sum())
    comp_of_row = np.repeat(np.arange(n_comp), cend - cstart)
    land = dead = cr = cr_nested = 0
    while len(cur):
        land += int(bothR[cur - 1].sum())
        go = thickInt[cur - 1]
        dead += int((~(bothR[cur - 1] | go)).sum())
        cur = cur[go]
        cr += len(cur)
        cr_nested += int(nested_c[comp_of_row[cur]].sum())
        cur = lf[cur]
    res["traces_landed"] = land
    res["traces_dead"] = dead
    res["crossings"] = cr
    res["crossings_from_nested"] = cr_nested
    res["crossings_eq_floors_minus_strips"] = bool(cr == cnt_["floors"] - n_strips)
    res["bands_eq_rblocks_plus_landed"] = bool(cnt_["bands"] == int(cR.sum()) + land)
    res["secs"] = round(time.time() - T0, 2)
    return res


if __name__ == "__main__":
    args = sys.argv[1:]
    if len(args) == 1 and "/" in args[0]:
        k, K = map(int, args[0].split("/"))
        ids = B.ids()[k::K]
    else:
        ids = [int(x) for x in args]
    for i in ids:
        print(json.dumps(analyse(i)), flush=True)
