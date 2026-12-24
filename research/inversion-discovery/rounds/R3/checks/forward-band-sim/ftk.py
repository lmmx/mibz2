"""Checker's independent implementation of R3 forward-band-sim FT (forward interval tower) -- NOT the candidate's code.

Mechanism inputs: maximal L runs (start, width, byte) and the primary row p, plus LIMIT.  Everything below the
`MECHANISM` line is pure Python over runs/strips/pieces (no LF table, no psi, no sa/isa/T):
  split pieces (thin runs, thick fragments split at p), strip list (pos, c, w, tb), per-byte counters, F-start of
  each strip image fimg = C[c] + tb + thick rows of byte c before pos, F-piece table in F order (strip images and
  R-blocks cut at F-buckets, pI running), idx6[b] = piece holding row 64b, the 8-wide pend-window lookup with a
  fallback, the rigid test, precomposed records (zadd, leaf, chain bytes) by memoised walks with an in-progress
  mark, domain-gap roots with D-ranks, and the FT kernel exactly as written in forward-band-sim.md:
      q = lookup(z); t = min(h, pend[q]-z); copy chain[q] at word+d; if t < h push (z+t, h-t, D+t, d);
      d2 = d+len; z2 = z+zadd[q]; leaf -> band (D, t, I=z2, word[:d2]) and pop, else continue (z2, t, D, d2).
Reference: an Open replay (arena, right-end elimination, seal) mirrored from map/open-structure/verify.py and
validated here against research/cost-map/results/block-costs.tsv.
Analysis-only checks (`check_table` uses a numpy LF from L; `spell` + RLE1 + CRC-32 compare with the stored CRC)
never feed the mechanism.
"""
from __future__ import annotations

import csv
import zlib

LIMIT = 16
INLINE = 16
INF = 1 << 40
COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"


def runs_of(L):
    """maximal runs of a byte sequence (list/bytes) -> lists st, ln, ch"""
    st, ln, ch = [], [], []
    n = len(L)
    i = 0
    while i < n:
        c = L[i]
        j = i + 1
        while j < n and L[j] == c:
            j += 1
        st.append(i); ln.append(j - i); ch.append(c)
        i = j
    return st, ln, ch


def split_pieces(st, ln, ch, p, limit):
    """(pos, c, w, keep) in row order: thin runs kept; thick runs are strips; a thick run holding p -> [s,p), {p}, [p+1,e)"""
    out = []
    for s, w, c in zip(st, ln, ch):
        if w <= limit:
            out.append((s, c, w, True))
        elif s <= p < s + w:
            if s < p:
                out.append((s, c, p - s, False))
            out.append((p, c, 1, True))
            if p + 1 < s + w:
                out.append((p + 1, c, s + w - p - 1, False))
        else:
            out.append((s, c, w, False))
    return out


# ============================================================ MECHANISM (runs + p only) =========================
class Table:
    pass


