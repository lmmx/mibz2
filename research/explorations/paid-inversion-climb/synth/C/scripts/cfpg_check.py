#!/usr/bin/env python3
"""cfpg_check.py: independent adversarial replay for candidate `chainfold-pairedgap` (1c = the 1a-bf exact-chain
fold plus the P0 paired-gap layout), climb b, checker 2. Build-free: Python 3 + numpy on the 16 shared captures and
on #4010's exhaustive small-block suite. Compiles nothing. Does not import the inventor's chainfold_place.py.

Written from the shipped source at /home/user/scratch/pic/base/src (pin 10ffe9de12b6):
  * node build: out_scratch_flat.rs:550-627 (strip nodes, domain pass with ret_start, image pass, close :1642);
  * BM8 right-end elimination: out_scratch_flat.rs:2060-2172 (left starts at n, stop at 0, four cases);
  * assign_bottom :1444 (bottom coordinates along side 1), seal :723-866 (bands per byte, rle_meta suffix and
    interior flags are taken only from non-literal words);
  * wiring's aa-band flag: open.rs:2128-2170 (a band is an aa band iff its successor ranks meet J(a,1)).
The fold is placed as the inventor specifies 1a-bf: image pass FIRST with a validated u16 tile probe, a strip
whose image is the domain of its successor is skipped (image gap carried), then the domain pass skips absorbed
strips, walks succ from each head to the tail and writes one node (fixed id = tail + 1) with the chain's bytes,
tail byte first.

Checks (all printed; JSON in out/cfpg_check.json):
  A. captures (16 blocks): tile directory vs a dictionary ground truth (garbage-initialised table: stale tolerance),
     stock counts vs production (block-costs.tsv, 8 x1 blocks, 12 counters), per-row (k -> dst, word) of stock and
     folded bands vs an independent tour reference, non-literal band identity (RLE1 suffix/interior bands), aa-band
     flags (false positives) and the J(a,1) hit rows, widest node vs CERTIFIED_WIDTH, step kinds, final nodes.
  B. exhaustive small suite (synth/tools.py T._small(), 4,476 blocks): stock and folded shipped-style bodies vs the
     suite's reference Bands per row, in four fold modes (cycles raw, cycles deleted as M1, tile-directory subset,
     random link subsets), plus P0's strong per-step invariant (paired-gap-endpoint/gaps.py `trial`) on every folded
     arena with at most 7 nodes.

    python3 cfpg_check.py            # A and B, writes out/cfpg_check.{txt,json}
    python3 cfpg_check.py A          # captures only
    python3 cfpg_check.py B          # small suite only
"""
import json
import random
import sys
from collections import Counter
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
REPO = INV.parents[2]
sys.path.insert(0, str(INV / "captures"))
sys.path.insert(0, str(INV / "synth"))
from load import blocks, load  # noqa: E402

COSTS = REPO / "research/cost-map/results/block-costs.tsv"
CERTIFIED_WIDTH = 32_768
INLINE = 16
OUT = HERE / "out"


# ------------------------------------------------------------------ identification
def links_truth(frm, to, w):
    """Ground truth exact links y -> x (to_y == from_x and w_y == w_x), by a dictionary on from."""
    at = {int(f): i for i, f in enumerate(frm)}
    succ = [-1] * len(frm)
    for y in range(len(frm)):
        x = at.get(int(to[y]), -1)
        if x >= 0 and w[x] == w[y]:
            succ[y] = x
    return succ


def links_tile(frm, to, w, n, shift=4, seed=0):
    """The inventor's StripTileDir: u16 table on from >> shift, never cleared (garbage-initialised here), filled in
    L order (last write wins), probed by to >> shift and validated (c < ns and from_c == to_y and w_c == w_y)."""
    ns = len(frm)
    rng = np.random.default_rng(seed)
    tile = rng.integers(0, 65536, size=(n >> shift) + 2, dtype=np.int64)     # stale garbage
    tile[np.asarray(frm, dtype=np.int64) >> shift] = np.arange(ns)           # numpy: last duplicate wins
    c = tile[np.asarray(to, dtype=np.int64) >> shift]
    ok = c < ns
    cc = np.where(ok, c, 0)
    frm_a, w_a = np.asarray(frm), np.asarray(w)
    ok &= (frm_a[cc] == np.asarray(to)) & (w_a[cc] == w_a) if ns else ok
    return [int(cc[y]) if ok[y] else -1 for y in range(ns)]


