"""Tour-side structural census of Open's first-return tour (map part "census-tour").

ANALYSIS ONLY: uses the oracle captures (sa, lcp, T) to *measure* structure; nothing here is a decoder.

Definitions (our convention, tools/blocks.py):
  R = Open's retained rows (maximal L runs of width <= 16, plus the primary row p).
  R-order = row order restricted to R; rank a in [0, m).
  Tour = R sorted by time t = sa[z]; visit j at row z_j, word W(z_j) = T[t_j .. t_{j+1}) (cyclic; t_0 = 0
  because p is retained and sa[p] = 0), length l_j = t_{j+1} - t_j.  psiR(z_j) = z_{j+1} (forward
  first return).  The word's last byte is L[z_{j+1}] (the bucket byte of the target).
  lcpR[a] = LCP of rotations at R-ranks a, a+1 = min(lcp[R[a]+1 .. R[a+1]]).
  Word equality of R-ranks a, a': l equal and LCP >= l.
  twin1[a] (pieces of psiR in R-order): psiR(a+1) = psiR(a) + 1 (R-ranks) and W(a) = W(a+1).
  P_k (cylinders of psiR^k): pairs (a, a+1) unbroken iff twin1 holds at every step j < k of the pair's
  orbit; P_k = m - #unbroken (linear R-order, m - 1 pairs).  Variant "out": psiR^k(a+1) = psiR^k(a) + 1
  and equal k-visit output (concatenated words), intermediate boundaries free.
  Maximal bands: runs of R-consecutive a, a+1 with W equal and qrank(psiR(a+1)) = qrank(psiR(a)) + 1,
  qrank = order of R by (L byte, row) = Open's per-byte thin-queue order = order of LF(R) in F.
  Census (twins.rs) convention: word shifted one byte back: T[t-1 .. t'-1) = L[z] + W(z)[:-1].
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402


# ---------------------------------------------------------------- helpers
def runs_of_true(x: np.ndarray):
    """start indices and lengths of maximal runs of True in a 1-D bool array (linear)"""
    if len(x) == 0:
        return np.zeros(0, np.int64), np.zeros(0, np.int64)
    d = np.diff(np.concatenate(([0], x.astype(np.int8), [0])))
    s = np.flatnonzero(d == 1)
    e = np.flatnonzero(d == -1)
    return s, e - s


def qstats(v):
    v = np.asarray(v)
    if len(v) == 0:
        return {}
    return dict(
        n=int(len(v)), mean=float(v.mean()), p50=float(np.percentile(v, 50)), p90=float(np.percentile(v, 90)),
        p99=float(np.percentile(v, 99)), max=int(v.max()),
    )


class RMQ:
    """sparse-table range minimum, inclusive [i, j]"""

    def __init__(self, a):
        self.t = [np.asarray(a, np.int64)]
        k = 1
        while 2 * k <= len(a):
            p = self.t[-1]
            self.t.append(np.minimum(p[:-k], p[k:]))
            k *= 2

    def q(self, i, j):  # arrays, i <= j
        ln = j - i + 1
        lv = np.floor(np.log2(ln)).astype(np.int64)
        out = np.empty(len(i), np.int64)
        for v in np.unique(lv):
            s = lv == v
            t = self.t[v]
            out[s] = np.minimum(t[i[s]], t[j[s] - (1 << v) + 1])
        return out


# ---------------------------------------------------------------- LZ77 on sequences
def suffix_array(s: np.ndarray):
    n = len(s)
    rank = np.unique(s, return_inverse=True)[1].astype(np.int64)
    k = 1
    while True:
        r2 = np.full(n, -1, np.int64)
        r2[: n - k] = rank[k:]
        sa = np.lexsort((r2, rank))
        a, b = rank[sa], r2[sa]
        diff = np.empty(n, bool)
        diff[0] = True
        diff[1:] = (a[1:] != a[:-1]) | (b[1:] != b[:-1])
        nr = np.empty(n, np.int64)
        nr[sa] = np.cumsum(diff) - 1
        rank = nr
        if diff.all() or k >= n:
            return sa, rank
        k *= 2


def kasai(s, sa, rank):
    n = len(s)
    sl, sal, rl = s.tolist(), sa.tolist(), rank.tolist()
    lcp = [0] * n
    h = 0
    for i in range(n):
        r = rl[i]
        if r > 0:
            j = sal[r - 1]
            while i + h < n and j + h < n and sl[i + h] == sl[j + h]:
                h += 1
            lcp[r] = h
            if h:
                h -= 1
        else:
            h = 0
    return lcp


def lpf(sa, lcp, cap=None):
    """longest previous factor from SA (positions) and LCP (lcp[k] = LCP(sa[k-1], sa[k])), exact"""
    n = len(sa)
    sal = sa.tolist() if hasattr(sa, "tolist") else sa
    lc = lcp.tolist() if hasattr(lcp, "tolist") else lcp
    best = [0] * n
    # left to right: PSV
    st, M = [], []
    for k in range(n):
        cur = lc[k] if k > 0 else 0
        v = sal[k]
        while st and sal[st[-1]] > v:
            st.pop()
            M.pop()
            if st:
                cur = min(M[-1], cur)
        if st:
            best[v] = cur
            M[-1] = cur
        st.append(k)
        M.append(0)
    # right to left: NSV
    st, M = [], []
    for k in range(n - 1, -1, -1):
        cur = lc[k + 1] if k + 1 < n else 0
        v = sal[k]
        while st and sal[st[-1]] > v:
            st.pop()
            M.pop()
            if st:
                cur = min(M[-1], cur)
        if st:
            if cur > best[v]:
                best[v] = cur
            M[-1] = cur
        st.append(k)
        M.append(0)
    if cap is not None:
        best = [min(b, cap - i) for i, b in enumerate(best)]
    return best


def lz77(best):
    n = len(best)
    i, z, starts = 0, 0, []
    while i < n:
        starts.append(i)
        i += max(1, best[i])
        z += 1
    return z, starts


def lz_of_seq(s):
    sa, rank = suffix_array(np.asarray(s, np.int64))
    lc = kasai(s, sa, rank)
    z, starts = lz77(lpf(sa, lc))
    return z, starts


# ---------------------------------------------------------------- the census of one block
def census(i, do_lz=True, ks=(1, 2, 3, 4, 5, 6, 7, 8, 16, 32, 64), ds=(1, 2, 4, 8, 16)):
    T0 = time.time()
    b = B.load(i)
    n = b.n
    out = dict(id=i, n=n)
    mask = b.open_retained()
    R = np.flatnonzero(mask)
    m = len(R)
    out["m"] = m
    rank_of = np.full(n, -1, np.int64)
    rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask)
    assert tt[0] == 0 and tr[0] == b.p
    trk = rank_of[tr]  # R-rank of visit j
    jof = np.empty(m, np.int64)
    jof[trk] = np.arange(m)
    ell = tl[jof]  # word length by R-rank
    psiR = trk[(jof + 1) % m]  # R-rank of forward first return
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)  # length m-1
    assert len(lcpR) == m - 1
    Lr = b.L[R]

    # ---- 1. visit word-length classes and literal streaks
    lit = tl == 1
    inl = (tl >= 2) & (tl <= 16)
    lng = tl > 16
    out["visits"] = dict(
        literal=int(lit.sum()), inline=int(inl.sum()), long=int(lng.sum()),
        bytes_literal=int(tl[lit].sum()), bytes_inline=int(tl[inl].sum()), bytes_long=int(tl[lng].sum()),
    )
    h = np.bincount(np.minimum(tl, 65), minlength=66)
    out["len_hist_1_64_65plus"] = h[1:].tolist()
    s_, l_ = runs_of_true(lit)
    out["literal_streaks"] = dict(count=int(len(l_)), **{k: v for k, v in qstats(l_).items() if k != "n"})
    out["literal_streak_hist_log2"] = np.bincount(np.floor(np.log2(l_)).astype(int), minlength=12).tolist()
    # visits carried in streaks of length >= s
    out["literal_in_streak_ge"] = {str(s): int(l_[l_ >= s].sum()) for s in (1, 2, 4, 8, 16, 32, 64, 128)}
    # non-literal streaks (runs of visits with l >= 2)
    s2, l2 = runs_of_true(~lit)
    out["nonliteral_streaks"] = dict(count=int(len(l2)), **{k: v for k, v in qstats(l2).items() if k != "n"})
    # literal adjacency within F-bucket in R-order (Open's psi_m_strictMono_on_literal_bucket population)
    litR = ell == 1
    F_R = b.T[(b.sa[R]).astype(np.int64)]  # F byte of retained row = T[sa]
    adjlit = litR[:-1] & litR[1:] & (F_R[:-1] == F_R[1:])
    out["adjacent_literal_pairs_same_Fbucket_Rorder"] = int(adjlit.sum())
    # strictly increasing psiR over literal rows of one F bucket (consecutive literal rows of that bucket)
    li = np.flatnonzero(litR)
    same = F_R[li[:-1]] == F_R[li[1:]]
    out["literal_bucket_consecutive_pairs"] = int(same.sum())
    out["literal_bucket_descents"] = int((psiR[li[1:]][same] <= psiR[li[:-1]][same]).sum())
    out["literal_bucket_step_plus1"] = int((psiR[li[1:]][same] == psiR[li[:-1]][same] + 1).sum())

    # ---- 2. twins (pieces of psiR in R-order), both conventions
    eqw = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1])
    cons = psiR[1:] == psiR[:-1] + 1
    twin1 = eqw & cons
    eqc = (ell[:-1] == ell[1:]) & (Lr[:-1] == Lr[1:]) & (lcpR >= ell[:-1] - 1)
    twinc = eqc & cons
    out["pairs"] = m - 1
    out["twin_breaks_ours"] = int((m - 1) - twin1.sum())
    out["twin_breaks_census_conv"] = int((m - 1) - twinc.sum())
    out["breaks_by_cause"] = dict(
        word_differs=int((~eqw).sum()), target_not_consecutive=int((~cons).sum()),
        both=int((~eqw & ~cons).sum()), word_equal_target_split=int((eqw & ~cons).sum()),
        target_consec_word_differs=int((~eqw & cons).sum()),
    )

    # ---- 3. maximal bands (Open's band definition, coalesced)
    order = np.lexsort((R, Lr))
    qrank = np.empty(m, np.int64)
    qrank[order] = np.arange(m)
    qn = qrank[psiR]
    band_un = eqw & (qn[1:] == qn[:-1] + 1)
    nb = int(m - band_un.sum())
    out["maximal_bands"] = nb
    bid = np.concatenate(([0], np.cumsum(~band_un)))
    bw = np.bincount(bid)
    out["band_width"] = qstats(bw)
    out["band_literal"] = int((np.bincount(bid, weights=(ell == 1)) > 0).sum())
    out["rows_in_literal_bands"] = int((ell == 1).sum())
    # pieces (twin runs) per band, i.e. how a band shatters in R-order targets
    pid1 = np.concatenate(([0], np.cumsum(~twin1)))
    out["pieces_P1"] = int(pid1[-1] + 1)
    pw = np.bincount(pid1)
    out["piece_width"] = qstats(pw)
    out["piece_width_hist"] = np.bincount(np.minimum(pw, 17), minlength=18)[1:].tolist()

    # ---- 4. P_k cylinders (all intermediate steps twin) and "output" variant
    cum = np.concatenate(([0], np.cumsum(np.tile(tl, 2))))
    tw = twin1.copy()
    img = psiR.copy()
    Pk, Pk_out, aligned = {}, {}, {}
    kmax = max(ks)
    for k in range(1, kmax + 1):
        if k > 1:
            idx = img[:-1]
            ok = tw & (idx < m - 1)
            nw = np.zeros_like(tw)
            nw[ok] = twin1[idx[ok]]
            tw = nw
            img = psiR[img]
        if k in ks:
            Pk[k] = int(m - tw.sum())
            # output variant
            Lk_t = cum[np.arange(m) + k] - cum[np.arange(m)]
            Lk = Lk_t[jof]
            psik = trk[(jof + k) % m]
            uo = (psik[1:] == psik[:-1] + 1) & (Lk[:-1] == Lk[1:]) & (lcpR >= Lk[:-1])
            Pk_out[k] = int(m - uo.sum())
            # non-first visits of k-cylinders at k-aligned tour steps
            pid = np.concatenate(([0], np.cumsum(~tw)))
            js = np.arange(0, m, k)
            ids = pid[trk[js]]
            _, first = np.unique(ids, return_index=True)
            nf = np.ones(len(js), bool)
            nf[first] = False
            # same for the output variant
            pido = np.concatenate(([0], np.cumsum(~uo)))
            idso = pido[trk[js]]
            _, firsto = np.unique(idso, return_index=True)
            nfo = np.ones(len(js), bool)
            nfo[firsto] = False
            aligned[k] = dict(
                aligned_steps=int(len(js)), nonfirst=int(nf.sum()), nonfirst_visits=int(k * nf.sum()),
                nonfirst_bytes=int(Lk_t[js][nf].sum()), distinct_cyl_visited=int(len(first)),
                nonfirst_out=int(nfo.sum()), nonfirst_bytes_out=int(Lk_t[js][nfo].sum()),
            )
    out["P_k"] = Pk
    out["P_k_out"] = Pk_out
    out["aligned_nonfirst"] = aligned

    # ---- 5. co-travel at rank offset d
    rmq = RMQ(lcpR)
    cot = {}
    for d in ds:
        a = np.arange(m - d)
        mn = rmq.q(a, a + d - 1)  # LCP(rot R[a], rot R[a+d])
        Dd = (psiR[d:] == psiR[:-d] + d) & (ell[:-d] == ell[d:]) & (mn >= ell[:-d])
        Dt = np.zeros(m, bool)
        v = trk < m - d
        Dt[v] = Dd[trk[v]]
        s, l = runs_of_true(Dt)
        # co-travel from each step j: visits remaining in its run; bytes likewise
        co_v = np.zeros(m, np.int64)
        co_b = np.zeros(m, np.int64)
        if len(s):
            e = s + l
            # for j in run [s, e): co_v = e - j, co_b = cum[e] - cum[j]
            runid = np.repeat(np.arange(len(s)), l)
            js = np.concatenate([np.arange(x, y) for x, y in zip(s, e)]) if len(s) < 0 else None
            js = np.flatnonzero(Dt)
            co_v[js] = e[runid] - js
            co_b[js] = cum[e[runid]] - cum[js]
        cot[d] = dict(
            step_frac=float(Dt.mean()), runs=int(len(s)), run_len=qstats(l) if len(l) else {},
            run_bytes=qstats(cum[s + l] - cum[s]) if len(l) else {},
            mean_co_visits=float(co_v.mean()), mean_co_bytes=float(co_b.mean()),
            visits_in_runs_ge2=int(l[l >= 2].sum()), visits_in_runs_ge4=int(l[l >= 4].sum()),
            visits_in_runs_ge8=int(l[l >= 8].sum()),
            lcp_bytes=dict(p50=float(np.median(mn)), mean_capped_1e4=float(np.minimum(mn, 10000).mean()),
                           frac_ge_word=float((mn >= ell[:-d]).mean()),
                           frac_ge_64=float((mn >= 64).mean()), frac_ge_256=float((mn >= 256).mean())),
        )
    out["cotravel"] = cot

    # ---- 6. itinerary: word ids, band ids, piece ids; k-gram complexity; LZ77
    # exact word ids: visits of equal length l sorted by R-rank, new word when LCP over the gap < l
    o = np.lexsort((np.arange(m), ell))  # by (l, rank)
    l_o = ell[o]
    newid = np.ones(m, bool)
    same_l = l_o[1:] == l_o[:-1]
    a0, a1 = o[:-1], o[1:]  # ranks, a0 < a1 when same l
    rr = np.zeros(m - 1, bool)
    sl = np.flatnonzero(same_l)
    if len(sl):
        mnl = rmq.q(a0[sl], a1[sl] - 1)
        rr[sl] = mnl >= l_o[1:][sl]
    newid[1:] = ~rr
    wid_o = np.cumsum(newid) - 1
    wid = np.empty(m, np.int64)
    wid[o] = wid_o
    out["distinct_words"] = int(wid.max() + 1)
    out["distinct_words_by_class"] = dict(
        literal=int(len(np.unique(wid[ell == 1]))), inline=int(len(np.unique(wid[(ell >= 2) & (ell <= 16)]))),
        long=int(len(np.unique(wid[ell > 16]))),
    )
    it = dict(word=wid[trk], band=bid[trk], piece=pid1[trk])
    comp = {}
    for name, seq in it.items():
        c = {}
        for k in (1, 2, 4, 8):
            if k == 1:
                c[k] = int(len(np.unique(seq)))
            else:
                # distinct k-grams (cyclic) via rolling exact tuple ids
                g = seq.copy()
                cur = np.unique(seq, return_inverse=True)[1].astype(np.int64)
                acc = cur
                span = 1
                while span < k:
                    sh = np.roll(acc, -span)
                    acc = np.unique(acc * (acc.max() + 1) + sh, return_inverse=True)[1].astype(np.int64)
                    span *= 2
                c[k] = int(acc.max() + 1)
        comp[name] = c
    out["kgram_distinct"] = comp
    # band-run structure along the tour: consecutive visits in the same band
    out["tour_same_band_consecutive"] = int((it["band"][1:] == it["band"][:-1]).sum())
    if do_lz:
        lzr = {}
        for name, seq in it.items():
            z, starts = lz_of_seq(seq)
            starts = np.asarray(starts)
            ph = np.diff(np.append(starts, m))
            byt = cum[starts + ph] - cum[starts]
            lzr[name] = dict(phrases=z, visits_per_phrase=m / z, bytes_per_phrase=float(byt.mean()),
                             phrase_visits=qstats(ph), literal_phrases=int((ph == 1).sum()))
        # text LZ77 (pre-RLE1 T, the block text) from oracle sa/lcp (rotation order, capped at n - i)
        sa = b.sa.astype(np.int64)
        best = lpf(sa, lcp, cap=n)
        zt, st_ = lz77(best)
        st_ = np.asarray(st_)
        # visit containing each phrase start
        vis_of = np.searchsorted(tt, st_, side="right") - 1
        lzr["text"] = dict(phrases=zt, bytes_per_phrase=n / zt, visits_per_phrase=m / zt,
                           visits_with_phrase_start=int(len(np.unique(vis_of))),
                           phrase_starts_at_visit_start=int(np.isin(st_, tt).sum()))
        out["lz77"] = lzr
    out["secs"] = round(time.time() - T0, 2)
    return out


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1].split(",")]
    lz = "--nolz" not in sys.argv
    dst = sys.argv[2] if len(sys.argv) > 2 and not sys.argv[2].startswith("--") else None
    res = []
    for i in ids:
        r = census(i, do_lz=lz)
        res.append(r)
        print(json.dumps(r), flush=True)
    if dst:
        with open(dst, "w") as f:
            json.dump(res, f)
