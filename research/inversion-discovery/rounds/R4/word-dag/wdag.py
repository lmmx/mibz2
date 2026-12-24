#!/usr/bin/env python3
"""R4 word-dag: band words as a shared suffix DAG built from the strip IET (ANALYSIS ONLY, build-free).

Per block, from runs + primary row (sa/T/lcp used ONLY to verify words and to count SA-interval holes):
  (BT) R2's backward tower (same future): roots = maximal J-blocks in one F bucket; piece cap R-block ->
       band; piece cap strip S -> child LF(piece cap S), byte(S) prepended. Replicates R2 cob.py counts.
  (CT) content quotient of BT: content(child) = (byte, content(parent)); level-local ids; distinct ids =
       the content-level suffix trie of band words (R2 "suffix_trie_nodes"). Also: content intervals
       (adjacent pieces of one content id merged), I-coherent merges, unary/compacted nodes.
  (FT) forward tower (same past): R-blocks pushed forward by psi, split at F-segment boundaries
       (strip images LF(S), roots); J part -> bands. Prefix content (prefix trie) on FT.
  (SA) for each content node u of CT: |SA(u)| (rows whose right context starts with u) vs |Z_u|, and
       the number of row intervals of Z_u inside SA(u) (holes) -- the backward-search realisation.
"""
import csv
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

COSTS = {}
with open("/home/user/mibz2/research/cost-map/results/block-costs.tsv") as f:
    for r_ in csv.DictReader(f, delimiter="\t"):
        COSTS[int(r_["block"])] = r_


def level_ids(keys):
    """dense ids for keys (np.unique inverse) and count"""
    u, inv = np.unique(keys, return_inverse=True)
    return inv.astype(np.int64), len(u)


def merge_count(cid, a, w):
    """number of maximal row intervals after merging pieces with equal cid that touch in rows"""
    if len(cid) == 0:
        return 0
    o = np.lexsort((a, cid))
    c2, a2, w2 = cid[o], a[o], w[o]
    touch = (c2[1:] == c2[:-1]) & (a2[:-1] + w2[:-1] == a2[1:])
    return int(len(cid) - touch.sum())


def merge_count_I(cid, a, w, I):
    """as merge_count but a merge also needs consecutive I-starts (keeps one D->I translation)"""
    if len(cid) == 0:
        return 0
    o = np.lexsort((a, cid))
    c2, a2, w2, I2 = cid[o], a[o], w[o], I[o]
    touch = (c2[1:] == c2[:-1]) & (a2[:-1] + w2[:-1] == a2[1:]) & (I2[:-1] + w2[:-1] == I2[1:])
    return int(len(cid) - touch.sum())


