"""R6 hybrid-regions, decoder 'direct' (thin-row literal pieces without elimination) made exact and counted.

Literal rows Z = R & J (J = LF(R) = rows whose psi-successor is retained).  In Open's auxiliary arena (width m+n:
top = [image gaps, F order] ++ [domain gaps and strips, row order]; bot = [domain gaps, row order] ++
[image gaps and strips, F order]) a literal row z occupies suffix position m+z on BOTH sides (domain gap on top,
image gap on bot), its D-slot D(z) and the I-slot I(psi z); the only path through these positions is the 2-step
literal path.  Deleting them gives a consistent IET of width (m - |Z|) + (n - |Z|) whose first return on the
prefix is exactly the non-literal part of Open's first return, in compressed coordinates.  Literal rows are emitted
directly as overlay pieces (R-block x J-interval x F-bucket).

This script builds the compressed arena from runs (counts only), runs Open's right-end elimination and seal on it,
translates the bands back (splitting where deleted slots intervene), and checks per row that the full function
view (successor I-slot and word, every retained row) equals Open's sealed table (SameFuncView).  Analysis oracles:
none beyond L, p (the check uses Open's own replay).  usage: compress.py IDS... (<= 8 blocks)
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R6/hybrid-regions")
import blocks as B  # noqa: E402

LIMIT = 16


def build(b):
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
    R = b.open_retained(LIMIT)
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
    return n, p, L, R, m, thin, thin_base, strips


def eliminate(width, word, top, bot, total):
    N = len(width)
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

    cnt = dict(steps=0, self_close=0, bot_wins=0, top_wins=0, equal=0, gg=0, puts=0, put_bytes=0)
    left = total
    while left:
        xx, yy = prv[0][0], prv[1][0]
        aw, bw = width[xx], width[yy]
        w = min(aw, bw)
        cnt["steps"] += 1
        left -= w
        if xx == yy:
            cnt["self_close"] += 1
            pop_tail(xx, 0); pop_tail(xx, 1)
            continue
        wx, wy = word[xx], word[yy]
        if not wx and not wy:
            cnt["gg"] += 1
        if wx and wy:
            cnt["puts"] += 1; cnt["put_bytes"] += len(wx) + len(wy)
        nw = wx + wy
        if aw <= bw:
            pop_tail(xx, 0); insert(yy, xx, 0); word[xx] = nw
            if aw == bw:
                cnt["equal"] += 1
                cut(yy, 0); pop_tail(yy, 1)
            else:
                cnt["bot_wins"] += 1
                width[yy] = bw - w
        else:
            cnt["top_wins"] += 1
            pop_tail(yy, 1); insert(xx, yy, 1); word[yy] = nw
            width[xx] = aw - w
    final_top = []
    u = nxt[0][0]
    while u:
        final_top.append(u); u = nxt[0][u]
    bot_start = {}
    acc = 0
    u = nxt[1][0]
    while u:
        bot_start[u] = acc; acc += width[u]; u = nxt[1][u]
    return cnt, final_top, bot_start, acc


def arena(n, m, strips, thin_base, keep_dom_row=None, keep_slot=None):
    """Open's arena (keep_* None) or the compressed arena: gap widths count only kept positions.
    keep_dom_row: bool per row (domain-gap rows kept); keep_slot: bool per I-slot (image-gap slots kept)."""
    ns = len(strips)
    width = [0] + [s[2] for s in strips]
    word = [b""] + [bytes([s[1]]) for s in strips]
    cdom = None if keep_dom_row is None else np.concatenate(([0], np.cumsum(keep_dom_row)))
    cslot = None if keep_slot is None else np.concatenate(([0], np.cumsum(keep_slot)))
    top_dom, bot_dom = [], []
    x = 0
    for si, (s, c, w, tb) in enumerate(strips):
        if x < s:
            gw = (s - x) if cdom is None else int(cdom[s] - cdom[x])
            if gw:
                width.append(gw); word.append(b""); g = len(width) - 1
                top_dom.append(g); bot_dom.append(g)
        top_dom.append(si + 1)
        x = s + w
    if x < n:
        gw = (n - x) if cdom is None else int(cdom[n] - cdom[x])
        if gw:
            width.append(gw); word.append(b""); g = len(width) - 1
            top_dom.append(g); bot_dom.append(g)
    img = sorted(range(ns), key=lambda j: (strips[j][1], j))
    top_img, bot_img = [], []
    x = 0
    for j in img:
        s, c, w, tb = strips[j]
        rank = int(thin_base[c]) + tb
        if x < rank:
            gw = (rank - x) if cslot is None else int(cslot[rank] - cslot[x])
            if gw:
                width.append(gw); word.append(b""); g = len(width) - 1
                top_img.append(g); bot_img.append(g)
        bot_img.append(j + 1)
        x = rank
    if x < m:
        gw = (m - x) if cslot is None else int(cslot[m] - cslot[x])
        if gw:
            width.append(gw); word.append(b""); g = len(width) - 1
            top_img.append(g); bot_img.append(g)
    return width, word, top_img + top_dom, bot_dom + bot_img


def seal(final_top, width, bot_start, thin_axis):
    bands = []
    it = iter(final_top)
    nid = next(it); in_node = 0; k = 0
    for a in range(256):
        end = k + int(thin_axis[a])
        while k < end:
            wdt = min(end - k, width[nid] - in_node)
            bands.append((k, wdt, bot_start[nid] + in_node, nid, a))
            in_node += wdt; k += wdt
            if in_node == width[nid]:
                nid = next(it, None); in_node = 0
    return bands


def run(i):
    t0 = time.time()
    b = B.load(i)
    n, p, L, R, m, thin, thin_base, strips = build(b)
    psi = b.psi()
    lf = b.lf()
    J = R[psi]                                   # row y with psi(y) retained
    Z = R & J                                    # literal rows
    rows_d = np.flatnonzero(R)
    rows_i = rows_d[np.argsort(L[rows_d], kind="stable")]
    slot_lit = R[lf[rows_i]]                     # I-slot k literal iff LF(I^-1 k) retained
    D_lit = J[rows_d]                            # D-slot literal iff its row is in J
    nz = int(Z.sum())
    assert nz == int(slot_lit.sum()) == int(D_lit.sum())
    # ---- Open (reference) ----
    width, word, top, bot = arena(n, m, strips, thin_base)
    o_cnt, o_final, o_bs, acc = eliminate(width, word, top, bot, n)
    assert acc == m
    o_bands = seal(o_final, width, o_bs, thin)
    ref_I = np.empty(m, np.int64); ref_w = [None] * m
    for (k0, wdt, dst, nd, a) in o_bands:
        ref_I[dst:dst + wdt] = np.arange(k0, k0 + wdt)
        wd = word[nd] + bytes([a])
        for q in range(dst, dst + wdt):
            ref_w[q] = wd
    o_lit_bands = sum(1 for bd in o_bands if not word[bd[3]])
    # ---- compressed arena: delete literal positions (domain-gap rows in Z, image-gap slots literal) ----
    keep_dom_row = ~Z                            # strips' rows are never in R, so only domain-gap rows are affected
    keep_slot = ~slot_lit
    width2, word2, top2, bot2 = arena(n, m, strips, thin_base, keep_dom_row, keep_slot)
    c_cnt, c_final, c_bs, acc2 = eliminate(width2, word2, top2, bot2, n - nz)
    m2 = m - nz
    assert acc2 == m2, (acc2, m2)
    thin2 = np.bincount(L[rows_i][~slot_lit], minlength=256)        # compressed I-axis buckets (by L byte)
    c_bands = seal(c_final, width2, c_bs, thin2)
    # translate back: compressed I'-slot -> full I-slot, compressed D'-slot -> full D-slot
    full_slot = np.flatnonzero(~slot_lit)
    full_D = np.flatnonzero(~D_lit)
    got_I = np.full(m, -1, np.int64); got_w = [None] * m
    pieces_back = 0
    for (k0, wdt, dst, nd, a) in c_bands:
        Is = full_slot[k0:k0 + wdt]; Ds = full_D[dst:dst + wdt]
        brk = (np.diff(Is) != 1) | (np.diff(Ds) != 1)
        pieces_back += 1 + int(brk.sum())
        got_I[Ds] = Is
        wd = word2[nd] + bytes([a])
        for q in Ds.tolist():
            got_w[q] = wd
    # literal rows directly: successor slot of literal D-row d is I(psi(rows_d[d])); word = F byte
    Ifull = np.full(n, -1, np.int64); Ifull[rows_i] = np.arange(m)
    C = b.C()
    Fb = (np.searchsorted(C, rows_d, side="right") - 1)
    lit_d = np.flatnonzero(D_lit)
    got_I[lit_d] = Ifull[psi[rows_d[lit_d]]]
    for q, fbyte in zip(lit_d.tolist(), Fb[lit_d].tolist()):
        got_w[q] = bytes([fbyte])
    rowadj = rows_d[1:] == rows_d[:-1] + 1
    same = D_lit[1:] & D_lit[:-1] & rowadj & (Fb[1:] == Fb[:-1])
    overlay = int(D_lit.sum() - same.sum())
    ok_I = bool(np.array_equal(got_I, ref_I))
    ok_w = all(gw == rw for gw, rw in zip(got_w, ref_w))
    # compressed-arena node counts
    out = dict(block=i, m=m, literal_rows=nz, m2=m2, open_steps=o_cnt["steps"], open_gg=o_cnt["gg"],
               open_nongg=o_cnt["steps"] - o_cnt["gg"], comp_steps=c_cnt["steps"], comp_gg=c_cnt["gg"],
               comp_kinds=[c_cnt["bot_wins"], c_cnt["top_wins"], c_cnt["equal"], c_cnt["self_close"]],
               open_kinds=[o_cnt["bot_wins"], o_cnt["top_wins"], o_cnt["equal"], o_cnt["self_close"]],
               open_puts=o_cnt["puts"], comp_puts=c_cnt["puts"], open_put_bytes=o_cnt["put_bytes"], comp_put_bytes=c_cnt["put_bytes"],
               open_init_nodes=len(width) - 1, comp_init_nodes=len(width2) - 1,
               open_final=len(o_final), comp_final=len(c_final), open_bands=len(o_bands), open_lit_bands=o_lit_bands,
               open_nonlit_bands=len(o_bands) - o_lit_bands, comp_bands=len(c_bands), comp_pieces_back=pieces_back,
               overlay_lit_pieces=overlay, funcview_I_equal=ok_I, funcview_word_equal=ok_w,
               secs=round(time.time() - t0, 1))
    return out


if __name__ == "__main__":
    ids = [int(a) for a in sys.argv[1:]]
    assert 1 <= len(ids) <= 8
    for i in ids:
        print(json.dumps(run(i)), flush=True)
