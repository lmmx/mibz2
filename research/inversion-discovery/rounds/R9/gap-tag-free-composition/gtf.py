#!/usr/bin/env python3
"""R9 gap-tag-free-composition: event taxonomy of Open's elimination and an exact implicit-hole (IH) variant.

ANALYSIS ONLY (build-free). Per block (Open's retained set, LIMIT 16, p split out of its thick run):

 A. Open replay (mirror of R4 clb.py open_replay = map/open-structure verify.py) with every step classified by its
    junction (last atom of top-last x, first atom of bottom-last y):
      SS   strip-strip         (both atoms strips; = Open's nontrivial puts)
      ST   start  (S, I-gap)   y is a bare I-gap node: rows of x's domain at the right end are J rows
      EN   end    (R-blk, S)   x is a bare R-block (D-gap) node: rows of y's image at the right end are R rows
      LIT  literal(R-blk,I-gap) both bare: J-and-R rows (a literal band)
    plus case (eq/bw/tw), new vs duplicate junction, and for ST/EN whether the strip-word node is consumed whole
    ("pop", no boundary created) or cut ("split", one boundary created).
 B. IH: the same right-end induction with the hole atoms (I-gaps, R-blocks) NOT represented as nodes. Only
    strip-word pieces are listed (top = active domains, bottom = active images). Each iteration first folds the
    hole/hole region at the right end, M := max(end(top-last), end(bottom-last)), emitting the literal record
    [M', M) (a tag: no composition, no list change), then performs one event (SS composition, ST pop/split, EN
    pop/split). Independent implementation; checked against A (event counts) and against the oracle band cells.
 C. Oracle band cells (lf/psi used as ANALYSIS oracle only): maximal runs of consecutive J positions with the same
    strip word and the same translation; = Open's final nodes; bucket cuts give block-costs bands.
 D. Static tag structure: distinct (I,S), (S,R), (I,R) cells (dss.py method), source strips (domain all J),
    sink strips (image all R), and how many ST/EN pops are on unmodified initial strips.
Usage: gtf.py ID ...   (one JSON line per block)
"""
import csv
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"
LIMIT = 16
HB = 1000003
MASK = (1 << 64) - 1


def cost_row(i):
    for r in csv.DictReader(open(COSTS), delimiter="\t"):
        if int(r["block"]) == i:
            return r
    raise KeyError(i)


def pieces_of(n, p, st, ln, by):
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
    return pieces


def strips_of(pieces):
    thin = np.zeros(256, np.int64)
    for s, c, w, k in pieces:
        if k:
            thin[c] += w
    m = int(thin.sum())
    thin_base = np.concatenate(([0], np.cumsum(thin)))[:256]
    strips = []
    seen = [0] * 256
    for s, c, w, k in pieces:
        if k:
            seen[c] += w
        else:
            strips.append((s, c, w, seen[c]))
    return m, thin_base, strips


