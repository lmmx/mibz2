#!/usr/bin/env python3
"""bands_ppl_cf_check.py: independent adversarial check of candidate `bands-ppl-cf` (INV1 cell bands,
candidate 2): pre-paired literal nodes (PairedArena) on the exact-chain fold (FoldedStrips).

Written by the checker without importing the inventor's scripts. Everything is rebuilt from the last
column L and the primary row p only:
  * strips (runs > LIMIT, the run holding p cut at p), thin rows, J = rows outside every strip image;
  * the REFERENCE induced map per J row y (k = J rank): iterate LF from y until a thin row r; d = thin rank
    of r; word = the L bytes met on thick rows, in forward text order, then the seal byte F[y]
    (vectorised; words compared by two 64-bit polynomial hashes and their length);
  * the BODY: exact links (to_y == from_x, w_y == w_x), chains, closed exact cycles kept raw, deletion of
    absorbed domains, PPL classes in the reduced row space, the arena lists, a right-end elimination written
    from LeanBwt/Elimination.lean:162-189 (WordIET.step), assign_bottom and the seal split;
  * the SHIPPED baseline through the same code with no fold and no PPL (validated against production
    counters in research/cost-map/results/block-costs.tsv on the 8 x1 blocks).

    python3 bands_ppl_cf_check.py captures     # 16 captures: exactness + counts + bookkeeping counts
    python3 bands_ppl_cf_check.py small        # exhaustive small blocks (all L, all p, several LIMITs)
    python3 bands_ppl_cf_check.py periodic     # periodic / multi-cycle / constant blocks, larger n
    python3 bands_ppl_cf_check.py screen       # gshare proxy of node-build decisions; arena bounds
    python3 bands_ppl_cf_check.py price        # re-price from out/*.captures.txt and out/*.screen.txt
"""
import itertools
import random
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
REPO = INV.parents[2]

B1 = 0x9E3779B97F4A7C15
B2 = 0xC2B2AE3D27D4EB4F
M64 = (1 << 64) - 1


# ------------------------------------------------------------------ strips and the reference induced map
def make_strips(L, p, limit):
    n = len(L)
    cnt = np.bincount(L, minlength=256)
    C = np.concatenate([[0], np.cumsum(cnt)[:-1]])
    seen = np.zeros(256, np.int64)
    out = []
    i = 0
    Ll = L.tolist()
    while i < n:
        c = Ll[i]
        j = i + 1
        while j < n and Ll[j] == c:
            j += 1
        w = j - i
        to = int(C[c] + seen[c])
        seen[c] += w
        if w > limit:
            if i <= p < j:
                k = p - i
                if k > 0:
                    out.append((i, to, k, c))
                if k + 1 < w:
                    out.append((p + 1, to + k + 1, w - k - 1, c))
            else:
                out.append((i, to, w, c))
        i = j
    return out


def reference(L, p, strips):
    """per J row in row order (k order): d, word length, two hashes; plus thin/J masks."""
    n = len(L)
    order = np.argsort(L, kind="stable")
    LF = np.empty(n, np.int64)
    LF[order] = np.arange(n)
    F = np.sort(L)
    thin = np.ones(n, bool)
    J = np.ones(n, bool)
    for f, t, w, _c in strips:
        thin[f:f + w] = False
        J[t:t + w] = False
    ys = np.flatnonzero(J)
    cur = ys.copy()
    h1 = F[ys].astype(np.uint64)
    h2 = F[ys].astype(np.uint64)
    ln = np.ones(len(ys), np.int64)
    act = np.flatnonzero(~thin[cur])
    t = 0
    p1, p2 = B1, B2
    while len(act):
        t += 1
        if t > n + 1:
            raise RuntimeError("reference did not terminate")
        b = L[cur[act]].astype(np.uint64)
        with np.errstate(over="ignore"):
            h1[act] += b * np.uint64(p1)
            h2[act] += b * np.uint64(p2)
        ln[act] += 1
        cur[act] = LF[cur[act]]
        act = act[~thin[cur[act]]]
        p1 = (p1 * B1) & M64
        p2 = (p2 * B2) & M64
    drank = np.cumsum(thin) - 1
    return dict(d=drank[cur], ln=ln, h1=h1, h2=h2, thin=thin, J=J, F=F, LF=LF)


def whash(word, a):
    """hash of word + (a,) in the reference convention (last byte weight 1)."""
    h1, h2 = a, a
    p1, p2 = B1, B2
    for b in reversed(word):
        h1 = (h1 + b * p1) & M64
        h2 = (h2 + b * p2) & M64
        p1 = (p1 * B1) & M64
        p2 = (p2 * B2) & M64
    return h1, h2


