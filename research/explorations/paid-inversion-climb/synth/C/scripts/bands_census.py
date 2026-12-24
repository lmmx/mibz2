#!/usr/bin/env python3
"""bands_census.py (paid-inversion-climb, INV1 cell `bands`): build-free counts of the band construction
(Strips -> Bands) on the 16 shared captures.

For each block it computes, from the capture arrays only (no decoder build):
  * the shipped arena + right-end elimination + seal split (re-implemented from out_scratch_flat.rs:487-870,
    the same semantics as synth/INV1/scripts/elimsim.py, checked against block-costs.tsv for x1 blocks);
  * the minimal band partition from the tour (k = F-axis retained rank, d = L-axis thin rank, word);
  * the strip-image containment classes (inside one strip domain / thin-only / straddling);
  * the forward breakpoint orbits B*: every strip-domain boundary traced through psi while it stays strictly
    inside a strip image (each traced point once), and where the orbits end.

    python3 bands_census.py            # all 16 blocks, one line each, then totals
    python3 bands_census.py x1 1       # one block
Output columns are explained in synth/INV1/bands.md section 2.
"""
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

COSTS = INV.parents[2] / "research/cost-map/results/block-costs.tsv"


def costs():
    lines = COSTS.read_text().splitlines()
    hdr = lines[0].split("\t")
    return {int(r.split("\t")[0]): dict(zip(hdr, r.split("\t"))) for r in lines[1:]}


# ---------------------------------------------------------------- shipped arena + elimination + seal
def shipped(B):
    """Arena (node build), right-end elimination (BM8 semantics) and seal band split.
    Returns dict of counts and the band list [(k_end, dst, word)] in seal order."""
    st = [tuple(int(v) for v in r) for r in B.strips]
    ns, n = len(st), B.n
    prev = [[0], [0]]; nxt = [[0], [0]]; width = [0]; word = [()]

    def node(w, wd):
        prev[0].append(0); prev[1].append(0); nxt[0].append(0); nxt[1].append(0)
        width.append(w); word.append(wd)
        return len(width) - 1

    sw = getattr(B, "words", None)          # optional multi-byte strip words (folded chains)
    for i, (_f, _t, w, c) in enumerate(st):
        node(w, tuple(sw[i]) if sw is not None else (c,))
    order = [[0, 0], [0, 0]]; term = [[0, 0], [0, 0]]

    def app(lst, i, side):
        if lst[1] == 0:
            lst[0] = i
        else:
            nxt[side][lst[1]] = i
        prev[side][i] = lst[1]; lst[1] = i

    x = 0
    for i, (f, _t, w, _c) in enumerate(st):
        if x < f:
            g = node(f - x, ()); app(order[0], g, 0); app(term[1], g, 1)
        app(order[0], i + 1, 0); x = f + w
    if x < n:
        g = node(n - x, ()); app(order[0], g, 0); app(term[1], g, 1)
    img = sorted(range(ns), key=lambda i: st[i][1])   # image order = by `to` (== (byte, L order) shipped)
    x = 0
    for i in img:
        _f, t, w, _c = st[i]
        if x < t:
            g = node(t - x, ()); app(order[1], g, 1); app(term[0], g, 0)
        app(order[1], i + 1, 1); x = t + w
    if x < n:
        g = node(n - x, ()); app(order[1], g, 1); app(term[0], g, 0)
    for side in (0, 1):
        p = 0
        for (h, t) in (term[side], order[side]):
            if t == 0:
                continue
            nxt[side][p] = h; prev[side][h] = p; p = t
        nxt[side][p] = 0; prev[side][0] = p
    init_nodes = len(width) - 1
    # elimination
    left = n; steps = puts = put_bytes = cold = 0; kinds = dict(sc=0, bw=0, tw=0, eq=0)
    x, y = prev[0][0], prev[1][0]
    aw, bw = width[x], width[y]; wx, wy = word[x], word[y]
    while left:
        w = min(aw, bw); left -= w; steps += 1
        if x == y:
            px, py = prev[0][x], prev[1][x]
            nxt[0][px] = 0; nxt[1][py] = 0; kinds["sc"] += 1
            x, y = px, py; aw, bw = width[x], width[y]; wx, wy = word[x], word[y]
            continue
        if not wx:
            wd = wy
        elif not wy:
            wd = wx
        else:
            wd = wx + wy; puts += 1; put_bytes += len(wd)
            cold += len(wd) > 16
        if aw < bw:
            kinds["bw"] += 1
            px = prev[0][x]; nxt[0][px] = 0; ny = nxt[0][y]
            prev[0][x] = y; nxt[0][x] = ny; nxt[0][y] = x
            if ny:
                prev[0][ny] = x
            width[x] = aw; word[x] = wd; bw -= aw
            if ny == 0:
                wx = wd
            else:
                x = px; aw, wx = width[x], word[x]
        elif aw > bw:
            kinds["tw"] += 1
            py = prev[1][y]; nxt[1][py] = 0; nx = nxt[1][x]
            prev[1][y] = x; nxt[1][y] = nx; nxt[1][x] = y
            if nx:
                prev[1][nx] = y
            width[y] = bw; word[y] = wd; aw -= bw
            if nx == 0:
                wy = wd
            else:
                y = py; bw, wy = width[y], word[y]
        else:
            kinds["eq"] += 1
            px = prev[0][x]; nxt[0][px] = 0
            py0, ny0 = prev[0][y], nxt[0][y]
            prev[0][x] = py0; nxt[0][x] = ny0; nxt[0][py0] = x
            if ny0:
                prev[0][ny0] = x
            py1 = prev[1][y]; nxt[1][py1] = 0
            width[x] = aw; word[x] = wd
            if ny0 == 0:
                wx = wd
            else:
                x = px; aw, wx = width[x], word[x]
            y = py1; bw, wy = width[y], word[y]
    prev[0][0] = x; prev[1][0] = y
    if x:
        width[x] = aw
    if y:
        width[y] = bw
    # assign_bottom: bottom coordinate of every surviving node (walk side 1 from head)
    bot = {}
    acc = 0
    i = nxt[1][0]
    while i:
        bot[i] = acc; acc += width[i]; i = nxt[1][i]
    # seal: per byte a, pieces of the top list split at thin-bucket ends
    thin_cnt = getattr(B, "thin_cnt", None)
    if thin_cnt is None:
        thin_cnt = np.bincount(np.asarray(B.L)[np.asarray(B.thin)], minlength=256)
    bands = []
    i = nxt[0][0]; in_node = 0; k = 0
    for a in range(256):
        end = k + int(thin_cnt[a])
        while k < end:
            wdt = min(end - k, width[i] - in_node)
            bands.append((k + wdt, bot[i] + in_node, word[i] + (a,)))
            in_node += wdt; k += wdt
            if in_node == width[i]:
                i = nxt[0][i]; in_node = 0
    final = init_nodes - kinds["eq"] - kinds["sc"]
    return dict(ns=ns, init_nodes=init_nodes, steps=steps, puts=puts, put_bytes=put_bytes,
                cold_puts=cold, final=final, bands=bands, **kinds)