# ------------------------------------------------------------------------------------------------ A. Open replay
def open_replay(n, strips, m, thin_base):
    ns = len(strips)
    width = [0] + [s[2] for s in strips]
    kind = [0] + [1] * ns   # 1 strip, 2 D-gap (R-block), 3 I-gap
    top_dom, bot_dom = [], []
    x = 0
    for si, (s, c, w, tb) in enumerate(strips):
        if x < s:
            width.append(s - x); kind.append(2); g = len(width) - 1
            top_dom.append(g); bot_dom.append(g)
        top_dom.append(si + 1)
        x = s + w
    if x < n:
        width.append(n - x); kind.append(2); g = len(width) - 1
        top_dom.append(g); bot_dom.append(g)
    img = sorted(range(ns), key=lambda j: (strips[j][1], j))
    top_img, bot_img = [], []
    x = 0
    for j in img:
        s, c, w, tb = strips[j]
        rank = int(thin_base[c]) + tb
        if x < rank:
            width.append(rank - x); kind.append(3); g = len(width) - 1
            top_img.append(g); bot_img.append(g)
        bot_img.append(j + 1)
        x = rank
    if x < m:
        width.append(m - x); kind.append(3); g = len(width) - 1
        top_img.append(g); bot_img.append(g)
    top = top_img + top_dom
    bot = bot_dom + bot_img
    N = len(width)
    init_w = list(width)
    first = list(range(N))
    last = list(range(N))
    blen = [0] + [1] * ns + [0] * (N - 1 - ns)   # word bytes: one per strip atom, none for gap atoms
    virgin = [True] * N           # node still an unmodified initial atom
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

    C = {k: 0 for k in ("steps", "self_close",
                        "SS", "SS_new", "SS_eq", "SS_bw", "SS_tw",
                        "ST", "ST_new", "ST_pop", "ST_split", "ST_pop_virgin", "ST_split_virgin",
                        "EN", "EN_new", "EN_pop", "EN_split", "EN_pop_virgin", "EN_split_virgin",
                        "LIT", "LIT_new", "bot_wins", "top_wins", "equal", "puts", "put_bytes")}
    junc_seen = set()
    left = n
    while left:
        xx, yy = prv[0][0], prv[1][0]
        aw, bw = width[xx], width[yy]
        w = min(aw, bw)
        C["steps"] += 1
        left -= w
        if xx == yy:
            C["self_close"] += 1
            pop_tail(xx, 0); pop_tail(xx, 1)
            continue
        jn = (last[xx], first[yy])
        k1, k2 = kind[jn[0]], kind[jn[1]]
        new = jn not in junc_seen
        if new:
            junc_seen.add(jn)
        if k1 == 1 and k2 == 1:
            cl = "SS"
            C["SS_eq" if aw == bw else ("SS_bw" if aw < bw else "SS_tw")] += 1
        elif k1 == 1 and k2 == 3:
            cl = "ST"   # bare I-gap yy; strip-word node xx: pop if xx consumed whole (aw <= bw)
            sub = "pop" if aw <= bw else "split"
            C["ST_" + sub] += 1
            if virgin[xx] and width[xx] == init_w[xx]:
                C["ST_" + sub + "_virgin"] += 1
        elif k1 == 2 and k2 == 1:
            cl = "EN"   # bare R-block xx; strip-word node yy: pop if yy consumed whole (bw <= aw)
            sub = "pop" if bw <= aw else "split"
            C["EN_" + sub] += 1
            if virgin[yy] and width[yy] == init_w[yy]:
                C["EN_" + sub + "_virgin"] += 1
        elif k1 == 2 and k2 == 3:
            cl = "LIT"
        else:
            raise AssertionError(("junction kinds", k1, k2))
        C[cl] += 1
        if new:
            C[cl + "_new"] += 1
        nf, nl = first[xx], last[yy]
        if blen[xx] and blen[yy]:
            C["puts"] += 1; C["put_bytes"] += blen[xx] + blen[yy]
        nb = blen[xx] + blen[yy]
        if aw <= bw:
            blen[xx] = nb     # x takes the composed word (botWins / equal)
        else:
            blen[yy] = nb     # y takes the composed word (topWins)
        virgin[xx] = virgin[yy] = False
        if aw <= bw:
            pop_tail(xx, 0); insert(yy, xx, 0); first[xx], last[xx] = nf, nl
            if aw == bw:
                C["equal"] += 1
                cut(yy, 0); pop_tail(yy, 1)
            else:
                C["bot_wins"] += 1
                width[yy] = bw - w
        else:
            C["top_wins"] += 1
            pop_tail(yy, 1); insert(xx, yy, 1); first[yy], last[yy] = nf, nl
            width[xx] = aw - w
    final_nodes = 0
    u = nxt[0][0]
    while u:
        final_nodes += 1; u = nxt[0][u]
    C["final_nodes"] = final_nodes
    C["init_nodes"] = N - 1
    C["junctions_distinct"] = len(junc_seen)
    return C