def cnt_hops_of(h, succ):
    k = 0
    while succ[h] >= 0:
        h = succ[h]; k += 1
    return k


def chains_of(succ):
    """Heads (no predecessor) walked to tails; strips not reached from any head lie on closed exact cycles."""
    ns = len(succ)
    has_pred = [False] * ns
    for x in succ:
        if x >= 0:
            has_pred[x] = True
    seen = [False] * ns
    chains = []
    for h in range(ns):
        if has_pred[h]:
            continue
        ch = [h]
        seen[h] = True
        while succ[ch[-1]] >= 0:
            ch.append(succ[ch[-1]])
            seen[ch[-1]] = True
        chains.append(ch)
    cyc = [i for i in range(ns) if not seen[i]]
    return chains, cyc


# ------------------------------------------------------------------ branch predictors (screening proxies only)
class Pred:
    """Per-site 2-bit bimodal and a 14-bit gshare, fed (site, outcome); mispredict counts per site."""
    def __init__(self):
        self.bi = {}
        self.gs = [1] * (1 << 14)
        self.h = 0
        self.mb = Counter()
        self.mg = Counter()

    def see(self, site, taken):
        c = self.bi.get(site, 1)
        if (c >= 2) != taken:
            self.mb[site] += 1
        self.bi[site] = min(3, c + 1) if taken else max(0, c - 1)
        i = ((site * 0x9E3779B1) >> 18 ^ self.h) & 0x3FFF
        g = self.gs[i]
        if (g >= 2) != taken:
            self.mg[site] += 1
        self.gs[i] = min(3, g + 1) if taken else max(0, g - 1)
        self.h = ((self.h << 1) | int(taken)) & 0x3FFF


# ------------------------------------------------------------------ arena (shipped list structure)
class Arena:
    def __init__(self):
        self.p = [[0], [0]]
        self.x = [[0], [0]]
        self.width = [0]
        self.word = [b""]

    def node(self, wd, wo):
        for s in (0, 1):
            self.p[s].append(0)
            self.x[s].append(0)
        self.width.append(wd)
        self.word.append(wo)
        return len(self.width) - 1

    def reserve(self, k):                       # fixed ids 1..k (strip / chain slots), written later
        for _ in range(k):
            self.node(0, b"")

    def append(self, lst, i, s):
        if lst[1] == 0:
            lst[0] = i
        else:
            self.x[s][lst[1]] = i
        self.p[s][i] = lst[1]
        lst[1] = i

    def close(self, s, first, second):
        prev = 0
        for head, tail in (first, second):
            if tail == 0:
                continue
            self.x[s][prev] = head
            self.p[s][head] = prev
            prev = tail
        self.x[s][prev] = 0
        self.p[s][0] = prev