# ------------------------------------------------------------------ the body (fold + PPL) and the shipped arena
def fold(strips):
    """exact links y -> x when I_y == D_x. Returns survivors [(from, to, w, word)], absorbed ids, chains, cycles."""
    by_from = {s[0]: i for i, s in enumerate(strips)}
    succ = [-1] * len(strips)
    pred = [-1] * len(strips)
    for i, (_f, t, w, _c) in enumerate(strips):
        j = by_from.get(t)
        if j is not None and strips[j][2] == w:
            succ[i] = j
            pred[j] = i
    surv, absorbed, chains = [], [], []
    reached = [False] * len(strips)
    for i in range(len(strips)):
        if pred[i] != -1:
            continue
        ch = [i]
        reached[i] = True
        while succ[ch[-1]] != -1:
            ch.append(succ[ch[-1]])
            reached[ch[-1]] = True
        y, z = ch[0], ch[-1]
        # passage y -> x1 -> ... -> z collects c_y first (backward in text); forward word = reversed
        word = bytes(strips[s][3] for s in reversed(ch))
        surv.append((strips[y][0], strips[z][1], strips[y][2], word))
        absorbed.extend(ch[1:])
        chains.append(len(ch))
    cyc = [i for i in range(len(strips)) if not reached[i]]
    for i in cyc:                                   # closed exact cycles: kept raw
        f, t, w, c = strips[i]
        surv.append((f, t, w, bytes([c])))
    surv.sort()
    return surv, absorbed, chains, cyc, succ


def runs(mask):
    if len(mask) == 0 or not mask.any():
        return []
    d = np.diff(np.concatenate([[0], mask.astype(np.int8), [0]]))
    return list(zip(np.flatnonzero(d == 1).tolist(), np.flatnonzero(d == -1).tolist()))


def arena(n, surv, deleted, paired):
    """Build the two lists. Row space = kept rows (reduced coordinates). paired: literal rows become
    terminal-only nodes. Returns nodes (width, word), top list, bot list, interior width, stats."""
    keep = ~deleted
    red = np.cumsum(keep) - 1                       # reduced coordinate of kept rows
    nk = int(keep.sum())
    dom = np.zeros(nk, bool)
    img = np.zeros(nk, bool)
    S2 = []
    for f, t, w, word in surv:
        rf, rt = int(red[f]), int(red[t])
        assert keep[f] and keep[f + w - 1] and keep[t] and keep[t + w - 1]
        assert red[f + w - 1] - rf == w - 1 and red[t + w - 1] - rt == w - 1
        dom[rf:rf + w] = True
        img[rt:rt + w] = True
        S2.append((rf, rt, w, word))
    thin = ~dom
    J = ~img
    lit = (thin & J) if paired else np.zeros(nk, bool)
    dg = runs(thin & ~lit)
    ig = runs(J & ~lit)
    lr = runs(lit)
    width = [0]
    word = [b""]
    for (_f, _t, w, wd) in S2:
        width.append(w); word.append(wd)
    base = len(width)
    ids_dg = list(range(base, base + len(dg))); base += len(dg)
    ids_ig = list(range(base, base + len(ig))); base += len(ig)
    ids_lr = list(range(base, base + len(lr)))
    for a, b in dg + ig + lr:
        width.append(b - a); word.append(b"")
    top_term = sorted([(a, i) for (a, _b), i in zip(ig, ids_ig)] + [(a, i) for (a, _b), i in zip(lr, ids_lr)])
    top_int = sorted([(S2[i][0], 1 + i) for i in range(len(S2))] + [(a, i) for (a, _b), i in zip(dg, ids_dg)])
    bot_term = sorted([(a, i) for (a, _b), i in zip(dg, ids_dg)] + [(a, i) for (a, _b), i in zip(lr, ids_lr)])
    bot_int = sorted([(S2[i][1], 1 + i) for i in range(len(S2))] + [(a, i) for (a, _b), i in zip(ig, ids_ig)])
    top = [i for _a, i in top_term] + [i for _a, i in top_int]
    bot = [i for _a, i in bot_term] + [i for _a, i in bot_int]
    interior = nk - int(lit.sum())
    # sanity: the interiors cover the same width; the terminals cover J and thin
    assert sum(width[i] for _a, i in top_int) == interior == sum(width[i] for _a, i in bot_int)
    st = dict(nodes=len(width) - 1, strips=len(S2), dg=len(dg), ig=len(ig), lit=len(lr),
              widest=max(width[1:]) if len(width) > 1 else 0,
              widest_active=max([width[i] for i in range(1, len(width)) if i not in set(ids_lr)] or [0]),
              lit_rows=int(lit.sum()))
    return width, word, top, bot, interior, st


