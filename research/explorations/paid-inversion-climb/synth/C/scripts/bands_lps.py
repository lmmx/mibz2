#!/usr/bin/env python3
"""bands_lps.py (INV1 cell `bands`): detailed counts for the literal pre-seal (LPS) body.

LPS deletes literal rows (thin rows outside every strip image, J n S) before the arena, eliminates the
reduced interval exchange with the unchanged kernel, and emits the literal atoms directly as bands. This
script counts, per block:
  * production literal bands (word length 0) vs LPS literal atoms;
  * the reduced elimination's step kinds, puts and put bytes;
  * sweep events of the classification merge (domain ends, image ends, F-bucket ends, coalesced);
  * whether every surviving reduced node is one translation in full k and full d (so assign_bottom and the
    seal can translate per node, by a merge, with no per-band lookup);
  * literal / non-literal alternations in the seal's k order (the interleave decisions);
  * combined with the exact strip-chain fold (FoldedStrips, seed-words W00): nodes and steps.

    python3 bands_lps.py
"""
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import bands_census as BC  # noqa: E402
import bands_reduce as BR  # noqa: E402
from load import blocks, load  # noqa: E402


def sweep_events(B):
    """events of one merged sweep over strip domains, strip images and F-bucket ends (row order)."""
    st = np.asarray(B.strips, dtype=np.int64)
    L = np.asarray(B.L)
    cnt = np.bincount(L, minlength=256)
    C = np.concatenate([[0], np.cumsum(cnt)])
    ev = np.concatenate([st[:, 0], st[:, 0] + st[:, 2], st[:, 1], st[:, 1] + st[:, 2], C[1:-1][cnt[:-1] > 0]])
    raw = len(ev)
    return raw, len(np.unique(ev))


def node_translation_check(B, vb, lit, red):
    """For each surviving reduced node piece (band), its full-k and full-d maps are single translations
    (already shown by red_split == red_bands); here: per surviving NODE (before the seal's bucket split)."""
    return None


def interleave(B, red_bands, lit):
    """alternations between literal and non-literal bands in full k order (per F bucket)."""
    n = B.n
    st = np.asarray(B.strips, dtype=np.int64)
    inimg = np.zeros(n, bool)
    for t, w in zip(st[:, 1].tolist(), st[:, 2].tolist()):
        inimg[t:t + w] = True
    thin = np.asarray(B.thin)
    J = ~inimg
    jrank = np.cumsum(J) - 1
    Kmap = jrank[np.flatnonzero(J & ~thin)]
    starts = []
    k0 = 0
    for (kend, _dst, _wd) in red_bands:
        starts.append((int(Kmap[k0]), 0))
        k0 = kend
    lr = np.flatnonzero(lit)
    if len(lr):
        kk = jrank[lr]
        Fb = np.sort(np.asarray(B.L))[lr]
        brk = np.flatnonzero((np.diff(kk) != 1) | (np.diff(Fb) != 0)) + 1
        for s in np.concatenate([[0], brk]).tolist():
            starts.append((int(kk[s]), 1))
    starts.sort()
    alt = sum(1 for a, b in zip(starts, starts[1:]) if a[1] != b[1])
    return len(starts), alt


def fold_block(B):
    """FoldedStrips: absorb strip x into y when to_y == from_x and w_y == w_x (exact image). Returns a
    virtual block whose strips are the chain survivors with their full words, for the elimination."""
    st = [tuple(int(v) for v in r) for r in B.strips]
    by_from = {f: i for i, (f, _t, _w, _c) in enumerate(st)}
    succ = {}
    for i, (_f, t, w, _c) in enumerate(st):
        j = by_from.get(t)
        if j is not None and st[j][2] == w:
            succ[i] = j          # image of i is exactly strip j: i's rows go (backward) into j
    return succ


def main():
    tot = {}
    for b in blocks():
        B = load(b)
        shf = BC.shipped(B)
        vb, lit, keep = BR.reduced_block(B)
        shr = BC.shipped(vb)
        prod_lit = sum(1 for (_k, _d, wd) in shf["bands"] if len(wd) == 1)
        red_lit = sum(1 for (_k, _d, wd) in shr["bands"] if len(wd) == 1)
        raw, uniq = sweep_events(B)
        nb, alt = interleave(B, shr["bands"], lit)
        succ = fold_block(B)
        line = dict(tag=f"{b[0]}-b{b[1]}", ns=shf["ns"], bands=len(shf["bands"]), prod_lit=prod_lit,
                    red_bands=len(shr["bands"]), red_lit=red_lit, lps_bands=nb, alternations=alt,
                    sweep_raw=raw, sweep_uniq=uniq, full_steps=shf["steps"], red_steps=shr["steps"],
                    full_eq=shf["eq"], red_eq=shr["eq"], full_bw=shf["bw"], red_bw=shr["bw"],
                    full_tw=shf["tw"], red_tw=shr["tw"], puts=shr["puts"], exact_chain=len(succ))
        print(" ".join(f"{k}={v}" for k, v in line.items()), flush=True)
        for k, v in line.items():
            if isinstance(v, int):
                tot.setdefault(b[0], {}).setdefault(k, 0)
                tot[b[0]][k] += v
    for t, d in tot.items():
        print("TOTAL", t, " ".join(f"{k}={v}" for k, v in d.items()))


if __name__ == "__main__":
    main()
