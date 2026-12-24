#!/usr/bin/env python3
"""R9 gap-tag-free-composition: tag-derivation work for the static-restriction variants (presplit J/R/JR).
Per block: cuts per strip (J-run boundaries strictly inside a strip's domain; R-block boundaries strictly inside
its image), histogram, the fraction of strips a fixed-depth branchless search (k compares, k = 1..3 -> up to
2^k - 1 boundaries located per strip) resolves without a data-dependent exit, merge elements per tag, and
galloping depth per boundary. lf/R used only to lay out the strips and the boundary lists (the same inputs Open's
arena build has). Usage: python3 -B tags.py ID ..."""
import json
import sys
import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
import gtf


def one(i):
    b = B.load(i)
    n, p = b.n, b.p
    st, ln, by = b.runs()
    pieces = gtf.pieces_of(n, p, st, ln, by)
    m, thin_base, strips = gtf.strips_of(pieces)
    R = b.open_retained()
    lf = b.lf()
    cells, cuts, p8, comp, inJ = gtf.oracle_cells(b, R)
    Jb = np.flatnonzero(np.diff(np.concatenate(([0], inJ.astype(np.int8), [0]))) != 0)
    Rb = np.flatnonzero(np.diff(np.concatenate(([0], R.astype(np.int8), [0]))) != 0)
    jb = np.unique(Jb); rb = np.unique(Rb)
    s = np.array([x[0] for x in strips], dtype=np.int64)
    w = np.array([x[2] for x in strips], dtype=np.int64)
    t = lf[s].astype(np.int64) - s
    cj = np.searchsorted(jb, s + w, side="left") - np.searchsorted(jb, s, side="right")
    img = s + t
    cr = np.searchsorted(rb, img + w, side="left") - np.searchsorted(rb, img, side="right")
    out = dict(id=i, strips=int(len(s)), j_bounds=int(len(jb)), r_bounds=int(len(rb)),
               cuts_J=int(cj.sum()), cuts_R=int(cr.sum()))
    for name, c in (("J", cj), ("R", cr), ("JR", cj + cr)):
        h = np.bincount(np.minimum(c, 8), minlength=9)
        out[f"hist_{name}"] = h.tolist()          # strips with 0..7, >=8 cuts
        out[f"max_{name}"] = int(c.max())
        for k in (1, 2, 3):
            out[f"fixed{k}_resolves_{name}"] = float((c <= (1 << k) - 1).mean())
    # galloping depth per boundary over sorted strip starts (J) / sorted strip images (R)
    for name, bnd, keys in (("J", jb, np.sort(s)), ("R", rb, np.sort(img))):
        pos = np.searchsorted(keys, bnd)
        k = np.diff(np.concatenate(([0], pos)))
        d = 1 + np.ceil(np.log2(k + 1))
        out[f"gallop_mean_{name}"] = float(d.mean())
        out[f"merge_elems_per_bound_{name}"] = float((len(keys) + len(bnd)) / max(1, len(bnd)))
    out["bsearch_depth"] = int(np.ceil(np.log2(len(s))))
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(one(int(a))), flush=True)