def eliminate(width, word, top, bot, interior):
    """Right-end elimination by LeanBwt.WordIET.step on doubly linked lists (sentinel 0)."""
    N = len(width)
    width = list(width); word = list(word)
    prv = [[0] * N, [0] * N]
    nxt = [[0] * N, [0] * N]
    for side, seq in ((0, top), (1, bot)):
        q = 0
        for i in seq:
            nxt[side][q] = i; prv[side][i] = q; q = i
        nxt[side][q] = 0; prv[side][0] = q
    left = interior
    cnt = dict(steps=0, sc=0, botw=0, topw=0, eq=0, puts=0, put_bytes=0, cold16=0, cold32=0, empty_x=0,
               empty_y=0, gapgap=0)
    kinds = []

    def pop_last(side):
        t = prv[side][0]
        pp = prv[side][t]
        nxt[side][pp] = 0; prv[side][0] = pp
        return t

    def insert_after(side, y, x):
        ny = nxt[side][y]
        nxt[side][y] = x; prv[side][x] = y; nxt[side][x] = ny
        prv[side][ny] = x                         # ny == 0 updates the tail pointer

    while left > 0:
        x, y = prv[0][0], prv[1][0]
        aw, bw = width[x], width[y]
        left -= min(aw, bw)
        cnt["steps"] += 1
        if x == y:
            pop_last(0); pop_last(1); cnt["sc"] += 1; kinds.append(0)
            continue
        wx, wy = word[x], word[y]
        if wx and wy:
            wd = wx + wy
            cnt["puts"] += 1; cnt["put_bytes"] += len(wd)
            cnt["cold16"] += len(wd) > 16
            cnt["cold32"] += (len(wx) > 32) or (len(wy) > 32)
        else:
            wd = wx if wx else wy
            cnt["empty_x"] += not wx; cnt["empty_y"] += (not wy) and bool(wx)
            cnt["gapgap"] += (not wx) and (not wy)
        if aw < bw:                                 # bottom wins
            pop_last(0); insert_after(0, y, x)
            width[y] = bw - aw; word[x] = wd; cnt["botw"] += 1; kinds.append(1)
        elif bw < aw:                               # top wins
            pop_last(1); insert_after(1, x, y)
            width[x] = aw - bw; word[y] = wd; cnt["topw"] += 1; kinds.append(2)
        else:                                       # equal: x replaces y in top, y leaves bot
            pop_last(0)
            py, ny = prv[0][y], nxt[0][y]
            nxt[0][py] = x; prv[0][x] = py; nxt[0][x] = ny; prv[0][ny] = x
            pop_last(1)
            word[x] = wd; cnt["eq"] += 1; kinds.append(3)
    assert left == 0
    tl, bl = [], []
    i = nxt[0][0]
    while i:
        tl.append(i); i = nxt[0][i]
    i = nxt[1][0]
    while i:
        bl.append(i); i = nxt[1][i]
    return width, word, tl, bl, cnt, kinds


def seal(width, word, tl, bl, thin_cnt):
    bot = {}
    acc = 0
    for i in bl:
        bot[i] = acc; acc += width[i]
    bands = []
    j = 0; in_node = 0; k = 0
    for a in range(256):
        end = k + int(thin_cnt[a])
        while k < end:
            i = tl[j]
            w = min(end - k, width[i] - in_node)
            bands.append((k, k + w, bot[i] + in_node, word[i], a))
            in_node += w; k += w
            if in_node == width[i]:
                j += 1; in_node = 0
    assert j == len(tl)
    return bands


def check_rows(ref, bands, exact_words=None):
    m = len(ref["d"])
    gd = np.full(m, -1, np.int64)
    g1 = np.zeros(m, np.uint64); g2 = np.zeros(m, np.uint64); gl = np.zeros(m, np.int64)
    for (k0, k1, dst, wd, a) in bands:
        gd[k0:k1] = np.arange(dst, dst + (k1 - k0))
        h1, h2 = whash(wd, a)
        g1[k0:k1] = np.uint64(h1); g2[k0:k1] = np.uint64(h2); gl[k0:k1] = len(wd) + 1
    ok = bool((gd == ref["d"]).all() and (g1 == ref["h1"]).all() and (g2 == ref["h2"]).all()
              and (gl == ref["ln"]).all())
    return ok


