"""R6 hybrid-regions: which of Open's construction work is exclusive to a run class, and what a class-restricted
'direct' literal decoder removes.  ANALYSIS ONLY (psi, LF used to check; decoders never see them).

(1) Exclusive attribution.  Every elimination step composes into one node; every node's content ends in final
nodes that the seal cuts into bands; a band's D-rows have run classes (I, N1, N2; T rows are never retained except
p, classed N1).  Mask bits: literal band rows of class c -> bit c, non-literal -> bit 3+c.  A backward pass over
the step log gives each step and each initial node the set of band-row classes it feeds.  Work whose mask lies in
S is the most that routing S's rows away from Open could remove from Open's construction (others still need it).
(2) Class-restricted direct decoder D2(S): delete the literal rows of classes in S from Open's arena (domain-gap
row and image-gap I-slot of each), eliminate + seal the rest, emit deleted rows by the overlay law; check the full
function view against Open (exact), count steps / bands / nodes, and the discovery merge inputs it needs
(maximal R_S row blocks and the J intervals that meet them).
usage: excl.py IDS... > excl8.jsonl   (<= 8 blocks)"""
from __future__ import annotations

import itertools
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R6/hybrid-regions")
import blocks as B  # noqa: E402
from compress import arena, build, eliminate, seal  # noqa: E402

LIMIT = 16
AID = np.zeros(256, bool)
for ch in b"0123456789abcdefABCDEF$-":
    AID[ch] = True
I_, N1_, N2_, T_ = range(4)
SUBS = [s for k in range(1, 4) for s in itertools.combinations((I_, N1_, N2_), k)]
NAME = {I_: "I", N1_: "N1", N2_: "N2"}


def classes(b):
    st, ln, by = b.runs()
    C = b.C()
    thin = ln <= LIMIT
    fb0 = np.searchsorted(C, st, side="right") - 1
    fb1 = np.searchsorted(C, st + ln - 1, side="right") - 1
    ident = thin & AID[by] & AID[fb0] & AID[fb1]
    cls_run = np.where(~thin, T_, np.where(ident, I_, np.where(ln == 1, N1_, N2_)))
    cls_row = np.repeat(cls_run, ln)
    runid = np.repeat(np.arange(len(st)), ln)
    if not thin[runid[b.p]]:
        cls_row[b.p] = N1_
    return cls_row


def eliminate_log(width, word, top, bot, total):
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

    log = []
    left = total
    while left:
        xx, yy = prv[0][0], prv[1][0]
        aw, bw = width[xx], width[yy]
        w = min(aw, bw)
        left -= w
        if xx == yy:
            pop_tail(xx, 0); pop_tail(xx, 1)
            log.append((2, xx, yy)); continue
        nw = word[xx] + word[yy]
        if aw <= bw:
            pop_tail(xx, 0); insert(yy, xx, 0); word[xx] = nw
            if aw == bw:
                cut(yy, 0); pop_tail(yy, 1); log.append((3, xx, yy))
            else:
                width[yy] = bw - w; log.append((0, xx, yy))
        else:
            pop_tail(yy, 1); insert(xx, yy, 1); word[yy] = nw
            width[xx] = aw - w; log.append((1, xx, yy))
    final_top = []
    u = nxt[0][0]
    while u:
        final_top.append(u); u = nxt[0][u]
    bot_start = {}
    acc = 0
    u = nxt[1][0]
    while u:
        bot_start[u] = acc; acc += width[u]; u = nxt[1][u]
    return log, final_top, bot_start, acc