def build(frm, to, w, c, n, first=None, succ=None, mode="stock", pred=None, alt=None):
    """Shipped classic build (mode 'stock'), or the 1a-bf fused fold (image pass first, domain pass second) on the
    links `succ`. mode 'raw': strips on closed exact cycles stay unfolded; 'del': cycles are deleted (M1); the
    returned dict says whether the 1a-bf cycle guard (hits == strips reached from heads) would fall back."""
    ns = len(frm)
    A = Arena()
    cnt = dict(dgaps=0, igaps=0, chain_words=0, chain_bytes=0, hops=0, cycle_strips=0, guard_fallback=False)
    absorbed = [False] * ns
    hassucc = [False] * ns
    tail_of = list(range(ns))
    word_of = [bytes([c[i]]) for i in range(ns)]
    if mode != "stock":
        chains, cyc = chains_of(succ)
        cnt["cycle_strips"] = len(cyc)
        hits = sum(1 for v in succ if v >= 0)
        reached = sum(len(ch) - 1 for ch in chains)
        cnt["guard_fallback"] = hits != reached
        for ch in chains:
            for x in ch[1:]:
                absorbed[x] = True
            for y in ch[:-1]:
                hassucc[y] = True
            tail_of[ch[0]] = ch[-1]
            if len(ch) > 1:
                word_of[ch[0]] = bytes(c[s] for s in reversed(ch))
                cnt["chain_words"] += 1
                cnt["chain_bytes"] += len(ch)
                cnt["hops"] += len(ch) - 1
        if mode == "del":                       # M1: a closed exact cycle leaves both row spaces
            for i in cyc:
                absorbed[i] = True
                hassucc[i] = True
    A.reserve(ns)                               # ids 1..ns; absorbed slots stay unwritten
    order = [[0, 0], [0, 0]]
    term = [[0, 0], [0, 0]]
    ret = None
    if mode == "stock":
        for i in range(ns):
            A.width[i + 1], A.word[i + 1] = w[i], word_of[i]
    passes = ("dom", "img") if mode == "stock" else ("img", "dom")
    for ps in passes:
        if ps == "dom":
            x = gap = cum = 0
            fb = 0
            ret = [0] * 257
            for i in range(ns):                 # every strip in original coordinates (ret_start sees all)
                if first is not None:
                    if x < frm[i]:
                        while fb < 256 and first[fb] <= x:
                            ret[fb] = cum; fb += 1
                        while fb < 256 and first[fb] < frm[i]:
                            ret[fb] = cum + (first[fb] - x); fb += 1
                        cum += frm[i] - x
                if pred is not None:          # stock: `x < s.from` (101); fold: survivor with a carried gap (104)
                    pred.see(101 if mode == "stock" else 104, (frm[i] > x) if mode == "stock"
                             else (not absorbed[i] and gap + frm[i] - x > 0))
                gap += frm[i] - x
                x = frm[i] + w[i]
                if absorbed[i]:
                    continue
                if pred is not None and mode != "stock":   # head walk `while succ >= 0` (105), one test a hop + exit
                    hk = cnt_hops_of(i, succ)
                    for _ in range(hk):
                        pred.see(105, True)
                    pred.see(105, False)
                    if alt is not None:        # the inventor's survivor-only model: walk, then the gap test (106)
                        for _ in range(hk):
                            alt.see(105, True)
                        alt.see(105, False)
                        alt.see(106, gap > 0)
                if gap:
                    g = A.node(gap, b""); A.append(order[0], g, 0); A.append(term[1], g, 1); cnt["dgaps"] += 1
                gap = 0
                t = tail_of[i]
                if mode != "stock":
                    A.width[t + 1], A.word[t + 1] = w[i], word_of[i]
                A.append(order[0], t + 1, 0)
            if first is not None:
                if x < n:
                    while fb < 256 and first[fb] <= x:
                        ret[fb] = cum; fb += 1
                    while fb < 256 and first[fb] < n:
                        ret[fb] = cum + (first[fb] - x); fb += 1
                    cum += n - x
                while fb <= 256:
                    ret[fb] = cum; fb += 1
            gap += n - x
            if gap:
                g = A.node(gap, b""); A.append(order[0], g, 0); A.append(term[1], g, 1); cnt["dgaps"] += 1
        else:
            img = sorted(range(ns), key=lambda i: to[i])
            x = gap = 0
            for i in img:
                if pred is not None:          # stock: `x < s.to` (102); fold: tail with a carried gap (103)
                    pred.see(102 if mode == "stock" else 103, (to[i] > x) if mode == "stock"
                             else (not hassucc[i] and gap + to[i] - x > 0))
                gap += to[i] - x
                x = to[i] + w[i]
                if hassucc[i]:
                    continue
                if alt is not None and mode != "stock":
                    alt.see(107, gap > 0)
                if gap:
                    g = A.node(gap, b""); A.append(order[1], g, 1); A.append(term[0], g, 0); cnt["igaps"] += 1
                gap = 0
                A.append(order[1], i + 1, 1)    # a tail (or single strip) carries its own fixed id
            gap += n - x
            if gap:
                g = A.node(gap, b""); A.append(order[1], g, 1); A.append(term[0], g, 0); cnt["igaps"] += 1
    for s in (0, 1):
        A.close(s, term[s], order[s])
    live = set()
    for s in (0, 1):
        i = A.x[s][0]
        while i:
            live.add(i); i = A.x[s][i]
    cnt["init_nodes"] = len(live)
    cnt["interior"] = n - sum(w[i] for i in range(ns) if absorbed[i])
    cnt["widest"] = max(A.width[i] for i in live) if live else 0
    cnt["ret_start"] = ret
    return A, cnt


