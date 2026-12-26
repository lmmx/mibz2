"""Literal attribution of Open's construction, and the exact counterfactual "eliminator receives the literal bands
pre-merged" (E0, exact on captures).

Instrument: the short-context exact replay (waves/W1/short-context-blocks/elim_replay.py, validated exact on 13
counters against research/cost-map/results/block-costs.tsv). The arena helpers are imported from it unchanged; the
elimination loop is the same right-end Rauzy step with the same list operations, extended to carry
  - a word hash (path order: word(bot tail y) ++ word(top tail x), the order the step composes them),
  - per-step attribution: a step is LITERAL when both tail words are empty (lx == ly == 0),
  - final-node geometry (domain start in queue-rank coordinates = top [0, m); image start = bottom [0, m) R-rank).

Counterfactual "pre-merged" (CONTRACTED) arena: remove every literal row j in R n LF(R) (I6) from both row
coordinates, every literal queue rank from the top [0, m) block and every literal R-rank from the bottom [0, m) block,
then build Open's arena from the same strips with contracted positions/ranks and eliminate to m' = m - lit.

Checks per block (all must hold; any failure raises):
  C1 baseline counters equal elim_replay.replay (m, ns, N0, Nf, steps, bot/top/eq, joins, tape, bands).
  C2 baseline final map equals the LF oracle: for every thin row x (queue order) the final node gives
     image R-rank(LF^k(x)) and word bytes L[LF^1..k-1(x)] (hash + length), k = first return to R.
  C3 literal steps == literal final nodes == nonempty (d-gap n i-gap) row intersections.
  C4 contracted steps == baseline steps - literal steps; contracted joins/tape == baseline.
  C5 every contracted final node un-contracts to a hole-free interval in both coordinates (no split needed), and the
     union {I6 maximal literal bands} + {un-contracted nodes} reproduces the oracle map exactly (same as C2).
LF / psi / T are used ONLY as the oracle in C2/C5; the counts never read them.

usage: python3 lit_replay.py SSET ID [ID ...]   -> one JSON line per block
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

ROOT = __file__.rsplit("/waves/", 1)[0]
sys.path.insert(0, ROOT + "/tools")
sys.path.insert(0, ROOT + "/waves/W1/short-context-blocks")
import blocks as B  # noqa: E402
import elim_replay as ER  # noqa: E402

HP = (1 << 31) - 1          # prime; products stay < 2^52 in int64
HB = 1_000_003


def build_arena_ranked(n, m, strips):
    """Open's arena (dsl.build_arena_from_strips_rank) with the image rank of each strip given explicitly.
    strips: list of (pos, rank, byte, w) in L order. Returns top/bot specs (node id, width) and strip bytes."""
    dom_items, dom_gaps = [], []
    dg = 0
    x = 0
    for i, (pos, _rk, c, w) in enumerate(strips):
        if x < pos:
            g = (("d", dg), pos - x); dg += 1
            dom_items.append(g); dom_gaps.append(g)
        dom_items.append((("s", i), w))
        x = pos + w
    if x < n:
        g = (("d", dg), n - x); dom_items.append(g); dom_gaps.append(g)
    img = sorted(((c, i, rk, w) for i, (_p, rk, c, w) in enumerate(strips)), key=lambda t: (t[0], t[1]))
    img_items, img_gaps = [], []
    ig = 0
    x = 0
    for _c, i, rk, w in img:
        if x < rk:
            g = (("i", ig), rk - x); ig += 1
            img_items.append(g); img_gaps.append(g)
        img_items.append((("s", i), w))
        x = rk
    if x < m:
        g = (("i", ig), m - x); img_items.append(g); img_gaps.append(g)
    top = img_gaps + dom_items
    bot = dom_gaps + img_items
    return top, bot, [s[2] for s in strips], len(dom_gaps), len(img_gaps)


def eliminate(top_spec, bot_spec, strip_bytes, target):
    width, wlen, wh = {}, {}, {}
    for nid, w in top_spec + bot_spec:
        width[nid] = w
        if nid[0] == "s":
            wlen[nid] = 1; wh[nid] = strip_bytes[nid[1]] + 1
        else:
            wlen[nid] = 0; wh[nid] = 0
    top = ER.DL([u for u, _ in top_spec]); bot = ER.DL([u for u, _ in bot_spec])
    total = sum(w for _, w in top_spec)
    st = dict(steps=0, self=0, bot=0, top=0, eq=0, joins=0, tape=0,
              lit_steps=0, lit_bot=0, lit_top=0, lit_eq=0, half_steps=0)
    while total > target and top.tail is not None and bot.tail is not None:
        st["steps"] += 1
        x = top.tail; y = bot.tail
        wx, wy = width[x], width[y]
        lx, ly = wlen[x], wlen[y]
        nl = lx + ly
        nh = (wh[y] * pow(HB, lx, HP) + wh[x]) % HP
        lit = (lx == 0 and ly == 0)
        if lit:
            st["lit_steps"] += 1
        elif lx == 0 or ly == 0:
            st["half_steps"] += 1                   # one side empty: no join, word passes through
        if lx and ly:
            st["joins"] += 1; st["tape"] += nl
        if x == y:
            st["self"] += 1; top.pop(); bot.pop(); total -= wx
        elif wx < wy:
            st["bot"] += 1; st["lit_bot"] += lit
            top.pop(); top.insert_after(y, x); width[y] = wy - wx; wlen[x] = nl; wh[x] = nh; total -= wx
        elif wy < wx:
            st["top"] += 1; st["lit_top"] += lit
            bot.pop(); bot.insert_after(x, y); width[x] = wx - wy; wlen[y] = nl; wh[y] = nh; total -= wy
        else:
            st["eq"] += 1; st["lit_eq"] += lit
            top.pop(); top.replace(y, x); bot.pop(); wlen[x] = nl; wh[x] = nh; total -= wx
    assert total == target
    # final geometry: domain start (top order), image start (bottom order)
    nodes = list(top)
    dom = {}; s = 0
    for u in nodes:
        dom[u] = s; s += width[u]
    assert s == target
    img = {}; s = 0
    for u in bot:
        img[u] = s; s += width[u]
    assert s == target and set(img) == set(dom)
    fin = [(dom[u], width[u], img[u], wlen[u], wh[u]) for u in nodes]
    return fin, st


def oracle(b, R, qorder):
    """For each thin row x in queue order: (image R-rank, word length, word hash) by walking LF (ORACLE)."""
    lf = b.lf(); L = b.L.astype(np.int64)
    rrank = np.cumsum(R) - 1
    x = qorder
    cur = lf[x]
    k = np.zeros(len(x), np.int64); h = np.zeros(len(x), np.int64)
    img = np.full(len(x), -1, np.int64)
    act = np.arange(len(x))
    while len(act):
        c = cur[act]
        done = R[c]
        img[act[done]] = rrank[c[done]]
        act = act[~done]; c = c[~done]
        # pass through a strip row c: word gets L[c]
        h[act] = (h[act] * HB + (L[c] + 1)) % HP
        k[act] += 1
        cur[act] = lf[c]
    return img, k, h


def per_q(fin, m, qsel=None, rsel=None):
    """expand final nodes into per-queue-rank arrays (in original coordinates if selectors are given)"""
    img = np.full(m, -1, np.int64); wl = np.full(m, -1, np.int64); wh = np.full(m, -1, np.int64)
    holes = 0
    for d, w, r, l, h in fin:
        if qsel is not None:
            dq = qsel[d:d + w]; rr = rsel[r:r + w]
            if dq[-1] - dq[0] != w - 1 or rr[-1] - rr[0] != w - 1:
                holes += 1
            img[dq] = rr; wl[dq] = l; wh[dq] = h
        else:
            img[d:d + w] = np.arange(r, r + w); wl[d:d + w] = l; wh[d:d + w] = h
    return img, wl, wh, holes


def bands_of(fin_dom_w, qbounds):
    """Open's band count: final nodes cut at queue-byte boundaries (top coordinate)."""
    if not fin_dom_w:
        return 0
    TS = np.array([d for d, w in fin_dom_w]); W = np.array([w for d, w in fin_dom_w])
    inner = np.searchsorted(qbounds, TS + W - 1, side="right") - np.searchsorted(qbounds, TS, side="right")
    return int(len(TS) + inner.sum())