def build(n, pieces, alph=256):
    """strip list, counters, F-piece table, idx6, rigid test, records, roots.  Returns Table with stats."""
    T = Table()
    T.n = n
    cntR = [0] * alph
    cntT = [0] * alph
    strips = []                      # (pos, c, w, tb, thb) in row order
    roots = []                       # (a, h, D) domain gaps in row order
    D = 0
    x = 0                            # end of previous fragment
    for (s, c, w, keep) in pieces:
        if keep:
            cntR[c] += w
            D += w
        else:
            strips.append((s, c, w, cntR[c], cntT[c]))
            cntT[c] += w
    # roots: maximal blocks of R rows between consecutive fragments (row order); D(a) = a - thick rows before a
    thick_before = 0
    x = 0
    for (s, c, w, tb, thb) in strips:
        if s > x:
            roots.append((x, s - x, x - thick_before))
        thick_before += w
        x = s + w
    if n > x:
        roots.append((x, n - x, x - thick_before))
    m = D
    C = [0] * (alph + 1)
    base = [0] * (alph + 1)
    for c in range(alph):
        C[c + 1] = C[c] + cntR[c] + cntT[c]
        base[c + 1] = base[c] + cntR[c]
    assert C[alph] == n and base[alph] == m
    # bucket strips by byte (stable: row order inside a byte)
    byb = [[] for _ in range(alph)]
    for k, (s, c, w, tb, thb) in enumerate(strips):
        byb[c].append(k)
    pstart, ptype, pbyte, pdelta, pI, pfrag = [], [], [], [], [], []
    piece_of_strip = [0] * len(strips)
    for c in range(alph):
        prev = C[c]
        rb = 0                       # R rows of byte c placed so far in F order
        for k in byb[c]:
            s, _, w, tb, thb = strips[k]
            fimg = C[c] + tb + thb
            assert fimg >= prev
            if fimg > prev:          # R-block [prev, fimg)
                pstart.append(prev); ptype.append(0); pbyte.append(c); pdelta.append(0); pI.append(base[c] + rb); pfrag.append(-1)
                rb += fimg - prev
            assert rb == tb
            piece_of_strip[k] = len(pstart)
            pstart.append(fimg); ptype.append(1); pbyte.append(c); pdelta.append(s - fimg); pI.append(-1); pfrag.append(k)
            prev = fimg + w
        if C[c + 1] > prev:
            pstart.append(prev); ptype.append(0); pbyte.append(c); pdelta.append(0); pI.append(base[c] + rb); pfrag.append(-1)
            rb += C[c + 1] - prev
        assert rb == cntR[c]
    P = len(pstart)
    pend = pstart[1:] + [n]
    T.pend_pad = pend + [INF] * 9
    # idx6: piece holding row 64 b (merge), with the per-piece fill counts
    nb = (n + 63) >> 6
    idx6 = [0] * nb
    fill = [0] * P
    q = 0
    for bi in range(nb):
        r = bi << 6
        while pend[q] <= r:
            q += 1
        idx6[bi] = q
        fill[q] += 1
    T.idx6 = idx6
    T.fill = fill
    T.over = 0
    T.scan_hist = {}

    def lookup(z, tag):
        q0 = idx6[z >> 6]
        pp = T.pend_pad
        c = 0
        while c < 8 and pp[q0 + c] <= z:
            c += 1
        if c == 8:
            T.over += 1
            qq = q0 + 8
            while pp[qq] <= z:
                qq += 1
        else:
            qq = q0 + c
        h = T.scan_hist.setdefault(tag, [0] * 9)
        h[c] += 1
        return qq

    T.lookup = lookup
    # rigid test per strip: the fragment's rows [s, s+w), read as F-rows, inside one F-piece
    target = [-1] * P
    rigid = [False] * P
    for k, (s, c, w, tb, thb) in enumerate(strips):
        qq = lookup(s, "rigid_test")
        i = piece_of_strip[k]
        target[i] = qq
        rigid[i] = pend[qq] >= s + w
    # records: zadd, leaf, chain bytes; memoised walks with an in-progress mark (state 0 new, 1 busy, 2 done, 3 cycle)
    zadd = [0] * P
    leaf = [0] * P
    chain = [b""] * P
    state = [0] * P
    for i in range(P):
        if ptype[i] == 0:
            zadd[i] = pI[i] - pstart[i]; leaf[i] = 1; chain[i] = bytes([pbyte[i]]); state[i] = 2
        elif not rigid[i]:
            zadd[i] = pdelta[i]; leaf[i] = 0; chain[i] = bytes([pbyte[i]]); state[i] = 2
    walks = pushes = cycles = depth1 = 0
    maxchain = 1
    walk_len = [0] * 6                # walk lengths 1, 2, 3, 4, 5-8, 9+
    skips_rigid = 0                   # rigid pieces already resolved when visited (F order)
    for i in range(P):
        if state[i] != 0:
            if ptype[i] == 1 and rigid[i]:
                skips_rigid += 1
            continue
        walks += 1
        path = []
        j = i
        while state[j] == 0:
            state[j] = 1
            path.append(j)
            j = target[j]
        pushes += len(path)
        lp = len(path)
        walk_len[0 if lp == 1 else 1 if lp == 2 else 2 if lp == 3 else 3 if lp == 4 else 4 if lp <= 8 else 5] += 1
        if state[j] == 1 or state[j] == 3:        # rigid cycle (only on R-free cycles): unreachable from R
            cycles += 1
            for u in path:
                state[u] = 3
            continue
        za, lf, chs = zadd[j], leaf[j], chain[j]
        for u in reversed(path):
            za = pdelta[u] + za
            chs = bytes([pbyte[u]]) + chs
            zadd[u] = za; leaf[u] = lf; chain[u] = chs; state[u] = 2
            maxchain = max(maxchain, len(chs))
    for i in range(P):
        if ptype[i] == 1 and rigid[i] and state[i] == 2:
            t = target[i]
            if ptype[t] == 0 or not rigid[t]:
                depth1 += 1
    T.zadd, T.leaf, T.chain = zadd, leaf, chain
    T.pstart, T.ptype, T.pbyte, T.pdelta, T.pI, T.pfrag, T.target, T.rigid, T.state = \
        pstart, ptype, pbyte, pdelta, pI, pfrag, target, rigid, state
    T.strips, T.roots, T.m, T.C, T.base, T.P = strips, roots, m, C, base, P
    T.stats = dict(strips=len(strips), pieces=P, rblocks=P - len(strips), roots=len(roots),
                   rigid=sum(1 for i in range(P) if ptype[i] == 1 and rigid[i]),
                   rigid_depth1=depth1, memo_walks=walks, memo_pushes=pushes, rigid_cycles=cycles,
                   memo_walk_len_1_2_3_4_5to8_9plus=walk_len, memo_skips_rigid=skips_rigid,
                   chain_max=maxchain, chain_bytes=sum(len(chain[i]) for i in range(P) if state[i] == 2),
                   idx6_entries=nb, fill_hist_0_1_2_3_4_5_8_9plus=[sum(1 for f in fill if f == v) for v in range(5)]
                   + [sum(1 for f in fill if 5 <= f <= 8), sum(1 for f in fill if f >= 9)],
                   fill_gt4=sum(1 for f in fill if f > 4), fill_extra_gt4=sum(f - 4 for f in fill if f > 4))
    return T


