#!/usr/bin/env python3
"""R2 cut-orbit-bands: Open's band structure without Rauzy induction (ANALYSIS ONLY, build-free).

Two exact constructions of the forward first return Psi_R in Open's D -> I coordinates, from the
discontinuities of psi (no elimination order):

  (T) "tower": roots = image gaps (maximal F-row blocks of LF(R) inside one F bucket, I-start known
      from Pass-1 counts). A piece P (F-row interval, rigid future, I-start, word node) is intersected
      with the row partition into components (maximal R-blocks; strips = thick runs split at p).
      P cap R-block -> band (D-start, I-start, width, word); P cap strip S -> child LF(P cap S) with word
      byte(S)+word(P). Leaves = bands, internal overlaps = floors (one LF interval-split per crossing).
  (C) "cut traces": every break source (psi-domain cut / LF(R) boundary / F-bucket boundary that is not
      absorbed) is pulled back by LF while it is interior to a thick run; it either lands between two
      R rows (a row-adjacent D-break) or dies. Bands = R-component boundaries + landed traces.

Oracles (sa, T, lcp, the tour) are used ONLY to verify every band (D->I translation, return length,
word bytes) and to compare with Open's exact sealed bands (replayed right-end elimination, as
map/census-tour/elim.py). Every count reported is a property of runs + primary row.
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


# ----------------------------------------------------------------------------------------------
# Open's sealed bands (exact replay; arena = dsl.build_arena_from_strips_rank, loop = elim.py)
# ----------------------------------------------------------------------------------------------
def open_sealed_breaks(b, R_rows, qrank, m):
    """D-break flags (length m-1) of Open's sealed bands, by replaying right-end elimination."""
    sys.path.insert(0, "/home/user/mibz2/research/explorations/bulk-operation-synthesis")
    saved = sys.modules.pop("blocks", None)
    import dsl  # noqa
    sys.path.pop(0)
    if saved is not None:
        sys.modules["blocks"] = saved
    n = b.n
    st, ln, by = b.runs()
    runs = tuple(zip(by.tolist(), ln.tolist()))
    pieces = dsl.split_pieces(runs, b.p, 16)
    thin_canon, _thick, _trows, mm = dsl.hist_from_pieces(pieces)
    assert mm == m
    strips, _dg = dsl.strips_and_dom_gaps_from_pieces(pieces, n)
    top_spec, bot_spec, strip_syms = dsl.build_arena_from_strips_rank(n, m, thin_canon, strips)
    width, word, top, bot = {}, {}, [], []
    for nid, w in top_spec:
        top.append(nid)
        width[nid] = w
        word[nid] = 1 if nid[0] == "s" else 0
    for nid, w in bot_spec:
        bot.append(nid)
        width[nid] = w
        if nid not in word:
            word[nid] = 1 if nid[0] == "s" else 0
    total = sum(width[u] for u in top)
    steps = 0
    # positional index maps make insert_after O(n) list ops; fine at <= 8K nodes
    while total > m and top and bot:
        steps += 1
        x = top[-1]
        y = bot[-1]
        wx, wy = width[x], width[y]
        wn = word[x] + word[y]
        if x == y:
            top.pop(); bot.pop(); total -= wx
        elif wx < wy:
            top.pop(); pos = top.index(y); top.insert(pos + 1, x)
            width[y] = wy - wx; word[x] = wn; total -= wx
        elif wy < wx:
            bot.pop(); pos = bot.index(x); bot.insert(pos + 1, y)
            width[x] = wx - wy; word[y] = wn; total -= wy
        else:
            top.pop(); pos = top.index(y); top[pos] = x; bot.pop()
            word[x] = wn; total -= wx
    ts, acc = {}, 0
    for u in top:
        ts[u] = acc; acc += width[u]
    bs, acc = {}, 0
    for u in bot:
        bs[u] = acc; acc += width[u]
    nodes = list(top)
    W = np.array([width[u] for u in nodes], np.int64)
    TS = np.array([ts[u] for u in nodes], np.int64)
    BS = np.array([bs[u] for u in nodes], np.int64)
    off = np.arange(m) - np.repeat(np.cumsum(W) - W, W)
    j_all = np.repeat(TS, W) + off
    a_all = np.repeat(BS, W) + off
    Lr = b.L[R_rows]
    cnt = np.bincount(Lr, minlength=256)
    Q = np.concatenate(([0], np.cumsum(cnt)))
    node_of_a = np.empty(m, np.int64)
    node_of_a[a_all] = np.repeat(np.arange(len(nodes)), W)
    bucket_of_a = np.empty(m, np.int64)
    bucket_of_a[a_all] = np.searchsorted(Q, j_all, side="right") - 1
    key = node_of_a * 256 + bucket_of_a
    bid = np.unique(key, return_inverse=True)[1].astype(np.int64)
    return np.diff(bid) != 0, steps, len(nodes), int(bid.max() + 1)


