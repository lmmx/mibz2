"""R10 resume-acquisition-bound: build and fully verify fooling columns for resumes (Lemma F), including complete
block-sensitivity witnesses (one valid column per disjoint fooling depth of one copy).

For a copy (t, l, s) of the greedy LZ77 parse and a fooling depth d (count.py rule, maximality kept), L3 is L1 with
  swap 1 at (b_d, y), b_d = x_{t+d}, y = its cross-boundary neighbour (time(y) > t+d, T[time(y)..+l-d) = T[t+d..t+l)),
  swap 2 (repair) at a run boundary (a, a+1) with one row on the split cycle (old times [t+d, time(y))) and the other
  on the main cycle after the protected times (old times > time(y) + l - d), both away from swap 1.
Checks (all asserted): one LF cycle; same byte counts, n, p; T3[0, t+l) == T1[0, t+l); every row at a time
<= t+d-1 unchanged (so every row the RS-mem decoder holds, x_s and x_t included); the phrase is unchanged
(LPF3(t) == l, the source text unchanged); the resume x3_{t+l} != x1_{t+l}; T3 passes mibz2's RLE1 parse
(src/rle.rs:28-46). 'stable' instances also keep the maximal-run count and every run record except the touched ones
(index-addressed run tables agree outside them). The touched runs (by row) are reported; a bs witness for one copy is
a set of such columns whose touched row sets are pairwise disjoint.
usage: python3 fool.py ID PER_BLOCK > fool_ID.jsonl
"""
from __future__ import annotations

import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R6/mtf-window")
import blocks as B  # noqa: E402
import ct  # noqa: E402
from mw_fool import rle1_ok, runs_of  # noqa: E402

rng = np.random.default_rng(10101)


def psi_of(L):
    return np.argsort(L, kind="stable").astype(np.int64)


def orbit(psi, p, n):
    xs = np.empty(n, np.int64)
    x = p
    pl = psi.tolist()
    for t in range(n):
        xs[t] = x
        x = pl[x]
    return xs, x  # x == p iff single cycle through p of length n (with the visited check below)


def run_count_delta(L, a):
    n = len(L)
    lo, hi = max(a - 1, 0), min(a + 3, n)
    seg = L[lo:hi].copy()
    nr = lambda s: 1 + int(np.count_nonzero(s[1:] != s[:-1]))
    before = nr(seg)
    k = a - lo
    seg[k], seg[k + 1] = seg[k + 1], seg[k]
    return nr(seg) - before


def touched_rows(L, a):
    """rows of the maximal runs touched by swapping (a, a+1), with both outer neighbours (merges)"""
    st, ln = runs_of(L)
    rid = np.repeat(np.arange(len(st)), ln)
    rs = set()
    for x in (max(a - 1, 0), a, a + 1, min(a + 2, len(L) - 1)):
        j = rid[x]
        rs.update(range(int(st[j]), int(st[j] + ln[j])))
    return rs


def fooling_depths(b, T, sa, isa, L, head, tail, lcp, t, l, s):
    n = len(L)
    out = []
    for d in range(1, l + 1):
        bb = int(isa[t + d])
        for y in ((bb - 1) if head[bb] and bb >= 1 else None, (bb + 1) if tail[bb] and bb + 1 < n else None):
            if y is None:
                continue
            ty = int(sa[y]); rem = l - d
            if ty <= t + d or ty + rem >= n:
                continue
            if rem > 0 and (lcp[max(y, bb)] < rem or not np.array_equal(T[ty:ty + rem], T[t + d:t + l])):
                continue
            if int(T[ty + rem]) == int(T[s + l]):
                continue
            out.append((d, y, bb))
    return out