def band_kinds(bands):
    lit = sum(1 for b in bands if len(b[3]) == 0)
    short = sum(1 for b in bands if 0 < len(b[3]) < 16)
    return lit, short, len(bands) - lit - short


def run_block(L, p, limit, want_kinds=False):
    n = len(L)
    strips = make_strips(L, p, limit)
    ref = reference(L, p, strips)
    thin_cnt = np.bincount(L[ref["thin"]], minlength=256)
    out = {}
    variants = (("ship", False, False), ("cf", True, False), ("ppl", False, True), ("cfppl", True, True))
    for name, do_fold, paired in variants:
        if do_fold:
            surv, absorbed, chains, cyc, _succ = fold(strips)
        else:
            surv = [(f, t, w, bytes([c])) for (f, t, w, c) in strips]
            absorbed, chains, cyc = [], [], []
        deleted = np.zeros(n, bool)
        for x in absorbed:
            f, _t, w, _c = strips[x]
            deleted[f:f + w] = True
        width, word, top, bot, interior, st = arena(n, surv, deleted, paired)
        w2, wd2, tl, bl, cnt, kinds = eliminate(width, word, top, bot, interior)
        bands = seal(w2, wd2, tl, bl, thin_cnt)
        ok = check_rows(ref, bands)
        lit, short, long_ = band_kinds(bands)
        r = dict(ok=ok, init=st["nodes"], strips=st["strips"], dg=st["dg"], ig=st["ig"], litn=st["lit"],
                 widest=st["widest"], widest_act=st["widest_active"], final=len(tl), bands=len(bands),
                 b_lit=lit, b_short=short, b_long=long_, absorbed=len(absorbed),
                 chains=sum(1 for c in chains if c > 1), cycles=len(cyc), **cnt)
        if want_kinds:
            r["kinds"] = kinds
        out[name] = r
    out["_n"] = n
    out["_ns"] = len(strips)
    out["_m"] = int(ref["thin"].sum())
    out["_strips"] = strips
    out["_ref"] = ref
    return out


# ------------------------------------------------------------------ merged-walk bookkeeping counts
def walk_counts(strips, n):
    """Decisions the shared two-order walk takes, on the ORIGINAL strips (identification is charged on the
    whole set). Items in row order: domain starts (by from) and image starts (by to)."""
    ns = len(strips)
    ev = sorted([(f, 0, i) for i, (f, _t, _w, _c) in enumerate(strips)] +
                [(t, 1, i) for i, (_f, t, _w, _c) in enumerate(strips)])
    typ = [e[1] for e in ev]
    switches = sum(1 for a, b in zip(typ, typ[1:]) if a != b)
    by_from = {s[0]: i for i, s in enumerate(strips)}
    link = [False] * ns
    has_pred = [False] * ns
    for i, (_f, t, w, _c) in enumerate(strips):
        j = by_from.get(t)
        if j is not None and strips[j][2] == w:
            link[i] = True; has_pred[j] = True
    # coincident starts (image start == some domain start), equal or not in width
    coinc = sum(1 for (_f, t, _w, _c) in strips if t in by_from)
    # domain-order skip sequence (absorbed = has_pred), image-order skip sequence (has succ)
    dom_seq = [has_pred[i] for _f, _z, i in sorted((s[0], 0, i) for i, s in enumerate(strips))]
    img_seq = [link[i] for _t, _z, i in sorted((s[1], 0, i) for i, s in enumerate(strips))]
    return dict(items=2 * ns, switches=switches, coincident=coinc, links=sum(link), dom_seq=dom_seq,
                img_seq=img_seq, typ=typ)


# ------------------------------------------------------------------ a gshare screen (proxy, never a time)
def gshare(outcomes, bits=14, hist_bits=12):
    """mispredicts of a gshare predictor (2-bit counters) over a list of (site, taken) branch outcomes."""
    size = 1 << bits
    tab = [2] * size
    h = 0
    hm = (1 << hist_bits) - 1
    miss = 0
    for site, tk in outcomes:
        ix = ((site * 0x9E37) ^ h) & (size - 1)
        c = tab[ix]
        if (c >= 2) != tk:
            miss += 1
        tab[ix] = min(3, c + 1) if tk else max(0, c - 1)
        h = ((h << 1) | tk) & hm
    return miss


