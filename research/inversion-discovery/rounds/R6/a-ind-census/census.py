"""R6 a-ind-census, part 1: structure of (pi_H, d) on the r-run exchange psi, and the junction bound.

psi on [0, n): top pieces = F-pieces LF(run) (r of them, F order), bottom pieces = L-runs (row order).
H = run heads = bottom left endpoints; A = LF(H) = top left endpoints (F-piece starts).
(pi_H, d): for a head h, d(h) = first j >= 1 with psi^j(h) in H; pi_H(h) = psi^d(h) (= the Phi-stretch).

Counts per block (sa/isa used as ANALYSIS ORACLES only, to find the stretches):
  r, n, |H & A|, |H | A| (= overlay cells of the run and F-piece partitions)
  d distribution (d = 1 iff h in A), sum d = n
  N2 = distinct bigrams over F-piece atoms of all stretch words = overlay cells holding a non-head row
       (junction bound, R4 JunctionProgram.program_bound, applied to the (pi_H, d) output)
  N2_full = |H | A| - 1 (all overlay cells: the full-induction floor r2, stops-ledger 1.2203 r)
  maxblk = longest block of consecutive head rows (bounds the residual width of any interval order at
           full fixation)
usage: python3 census.py id [id ...]   -> one JSON line per block
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402


def stretch_structure(b):
    n = b.n
    L = b.L
    H = np.zeros(n, bool)
    H[0] = True
    H[1:] = L[1:] != L[:-1]
    lf = b.lf()
    heads = np.flatnonzero(H)
    r = len(heads)
    A = np.zeros(n, bool)
    A[lf[heads]] = True                    # F-piece starts
    sa = b.sa.astype(np.int64)
    isa = b.isa()
    # head positions in text order
    hp = np.sort(sa[heads])
    d = np.diff(np.append(hp, hp[0] + n))  # cyclic stretch lengths, text order
    hrow = isa[hp]                         # head rows in text order
    nxt = np.roll(hrow, -1)                # pi_H in text order
    # per-head arrays indexed by row
    d_row = np.zeros(n, np.int64)
    d_row[hrow] = d
    pi_row = np.full(n, -1, np.int64)
    pi_row[hrow] = nxt
    return dict(n=n, r=r, H=H, A=A, heads=heads, hp=hp, d=d, hrow=hrow, d_row=d_row, pi_row=pi_row,
                isa=isa, sa=sa, lf=lf)


def overlay(H, A):
    n = len(H)
    bnd = H | A
    starts = np.flatnonzero(bnd)
    widths = np.diff(np.append(starts, n))
    head_only = H[starts] & (widths == 1)  # cell = one row, and that row is a head
    return starts, widths, head_only


def main(i):
    t0 = time.time()
    b = B.load(i)
    s = stretch_structure(b)
    n, r, H, A, d = s["n"], s["r"], s["H"], s["A"], s["d"]
    starts, widths, head_only = overlay(H, A)
    cells = len(starts)
    N2 = int(cells - head_only.sum())
    # cross-check N2 by brute force: distinct (run, Fpiece) over non-head rows
    run_id = np.cumsum(H) - 1
    fp_id = np.cumsum(A) - 1
    nh = ~H
    pair = run_id[nh].astype(np.int64) * (r + 1) + fp_id[nh]
    N2_brute = int(len(np.unique(pair)))
    assert N2 == N2_brute, (N2, N2_brute)
    # d = 1 iff head in A
    assert int((d == 1).sum()) == int((H & A).sum())
    assert int(d.sum()) == n
    # consecutive head blocks (row order)
    hh = H.astype(np.int8)
    edges = np.diff(np.concatenate(([0], hh, [0])))
    bl = np.flatnonzero(edges == -1) - np.flatnonzero(edges == 1)
    # width-1 runs
    st, ln, _ = b.runs()
    w1 = int((ln == 1).sum())
    # tails variant: cells holding a row that is neither a head nor a run tail (target R = H u Tails)
    Tl = np.zeros(n, bool)
    Tl[st + ln - 1] = True
    nt = (~H) & (~Tl)
    ntp = np.concatenate(([0], np.cumsum(nt)))
    N2T = int(((ntp[starts + widths] - ntp[starts]) > 0).sum())
    pairT = run_id[nt].astype(np.int64) * (r + 1) + fp_id[nt]
    assert N2T == int(len(np.unique(pairT)))
    nonbnd_tails = int((Tl & ~H).sum())
    # single-head cells split: width-1 run vs head followed by an F-piece start
    sh = starts[head_only]
    nxt_head = np.zeros(len(sh), bool)
    nxt_head[sh + 1 < n] = H[sh[sh + 1 < n] + 1]
    out = dict(block=i, n=n, r=r, m=int(b.open_retained().sum()), HA=int((H & A).sum()), HuA=int((H | A).sum()),
               cells=cells, head_only_cells=int(head_only.sum()),
               head_only_w1run=int(nxt_head.sum()), head_only_Fstart=int((~nxt_head).sum()),
               N2=N2, N2_full=int(cells - 1), w1_runs=w1, N2T=N2T, tails_not_heads=nonbnd_tails,
               d1=int((d == 1).sum()), d2plus=int((d >= 2).sum()), sum_d=int(d.sum()),
               d_hist={k: int(((d >= a) & (d <= bb)).sum()) for k, (a, bb) in
                       {"1": (1, 1), "2": (2, 2), "3-4": (3, 4), "5-16": (5, 16), "17-64": (17, 64),
                        "65-256": (65, 256), "257+": (257, 1 << 40)}.items()},
               d_max=int(d.max()), maxblk=int(bl.max()), nblk=int(len(bl)),
               secs=round(time.time() - t0, 1))
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(main(int(a))), flush=True)
