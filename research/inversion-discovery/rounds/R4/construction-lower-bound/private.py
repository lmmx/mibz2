#!/usr/bin/env python3
"""R4 construction-lower-bound, refinement: private junctions (ANALYSIS ONLY; build-free).

Open atoms (strips, R-blocks = D-gaps, I-gaps unsplit). Final nodes = itinerary classes of J positions (LF direction,
atom words (I-gap, S_1..S_k, R-block)); they have pairwise distinct atom words, and an I-gap atom occurs only at a
word's first position, an R-block atom only at its last. Hence a composition whose expansion is a whole final word
W_B serves no other final word. If the junction of B's root composition is traversed by any other final node, that
junction needs a second composition (duplicate). Lower bound: compositions >= d_2 + ceil(B0 / 2), B0 = final nodes
with no private junction (a junction = E-overlay piece traversed by exactly one final node).
Also counts: junctions by number of final nodes through them; Open's duplicates per junction class.
Usage: private.py ID ..."""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402


def analyse(i):
    T0 = time.time()
    b = B.load(i)
    n, L = b.n, b.L
    st, ln, by = b.runs()
    r = len(st)
    R = b.open_retained()
    thick = ~R
    lf = b.lf()
    psi = b.psi()
    runidx = np.repeat(np.arange(r, dtype=np.int64), ln)
    cb = np.zeros(n, bool)
    cb[0] = True
    cb[1:] = (R[1:] != R[:-1]) | (thick[1:] & thick[:-1] & (runidx[1:] != runidx[:-1]))
    cstart = np.flatnonzero(cb).astype(np.int64)
    cend = np.append(cstart[1:], n)
    cR = R[cstart]
    ncomp = len(cstart)
    top = np.repeat(np.arange(ncomp, dtype=np.int64), cend - cstart)
    isS = ~cR[top]
    inJ = R[psi]
    bot = top[psi].copy()
    jhead = inJ.copy()
    jhead[1:] &= ~inJ[:-1]
    gid = np.cumsum(jhead) - 1
    bot[inJ] = ncomp + gid[inJ]
    # overlay piece (junction) id per position
    ch = np.ones(n, bool)
    ch[1:] = (bot[1:] != bot[:-1]) | (top[1:] != top[:-1])
    ov = np.cumsum(ch) - 1
    d2 = int(ov[-1]) + 1
    # final-node classes of J positions: itinerary (bot, top, top(lf), ...) equality between consecutive J positions
    Jpos = np.flatnonzero(inJ).astype(np.int64)
    pos_idx = np.arange(len(Jpos))
    cur = Jpos.copy()
    flag = np.zeros(len(Jpos), bool)
    flag[1:] = (Jpos[1:] == Jpos[:-1] + 1) & (bot[Jpos[1:]] == bot[Jpos[:-1]]) & (top[Jpos[1:]] == top[Jpos[:-1]])
    final_flag = np.zeros(len(Jpos), bool)
    idx = pos_idx
    while len(idx):
        s_ok = isS[cur]
        done = ~s_ok
        final_flag[idx[done]] = flag[done]
        if not s_ok.any():
            break
        cur2 = lf[cur]
        t = top[cur2]
        fn = flag.copy()
        fn[1:] &= s_ok[:-1] & s_ok[1:] & (t[:-1] == t[1:])
        fn[0] = False
        idx, cur, flag = idx[s_ok], cur2[s_ok], fn[s_ok]
    nid_J = np.cumsum(~final_flag) - 1
    nfinal = int(nid_J[-1]) + 1
    # propagate final-node ids to every position on the paths
    node_of = np.full(n, -1, np.int64)
    cur = Jpos.copy()
    nid = nid_J.copy()
    node_of[cur] = nid
    while len(cur):
        s_ok = isS[cur]
        cur = lf[cur[s_ok]]
        nid = nid[s_ok]
        node_of[cur] = nid
    assert (node_of >= 0).all()
    # distinct final nodes per junction
    pair = np.unique(ov * np.int64(nfinal) + node_of)
    pov = pair // nfinal
    pnode = pair % nfinal
    per_ov = np.bincount(pov, minlength=d2)
    private_ov = per_ov == 1
    has_private = np.zeros(nfinal, bool)
    has_private[pnode[private_ov[pov]]] = True
    B0 = int((~has_private).sum())
    hist = np.bincount(np.minimum(per_ov, 9), minlength=10)[1:]
    # cut-propagation classes: junctions (overlay pieces) that contain a pair (b-1, b) visited by a cut trace
    # (break source, every crossing, landing); traces as in R2 cut-orbit-bands (cob_cost.py)
    Fb = L[psi]
    A_, B_ = inJ[:-1], inJ[1:]
    pid = runidx[psi]
    merge = A_ & B_ & (Fb[:-1] == Fb[1:])
    cont = (~A_) & (~B_) & (pid[:-1] == pid[1:])
    srcs = np.flatnonzero(~(merge | cont)) + 1
    sameRun = runidx[:-1] == runidx[1:]
    bothR = R[:-1] & R[1:]
    thickInt = thick[:-1] & thick[1:] & sameRun
    touched = np.zeros(d2, bool)
    cur = srcs[bothR[srcs - 1] | thickInt[srcs - 1]]
    crossings = 0
    while len(cur):
        same_ov = ov[cur - 1] == ov[cur]
        touched[ov[cur[same_ov]]] = True
        go = thickInt[cur - 1]
        cur = cur[go]
        crossings += len(cur)
        cur = lf[cur]
    out = dict(id=i, d2=d2, final_nodes=nfinal, B0_no_private=B0, LB_private=d2 + (B0 + 1) // 2,
               junctions_private=int(private_ov.sum()), junction_nodes_hist_1to9plus=hist.tolist(),
               nodes_through_junctions_mean=round(float(per_ov.mean()), 3),
               cut_class_junctions=int(touched.sum()), crossings=crossings, secs=round(time.time() - T0, 1))
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(analyse(int(a))), flush=True)
