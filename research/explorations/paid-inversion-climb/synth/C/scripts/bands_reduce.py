#!/usr/bin/env python3
"""bands_reduce.py (INV1 cell `bands`): step classification of the shipped elimination by node type, and
the literal-row reduction test.

Literal rows are thin rows outside every strip image (J n S, J = rows not in any strip image). Their
transition is psi(x) thin, word = one byte. They lie outside every strip domain and every strip image,
so deleting them from the row space keeps every strip a translation D_s -> I_s (renumbered). The script
  1. classifies every shipped elimination step by the kinds of x and y (strip / dgap / igap);
  2. builds the reduced block (J n S deleted, strips renumbered) and runs the same arena + elimination;
  3. splits the reduced bands at the interleaved literal rows (k and d), adds the literal bands, and checks
     the result reproduces the reference per-row (d, word) exactly.

    python3 bands_reduce.py            # all 16 blocks
"""
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import bands_census as BC  # noqa: E402
from load import blocks, load  # noqa: E402


class V:  # a virtual block for BC.shipped
    pass


def arena_kinds(st, n):
    """node kinds in shipped id order: strips, dgaps (L order), igaps (F order)."""
    ns = len(st)
    kinds = ["sent"] + ["strip"] * ns
    x = 0
    for (f, _t, w, _c) in st:
        if x < f:
            kinds.append("dgap")
        x = f + w
    if x < n:
        kinds.append("dgap")
    img = sorted(range(ns), key=lambda i: (st[i][3], i))
    x = 0
    for i in img:
        _f, t, w, _c = st[i]
        if x < t:
            kinds.append("igap")
        x = t + w
    if x < n:
        kinds.append("igap")
    return kinds


def classify_steps(B):
    """re-run the shipped elimination recording (kind x, kind y, step kind)."""
    st = [tuple(int(v) for v in r) for r in B.strips]
    kinds = arena_kinds(st, B.n)
    tally = {}
    # instrumented copy of BC.shipped's loop (kept identical in semantics)
    rec = []

    def hook(kx, ky, k):
        tally[(kx, ky, k)] = tally.get((kx, ky, k), 0) + 1

    sh = shipped_instrumented(B, kinds, hook)
    return tally, sh


def shipped_instrumented(B, kinds, hook):
    st = [tuple(int(v) for v in r) for r in B.strips]
    ns, n = len(st), B.n
    prev = [[0], [0]]; nxt = [[0], [0]]; width = [0]; word = [()]

    def node(w, wd):
        prev[0].append(0); prev[1].append(0); nxt[0].append(0); nxt[1].append(0)
        width.append(w); word.append(wd)
        return len(width) - 1

    for (_f, _t, w, c) in st:
        node(w, (c,))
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
    img = sorted(range(ns), key=lambda i: (st[i][3], i))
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
    left = n; steps = 0
    x, y = prev[0][0], prev[1][0]
    aw, bw = width[x], width[y]; wx, wy = word[x], word[y]
    while left:
        w = min(aw, bw); left -= w; steps += 1
        if x == y:
            hook(kinds[x], kinds[y], "sc")
            px, py = prev[0][x], prev[1][x]
            nxt[0][px] = 0; nxt[1][py] = 0
            x, y = px, py; aw, bw = width[x], width[y]; wx, wy = word[x], word[y]
            continue
        if not wx:
            wd = wy
        elif not wy:
            wd = wx
        else:
            wd = wx + wy
        if aw < bw:
            hook(kinds[x], kinds[y], "bw")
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
            hook(kinds[x], kinds[y], "tw")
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
            hook(kinds[x], kinds[y], "eq")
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
    return steps


def reduced_block(B):
    """Delete literal rows J n S; return a virtual block with renumbered strips, plus maps."""
    n = B.n
    st = np.asarray(B.strips, dtype=np.int64)
    inimg = np.zeros(n, bool)
    for t, w in zip(st[:, 1].tolist(), st[:, 2].tolist()):
        inimg[t:t + w] = True
    thin = np.asarray(B.thin)
    lit = thin & ~inimg                       # literal rows (J n S)
    keep = ~lit
    newidx = np.cumsum(keep) - 1              # new row index of kept rows
    dele = np.cumsum(lit)                     # literal rows at or before r
    frm = st[:, 0] - (dele[st[:, 0]] - lit[st[:, 0]])
    to = st[:, 1] - (dele[st[:, 1]] - lit[st[:, 1]])
    vb = V()
    vb.n = int(keep.sum())
    vb.strips = np.stack([frm, to, st[:, 2], st[:, 3]], 1)
    vb.thin = thin[keep]
    vb.L = np.asarray(B.L)[keep]
    # k'-axis bucket counts: J \ S rows (thick rows outside every image) per F byte
    L = np.asarray(B.L)
    Fb = np.sort(L)                           # F column: F[row]
    jns = ~inimg & ~thin
    vb.thin_cnt = np.bincount(Fb[jns], minlength=256)
    vb.Fb = Fb
    return vb, lit, keep


