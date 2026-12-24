#!/usr/bin/env python3
"""bands_ppl.py (INV1 cell `bands`): pre-paired literal nodes (PPL).

Literal rows (thin rows outside every strip image, J n S) take no part in any strip passage. PPL builds
them as already-final arena nodes that sit only in the two terminal segments (top terminal = J rows in row
order = k axis, bottom terminal = S rows in row order = d axis) and removes them from the interior (the
domain-order and image-order segments). The remaining gap nodes are the maximal runs of non-literal thin
rows (thin and inside an image) and of non-literal J rows (thick and outside every image). The unchanged
right-end elimination then runs on the interior of width n - |lit|, the unchanged seal walks the top
terminal list (k order, literal nodes interleaved by the list itself) and assign_bottom walks the bottom
terminal list (full d coordinates, literal widths included). No coordinate map and no merge of two band
streams is needed.

Checks every row (k, d, word) against the tour reference on all 16 captures, and counts arena nodes,
elimination steps by kind, puts, bands (literal / non-literal), and the identification sweep.

    python3 bands_ppl.py            # all 16 blocks
    python3 bands_ppl.py x1 1       # one block
    python3 bands_ppl.py --compose  # also PPL after the exact-chain fold (seed-words FoldedStrips)
"""
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import bands_census as BC  # noqa: E402
import bands_fold as BF  # noqa: E402
COMPOSE = "--compose" in sys.argv
if COMPOSE:
    sys.argv.remove("--compose")
from load import blocks, load  # noqa: E402


def runs_of(mask):
    """maximal runs [a, b) of True in a boolean row mask, in row order."""
    if not mask.any():
        return np.zeros((0, 2), np.int64)
    d = np.diff(np.concatenate([[0], mask.astype(np.int8), [0]]))
    a = np.flatnonzero(d == 1)
    b = np.flatnonzero(d == -1)
    return np.stack([a, b], 1)


def ppl(B, prepaired=True):
    n = B.n
    st = np.asarray(B.strips, dtype=np.int64)
    ns = len(st)
    dom = np.zeros(n, bool)
    img = np.zeros(n, bool)
    for f, t, w in zip(st[:, 0].tolist(), st[:, 1].tolist(), st[:, 2].tolist()):
        dom[f:f + w] = True
        img[t:t + w] = True
    thin = ~dom
    J = ~img
    lit = thin & J if prepaired else np.zeros(n, bool)
    # classes of row runs (row order)
    dg = runs_of(thin & ~lit)          # interior + bottom terminal gap pieces (thin, non-literal)
    ig = runs_of(J & ~lit)             # interior + top terminal gap pieces (J, non-literal)
    lr = runs_of(lit)                  # literal nodes: top + bottom terminals only
    # nodes: 0 sentinel, 1..ns strips, then dgap pieces, igap pieces, literal nodes
    width = [0] + st[:, 2].tolist()
    sw = getattr(B, "words", None)          # optional multi-byte strip words (folded chains)
    word = [()] + ([tuple(w) for w in sw] if sw is not None else [(int(c),) for c in st[:, 3].tolist()])
    dg_id = list(range(len(width), len(width) + len(dg))); width += (dg[:, 1] - dg[:, 0]).tolist(); word += [()] * len(dg)
    ig_id = list(range(len(width), len(width) + len(ig))); width += (ig[:, 1] - ig[:, 0]).tolist(); word += [()] * len(ig)
    lr_id = list(range(len(width), len(width) + len(lr))); width += (lr[:, 1] - lr[:, 0]).tolist(); word += [()] * len(lr)
    N = len(width)
    prev = [[0] * N, [0] * N]; nxt = [[0] * N, [0] * N]
    # side 0 = term0 (J rows in row order: ig pieces + literal nodes) ++ order0 (strips + dg pieces by row)
    term0 = sorted([(int(a), i) for (a, _b), i in zip(ig.tolist(), ig_id)] +
                   [(int(a), i) for (a, _b), i in zip(lr.tolist(), lr_id)])
    order0 = sorted([(int(f), 1 + i) for i, f in enumerate(st[:, 0].tolist())] +
                    [(int(a), i) for (a, _b), i in zip(dg.tolist(), dg_id)])
    # side 1 = term1 (S rows in row order: dg pieces + literal nodes) ++ order1 (strips by to + ig pieces)
    term1 = sorted([(int(a), i) for (a, _b), i in zip(dg.tolist(), dg_id)] +
                   [(int(a), i) for (a, _b), i in zip(lr.tolist(), lr_id)])
    order1 = sorted([(int(t), 1 + i) for i, t in enumerate(st[:, 1].tolist())] +
                    [(int(a), i) for (a, _b), i in zip(ig.tolist(), ig_id)])
    for side, seq in ((0, [i for _p, i in term0] + [i for _p, i in order0]),
                      (1, [i for _p, i in term1] + [i for _p, i in order1])):
        p = 0
        for i in seq:
            nxt[side][p] = i; prev[side][i] = p; p = i
        nxt[side][p] = 0; prev[side][0] = p
    init_active = ns + len(dg) + len(ig)
    # elimination (same loop as bands_census.shipped)
    left = n - int(lit.sum())
    steps = puts = put_bytes = cold = 0
    kinds = dict(sc=0, bw=0, tw=0, eq=0)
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
    # assign_bottom over the bottom terminal list (full d)
    bot = {}
    acc = 0
    i = nxt[1][0]
    while i:
        bot[i] = acc; acc += width[i]; i = nxt[1][i]
    thin_cnt = np.bincount(np.asarray(B.L)[thin], minlength=256)
    bands = []
    i = nxt[0][0]; in_node = 0; k = 0
    final_nodes = 0
    j = nxt[0][0]
    while j:
        final_nodes += 1; j = nxt[0][j]
    for a in range(256):
        end = k + int(thin_cnt[a])
        while k < end:
            wdt = min(end - k, width[i] - in_node)
            bands.append((k + wdt, bot[i] + in_node, word[i] + (a,)))
            in_node += wdt; k += wdt
            if in_node == width[i]:
                i = nxt[0][i]; in_node = 0
    return dict(init_active=init_active, lit_nodes=len(lr), dg=len(dg), ig=len(ig), steps=steps, puts=puts,
                put_bytes=put_bytes, cold_puts=cold, final_nodes=final_nodes, bands=bands, **kinds)