def run(i):
    t0 = time.time()
    b = B.load(i)
    n, p, L, R, m, thin, thin_base, strips = build(b)
    cls_row = classes(b)
    rows_d = np.flatnonzero(R)
    cD = cls_row[rows_d]
    psi = b.psi(); lf = b.lf()
    J = R[psi]
    D_lit = J[rows_d]
    # ---------------- (1) exclusive attribution on Open's own arena ----------------
    width, word, top, bot = arena(n, m, strips, thin_base)
    kind0 = ["strip"] * (len(strips) + 1)
    nstr = len(strips)
    init_kind = np.array([0] + [1] * nstr + [2] * (len(width) - 1 - nstr))   # 1 strip, 2 gap
    log, final_top, bot_start, acc = eliminate_log(width, word, top, bot, n)
    assert acc == m
    bands = seal(final_top, width, bot_start, thin)
    N = len(width)
    M = np.zeros(N, np.int64)
    bit = np.where(D_lit, 1 << cD, 1 << (3 + cD))
    pre = np.zeros((6, m + 1), np.int64)
    for k in range(6):
        pre[k, 1:] = np.cumsum(bit == (1 << k))
    band_mask = []
    for (k0, wdt, dst, nd, a) in bands:
        mk = 0
        for k in range(6):
            if pre[k, dst + wdt] - pre[k, dst] > 0:
                mk |= 1 << k
        M[nd] |= mk
        band_mask.append(mk)
    step_mask = []
    for kind, xx, yy in reversed(log):
        if kind == 2:
            step_mask.append(int(M[xx])); continue
        if kind == 3:
            c = xx; M[yy] = M[xx]
        elif kind == 0:
            c = xx; M[yy] = M[yy] | M[xx]
        else:
            c = yy; M[xx] = M[xx] | M[yy]
        step_mask.append(int(M[c]))
    step_mask = np.array(step_mask, np.int64)
    band_mask = np.array(band_mask, np.int64)
    init_mask = M[1:]
    ik = init_kind[1:]

    def sub(mask_arr, S, lit_only=False):
        allowed = 0
        for c in S:
            allowed |= 1 << c
            if not lit_only:
                allowed |= 1 << (3 + c)
        return int(np.sum((mask_arr & ~allowed) == 0))

    out = dict(block=i, m=m, steps=len(log), bands=len(bands), init_nodes=N - 1, strips=nstr)
    out["excl_steps"] = {"".join(NAME[c] for c in S): sub(step_mask, S) for S in SUBS}
    out["excl_steps_lit"] = {"".join(NAME[c] for c in S): sub(step_mask, S, True) for S in SUBS}
    out["excl_bands"] = {"".join(NAME[c] for c in S): sub(band_mask, S) for S in SUBS}
    out["excl_bands_lit"] = {"".join(NAME[c] for c in S): sub(band_mask, S, True) for S in SUBS}
    out["excl_strips"] = {"".join(NAME[c] for c in S): sub(init_mask[ik == 1], S) for S in SUBS}
    out["excl_gaps"] = {"".join(NAME[c] for c in S): sub(init_mask[ik == 2], S) for S in SUBS}
    out["excl_gaps_lit"] = {"".join(NAME[c] for c in S): sub(init_mask[ik == 2], S, True) for S in SUBS}
    out["gaps"] = int(np.sum(ik == 2))
    # reference Open function view
    ref_I = np.empty(m, np.int64); ref_w = [None] * m
    for (k0, wdt, dst, nd, a) in bands:
        ref_I[dst:dst + wdt] = np.arange(k0, k0 + wdt)
        wd = word[nd] + bytes([a])
        for q in range(dst, dst + wdt):
            ref_w[q] = wd
    # ---------------- (2) class-restricted direct decoder ----------------
    rows_i = rows_d[np.argsort(L[rows_d], kind="stable")]
    Ifull = np.full(n, -1, np.int64); Ifull[rows_i] = np.arange(m)
    C = b.C()
    Fb = np.searchsorted(C, rows_d, side="right") - 1
    lf_i = lf[rows_i]
    slot_lit = R[lf_i]
    rowadj = np.r_[False, rows_d[1:] == rows_d[:-1] + 1]
    jr = np.flatnonzero(J)
    jstart = jr[np.r_[True, np.diff(jr) != 1]]
    jend = jr[np.r_[np.diff(jr) != 1, True]] + 1
    res = {}
    for S in SUBS:
        inS = np.zeros(4, bool); inS[list(S)] = True
        Zs = np.zeros(n, bool)
        Zs[rows_d[D_lit & inS[cD]]] = True
        nz = int(Zs.sum())
        keep_dom = ~Zs
        keep_slot = ~(slot_lit & Zs[np.where(slot_lit, lf_i, 0)])
        assert int((~keep_slot).sum()) == nz
        w2, wd2, t2, b2 = arena(n, m, strips, thin_base, keep_dom, keep_slot)
        cnt, fin, bs, acc2 = eliminate(w2, wd2, t2, b2, n - nz)
        assert acc2 == m - nz
        thin2 = np.bincount(L[rows_i][keep_slot], minlength=256)
        bands2 = seal(fin, w2, bs, thin2)
        full_slot = np.flatnonzero(keep_slot)
        keepD = ~(D_lit & inS[cD])
        full_D = np.flatnonzero(keepD)
        got_I = np.full(m, -1, np.int64); got_w = [None] * m
        split = 0
        for (k0, wdt, dst, nd, a) in bands2:
            Is = full_slot[k0:k0 + wdt]; Ds = full_D[dst:dst + wdt]
            split += int(np.sum((np.diff(Is) != 1) | (np.diff(Ds) != 1)))
            got_I[Ds] = Is
            wd = wd2[nd] + bytes([a])
            for q in Ds.tolist():
                got_w[q] = wd
        dl = np.flatnonzero(~keepD)
        got_I[dl] = Ifull[psi[rows_d[dl]]]
        for q, fb in zip(dl.tolist(), Fb[dl].tolist()):
            got_w[q] = bytes([fb])
        exact = bool(np.array_equal(got_I, ref_I)) and all(x == y for x, y in zip(got_w, ref_w))
        # direct pieces: maximal D-runs of deleted rows, row-adjacent, same F bucket
        dlm = ~keepD
        same = dlm[1:] & dlm[:-1] & rowadj[1:] & (Fb[1:] == Fb[:-1])
        pieces = int(dlm.sum() - same.sum())
        # discovery inputs: maximal row blocks of R rows of classes S, and J intervals meeting them
        rs = rows_d[inS[cD]]
        if len(rs):
            bstart = rs[np.r_[True, np.diff(rs) != 1]]
            bend = rs[np.r_[np.diff(rs) != 1, True]] + 1
            # J intervals meeting some block: interval [js, je) meets block [bs, be) iff js < be and bs < je
            k = np.searchsorted(bstart, jend, side="left")       # first block with start >= je -> blocks before k start < je
            prev_end = np.where(k > 0, bend[np.maximum(k - 1, 0)], -1)
            meet = (k > 0) & (prev_end > jstart)
            nblocks, njmeet = len(bstart), int(meet.sum())
        else:
            nblocks = njmeet = 0
        nm = "".join(NAME[c] for c in S)
        res[nm] = dict(deleted_rows=nz, exact=exact, steps=cnt["steps"], steps_removed=len(log) - cnt["steps"],
                       bands=len(bands2), bands_removed=len(bands) - len(bands2), back_splits=split,
                       nodes=len(w2) - 1, nodes_removed=(N - 1) - (len(w2) - 1), direct_pieces=pieces,
                       Rs_blocks=nblocks, J_meeting=njmeet, J_total=len(jstart))
    out["direct"] = res
    out["secs"] = round(time.time() - t0, 1)
    return out


if __name__ == "__main__":
    ids = [int(a) for a in sys.argv[1:]]
    assert 1 <= len(ids) <= 8
    for i in ids:
        print(json.dumps(run(i)), flush=True)