def bm8(A, left, pred=None):
    """eliminate_narrow_bm8_avx2 (out_scratch_flat.rs:2060) on the Python arena; counts every step class."""
    P0, X0, P1, X1, W, WD = A.p[0], A.x[0], A.p[1], A.x[1], A.width, A.word
    st = Counter()
    x, y = P0[0], P1[0]
    aw, bw = W[x], W[y]
    wx, wy = WD[x], WD[y]
    while left != 0:
        wm = aw if aw < bw else bw
        if wm == 0 or wm > left:
            break
        left -= wm
        st["steps"] += 1
        if pred is not None:
            pred.see(1, x == y)
        if x == y:
            st["sc"] += 1
            px, py = P0[x], P1[x]
            X0[px] = 0; X1[py] = 0
            x, y = px, py
            aw, bw, wx, wy = W[x], W[y], WD[x], WD[y]
            continue
        if pred is not None:
            pred.see(2, not wx)
            if wx:
                pred.see(3, not wy)
                if wy:
                    pred.see(4, len(wx) <= 32 and len(wy) <= 32)
            pred.see(5, aw < bw)
            if aw >= bw:
                pred.see(6, aw > bw)
        if not wx:
            wd = wy
        elif not wy:
            wd = wx
        else:
            wd = wx + wy
            st["puts"] += 1
            st["put_bytes"] += len(wd)
            if len(wx) > 32 or len(wy) > 32:
                st["cold"] += 1
        if aw < bw:
            st["lt"] += 1
            px = P0[x]; X0[px] = 0; ny = X0[y]
            P0[x] = y; X0[x] = ny; X0[y] = x; P0[ny] = x
            W[x] = aw; WD[x] = wd
            bw -= aw
            if pred is not None:
                pred.see(7, ny == 0)
            if ny == 0:
                wx = wd
            else:
                x = px; aw, wx = W[x], WD[x]
        elif aw > bw:
            st["gt"] += 1
            py = P1[y]; X1[py] = 0; nx = X1[x]
            P1[y] = x; X1[y] = nx; X1[x] = y; P1[nx] = y
            W[y] = bw; WD[y] = wd
            aw -= bw
            if pred is not None:
                pred.see(8, nx == 0)
            if nx == 0:
                wy = wd
            else:
                y = py; bw, wy = W[y], WD[y]
        else:
            st["eq"] += 1
            px = P0[x]; X0[px] = 0
            py0, ny0 = P0[y], X0[y]
            P0[x] = py0; X0[x] = ny0; X0[py0] = x; P0[ny0] = x
            py1 = P1[y]; X1[py1] = 0
            W[x] = aw; WD[x] = wd
            if pred is not None:
                pred.see(9, ny0 == 0)
            if ny0 == 0:
                wx = wd
            else:
                x = px; aw, wx = W[x], WD[x]
            y = py1; bw, wy = W[y], WD[y]
    P0[0], P1[0] = x, y
    if x:
        W[x] = aw
    if y:
        W[y] = bw
    st["left"] = left
    return st


def seal(A, thin_cnt):
    """assign_bottom along side 1, then the seal walk along side 0: bands (k0, k1, dst, node word, byte)."""
    bot = {}
    acc = 0
    i = A.x[1][0]
    final = 0
    while i:
        bot[i] = acc; acc += A.width[i]; final += 1; i = A.x[1][i]
    bands = []
    i = A.x[0][0]
    in_node = k = 0
    for a in range(256):
        end = k + int(thin_cnt[a])
        while k < end:
            wdt = min(end - k, A.width[i] - in_node)
            assert wdt > 0
            bands.append((k, k + wdt, bot[i] + in_node, A.word[i], a))
            in_node += wdt
            k += wdt
            if in_node == A.width[i]:
                i = A.x[0][i]; in_node = 0
    assert i == 0
    return bands, final