# ------------------------------------------------------------------------------------------------ B. implicit holes
def implicit_hole(n, strips, lf_of_start, hid):
    """Right-end induction with only strip-word pieces listed. Returns counts and the final band records
    (lo, w, t, hash, len) with domain [lo, lo+w) = J positions, exit rows [lo+t, lo+t+w) = R rows."""
    ns = len(strips)
    # node arrays (index 0 = sentinel)
    lo = [0] * (ns + 1); wd = [0] * (ns + 1); tr = [0] * (ns + 1)
    hsh = [0] * (ns + 1); hl = [0] * (ns + 1); pw = [1] * (ns + 1)
    fs = [0] * (ns + 1); ls = [0] * (ns + 1)        # first / last strip of the word (chain order)
    started = [False] * (ns + 1); termd = [False] * (ns + 1); origin = [True] * (ns + 1)
    for j, (s, c, w, tb) in enumerate(strips):
        u = j + 1
        lo[u] = s; wd[u] = w; tr[u] = lf_of_start[j] - s
        hsh[u] = int(hid[j]); hl[u] = 1; pw[u] = HB; fs[u] = u; ls[u] = u
    N0 = ns + 1
    prv = [[0] * N0, [0] * N0]
    nxt = [[0] * N0, [0] * N0]
    top = list(range(1, ns + 1))                                   # strips are in row order already
    bot = sorted(range(1, ns + 1), key=lambda u: lo[u] + tr[u])    # images in F order
    for side, lst in ((0, top), (1, bot)):
        prev = 0
        for u in lst:
            nxt[side][prev] = u; prv[side][u] = prev; prev = u
        nxt[side][prev] = 0; prv[side][0] = prev

    def new_node():
        for arr in (prv[0], prv[1], nxt[0], nxt[1]):
            arr.append(0)
        for arr, v in ((lo, 0), (wd, 0), (tr, 0), (hsh, 0), (hl, 0), (pw, 1), (fs, 0), (ls, 0),
                       (started, False), (termd, False), (origin, False)):
            arr.append(v)
        return len(lo) - 1

    def pop_tail(u, side):
        q = prv[side][u]; nxt[side][q] = 0; prv[side][0] = q

    def insert(at, u, side):
        nx = nxt[side][at]
        prv[side][u] = at; nxt[side][u] = nx; nxt[side][at] = u; prv[side][nx] = u

    def cut(u, side):
        a, z = prv[side][u], nxt[side][u]
        nxt[side][a] = z; prv[side][z] = a

    finals = []
    lits = []
    C = {k: 0 for k in ("iters", "lit_fold", "SS", "SS_new", "ST_pop", "ST_split", "EN_pop", "EN_split",
                        "ST_pop_origin", "EN_pop_origin", "new_nodes", "max_listlen")}
    juncs = set()
    words = set()

    def finish(u):
        finals.append((lo[u], wd[u], tr[u], hsh[u], hl[u]))

    M = n
    while True:
        x, y = prv[0][0], prv[1][0]
        ex = lo[x] + wd[x] if x else 0
        fy = lo[y] + tr[y] + wd[y] if y else 0
        M2 = ex if ex > fy else fy
        if M2 < M:                      # hole/hole region at the right end: J rows that are R rows
            lits.append((M2, M - M2))
            C["lit_fold"] += 1
            M = M2
        if M == 0:
            break
        C["iters"] += 1
        if ex == M and fy == M:
            assert x != y, "self-close (thick cycle) not expected on primitive blocks"
            aw = M - lo[x]
            bw = M - (lo[y] + tr[y])
            jn = (ls[y], fs[x])
            C["SS"] += 1
            if jn not in juncs:
                juncs.add(jn); C["SS_new"] += 1
            # word(y then x)
            nh = (hsh[y] * pw[x] + hsh[x]) & MASK
            npw = (pw[y] * pw[x]) & MASK
            words.add((nh, hl[y] + hl[x]))
            if aw <= bw:                # x's whole remaining domain lies in y's image: x becomes y.x
                pop_tail(x, 0)
                lo[x] -= tr[y]; tr[x] += tr[y]
                hsh[x] = nh; pw[x] = npw; hl[x] += hl[y]; fs[x] = fs[y]
                origin[x] = False
                if started[y]:
                    started[x] = True
                    if termd[x]:
                        finish(x)
                else:
                    insert(y, x, 0)
                if aw == bw:
                    if not started[y]:
                        cut(y, 0)
                    pop_tail(y, 1)
                else:
                    wd[y] -= aw; origin[y] = False
                M -= aw
            else:                       # y's whole remaining image lies in x's domain: y becomes y.x
                pop_tail(y, 1)
                tr[y] += tr[x]
                hsh[y] = nh; pw[y] = npw; hl[y] += hl[x]; ls[y] = ls[x]
                origin[y] = False
                if termd[x]:
                    termd[y] = True
                    if started[y]:
                        finish(y)
                else:
                    insert(x, y, 1)
                wd[x] -= bw; origin[x] = False
                M -= bw
        elif ex == M:                   # START: bottom hole [fy, M) is a J run; x's domain ends at M
            if lo[x] >= fy:             # x's whole domain is J: x is started (pop from top)
                C["ST_pop"] += 1
                if origin[x]:
                    C["ST_pop_origin"] += 1
                pop_tail(x, 0)
                started[x] = True
                if termd[x]:
                    finish(x)
                M = lo[x]
            else:                       # split: J part [fy, M) becomes a started piece z
                C["ST_split"] += 1
                z = new_node(); C["new_nodes"] += 1
                lo[z] = fy; wd[z] = M - fy; tr[z] = tr[x]
                hsh[z] = hsh[x]; pw[z] = pw[x]; hl[z] = hl[x]; fs[z] = fs[x]; ls[z] = ls[x]
                started[z] = True; termd[z] = termd[x]
                if termd[x]:
                    finish(z)
                else:
                    insert(x, z, 1)     # z's image is the right part of x's image
                wd[x] = fy - lo[x]; origin[x] = False
                M = fy
        else:                           # END: top hole [ex, M) is an R-block; y's image ends at M
            yl = lo[y] + tr[y]
            if yl >= ex:                # y's whole image is R: y is terminated (pop from bottom)
                C["EN_pop"] += 1
                if origin[y]:
                    C["EN_pop_origin"] += 1
                pop_tail(y, 1)
                termd[y] = True
                if started[y]:
                    finish(y)
                M = yl
            else:                       # split: the R part of y's image becomes a terminated piece z
                C["EN_split"] += 1
                z = new_node(); C["new_nodes"] += 1
                lo[z] = ex - tr[y]; wd[z] = M - ex; tr[z] = tr[y]
                hsh[z] = hsh[y]; pw[z] = pw[y]; hl[z] = hl[y]; fs[z] = fs[y]; ls[z] = ls[y]
                termd[z] = True; started[z] = started[y]
                if started[y]:
                    finish(z)
                else:
                    insert(y, z, 0)     # z's domain is the right part of y's domain
                wd[y] = ex - yl; origin[y] = False
                M = ex
    C["SS_distinct_words"] = len(words)
    C["finals_nonlit"] = len(finals)
    C["lit_records"] = len(lits)
    return C, finals, lits