def elim_branch_outcomes(kinds):
    """the step-kind decision as two binary branches (x==y? then aw<bw? then aw>bw?), sites 1..3."""
    out = []
    for k in kinds:
        out.append((1, k == 0))
        if k == 0:
            continue
        out.append((2, k == 1))
        if k == 1:
            continue
        out.append((3, k == 2))
    return out


def piece_classes(n, surv, deleted):
    """PPL piece classes of the folded arena in row order: 0 literal, 1 dgap (thin & img), 2 igap (dom & J)."""
    keep = ~deleted
    red = np.cumsum(keep) - 1
    nk = int(keep.sum())
    dom = np.zeros(nk, bool)
    img = np.zeros(nk, bool)
    for f, t, w, _wd in surv:
        dom[red[f]:red[f] + w] = True
        img[red[t]:red[t] + w] = True
    cls = np.full(nk, -1, np.int8)
    cls[~dom & ~img] = 0
    cls[~dom & img] = 1
    cls[dom & ~img] = 2
    starts = np.flatnonzero(np.diff(np.concatenate([[-2], cls])) != 0)
    seq = cls[starts]
    return [int(c) for c in seq if c >= 0]


def screen():
    """gshare screen (proxy counts, never a time) of the node-build decisions: shipped two walks against a
    BRANCHY shared walk (side, skip-absorbed, skip-has-successor, piece class), plus arena bounds."""
    from load import blocks, load
    tot = {}
    for b in blocks():
        B = load(b)
        L = np.asarray(B.L)
        n = len(L)
        strips = make_strips(L, B.p, 16)
        ns = len(strips)
        # shipped: gap present before each strip (domain order) and before each image (image order)
        x = 0; dom_gap = []
        for f, _t, w, _c in sorted(strips):
            dom_gap.append(x < f); x = f + w
        x = 0; img_gap = []
        for t, w in sorted((s[1], s[2]) for s in strips):
            img_gap.append(x < t); x = t + w
        ship_out = [(21, g) for g in dom_gap] + [(22, g) for g in img_gap]
        wc = walk_counts(strips, n)
        surv, absorbed, chains, cyc, succ = fold(strips)
        deleted = np.zeros(n, bool)
        for xx in absorbed:
            f, _t, w, _c = strips[xx]
            deleted[f:f + w] = True
        cls = piece_classes(n, surv, deleted)
        cls_out = []
        for c in cls:
            cls_out.append((31, c == 0))
            if c != 0:
                cls_out.append((32, c == 1))
        # interleave the walk's decisions in merged order: side, then that item's skip test
        dom_iter = iter(wc["dom_seq"]); img_iter = iter(wc["img_seq"])
        walk_out = []
        for t in wc["typ"]:
            walk_out.append((11, t == 1))
            walk_out.append((12, next(dom_iter)) if t == 0 else (13, next(img_iter)))
        line = dict(tag=f"{b[0]}-b{b[1]}", ns=ns, ship_dec=len(ship_out), ship_miss=gshare(ship_out),
                    ship_gaps=sum(dom_gap) + sum(img_gap),
                    walk_dec=len(walk_out), walk_miss=gshare(walk_out), pieces=len(cls),
                    cls_dec=len(cls_out), cls_miss=gshare(cls_out), chains2=sum(1 for c in chains if c > 1),
                    chain_end_miss=gshare([(41, c > 1) for c in chains]),
                    nodes_cfppl=1 + len(surv) + len(cls), bound_3ns3=3 * ns + 3,
                    over_bound=int(1 + len(surv) + len(cls) > 3 * ns + 3),
                    over_narrow=int(1 + len(surv) + len(cls) > 65536))
        print(" ".join(f"{k}={v}" for k, v in line.items()), flush=True)
        for k, v in line.items():
            if isinstance(v, (int, np.integer)) and not isinstance(v, bool):
                tot.setdefault(b[0], {}).setdefault(k, 0)
                tot[b[0]][k] += int(v)
    for t, d in tot.items():
        print("TOTAL", t, " ".join(f"{k}={v}" for k, v in d.items()), flush=True)


