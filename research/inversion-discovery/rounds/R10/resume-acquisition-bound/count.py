"""R10 resume-acquisition-bound: per-copy fooling depths (block-sensitivity lower bound on resume probes in model
RS-mem), walk upper bound, co-travel resume rules, and psi^k piece counts P_k.

ANALYSIS ORACLES (counting only): T, sa, isa, lcp. Nothing here is a decoder.

Conventions (tools/blocks.py, verified): x_t = isa[t], x_0 = p, x_{t+1} = psi[x_t], T[t] = F[x_t], time(row y) = sa[y].
Parse: greedy LZ77 on the linear text (map/census-text ct.lpf + ct.greedy; nearest-in-rank source). A copy phrase
(t, l, s) has resume row q = x_{t+l} (when t + l < n).

Fooling depth (Type A, adjacent boundary swap; proof in resume-acquisition-bound.md, Lemma F):
  path row b_d = x_{t+d}, 1 <= d <= l; y = b_d - 1 if b_d heads its maximal L run, y = b_d + 1 if it ends it;
  conditions: time(y) > t + d (y not yet visited), T[time(y) .. time(y)+l-d) == T[t+d .. t+l) (text kept), and
  time(y) + l - d < n. Swap L[b_d] <-> L[y]: psi'' = (b_d y) o psi; the orbit is unchanged through time t+d-1, then
  follows y's old continuation, so the text prefix T[0, t+l) and every row at a time <= t+d-1 are unchanged while
  the resume becomes x_{time(y)+l-d} != x_{t+l}. One repair swap (counted on a sample here, built in fool.py) merges
  the split cycle away from the protected times.
  'max' variant also keeps the phrase maximal: T[time(y)+l-d] != T[s+l].
  'stable' variant (index-stable swap: the maximal-run count and every other run record are unchanged) requires the
  swap to be run-count neutral, so index-addressed run tables are unchanged outside the two touched runs.
bs_A = greedy count of fooling depths with pairwise disjoint touched runs (the two swapped rows' runs and both outer
neighbours; W = 0 cells).

usage: python3 count.py ID [ID ...] > counts.jsonl
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-text")
import blocks as B  # noqa: E402
import ct  # noqa: E402

LB = [1, 2, 4, 8, 16, 32, 64, 128, 1 << 40]  # length buckets [LB[i], LB[i+1])
KS = [1, 2, 4, 8, 16, 32, 64]
RHO = [0, 16, 256, 4096]  # radius (runs) of a local resume rule around the held rows x_s, x_t, x_{s+l}
rng = np.random.default_rng(1010)


def bucket(l):
    for i in range(len(LB) - 1):
        if LB[i] <= l < LB[i + 1]:
            return i
    return len(LB) - 2


def left_adj_depth(L, lf, cap=64):
    """lam[i] (i >= 1): length of the common LEFT context of rows i-1 and i, capped at cap.
    lam[i] = 0 if L[i-1] != L[i], else 1 + lam[LF(i)] (LF(i-1) + 1 = LF(i) for equal adjacent bytes).
    P_k = 1 + #{i >= 1 : lam[i] < k} = maximal translation pieces of LF^k (and of psi^k)."""
    n = len(L)
    eq = np.zeros(n, bool)
    eq[1:] = L[1:] == L[:-1]
    lam = np.zeros(n, np.int64)
    for _ in range(cap):
        nxt = np.where(eq, 1 + lam[lf], 0)
        nxt = np.minimum(nxt, cap)
        if np.array_equal(nxt, lam):
            break
        lam = nxt
    lam[0] = 0
    return lam


def run_count_delta(L, a):
    """change of the maximal-run count when L[a] and L[a+1] (distinct) are swapped"""
    n = len(L)
    lo, hi = max(a - 1, 0), min(a + 3, n)
    seg = L[lo:hi].copy()
    def nr(s):
        return 1 + int(np.count_nonzero(s[1:] != s[:-1]))
    before = nr(seg)
    k = a - lo
    seg[k], seg[k + 1] = seg[k + 1], seg[k]
    return nr(seg) - before