def kernel(T):
    """FT kernel exactly as specified: DFS over each root, remainders pushed and re-looked-up as full events."""
    pend = T.pend_pad
    zadd, leaf, chain, ptype = T.zadd, T.leaf, T.chain, T.ptype
    lookup = T.lookup
    bands = []
    ev = dict(root=0, rrem=0, bcont=0, brem=0)
    splits = dict(root=0, rrem=0, bcont=0, brem=0)
    leaf_rigid_chain = dict(root=0, rrem=0, bcont=0, brem=0)
    stat = dict(max_stack=0, max_depth=0, leaves_stack_empty=0, lit=0, inline=0, long=0, long_bytes=0,
                chain_copy_gt16=0, root_events_max=0)
    for (a, h0, D0) in T.roots:
        stack = []
        word = bytearray()
        z, h, D, d, lev = a, h0, D0, 0, "root"
        e0 = sum(ev.values())
        while True:
            q = lookup(z, lev)
            ev[lev] += 1
            pe = pend[q]
            t = h if h < pe - z else pe - z
            ch = chain[q]
            if len(ch) > 16:
                stat["chain_copy_gt16"] += 1
            del word[d:]
            word += ch
            if t < h:
                stack.append((z + t, h - t, D + t, d, "rrem" if d == 0 else "brem"))
                splits[lev] += 1
                if len(stack) > stat["max_stack"]:
                    stat["max_stack"] = len(stack)
            d2 = d + len(ch)
            z2 = z + zadd[q]
            if leaf[q]:
                if ptype[q] == 1:
                    leaf_rigid_chain[lev] += 1
                bands.append((D, t, z2, bytes(word[:d2])))
                if d2 == 1:
                    stat["lit"] += 1
                elif d2 <= INLINE:
                    stat["inline"] += 1
                else:
                    stat["long"] += 1; stat["long_bytes"] += d2
                if d2 > stat["max_depth"]:
                    stat["max_depth"] = d2
                if stack:
                    z, h, D, d, lev = stack.pop()
                else:
                    stat["leaves_stack_empty"] += 1
                    break
            else:
                z, h, D, d, lev = z2, t, D, d2, "bcont"
        stat["root_events_max"] = max(stat["root_events_max"], sum(ev.values()) - e0)
    return bands, ev, splits, leaf_rigid_chain, stat