def price():
    """Re-price the candidate from the TOTAL lines of out/*.captures.txt and *.screen.txt (run those first).
    x1 totals: research/cost-map/results/block-costs.tsv (233 Open blocks); all-block fold counts:
    research/composition-probes/open-strip-chain-precollapse/README.md section 1 (census, 233 blocks)."""
    def totals(path):
        out = {}
        for line in (HERE / "out" / path).read_text().splitlines():
            if line.startswith("TOTAL"):
                f = line.split()
                out[f[1]] = {k: int(v) for k, v in (x.split("=") for x in f[2:])}
        return out
    T = totals("bands_ppl_cf_check.captures.txt")
    Sc = totals("bands_ppl_cf_check.screen.txt")
    X = dict(steps=2_668_970, puts=1_647_746, strips=755_021, nodes=1_802_974, gaps=1_047_953, final=816_102,
             bands=827_858)
    REC = dict(steps=2_123_725, puts=1_285_185, strips=482_534, nodes=1_133_943)   # fold alone, all blocks
    # prices (vocab/prices.md, ns at 10t)
    step_r, step_c, put_in, put_cold = 6.19, 7.93, 5.55, 13.8
    strip_node, gap_node = 7.29, 4.12
    bottom_r, bottom_c = 1.8, 1.8 * 0.45 / 0.30   # the inventor's S4 pair (0.30 / 0.45)
    seal_r, seal_c, wire_r, wire_c = 5.0, 9.3, 3.75, 4.0
    miss = 3.65
    for tag in ("x1", "dev"):
        t = T[tag]; s = Sc[tag]
        f_steps = 1 - t["cfppl_steps"] / t["ship_steps"]
        f_puts = 1 - t["cfppl_puts"] / t["ship_puts"]
        rem_puts = t["ship_puts"] - t["cfppl_puts"]
        cold_share = (t["ship_cold16"] - t["cfppl_cold16"]) / rem_puts
        put_p = put_in * (1 - cold_share) + put_cold * cold_share
        f_strips = 1 - t["cfppl_strips"] / t["ship_strips"]
        ship_gaps = t["ship_init"] - t["ship_strips"]
        cf_pieces = t["cfppl_init"] - t["cfppl_strips"]
        f_gaps = 1 - cf_pieces / ship_gaps
        f_final = 1 - t["cfppl_final"] / t["ship_final"]
        f_litb = (t["ship_b_lit"] - t["cfppl_b_lit"]) / t["ship_bands"]
        absorbed_x1 = t["cfppl_absorbed"] / t["ship_strips"] * X["strips"]
        chains_x1 = t["cfppl_chains"] / t["ship_strips"] * X["strips"]
        pieces_x1 = cf_pieces / ship_gaps * X["gaps"]
        wire_c_tag = wire_c if tag == "x1" else 8.06        # release-prices.json band_vm distinct_ns
        wire_r_tag = wire_r if tag == "x1" else 8.06
        cls_rate = s["cls_miss"] / s["pieces"]
        for basis in (("captures-scaled", None), ("all-block fold counts", REC)) if tag == "x1" else \
                (("captures-scaled", None),):
            name, rec = basis
            if rec:
                cf_fold = 1 - t["cf_steps"] / t["ship_steps"]
                ppl_inc = t["cf_steps"] / t["ship_steps"] * (1 - t["cfppl_steps"] / t["cf_steps"])
                steps_rm = X["steps"] - rec["steps"] * (t["cfppl_steps"] / t["cf_steps"])
                puts_rm = X["puts"] - rec["puts"]
                strips_rm = X["strips"] - rec["strips"]
                nodes_after = rec["nodes"] * (t["cfppl_init"] / t["cf_init"])
                gaps_rm = (X["nodes"] - nodes_after) - strips_rm
                absorbed = strips_rm
                chains = 482_534 - 368_788                          # census log2 histogram, chains >= 2
                del cf_fold, ppl_inc
            else:
                steps_rm = f_steps * X["steps"]; puts_rm = f_puts * X["puts"]
                strips_rm = f_strips * X["strips"]; gaps_rm = f_gaps * X["gaps"]
                absorbed = absorbed_x1; chains = chains_x1
            bands_rm = f_litb * X["bands"]
            for fk, fkname in ((1.0, "stale 0.5.33 eliminate"), (0.686, "BM8 in-context (0.78 x 0.88)"),
                               (0.766, "pf_v6b whole-call point"), (0.61, "BM8 vs stage 12.24 ns/step")):
                S1r = steps_rm * step_r * fk / 1e6; S1c = steps_rm * step_c * fk / 1e6
                S2 = puts_rm * put_p * fk / 1e6
                S3c = (strips_rm * strip_node + gaps_rm * gap_node) / 1e6; S3r = 0.6 * S3c
                S4r = f_final * X["final"] * bottom_r / 1e6; S4c = f_final * X["final"] * bottom_c / 1e6
                S5r = bands_rm * seal_r / 1e6; S5c = bands_rm * seal_c / 1e6
                S6r = bands_rm * wire_r_tag / 1e6; S6c = bands_rm * wire_c_tag / 1e6
                K1r, K1f = 2 * X["strips"] * 1.5 / 1e6, 2 * X["strips"] * 0.5 / 1e6
                K2r_inv = pieces_x1 * 0.3 * miss / 1e6
                K2r = pieces_x1 * cls_rate * miss / 1e6
                K3r, K3f = 1.2 * absorbed / 241_870, 0.4 * absorbed / 241_870
                K4r, K4f = chains * put_in / 1e6, chains * 1.0 / 1e6
                gross_r = S1r + S2 + S3r + S4r + S5r + S6r
                gross_c = S1c + S2 + S3c + S4c + S5c + S6c
                book_r = K1r + K2r + K3r + K4r
                book_f = K1f + K3f + K4f
                print(f"PRICE {tag} [{name}; {fkname} x{fk}] removed steps={steps_rm:.0f} puts={puts_rm:.0f} "
                      f"strips={strips_rm:.0f} gaps={gaps_rm:.0f} lit_bands={bands_rm:.0f} | "
                      f"S1 {S1r:.2f}/{S1c:.2f} S2 {S2:.2f} S3 {S3r:.2f}/{S3c:.2f} S4 {S4r:.2f}/{S4c:.2f} "
                      f"S5 {S5r:.2f}/{S5c:.2f} S6 {S6r:.2f}/{S6c:.2f} gross {gross_r:.2f}/{gross_c:.2f} | "
                      f"K1 {K1r:.2f}/{K1f:.2f} K2 {K2r:.2f} (inv 0.3/piece {K2r_inv:.2f}; screen {cls_rate:.3f}/piece) "
                      f"K3 {K3r:.2f}/{K3f:.2f} K4 {K4r:.2f}/{K4f:.2f} book {book_r:.2f}/{book_f:.2f} | "
                      f"REALISTIC {gross_r - book_r:.2f} CEILING {gross_c - book_f:.2f}", flush=True)