# ---------------------------------------------------------------- tour-side reference (per retained row)
def reference_rows(B):
    """Per F-axis rank k: (d, word) from the tour. k-order = order of LF(q) over thin rows q."""
    n = B.n
    psi = np.asarray(B.psi, dtype=np.int64)
    LF = np.empty(n, np.int64); LF[psi] = np.arange(n)
    thin = np.asarray(B.thin)
    drank = np.cumsum(thin) - 1
    S = np.asarray(B.S, dtype=np.int64); off = np.asarray(B.off, dtype=np.int64)
    wlen = np.asarray(B.wlen, dtype=np.int64); text = np.asarray(B.text)
    m = len(S)
    q = np.roll(S, -1)                       # successor thin row of S[i]
    y = LF[q]                                # J row of the transition into q
    korder = np.argsort(y, kind="stable")    # transitions in k order
    d = drank[S]
    # reference word = intermediate thick bytes + L[q] = text[off+1 : off+wlen+1] (cyclic)
    tt = np.concatenate([text, text])
    words = [tt[o + 1:o + w + 1].tobytes() for o, w in zip(off.tolist(), wlen.tolist())]
    return korder, d, words, wlen


def minimal_bands(korder, d, words):
    dk = d[korder]
    wk = [words[i] for i in korder.tolist()]
    nb = 1
    lit = short = long_ = 0
    starts = [0]
    for j in range(1, len(dk)):
        if dk[j] != dk[j - 1] + 1 or wk[j] != wk[j - 1]:
            nb += 1; starts.append(j)
    for s in starts:
        L = len(wk[s]) - 1
        if L == 0:
            lit += 1
        elif L < 16:
            short += 1
        else:
            long_ += 1
    return nb, lit, short, long_, starts


