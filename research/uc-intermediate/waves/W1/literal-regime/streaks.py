"""Literal-regime census (E0 exact counts on captures; T/sa used only as analysis oracles).

Per TRAIN block: literal streaks in text (tour) order, what brackets them, the run widths of their rows,
and how the streak's rows sit in row order (F-bucket literal bands).

Usage: python3 streaks.py ID [ID ...]  -> one JSON line per block
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/tools")
import blocks as B  # noqa: E402


def run_width_per_row(b):
    st, ln, _ = b.runs()
    return np.repeat(ln, ln)


def one(i):
    b = B.load(i, "x1")
    n = b.n
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)            # tour order, starting at the visit with smallest time
    m = len(rows)
    w = run_width_per_row(b)
    lit = lens == 1
    cls = np.where(lit, 0, np.where(lens <= 16, 1, 2))   # 0 literal, 1 short (2..16), 2 long (>16)
    # streaks (cyclic tour; the tour starts at t=0 which is p's word start? not necessarily; treat linear + wrap)
    # rotate so that index 0 is a non-literal visit, to make streaks linear
    nz = np.flatnonzero(~lit)
    sh = int(nz[0])
    rr = np.roll(np.arange(m), -sh)
    litr = lit[rr]
    clsr = cls[rr]
    lensr = lens[rr]
    edges = np.flatnonzero(np.diff(np.concatenate(([0], litr.astype(np.int8), [0]))))
    s0, s1 = edges[::2], edges[1::2]          # streak [s0, s1) in rotated order
    sl = s1 - s0
    prev_cls = clsr[s0 - 1]                    # s0 >= 1 since index 0 is non-literal
    next_cls = clsr[s1 % m]
    prev_len = lensr[s0 - 1]
    # histogram of streak lengths (visits), weighted by visits
    bins = [1, 2, 4, 8, 16, 32, 64, 128, 1 << 30]
    hist = {}
    for lo, hi in zip(bins[:-1], bins[1:]):
        sel = (sl >= lo) & (sl < hi)
        hist[f"{lo}-{hi-1}"] = [int(sel.sum()), int(sl[sel].sum())]
    # bracket classes, weighted by streak visits
    br = {}
    for pc in range(3):
        for nc in range(3):
            sel = (prev_cls == pc) & (next_cls == nc)
            br[f"{pc}{nc}"] = [int(sel.sum()), int(sl[sel].sum())]
    # run widths of literal rows (own L-run width) and of all retained rows
    wl = w[rows[lit]]
    wh = np.bincount(np.minimum(wl, 17), minlength=18)
    # in streaks of >= 32: own-run width 1 share
    long_streak = np.zeros(m, bool)
    for a, c in zip(s0[sl >= 32], s1[sl >= 32]):
        long_streak[rr[a:c]] = True
    # does the width stay constant along a streak (strand bundles)? count adjacent literal pairs in tour
    # order (x_t, x_{t+1} both literal) whose own-run widths are equal and >= 2
    wt = w[rows]
    adj = lit & np.roll(lit, -1)
    eqw = adj & (wt == np.roll(wt, -1))
    eqw2 = eqw & (wt >= 2)
    out = dict(
        id=i, n=n, m=m, lit=int(lit.sum()), short=int((cls == 1).sum()), long=int((cls == 2).sum()),
        streaks=len(sl), streak_visits=int(sl.sum()), hist=hist, bracket=br,
        lit_w_hist=wh.tolist(), lit_in_streak32=int(long_streak.sum()),
        lit_in_streak32_w1=int((long_streak & (wt == 1)).sum()),
        adj_lit_pairs=int(adj.sum()), adj_eq_w=int(eqw.sum()), adj_eq_w2=int(eqw2.sum()),
        prev_len_mean_long=float(prev_len[prev_cls == 2].mean()) if (prev_cls == 2).any() else 0.0,
    )
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(one(int(a))), flush=True)
