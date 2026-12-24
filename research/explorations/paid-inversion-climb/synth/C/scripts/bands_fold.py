#!/usr/bin/env python3
"""bands_fold.py (INV1 cell `bands`): row deletions as one operation. Both the literal pre-seal (LPS) and
the exact strip-chain fold (CF, seed-words W00 `FoldedStrips`) delete a row set from the interval exchange
while keeping every surviving strip a translation:

  * literal rows: thin rows outside every strip image (J n S); their transition is psi(x) thin, one byte;
  * chain rows: D_x where some strip y has image I_y == D_x exactly (to_y == from_x, w_y == w_x); y is
    composed with x (image I_x, word grows by x's byte) and x disappears.

The script builds the reduced virtual block for each variant (none / LPS / CF / CF+LPS), runs the same
arena + right-end elimination + seal (bands_census.shipped), maps the bands back to full (k, d), adds the
literal atoms, and checks exactness against the tour reference on all 16 captures.

    python3 bands_fold.py
"""
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import bands_census as BC  # noqa: E402
from load import blocks, load  # noqa: E402


class V:
    pass


def chains(st):
    """exact links y -> x (I_y == D_x). Returns (head list with chain, absorbed set)."""
    by_from = {int(f): i for i, (f, _t, _w, _c) in enumerate(st)}
    succ = {}
    for i, (_f, t, w, _c) in enumerate(st):
        j = by_from.get(int(t))
        if j is not None and int(st[j][2]) == int(w):
            succ[i] = j
    pred = {j: i for i, j in succ.items()}
    heads, absorbed = [], set()
    for i in range(len(st)):
        if i in pred:
            continue
        ch = [i]
        while ch[-1] in succ:
            ch.append(succ[ch[-1]])
        heads.append(ch)
        absorbed.update(ch[1:])
    # strips on closed exact cycles have a predecessor but no head reaches them: keep them raw
    return heads, absorbed, succ


def reduced(B, lps=True, cf=True):
    n = B.n
    st = np.asarray(B.strips, dtype=np.int64)
    thin = np.asarray(B.thin)
    L = np.asarray(B.L)
    Fb = np.sort(L)
    inimg = np.zeros(n, bool)
    for t, w in zip(st[:, 1].tolist(), st[:, 2].tolist()):
        inimg[t:t + w] = True
    lit = thin & ~inimg
    dele = lit.copy() if lps else np.zeros(n, bool)
    rows = []   # survivor strips: (from, to, w, byte, word)
    if cf:
        heads, absorbed, succ = chains(st.tolist())
        reached = set()
        for ch in heads:
            reached.update(ch)
            y, z = ch[0], ch[-1]
            # forward word: absorbed bytes in reverse chain order, then the head's byte
            word = tuple(int(st[s, 3]) for s in reversed(ch))
            rows.append((int(st[y, 0]), int(st[z, 1]), int(st[y, 2]), int(st[y, 3]), word))
            for x in ch[1:]:
                dele[st[x, 0]:st[x, 0] + st[x, 2]] = True
        for i in range(len(st)):     # cycles kept raw
            if i not in reached:
                rows.append((int(st[i, 0]), int(st[i, 1]), int(st[i, 2]), int(st[i, 3]), (int(st[i, 3]),)))
        rows.sort()
    else:
        rows = [(int(a), int(b), int(c), int(d), (int(d),)) for a, b, c, d in st.tolist()]
    keep = ~dele
    cum = np.concatenate([[0], np.cumsum(dele)])
    vb = V()
    vb.n = int(keep.sum())
    vb.strips = np.array([(f - cum[f], t - cum[t], w, c) for (f, t, w, c, _wd) in rows], dtype=np.int64)
    vb.words = [wd for (*_r, wd) in rows]
    vb.thin = thin[keep]
    vb.L = L[keep]
    jns = ~inimg & ~thin                              # J \ S rows: unchanged by both deletions
    vb.thin_cnt = np.bincount(Fb[jns], minlength=256) if lps else np.bincount(Fb[~inimg], minlength=256)
    # image order must follow (byte, L order); folded survivors keep their head byte and L order. The
    # composed image I_z lies in z's F bucket: sort key must be the IMAGE's bucket byte.
    vb.img_byte = [int(Fb[t]) for (_f, t, _w, _c, _wd) in rows]
    return vb, lit, keep, inimg


def expand_check(B, vb, lit, keep, inimg, bands, lps=True):
    n = B.n
    korder, d, words, _ = BC.reference_rows(B)
    m = len(d)
    ref_d = d[korder]
    ref_w = [words[i] for i in korder.tolist()]
    thin = np.asarray(B.thin)
    J = ~inimg
    jrank = np.cumsum(J) - 1
    drank = np.cumsum(thin) - 1
    if lps:
        Kmap = jrank[np.flatnonzero(J & ~thin)]
        Dmap = drank[np.flatnonzero(thin & ~J)]
    else:
        Kmap = jrank[np.flatnonzero(J)]
        Dmap = drank[np.flatnonzero(thin)]
    got_d = np.full(m, -1, np.int64)
    got_w = [None] * m
    k0 = 0
    split = 0
    for (kend, dst, wd) in bands:
        ks = Kmap[k0:kend]
        ds = Dmap[dst:dst + (kend - k0)]
        got_d[ks] = ds
        bw = bytes(wd)
        for kk in ks.tolist():
            got_w[kk] = bw
        split += 1 + int(((np.diff(ks) != 1) | (np.diff(ds) != 1)).sum())
        k0 = kend
    nlit = 0
    if lps:
        lr = np.flatnonzero(lit)
        Fb = np.sort(np.asarray(B.L))
        got_d[jrank[lr]] = drank[lr]
        for r, kk in zip(lr.tolist(), jrank[lr].tolist()):
            got_w[kk] = bytes([int(Fb[r])])
        kk = jrank[lr]; dd = drank[lr]; fb = Fb[lr]
        nlit = 1 + int(((np.diff(kk) != 1) | (np.diff(dd) != 1) | (np.diff(fb) != 0)).sum()) if len(lr) else 0
    exact = bool((got_d == ref_d).all()) and all(a == b for a, b in zip(got_w, ref_w))
    return exact, split, nlit


def main():
    tot = {}
    for b in blocks():
        B = load(b)
        line = dict(tag=f"{b[0]}-b{b[1]}")
        for name, lps, cf in (("full", False, False), ("lps", True, False), ("cf", False, True),
                              ("cflps", True, True)):
            vb, lit, keep, inimg = reduced(B, lps=lps, cf=cf)
            sh = BC.shipped(vb)
            ex, split, nlit = expand_check(B, vb, lit, keep, inimg, sh["bands"], lps=lps)
            line.update({f"{name}_ok": ex, f"{name}_init": sh["init_nodes"], f"{name}_steps": sh["steps"],
                         f"{name}_eq": sh["eq"], f"{name}_puts": sh["puts"], f"{name}_pb": sh["put_bytes"],
                         f"{name}_bands": split + nlit, f"{name}_ns": sh["ns"]})
        print(" ".join(f"{k}={v}" for k, v in line.items()), flush=True)
        for k, v in line.items():
            if isinstance(v, (int, bool)):
                tot.setdefault(b[0], {}).setdefault(k, 0)
                tot[b[0]][k] += int(v)
    for t, dd in tot.items():
        print("TOTAL", t, " ".join(f"{k}={v}" for k, v in dd.items()))


if __name__ == "__main__":
    main()