def analyse(bid, nsample=3000):
    t0 = time.time()
    b = B.load(bid)
    n, p = b.n, b.p
    T = b.T
    sa = b.sa.astype(np.int64)
    isa = b.isa()
    L = b.L
    lf = b.lf()
    st, ln, ch = b.runs()
    r = len(st)
    runid = np.repeat(np.arange(r), ln)
    head = np.zeros(n, bool); head[st] = True
    tail = np.zeros(n, bool); tail[st + ln - 1] = True
    C = b.C()
    cnt = np.bincount(L, minlength=256)
    psi = b.psi()
    # psi^k piece counts
    lam = left_adj_depth(L, lf, 64)
    Pk = {k: int(1 + np.count_nonzero(lam[1:] < k)) for k in KS}
    assert Pk[1] == r
    # parse
    LPF, SRC, _ = ct.lpf(b.sa, b.lcp)
    pst, pln = ct.greedy(LPF)
    iscp = LPF[pst] > 0
    z = len(pst)
    cps = np.flatnonzero(iscp & (pst + pln < n))
    nb = len(LB) - 1
    agg = dict(copies=np.zeros(nb, np.int64), bytes=np.zeros(nb, np.int64),
               foolA=np.zeros(nb, np.int64), foolA_max=np.zeros(nb, np.int64), foolA_stable=np.zeros(nb, np.int64),
               bsA=np.zeros(nb, np.int64), bsA_max=np.zeros(nb, np.int64), bsA_stable=np.zeros(nb, np.int64),
               any0=np.zeros(nb, np.int64), walk_runs=np.zeros(nb, np.int64), crossings=np.zeros(nb, np.int64),
               same_run_end=np.zeros(nb, np.int64), gap_rule=np.zeros(nb, np.int64), one_select_rule=np.zeros(nb, np.int64),
               adj_start=np.zeros(nb, np.int64), far4096=np.zeros(nb, np.int64), lam_lt_l=np.zeros(nb, np.int64),
               anc_inside=np.zeros(nb, np.int64), anc_tail=np.zeros(nb, np.int64), anc_tail_runs=np.zeros(nb, np.int64),
               anc_adj=np.zeros(nb, np.int64), anc_off_le4=np.zeros(nb, np.int64))
    agg_far = np.zeros(len(RHO), np.int64)
    hist_rem = np.zeros(7, np.int64)        # l - d of fooling depths (max variant): 0, 1, 2-3, 4-7, 8-15, 16-63, 64+
    pstart = np.zeros(n + 1, bool); pstart[pst] = True
    last_ps = np.maximum.accumulate(np.where(pstart[:n], np.arange(n), -1))  # last phrase start <= i
    hist_bs = np.zeros(12, np.int64)       # bsA (max variant) histogram 0..10, 11+
    hist_bs_stable = np.zeros(12, np.int64)
    samples = []                            # fooling instances for the repair-existence sample
    lcp = b.lcp.astype(np.int64)
    for c in cps.tolist():
        t = int(pst[c]); l = int(pln[c]); s = int(SRC[t])
        k = bucket(l)
        agg["copies"][k] += 1
        agg["bytes"][k] += l
        d = np.arange(1, l + 1)
        bd = isa[t + d]
        # walk upper bound: distinct L runs on the target path (select probes with a run cache)
        agg["walk_runs"][k] += len(np.unique(runid[bd]))
        ad = isa[s + d]
        agg["crossings"][k] += int(np.count_nonzero(runid[bd] != runid[ad]))
        q = int(isa[t + l]); qs = int(isa[s + l])
        xt = int(isa[t]); xs = int(isa[s])
        agg["adj_start"][k] += int(abs(xt - xs) == 1)
        agg["same_run_end"][k] += int(runid[q] == runid[qs])
        agg["gap_rule"][k] += int(q - qs == xt - xs)
        agg["far4096"][k] += int(abs(q - qs) > 4096)
        # one-select co-travel rule: q = select_c(rank_c(qs) + (x_t - x_s)), c = L[qs] (= T[s+l-1])
        cc = int(L[qs])
        rk = int(lf[qs] - C[cc]) + (xt - xs)
        agg["one_select_rule"][k] += int(0 <= rk < cnt[cc] and int(psi[C[cc] + rk]) == q)
        # left-adjacency of the resume: either neighbour with common left context < l
        lq = []
        if q >= 1:
            lq.append(lam[q])
        if q + 1 < n:
            lq.append(lam[q + 1])
        agg["lam_lt_l"][k] += int(min(lq) < l)
        # anchor + tail-walk rule: the last phrase start u* in [s, s+l) is a row the row-sparse decoder holds
        # (x_s itself is granted when s is not a phrase start); the target row at depth d* = u* - s shares the
        # remaining l - d* bytes with x_{u*}; cost >= offset probe + distinct runs on the target tail
        us = int(last_ps[s + l - 1])
        if us >= s:
            agg["anc_inside"][k] += 1
        else:
            us = s
        dst = us - s
        agg["anc_tail"][k] += l - dst
        agg["anc_tail_runs"][k] += len(np.unique(runid[bd[dst:]])) if l - dst > 0 else 0
        off = int(isa[t + dst]) - int(isa[us])
        agg["anc_adj"][k] += int(abs(off) == 1)
        agg["anc_off_le4"][k] += int(abs(off) <= 4)
        # fooling depths, Type A
        fz = []   # (d, y, maxkeep, stable)
        for dd, bb in zip(d.tolist(), bd.tolist()):
            for y in ((bb - 1) if head[bb] and bb >= 1 else None, (bb + 1) if tail[bb] and bb + 1 < n else None):
                if y is None:
                    continue
                ty = int(sa[y])
                rem = l - dd
                if ty <= t + dd or ty + rem >= n:
                    continue
                if rem > 0:
                    # adjacent rows: right lcp = lcp[max(y, bb)]; confirm with the text
                    if lcp[max(y, bb)] < rem:
                        continue
                    if not np.array_equal(T[ty:ty + rem], T[t + dd:t + l]):
                        continue
                mk = int(T[ty + rem]) != int(T[s + l])
                stab = run_count_delta(L, min(y, bb)) == 0
                fz.append((dd, y, bb, mk, stab))
        def greedy_disjoint(lst):
            used = set(); cnt = 0
            for (dd, y, bb, mk, stab) in lst:
                lo_, hi_ = min(y, bb), max(y, bb)
                # touched runs: the two swapped rows' runs and both outer neighbours (a moved width-1 byte can merge)
                ru = {int(runid[lo_]), int(runid[hi_]), int(runid[max(lo_ - 1, 0)]), int(runid[min(hi_ + 1, n - 1)])}
                if ru & used:
                    continue
                used.update(ru); cnt += 1
            return cnt
        # locality: run distance from the fooling touched runs to the runs of the held rows x_s, x_t and x_{s+l}
        kr = np.array([runid[xs], runid[xt], runid[qs]])
        fd = [int(np.min(np.abs(kr - runid[min(f[1], f[2])]))) for f in fz if f[3]]
        far = max(fd) if fd else -1
        for j, rho in enumerate(RHO):
            agg_far[j] += int(far > rho + 1)
        depths = set(f[0] for f in fz)
        depths_max = set(f[0] for f in fz if f[3])
        depths_st = set(f[0] for f in fz if f[3] and f[4])
        agg["foolA"][k] += len(depths)
        agg["foolA_max"][k] += len(depths_max)
        agg["foolA_stable"][k] += len(depths_st)
        bA = greedy_disjoint(fz)
        bAm = greedy_disjoint([f for f in fz if f[3]])
        bAs = greedy_disjoint([f for f in fz if f[3] and f[4]])
        agg["bsA"][k] += bA
        agg["bsA_max"][k] += bAm
        agg["bsA_stable"][k] += bAs
        agg["any0"][k] += int(bAm == 0)
        hist_bs[min(bAm, 11)] += 1
        hist_bs_stable[min(bAs, 11)] += 1
        for f in fz:
            if f[3]:
                rem = l - f[0]
                hist_rem[0 if rem == 0 else 1 if rem == 1 else 2 if rem < 4 else 3 if rem < 8 else 4 if rem < 16 else 5 if rem < 64 else 6] += 1
                samples.append((t, l, s, f[0], f[1], f[2], f[4]))
    # repair existence on a sample of fooling instances (max variant)
    bnd = np.flatnonzero(L[:-1] != L[1:])
    tA = sa[bnd]; tB = sa[bnd + 1]
    rep_ok = 0; rep_ok_stable = 0; rep_n = 0; rep_cands = []; phrase_ok = 0
    if samples:
        idx = rng.choice(len(samples), size=min(nsample, len(samples)), replace=False)
        for i in idx.tolist():
            t, l, s, dd, y, bb, stab = samples[i]
            ty = int(sa[y]); rem = l - dd
            lo, hi = t + dd, ty                     # split cycle: old times [t+d, time(y))
            prot_hi = ty + rem                       # new-orbit old times [time(y), time(y)+rem] protected
            inS_A = (tA >= lo) & (tA < hi); inS_B = (tB >= lo) & (tB < hi)
            inM_A = (tA > prot_hi); inM_B = (tB > prot_hi)
            ok = ((inS_A & inM_B) | (inS_B & inM_A)) & (bnd != bb) & (bnd + 1 != bb) & (bnd != y) & (bnd + 1 != y)
            ok &= np.abs(bnd - min(y, bb)) > 2
            cnt = int(np.count_nonzero(ok))
            # full phrase check (the decoder is given LPF(t) = l): T[t..t+l) + T[time(y)+l-d] must not occur before t
            pat = T[t:t + l].tobytes() + bytes([int(T[ty + rem])])
            fpos = T[:t + l].tobytes().find(pat)
            phrase_ok += int(fpos == -1 or fpos >= t)
            rep_n += 1
            rep_ok += int(cnt > 0)
            rep_cands.append(cnt)
    out = dict(id=bid, n=int(n), r=int(r), z=int(z), copies_resume=int(len(cps)), Pk=Pk,
               Pk_over_n={k: Pk[k] / n for k in KS}, Pk_over_r={k: Pk[k] / r for k in KS},
               agg={kk: v.tolist() for kk, v in agg.items()}, hist_bsA_max=hist_bs.tolist(),
               hist_bsA_stable=hist_bs_stable.tolist(), hist_rem=hist_rem.tolist(), far_fool={str(r_): int(v_) for r_, v_ in zip(RHO, agg_far)}, repair_sample=rep_n, repair_exists=rep_ok, phrase_kept=phrase_ok,
               repair_cands_median=float(np.median(rep_cands)) if rep_cands else None,
               repair_cands_min=int(min(rep_cands)) if rep_cands else None, secs=round(time.time() - t0, 1))
    return out


if __name__ == "__main__":
    for a in sys.argv[1:]:
        print(json.dumps(analyse(int(a))), flush=True)