def check_reduced(B, vb, lit, keep, red_bands):
    """Expand reduced bands + literal rows to per-k (d, word) and compare with the tour reference.
    Returns (exact, split_band_count, literal_atom_count, minimal_count)."""
    n = B.n
    korder, d, words, _ = BC.reference_rows(B)
    m = len(d)
    ref_d = d[korder]
    ref_w = [words[i] for i in korder.tolist()]
    st = np.asarray(B.strips, dtype=np.int64)
    inimg = np.zeros(n, bool)
    for t, w in zip(st[:, 1].tolist(), st[:, 2].tolist()):
        inimg[t:t + w] = True
    thin = np.asarray(B.thin)
    J = ~inimg
    jrank = np.cumsum(J) - 1
    drank = np.cumsum(thin) - 1
    Kmap = jrank[np.flatnonzero(J & ~thin)]   # k' -> k
    Dmap = drank[np.flatnonzero(thin & ~J)]   # d' -> d
    got_d = np.full(m, -1, np.int64)
    got_w = [None] * m
    k0 = 0
    split = 0
    for (kend, dst, wd) in red_bands:
        ks = Kmap[k0:kend]
        ds = Dmap[dst:dst + (kend - k0)]
        got_d[ks] = ds
        bw = bytes(wd)
        for kk in ks.tolist():
            got_w[kk] = bw
        # bands after splitting at full-k or full-d discontinuities
        brk = np.flatnonzero((np.diff(ks) != 1) | (np.diff(ds) != 1))
        split += 1 + len(brk)
        k0 = kend
    lr = np.flatnonzero(lit)
    Fb = vb.Fb
    got_d[jrank[lr]] = drank[lr]
    for r, kk in zip(lr.tolist(), jrank[lr].tolist()):
        got_w[kk] = bytes([int(Fb[r])])
    exact = bool((got_d == ref_d).all()) and all(a == b for a, b in zip(got_w, ref_w))
    # literal atoms: maximal runs of literal rows with consecutive k and d and one F byte
    kk = jrank[lr]; dd = drank[lr]; fb = Fb[lr]
    lit_atoms = 1 + int(((np.diff(kk) != 1) | (np.diff(dd) != 1) | (np.diff(fb) != 0)).sum()) if len(lr) else 0
    return exact, split, lit_atoms


def run(b):
    B = load(b)
    tally, _ = classify_steps(B)
    vb, lit, keep = reduced_block(B)
    sh_full = BC.shipped(B)
    # reduced elimination: bands of the non-literal part (k' over J\S rows, d' over S\J rows)
    # the virtual block's thin_cnt per byte must count only kept thin rows (S \ J)
    sh_red = BC.shipped(vb)
    lit_rows = int(lit.sum())
    sh_red["check"] = check_reduced(B, vb, lit, keep, sh_red["bands"])
    return B, tally, sh_full, sh_red, lit_rows, vb


def main():
    tot = {}
    for b in blocks():
        B, tally, shf, shr, lit_rows, vb = run(b)
        g = {}
        for (kx, ky, k), c in tally.items():
            key = ("gap-gap" if kx != "strip" and ky != "strip" else
                   "strip-strip" if kx == "strip" and ky == "strip" else "strip-gap")
            g[key] = g.get(key, 0) + c
        line = dict(tag=f"{b[0]}-b{b[1]}", m=len(B.S), lit_rows=lit_rows, full_init=shf["init_nodes"],
                    full_steps=shf["steps"], red_n=vb.n, red_init=shr["init_nodes"], red_steps=shr["steps"],
                    red_eq=shr["eq"], red_puts=shr["puts"], red_put_bytes=shr["put_bytes"],
                    red_bands=len(shr["bands"]), exact=shr["check"][0], red_split=shr["check"][1],
                    lit_atoms=shr["check"][2], full_bands=len(shf["bands"]), full_eq=shf["eq"],
                    full_puts=shf["puts"], full_put_bytes=shf["put_bytes"], **g)
        print(" ".join(f"{k}={v}" for k, v in line.items()), flush=True)
        for k, v in line.items():
            if isinstance(v, int):
                tot.setdefault(b[0], {}).setdefault(k, 0)
                tot[b[0]][k] += v
    for t, d in tot.items():
        print("TOTAL", t, " ".join(f"{k}={v}" for k, v in d.items()))


if __name__ == "__main__":
    main()