def one(sset, i, check=True):
    t0 = time.time()
    b = B.load(i, sset)
    n, p = b.n, b.p
    st_, ln, by = b.runs()
    runs = list(zip(by.tolist(), ln.tolist()))
    pieces = ER.split_pieces(tuple(runs), p, 16)
    thin_canon, _t, _tr, m = ER.hist_from_pieces(pieces)
    strips, _dg = ER.strips_and_dom_gaps_from_pieces(pieces, n)
    thin = dict(thin_canon)
    base = {c: ER._bucket_base(thin, c) for c in range(256)}
    # retained mask R from the pieces (runs + p only)
    R = np.zeros(n, bool)
    for pos, c, w, keep in pieces:
        if keep:
            R[pos:pos + w] = True
    assert int(R.sum()) == m
    Lb = b.L.astype(np.int64)
    # queue order: thin rows sorted by (byte, row); queue rank q(x)
    rows = np.flatnonzero(R)
    qorder = rows[np.argsort(Lb[rows], kind="stable")]
    # strips with (pos, rank, byte, w); rank = base[c] + thin c-rows before pos (count, from the pieces)
    S = [(pos, base[c] + tb, c, w) for (pos, tb, c, w) in strips]
    # --- literal rows (I6): j in R and the F-row j is the image of a thin row. F coordinate from the runs only:
    # F-row of an L-row y = C[L[y]] + (rows of byte L[y] before y). The i-gap images are the F-rows of thin rows.
    cnt = np.bincount(Lb, minlength=256); C = np.concatenate(([0], np.cumsum(cnt)))[:256]
    occ = np.zeros(n, np.int64)
    for c in range(256):
        idx = np.flatnonzero(Lb == c)
        occ[idx] = np.arange(len(idx))
    frow = C[Lb] + occ                                  # = LF (computed from L only: counting, no oracle)
    inLFR = np.zeros(n, bool); inLFR[frow[R]] = True    # F-rows that are images of thin rows
    lit = R & inLFR
    nlit = int(lit.sum())
    # --- baseline arena + elimination
    top, bot, sbytes, ndg, nig = build_arena_ranked(n, m, S)
    fin0, s0 = eliminate(top, bot, sbytes, m)
    qbounds = np.unique(np.cumsum([0] + [thin.get(c, 0) for c in range(256)]))
    out = dict(sset=sset, id=i, n=n, m=m, ns=len(strips), N0=len({u for u, _ in top}), dgaps=ndg, igaps=nig,
               Nf=len(fin0), lit_rows=nlit, **{k: v for k, v in s0.items()})
    out["bands"] = bands_of([(d, w) for d, w, r, l, h in fin0], qbounds)
    litfin = [(d, w) for d, w, r, l, h in fin0 if l == 0]
    out["lit_nodes"] = len(litfin)
    out["lit_bands_open"] = bands_of(litfin, qbounds)
    out["short_bands"] = bands_of([(d, w) for d, w, r, l, h in fin0 if 1 <= l < 16], qbounds)
    out["long_bands"] = bands_of([(d, w) for d, w, r, l, h in fin0 if l >= 16], qbounds)
    out["lit_rows_check"] = int(sum(w for d, w in litfin))
    # C1 against the validated replay
    if check:
        ref = ER.replay(runs, p, n)
        for k in ("m", "ns", "N0", "Nf", "steps", "bot", "top", "eq", "joins", "tape", "bands", "short_bands",
                  "long_bands"):
            assert out[k] == ref[k], (k, out[k], ref[k])
    # intersections of d-gap rows with i-gap images (row coordinate): runs of `lit` broken where the d-gap or the
    # i-gap changes. d-gap id of a thin row = number of strips before it; i-gap id of an F-row j in LF(R) = number
    # of strip images before it in F order.
    strip_row = ~R
    dgap_id = np.cumsum(np.concatenate(([0], (strip_row[1:] & ~strip_row[:-1]).astype(np.int64))))
    fimg_strip = np.zeros(n, bool); fimg_strip[frow[~R]] = True   # F-rows that are strip images
    igap_id = np.cumsum(np.concatenate(([0], (fimg_strip[1:] & ~fimg_strip[:-1]).astype(np.int64))))
    lj = np.flatnonzero(lit)
    brk = np.ones(len(lj), bool)
    brk[1:] = (lj[1:] != lj[:-1] + 1) | (dgap_id[lj[1:]] != dgap_id[lj[:-1]]) | (igap_id[lj[1:]] != igap_id[lj[:-1]])
    out["isects"] = int(brk.sum())
    # literal map: domain queue rank of x with frow[x] = j, image R-rank of j (monotone in both)
    qrank = np.empty(n, np.int64); qrank[qorder] = np.arange(m)
    rrank = np.cumsum(R) - 1
    inv_frow = np.empty(n, np.int64); inv_frow[frow] = np.arange(n)   # psi from L by counting (not the oracle)
    lq = qrank[inv_frow[lj]]; lr = rrank[lj]
    assert np.all(np.diff(lq) > 0) and np.all(np.diff(lr) > 0)
    qbyte = Lb[qorder]                                  # queue byte of each queue rank
    mb = np.ones(len(lj), bool)
    mb[1:] = (lq[1:] != lq[:-1] + 1) | (lr[1:] != lr[:-1] + 1) | (qbyte[lq[1:]] != qbyte[lq[:-1]])
    out["lit_bands_max"] = int(mb.sum())
    # merge-walk event counts for an O(strips) interval merge: one advance per d-gap and per i-gap, one emit per
    # intersection; plus F-bucket splits and cross-strip coalescing decisions
    out["merge_advances"] = ndg + nig
    # gap nodes that vanish when literal rows are removed
    dg_lit = np.bincount(dgap_id[lj], minlength=dgap_id[-1] + 1)
    dg_w = np.bincount(dgap_id[R], minlength=dgap_id[-1] + 1)
    out["dgaps_all_lit"] = int(((dg_w > 0) & (dg_lit == dg_w)).sum())
    jlr = np.flatnonzero(inLFR)
    ig_lit = np.bincount(igap_id[lj], minlength=igap_id[-1] + 1)
    ig_w = np.bincount(igap_id[jlr], minlength=igap_id[-1] + 1)
    out["igaps_all_lit"] = int(((ig_w > 0) & (ig_lit == ig_w)).sum())
    out["dgaps_with_lit"] = int(((dg_lit > 0)).sum())
    out["igaps_with_lit"] = int(((ig_lit > 0)).sum())
    # --- contracted arena
    cumlit = np.concatenate(([0], np.cumsum(lit)))
    litq = np.zeros(m, bool); litq[lq] = True
    cumlq = np.concatenate(([0], np.cumsum(litq)))
    S2 = [(pos - int(cumlit[pos]), rk - int(cumlq[rk]), c, w) for (pos, rk, c, w) in S]
    n2, m2 = n - nlit, m - nlit
    top2, bot2, _sb, ndg2, nig2 = build_arena_ranked(n2, m2, S2)
    fin2, s2 = eliminate(top2, bot2, sbytes, m2)
    out.update({"c_" + k: v for k, v in s2.items()})
    out["c_N0"] = len({u for u, _ in top2}); out["c_dgaps"] = ndg2; out["c_igaps"] = nig2; out["c_Nf"] = len(fin2)
    qsel = np.flatnonzero(~litq)
    litr = np.zeros(m, bool); litr[lr] = True
    rsel = np.flatnonzero(~litr)
    out["c_lit_nodes"] = sum(1 for f in fin2 if f[3] == 0)
    out["c_bands_nonlit"] = bands_of([(int(qsel[d]), w) for d, w, r, l, h in fin2], qbounds)
    out["nonlit_bands_open"] = out["bands"] - out["lit_bands_open"]
    out["premerged_bands"] = out["lit_bands_max"] + out["c_bands_nonlit"]
    # C3, C4
    assert out["lit_steps"] == out["lit_nodes"] == out["isects"], (out["lit_steps"], out["lit_nodes"], out["isects"])
    assert out["c_steps"] == out["steps"] - out["lit_steps"], (out["c_steps"], out["steps"], out["lit_steps"])
    assert out["c_joins"] == out["joins"] and out["c_tape"] == out["tape"]
    assert out["c_lit_nodes"] == 0 and out["lit_rows_check"] == nlit
    if check:
        oimg, ok, oh = oracle(b, R, qorder)
        img0, wl0, wh0, _ = per_q(fin0, m)
        assert np.array_equal(img0, oimg) and np.array_equal(wl0, ok) and np.array_equal(wh0, oh), "C2"
        img2, wl2, wh2, holes = per_q(fin2, m, qsel, rsel)
        img2[lq] = lr; wl2[lq] = 0; wh2[lq] = 0
        assert holes == 0, ("C5 holes", holes)
        assert np.array_equal(img2, oimg) and np.array_equal(wl2, ok) and np.array_equal(wh2, oh), "C5"
        out["exact"] = True
    # interleave events the seal needs: runs of literal / non-literal bands in queue order
    ev = [(int(lq[k]), 0) for k in np.flatnonzero(mb)] + [(int(qsel[d]), 1) for d, w, r, l, h in fin2]
    ev.sort()
    kinds = np.array([k for _q, k in ev])
    out["interleave_switches"] = int((kinds[1:] != kinds[:-1]).sum()) if len(kinds) > 1 else 0
    out["sec"] = round(time.time() - t0, 2)
    return out


if __name__ == "__main__":
    sset = sys.argv[1]
    chk = True
    args = sys.argv[2:]
    if args and args[0] == "--nocheck":
        chk = False; args = args[1:]
    for a in args:
        print(json.dumps(one(sset, int(a), chk)), flush=True)