def band_classes(bands):
    lit = sum(1 for b in bands if len(b[3]) == 0)
    short = sum(1 for b in bands if 0 < len(b[3]) < INLINE)
    return dict(bands=len(bands), lit=lit, short=short, long=len(bands) - lit - short)


# ------------------------------------------------------------------ capture reference, independent of off/wlen/S
def reference(B):
    n = B.n
    L = np.asarray(B.L)
    thin = np.asarray(B.thin)
    walk = np.asarray(B.walk, dtype=np.int64)
    text = L[walk]
    drank = np.cumsum(thin) - 1                         # retained rank of a thin row (row order)
    Sw = np.flatnonzero(thin[walk])                     # walk positions of thin emissions
    m = len(Sw)
    rows = walk[Sw]                                     # thin row emitted at Sw[i]
    nxt = np.roll(rows, -1)                             # the next thin row of the tour
    rows_sorted = np.flatnonzero(thin)
    korder = np.lexsort((rows_sorted, L[rows_sorted]))  # k order: (byte, row) over thin rows
    k_of_row = np.empty(n, np.int64)
    k_of_row[rows_sorted[korder]] = np.arange(m)
    k = k_of_row[nxt]                                   # row k of the F axis is the successor q of tour i
    tt = np.concatenate([text, text])
    ends = np.concatenate([Sw[1:], [Sw[0] + n]])
    ref_d = np.empty(m, np.int64); ref_d[k] = drank[rows]
    ref_y = np.empty(m, np.int64); ref_y[k] = drank[nxt]
    ref_w = [None] * m
    for i, (s, e) in enumerate(zip(Sw.tolist(), ends.tolist())):
        ref_w[int(k[i])] = tt[s + 1:e + 1].tobytes()   # bytes after row i's emission, through q's
    cnt_all = np.bincount(L, minlength=256)
    first = np.concatenate([[0], np.cumsum(cnt_all)[:-1]]).astype(np.int64)
    ret_ref = [int(np.searchsorted(rows_sorted, first[a])) for a in range(256)] + [m]
    return ref_d, ref_w, ref_y, first.tolist(), ret_ref


def check_rows(bands, ref_d, ref_w):
    for (k0, k1, dst, wd, a) in bands:
        if not np.array_equal(ref_d[k0:k1], np.arange(dst, dst + k1 - k0)):
            return False
        full = wd + bytes([a])
        for j in range(k0, k1):
            if ref_w[j] != full:
                return False
    return bands[-1][1] == len(ref_d) if bands else len(ref_d) == 0


def aa_flags(bands, ref_y, ret):
    """open.rs:2148-2166 on exact per-row successor ranks; returns flagged band count, false positives (flagged
    bands with no row in J(a,1)) and the J(a,1) rows covered by flagged bands."""
    flagged = fp = 0
    covered = 0
    for (k0, k1, dst, wd, a) in bands:
        lo1, hi1 = ret[a], ret[a + 1]
        if lo1 >= hi1:
            continue
        y0, y1 = ref_y[k0], ref_y[k1 - 1]
        if y1 >= lo1 and y0 < hi1:
            flagged += 1
            ys = ref_y[k0:k1]
            inside = int(((ys >= lo1) & (ys < hi1)).sum())
            covered += inside
            if inside == 0:
                fp += 1
    return flagged, fp, covered


