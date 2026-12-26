"""Dissect: (1) why literal visits are 1 byte despite lcp >= 16 (34.5% on x1),
(2) exact dr==1 and dq==1 multi-step decay (k = 1, 2, 3, 4, 8),
(3) exact Open band count (simulated from thin/thick split + F-bucket split) vs maximal bands,
(4) exact per-F-bucket queue sizes (max |q_c|, bits needed for qrank),
(5) exact random-psi null hypothesis check (same L-runs, shuffled psi),
(6) exact chase 12-segment hop & byte imbalance.

Splits: TRAIN/DEV only (x1 ord < 117, distinct ord % 50 == 0).
"""
import math
import os
import sys
import numpy as np

UC_DATA = os.environ.get(
    "UC_DATA",
    "/home/antigravity/.gemini/jetski/brain/68cee9c3d916e64fa34da991468176e4/scratch/uc/data",
)
sys.path.insert(0, os.path.dirname(UC_DATA) + "/tools")
import blocks as B  # noqa: E402


def run(sset):
    tr, _he = B.split(sset)
    n_tot = m_tot = lit_tot = 0
    # 1. Exact k-step literal dr==1 survival: for adjacent literal rows (i, i+1) in R,
    #    after k steps along psi, are they still adjacent in R with same F and all lit?
    k_vals = [1, 2, 3, 4, 8]
    k_adj_dr1 = {k: 0 for k in k_vals}
    k_adj_dq1 = {k: 0 for k in k_vals}
    k_adj_same_f = {k: 0 for k in k_vals}
    # 2. Exact lcp(x) vs max(lcp(x), lcp(x+1)) for literal visits: does x share a prefix with a neighbor?
    lcp_max_bins = np.zeros(7, np.int64)  # 0, 1, 2, 3-4, 5-8, 9-16, >=17
    lcp_max_lit_same_f_dr1 = np.zeros(7, np.int64)
    # 3. For literal visits with lcp >= 16, how many are in a SAME-F run where L[x] varies (e.g. digits)?
    lcp16_lit_and_prev_lit = 0
    lcp16_lit_same_l = 0
    lcp16_lit_diff_l = 0
    lcp16_lit_tot = 0
    # 4. Exact queue sizes |q_c| per block (max, p95, digits)
    max_qc_list = []
    digit_qc_sum = 0
    digit_qc_n = 0
    qc_fits_12b = 0
    qc_fits_13b = 0
    qc_fits_14b = 0
    qc_tot_visits = 0
    # 5. Exact "unnecessary" literal visits in F-buckets with low non-lit density:
    #    For each F-bucket c, count non-lit rows in F-bucket c and thick-strip targets in L-bucket c.
    #    How many literal visits fall in F-bucket c where |R_nonlit(c)| == 0 AND |thick_L(c)| == 0?
    #    And how many fall in an F-bucket where |q_c| <= 1008 (fits in 1 OutQ chunk)?
    lit_in_1chunk_q = 0
    lit_in_l1_q = 0  # q_c * 2 <= 32768 (16384 ranks)
    # 6. Random-psi null model expected literal fraction: sum_c (m_c / n) * (m_c / m)? No, under uniform random bijection
    #    preserving F and L counts: P(psi(x) in R | x in R, F[x]=c) = m_L(c) / n_L(c)!
    null_uniform_lit = 0.0
    null_fl_lit = 0.0  # preserving F/L bucket sizes only!
    # 7. Compare Open's literal bands (split by thick strips too) vs maximal literal bands
    #    Exact Open band count proxy: maximal thin interval split by F-bucket AND thick strips (wait: elimination merges some!)
    #    Actually, let's check how many maximal literal bands contain >= 1 thick strip boundary in src OR dst!
    lit_visits_in_same_f_as_prev_thick = 0
    # 8. Exact chase segment bytes vs hops (min/max output bytes across 12 rank-order segments)
    seg_bytes_ratio = []
    seg_lit_var = []
    # 9. Exact `psi` 2-step distinct literal transitions inside a block
    #    Check: when T[t] is lit and T[t+1] is lit, what is the distribution of `w_x` and `w_y`?
    #    Specifically: if Open had used LIMIT=32 or LIMIT=8 or LIMIT=4, how would lit_visits change?
    #    (NO oracle — exact replay of mask = run_w <= K!)
    limit_stats = {K: [0, 0, 0] for K in (1, 2, 4, 8, 16, 32, 64)}  # [m, lit_visits, long_bytes]
    # 10. Exact `lit` visits whose `next` row is a `non-lit` row (end of streak) vs `lit` row:
    #     And what is the exact transition matrix: lit->lit, lit->short, lit->long, short->lit, long->lit
    trans = np.zeros((3, 3), np.int64)
    # 11. Exact "cost per byte" by visit class and exact "distinct literal k-mer" coverage inside block
    #     If you also check L[x] == c: how many literal visits lie in thin L-runs that are NOT all-unique?
    #     Wait: exact fraction of literal visits with BOTH w(x)==1 AND lcp_max(x) <= 2 (genuinely unique local context!)
    genuinely_short_ctx_lit = 0  # max_lcp <= 3
    genuinely_long_ctx_lit = 0   # max_lcp >= 16
    # 12. OutQ chunk crossings: a chunk holds 1008 u16 ranks.
    #     Sum across all F-buckets of floor(q_c / 1008) vs actual thin_runs.
    outq_chunks_sum = 0
    # 13. Check: for a literal visit x, how often is `T[t] == '0'..'9'` AND `T[t-1] == '0'..'9'` AND `T[t+1] == '0'..'9'`?
    # 14. Check: on a literal visit with lcp >= 16, what is the FULL text of a few examples on block 0?
    lcp16_samples = []
    # 15. Check: how many literal visits are in a thick-strip-free *128-row tile* of R?
    # 16. Check: for literal visits where dr==1 fails (dq==1 but dr>1), what is the *cause* of the gap in R?
    #     Every skipped R-row y' between psi(x) and psi(x+1) has L[y'] != F[x].
    gap_cause_other_lit = 0
    gap_cause_nonlit = 0
    # 17. Check: exact number of `R`-order runs where ALL rows are literal AND share the same `F` byte AND `dq==1`
    #     (that's `max_lit_bands`!), AND measure distribution of literal-band widths!
    lb_hist = np.zeros(6, np.int64)  # 1, 2-3, 4-15, 16-63, 64-255, >=256
    lb_visits = np.zeros(6, np.int64)
    # 18. Exact check: when `x` is a literal visit with `F[x] = c`, what is the distribution of `|dst - dst_prev|`?
    #     Wait: if we split `R` into `R_lit` (all lit) and `R_nonlit`, what is `max(size(R_lit))`?
    #     Also check `l_byte` (L[x]): how many distinct `(L[x], F[x])` pairs have >= 1 literal visit?
    fl_pair_uniq_sum = 0

    for bi, ord_id in enumerate(tr):
        b = B.load(ord_id, sset)
        n = b.n
        L = b.L
        T = b.T
        st, ln, bt = b.runs()
        run_w = np.repeat(ln, ln)
        mask = run_w <= 16
        mask[b.p] = True
        srt = np.flatnonzero(mask)
        m = len(srt)
        rank = np.full(n, -1, np.int32)
        rank[srt] = np.arange(m, dtype=np.int32)
        F = b.F()
        lcp = b.lcp.astype(np.int64)
        psi = b.psi()

        rows, times, lens = b.tour(mask)
        lit_t = lens == 1
        cls_t = np.where(lens == 1, 0, np.where(lens <= 16, 1, 2))
        nxt_cls_t = np.roll(cls_t, -1)
        np.add.at(trans, (cls_t, nxt_cls_t), 1)

        n_lit = int(lit_t.sum())
        n_tot += n
        m_tot += m
        lit_tot += n_lit

        r_of = rank[rows]
        wl_r = np.empty(m, np.int32)
        wl_r[r_of] = lens
        lit_r = wl_r == 1
        nxt_rank_r = np.empty(m, np.int32)
        nxt_rank_r[r_of] = rank[np.roll(rows, -1)]

        Ls = L[srt].astype(np.int32)
        Fs = F[srt].astype(np.int32)
        o_L = np.argsort(Ls, kind="stable")
        starts_L = np.searchsorted(Ls[o_L], np.arange(256))
        qr_r = np.empty(m, np.int32)
        qr_r[o_L] = np.arange(m, dtype=np.int32) - starts_L[Ls[o_L]]
        nxt_qr_r = qr_r[nxt_rank_r]

        # 1. Exact k-step literal dr==1 & dq==1 survival
        # Follow psi_R starting from lit rows (only valid if all intermediate rows are lit!)
        # Vectorized: active[i] = True if i, psi(i), ..., psi^{k-1}(i) are all lit
        cur_p = np.arange(m, dtype=np.int32)
        act_adj = lit_r[:-1] & lit_r[1:] & (Fs[:-1] == Fs[1:])
        for k in range(1, max(k_vals) + 1):
            p0 = cur_p[:-1]
            p1 = cur_p[1:]
            same_f = act_adj & (Fs[p0] == Fs[p1])
            n0 = nxt_rank_r[p0]
            n1 = nxt_rank_r[p1]
            q0 = nxt_qr_r[p0]
            q1 = nxt_qr_r[p1]
            if k in k_vals:
                k_adj_same_f[k] += int(same_f.sum())
                k_adj_dr1[k] += int((same_f & (n1 == n0 + 1)).sum())
                k_adj_dq1[k] += int((same_f & (q1 == q0 + 1)).sum())
            # Advance only pairs that stayed adjacent literal in same F
            act_adj = same_f & (n1 == n0 + 1) & lit_r[n0] & lit_r[n1]
            cur_p = nxt_rank_r[cur_p]

        # 2. max(lcp(x), lcp(x+1))
        lcp_next = np.roll(lcp, -1)
        lcp_next[-1] = 0
        max_lcp_r = np.maximum(lcp[srt], lcp_next[srt])
        lb = np.searchsorted([0, 1, 2, 4, 8, 16], max_lcp_r)
        np.add.at(lcp_max_bins, lb[lit_r], 1)
        adj_same_f_dr1 = np.zeros(m, bool)
        adj_same_f_dr1[:-1] = lit_r[:-1] & lit_r[1:] & (Fs[:-1] == Fs[1:]) & (nxt_rank_r[1:] == nxt_rank_r[:-1] + 1)
        np.add.at(lcp_max_lit_same_f_dr1, lb[adj_same_f_dr1], 1)
        genuinely_short_ctx_lit += int((lit_r & (max_lcp_r <= 3)).sum())
        genuinely_long_ctx_lit += int((lit_r & (max_lcp_r >= 16)).sum())

        # 3. For lcp >= 16 literal visits: same L[x] as row x-1?
        l16 = lit_r & (lcp[srt] >= 16)
        lcp16_lit_tot += int(l16.sum())
        if l16.any():
            rows_l16 = srt[l16]
            prev_row = np.maximum(rows_l16 - 1, 0)
            same_l = (L[rows_l16] == L[prev_row])
            lcp16_lit_same_l += int(same_l.sum())
            lcp16_lit_diff_l += int((~same_l).sum())
            if bi == 0:
                idxs = np.flatnonzero(l16)[:5]
                for idx_r in idxs:
                    rw = int(srt[idx_r])
                    t_pos = int(b.sa[rw])
                    ctx_f = bytes(T[t_pos:t_pos + 24]).decode("latin1")
                    prev_b = bytes([L[max(rw - 1, 0)], L[rw]]).decode("latin1")
                    lcp16_samples.append((int(lcp[rw]), int(run_w[rw]), prev_b, ctx_f))

        # 4. Per-bucket queue sizes |q_c|
        lc_tot = np.bincount(Ls, minlength=256)
        fc_lit = np.bincount(Fs[lit_r], minlength=256)
        max_qc_list.append(int(lc_tot.max()))
        for c in range(256):
            q_c = int(lc_tot[c])
            k_c = int(fc_lit[c])
            if q_c:
                outq_chunks_sum += (q_c + 1007) // 1008
            if k_c:
                qc_tot_visits += k_c
                if q_c <= 4096:
                    qc_fits_12b += k_c
                if q_c <= 8192:
                    qc_fits_13b += k_c
                if q_c <= 16384:
                    qc_fits_14b += k_c
                if q_c <= 1008:
                    lit_in_1chunk_q += k_c
                if q_c * 2 <= 32768:
                    lit_in_l1_q += k_c
            if 48 <= c <= 57:
                digit_qc_sum += q_c
                digit_qc_n += 1

        # 6. Null models
        null_uniform_lit += n_lit * (m / n)  # wait: baseline m * (m/n)
        n_L_all = np.bincount(L, minlength=256)
        fc_tot = np.bincount(Fs, minlength=256)
        for c in range(256):
            if n_L_all[c] > 0:
                null_fl_lit += fc_tot[c] * (lc_tot[c] / n_L_all[c])

        # 8. Chase 12-segment output byte imbalance
        seg_b = []
        for si in range(12):
            a = si * m // 12
            e = (si + 1) * m // 12
            seg_b.append(int(wl_r[a:e].sum()))
        seg_bytes_ratio.append(max(seg_b) / max(min(seg_b), 1))

        # 9. LIMIT sensitivity (subset of blocks: every 6th block for speed)
        if bi % 6 == 0:
            for K in limit_stats:
                mk = run_w <= K
                mk[b.p] = True
                _, _, lns = b.tour(mk)
                limit_stats[K][0] += len(lns)
                limit_stats[K][1] += int((lns == 1).sum())
                limit_stats[K][2] += int(lns[lns > 16].sum())

        # 16. Gap cause when dq == 1 and dr > 1
        same_max_lit = lit_r[1:] & lit_r[:-1] & (Fs[1:] == Fs[:-1]) & (nxt_qr_r[1:] == nxt_qr_r[:-1] + 1)
        idx_gap = np.flatnonzero(same_max_lit & (nxt_rank_r[1:] > nxt_rank_r[:-1] + 1))
        if len(idx_gap):
            p_lit = np.cumsum(np.concatenate(([0], lit_r.astype(np.int32))))
            a = nxt_rank_r[idx_gap] + 1
            e = nxt_rank_r[idx_gap + 1]
            span = e - a
            nl = p_lit[e] - p_lit[a]
            gap_cause_other_lit += int(nl.sum())
            gap_cause_nonlit += int((span - nl).sum())

        # 17. Maximal literal band width distribution
        starts_lb = np.concatenate(([True], ~same_max_lit))
        lit_starts = starts_lb & lit_r
        # positions of lit band starts inside lit_r stream
        is_same_prev = np.concatenate(([False], same_max_lit))
        bd_edges = np.flatnonzero(~is_same_prev)
        bd_ends = np.concatenate((bd_edges[1:], [m]))
        bd_is_lit = lit_r[bd_edges]
        bd_w = (bd_ends - bd_edges)[bd_is_lit]
        for w in bd_w:
            wi = 0 if w == 1 else 1 if w <= 3 else 2 if w <= 15 else 3 if w <= 63 else 4 if w <= 255 else 5
            lb_hist[wi] += 1
            lb_visits[wi] += int(w)

        # 18. Distinct (F, L) pairs among lit visits
        fl_pair_uniq_sum += int(len(np.unique((Fs[lit_r] << 8) | Ls[lit_r])))

    nb = len(tr)
    print(f"=== WHY NECESSARY: {sset.upper()} ({nb} blocks, n={n_tot:,}, m={m_tot:,}, lit={lit_tot:,}) ===")
    print(f"Null model (uniform independent thin rows, m/n): E[lit]={100*m_tot/n_tot:.2f}% | "
          f"Null model (same F/L bucket densities, independent): E[lit]={100*null_fl_lit/m_tot:.2f}% | "
          f"Actual: {100*lit_tot/m_tot:.2f}% ({(lit_tot/null_fl_lit):.2f}x F/L null!)")

    print("\n-- 1. Transition matrix in tour order (from -> to, % of 'from' visits) --")
    names = ["lit", "short", "long"]
    for i in range(3):
        rt = int(trans[i].sum())
        print(f"  {names[i]:>5} -> " + "  ".join(f"{names[j]}={100*trans[i,j]/rt:.2f}%" for j in range(3)))

    print("\n-- 2. Exact k-step survival of adjacent literal pairs in same F-bucket --")
    print(f"  {'k':>2} {'same_F':>12} {'%lit':>7} {'dr==1':>12} {'%lit':>7} {'dq==1':>12} {'%lit':>7}")
    for k in k_vals:
        print(f"  {k:>2} {k_adj_same_f[k]:>12,} {100*k_adj_same_f[k]/lit_tot:>6.2f}% "
              f"{k_adj_dr1[k]:>12,} {100*k_adj_dr1[k]/lit_tot:>6.2f}% "
              f"{k_adj_dq1[k]:>12,} {100*k_adj_dq1[k]/lit_tot:>6.2f}%")

    print("\n-- 3. Context length max(lcp(x), lcp(x+1)) for literal visits (oracle) --")
    ll = ["0", "1", "2", "3-4", "5-8", "9-16", ">=17"]
    for i in range(7):
        print(f"  max_lcp {ll[i]:>4}: {lcp_max_bins[i]:>10,} ({100*lcp_max_bins[i]/lit_tot:>5.2f}% of lit)  "
              f"| adj same_F dr==1: {100*lcp_max_lit_same_f_dr1[i]/max(lcp_max_bins[i],1):>5.2f}%")
    print(f"  genuinely short ctx (max_lcp<=3): {100*genuinely_short_ctx_lit/lit_tot:.2f}% | "
          f"long ctx (max_lcp>=16): {100*genuinely_long_ctx_lit/lit_tot:.2f}%")
    print(f"  lcp(x)>=16 lit visits: same L[x] as row x-1 = {100*lcp16_lit_same_l/max(lcp16_lit_tot,1):.2f}%, "
          f"diff L[x] = {100*lcp16_lit_diff_l/max(lcp16_lit_tot,1):.2f}%")
    for lc, rw, pb, cf in lcp16_samples:
        print(f"    sample lcp={lc} run_w={rw} L[-1,0]={pb!r} T[t..+24]={cf!r}")

    print("\n-- 4. Queue sizes |q_c| & why dr>1 inside maximal lit bands --")
    print(f"  max |q_c|/blk: p50={int(np.median(max_qc_list))}, max={max(max_qc_list)} | mean digit |q_c|={digit_qc_sum/max(digit_qc_n,1):.1f}")
    print(f"  lit visits with |q_c|<=4096 (12b): {100*qc_fits_12b/qc_tot_visits:.2f}% | <=8192 (13b): {100*qc_fits_13b/qc_tot_visits:.2f}% | <=16384 (14b): {100*qc_fits_14b/qc_tot_visits:.2f}%")
    print(f"  lit visits in 1-chunk q (<=1008): {100*lit_in_1chunk_q/qc_tot_visits:.2f}% | <=32KiB (<=16384): {100*lit_in_l1_q/qc_tot_visits:.2f}%")
    print(f"  mean OutQ chunks/blk (from |q_c|): {outq_chunks_sum/nb:.1f} | mean distinct (F,L) lit pairs/blk: {fl_pair_uniq_sum/nb:.1f}")
    gc_tot = gap_cause_other_lit + gap_cause_nonlit
    print(f"  R-rows skipped by dr>1 gaps (inside dq==1 lit bands): {gc_tot:,} total -> "
          f"other-F lit={100*gap_cause_other_lit/max(gc_tot,1):.2f}%, non-lit={100*gap_cause_nonlit/max(gc_tot,1):.2f}%")

    print("\n-- 5. Maximal literal band widths --")
    wlb = ["1", "2-3", "4-15", "16-63", "64-255", ">=256"]
    tb = int(lb_hist.sum())
    for i in range(6):
        print(f"  band w={wlb[i]:>6}: {lb_hist[i]:>8,} bands ({100*lb_hist[i]/tb:>5.2f}%), {lb_visits[i]:>10,} visits ({100*lb_visits[i]/lit_tot:>5.2f}% of lit)")

    print("\n-- 6. Chase 12-seg output-byte imbalance & LIMIT sensitivity (1/6 blocks) --")
    print(f"  12-seg max/min output bytes ratio: p50={np.median(seg_bytes_ratio):.2f}x, p90={np.percentile(seg_bytes_ratio,90):.2f}x")
    n_sub = sum(B.load(tr[i], sset).n for i in range(0, len(tr), 6))
    for K, (mm, ll_, lgb) in limit_stats.items():
        print(f"  LIMIT={K:>2}: n/m={n_sub/mm:>5.2f}  m={mm:>9,}  lit={ll_:>9,} ({100*ll_/mm:>5.2f}% v, {100*ll_/n_sub:>5.2f}% B)  long_B={100*lgb/n_sub:>5.2f}%")


if __name__ == "__main__":
    run(sys.argv[1] if len(sys.argv) > 1 else "x1")
