"""Reproduce Open's retained set, auxiliary arena, right-end elimination and seal on captured blocks,
check every count against research/cost-map/results/block-costs.tsv, check the sealed bands against
the oracle first-return map (T, sa are used ONLY as an analysis oracle here), and count the pieces of
the first-return map in several coordinates.

Exact mirror of dsl.py (split_pieces, build_arena_from_strips_rank, elim_from_arena) and of the Rust
seal (src/open/endpoint/out_scratch_flat.rs:723-864), with linked lists instead of list slicing.

usage: python3 verify.py [block ids...]   (default: 1 2)
"""
from __future__ import annotations

import csv
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

LIMIT = 16
INLINE = 16
COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"


def costs_row(i):
    for r in csv.DictReader(open(COSTS), delimiter="\t"):
        if int(r["block"]) == i:
            return {k: (v if k == "removed_mean" else int(v)) for k, v in r.items() if k != "removed_mean"}
    raise KeyError(i)


def breaks(f):
    """number of maximal translation pieces of an array map f on [0, m): 1 + #{k: f[k+1] != f[k]+1}"""
    return 1 + int(np.count_nonzero(np.diff(f) != 1))


def run(i):
    t0 = time.time()
    b = B.load(i)
    n, p, L = b.n, b.p, b.L
    st, ln, by = b.runs()
    # ---- retained set R (dsl.split_pieces = RankGaps.split) --------------------------------------
    pieces = []  # (pos, byte, width, keep)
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
    keep_rows = np.concatenate([np.arange(s, s + w) for s, c, w, k in pieces if k])
    assert np.array_equal(np.flatnonzero(R), keep_rows)
    m = int(R.sum())
    thin = np.bincount(L[R], minlength=256)  # per-byte queue lengths (mark included)
    thin_base = np.concatenate(([0], np.cumsum(thin)))[:256]
    # strips with thin_before (retained rows of the same byte before the strip, row order)
    strips = []
    seen = [0] * 256
    for s, c, w, k in pieces:
        if k:
            seen[c] += w
        else:
            strips.append((s, c, w, seen[c]))
    ns = len(strips)
    # ---- auxiliary arena (dsl.build_arena_from_strips_rank); node ids: 0 sentinel, 1..ns strips ----
    width = [0] + [s[2] for s in strips]
    word = [b""] + [bytes([s[1]]) for s in strips]
    top_dom, bot_dom = [], []  # domain items (top order), domain gaps (bot prefix)
    x = 0
    for si, (s, c, w, tb) in enumerate(strips):
        if x < s:
            width.append(s - x); word.append(b""); g = len(width) - 1
            top_dom.append(g); bot_dom.append(g)
        top_dom.append(si + 1)
        x = s + w
    if x < n:
        width.append(n - x); word.append(b""); g = len(width) - 1
        top_dom.append(g); bot_dom.append(g)
    img = sorted(range(ns), key=lambda j: (strips[j][1], j))
    top_img, bot_img = [], []  # image gaps (top prefix), image items (bot order)
    x = 0
    for j in img:
        s, c, w, tb = strips[j]
        rank = int(thin_base[c]) + tb
        if x < rank:
            width.append(rank - x); word.append(b""); g = len(width) - 1
            top_img.append(g); bot_img.append(g)
        bot_img.append(j + 1)
        x = rank
    if x < m:
        width.append(m - x); word.append(b""); g = len(width) - 1
        top_img.append(g); bot_img.append(g)
    top = top_img + top_dom
    bot = bot_dom + bot_img
    N = len(width)
    init_nodes = N - 1
    assert sum(width[u] for u in top) == sum(width[u] for u in bot) == m + n
    widest = max(width)
    # doubly linked lists, sentinel 0, side 0 = top, side 1 = bot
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

    cnt = dict(steps=0, self_close=0, bot_wins=0, top_wins=0, equal=0, puts=0, put_bytes=0, zorich_batches=0)
    removed = []
    left = n
    last = 9
    while left:
        xx, yy = prv[0][0], prv[1][0]
        aw, bw = width[xx], width[yy]
        w = min(aw, bw)
        kind = 2 if xx == yy else 0 if aw < bw else 1 if bw < aw else 3
        if not (kind < 2 and kind == last):
            cnt["zorich_batches"] += 1
        last = kind
        cnt["steps"] += 1
        removed.append(w)
        left -= w
        if xx == yy:
            cnt["self_close"] += 1
            pop_tail(xx, 0); pop_tail(xx, 1)
            continue
        wx, wy = word[xx], word[yy]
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
    assert acc == m and sum(width[u] for u in final_top) == m
    # ---- seal (out_scratch_flat.rs:723-864) --------------------------------------------------------
    bands = []  # (top_start k, width, dst = bot start, node, byte a)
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
    mine = dict(m=m, strips=ns, init_nodes=init_nodes, final_nodes=len(final_top), **cnt,
                bands=len(bands), bands_short=int(((wl > 0) & (wl < INLINE)).sum()),
                bands_long=int((wl >= INLINE).sum()), removed_sum=sum(removed), removed_max=max(removed))
    ref = costs_row(i)
    diff = {kk: (v, ref[kk]) for kk, v in mine.items() if ref.get(kk) != v}
    # ---- oracle functional view: D-rank, I-rank, first return -------------------------------------
    rows_d = np.flatnonzero(R)                      # D^-1 : D-rank -> row
    D = np.full(n, -1, np.int64); D[rows_d] = np.arange(m)
    rows_i = rows_d[np.argsort(L[rows_d], kind="stable")]   # I^-1 : I-rank -> row, order (L[x], x)
    I = np.full(n, -1, np.int64); I[rows_i] = np.arange(m)
    lf = b.lf()
    assert np.all(np.diff(lf[rows_i]) > 0)           # I-order = F-order of LF(R)
    trows, tt, lens = b.tour(R)                      # R in time order, word lengths
    succ = np.empty(n, np.int64); succ[trows] = np.roll(trows, -1)   # Psi_R
    f_DI = I[succ[rows_d]]                           # D-rank -> I-rank of successor
    g = np.empty(m, np.int64)
    code_ok = 0
    T = b.T.tobytes()
    sa = b.sa.astype(np.int64)
    tl = np.empty(n, np.int64); tl[trows] = lens
    for (k0, wdt, dst, nd, a) in bands:
        g[dst:dst + wdt] = np.arange(k0, k0 + wdt)
        wd = word[nd] + bytes([a])
        xs = rows_d[dst:dst + wdt]
        assert np.all(tl[xs] == len(wd)), (i, k0)
        for xr in xs.tolist():
            s0 = int(sa[xr])
            code_ok += T[s0:s0 + len(wd)] == wd
    funcs_ok = bool(np.array_equal(g, f_DI))
    Q = D[rows_i]                                    # queue concatenation: I-rank -> D-rank
    psi_DD = D[succ[rows_d]]                         # wired links in plain R-rank (D) order
    psi_II = I[succ[rows_i]]
    assert np.array_equal(psi_DD, Q[f_DI])
    # pieces
    code_of_D = np.empty(m, np.int64)
    wid = {}
    for (k0, wdt, dst, nd, a) in bands:
        key = (word[nd], a)
        code_of_D[dst:dst + wdt] = wid.setdefault(key, len(wid))
    brk_DI = np.diff(f_DI) != 1
    brk_word = np.diff(code_of_D) != 0
    out = dict(
        block=i, n=n, m=m, runs=len(st), thin_runs=sum(1 for q in pieces if q[3]), widest=widest,
        P_DI=breaks(f_DI), P_DI_word=1 + int(np.count_nonzero(brk_DI | brk_word)),
        P_DD=breaks(psi_DD), P_II=breaks(psi_II), P_Q=breaks(Q),
        runs_L_R=1 + int(np.count_nonzero(np.diff(L[rows_d]) != 0)),
        distinct_codes=len(wid), distinct_nonliteral=sum(1 for (w_, a_) in wid if w_),
        literal_rows=int(np.count_nonzero(tl[rows_d] == 1)),
        bytes_literal=int(np.count_nonzero(tl[rows_d] == 1)),
        bytes_short=int(tl[rows_d][(tl[rows_d] > 1) & (tl[rows_d] <= INLINE)].sum()),
        bytes_long=int(tl[rows_d][tl[rows_d] > INLINE].sum()),
    )
    inv = np.empty(m, np.int64); inv[f_DI] = np.arange(m)      # LF_R in (I -> D) coordinates
    out["P_ID_inverse"] = breaks(inv)
    out["bucket_splits"] = len(bands) - len(final_top)
    out["P_DI_minus_nodes"] = out["P_DI"] - len(final_top)
    out["code_rows_ok"] = code_ok
    out["funcs_ok"] = funcs_ok
    out["diff_vs_block_costs"] = diff
    out["secs"] = round(time.time() - t0, 1)
    return out


if __name__ == "__main__":
    if sys.argv[1:] == ["spread"]:
        fit, held = B.split()
        ids = [fit[j] for j in (0, 20, 40, 60, 80, 100)] + [held[j] for j in (0, 20, 40, 60, 80, 100)]
    else:
        ids = [int(a) for a in sys.argv[1:]] or [1, 2]
    for i in ids:
        print(run(i), flush=True)
