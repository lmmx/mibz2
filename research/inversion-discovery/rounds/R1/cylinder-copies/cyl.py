"""R1 cylinder-copies: cylinder counts and copy fractions of psiR^k in several coordinates.

ANALYSIS ONLY (sa, lcp, T are oracles; nothing here is a decoder).  Build-free, numpy.

Conventions = map/census-tour/census.py (verified there on 233/233 blocks):
  R = Open's retained rows (maximal L runs of width <= 16, plus p); D-rank a in [0, m) = row order on R.
  Tour: visit j at row z_j (z_0 = p, t_0 = 0), word W(z_j) = T[t_j .. t_{j+1}), l_j = |W|.
  psiR (D-rank -> D-rank) forward first return.  qrank (I-rank) = order of R by (L byte, row).
  Word equality of D-ranks a < a': l equal and min lcp over (R[a], R[a']] >= l.

Cylinder families (a "pair" (u, u+1) of adjacent domain coordinates is unbroken at level k iff the
k-step map is a translation on {u, u+1} AND the k visits from u and u+1 emit equal words step by step):
  D   : domain D, range D (R-rank order).  tw_k[a] = tw_{k-1}[a] & twin1[psiR^{k-1}(a)].
  LL  : D cut at 16-entry lines of the u32 link array (rows a, a+1 with (a+1) % 16 != 0 at every step);
        the cheapest dynamic-extent design (extent computed from the line already loaded).
  DI  : domain D, range I (mixed, Open's band coordinates): first k-1 steps D-twins, last step a
        G-twin (I-consecutive targets).  k = 1 gives maximal bands.  Resume needs one Q lookup.
  II  : domain I, range I (queue coordinates): psiI = qrank o psiR o qrank^-1, word equality via RMQ.
Copy counts at k-aligned tour steps j = 0, k, 2k, ...: a step is a HIT when an earlier aligned step
visited the same cylinder (its record exists, its k-step output is complete since j' + k <= j).
  all : sources anywhere earlier in tour time (single-lane / time-ordered model; upper bound)
  seg : source in the same anchor segment (Open's 96 D-rank anchors (p + i*m//96) mod m; a lane
        walks a segment in tour order, so a byte copy from its own segment is safe without time
        knowledge).
CLASS bound: k-visit output equality as word-id k-grams (any coordinate's cylinders refine it).
ADAPTIVE (D cylinders, levels 1..K): c(j) = max k with a complete earlier source in x_j's
k-cylinder (earliest member time f, f + k <= j; monotone in k, asserted).  Greedy parses:
  every-visit decisions (twin-like probing, upper bound) and decisions only after a copy or after
  k0 chased visits.
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

KS = (1, 2, 3, 4, 5, 6, 7, 8)
KMAX_ADAPT = 64


class RMQ:
    def __init__(self, a):
        self.t = [np.asarray(a, np.int64)]
        k = 1
        while 2 * k <= len(a):
            p = self.t[-1]
            self.t.append(np.minimum(p[:-k], p[k:]))
            k *= 2

    def q(self, i, j):  # inclusive [i, j], arrays, i <= j
        ln = j - i + 1
        lv = np.floor(np.log2(ln)).astype(np.int64)
        out = np.empty(len(i), np.int64)
        for v in np.unique(lv):
            s = lv == v
            t = self.t[v]
            out[s] = np.minimum(t[i[s]], t[j[s] - (1 << v) + 1])
        return out


def first_time_of_cylinders(unbroken, tof):
    """unbroken: bool (len M-1) pair flags in some domain order; tof: time of each domain slot.
    returns pid (cylinder id per slot), first (earliest time per cylinder), count"""
    pid = np.concatenate(([0], np.cumsum(~unbroken)))
    starts = np.flatnonzero(np.concatenate(([True], ~unbroken)))
    first = np.minimum.reduceat(tof, starts)
    return pid, first, len(starts)


def aligned_hits(pid_by_time, k, Lk_t, seg_of_time):
    """pid_by_time[j] = cylinder id of the row visited at time j.  aligned steps j = 0, k, 2k, ..."""
    m = len(pid_by_time)
    js = np.arange(0, m, k)
    ids = pid_by_time[js]
    # all: hit iff an earlier aligned step had the same id
    _, first = np.unique(ids, return_index=True)
    hit = np.ones(len(js), bool)
    hit[first] = False
    # seg: hit iff an earlier aligned step in the same segment had the same id
    key = seg_of_time[js].astype(np.int64) * (int(ids.max()) + 1) + ids
    _, first_s = np.unique(key, return_index=True)
    hit_s = np.ones(len(js), bool)
    hit_s[first_s] = False
    bytes_ = Lk_t[js]
    return dict(aligned=int(len(js)), hits=int(hit.sum()), hit_bytes=int(bytes_[hit].sum()),
                hits_seg=int(hit_s.sum()), hit_bytes_seg=int(bytes_[hit_s].sum()),
                distinct_visited=int(len(first)))


def greedy(cj, ell_t, theta, k0):
    """greedy parse along the tour.  cj[j] = longest complete-source copy at j (visits).
    k0 = 1: a decision (lookup) at every chased visit; k0 > 1: decisions only after a copy or after
    k0 chased visits.  returns counts."""
    m = len(cj)
    cum = np.concatenate(([0], np.cumsum(ell_t)))
    j = 0
    copies = copied_visits = copied_bytes = chased = decisions = 0
    lens = []
    cjl = cj.tolist()
    while j < m:
        decisions += 1
        c = cjl[j]
        if c >= theta:
            c = min(c, m - j)
            copies += 1
            copied_visits += c
            copied_bytes += int(cum[j + c] - cum[j])
            lens.append(c)
            j += c
        else:
            s = min(k0, m - j)
            chased += s
            j += s
    lens = np.asarray(lens) if lens else np.zeros(1, np.int64)
    return dict(decisions=decisions, copies=copies, copied_visits=copied_visits, copied_bytes=copied_bytes,
                chased=chased, mean_copy_visits=float(lens.mean()), p50=float(np.median(lens)),
                p90=float(np.percentile(lens, 90)), max=int(lens.max()))


def run(i, adapt=True):
    T0 = time.time()
    b = B.load(i)
    n = b.n
    mask = b.open_retained()
    R = np.flatnonzero(mask)
    m = len(R)
    rank_of = np.full(n, -1, np.int64)
    rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask)
    assert tt[0] == 0 and tr[0] == b.p
    trk = rank_of[tr]                       # D-rank visited at time j
    jof = np.empty(m, np.int64)
    jof[trk] = np.arange(m)                 # time of D-rank a
    ell = tl[jof]                           # word length by D-rank
    psiR = trk[(jof + 1) % m]               # D-rank -> D-rank
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)
    assert len(lcpR) == m - 1
    Lr = b.L[R]
    out = dict(id=i, n=n, m=m)

    # ---- base pair predicates in D
    eqw = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1])
    twin1 = eqw & (psiR[1:] == psiR[:-1] + 1)
    lineok = (np.arange(1, m) % 16) != 0            # pair (a, a+1) inside one 16-entry line
    twinL = twin1 & lineok
    order = np.lexsort((R, Lr))                     # I-rank -> D-rank
    qrank = np.empty(m, np.int64)
    qrank[order] = np.arange(m)
    qn = qrank[psiR]
    gt = eqw & (qn[1:] == qn[:-1] + 1)              # band (G) twin, D domain, I range

    # ---- I->I predicates
    psiI = qrank[psiR[order]]                       # I-rank -> I-rank
    a0, a1 = order[:-1], order[1:]
    lo, hi = np.minimum(a0, a1), np.maximum(a0, a1)
    rmq = RMQ(lcpR)
    lcpI = rmq.q(lo, hi - 1)
    eqwI = (ell[a0] == ell[a1]) & (lcpI >= ell[a0])
    twinI = eqwI & (psiI[1:] == psiI[:-1] + 1)
    jofI = jof[order]                               # time of I-rank i

    # ---- segments (Open's 96 anchors at D-ranks (mark + i*m//96) mod m; mark = D-rank of p)
    mark = int(rank_of[b.p])
    anchors = np.unique((mark + (np.arange(96) * m) // 96) % m) if m >= 96 else np.array([mark])
    at = np.sort(jof[anchors])
    seg_of_time = np.searchsorted(at, np.arange(m), side="right") - 1
    seg_of_time[seg_of_time < 0] = len(at) - 1      # before the first anchor time (time 0 is p = mark)

    cum = np.concatenate(([0], np.cumsum(np.tile(tl, 2))))

    # ---- word ids (exact) for the class bound
    o = np.lexsort((np.arange(m), ell))
    l_o = ell[o]
    newid = np.ones(m, bool)
    same_l = np.flatnonzero(l_o[1:] == l_o[:-1])
    rr = np.zeros(m - 1, bool)
    if len(same_l):
        mnl = rmq.q(o[:-1][same_l], o[1:][same_l] - 1)
        rr[same_l] = mnl >= l_o[1:][same_l]
    newid[1:] = ~rr
    wid = np.empty(m, np.int64)
    wid[o] = np.cumsum(newid) - 1
    wseq = wid[trk]                                 # word id along the tour
    out["distinct_words"] = int(wid.max() + 1)

    fam = {}
    tw = dict(D=twin1.copy(), LL=twinL.copy(), II=twinI.copy())
    img = dict(D=psiR.copy(), II=psiI.copy())       # psi^k images (LL shares D's)
    twD_prev = np.ones(m - 1, bool)                 # tw_{k-1} for DI
    imgD_prev = np.arange(m)                        # psiR^{k-1}
    kg = np.unique(wseq, return_inverse=True)[1].astype(np.int64)   # class ids of 1-grams
    kgram = kg.copy()
    span = 1
    for k in range(1, max(KS) + 1):
        if k > 1:
            # D and LL
            idx = img["D"][:-1]
            ok = idx < m - 1
            for name, base in (("D", twin1), ("LL", twinL)):
                nw = np.zeros(m - 1, bool)
                sel = tw[name] & ok
                nw[sel] = base[idx[sel]]
                tw[name] = nw
            img["D"] = psiR[img["D"]]
            # II
            idx = img["II"][:-1]
            ok = idx < m - 1
            nw = np.zeros(m - 1, bool)
            sel = tw["II"] & ok
            nw[sel] = twinI[idx[sel]]
            tw["II"] = nw
            img["II"] = psiI[img["II"]]
        # DI at level k: tw_{k-1}(D) and band twin at step k
        idx = imgD_prev[:-1]
        ok = idx < m - 1
        twDI = np.zeros(m - 1, bool)
        sel = twD_prev & ok
        twDI[sel] = gt[idx[sel]]
        # class k-grams (exact word-id k-grams along the tour, cyclic)
        if k > 1:
            nxt = np.roll(kg, -(k - 1))
            kgram = np.unique(kgram * (int(kg.max()) + 1) + nxt, return_inverse=True)[1].astype(np.int64)
        if k in KS:
            Lk_t = cum[np.arange(m) + k] - cum[np.arange(m)]
            res = {}
            for name, unb, tof, dom in (("D", tw["D"], jof, "D"), ("LL", tw["LL"], jof, "D"),
                                         ("DI", twDI, jof, "D"), ("II", tw["II"], jofI, "I")):
                pid, first, cnt = first_time_of_cylinders(unb, tof)
                if dom == "D":
                    pid_t = pid[trk]
                else:
                    pid_t = pid[qrank[trk]]
                r = aligned_hits(pid_t, k, Lk_t, seg_of_time)
                r["cylinders"] = cnt
                res[name] = r
            # class bound
            r = aligned_hits(kgram, k, Lk_t, seg_of_time)
            r["cylinders"] = int(kgram.max() + 1)
            # class bound with any earlier complete occurrence (not just aligned)
            js = np.arange(0, m, k)
            firstocc = np.full(int(kgram.max()) + 1, m + 1, np.int64)
            np.minimum.at(firstocc, kgram, np.arange(m))
            anyhit = firstocc[kgram[js]] + k <= js
            r["hits_any_earlier"] = int(anyhit.sum())
            r["hit_bytes_any_earlier"] = int(Lk_t[js][anyhit].sum())
            res["CLASS"] = r
            fam[k] = res
        twD_prev = tw["D"].copy() if k >= 1 else twD_prev
        imgD_prev = img["D"].copy()
        if k == 1:
            twD_prev = twin1.copy()
            imgD_prev = psiR.copy()
    out["fam"] = fam

    # ---- adaptive (D cylinders), levels 1..KMAX
    if adapt:
        cj = np.zeros(m, np.int64)
        prev_ok = np.ones(m, bool)
        twk = twin1.copy()
        imk = psiR.copy()
        mono_viol = 0
        cjLL = np.zeros(m, np.int64)
        prevLL = np.ones(m, bool)
        twkL = twinL.copy()
        jt = np.arange(m)
        for k in range(1, KMAX_ADAPT + 1):
            if k > 1:
                idx = imk[:-1]
                okk = idx < m - 1
                for which in ("D", "LL"):
                    base = twin1 if which == "D" else twinL
                    cur = twk if which == "D" else twkL
                    nw = np.zeros(m - 1, bool)
                    sel = cur & okk
                    nw[sel] = base[idx[sel]]
                    if which == "D":
                        twk = nw
                    else:
                        twkL = nw
                imk = psiR[imk]
            for which in ("D", "LL"):
                cur = twk if which == "D" else twkL
                pid, first, _ = first_time_of_cylinders(cur, jof)
                okj = first[pid[trk]] + k <= jt
                if which == "D":
                    mono_viol += int((okj & ~prev_ok).sum())
                    cj += okj
                    prev_ok = okj
                else:
                    mono_viol += int((okj & ~prevLL).sum())
                    cjLL += okj
                    prevLL = okj
        out["adapt_monotone_violations"] = mono_viol
        ad = {}
        for name, c in (("D", cj), ("LL", cjLL)):
            for theta in (2, 3, 4):
                for k0 in (1, 2, 4, 8):
                    ad[f"{name}_theta{theta}_k0{k0}"] = greedy(c, tl, theta, k0)
            ad[f"{name}_cj_hist"] = np.bincount(np.minimum(c, KMAX_ADAPT), minlength=KMAX_ADAPT + 1).tolist()
        out["adaptive"] = ad
    out["secs"] = round(time.time() - T0, 2)
    return out


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1].split(",")]
    dst = sys.argv[2]
    adapt = "--noadapt" not in sys.argv
    with open(dst, "a") as f:
        for i in ids:
            r = run(i, adapt)
            f.write(json.dumps(r) + "\n")
            f.flush()
            print(i, r["m"], r["secs"], flush=True)