# ============================================================ REFERENCE: Open replay ===========================
def open_replay(n, pieces, alph=256):
    """Open's arena + right-end elimination + seal (mirror of map/open-structure/verify.py run()).
    Returns bands as (dst, width, k, word incl. bucket byte), sorted by dst, and counters."""
    m = sum(w for (s, c, w, k) in pieces if k)
    thin = [0] * alph
    for (s, c, w, k) in pieces:
        if k:
            thin[c] += w
    thin_base = [0] * alph
    acc = 0
    for c in range(alph):
        thin_base[c] = acc; acc += thin[c]
    strips = []
    seen = [0] * alph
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
        rank = thin_base[c] + tb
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

    cnt = dict(steps=0, self_close=0, puts=0, put_bytes=0)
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
            continue
        wx, wy = word[xx], word[yy]
        if wx and wy:
            cnt["puts"] += 1; cnt["put_bytes"] += len(wx) + len(wy)
        nw = wx + wy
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
    bands = []
    it = iter(final_top)
    nid = next(it, None); in_node = 0; k = 0
    for a in range(alph):
        end = k + thin[a]
        while k < end:
            wdt = min(end - k, width[nid] - in_node)
            bands.append((bot_start[nid] + in_node, wdt, k, word[nid] + bytes([a])))
            in_node += wdt; k += wdt
            if in_node == width[nid]:
                nid = next(it, None); in_node = 0
    cnt.update(init_nodes=N - 1, final_nodes=len(final_top), bands=len(bands),
               bands_short=sum(1 for b in bands if 1 < len(b[3]) <= INLINE),
               bands_long=sum(1 for b in bands if len(b[3]) > INLINE), strips=ns, m=m)
    bands.sort()
    return bands, cnt


# ============================================================ ANALYSIS-ONLY CHECKS ============================
def check_table(T, L_np):
    """compare the runs-only F-piece table with a numpy LF/psi from L (analysis only)"""
    import numpy as np
    n = T.n
    psi = np.argsort(L_np, kind="stable")
    lf = np.empty(n, np.int64); lf[psi] = np.arange(n)
    ok = True
    for i in range(T.P):
        if T.ptype[i] == 1:
            s, c, w, tb, thb = T.strips[T.pfrag[i]]
            ok &= int(lf[s]) == T.pstart[i]
    return bool(ok)


def queue_Q(pieces):
    """Q: I-rank -> D-rank (concatenated per-byte thin queues), from runs + p"""
    per = [[] for _ in range(256)]
    D = 0
    for (s, c, w, k) in pieces:
        if k:
            per[c].extend(range(D, D + w)); D += w
    Q = []
    for c in range(256):
        Q.extend(per[c])
    return Q, D


def spell(bands, pieces, n, p):
    """tour of the first-return map from D(p) through FT's bands; returns the spelled pre-RLE1 text"""
    Q, m = queue_Q(pieces)
    D = 0
    Dp = None
    for (s, c, w, k) in pieces:
        if k:
            if s <= p < s + w:
                Dp = D + (p - s)
            D += w
    bo = [0] * m
    for bi, (Ds, t, I, wd) in enumerate(bands):
        for j in range(Ds, Ds + t):
            bo[j] = bi
    out = bytearray()
    cur = Dp
    steps = 0
    while True:
        bi = bo[cur]
        Ds, t, I, wd = bands[bi]
        out += wd
        cur = Q[I + (cur - Ds)]
        steps += 1
        if cur == Dp or len(out) > 2 * n:
            break
    return bytes(out), steps, m


_REV = bytes(int(f"{i:08b}"[::-1], 2) for i in range(256))


def crc_bzip2(data):
    """CRC-32/BZIP2 (MSB-first, poly 0x04C11DB7, init/xorout all ones) via the reflected zlib CRC"""
    c = zlib.crc32(data.translate(_REV)) & 0xFFFFFFFF
    return int(f"{c:032b}"[::-1], 2)


def unrle1(src):
    out = bytearray()
    last = -1
    cnt = 0
    i = 0
    n = len(src)
    while i < n:
        c = src[i]; i += 1
        if cnt == 4:
            out += bytes([last]) * c
            cnt = 0; last = -1
            continue
        out.append(c)
        if c == last:
            cnt += 1
        else:
            last = c; cnt = 1
    return bytes(out), cnt == 4


def costs_row(i):
    for r in csv.DictReader(open(COSTS), delimiter="\t"):
        if int(r["block"]) == i:
            return r
    raise KeyError(i)