def exact(B, bands):
    korder, d, words, _ = BC.reference_rows(B)
    dk = d[korder]
    wk = [words[i] for i in korder.tolist()]
    k0 = 0
    for (kend, dst, wd) in bands:
        bw = bytes(wd)
        for j in range(k0, kend):
            if dk[j] != dst + (j - k0) or wk[j] != bw:
                return False
        k0 = kend
    return k0 == len(dk)


def main():
    bl = blocks()
    if len(sys.argv) == 3:
        bl = [(sys.argv[1], int(sys.argv[2]))]
    tot = {}
    for b in bl:
        B = load(b)
        full = BC.shipped(B)
        p = ppl(B)
        if COMPOSE:
            vb, _lit, _keep, _inimg = BF.reduced(B, lps=False, cf=True)
            vb.S = B.S
            pc = ppl(vb)
            okc = exact(B, pc["bands"])
        else:
            pc, okc, vb = None, None, None
        ok = exact(B, p["bands"])
        lit_b = sum(1 for (_k, _d, wd) in p["bands"] if len(wd) == 1)
        full_lit_b = sum(1 for (_k, _d, wd) in full["bands"] if len(wd) == 1)
        st = np.asarray(B.strips)
        line = dict(tag=f"{b[0]}-b{b[1]}", exact=ok, ns=len(st), full_init=full["init_nodes"],
                    full_gaps=full["init_nodes"] - len(st), ppl_active=p["init_active"],
                    ppl_dg=p["dg"], ppl_ig=p["ig"], ppl_lit_nodes=p["lit_nodes"],
                    full_steps=full["steps"], ppl_steps=p["steps"], full_eq=full["eq"], ppl_eq=p["eq"],
                    full_bw=full["bw"], ppl_bw=p["bw"], full_tw=full["tw"], ppl_tw=p["tw"],
                    full_puts=full["puts"], ppl_puts=p["puts"], ppl_put_bytes=p["put_bytes"],
                    full_final=full["final"], ppl_final=p["final_nodes"],
                    full_bands=len(full["bands"]), ppl_bands=len(p["bands"]),
                    full_lit_bands=full_lit_b, ppl_lit_bands=lit_b)
        if COMPOSE:
            line.update(cf_exact=okc, cf_ns=len(vb.strips), cf_active=pc["init_active"],
                        cf_lit_nodes=pc["lit_nodes"], cf_steps=pc["steps"], cf_eq=pc["eq"],
                        cf_puts=pc["puts"], cf_put_bytes=pc["put_bytes"], cf_bands=len(pc["bands"]),
                        cf_chain_bytes=sum(len(w) for w in vb.words),
                        cf_chains=sum(1 for w in vb.words if len(w) > 1))
        print(" ".join(f"{k}={v}" for k, v in line.items()), flush=True)
        for k, v in line.items():
            if isinstance(v, (int, bool)):
                tot.setdefault(b[0], {}).setdefault(k, 0)
                tot[b[0]][k] += int(v)
    for t, dd in tot.items():
        print("TOTAL", t, " ".join(f"{k}={v}" for k, v in dd.items()))


if __name__ == "__main__":
    main()
