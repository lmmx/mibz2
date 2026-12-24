"""Follow-up census items on sample blocks (analysis only; sa/lcp/T are oracles).

1. Psi_R = Q o G decomposition: G = R-rank -> queue rank (rigid on maximal bands), Q = queue rank ->
   R-rank (the per-byte thin-queue order; rigid on runs of q-consecutive thin rows that are R-adjacent).
2. Long literal streaks: run width of the visited row (1 = no other occurrence shares context+byte),
   coverage by text LZ77 phrases.
3. Text LZ77 phrase starts vs visits and BWT run heads (row of the phrase start).
4. Co-travel run-length log2 histograms at offsets d (visits).
5. Revisit gaps of maximal bands along the tour.
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-tour")
import blocks as B  # noqa: E402
import census as C  # noqa: E402


def extra(i, do_text=True):
    b = B.load(i)
    n = b.n
    out = dict(id=i)
    mask = b.open_retained()
    R = np.flatnonzero(mask)
    m = len(R)
    rank_of = np.full(n, -1, np.int64)
    rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask)
    trk = rank_of[tr]
    jof = np.empty(m, np.int64)
    jof[trk] = np.arange(m)
    ell = tl[jof]
    psiR = trk[(jof + 1) % m]
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)
    Lr = b.L[R]
    st, ln, by = b.runs()
    runid = np.repeat(np.arange(len(st)), ln)
    width_of_row = ln[runid]
    # ---- 1. Q o G
    order = np.lexsort((R, Lr))  # order[j] = R-rank of queue element j
    qrank = np.empty(m, np.int64)
    qrank[order] = np.arange(m)
    eqw = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1])
    qn = qrank[psiR]
    G_un = eqw & (qn[1:] == qn[:-1] + 1)
    out["P_G"] = int(m - G_un.sum())
    Q_un = order[1:] == order[:-1] + 1  # q-consecutive and R-adjacent
    out["P_Q"] = int(m - Q_un.sum())
    out["P_Q_same_run"] = int((Q_un & (runid[R[order[1:]]] == runid[R[order[:-1]]])).sum())
    out["thin_runs"] = int((ln <= 16).sum())
    twin1 = eqw & (psiR[1:] == psiR[:-1] + 1)
    out["P_1"] = int(m - twin1.sum())
    # ---- 2. long literal streaks
    s, l = C.runs_of_true(tl == 1)
    sel = l >= 32
    js = np.concatenate([np.arange(a, a + k) for a, k in zip(s[sel], l[sel])])
    rows = tr[js]
    w = width_of_row[rows]
    out["streak32_visits"] = int(len(js))
    out["streak32_row_runwidth_hist_1_16"] = np.bincount(np.minimum(w, 17), minlength=18)[1:].tolist()
    # ---- 3. text LZ77 (oracle) vs visits and run heads
    if do_text:
        sa = b.sa.astype(np.int64)
        best = C.lpf(sa, lcp, cap=n)
        z, starts = C.lz77(best)
        starts = np.asarray(starts)
        plen = np.diff(np.append(starts, n))
        isa = b.isa()
        prow = isa[starts]  # row of the phrase start position (rotation at that text position)
        head = np.zeros(n, bool)
        head[st] = True
        tail = np.zeros(n, bool)
        tail[st + ln - 1] = True
        out["text_phrases"] = int(z)
        out["text_phrase_start_row_retained"] = int(mask[prow].sum())
        out["text_phrase_start_row_runhead"] = int(head[prow].sum())
        out["text_phrase_start_row_runtail"] = int(tail[prow].sum())
        out["text_phrase_start_row_boundary"] = int((head[prow] | tail[prow]).sum())
        # the row whose L is the phrase's last byte: rotation at the next phrase start (same as above);
        # the row of the phrase's last byte position e = start + len - 1
        erow = isa[starts + plen - 1]
        out["text_phrase_last_row_retained"] = int(mask[erow].sum())
        # coverage of streak bytes by phrases: phrase length containing each streak byte
        tpos = tt[js]
        pid = np.searchsorted(starts, tpos, side="right") - 1
        pl = plen[pid]
        out["streak32_bytes_in_phrases_ge"] = {str(q): int((pl >= q).sum()) for q in (2, 8, 16, 32, 64)}
        out["all_bytes_in_phrases_ge"] = {str(q): int(plen[plen >= q].sum()) for q in (2, 8, 16, 32, 64)}
        # visit-class of the visit containing a phrase start
        vis = np.searchsorted(tt, starts, side="right") - 1
        out["phrase_start_visit_class"] = dict(
            literal=int((tl[vis] == 1).sum()), inline=int(((tl[vis] >= 2) & (tl[vis] <= 16)).sum()),
            long=int((tl[vis] > 16).sum()))
        out["visits_with_phrase_start"] = int(len(np.unique(vis)))
        lg = np.floor(np.log2(plen)).astype(int)
        out["text_phrase_len_log2_count"] = np.bincount(lg, minlength=21)[:21].tolist()
        out["text_phrase_len_log2_bytes"] = np.bincount(lg, weights=plen, minlength=21)[:21].astype(np.int64).tolist()
        # visits covered by phrases: visits whose whole word lies inside one phrase of length >= q
        vend = np.append(tt[1:], n)  # visit j covers [tt[j], vend[j])
        ps = np.searchsorted(starts, tt, side="right") - 1
        inside = vend <= starts[ps] + plen[ps]
        out["visits_inside_one_phrase_ge"] = {str(q): int((inside & (plen[ps] >= q)).sum()) for q in (1, 16, 64, 256)}
    # ---- 4. co-travel run-length histograms
    rmq = C.RMQ(lcpR)
    hh = {}
    for d in range(1, 17):
        a = np.arange(m - d)
        mn = rmq.q(a, a + d - 1)
        Dd = (psiR[d:] == psiR[:-d] + d) & (ell[:-d] == ell[d:]) & (mn >= ell[:-d])
        Dt = np.zeros(m, bool)
        v = trk < m - d
        Dt[v] = Dd[trk[v]]
        s2, l2 = C.runs_of_true(Dt)
        hh[d] = dict(step=int(Dt.sum()), runs=int(len(l2)),
                     log2hist=np.bincount(np.floor(np.log2(l2)).astype(int), minlength=14)[:14].tolist() if len(l2) else [])
    out["cotravel_hist"] = hh
    # ---- 5. revisit gaps of maximal bands along the tour
    bid = np.concatenate(([0], np.cumsum(~G_un)))
    seq = bid[trk]
    o = np.lexsort((np.arange(m), seq))
    same = seq[o][1:] == seq[o][:-1]
    gaps = np.diff(o)[same]
    out["band_revisit_gap"] = C.qstats(gaps)
    out["band_revisit_gap_le"] = {str(q): int((gaps <= q).sum()) for q in (1, 2, 4, 16, 64, 256, 1024)}
    out["band_revisits"] = int(same.sum())
    return out


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1].split(",")]
    res = []
    for i in ids:
        r = extra(i)
        res.append(r)
        print(json.dumps(r), flush=True)
    if len(sys.argv) > 2:
        json.dump(res, open(sys.argv[2], "w"))