# ------------------------------------------------------------------------------------------------ C. oracle cells
def oracle_cells(b, R):
    """Maximal runs of consecutive J positions with equal (strip word, translation). lf/psi as oracle only."""
    n = b.n
    psi = b.psi(); lf = b.lf()
    st, ln, by = b.runs()
    r = len(st)
    runidx = np.repeat(np.arange(r, dtype=np.int64), ln)
    thick = ~R
    # strip id per thick row (thick runs split at p exactly as Open: p is retained, so split automatically)
    cb = np.zeros(n, bool); cb[0] = True
    cb[1:] = (R[1:] != R[:-1]) | (thick[1:] & thick[:-1] & (runidx[1:] != runidx[:-1]))
    comp = np.cumsum(cb) - 1
    inJ = R[psi]
    J = np.flatnonzero(inJ).astype(np.int64)
    cur = J.copy()
    h = np.zeros(len(J), np.uint64)
    L_ = np.zeros(len(J), np.int64)
    act = thick[cur]
    Bm = np.uint64(HB)
    while act.any():
        idx = np.flatnonzero(act)
        h[idx] = h[idx] * Bm + (comp[cur[idx]].astype(np.uint64) + np.uint64(1))
        L_[idx] += 1
        cur[idx] = lf[cur[idx]]
        act[idx] = thick[cur[idx]]
    t = cur - J
    same = np.zeros(len(J), bool)
    same[1:] = (J[1:] == J[:-1] + 1) & (h[1:] == h[:-1]) & (L_[1:] == L_[:-1]) & (t[1:] == t[:-1])
    starts = np.flatnonzero(~same)
    ends = np.append(starts[1:], len(J))
    cells = list(zip(J[starts].tolist(), (ends - starts).tolist(), t[starts].tolist(), L_[starts].tolist(),
                     [int(v) for v in h[starts].tolist()]))
    # bucket cuts (I order = position order on J; F bucket starts = C[a])
    Cb = b.C()
    bnd = np.unique(Cb[Cb > 0])
    cs = J[starts]; ce = J[ends - 1] + 1
    cuts = int(np.sum(np.searchsorted(bnd, ce, side="left") - np.searchsorted(bnd, cs, side="right")))
    return cells, cuts, int(L_.sum()), comp, inJ