def build(b, L1, T1, sa, isa, p, t, l, s, d, y, bb, want_stable, bnd, tA, tB):
    n = len(L1)
    ty = int(sa[y]); rem = l - d
    lo, hi = t + d, ty
    prot_hi = ty + rem
    ok = (((tA >= lo) & (tA < hi) & (tB > prot_hi)) | ((tB >= lo) & (tB < hi) & (tA > prot_hi)))
    ok &= np.abs(bnd - min(y, bb)) > 2
    ok &= (bnd != p) & (bnd + 1 != p)
    cands = bnd[ok]
    rng.shuffle(cands)
    s1 = min(y, bb)
    if want_stable and run_count_delta(L1, s1) != 0:
        return None
    L2 = L1.copy()
    L2[s1], L2[s1 + 1] = L2[s1 + 1], L2[s1]
    for a in cands[:60].tolist():
        if want_stable and run_count_delta(L2, a) != 0:
            continue
        L3 = L2.copy()
        L3[a], L3[a + 1] = L3[a + 1], L3[a]
        psi3 = psi_of(L3)
        xs3, back = orbit(psi3, p, n)
        if back != p or len(np.unique(xs3)) != n:
            continue  # not a single cycle (should not happen by construction)
        F3 = np.sort(L3, kind="stable")
        T3 = F3[xs3]
        assert np.array_equal(np.bincount(L1, minlength=256), np.bincount(L3, minlength=256))
        assert np.array_equal(T3[:t + l], T1[:t + l]), "prefix"
        assert np.array_equal(xs3[:t + d], isa[:t + d]), "held rows"
        assert int(xs3[t + l]) != int(isa[t + l]), "resume"
        assert int(xs3[t + l]) == int(isa[ty + rem]), "resume = old row at time(y)+l-d"
        # phrase unchanged: no occurrence of T3[t..t+l] (l+1 bytes) starting before t
        f = T3[:t + l].tobytes().find(T3[t:t + l + 1].tobytes())
        assert f == -1 or f >= t, "phrase grew"
        assert int(T3[t + l]) != int(T3[s + l]), "maximality vs the source"
        if not rle1_ok(T3):
            continue
        stable = False
        st1, ln1 = runs_of(L1); st3, ln3 = runs_of(L3)
        if len(st1) == len(st3):
            dif = np.flatnonzero((st1 != st3) | (ln1 != ln3) | (L1[st1] != L3[st3]))
            stable = len(dif) <= 6
        trows = sorted(touched_rows(L1, s1) | touched_rows(L1, a))
        return dict(t=t, l=l, s=s, d=d, rem=rem, y=int(y), b_d=int(bb), repair=int(a), stable=bool(stable),
                    resume1=int(isa[t + l]), resume3=int(xs3[t + l]), resume_shift=int(xs3[t + l]) - int(isa[t + l]),
                    touched_runs_rows=[trows[0], trows[-1]], n_touched_rows=len(trows), touched=trows)
    return None


def main(bid, per):
    b = B.load(bid)
    n, p = b.n, b.p
    L1 = b.L.copy(); T1 = b.T; sa = b.sa.astype(np.int64); isa = b.isa()
    lcp = b.lcp.astype(np.int64)
    st, ln, _ = b.runs()
    head = np.zeros(n, bool); head[st] = True
    tail = np.zeros(n, bool); tail[st + ln - 1] = True
    LPF, SRC, _ = ct.lpf(b.sa, b.lcp)
    pst, pln = ct.greedy(LPF)
    cps = np.flatnonzero((LPF[pst] > 0) & (pst + pln < n))
    bnd = np.flatnonzero(L1[:-1] != L1[1:])
    tA = sa[bnd]; tB = sa[bnd + 1]
    # pick copies across length buckets; prefer long ones and deep fooling depths
    buckets = [(2, 4), (8, 16), (64, 1 << 40)]
    made = 0
    for (lo, hi) in buckets:
        cand = cps[(pln[cps] >= lo) & (pln[cps] < hi)]
        rng.shuffle(cand)
        got = 0
        for c in cand[:400].tolist():
            if got >= per:
                break
            t, l = int(pst[c]), int(pln[c]); s = int(SRC[t])
            fz = fooling_depths(b, T1, sa, isa, L1, head, tail, lcp, t, l, s)
            if not fz:
                continue
            # full bs witness: one column per depth, keep those with pairwise disjoint touched rows
            cols = []
            used = set()
            for (d, y, bb) in sorted(fz, key=lambda f: -(l - f[0])):
                r = build(b, L1, T1, sa, isa, p, t, l, s, d, y, bb, False, bnd, tA, tB)
                if r is None:
                    continue
                tr = set(r.pop("touched"))
                if tr & used:
                    continue
                used |= tr
                cols.append(r)
            if not cols:
                continue
            rs = build(b, L1, T1, sa, isa, p, t, l, s, fz[0][0], fz[0][1], fz[0][2], True, bnd, tA, tB)
            if rs is not None:
                rs.pop("touched")
            print(json.dumps(dict(id=bid, t=t, l=l, s=s, fooling_depths=len(fz), bs_witness=len(cols),
                                  max_rem=max(cc["rem"] for cc in cols), columns=cols, stable_instance=rs)), flush=True)
            got += 1; made += 1
    return made


if __name__ == "__main__":
    main(int(sys.argv[1]), int(sys.argv[2]))