# ---------------------------------------------------------------- containment and breakpoint orbits
def structure(B):
    st = np.asarray(B.strips, dtype=np.int64)
    n = B.n
    frm, to, w = st[:, 0], st[:, 1], st[:, 2]
    # domain partition: strip id per row (-1 thin)
    dom = np.full(n + 1, -1, np.int64)
    for i, (f, ww) in enumerate(zip(frm.tolist(), w.tolist())):
        dom[f:f + ww] = i
    # image partition: strip id per row (-1 = J)
    img = np.full(n + 1, -1, np.int64)
    for i, (t, ww) in enumerate(zip(to.tolist(), w.tolist())):
        img[t:t + ww] = i
    # containment class of each strip image
    inside = thin_only = straddle = 0
    for i, (t, ww) in enumerate(zip(to.tolist(), w.tolist())):
        seg = dom[t:t + ww]
        if seg[0] >= 0 and (seg == seg[0]).all():
            inside += 1
        elif (seg < 0).all():
            thin_only += 1
        else:
            straddle += 1
    # breakpoint orbits: point b = boundary between rows b-1 and b. Start: strip-domain boundaries.
    B0 = set(frm.tolist()) | set((frm + w).tolist())
    B0.discard(0); B0.discard(n)
    seen = set()
    steps = 0
    ends_J = ends_imgedge = 0
    for b0 in sorted(B0):
        b = b0
        while True:
            if b in seen:
                break
            seen.add(b)
            s = img[b]
            if s >= 0 and img[b - 1] == s:          # strictly inside image I_s
                b = b - to[s] + frm[s]
                steps += 1
                if b in B0:                          # joins another traced orbit
                    break
                continue
            if s < 0 and img[b - 1] < 0:
                ends_J += 1                          # between two J rows
            else:
                ends_imgedge += 1                    # on a strip-image edge
            break
    return dict(inside=inside, thin_only=thin_only, straddle=straddle, B0=len(B0), Bstar=len(seen),
                orbit_steps=steps, ends_J=ends_J, ends_edge=ends_imgedge)


def run(b, C):
    B = load(b)
    sh = shipped(B)
    korder, d, words, wlen = reference_rows(B)
    nb, lit, short, long_, _ = minimal_bands(korder, d, words)
    stc = structure(B)
    prod_bands = len(sh["bands"])
    # check shipped bands reproduce the reference rows exactly
    dk = d[korder]
    wk = [words[i] for i in korder.tolist()]
    k0 = 0; ok = True
    for (kend, dst, wd) in sh["bands"]:
        for j in range(k0, kend):
            if dk[j] != dst + (j - k0) or wk[j] != bytes(wd):
                ok = False; break
        if not ok:
            break
        k0 = kend
    row = dict(tag=f"{b[0]}-b{b[1]}", n=B.n, m=len(d), ns=sh["ns"], init=sh["init_nodes"], steps=sh["steps"],
               eq=sh["eq"], bw=sh["bw"], tw=sh["tw"], puts=sh["puts"], put_bytes=sh["put_bytes"],
               final=sh["final"], bands=prod_bands, minb=nb, lit=lit, short=short, long=long_, exact=ok, **stc)
    if b[0] == "x1":
        c = C[b[1]]
        row["prod_check"] = all(int(c[k]) == row[v] for k, v in (("steps", "steps"), ("puts", "puts"),
                                ("put_bytes", "put_bytes"), ("bands", "bands"), ("init_nodes", "init")))
    return row


def main():
    C = costs()
    bl = blocks()
    if len(sys.argv) == 3:
        bl = [(sys.argv[1], int(sys.argv[2]))]
    tot = {}
    for b in bl:
        r = run(b, C)
        print(" ".join(f"{k}={v}" for k, v in r.items()), flush=True)
        for k, v in r.items():
            if isinstance(v, (int, np.integer)) and not isinstance(v, bool):
                tot.setdefault(r["tag"][:2], {}).setdefault(k, 0)
                tot[r["tag"][:2]][k] += int(v)
    for t, d in tot.items():
        print("TOTAL", t, " ".join(f"{k}={v}" for k, v in d.items()))


if __name__ == "__main__":
    main()