def analyse(i):
    T0 = time.time()
    b = B.load(i)
    n, p = b.n, b.p
    st, ln, by = b.runs()
    pieces = pieces_of(n, p, st, ln, by)
    m, thin_base, strips = strips_of(pieces)
    R = b.open_retained()
    assert int(R.sum()) == m
    lf = b.lf()
    lf_start = [int(lf[s]) for (s, c, w, tb) in strips]
    out = dict(id=i, n=n, m=m, r=len(st), strips=len(strips))
    A = open_replay(n, strips, m, thin_base)
    out.update({"open_" + k: v for k, v in A.items()})
    cr = cost_row(i)
    out["costs_diff"] = {k: (A[k], int(cr[k])) for k in ("steps", "bot_wins", "top_wins", "equal", "final_nodes",
                                                         "init_nodes") if A[k] != int(cr[k])}
    out["puts_costs"] = int(cr["puts"])
    out["put_bytes_costs"] = int(cr["put_bytes"])
    out["bands_costs"] = int(cr["bands"])
    cells, cuts, p8, comp, inJ = oracle_cells(b, R)
    hid = [int(comp[s]) + 1 for (s, c, w, tb) in strips]      # same atom ids as the oracle's hash
    Bc, finals, lits = implicit_hole(n, strips, lf_start, hid)
    out.update({"ih_" + k: v for k, v in Bc.items()})
    # C. oracle check: IH final pieces + literal records == oracle cells, exactly (domain, width, translation,
    # word length, word hash)
    ih_cells = sorted([(lo_, w_, t_, l_, h_) for (lo_, w_, t_, h_, l_) in finals] +
                      [(a, w_, 0, 0, 0) for (a, w_) in lits])
    out["oracle_cells"] = len(cells)
    out["oracle_bands"] = len(cells) + cuts
    out["ih_cells_equal_oracle"] = ih_cells == sorted(cells)
    out["p8_strip_visits"] = p8
    # D. static tag structure (dss.py method)
    psi = b.psi()
    runidx = np.repeat(np.arange(len(st), dtype=np.int64), ln)
    cb = np.zeros(n, bool); cb[0] = True
    cb[1:] = (R[1:] != R[:-1]) | (~R[1:] & ~R[:-1] & (runidx[1:] != runidx[:-1]))
    cmp_ = np.cumsum(cb) - 1; ncomp = int(cmp_[-1]) + 1
    cs_ = np.flatnonzero(cb); cR = R[cs_]
    jh = inJ.copy(); jh[1:] &= ~inJ[:-1]
    gid = np.cumsum(jh) - 1
    top = cmp_
    bot = np.where(inJ, ncomp + gid, cmp_[psi])
    newp = np.ones(n, bool); newp[1:] = (bot[1:] != bot[:-1]) | (top[1:] != top[:-1])
    topS = ~cR[top]; botS = ~inJ
    out["d2"] = int(newp.sum())
    out["dSS"] = int((newp & topS & botS).sum())
    out["d_IS"] = int((newp & ~botS & topS).sum())
    out["d_IR"] = int((newp & ~botS & ~topS).sum())
    out["d_SR"] = int((newp & botS & ~topS).sum())
    out["igaps"] = int(jh.sum())
    out["rblocks"] = int(cR.sum())
    # source strips: every row J; sink strips: every image row R
    srcs = sinks = 0
    for (s, c, w, tb), f0 in zip(strips, lf_start):
        if inJ[s:s + w].all():
            srcs += 1
        if R[f0:f0 + w].all():
            sinks += 1
    out["source_strips"] = srcs
    out["sink_strips"] = sinks
    out["secs"] = round(time.time() - T0, 1)
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(analyse(int(a))), flush=True)