def analyse(i, do_sa=True):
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
    inJ = R[psi]
    m = int(R.sum())
    R_rows = np.flatnonzero(R)
    Dcum = np.concatenate(([0], np.cumsum(R)))
    Icum = np.concatenate(([0], np.cumsum(inJ)))

    # components (R-blocks / strips split at p)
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
    # R2 backward nesting: LF(S) inside one strip -> no search; span = components overlapped by LF(S)
    s_w0 = cend[sidx] - cstart[sidx]
    s_f0 = c_lf[sidx]
    s_first0 = np.searchsorted(cstart, s_f0, side="right") - 1
    s_last0 = np.searchsorted(cstart, s_f0 + s_w0 - 1, side="right") - 1
    span_c = np.zeros(n_comp, np.int64)
    span_c[sidx] = s_last0 - s_first0 + 1
    nested_c = np.zeros(n_comp, bool)
    nested_c[sidx] = (span_c[sidx] == 1) & (~cR[s_first0])

    # roots
    g_head = inJ.copy()
    g_head[1:] &= ~(inJ[:-1] & (F[1:] == F[:-1]))
    g_start = np.flatnonzero(g_head).astype(np.int64)
    brk = np.ones(n + 1, bool)
    brk[1:n] = ~(inJ[1:] & inJ[:-1] & (F[1:] == F[:-1]))
    nxt = np.flatnonzero(brk)
    g_end = np.minimum(nxt[np.searchsorted(nxt, g_start, side="right")], n)
    assert int((g_end - g_start).sum()) == m
    n_roots = len(g_start)

    # ================= (BT) backward tower with (CT) content quotient =================
    pf = g_start.copy()
    pw = g_end - g_start
    pI = Icum[g_start]
    pc, k0 = level_ids(F[g_start].astype(np.int64))  # content id at depth 0 = F byte
    depth = 0
    st_ = dict(pieces=0, floors=0, unary_pieces=0, multi_pieces=0, content_nodes=0,
               content_unary=0, content_with_bands=0, content_intervals=0, content_intervals_I=0,
               piece_intervals_I=0, roots=n_roots)
    bands = []
    band_cid = []
    # for SA-hole analysis: one representative row + depth per content node, and Z_u size + intervals
    rep_rows, rep_depth, z_size, z_int = [], [], [], []
    st_["content_nodes"] += k0
    pS = np.full(n_roots, -1, np.int64)
    for kk_ in ("bwd_searches", "bwd_jumps", "bwd_nested_pieces", "bwd_log16", "bwd_log2"):
        st_[kk_] = 0
    while len(pf):
        if depth == 0:
            st_["bwd_searches"] += len(pf)
        else:
            nst = nested_c[pS]
            st_["bwd_nested_pieces"] += int(nst.sum())
            sp_ = span_c[pS[~nst]]
            st_["bwd_searches"] += int((~nst).sum())
            st_["bwd_log2"] += int(np.ceil(np.log2(np.maximum(sp_, 1))).sum())
            st_["bwd_log16"] += int(np.ceil(np.log2(np.maximum(sp_, 1)) / 4).sum())
        k = len(pf)
        st_["pieces"] += k
        K = int(pc.max()) + 1
        # content intervals at this level (rows of Z_u = union of pieces of content u)
        st_["content_intervals"] += merge_count(pc, pf, pw)
        st_["content_intervals_I"] += merge_count_I(pc, pf, pw, pI)
        st_["piece_intervals_I"] += merge_count_I(np.zeros(k, np.int64), pf, pw, pI)
        if do_sa:
            # representative row (first row of the first piece) and |Z_u|, #intervals of Z_u per content id
            o = np.lexsort((pf, pc))
            c2, a2, w2 = pc[o], pf[o], pw[o]
            firsts = np.flatnonzero(np.r_[True, c2[1:] != c2[:-1]])
            rep_rows.append(a2[firsts])
            rep_depth.append(np.full(len(firsts), depth, np.int64))
            z_size.append(np.bincount(c2, weights=w2, minlength=K).astype(np.int64))
            touch = np.r_[False, (c2[1:] == c2[:-1]) & (a2[:-1] + w2[:-1] == a2[1:])]
            z_int.append(np.bincount(c2, weights=~touch, minlength=K).astype(np.int64))
        first = np.searchsorted(cstart, pf, side="right") - 1
        last = np.searchsorted(cstart, pf + pw - 1, side="right") - 1
        cnt = last - first + 1
        st_["multi_pieces"] += int((cnt > 1).sum())
        tot = int(cnt.sum())
        rep = np.repeat(np.arange(k), cnt)
        offs = np.arange(tot) - np.repeat(np.cumsum(cnt) - cnt, cnt)
        comp = first[rep] + offs
        os_ = np.maximum(pf[rep], cstart[comp])
        oe_ = np.minimum(pf[rep] + pw[rep], cend[comp])
        isR = cR[comp]
        # unary pieces: exactly one overlap and it is a strip
        single = cnt == 1
        st_["unary_pieces"] += int((single & ~cR[first]).sum())
        bR = np.flatnonzero(isR)
        bands.append(np.stack([c_D[comp[bR]] + (os_[bR] - cstart[comp[bR]]),
                               pI[rep[bR]] + (os_[bR] - pf[rep[bR]]),
                               oe_[bR] - os_[bR], np.full(len(bR), depth, np.int64)], 1))
        band_cid.append(pc[rep[bR]])
        # content nodes with bands / children
        has_band = np.zeros(K, bool)
        has_band[pc[rep[bR]]] = True
        st_["content_with_bands"] += int(has_band.sum())
        cS = np.flatnonzero(~isR)
        st_["floors"] += len(cS)
        cc = comp[cS]
        if depth == 0:
            ent = nested_c[cc]
        else:
            ent = nested_c[cc] & ~nested_c[pS[rep[cS]]]
        st_["bwd_jumps"] += int(ent.sum())
        nf = c_lf[cc] + (os_[cS] - cstart[cc])
        nw = oe_[cS] - os_[cS]
        nI = pI[rep[cS]] + (os_[cS] - pf[rep[cS]])
        parent_c = pc[rep[cS]]
        key = parent_c * 256 + c_byte[cc]
        nc, kn = level_ids(key) if len(key) else (np.zeros(0, np.int64), 0)
        # children per content node (distinct child content ids per parent content id)
        if len(key):
            uk = np.unique(key)
            nchild = np.bincount(uk // 256, minlength=K)
        else:
            nchild = np.zeros(K, np.int64)
        st_["content_unary"] += int(((nchild == 1) & ~has_band).sum())
        st_["content_nodes"] += kn
        pf, pw, pI, pc = nf, nw, nI, nc
        pS = cc
        depth += 1
    bands = np.concatenate(bands)
    band_cid = np.concatenate(band_cid)
    o = np.argsort(bands[:, 0], kind="stable")
    bands, band_cid = bands[o], band_cid[o]
    nb = len(bands)
    assert int(bands[:, 2].sum()) == m
    assert (np.diff(bands[:, 0]) == bands[:-1, 2]).all()
    st_["max_depth"] = depth - 1

    # ---- oracle verification: every band word vs T (word from content ids is implicit; check lengths +
    #      bytes via sa of first row; also check content-equal bands have equal bytes) ----
    sa = b.sa.astype(np.int64)
    T = b.T
    wl = bands[:, 3] + 1
    first_rows = R_rows[bands[:, 0]]
    # word bytes for all bands (vectorised gather), grouped check: same (depth, cid) <=> same word
    tot_b = int(wl.sum())
    bi = np.repeat(np.arange(nb), wl)
    off = np.arange(tot_b) - np.repeat(np.cumsum(wl) - wl, wl)
    wbytes = T[(sa[first_rows][bi] + off) % n]
    # hash words (two independent polynomial hashes) to compare with content ids
    h1 = np.zeros(nb, np.uint64)
    h2 = np.zeros(nb, np.uint64)
    np.add.at(h1, bi, (wbytes.astype(np.uint64) + np.uint64(1)) * (np.uint64(1000003) ** off.astype(np.uint64)))
    np.add.at(h2, bi, (wbytes.astype(np.uint64) + np.uint64(7)) * (np.uint64(998244353) ** off.astype(np.uint64)))
    MULT = np.uint64(0x9E3779B97F4A7C15)
    maxk = int(wl.max())
    powM = np.ones(maxk + 1, np.uint64)
    with np.errstate(over="ignore"):
        for e in range(1, maxk + 1):
            powM[e] = powM[e - 1] * MULT
    hT = np.zeros(nb, np.uint64)
    np.add.at(hT, bi, (wbytes.astype(np.uint64) + np.uint64(1)) * powM[(wl[bi] - 1 - off)])
    keyC = bands[:, 3] * (1 << 32) + band_cid
    _, invC = np.unique(keyC, return_inverse=True)
    keyH = np.stack([wl.astype(np.uint64), h1, h2], 1)
    _, invH = np.unique(keyH, axis=0, return_inverse=True)
    invH = invH.ravel()
    # content ids and word hashes must induce the same partition of bands
    pairs = np.unique(np.stack([invC, invH], 1), axis=0)
    st_["content_eq_word_partition"] = bool(len(pairs) == invC.max() + 1 == invH.max() + 1)
    st_["distinct_words"] = int(invC.max() + 1)
    uw_first = np.unique(invC, return_index=True)[1]
    st_["distinct_word_bytes"] = int(wl[uw_first].sum())
    st_["band_word_bytes"] = tot_b
    st_["band_floors"] = int((wl - 1).sum())
    st_["bands"] = nb
    st_["bands_literal"] = int((wl == 1).sum())
    st_["bands_short"] = int(((wl >= 2) & (wl <= 16)).sum())
    st_["bands_long"] = int((wl > 16).sum())
    longd = wl[uw_first] > 16
    st_["distinct_long_words"] = int(longd.sum())
    st_["distinct_long_bytes"] = int(wl[uw_first][longd].sum())
    # suffix-maximal distinct words (not a proper suffix of another distinct word): contiguous shared layout
    words = [bytes(wbytes[s:s + l]) for s, l in zip((np.cumsum(wl) - wl)[uw_first], wl[uw_first])]
    rev = sorted(w[::-1] for w in words)
    sufmax_bytes = 0
    sufmax_cnt = 0
    for j, x in enumerate(rev):
        if j + 1 < len(rev) and rev[j + 1].startswith(x):
            continue
        sufmax_bytes += len(x)
        sufmax_cnt += 1
    st_["suffix_maximal_words"] = sufmax_cnt
    st_["suffix_maximal_bytes"] = sufmax_bytes
    # R2-style trie counts from words (cross-check of content_nodes)
    suf_nodes, prev = 0, b""
    for x in rev:
        lc, mx = 0, min(len(x), len(prev))
        while lc < mx and x[lc] == prev[lc]:
            lc += 1
        suf_nodes += len(x) - lc
        prev = x
    st_["suffix_trie_nodes_words"] = suf_nodes
    fw = sorted(words)
    pre_nodes, prev = 0, b""
    for x in fw:
        lc, mx = 0, min(len(x), len(prev))
        while lc < mx and x[lc] == prev[lc]:
            lc += 1
        pre_nodes += len(x) - lc
        prev = x
    st_["prefix_trie_nodes_words"] = pre_nodes
    # compacted suffix trie (branching + terminal nodes) = content_nodes - content_unary
    st_["content_compacted"] = st_["content_nodes"] - st_["content_unary"]
    st_["tower_compacted"] = st_["pieces"] - st_["unary_pieces"]
    st_["bwd_events"] = st_["bwd_searches"] + st_["bwd_jumps"]
    st_["strips_nested_bwd"] = int(nested_c.sum())

    # ---- (SA) backward-search realisation: |SA(u)| vs |Z_u| for every content node ----
    if do_sa:
        rr = np.concatenate(rep_rows)
        dd = np.concatenate(rep_depth)
        zs = np.concatenate(z_size)
        zi = np.concatenate(z_int)
        lcp = b.lcp.astype(np.int32)
        # SA(u) for u of length d+1 containing row rr: maximal [lo, hi) around rr with lcp >= d+1 inside.
        # sparse table range-min on lcp, binary search outward (vectorised).
        lg = int(np.floor(np.log2(n))) + 1
        sp = [lcp]
        for kk in range(1, lg):
            prevt = sp[-1]
            h = 1 << (kk - 1)
            sp.append(np.minimum(prevt[:-h], prevt[h:]))

        def rmq(lo, hi):  # min lcp[lo..hi] inclusive, lo <= hi
            ln_ = hi - lo + 1
            kk = np.floor(np.log2(ln_)).astype(np.int64)
            out = np.empty(len(lo), np.int64)
            for v in np.unique(kk):
                s = kk == v
                t = sp[v]
                out[s] = np.minimum(t[lo[s]], t[hi[s] - (1 << v) + 1])
            return out

        need = dd + 1
        # hi: first index j > rr with lcp[j] < need (lcp[j] compares rows j-1, j) -> SA(u) = [lo, hi)
        lo_b = rr + 1
        hi_b = np.full(len(rr), n, np.int64)  # answer in [rr+1, n]
        # binary search on largest x such that min(lcp[rr+1..x]) >= need
        L_ = rr.copy()  # invariant: min(lcp[rr+1..L_]) >= need (empty when L_ == rr)
        H_ = np.full(len(rr), n, np.int64)  # invariant: H_ == n or min(lcp[rr+1..H_]) < need
        while True:
            act = H_ - L_ > 1
            if not act.any():
                break
            mid = (L_ + H_) // 2
            ok = np.zeros(len(rr), bool)
            a_ = np.flatnonzero(act)
            ok[a_] = rmq(lo_b[a_], mid[a_]) >= need[a_]
            L_ = np.where(act & ok, mid, L_)
            H_ = np.where(act & ~ok, mid, H_)
        hi_sa = H_  # rows [rr, H_) satisfy (first row failing is H_)
        # lo: smallest y <= rr with min(lcp[y+1..rr]) >= need
        L2 = np.full(len(rr), -1, np.int64)  # invariant: L2 == -1 or min(lcp[L2+1..rr]) < need
        H2 = rr.copy()  # invariant: min(lcp[H2+1..rr]) >= need (empty when H2 == rr)
        while True:
            act = H2 - L2 > 1
            if not act.any():
                break
            mid = (L2 + H2) // 2
            ok = np.zeros(len(rr), bool)
            a_ = np.flatnonzero(act)
            ok[a_] = rmq(mid[a_] + 1, rr[a_]) >= need[a_]
            H2 = np.where(act & ok, mid, H2)
            L2 = np.where(act & ~ok, mid, L2)
        lo_sa = H2
        sa_size = hi_sa - lo_sa
        assert (sa_size >= zs).all()
        st_["sa_rows_total"] = int(sa_size.sum())
        st_["z_rows_total"] = int(zs.sum())
        st_["sa_exact_nodes"] = int((sa_size == zs).sum())
        st_["z_intervals_total"] = int(zi.sum())
        st_["z_single_interval_nodes"] = int((zi == 1).sum())
        # holes inside SA(u): maximal non-Z intervals inside [lo,hi) = roughly z_intervals - 1 + edge gaps
        st_["sa_nodes"] = int(len(rr))

    # ================= (FT) forward tower (same past) with prefix content =================
    # F-segments in F order: strip images (target = strip start) and roots (exit, I-start)
    s_f = c_lf[sidx]
    s_w = cend[sidx] - cstart[sidx]
    seg_a = np.concatenate([s_f, g_start])
    seg_w = np.concatenate([s_w, g_end - g_start])
    seg_isroot = np.concatenate([np.zeros(len(sidx), bool), np.ones(n_roots, bool)])
    seg_tgt = np.concatenate([cstart[sidx], Icum[g_start]])  # strip start row, or root I-start
    o = np.argsort(seg_a, kind="stable")
    seg_a, seg_w, seg_isroot, seg_tgt = seg_a[o], seg_w[o], seg_isroot[o], seg_tgt[o]
    assert seg_a[0] == 0 and (seg_a[1:] == seg_a[:-1] + seg_w[:-1]).all() and seg_a[-1] + seg_w[-1] == n
    # forward nesting: strip S (rows) inside one F-segment -> next segment known (no search)
    seg_of_start = np.searchsorted(seg_a, cstart, side="right") - 1
    seg_of_last = np.searchsorted(seg_a, cend - 1, side="right") - 1
    fspan_c = seg_of_last - seg_of_start + 1  # F-segments overlapped by component rows
    fn_c = np.zeros(n_comp, bool)
    fn_c[sidx] = fspan_c[sidx] == 1
    fn_root_c = fn_c & seg_isroot[seg_of_start]
    # fn chains: S -> target strip of its F-segment (strip image), until a non-fn strip or a root exit
    tgt_row = np.where(seg_isroot[seg_of_start], -1, seg_tgt[seg_of_start])
    fpar = np.full(n_comp, -1, np.int64)
    fnS = np.flatnonzero(fn_c & ~fn_root_c)
    fpar[fnS] = np.searchsorted(cstart, tgt_row[fnS], side="right") - 1
    fchain = fn_c.astype(np.int64)  # strips traversed rigidly from S (S itself counts)
    cur = fpar.copy()
    while True:
        act = (cur >= 0) & fn_c[np.maximum(cur, 0)]
        if not act.any():
            break
        fchain[act] += 1
        cur = np.where(act, np.where(fn_root_c[np.maximum(cur, 0)], -1, fpar[np.maximum(cur, 0)]), -1)
    # start: R-blocks; current rows = the R rows themselves (y_0 = x)
    rb = np.flatnonzero(cR)
    qa = cstart[rb].copy()
    qw = (cend[rb] - cstart[rb]).copy()
    qD = c_D[rb].copy()
    qc = np.zeros(len(qa), np.int64)
    fstep = 0
    fst = dict(fwd_pieces=0, fwd_floors=0, fwd_unary=0, fwd_multi=0, fwd_content_nodes=0,
               fwd_content_intervals=0, fwd_content_intervals_prev=0)
    fbands = []
    for kk_ in ("fwd_searches", "fwd_jumps", "fwd_nested_pieces", "fwd_log16", "fwd_log2", "fwd_rblock_overlaps"):
        fst[kk_] = 0
    qS = np.full(len(qa), -1, np.int64)  # component (strip) holding the piece rows; -1 at step 0
    qparent_fn = np.zeros(len(qa), bool)
    qh = np.zeros(len(qa), np.uint64)
    fhash = []
    lv_par, lv_bands, lv_ev, lv_srch = [], [], [], []
    fst["fwd_sync_intervals"] = 0
    while len(qa):
        k = len(qa)
        fst["fwd_pieces"] += k
        if fstep > 0:
            fst["fwd_floors"] += k
            fst["fwd_floor_width_sum"] = fst.get("fwd_floor_width_sum", 0) + int(qw.sum())
            qS = np.searchsorted(cstart, qa, side="right") - 1
            nst = fn_c[qS]
            fst["fwd_nested_pieces"] += int(nst.sum())
            fst["fwd_searches"] += int((~nst).sum())
            sp_ = fspan_c[qS[~nst]]
            fst["fwd_walk_searches"] = fst.get("fwd_walk_searches", 0) + int((~nst).sum())
            fst["fwd_span_gt16"] = fst.get("fwd_span_gt16", 0) + int((sp_ > 16).sum())
            fst["fwd_log2"] += int(np.ceil(np.log2(np.maximum(sp_, 1))).sum())
            fst["fwd_log16"] += int(np.ceil(np.log2(np.maximum(sp_, 1)) / 4).sum())
            fst["fwd_jumps"] += int((nst & ~qparent_fn).sum())
            lv_ev.append((~nst) | (nst & ~qparent_fn))
            lv_srch.append(~nst)
            # synchronous merge: pieces touching in rows inside the same strip at this step
            o_ = np.argsort(qa, kind="stable")
            a_s, w_s, S_s = qa[o_], qw[o_], qS[o_]
            tch = (a_s[:-1] + w_s[:-1] == a_s[1:]) & (S_s[:-1] == S_s[1:])
            fst["fwd_sync_intervals"] += int(k - tch.sum())
        else:
            fst["fwd_searches"] += k  # R-block pieces take their F-segment overlaps from the overlay
            lv_ev.append(np.ones(k, bool))
            lv_srch.append(np.ones(k, bool))
        first = np.searchsorted(seg_a, qa, side="right") - 1
        last = np.searchsorted(seg_a, qa + qw - 1, side="right") - 1
        cnt = last - first + 1
        fst["fwd_multi"] += int((cnt > 1).sum())
        fst["fwd_overlaps_multi"] = fst.get("fwd_overlaps_multi", 0) + int(cnt[cnt > 1].sum())
        fst["fwd_unary"] += int(((cnt == 1) & ~seg_isroot[first]).sum())
        tot = int(cnt.sum())
        rep = np.repeat(np.arange(k), cnt)
        offs = np.arange(tot) - np.repeat(np.cumsum(cnt) - cnt, cnt)
        sg = first[rep] + offs
        os_ = np.maximum(qa[rep], seg_a[sg])
        oe_ = np.minimum(qa[rep] + qw[rep], seg_a[sg] + seg_w[sg])
        byte_now = F[os_].astype(np.int64)
        key = qc[rep] * 256 + byte_now
        kc, nk = level_ids(key)
        fst["fwd_content_nodes"] += nk
        fst["fwd_content_intervals"] += merge_count(kc, os_, oe_ - os_)
        hh = qh[rep] * MULT + (byte_now.astype(np.uint64) + np.uint64(1))
        isroot = seg_isroot[sg]
        Dsub = qD[rep] + (os_ - qa[rep])
        bR = np.flatnonzero(isroot)
        fhash.append(hh[bR])
        fbands.append(np.stack([Dsub[bR], seg_tgt[sg[bR]] + (os_[bR] - seg_a[sg[bR]]),
                                oe_[bR] - os_[bR], np.full(len(bR), fstep, np.int64)], 1))
        if fstep == 0:
            fst["fwd_rblock_overlaps"] += tot
        lv_bands.append(np.bincount(rep[bR], minlength=k))
        cS = np.flatnonzero(~isroot)
        # lane accounting: a lane start = child entering a lane from an R-block (step 0) or a pushed sibling
        nstripc = np.bincount(rep[cS], minlength=k)
        if fstep == 0:
            fst["lane_starts"] = fst.get("lane_starts", 0) + len(cS)
        else:
            fst["lane_starts"] = fst.get("lane_starts", 0) + int(np.maximum(nstripc - 1, 0).sum())
            single_root = (cnt == 1) & seg_isroot[first]
            fst["fwd_walk_multi"] = fst.get("fwd_walk_multi", 0) + int((cnt > 1).sum())
            fst["fwd_walk_overlaps_multi"] = fst.get("fwd_walk_overlaps_multi", 0) + int(cnt[cnt > 1].sum())
            fst["lane_band_exits"] = fst.get("lane_band_exits", 0) + int(single_root.sum())
            fst["scalar_root_overlaps"] = fst.get("scalar_root_overlaps", 0) + int(
                (np.bincount(rep[bR], minlength=k) * (cnt > 1)).sum())
        lv_par.append(rep[cS])
        sgS = sg[cS]
        par_fn = fn_c[qS[rep[cS]]] if fstep > 0 else np.zeros(len(cS), bool)
        qa = seg_tgt[sgS] + (os_[cS] - seg_a[sgS])
        qw = oe_[cS] - os_[cS]
        qD = Dsub[cS]
        qc = kc[cS]
        qh = hh[cS]
        qparent_fn = par_fn
        fstep += 1
    fbands = np.concatenate(fbands)
    fhash = np.concatenate(fhash)
    o = np.argsort(fbands[:, 0], kind="stable")
    fbands = fbands[o]
    fhash = fhash[o]
    fst["fwd_words_ok"] = bool(len(fhash) == nb and (fhash == hT).all())
    fst["fwd_floor_widths_eq_thick"] = bool(fst.get("fwd_floor_width_sum", 0) == n - m)
    fst["fwd_bands"] = len(fbands)
    fst["fwd_eq_bwd_bands"] = bool(len(fbands) == nb and (fbands == bands).all())
    fst["fwd_max_step"] = fstep - 1
    tr, tt, tl = b.tour(R)
    rank_of = np.full(n, -1, np.int64)
    rank_of[R_rows] = np.arange(m)
    trk = rank_of[tr]
    jof = np.empty(m, np.int64)
    jof[trk] = np.arange(m)
    ell = tl[jof]
    psiR = trk[(jof + 1) % m]
    order_ = np.lexsort((R_rows, L[R_rows]))
    qrank = np.empty(m, np.int64)
    qrank[order_] = np.arange(m)
    Wf = fbands[:, 2]
    offf = np.arange(m) - np.repeat(np.cumsum(Wf) - Wf, Wf)
    a_all = np.repeat(fbands[:, 0], Wf) + offf
    j_all = np.repeat(fbands[:, 1], Wf) + offf
    fst["fwd_ok_tile"] = bool(np.array_equal(np.sort(a_all), np.arange(m)))
    fst["fwd_ok_map"] = bool((qrank[psiR[a_all]] == j_all).all())
    fst["fwd_ok_len"] = bool((ell[a_all] == np.repeat(fbands[:, 3] + 1, Wf)).all())
    fst["fwd_events"] = fst["fwd_searches"] + fst["fwd_jumps"]
    # unshared (per band path, P8-style) counts with the same event definition: weight = bands below piece
    nlv = len(lv_bands)
    sub = [None] * nlv
    sub[nlv - 1] = lv_bands[nlv - 1].astype(np.int64)
    for j in range(nlv - 2, -1, -1):
        sub[j] = lv_bands[j] + np.bincount(lv_par[j], weights=sub[j + 1], minlength=len(lv_bands[j])).astype(np.int64)
    fst["unshared_pieces"] = int(sum(s.sum() for s in sub))
    fst["unshared_events"] = int(sum((s * e).sum() for s, e in zip(sub, lv_ev)))
    fst["unshared_searches"] = int(sum((s * e).sum() for s, e in zip(sub, lv_srch)))
    fst["unshared_steps"] = int(sum(s.sum() for s in sub[1:]))
    fst["strips_nested_fwd"] = int(fn_c.sum())
    fst["strips_nested_fwd_root"] = int(fn_root_c.sum())
    fst["fwd_cutlist_entries"] = int(fspan_c[sidx][~fn_c[sidx]].sum())
    fst["fwd_chain_len_sum"] = int(fchain[fn_c].sum())
    fst["fwd_chain_len_max"] = int(fchain.max())
    fst["fwd_chain_len_le16"] = int((fchain[fn_c] <= 16).sum())
    fst["fwd_chain_len_le32"] = int((fchain[fn_c] <= 32).sum())
    fst["fwd_chain_len_le64"] = int((fchain[fn_c] <= 64).sum())
    fst["fwd_overlaps_multi"] = fst.get("fwd_overlaps_multi", 0)
    fst["bwd_cutlist_entries"] = int(span_c[sidx][~nested_c[sidx]].sum())

    c = COSTS[i]
    res = dict(id=i, n=n, m=m, r=r, p=p, n_comp=n_comp, n_strips=int(len(sidx)), n_rblocks=int(cR.sum()),
               open_steps=int(c["steps"]), open_bands=int(c["bands"]), open_puts=int(c["puts"]),
               open_put_bytes=int(c["put_bytes"]), open_init_nodes=int(c["init_nodes"]),
               open_bands_long=int(c["bands_long"]), open_bands_short=int(c["bands_short"]),
               **st_, **fst)
    res["bands_eq_open"] = bool(nb == int(c["bands"]))
    res["secs"] = round(time.time() - T0, 2)
    return res


if __name__ == "__main__":
    args = sys.argv[1:]
    do_sa = True
    if args and args[0] == "--no-sa":
        do_sa = False
        args = args[1:]
    for i in [int(x) for x in args] or [47]:
        print(json.dumps(analyse(i, do_sa=do_sa)), flush=True)
