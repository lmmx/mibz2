"""Check of R4 offset-rule-visits: Open's construction from (L, p) ONLY, as a decoder has it.

Retained set, auxiliary arena, right-end elimination and seal: an exact copy of the logic in
map/open-structure/verify.py (itself an exact mirror of dsl.py and out_scratch_flat.rs:723-864, checked there
against block-costs.tsv on 12 blocks).  No sa / T / lcp / isa is read here.  Output: Open's links in D-rank
coordinates with REAL codes as the seal assigns them (src/open/endpoint/out_scratch_flat.rs, open-structure 1.5):
  word length 1 (nodeword empty)       -> literal code = terminating byte a (0..255, shared by every literal band of a)
  nodeword 1..15 bytes (word 2..16 B)  -> FRESH inline code per band (never deduplicated)
  nodeword >= 16 bytes (word >= 17 B)  -> LONG code, deduplicated by content (assumed perfect: favourable to RIF)
links[dst + i] = code << bits | Q[k0 + i]   (Q = D o I^-1, the concatenated per-byte thin queues)
"""
from __future__ import annotations

import numpy as np

LIMIT = 16
INLINE = 16


def runs_of(L):
    n = len(L)
    head = np.ones(n, bool)
    head[1:] = L[1:] != L[:-1]
    st = np.flatnonzero(head)
    ln = np.diff(np.append(st, n))
    return st, ln, L[st]


def retained(L, p, limit=LIMIT):
    st, ln, _ = runs_of(L)
    keep = np.repeat(ln <= limit, ln)
    keep[p] = True
    return keep


def open_bands(L, p):
    """Open's seal output from (L, p): bands (k0, width, dst, node, byte) and node words."""
    n = len(L)
    st, ln, by = runs_of(L)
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
    R = retained(L, p)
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

    steps = 0
    left = n
    guard = 0
    while left:
        guard += 1
        if guard > 4 * n + 16:
            raise RuntimeError("elimination did not terminate")
        xx, yy = prv[0][0], prv[1][0]
        aw, bw = width[xx], width[yy]
        w = min(aw, bw)
        steps += 1
        left -= w
        if xx == yy:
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
    assert acc == m and sum(width[u] for u in final_top) == m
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
    return dict(n=n, m=m, R=R, bands=bands, word=word, steps=steps, final_nodes=len(final_top), strips=ns)


def links(L, p):
    """Open's links in D-rank coordinates: succ (next field), code (real seal code), ell (word length),
    cont (word id by CONTENT, the inventor's oracle notion), and the word bytes of every code."""
    ob = open_bands(L, p)
    m, R, bands, word = ob["m"], ob["R"], ob["bands"], ob["word"]
    rows_d = np.flatnonzero(R)
    Q = np.argsort(L[rows_d], kind="stable").astype(np.int64)      # I-rank -> D-rank
    succ = np.empty(m, np.int64)
    code = np.empty(m, np.int64)
    cont = np.empty(m, np.int64)
    ell = np.empty(m, np.int64)
    bandof = np.empty(m, np.int64)
    kind = np.empty(m, np.int8)            # 0 literal, 1 inline, 2 long
    code_word = {}                          # code -> bytes
    long_id, cont_id = {}, {}
    next_code = 256
    for j, (k0, wdt, dst, nd, a) in enumerate(bands):
        nw = word[nd]
        wd = nw + bytes([a])
        succ[dst:dst + wdt] = Q[k0:k0 + wdt]
        if len(nw) == 0:
            c = a
            kd = 0
        elif len(nw) < INLINE:
            c = next_code; next_code += 1
            kd = 1
        else:
            if wd not in long_id:
                long_id[wd] = next_code; next_code += 1
            c = long_id[wd]
            kd = 2
        code_word[c] = wd
        code[dst:dst + wdt] = c
        cont[dst:dst + wdt] = cont_id.setdefault(wd, len(cont_id))
        ell[dst:dst + wdt] = len(wd)
        bandof[dst:dst + wdt] = j
        kind[dst:dst + wdt] = kd
    p_d = int(np.searchsorted(rows_d, p))
    assert rows_d[p_d] == p
    return dict(n=ob["n"], m=m, rows_d=rows_d, succ=succ, code=code, cont=cont, ell=ell, bandof=bandof,
                kind=kind, code_word=code_word, n_codes=next_code, bands=len(bands), dp=p_d,
                steps=ob["steps"], strips=ob["strips"],
                bands_short=sum(1 for b in bands if 0 < len(word[b[3]]) < INLINE),
                bands_long=sum(1 for b in bands if len(word[b[3]]) >= INLINE))