# ----------------------------------------------------------------------------------------------
def analyse(i, do_open=True):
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
    R_rows = np.flatnonzero(R)
    Dcum = np.concatenate(([0], np.cumsum(R)))  # D(x) = Dcum[x]
    Icum = np.concatenate(([0], np.cumsum(inLFR)))  # I-rank of F-row y in LF(R) = Icum[y]

    # ---- components: row partition into R-blocks and strips (thick runs, split at p) ----
    cb = np.empty(n, bool)
    cb[0] = True
    cb[1:] = (R[1:] != R[:-1]) | (thick[1:] & thick[:-1] & (runidx[1:] != runidx[:-1]))
    cstart = np.flatnonzero(cb).astype(np.int64)
    cend = np.append(cstart[1:], n)
    cR = R[cstart]
    n_comp = len(cstart)
    n_strips = int((~cR).sum())
    n_rblocks = int(cR.sum())
    c_lf = lf[cstart]  # LF base of each component (meaningful for strips)
    c_byte = L[cstart].astype(np.int64)
    c_D = Dcum[cstart]

    # strip images: LF(S) = [c_lf, c_lf + w); how many components does each overlap?
    sidx = np.flatnonzero(~cR)
    s_w = cend[sidx] - cstart[sidx]
    s_f = c_lf[sidx]
    s_first = np.searchsorted(cstart, s_f, side="right") - 1
    s_last = np.searchsorted(cstart, s_f + s_w - 1, side="right") - 1
    s_span = s_last - s_first + 1
    s_nested = (s_span == 1) & (~cR[s_first])
    img_span = np.zeros(n_comp, np.int64)
    img_span[sidx] = s_span

    # ---- roots: image gaps = maximal F-row blocks inside LF(R) and one F bucket ----
    g_head = inLFR.copy()
    g_head[1:] &= ~(inLFR[:-1] & (F[1:] == F[:-1]))
    g_start = np.flatnonzero(g_head).astype(np.int64)
    # end of each block: next position where inLFR breaks or F changes
    brk = np.ones(n + 1, bool)
    brk[1:n] = ~(inLFR[1:] & inLFR[:-1] & (F[1:] == F[:-1]))
    # block end = first position > start where brk true (or n), restricted to inLFR
    nxt = np.flatnonzero(brk)
    g_end = nxt[np.searchsorted(nxt, g_start, side="right")]
    g_end = np.minimum(g_end, n)
    assert int((g_end - g_start).sum()) == m
    n_roots = len(g_start)

    # ---- tower BFS ----
    # node table: byte, parent (root nodes: byte = F byte of root, parent -1)
    node_byte = [F[g_start].astype(np.int64)]
    node_par = [np.full(n_roots, -1, np.int64)]
    node_depth = [np.zeros(n_roots, np.int64)]
    nn = n_roots
    pf = g_start.copy()
    pw = g_end - g_start
    pI = Icum[g_start]
    pnode = np.arange(n_roots, dtype=np.int64)
    pS = np.full(n_roots, -1, np.int64)  # strip whose image contains the piece (-1 root)
    depth = 0
    bands = []  # (Dstart, Istart, width, node, depth)
    stats = dict(pieces=0, overlaps=0, floors=0, pieces_nested=0, pieces_single=0, pieces_multi=0,
                 overlaps_in_multi=0)
    level_rows = []
    while len(pf):
        k = len(pf)
        stats["pieces"] += k
        first = np.searchsorted(cstart, pf, side="right") - 1
        last = np.searchsorted(cstart, pf + pw - 1, side="right") - 1
        cnt = last - first + 1
        # classify pieces by how their containing strip image splits
        if depth > 0:
            stats["pieces_nested"] += int(s_nested_comp[pS].sum())
        stats["pieces_single"] += int((cnt == 1).sum())
        stats["pieces_multi"] += int((cnt > 1).sum())
        stats["overlaps_in_multi"] += int(cnt[cnt > 1].sum())
        tot = int(cnt.sum())
        stats["overlaps"] += tot
        rep = np.repeat(np.arange(k), cnt)
        offs = np.arange(tot) - np.repeat(np.cumsum(cnt) - cnt, cnt)
        comp = first[rep] + offs
        os_ = np.maximum(pf[rep], cstart[comp])
        oe_ = np.minimum(pf[rep] + pw[rep], cend[comp])
        assert (oe_ > os_).all()
        isR = cR[comp]
        # bands
        bR = np.flatnonzero(isR)
        bands.append(np.stack([c_D[comp[bR]] + (os_[bR] - cstart[comp[bR]]),
                               pI[rep[bR]] + (os_[bR] - pf[rep[bR]]),
                               oe_[bR] - os_[bR], pnode[rep[bR]],
                               np.full(len(bR), depth, np.int64)], 1))
        # children
        cS = np.flatnonzero(~isR)
        stats["floors"] += len(cS)
        level_rows.append((depth, k, tot, len(bR), len(cS)))
        cc = comp[cS]
        nf = c_lf[cc] + (os_[cS] - cstart[cc])
        nw = oe_[cS] - os_[cS]
        nI = pI[rep[cS]] + (os_[cS] - pf[rep[cS]])
        nid = nn + np.arange(len(cS), dtype=np.int64)
        node_byte.append(c_byte[cc])
        node_par.append(pnode[rep[cS]])
        node_depth.append(np.full(len(cS), depth + 1, np.int64))
        nn += len(cS)
        pf, pw, pI, pnode, pS = nf, nw, nI, nid, cc
        depth += 1
        if depth == 1:
            s_nested_comp = np.zeros(n_comp, bool)
            s_nested_comp[sidx] = s_nested
    bands = np.concatenate(bands)
    node_byte = np.concatenate(node_byte)
    node_par = np.concatenate(node_par)
    node_depth = np.concatenate(node_depth)
    nb = len(bands)
    o = np.argsort(bands[:, 0], kind="stable")
    bands = bands[o]
    assert int(bands[:, 2].sum()) == m
    assert (np.diff(bands[:, 0]) == bands[:-1, 2]).all()  # D-starts tile [0, m)

    # ---- oracle verification of every band ----
    tr, tt, tl = b.tour(R)
    rank_of = np.full(n, -1, np.int64)
    rank_of[R_rows] = np.arange(m)
    trk = rank_of[tr]
    jof = np.empty(m, np.int64)
    jof[trk] = np.arange(m)
    ell = tl[jof]  # return length of R-rank a
    psiR = trk[(jof + 1) % m]
    Lr = L[R_rows]
    order = np.lexsort((R_rows, Lr))
    qrank = np.empty(m, np.int64)
    qrank[order] = np.arange(m)
    W = bands[:, 2]
    off = np.arange(m) - np.repeat(np.cumsum(W) - W, W)
    a_all = np.repeat(bands[:, 0], W) + off
    j_all = np.repeat(bands[:, 1], W) + off
    ok_map = bool((qrank[psiR[a_all]] == j_all).all())
    ok_len = bool((ell[a_all] == np.repeat(bands[:, 4], W) + 1).all())
    # word bytes: band word = node path; compare with T at the band's first row (all bands)
    sa = b.sa.astype(np.int64)
    T = b.T
    first_rows = R_rows[bands[:, 0]]
    words_ok = True
    words = []
    nodes_b = bands[:, 3]
    for q in range(nb):
        v = int(nodes_b[q])
        wb = []
        while v >= 0:
            wb.append(int(node_byte[v]))
            v = int(node_par[v])
        k_ = len(wb)
        t0 = int(sa[first_rows[q]])
        idx = (np.arange(t0, t0 + k_)) % n
        if not np.array_equal(T[idx], np.array(wb, np.uint8)):
            words_ok = False
        words.append(bytes(wb))
    # ---- comparison with Open's sealed bands and maximal bands ----
    tow_break = np.zeros(m - 1, bool)
    tow_break[bands[1:, 0] - 1] = True
    res = dict(id=i, n=n, m=m, r=r, p=p, n_comp=n_comp, n_strips=n_strips, n_rblocks=n_rblocks,
               n_roots=n_roots, bands_tower=nb, ok_map=ok_map, ok_len=ok_len, words_ok=words_ok,
               max_depth=int(depth - 1), **stats)
    lv = np.array(level_rows, np.int64)
    res["floors_by_depth_log2"] = [int(lv[(lv[:, 0] >= (0 if k == 0 else 2 ** (k - 1))) & (lv[:, 0] < 2 ** k), 4].sum()) for k in range(0, 13)]
    res["bands_by_depth_log2"] = [int(lv[(lv[:, 0] >= (0 if k == 0 else 2 ** (k - 1))) & (lv[:, 0] < 2 ** k), 3].sum()) for k in range(0, 13)]
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R_rows[-1] + 1], R_rows[:-1] + 1)
    eqw = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1])
    qn = qrank[psiR]
    band_un = eqw & (qn[1:] == qn[:-1] + 1)
    res["maximal_bands"] = int((~band_un).sum() + 1)
    res["tower_valid_vs_maximal"] = bool((tow_break | ~band_un).all() and not (band_un & tow_break & False).any())
    res["tower_breaks_not_maximal"] = int((tow_break & band_un).sum())
    if do_open:
        obrk, steps, nodes, ob = open_sealed_breaks(b, R_rows, qrank, m)
        res["open_bands"] = ob
        res["open_steps"] = steps
        res["open_nodes"] = nodes
        res["tower_eq_open_breaks"] = bool((obrk == tow_break).all())
        res["breaks_tower_only"] = int((tow_break & ~obrk).sum())
        res["breaks_open_only"] = int((obrk & ~tow_break).sum())
    c = COSTS[i]
    res["costmap_bands"] = int(c["bands"])
    res["costmap_steps"] = int(c["steps"])
    res["costmap_init_nodes"] = int(c["init_nodes"])
    res["costmap_put_bytes"] = int(c["put_bytes"])
    res["costmap_puts"] = int(c["puts"])

    # ---- words: band word statistics ----
    wl = bands[:, 4] + 1
    res["band_word_bytes"] = int(wl.sum())
    res["band_floors"] = int((wl - 1).sum())  # sum over bands of (k-1) = floors without sharing
    res["bands_literal"] = int((wl == 1).sum())
    res["bands_short"] = int(((wl >= 2) & (wl <= 16)).sum())
    res["bands_long"] = int((wl > 16).sum())
    uw = set(words)
    res["distinct_words"] = len(uw)
    res["distinct_word_bytes"] = sum(len(x) for x in uw)
    uwl = [x for x in uw if len(x) > 16]
    res["distinct_long_words"] = len(uwl)
    res["distinct_long_bytes"] = sum(len(x) for x in uwl)
    res["distinct_short_words"] = sum(1 for x in uw if 2 <= len(x) <= 16)
    # long words that are suffixes of another distinct long word (end-aligned pointer sharing)
    # and the suffix trie (distinct suffixes) / prefix trie (distinct prefixes) of distinct words
    rev = sorted(x[::-1] for x in uw)
    suf_nodes = 0
    prev = b""
    for x in rev:
        lc = 0
        mx = min(len(x), len(prev))
        while lc < mx and x[lc] == prev[lc]:
            lc += 1
        suf_nodes += len(x) - lc
        prev = x
    res["suffix_trie_nodes"] = suf_nodes
    fw = sorted(uw)
    pre_nodes = 0
    prev = b""
    for x in fw:
        lc = 0
        mx = min(len(x), len(prev))
        while lc < mx and x[lc] == prev[lc]:
            lc += 1
        pre_nodes += len(x) - lc
        prev = x
    res["prefix_trie_nodes"] = pre_nodes
    res["tower_nodes"] = int(nn)  # roots + floors

    # ---- (C) cut traces: break sources pulled back by LF ----
    A_ = inLFR[:-1]
    B_ = inLFR[1:]
    sameF = F[:-1] == F[1:]
    pid = runidx[psi]
    samepiece = pid[:-1] == pid[1:]
    merge = A_ & B_ & sameF
    cont = (~A_) & (~B_) & samepiece
    brk_src = ~(merge | cont)
    sameRun = runidx[:-1] == runidx[1:]
    bothR = R[:-1] & R[1:]
    thickInt = thick[:-1] & thick[1:] & sameRun
    srcs = np.flatnonzero(brk_src) + 1  # boundary index bb: between rows bb-1 and bb
    res["break_sources_all"] = int(len(srcs))
    reach = bothR[srcs - 1] | thickInt[srcs - 1]
    res["break_sources_reachable"] = int(reach.sum())
    pos = srcs[reach]
    d = np.zeros(len(pos), np.int64)
    landed_pos, landed_d = [], []
    crossings = 0
    dead_crossings = 0
    act = np.arange(len(pos))
    cur = pos.copy()
    dead_cnt = 0
    while len(act):
        cb_ = cur - 1
        land = bothR[cb_]
        go = thickInt[cb_]
        landed_pos.append(cur[land]); landed_d.append(d[act[land]])
        dead = ~(land | go)
        dead_cnt += int(dead.sum())
        dead_crossings += int(d[act[dead]].sum())
        act = act[go]
        cur = lf[cur[go]]
        d[act] += 1
        crossings += len(act)
    landed_pos = np.concatenate(landed_pos) if landed_pos else np.zeros(0, np.int64)
    landed_d = np.concatenate(landed_d) if landed_d else np.zeros(0, np.int64)
    res["traces_landed"] = int(len(landed_pos))
    res["traces_dead"] = dead_cnt
    res["trace_crossings"] = int(crossings)
    res["trace_crossings_landed"] = int(landed_d.sum())
    res["trace_crossings_dead"] = int(dead_crossings)
    res["trace_max_depth"] = int(landed_d.max()) if len(landed_d) else 0
    res["fwd_floors_eq_tower_floors"] = bool(n_strips + crossings == stats["floors"])
    # cut-trace band partition
    cut_break = np.zeros(m - 1, bool)
    nonadj = R_rows[1:] != R_rows[:-1] + 1
    cut_break |= nonadj
    la = Dcum[landed_pos] - 1  # D-pair index a for boundary between rows x and x+1 = R-rank of x
    cut_break[la] = True
    res["component_breaks"] = int(nonadj.sum())
    res["bands_cut"] = int(cut_break.sum() + 1)
    res["cut_eq_tower"] = bool((cut_break == tow_break).all())
    # strips / images
    res["strip_images_nested"] = int(s_nested.sum())
    res["strip_image_span_sum"] = int(s_span.sum())
    res["strip_image_span_max"] = int(s_span.max())
    res["secs"] = round(time.time() - T0, 2)
    return res


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1:]] or [1]
    for i in ids:
        print(json.dumps(analyse(i)), flush=True)