def footprint(frm, to, succ, gaps_stock, gaps_fold):
    """64-B lines first touched in the build phase (the per-worker scratch is a block old: prices.md, memory traffic).
    Narrow node = 16 B (map/code.md 5.6), 4 a line. Stock: strip slots 1..ns written in id order by the creation loop
    (sequential), gap nodes appended in id order (sequential). 1a-bf: the u16 tile table (n/16 entries, 32 a line)
    filled in L order (sequential), surviving strips' slots first touched by the image pass in image order (scattered),
    fewer gap nodes (sequential). Probe reads hit table lines the fill just wrote (counted as warm)."""
    ns = len(frm)
    chains, _ = chains_of(succ)
    tails = sorted(ch[-1] for ch in chains)
    return dict(stock_seq=(ns + 1 + 3) // 4 + (gaps_stock + 3) // 4,
                fold_seq=len({f >> 9 for f in frm}) + (gaps_fold + 3) // 4,
                fold_scattered=len({(t + 1) >> 2 for t in tails}),
                probe_lines=len({t_ >> 9 for t_ in to}), table_span=(max(frm) >> 9) + 1 if ns else 0)


def costs():
    lines = COSTS.read_text().splitlines()
    hdr = lines[0].split("\t")
    return {int(r.split("\t")[0]): dict(zip(hdr, r.split("\t"))) for r in lines[1:]}


def part_a(log):
    C = costs()
    res = []
    for b in blocks():
        B = load(b)
        st = np.asarray(B.strips, dtype=np.int64)
        frm, to, w, c = (st[:, j].tolist() for j in range(4))
        n, ns = B.n, len(frm)
        L = np.asarray(B.L)
        thin_cnt = np.bincount(L[np.asarray(B.thin)], minlength=256)
        ref_d, ref_w, ref_y, first, ret_ref = reference(B)
        truth = links_truth(frm, to, w)
        tl = links_tile(frm, to, w, n, seed=b[1] + (0 if b[0] == "x1" else 1000))
        r = dict(tag=f"{b[0]}-b{b[1]}", n=n, m=len(ref_d), ns=ns,
                 links=sum(1 for v in truth if v >= 0),
                 tile_hits=sum(1 for v in tl if v >= 0),
                 tile_false=sum(1 for y in range(ns) if tl[y] >= 0 and tl[y] != truth[y]),
                 tile_missed=sum(1 for y in range(ns) if truth[y] >= 0 and tl[y] != truth[y]),
                 tile_collisions=ns - len(set(f >> 4 for f in frm)),
                 narrow=sum(1 for v in w if v < 17))
        for arm, succ, mode in (("stock", None, "stock"), ("fold", tl, "raw")):
            pb, pe, pa = Pred(), Pred(), Pred()
            A, bc = build(frm, to, w, c, n, first, succ, mode, pb, pa)
            es = bm8(A, bc["interior"], pe)
            bands, final = seal(A, thin_cnt)
            ok = check_rows(bands, ref_d, ref_w)
            misp = dict(elim_mb=sum(pe.mb.values()), elim_mg=sum(pe.mg.values()),
                        **{f"b{k}_mb": v for k, v in pb.mb.items()}, **{f"b{k}_mg": v for k, v in pb.mg.items()},
                        **{f"alt{k}_mb": v for k, v in pa.mb.items()}, **{f"alt{k}_mg": v for k, v in pa.mg.items()})
            fl, fp, cov = aa_flags(bands, ref_y, bc["ret_start"])
            r[arm] = dict(exact=ok, init=bc["init_nodes"], dgaps=bc["dgaps"], igaps=bc["igaps"], final=final,
                          widest=bc["widest"], left=es["left"], ret_ok=bc["ret_start"] == ret_ref,
                          chain_words=bc["chain_words"], chain_bytes=bc["chain_bytes"], hops=bc["hops"],
                          cycles=bc["cycle_strips"], guard=bc["guard_fallback"],
                          aa_flagged=fl, aa_fp=fp, aa_rows=cov, **misp,
                          **{k: es[k] for k in ("steps", "sc", "lt", "gt", "eq", "puts", "put_bytes", "cold")},
                          **band_classes(bands))
            r[arm + "_nonlit"] = sorted((b_[0], b_[1], b_[2], b_[3], b_[4]) for b_ in bands if b_[3])
            r[arm + "_lit_rows"] = sum(b_[1] - b_[0] for b_ in bands if not b_[3])
        r["nonlit_identical"] = r.pop("stock_nonlit") == r.pop("fold_nonlit")
        r["lines"] = footprint(frm, to, tl, r["stock"]["dgaps"] + r["stock"]["igaps"],
                               r["fold"]["dgaps"] + r["fold"]["igaps"])
        r["lit_rows_identical"] = r.pop("stock_lit_rows") == r.pop("fold_lit_rows")
        if b[0] == "x1":
            p = C[b[1]]
            s = r["stock"]
            pairs = (("init_nodes", s["init"]), ("final_nodes", s["final"]), ("steps", s["steps"]),
                     ("self_close", s["sc"]), ("equal", s["eq"]), ("puts", s["puts"]), ("put_bytes", s["put_bytes"]),
                     ("bands", s["bands"]), ("bands_short", s["short"]), ("bands_long", s["long"]),
                     ("bot_wins", s["lt"]), ("top_wins", s["gt"]))
            r["prod_mismatch"] = [k for k, v in pairs if int(p[k]) != v]
        res.append(r)
        s, f = r["stock"], r["fold"]
        log(f"{r['tag']} ns={ns} links={r['links']} tile_hits={r['tile_hits']} false={r['tile_false']} "
            f"missed={r['tile_missed']} exact={s['exact']}/{f['exact']} prod_mismatch={r.get('prod_mismatch')} "
            f"init {s['init']}->{f['init']} steps {s['steps']}->{f['steps']} (eq {s['eq']}->{f['eq']}, "
            f"lt {s['lt']}->{f['lt']}, gt {s['gt']}->{f['gt']}) final {s['final']}->{f['final']} "
            f"bands {s['bands']}->{f['bands']} lit {s['lit']}->{f['lit']} nonlit_same={r['nonlit_identical']} "
            f"aa {s['aa_flagged']}/{s['aa_fp']}->{f['aa_flagged']}/{f['aa_fp']} aa_rows {s['aa_rows']}->{f['aa_rows']} "
            f"widest {s['widest']}->{f['widest']} ret_ok={s['ret_ok']}/{f['ret_ok']} left={s['left']}/{f['left']}")
    tot = {}
    for r in res:
        t = tot.setdefault(r["tag"][:2] if r["tag"].startswith("x1") else "dev", Counter())
        for k in ("ns", "links", "tile_hits", "tile_false", "tile_missed", "tile_collisions", "narrow", "n", "m"):
            t[k] += r[k]
        for k, v in r["lines"].items():
            t["lines_" + k] += v
        t["nonlit_identical"] += int(r["nonlit_identical"])
        t["lit_rows_identical"] += int(r["lit_rows_identical"])
        t["prod_ok"] += int(r.get("prod_mismatch") == [])
        for arm in ("stock", "fold"):
            for k, v in r[arm].items():
                if isinstance(v, bool):
                    t[f"{arm}_{k}"] += int(v)
                elif k == "widest":
                    t[f"{arm}_widest"] = max(t[f"{arm}_widest"], v)
                else:
                    t[f"{arm}_{k}"] += v
    for k, t in tot.items():
        log("TOTAL " + k + " " + " ".join(f"{a}={b}" for a, b in sorted(t.items())))
    return res, {k: dict(v) for k, v in tot.items()}


