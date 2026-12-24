"""Decoder-legal mirror of Open's retained set, arena, right-end elimination, seal and wiring from (L, p, LIMIT).

Adapted from map/open-structure/verify.py (itself an exact mirror of dsl.py and out_scratch_flat.rs:723-864), but
returns the objects a decoder actually has: bands (I-start k, width, dst D-start, node, byte a), node words, the
band-start bitmap over D-ranks, and the wired links (code id, next D-rank) = Q o tau. NO oracle input is used.

  build(L, p, limit) -> dict(m, R, D, rows_d, bands, words, band_code, link_code, link_next, word_of_code,
                             band_start, root)
"""
from __future__ import annotations

import numpy as np


def maximal_runs(L):
    n = len(L)
    head = np.ones(n, bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    return st, ln, L[st]


def build(L, p, limit=16):
    L = np.asarray(L, np.uint8)
    n = len(L)
    st, ln, by = maximal_runs(L)
    pieces = []  # (pos, byte, width, keep)
    for s, w, c in zip(st.tolist(), ln.tolist(), by.tolist()):
        if w <= limit:
            pieces.append((s, c, w, True))
        elif s <= p < s + w:
            if s < p:
                pieces.append((s, c, p - s, False))
            pieces.append((p, c, 1, True))
            if p + 1 < s + w:
                pieces.append((p + 1, c, s + w - p - 1, False))
        else:
            pieces.append((s, c, w, False))
    R = np.zeros(n, bool)
    for s, c, w, k in pieces:
        if k:
            R[s:s + w] = True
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
    width = [0] + [s_[2] for s_ in strips]
    word = [b""] + [bytes([s_[1]]) for s_ in strips]
    top_dom, bot_dom = [], []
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
    top_img, bot_img = [], []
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

    left = n
    steps = 0
    self_close = 0
    while left:
        xx, yy = prv[0][0], prv[1][0]
        aw, bw = width[xx], width[yy]
        w = min(aw, bw)
        steps += 1
        left -= w
        if xx == yy:
            self_close += 1
            pop_tail(xx, 0); pop_tail(xx, 1)
            continue
        nw = word[xx] + word[yy]
        if aw <= bw:
            pop_tail(xx, 0); insert(yy, xx, 0); word[xx] = nw
            if aw == bw:
                cut(yy, 0); pop_tail(yy, 1)
            else:
                width[yy] = bw - w
        else:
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
    assert acc == m
    bands = []  # (k, width, dst, node, a)
    it = iter(final_top)
    nid = next(it, None); in_node = 0; k = 0
    for a in range(256):
        end = k + int(thin[a])
        while k < end:
            wdt = min(end - k, width[nid] - in_node)
            bands.append((k, wdt, bot_start[nid] + in_node, nid, a))
            in_node += wdt; k += wdt
            if in_node == width[nid]:
                nid = next(it, None); in_node = 0
    # D-rank, I-rank orders and queues Q (I-rank -> D-rank), all from L and p only
    rows_d = np.flatnonzero(R)
    D = np.full(n, -1, np.int64); D[rows_d] = np.arange(m)
    rows_i = rows_d[np.argsort(L[rows_d], kind="stable")]
    Q = D[rows_i]
    # codes: one id per distinct (node word, a); words = node word + [a]
    code_id = {}
    word_of_code = []
    link_code = np.empty(m, np.int64)
    link_next = np.empty(m, np.int64)
    band_start = np.zeros(m + 1, bool)
    band_of_d = np.empty(m, np.int64)
    for bi, (k0, wdt, dst, nd, a) in enumerate(bands):
        key = (word[nd], a)
        if key not in code_id:
            code_id[key] = len(word_of_code)
            word_of_code.append(word[nd] + bytes([a]))
        c = code_id[key]
        link_code[dst:dst + wdt] = c
        link_next[dst:dst + wdt] = Q[k0:k0 + wdt]
        band_start[dst] = True
        band_of_d[dst:dst + wdt] = bi
    wlen = np.array([len(w_) for w_ in word_of_code], np.int64)
    return dict(n=n, m=m, R=R, D=D, rows_d=rows_d, bands=bands, node_word=word, word_of_code=word_of_code,
                wlen=wlen, link_code=link_code, link_next=link_next, band_start=band_start,
                band_of_d=band_of_d, root=int(D[p]), steps=steps, self_close=self_close,
                final_nodes=len(final_top))


def open_chase(o, limit_steps=None):
    """Open's tour from the mark: spell words along links; returns bytes (pre-RLE1 T) and visit count."""
    m = o["m"]
    out = bytearray()
    d = o["root"]
    lc, ln_, wc = o["link_code"], o["link_next"], o["word_of_code"]
    lc = lc.tolist(); ln_ = ln_.tolist()
    steps = 0
    while True:
        out += wc[lc[d]]
        d = ln_[d]
        steps += 1
        if d == o["root"] or steps > (limit_steps or m):
            break
    return bytes(out), steps
