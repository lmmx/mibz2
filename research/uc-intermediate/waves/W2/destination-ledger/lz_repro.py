#!/usr/bin/env python3
"""Reproduce the prior per-block greedy LZ77 phrase count z on this campaign's captures (TRAIN only).

The functions sparse_table / rmq / psv_nsv / lpf / greedy are copied verbatim (modulo names) from the prior
census-text module (git -C <prior> show ph:research/inversion-discovery/map/census-text/ct.py, ref ph
b82bd6b68d2f). LZ77 is the self-referential factorisation of the LINEAR text T[0..n) (copy of an earlier factor,
overlap allowed, or one fresh letter: z_A of R1 visit-lower-bound). With rotations, lcp(suffix t, suffix j) =
min(rotlcp(t, j), n - t), so capping at n - t makes the rotation-SA computation exact for the linear parse.
ANALYSIS ORACLES: sa, lcp, T. Nothing here is free to a decoder.

Prints per block: z (ours), z (prior file), copies, fresh letters, phrases >= 64 B, rd=1 copies, plus two
counts the destination ledger uses for the copy family:
  - resume rows (phrase ends) that fall in an L run of width 1 / that are Open-retained;
  - phrases whose nearest-in-rank source row is itself an earlier phrase-start row (a row a row-sparse decoder
    would hold), against the rest (source time unknown to such a decoder).
usage: python3 lz_repro.py ORD [ORD ...]     (ORD < 117)
"""
import csv
import json
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "tools"))
import blocks as B  # noqa: E402


def sparse_table(a):
    lv = [a]
    h = 1
    while 2 * h <= len(a):
        p = lv[-1]
        lv.append(np.minimum(p[:-h], p[h:]))
        h *= 2
    return lv


def rmq(lv, lo, hi):
    ln = hi - lo + 1
    j = np.floor(np.log2(ln)).astype(np.int64)
    j = np.where((1 << (j + 1)) <= ln, j + 1, j)
    j = np.where((1 << j) > ln, j - 1, j)
    out = np.empty(len(lo), lv[0].dtype)
    for jj in np.unique(j):
        s = np.flatnonzero(j == jj)
        tab = lv[jj]
        out[s] = np.minimum(tab[lo[s]], tab[hi[s] - (1 << jj) + 1])
    return out


def psv_nsv(a, lv):
    n = len(a)
    pos = np.arange(n, dtype=np.int64)
    for j in reversed(range(len(lv))):
        s = 1 << j
        idx = np.flatnonzero(pos - s >= 0)
        m = lv[j][pos[idx] - s] >= a[idx]
        pos[idx[m]] -= s
    psv = pos - 1
    pos = np.arange(1, n + 1, dtype=np.int64)
    for j in reversed(range(len(lv))):
        s = 1 << j
        idx = np.flatnonzero(pos + s <= n)
        m = lv[j][pos[idx]] >= a[idx]
        pos[idx[m]] += s
    nsv = np.where(pos >= n, -1, pos)
    return psv, nsv


def lpf(sa, lcp):
    n = len(sa)
    a = sa.astype(np.int64)
    lv = sparse_table(sa.astype(np.int32))
    psv, nsv = psv_nsv(sa.astype(np.int32), lv)
    del lv
    lvl = sparse_table(lcp.astype(np.int32))
    k = np.arange(n, dtype=np.int64)
    l1 = np.zeros(n, np.int64)
    s = np.flatnonzero(psv >= 0)
    l1[s] = rmq(lvl, psv[s] + 1, k[s]).astype(np.int64)
    l2 = np.zeros(n, np.int64)
    s = np.flatnonzero(nsv >= 0)
    l2[s] = rmq(lvl, k[s] + 1, nsv[s]).astype(np.int64)
    del lvl
    d1 = np.where(psv >= 0, k - psv, n + 1)
    d2 = np.where(nsv >= 0, nsv - k, n + 1)
    take1 = (l1 > l2) | ((l1 == l2) & (d1 <= d2))
    lr = np.where(take1, l1, l2)
    srow = np.where(take1, psv, nsv)
    dist = np.where(take1, d1, d2)
    lr = np.minimum(lr, n - a)
    LPF = np.empty(n, np.int64)
    LPF[a] = lr
    SRC = np.full(n, -1, np.int64)
    ok = lr > 0
    SRC[a[ok]] = a[srow[ok]]
    DIST = np.zeros(n, np.int64)
    DIST[a[ok]] = dist[ok]
    return LPF, SRC, DIST


def greedy(L):
    n = len(L)
    Ll = L.tolist()
    st = []
    t = 0
    while t < n:
        st.append(t)
        t += max(1, Ll[t])
    st = np.array(st, np.int64)
    ln = np.diff(np.append(st, n))
    return st, ln


def main():
    prior = {int(r["ord"]): r for r in csv.DictReader(open(HERE / "prior/lz_corpus_train.tsv"), delimiter="\t")}
    for o in map(int, sys.argv[1:]):
        assert o < 117, "TRAIN only"
        b = B.load(o, "x1")
        n = b.n
        sa = b.sa
        LPF, SRC, DIST = lpf(sa, b.lcp)
        st, ln = greedy(LPF)
        cp = LPF[st] > 0
        isa = b.isa()
        stR, lnR, _ = b.runs()
        w = np.repeat(lnR, lnR)
        keep = b.open_retained()
        ends = st[1:]                                    # resume text positions (next phrase starts)
        rrow = isa[ends]
        is_start = np.zeros(n, bool)
        is_start[st] = True
        srct = SRC[st[cp]]                               # source text position of each copy
        src_held = is_start[srct]                        # source position is itself an earlier phrase start
        d = dict(ord=o, n=n, z=len(st), z_prior=int(prior[o]["z"]), copies=int(cp.sum()),
                 fresh=int((~cp).sum()), ge64=int((ln >= 64).sum()), rd1=int((cp & (DIST[st] == 1)).sum()),
                 resume_w1=int((w[rrow] == 1).sum()), resume_retained=int(keep[rrow].sum()),
                 src_is_phrase_start=int(src_held.sum()), resumes=len(ends))
        d["match"] = d["z"] == d["z_prior"]
        print(json.dumps(d), flush=True)


if __name__ == "__main__":
    main()
