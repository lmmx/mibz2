"""Why forward events exceed the trie floor: classify every forward cell head (E0, TRAIN; oracle counts).

A forward cell head at row y (cont fails between y-1 and y) is attributed to the FIRST failing condition, in order:
  depth   k(y) != k(y-1)                       (different step)
  node    prefix(y) != prefix(y-1)             (different prefix-trie node)
  origin  origin X-rank not consecutive        (same node, origin jumps)
  piece   psi piece J differs                  (same node, consecutive origin: a pure run-boundary cut)
  land    landing X membership differs         (only for X not a union of runs)
E_search = heads of (depth|node|origin) = maximal intervals that continue in node and origin; each needs one
           located (searched) psi-piece lookup.  E_cont = 'piece' heads = cells that continue the previous cell
           into the NEXT psi piece of the lfst-ordered run table (a sequential read, no search).
Also: cells per search interval, and the share of continuation cells whose psi piece is the immediate lfst
successor of the previous cell's piece (always 1.0 by construction: checked).

usage: python3 causes.py SSET FAMSPEC ID [ID ...]
"""
import json
import sys

import numpy as np

sys.path.insert(0, __file__.rsplit("/", 1)[0])
import frontier as FR  # noqa: E402


def one(c, X):
    n, sa, H, psi = c.n, c.sa, c.H, c.psi
    X = X.copy(); X[c.b.p] = True
    xr = np.flatnonzero(X); V = len(xr)
    rank = np.full(n, -1, np.int64); rank[xr] = np.arange(V)
    xt = sa[xr]; o = np.argsort(xt, kind="stable"); trows, tt = xr[o], xt[o]
    idx = np.searchsorted(tt, sa, side="right") - 1
    k = sa - tt[idx]; orank = rank[trows[idx]]; h = H(tt[idx], k)
    J = c.runid[psi]; land = X[psi]
    a = np.zeros(n, bool); a[0] = True
    d = np.zeros(n, bool); d[1:] = k[1:] != k[:-1]
    nd = np.zeros(n, bool); nd[1:] = ~d[1:] & (h[1:] != h[:-1])
    og = np.zeros(n, bool); og[1:] = ~d[1:] & ~nd[1:] & (orank[1:] != orank[:-1] + 1)
    pc = np.zeros(n, bool); pc[1:] = ~d[1:] & ~nd[1:] & ~og[1:] & (J[1:] != J[:-1])
    ld = np.zeros(n, bool); ld[1:] = ~d[1:] & ~nd[1:] & ~og[1:] & ~pc[1:] & (land[1:] != land[:-1])
    d |= a
    # lfst order of psi pieces: piece J's F-side interval; a continuation cell's piece must be the next in F order
    st, ln = c.st, c.ln
    cnt = np.bincount(c.L, minlength=256).astype(np.int64)
    # F-side start of each piece = min row y with runid[psi[y]] == J
    fstart = np.full(len(st), n, np.int64)
    np.minimum.at(fstart, J, np.arange(n))
    order = np.argsort(fstart); pos = np.empty(len(st), np.int64); pos[order] = np.arange(len(st))
    succ_ok = int(np.all(pos[J[1:][pc[1:]]] == pos[J[:-1][pc[1:]]] + 1)) if pc.any() else 1
    out = dict(depth=int(d.sum()), node=int(nd.sum()), origin=int(og.sum()), piece=int(pc.sum()), land=int(ld.sum()),
               r=c.r, E_fwd=int((d | nd | og | pc | ld).sum()), succ_ok=succ_ok)
    out["E_search"] = out["depth"] + out["node"] + out["origin"]
    out["E_cont"] = out["piece"] + out["land"]
    return out


if __name__ == "__main__":
    sset, spec = sys.argv[1], sys.argv[2]
    for i in map(int, sys.argv[3:]):
        assert (i < 117) if sset == "x1" else (i % 50 == 0)
        c = FR.Ctx(FR.B.load(i, sset))
        res = one(c, FR.mask_for(c, spec))
        res.update(id=i, fam=spec)
        print(json.dumps(res), flush=True)