# ------------------------------------------------------------------ drivers
def captures():
    from load import blocks, load
    costs = {}
    lines = (REPO / "research/cost-map/results/block-costs.tsv").read_text().splitlines()
    hdr = lines[0].split("\t")
    for r in lines[1:]:
        f = dict(zip(hdr, r.split("\t")))
        costs[int(f["block"])] = f
    tot = {}
    for b in blocks():
        B = load(b)
        L = np.asarray(B.L)
        res = run_block(L, B.p, 16, want_kinds=True)
        st_cap = np.asarray(B.strips).tolist()
        strips_ok = [tuple(s) for s in st_cap] == [tuple(s) for s in res["_strips"]]
        thin_ok = bool((np.asarray(B.thin) == res["_ref"]["thin"]).all())
        line = dict(tag=f"{b[0]}-b{b[1]}", n=res["_n"], m=res["_m"], ns=res["_ns"], strips_ok=strips_ok,
                    thin_ok=thin_ok)
        for v in ("ship", "cf", "ppl", "cfppl"):
            r = res[v]
            for k in ("ok", "init", "strips", "dg", "ig", "litn", "final", "bands", "b_lit", "b_short", "b_long",
                      "steps", "sc", "botw", "topw", "eq", "puts", "put_bytes", "cold16", "cold32", "gapgap",
                      "empty_x", "empty_y", "absorbed", "chains", "cycles", "widest", "widest_act"):
                line[f"{v}_{k}"] = r[k]
            line[f"{v}_bpmiss"] = gshare(elim_branch_outcomes(r["kinds"]))
            line[f"{v}_bpbr"] = len(elim_branch_outcomes(r["kinds"]))
        if b[0] == "x1":
            c = costs[b[1]]
            s = res["ship"]
            pc = {"init_nodes": s["init"], "final_nodes": s["final"], "steps": s["steps"],
                  "bot_wins": s["botw"], "top_wins": s["topw"], "equal": s["eq"], "self_close": s["sc"],
                  "puts": s["puts"], "put_bytes": s["put_bytes"], "bands": s["bands"],
                  "bands_short": s["b_short"], "bands_long": s["b_long"]}
            line["prod_match"] = all(int(c[k]) == v for k, v in pc.items())
            if not line["prod_match"]:
                line["prod_diff"] = {k: (int(c[k]), v) for k, v in pc.items() if int(c[k]) != v}
        wc = walk_counts(res["_strips"], res["_n"])
        line.update(w_items=wc["items"], w_switches=wc["switches"], w_coinc=wc["coincident"], w_links=wc["links"])
        # gshare screen of the walk's data-dependent decisions (branchy form): merge side, skip in each order
        line["w_bp_merge"] = gshare([(11, t == 1) for t in wc["typ"]])
        line["w_bp_skipdom"] = gshare([(12, s) for s in wc["dom_seq"]])
        line["w_bp_skipimg"] = gshare([(13, s) for s in wc["img_seq"]])
        print(" ".join(f"{k}={v}" for k, v in line.items()), flush=True)
        for k, v in line.items():
            if isinstance(v, (bool, int, np.integer)):
                tot.setdefault(b[0], {}).setdefault(k, 0)
                if k.endswith("widest") or k.endswith("widest_act"):
                    tot[b[0]][k] = max(tot[b[0]][k], int(v))
                else:
                    tot[b[0]][k] += int(v)
    for t, d in tot.items():
        print("TOTAL", t, " ".join(f"{k}={v}" for k, v in d.items()), flush=True)


