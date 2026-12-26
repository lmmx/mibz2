#!/usr/bin/env python3
"""Independent check (numpy + plain Python, no Rust) of the twin-bitmap co-travel copy rule in Open's frame.

ANALYSIS ORACLE: T, sa from the captures build Open's retained-rank link map (next retained rank, word).
The decoder-side rule uses only that link map and a 1-bit-per-rank twin bitmap:
  twin[x] = (word[x+1] == word[x]) and (next[x+1] == next[x] + 1)        (rank space, x+1 < m)
  a target at rank r copies from an earlier-WALKED partner r' = r -/+ delta (1 <= delta <= 15) while the twin
  chain [min, max) of the current source/target ranks is all ones; h = visits co-travelled; resume = r'_h +/- delta.
Checks, per copy: every copied target visit's word equals the source's word at the same step (text equality),
and the computed resume rank equals the target's actual next visit (the tour). Counts are compared with the
Rust oracle tor-census cf variant 2 ("source start a visit, |dr| <= 15, source walked") by running the same
greedy in mode NEAREST (only the nearest earlier row per side, as the Rust oracle), mode BEST (any walked
partner within 15 ranks) and BEST_STRICT (every co-travelled source visit walked: the mechanism-faithful form,
since a source region that was itself copied has no rank-log entries).
Usage: python3 twin_check_held.py ID ...   (W2 checker copy of W1 twin_check.py; only the train-only assert and the tools path differ)
"""
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "tools"))
import blocks as B  # noqa: E402

TH = [1, 2, 4, 8]


def build(b):
    mask = b.open_retained()
    rows = np.flatnonzero(mask)            # rank -> row
    m = len(rows)
    rank_of_row = -np.ones(b.n, np.int64)
    rank_of_row[rows] = np.arange(m)
    pos = b.sa[rows]                       # rank -> text position
    order = np.argsort(pos, kind="stable")  # tour order: visit i -> rank
    vis_rank = order
    vpos = pos[order]
    wlen = np.diff(np.append(vpos, b.n))   # word length of each visit (last word ends at n)
    nxt = np.empty(m, np.int64)
    nxt[vis_rank[:-1]] = vis_rank[1:]
    nxt[vis_rank[-1]] = vis_rank[0]
    lens = np.empty(m, np.int64)
    lens[vis_rank] = wlen
    # word hash (two independent 64-bit polynomial hashes), exact-checked on candidates below
    T = b.T.astype(np.uint64)
    TT = np.concatenate([T, T[: int(lens.max()) + 1]])
    h1 = np.zeros(m, np.uint64)
    h2 = np.zeros(m, np.uint64)
    P1, P2 = np.uint64(1099511628211), np.uint64(6364136223846793005)
    for k in range(int(lens.max())):
        live = lens > k
        idx = pos[live] + k
        h1[live] = h1[live] * P1 + TT[idx] + np.uint64(1)
        h2[live] = h2[live] * P2 + TT[idx] + np.uint64(7)
    twin = np.zeros(m, bool)
    cand = np.flatnonzero((lens[:-1] == lens[1:]) & (h1[:-1] == h1[1:]) & (h2[:-1] == h2[1:]) & (nxt[1:] == nxt[:-1] + 1))
    Tb = bytes(b.T) + bytes(b.T[: int(lens.max()) + 1])
    for x in cand.tolist():
        l = int(lens[x])
        if Tb[pos[x]:pos[x] + l] == Tb[pos[x + 1]:pos[x + 1] + l]:
            twin[x] = True
    # primary-row rank: Open's anchor root; never part of a chain (anchors break twins)
    pr = int(rank_of_row[b.p])
    for x in (pr - 1, pr):
        if 0 <= x < m:
            twin[x] = False
    return dict(m=m, rows=rows, pos=pos, vis_rank=vis_rank, vpos=vpos, lens=lens, nxt=nxt, twin=twin,
                rank_of_row=rank_of_row, Tb=Tb)


def chain_ok(tw_cum, a, c):
    """twin bits [min(a,c), max(a,c)) all set (tw_cum: prefix sums of twin)"""
    lo, hi = (a, c) if a < c else (c, a)
    return tw_cum[hi] - tw_cum[lo] == hi - lo


def greedy(b, D, mode, th, strict=False):
    m, vis_rank, nxt, lens, pos, Tb = D["m"], D["vis_rank"], D["nxt"], D["lens"], D["pos"], D["Tb"]
    tw_cum = np.concatenate(([0], np.cumsum(D["twin"]))).tolist()
    vis_rank_l, nxt_l, lens_l, pos_l = vis_rank.tolist(), nxt.tolist(), lens.tolist(), pos.tolist()
    visited = [False] * m   # rank visited (walked or copied) so far
    walked = [False] * m
    isa, sa, rank_of_row, rows = b.isa(), b.sa, D["rank_of_row"], D["rows"]
    copies = skip = bad = 0
    i = 0
    while i < m:
        r = vis_rank_l[i]
        cands = []
        if mode == "best":
            for dl in range(1, 16):
                for rp in (r - dl, r + dl):
                    if 0 <= rp < m and walked[rp] and chain_ok(tw_cum, rp, r):
                        cands.append(rp)
        else:  # nearest earlier row per side (PSV / NSV in row order), as the Rust oracle
            row = int(rows[r])
            t0 = int(pos_l[r])
            for step in (-1, 1):
                y = row + step
                while 0 <= y < b.n and int(sa[y]) > t0:
                    y += step
                if 0 <= y < b.n:
                    rp = int(rank_of_row[y])
                    if rp >= 0 and abs(rp - r) <= 15 and walked[rp] and chain_ok(tw_cum, rp, r):
                        cands.append(rp)
        best_h, best_rp = 0, -1
        for rp in cands:
            dl = r - rp
            s, h = rp, 0
            while i + h < m:
                if not chain_ok(tw_cum, s, s + dl) or (strict and not walked[s]):
                    break
                h += 1
                s = nxt_l[s]
            if h > best_h:
                best_h, best_rp = h, rp
        if best_h >= th:
            dl = r - best_rp
            s, tq = best_rp, r
            for k in range(best_h):
                # exactness: target visit i+k is rank tq with the source's word
                assert vis_rank_l[i + k] == tq
                lt = lens_l[tq]
                if lens_l[s] != lt or Tb[pos_l[s]:pos_l[s] + lt] != Tb[pos_l[tq]:pos_l[tq] + lt]:
                    bad += 1
                visited[tq] = True
                s, tq = nxt_l[s], nxt_l[tq]
            # resume = source rank after h steps + delta equals the target's actual next visit
            if i + best_h < m:
                assert s + dl == vis_rank_l[i + best_h] == tq
            copies += 1
            skip += best_h
            i += best_h
        else:
            visited[r] = walked[r] = True
            i += 1
    return copies, skip, bad


if __name__ == "__main__":
    for a in sys.argv[1:]:
        i = int(a)
        b = B.load(i, "x1")
        # W2 checker copy: the W1 "train only" assert is lifted after TRAIN reproduction (w1-held-verify.md s1)
        D = build(b)
        out = {"id": i, "m": D["m"], "twins": int(D["twin"].sum())}
        for mode, strict in (("nearest", False), ("best", False), ("best", True)):
            res = [greedy(b, D, mode, th, strict) for th in TH]
            key = mode + ("_strict" if strict else "")
            out[key] = {"copies": [x[0] for x in res], "skip": [x[1] for x in res], "bad": [x[2] for x in res]}
        print(json.dumps(out), flush=True)