# ------------------------------------------------------------------ exhaustive small suite
def small_inputs(env):
    strips, thin, mark, n = env["Strips"]
    tot = Counter()
    for cc, ww in thin:
        tot[cc] += ww
    for _p, _tb, cc, ww in strips:
        tot[cc] += ww
    first, acc = [0] * 256, 0
    for cc in range(256):
        first[cc], acc = acc, acc + tot[cc]
    seen = Counter()
    frm, to, w, c = [], [], [], []
    for pos, tb, cc, ww in strips:
        frm.append(pos); to.append(first[cc] + tb + seen[cc]); w.append(ww); c.append(cc)
        seen[cc] += ww
    thin_cnt = [0] * 256
    for cc, ww in thin:
        thin_cnt[cc] += ww
    return frm, to, w, c, n, thin_cnt, mark


def rows_of(bands):
    out = []
    for (k0, k1, dst, wd, a) in bands:
        for j in range(k1 - k0):
            out.append((dst + j, tuple(wd) + (a,)))
    return tuple(out)


def p0_trial(A):
    """Run paired-gap-endpoint/gaps.py's strong invariant (every remote pointer and spelling after every elementary
    change) on a built arena: labels are the live nodes, relabelled 1..N in side-0 order."""
    sys.path.insert(0, str(REPO / "research/composition-probes/paired-gap-endpoint"))
    import gaps  # noqa: E402
    lab = {}
    i = A.x[0][0]
    while i:
        lab[i] = len(lab) + 1; i = A.x[0][i]
    top, bot = [], []
    i = A.x[0][0]
    while i:
        top.append(lab[i]); i = A.x[0][i]
    i = A.x[1][0]
    while i:
        bot.append(lab[i]); i = A.x[1][i]
    if sorted(top) != sorted(bot):
        return False
    width = {lab[i]: A.width[i] for i in lab}
    gaps.trial(top, bot, width, Counter())
    return True