def small():
    cases = fails = 0
    links_seen = cyc_seen = lit_seen = 0
    for alpha, nmax in ((2, 11), (3, 7)):
        for n in range(1, nmax + 1):
            for Lt in itertools.product(range(alpha), repeat=n):
                L = np.array(Lt, np.uint8)
                for p in range(n):
                    for limit in (0, 1, 2, 3):
                        res = run_block(L, p, limit)
                        cases += 1
                        links_seen += res["cfppl"]["absorbed"] > 0
                        cyc_seen += res["cf"]["cycles"] > 0
                        lit_seen += res["cfppl"]["litn"] > 0
                        for v in ("ship", "cf", "ppl", "cfppl"):
                            if not res[v]["ok"]:
                                fails += 1
                                if fails <= 10:
                                    print("FAIL", v, Lt, p, limit, flush=True)
        print(f"alpha={alpha} through n={nmax}: cases={cases} fails={fails} with_links={links_seen} "
              f"with_closed_cycles={cyc_seen} with_literal_nodes={lit_seen}", flush=True)
    print(f"SMALL cases={cases} fails={fails} with_links={links_seen} with_closed_cycles={cyc_seen} "
          f"with_literal_nodes={lit_seen}")


def periodic():
    rnd = random.Random(20261224)
    cases = fails = links_seen = cyc_seen = 0
    blocks = []
    for per in ("ab", "aab", "abc", "aaab", "abab", "a", "abcabd", "aaaaaaaaab"):
        for rep in (3, 7, 20, 60):
            blocks.append(bytes(per * rep, "ascii"))
    for _ in range(300):
        k = rnd.randint(1, 4)
        u = bytes(rnd.choice(b"ab" if k < 3 else b"abc") for _ in range(rnd.randint(1, 6)))
        # long runs: blow letters up so runs exceed small and large LIMITs
        u = b"".join(bytes([c]) * rnd.randint(1, 30) for c in u)
        blocks.append(u * rnd.randint(1, 12))
    for _ in range(300):
        s = b"".join(bytes([rnd.choice(b"abcd")]) * rnd.randint(1, 40) for _ in range(rnd.randint(2, 40)))
        blocks.append(s)
    for s in blocks:
        n = len(s)
        # BWT of the cyclic rotations, ties broken by index (stable); p = row of rotation 0
        rots = sorted(range(n), key=lambda i: (s[i:] + s[:i], i))
        L = np.array([s[(i - 1) % n] for i in rots], np.uint8)
        p = rots.index(0)
        for limit in (0, 1, 3, 16):
            for pp in sorted({p, 0, n - 1, n // 2}):
                res = run_block(L, pp, limit)
                cases += 1
                links_seen += res["cfppl"]["absorbed"] > 0
                cyc_seen += res["cf"]["cycles"] > 0
                for v in ("ship", "cf", "ppl", "cfppl"):
                    if not res[v]["ok"]:
                        fails += 1
                        if fails <= 10:
                            print("FAIL", v, s[:40], pp, limit, flush=True)
    print(f"PERIODIC cases={cases} fails={fails} with_links={links_seen} with_closed_cycles={cyc_seen}")


if __name__ == "__main__":
    mode = sys.argv[1] if len(sys.argv) > 1 else "captures"
    {"captures": captures, "small": small, "periodic": periodic, "screen": screen, "price": price}[mode]()