def part_b(log):
    import tools as T  # noqa: E402
    rng = random.Random(20261224)
    agg = Counter()
    bad = []
    for env, blk in T._small():
        frm, to, w, c, n, thin_cnt, mark = small_inputs(env)
        ref = env["Bands"][0]
        agg["blocks"] += 1
        agg["strips"] += len(frm)
        truth = links_truth(frm, to, w)
        agg["links"] += sum(1 for v in truth if v >= 0)
        A, bc = build(frm, to, w, c, n)
        es = bm8(A, bc["interior"])
        bands, _ = seal(A, thin_cnt)
        if es["left"] != 0 or rows_of(bands) != ref:
            agg["stock_bad"] += 1
            bad.append(("stock", blk.name if hasattr(blk, "name") else str(blk)))
            continue
        _, cyc = chains_of(truth)
        agg["cycle_strips"] += len(cyc)
        agg["cyclic_blocks"] += int(bool(cyc))
        tl = links_tile(frm, to, w, n, shift=4, seed=rng.randrange(1 << 30))
        agg["tile_hits"] += sum(1 for v in tl if v >= 0)
        agg["tile_false"] += sum(1 for y in range(len(frm)) if tl[y] >= 0 and tl[y] != truth[y])
        sub = [v if (v >= 0 and rng.random() < 0.5) else -1 for v in truth]
        for name, succ, mode in (("raw", truth, "raw"), ("del", truth, "del"), ("tile", tl, "raw"),
                                 ("subset", sub, "raw")):
            A, bc = build(frm, to, w, c, n, None, succ, mode)
            try:
                es = bm8(A, bc["interior"])
                bands, _ = seal(A, thin_cnt)
                good = es["left"] == 0 and rows_of(bands) == ref
            except (AssertionError, IndexError, KeyError):
                good = False
            agg[f"{name}_ok"] += int(good)
            agg[f"{name}_bad"] += int(not good)
            if not good and len(bad) < 12:
                bad.append((name, str(getattr(blk, "name", blk)), len(frm), len(cyc)))
            if name == "raw" and good:
                agg["guard_fallback"] += int(bc["guard_fallback"])
            if name == "raw" and good and bc["init_nodes"] <= 7:
                A2, bc2 = build(frm, to, w, c, n, None, succ, mode)
                try:
                    agg["p0_ok"] += int(p0_trial(A2))
                except AssertionError:
                    agg["p0_bad"] += 1
    log("SMALL " + " ".join(f"{k}={v}" for k, v in sorted(agg.items())))
    for x in bad:
        log(f"  counterexample {x}")
    return dict(agg), bad


def main():
    OUT.mkdir(exist_ok=True)
    lines = []

    def log(s):
        print(s, flush=True)
        lines.append(s)

    which = sys.argv[1] if len(sys.argv) > 1 else "AB"
    res = {}
    if "A" in which:
        rows, tot = part_a(log)
        res["captures"] = dict(blocks=rows, totals=tot)
    if "B" in which:
        agg, bad = part_b(log)
        res["small"] = dict(agg=agg, counterexamples=bad)
    if which == "AB":
        (OUT / "cfpg_check.json").write_text(json.dumps(res, indent=1, default=str))
        (OUT / "cfpg_check.txt").write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
