"""Wave 1 empirical anatomy of literal visits in Open's inverse-BWT decoder.

Reads ONLY the TRAIN/DEV splits (x1 ord < 117; distinct ord % 50 == 0).
Never touches HELD splits (x1 ord >= 117; distinct ord % 50 == 25).

Measures E0 exact counts across:
  1. Visit type counts, bytes, transitions (lit/short/long)
  2. Byte distribution (F-byte, L-byte, next F-byte) and conditional entropies
  3. Literal streaks in text order (histogram, digit/timestamp fraction, repetition)
  4. Row-order bands (lit/short/long width histograms, wide literal bands)
  5. Consecutive-target runs inside literal bands (queue arithmeticity) & closure depth
  6. Thin-run width distribution by visit type (lit/short/long)
  7. Physical layout: 64B cache-line occupancy, same-line/same-page hop locality,
     working-set residency by visit type
  8. Chase dependency depth: 96-anchor segment lengths, lane drain, literal share per segment
  9. Boundary absorption ceiling: lit immediately adjacent to long/short, distinct (word, lit)
     blowup, and repeated literal k-grams in text order
"""
import math
import os
import sys
from collections import Counter
from multiprocessing import Pool

import numpy as np

SCR = "/home/antigravity/.gemini/jetski/brain/d851db7150dc8b1bdf59a7a7ad9bf24f/scratch/uc"
os.environ.setdefault("UC_DATA", f"{SCR}/data")
sys.path.insert(0, f"{SCR}/tools")
import blocks as B  # noqa: E402


def entropy_from_counts(counts):
    tot = sum(counts)
    if tot == 0:
        return 0.0
    h = 0.0
    for c in counts:
        if c > 0:
            p = c / tot
            h -= p * math.log2(p)
    return h


def one_block(args):
    sset, i = args
    b = B.load(i, sset)
    n = b.n
    L = b.L
    T = b.T
    st, ln, sym = b.runs()

    # Run width for every L-row
    run_w = np.repeat(ln, ln)
    mask = b.open_retained()
    rows, t, lens = b.tour(mask)  # tour order
    m = len(rows)

    # Row-order (R-rank) mappings
    srt = np.flatnonzero(mask)
    rank = np.full(n, -1, np.int64)
    rank[srt] = np.arange(m)
    r_of = rank[rows]  # R-rank of tour position k

    # Queue ranks for retained rows (within their L-byte)
    Ls = L[srt].astype(np.int64)
    o = np.argsort(Ls, kind="stable")
    qr = np.empty(m, np.int64)
    qstarts = np.searchsorted(Ls[o], np.arange(256))
    qr[o] = np.arange(m) - qstarts[Ls[o]]

    # F-byte of each retained row (exact: F[rows[k]] == T[t[k]])
    F_tour = T[t].astype(np.int64)
    L_tour = L[rows].astype(np.int64)
    rw_tour = run_w[rows].astype(np.int64)  # width of L-run at row x (<=16 unless primary)

    # Classify visits: 0=lit (1B), 1=short (2..16B), 2=long (>16B)
    vclass = np.zeros(m, dtype=np.int8)
    vclass[(lens >= 2) & (lens <= 16)] = 1
    vclass[lens > 16] = 2

    # Build row-order arrays
    nxt_row_tour = np.roll(rows, -1)
    nxt_rank = np.empty(m, np.int64)
    nxt_rank[r_of] = rank[nxt_row_tour]
    nxt_L = np.empty(m, np.int64)
    nxt_L[r_of] = L[nxt_row_tour]
    nxt_qr = np.empty(m, np.int64)
    nxt_qr[r_of] = qr[rank[nxt_row_tour]]
    wl_r = np.empty(m, np.int64)
    wl_r[r_of] = lens
    vc_r = np.empty(m, dtype=np.int8)
    vc_r[r_of] = vclass
    F_r = np.empty(m, np.int64)
    F_r[r_of] = F_tour

    # 1. Counts & bytes
    vc_counts = np.bincount(vclass, minlength=3)
    vc_bytes = np.array([
        int(lens[vclass == 0].sum()),
        int(lens[vclass == 1].sum()),
        int(lens[vclass == 2].sum()),
    ], dtype=np.int64)

    # Transitions in text order (vclass[k] -> vclass[k+1])
    trans_mat = np.zeros((3, 3), dtype=np.int64)
    np.add.at(trans_mat, (vclass, np.roll(vclass, -1)), 1)

    # 2. Byte counts for literals
    lit_mask = vclass == 0
    lit_F = F_tour[lit_mask]
    lit_L = L_tour[lit_mask]
    lit_F_cnt = np.bincount(lit_F, minlength=256)
    lit_L_cnt = np.bincount(lit_L, minlength=256)

    # Order-1 (F_t, F_{t+1}) where BOTH are literals
    ll = lit_mask & np.roll(lit_mask, -1)
    ll_pairs = (F_tour[ll] << 8) | np.roll(F_tour, -1)[ll]
    ll_pair_cnt = np.bincount(ll_pairs, minlength=65536)

    # Order-2 (F_{t-1}, F_t, F_{t+1}) where all three are literals
    lll = np.roll(lit_mask, 1) & lit_mask & np.roll(lit_mask, -1)
    f_prev = np.roll(F_tour, 1)[lll]
    f_cur = F_tour[lll]
    f_nxt = np.roll(F_tour, -1)[lll]
    # Pack 24-bit trigram
    lll_keys = (f_prev << 16) | (f_cur << 8) | f_nxt
    lll_vals, lll_cnts = np.unique(lll_keys, return_counts=True)
    # Count exact byte-pair (F_{t-1}, F_t) conditioning too
    lll_hist = Counter(dict(zip(lll_vals.tolist(), lll_cnts.tolist())))

    # Check exact (F_t, L_t) for literals (predecessor, current)
    fl_pairs = (F_tour[lit_mask] << 8) | L_tour[lit_mask]
    fl_pair_cnt = np.bincount(fl_pairs, minlength=65536)

    # 3. Literal streaks in text order
    # Wrap carefully: linear on [0, m)
    edges = np.flatnonzero(np.diff(np.concatenate(([0], lit_mask.astype(np.int8), [0]))))
    s_starts = edges[::2]
    s_lens = edges[1::2] - edges[::2]
    # Histogram bins: 1, 2, 3, 4, 5-8, 9-16, 17-32, 33-64, 65+
    def hist_bins(arr):
        edges_b = [1, 2, 3, 4, 5, 9, 17, 33, 65, 10**9]
        cnt = np.zeros(len(edges_b) - 1, dtype=np.int64)
        bsum = np.zeros(len(edges_b) - 1, dtype=np.int64)
        for j in range(len(edges_b) - 1):
            m_j = (arr >= edges_b[j]) & (arr < edges_b[j + 1])
            cnt[j] = int(m_j.sum())
            bsum[j] = int(arr[m_j].sum())
        return cnt, bsum

    streak_cnt, streak_visits = hist_bins(s_lens)

    # Digit / JSON-number classification of literal bytes and pure streaks
    is_digit = np.zeros(256, bool)
    for ch in b"0123456789":
        is_digit[ch] = True
    is_num = is_digit.copy()
    for ch in b"-+.T:Z":
        is_num[ch] = True
    lit_digit = int(is_digit[lit_F].sum())
    lit_num = int(is_num[lit_F].sum())
    # Pure digit streaks vs pure num streaks
    digit_T = is_digit[F_tour]
    num_T = is_num[F_tour]
    pure_digit_visits = 0
    pure_num_visits = 0
    pure_digit_streaks = 0
    pure_num_streaks = 0
    # Vectorize via prefix sums
    ps_d = np.concatenate(([0], np.cumsum(digit_T & lit_mask)))
    ps_n = np.concatenate(([0], np.cumsum(num_T & lit_mask)))
    s_ends = s_starts + s_lens
    d_in = ps_d[s_ends] - ps_d[s_starts]
    n_in = ps_n[s_ends] - ps_n[s_starts]
    pure_d = d_in == s_lens
    pure_n = n_in == s_lens
    pure_digit_streaks = int(pure_d.sum())
    pure_digit_visits = int(s_lens[pure_d].sum())
    pure_num_streaks = int(pure_n.sum())
    pure_num_visits = int(s_lens[pure_n].sum())

    # Distinct literal streaks (exact byte sequence) & total repeated streak visits
    # Streak boundary context: (prev_class, next_class)
    prev_vc = vclass[(s_starts - 1) % m]
    next_vc = vclass[s_ends % m]
    ctx_mat = np.zeros((3, 3), dtype=np.int64)
    ctx_visits = np.zeros((3, 3), dtype=np.int64)
    np.add.at(ctx_mat, (prev_vc, next_vc), 1)
    np.add.at(ctx_visits, (prev_vc, next_vc), s_lens)

    # Distinct streak sequences of length >= 2 and >= 4
    streak_seqs_ge2 = Counter()
    streak_seqs_ge4 = Counter()
    # Use F_tour.tobytes()
    ft_bytes = F_tour.astype(np.uint8).tobytes()
    for a, c in zip(s_starts.tolist(), s_ends.tolist()):
        ln_s = c - a
        if ln_s >= 2:
            streak_seqs_ge2[ft_bytes[a:c]] += 1
        if ln_s >= 4:
            streak_seqs_ge4[ft_bytes[a:c]] += 1
    ge2_total = sum(len(k) * v for k, v in streak_seqs_ge2.items())
    ge2_distinct = len(streak_seqs_ge2)
    ge2_repeat_visits = sum(len(k) * (v - 1) for k, v in streak_seqs_ge2.items())
    ge2_repeat_streaks = sum(v - 1 for v in streak_seqs_ge2.values())
    ge4_total = sum(len(k) * v for k, v in streak_seqs_ge4.items())
    ge4_distinct = len(streak_seqs_ge4)
    ge4_repeat_visits = sum(len(k) * (v - 1) for k, v in streak_seqs_ge4.items())

    # 4. Thin-run width histogram by visit class (clamped at 17 for primary in thick run)
    rw_clamped = np.minimum(rw_tour, 17)
    rw_hist = np.zeros((3, 18), dtype=np.int64)
    np.add.at(rw_hist, (vclass, rw_clamped), 1)

    # 5. Maximal literal bands in R-rank order (consecutive rows with wl==1, same F, same next L, nxt_qr == prev_qr + 1)
    same_lit_band = np.zeros(m, bool)
    same_lit_band[1:] = (
        (wl_r[1:] == 1) & (wl_r[:-1] == 1) &
        (F_r[1:] == F_r[:-1]) &
        (nxt_L[1:] == nxt_L[:-1]) &
        (nxt_qr[1:] == nxt_qr[:-1] + 1)
    )
    lb_starts = np.flatnonzero((wl_r == 1) & ~same_lit_band)
    lb_idx = np.flatnonzero(wl_r == 1)
    # Compute exact widths of literal bands
    # Group consecutive indices where same_lit_band[1:] is True
    lit_r_mask = wl_r == 1
    lb_w = []
    # Fast vectorized band end:
    # A band starts at i if lit_r_mask[i] and not same_lit_band[i]
    # A band continues at i+1 if same_lit_band[i+1]
    is_cont = same_lit_band[1:]
    # Find run lengths of True in same_lit_band starting from each lb_start
    # Easier: append False to both ends of is_cont, compute segment ends of literal bands directly
    next_breaks = np.append(np.flatnonzero(~same_lit_band), m)
    # For each literal band start s, the next break > s is band_end
    pos_b = np.searchsorted(next_breaks, lb_starts, side="right")
    lb_ends = next_breaks[pos_b]
    lb_lens = lb_ends - lb_starts
    lb_cnt, lb_visits = hist_bins(lb_lens)

    # 5b. Inside literal bands: how often is nxt_rank[i+1] == nxt_rank[i] + 1 (contiguous R-ranks, not just queue ranks!)?
    contig_r_pair = same_lit_band[1:] & (nxt_rank[1:] == nxt_rank[:-1] + 1)
    # How often does a literal band target row stay in the SAME literal band? (2-step closure in row order)
    # Check pair (i, i+1) inside same_lit_band: do nxt_rank[i], nxt_rank[i+1] also share same_lit_band?
    pair_ok = same_lit_band[1:]
    n_pair = int(pair_ok.sum())
    n_contig_r = int(contig_r_pair.sum())
    nr0 = nxt_rank[:-1][pair_ok]
    nr1 = nxt_rank[1:][pair_ok]
    both_lit_tgt = (wl_r[nr0] == 1) & (wl_r[nr1] == 1)
    same_tgt_band = (nr1 == nr0 + 1) & same_lit_band[nr1]
    n_both_lit_tgt = int(both_lit_tgt.sum())
    n_same_tgt_band = int(same_tgt_band.sum())

    # 5c. Queue-rank gap between consecutive visits in TEXT order when F_t == F_{t+1}? No, check (x_t, x_{t+1})!
    # Check if lit_t -> lit_{t+1} has nxt_rank[r] == r+1 (never for different F) or distance distribution
    r_nxt = r_of[np.roll(np.arange(m), -1)]
    r_cur = r_of
    dist_r = np.abs(r_nxt - r_cur)
    # Same 64B cache line (16 u32 links per cache line)
    same_cl_all = (r_nxt >> 4) == (r_cur >> 4)
    same_pg_all = (r_nxt >> 10) == (r_cur >> 10)  # 4 KiB = 1024 u32 links
    same_cl_by_vc = np.array([int(same_cl_all[vclass == k].sum()) for k in range(3)], dtype=np.int64)
    same_pg_by_vc = np.array([int(same_pg_all[vclass == k].sum()) for k in range(3)], dtype=np.int64)

    # 5d. Also check: for ALL m retained rows, what is the NEXT visit class (vc_r[nxt_rank[r]])?
    # And what is the physical cache-line occupancy of links[0..m] by visit type?
    n_cl = (m + 15) >> 4
    cl_has = np.zeros((3, n_cl), dtype=bool)
    r_idx = np.arange(m)
    cl_idx = r_idx >> 4
    for k in range(3):
        cl_has[k, cl_idx[vc_r == k]] = True
    cl_lit_only = int((cl_has[0] & ~cl_has[1] & ~cl_has[2]).sum())
    cl_any_lit = int(cl_has[0].sum())
    cl_any_nonlit = int((cl_has[1] | cl_has[2]).sum())
    cl_nonlit_only = int((~cl_has[0] & (cl_has[1] | cl_has[2])).sum())
    cl_mixed = int((cl_has[0] & (cl_has[1] | cl_has[2])).sum())

    # 5e. What fraction of literal rows are in a queue_a run of >= 2 consecutive R-ranks?
    # Check queue order for each byte: sorted retained rows with L[x] == a
    same_l_contig_r = (Ls[1:] == Ls[:-1]) & (srt[1:] == srt[:-1] + 1)  # adjacent in L AND row order (never, wait: L[srt[i]]==L[srt[i+1]])
    # Better: in queue order (sorted by Ls stably), check if consecutive queue entries are adjacent R-ranks (diff == 1)
    q_r = np.arange(m)[o]  # R-ranks in queue order
    q_Ls = Ls[o]
    q_contig_r = int(((q_Ls[1:] == q_Ls[:-1]) & (q_r[1:] == q_r[:-1] + 1)).sum())
    q_contig_bwt = int(((q_Ls[1:] == q_Ls[:-1]) & (srt[q_r[1:]] == srt[q_r[:-1]] + 1)).sum())

    # 5f. Check exact 96-anchor chase segments (mirrors src/open/out_tail_tour.rs:979)
    # root = rank[primary]
    root = int(rank[b.p])
    N_SEG = 96
    anchors = np.array([(root + k * m // N_SEG) % m for k in range(N_SEG)], dtype=np.int64)
    is_anchor = np.zeros(m, bool)
    is_anchor[anchors] = True
    # Tour order starts at r_of[0] == root (since sa[p] == 0!)
    anc_tour_pos = np.flatnonzero(is_anchor[r_of])
    seg_lens = np.diff(np.append(anc_tour_pos, m + anc_tour_pos[0]))
    # Compute literal share per segment
    seg_lit_frac = []
    v_lit_wrap = np.concatenate([lit_mask, lit_mask])
    ps_lit = np.concatenate(([0], np.cumsum(v_lit_wrap)))
    for sp, sl in zip(anc_tour_pos.tolist(), seg_lens.tolist()):
        seg_lit_frac.append((ps_lit[sp + sl] - ps_lit[sp]) / sl)

    # Simulate exact 12-lane quantum=32 chase (same rule as run_out_u16_const_bits)
    L_LANES = 12 if m > 65536 else 8
    QUANTUM = 32
    # Segment order in anchor index 0..96
    seg_len_by_id = np.empty(N_SEG, dtype=np.int64)
    # Map anchor R-rank -> segment id
    anc_id = np.full(m, -1, dtype=np.int64)
    anc_id[anchors] = np.arange(N_SEG)
    for sp, sl in zip(anc_tour_pos.tolist(), seg_lens.tolist()):
        seg_len_by_id[anc_id[r_of[sp]]] = sl
    rem = np.array([seg_len_by_id[k] for k in range(L_LANES)], dtype=np.int64)
    nxt_seg = L_LANES
    complete = 0
    rounds = 0
    while complete < N_SEG:
        rounds += 1
        for lane in range(L_LANES):
            if rem[lane] < 0:
                continue
            rem[lane] -= QUANTUM
            if rem[lane] <= 0:
                complete += 1
                if nxt_seg < N_SEG:
                    rem[lane] = seg_len_by_id[nxt_seg]
                    nxt_seg += 1
                else:
                    rem[lane] = -1
    lane_steps = rounds * QUANTUM * L_LANES

    # 6. Check literal absorption into adjacent LONG/SHORT words (distinct-word blowup)
    # Build hash of each non-lit word (rolling polynomial mod 2^64)
    TT = np.concatenate([T, T[: int(lens.max()) + 2]]).astype(np.uint64)
    P_HASH = np.uint64(1099511628211)
    h = np.zeros(m, np.uint64)
    for k in range(int(lens.max())):
        live = (lens > k) & (vclass > 0)
        if not live.any():
            break
        h[live] = h[live] * P_HASH + TT[t[live] + k] + np.uint64(1)
    long_m = vclass == 2
    short_m = vclass == 1
    # Distinct long words
    long_keys = list(zip(h[long_m].tolist(), lens[long_m].tolist()))
    n_long_dist = len(set(long_keys))
    # (long_word, next_lit_byte) for long -> lit
    long_idx = np.flatnonzero(long_m)
    nxt_is_lit = lit_mask[(long_idx + 1) % m]
    long_to_lit_cnt = int(nxt_is_lit.sum())
    l_nxt_keys = list(zip(h[long_idx[nxt_is_lit]].tolist(), lens[long_idx[nxt_is_lit]].tolist(), F_tour[(long_idx[nxt_is_lit] + 1) % m].tolist()))
    n_long_nxt_lit_dist = len(set(l_nxt_keys))
    # (prev_lit_byte, long_word) for lit -> long
    prv_is_lit = lit_mask[(long_idx - 1) % m]
    lit_to_long_cnt = int(prv_is_lit.sum())
    l_prv_keys = list(zip(F_tour[(long_idx[prv_is_lit] - 1) % m].tolist(), h[long_idx[prv_is_lit]].tolist(), lens[long_idx[prv_is_lit]].tolist()))
    n_long_prv_lit_dist = len(set(l_prv_keys))

    # Also check: (short_word, next_lit_byte) for short -> lit
    short_idx = np.flatnonzero(short_m)
    n_short_dist = len(set(zip(h[short_m].tolist(), lens[short_m].tolist())))
    sn_is_lit = lit_mask[(short_idx + 1) % m]
    short_to_lit_cnt = int(sn_is_lit.sum())
    s_nxt_keys = list(zip(h[short_idx[sn_is_lit]].tolist(), lens[short_idx[sn_is_lit]].tolist(), F_tour[(short_idx[sn_is_lit] + 1) % m].tolist()))
    n_short_nxt_lit_dist = len(set(s_nxt_keys))

    # 7. Check: for literals, how often is a literal visit's L-run width == 1, 2, ...?
    # AND in F-order, for a literal row x with L[x]=c, how often is F[x] equal to L[x]? (same byte run in text)
    lit_same_fl = int((F_tour[lit_mask] == L_tour[lit_mask]).sum())
    # Literal bytes whose successor in text is ALSO same byte (self-loop on literal byte)
    lit_repeat_byte = int((F_tour[ll] == np.roll(F_tour, -1)[ll]).sum())

    # 8. Exact link-bit entropy: how many bits to encode `nxt_qr` delta inside a literal band?
    # Already 99.4% delta == 1! Verify exact count on this block.
    n_lb_delta1 = n_pair  # by definition of same_lit_band

    return dict(
        id=i, n=n, m=m, r=len(st),
        vc_counts=vc_counts, vc_bytes=vc_bytes,
        trans_mat=trans_mat,
        lit_F_cnt=lit_F_cnt, lit_L_cnt=lit_L_cnt,
        ll_pair_cnt=ll_pair_cnt, fl_pair_cnt=fl_pair_cnt,
        lll_hist=lll_hist,
        streak_cnt=streak_cnt, streak_visits=streak_visits,
        lit_digit=lit_digit, lit_num=lit_num,
        pure_digit_streaks=pure_digit_streaks, pure_digit_visits=pure_digit_visits,
        pure_num_streaks=pure_num_streaks, pure_num_visits=pure_num_visits,
        ctx_mat=ctx_mat, ctx_visits=ctx_visits,
        ge2_total=ge2_total, ge2_distinct=ge2_distinct, ge2_repeat_visits=ge2_repeat_visits, ge2_repeat_streaks=ge2_repeat_streaks,
        ge4_total=ge4_total, ge4_distinct=ge4_distinct, ge4_repeat_visits=ge4_repeat_visits,
        rw_hist=rw_hist,
        lb_cnt=lb_cnt, lb_visits=lb_visits, lb_total=len(lb_lens),
        n_pair=n_pair, n_contig_r=n_contig_r, n_both_lit_tgt=n_both_lit_tgt, n_same_tgt_band=n_same_tgt_band,
        same_cl_by_vc=same_cl_by_vc, same_pg_by_vc=same_pg_by_vc,
        n_cl=n_cl, cl_lit_only=cl_lit_only, cl_any_lit=cl_any_lit, cl_any_nonlit=cl_any_nonlit, cl_nonlit_only=cl_nonlit_only, cl_mixed=cl_mixed,
        q_contig_r=q_contig_r, q_contig_bwt=q_contig_bwt,
        seg_max=int(seg_lens.max()), seg_min=int(seg_lens.min()), seg_mean=float(seg_lens.mean()),
        seg_lit_min=min(seg_lit_frac), seg_lit_max=max(seg_lit_frac),
        lane_steps=lane_steps, rounds=rounds,
        n_long_dist=n_long_dist, long_to_lit_cnt=long_to_lit_cnt, n_long_nxt_lit_dist=n_long_nxt_lit_dist,
        lit_to_long_cnt=lit_to_long_cnt, n_long_prv_lit_dist=n_long_prv_lit_dist,
        n_short_dist=n_short_dist, short_to_lit_cnt=short_to_lit_cnt, n_short_nxt_lit_dist=n_short_nxt_lit_dist,
        lit_same_fl=lit_same_fl, lit_repeat_byte=lit_repeat_byte,
    )


def summarize(sset, ids):
    with Pool(4) as p:
        res = list(p.map(one_block, [(sset, i) for i in ids]))

    N = sum(r["n"] for r in res)
    M = sum(r["m"] for r in res)
    nb = len(res)
    vc = sum(r["vc_counts"] for r in res)
    vb = sum(r["vc_bytes"] for r in res)
    tm = sum(r["trans_mat"] for r in res)
    fc = sum(r["lit_F_cnt"] for r in res)
    lc = sum(r["lit_L_cnt"] for r in res)
    llc = sum(r["ll_pair_cnt"] for r in res)
    flc = sum(r["fl_pair_cnt"] for r in res)

    # Aggregate order-2 conditional entropy H(F_{t+1} | F_{t-1}, F_t)
    # Sum within each block or pooled? Compute mean per-block AND pooled H(F|prev), H(F|prev2)
    h_f = entropy_from_counts(fc)
    h_l = entropy_from_counts(lc)
    h_ll = entropy_from_counts(llc)
    # H(F_{t+1} | F_t) = H(F_t, F_{t+1}) - H(F_t) using marginal of llc
    ll_m = llc.reshape(256, 256).sum(axis=1)
    h_ll_cond = h_ll - entropy_from_counts(ll_m)
    # H(F_t | L_t)
    fl_m = flc.reshape(256, 256).sum(axis=0)  # L marginal
    h_fl_cond = entropy_from_counts(flc) - entropy_from_counts(fl_m)

    # Per-block H(F_{t+1} | F_{t-1}, F_t) (average over blocks)
    h2_sum = 0.0
    for r in res:
        hc = r["lll_hist"]
        tot = sum(hc.values())
        if tot == 0:
            continue
        ctx = Counter()
        for k, v in hc.items():
            ctx[k >> 8] += v
        h_joint = entropy_from_counts(hc.values())
        h_ctx = entropy_from_counts(ctx.values())
        h2_sum += (h_joint - h_ctx)
    h2_mean = h2_sum / nb

    print(f"============================================================")
    print(f"DATASET: {sset} ({nb} blocks, TRAIN/DEV ONLY)")
    print(f"============================================================")
    print(f"n={N:,}  m={M:,}  m/n={M/N:.4f}  n/m={N/M:.2f}  mean_m={M/nb:,.1f}")
    names = ["lit(1B)", "short(2-16)", "long(>16)"]
    for k in range(3):
        print(f"  {names[k]:12s}: {vc[k]:11,} visits ({100*vc[k]/M:5.2f}%)  {vb[k]:12,} bytes ({100*vb[k]/N:5.2f}%)  mean={vb[k]/vc[k]:6.2f} B/v")

    print("\n--- Text-order transition matrix (row -> col, % of row) ---")
    for i in range(3):
        row_s = tm[i].sum()
        print(f"  {names[i]:12s}: " + "  ".join(f"{names[j]}={tm[i,j]:10,} ({100*tm[i,j]/row_s:5.2f}%)" for j in range(3)))

    print("\n--- Literal byte distribution & entropies (E0 exact) ---")
    top_f = np.argsort(-fc)[:16]
    def fmt_b(b):
        return repr(chr(b)) if 32 <= b < 127 else f"0x{b:02x}"
    print("  Top 16 F[x] bytes in lit visits:")
    cum = 0
    for b in top_f:
        cum += fc[b]
        print(f"    {fmt_b(int(b)):6s}: {fc[b]:10,} ({100*fc[b]/vc[0]:5.2f}%, cum {100*cum/vc[0]:5.2f}%)")
    print("  Top 10 L[x] bytes in lit visits:")
    top_l = np.argsort(-lc)[:10]
    cum = 0
    for b in top_l:
        cum += lc[b]
        print(f"    {fmt_b(int(b)):6s}: {lc[b]:10,} ({100*lc[b]/vc[0]:5.2f}%, cum {100*cum/vc[0]:5.2f}%)")
    print(f"  ASCII digits '0'..'9' in lit F[x]: {sum(r['lit_digit'] for r in res):,} ({100*sum(r['lit_digit'] for r in res)/vc[0]:.2f}% of lit, {100*sum(r['lit_digit'] for r in res)/M:.2f}% of ALL m)")
    print(f"  Numeric '0-9-+.T:Z' in lit F[x]:   {sum(r['lit_num'] for r in res):,} ({100*sum(r['lit_num'] for r in res)/vc[0]:.2f}% of lit, {100*sum(r['lit_num'] for r in res)/M:.2f}% of ALL m)")
    print(f"  Pure-digit streaks: {sum(r['pure_digit_streaks'] for r in res):,} streaks, {sum(r['pure_digit_visits'] for r in res):,} visits ({100*sum(r['pure_digit_visits'] for r in res)/vc[0]:.2f}% of lit)")
    print(f"  Pure-num streaks:   {sum(r['pure_num_streaks'] for r in res):,} streaks, {sum(r['pure_num_visits'] for r in res):,} visits ({100*sum(r['pure_num_visits'] for r in res)/vc[0]:.2f}% of lit)")
    print(f"  lit F[x]==L[x]: {sum(r['lit_same_fl'] for r in res):,} ({100*sum(r['lit_same_fl'] for r in res)/vc[0]:.2f}%)  lit->lit same byte: {sum(r['lit_repeat_byte'] for r in res):,} ({100*sum(r['lit_repeat_byte'] for r in res)/llc.sum():.2f}%)")
    print(f"  H(F|lit) = {h_f:.3f} b | H(L|lit) = {h_l:.3f} b | H(F|L,lit) = {h_fl_cond:.3f} b | H(F_next|F_cur,lit->lit) = {h_ll_cond:.3f} b | mean per-blk H(F_next|F_prev,F_cur,lll) = {h2_mean:.3f} b")

    print("\n--- Literal streak lengths (text order) ---")
    sc = sum(r["streak_cnt"] for r in res)
    sv = sum(r["streak_visits"] for r in res)
    blabels = ["1", "2", "3", "4", "5-8", "9-16", "17-32", "33-64", "65+"]
    for j, lb in enumerate(blabels):
        print(f"  len {lb:5s}: {sc[j]:9,} streaks ({100*sc[j]/sc.sum():5.2f}%)  {sv[j]:10,} visits ({100*sv[j]/vc[0]:5.2f}% of lit)")
    cm = sum(r["ctx_mat"] for r in res)
    cv = sum(r["ctx_visits"] for r in res)
    print(f"  Total streaks: {sc.sum():,} (mean len {vc[0]/sc.sum():.2f})")
    print("  Streak context (prev_class -> next_class):")
    for i in (1, 2):
        for j in (1, 2):
            print(f"    {names[i]:12s} .. {names[j]:12s}: {cm[i,j]:9,} streaks ({100*cm[i,j]/sc.sum():5.2f}%)  {cv[i,j]:10,} visits ({100*cv[i,j]/vc[0]:5.2f}% of lit)")
    print(f"  Exact streak repetition (per-block, len>=2): {sum(r['ge2_repeat_visits'] for r in res):,} / {sum(r['ge2_total'] for r in res):,} visits repeated ({100*sum(r['ge2_repeat_visits'] for r in res)/sum(r['ge2_total'] for r in res):.2f}%); distinct/blk={sum(r['ge2_distinct'] for r in res)/nb:.1f}")
    print(f"  Exact streak repetition (per-block, len>=4): {sum(r['ge4_repeat_visits'] for r in res):,} / {sum(r['ge4_total'] for r in res):,} visits repeated ({100*sum(r['ge4_repeat_visits'] for r in res)/sum(r['ge4_total'] for r in res):.2f}%); distinct/blk={sum(r['ge4_distinct'] for r in res)/nb:.1f}")

    print("\n--- Thin-run width L[x] at visit x (1..16, 17=primary in thick) ---")
    rwh = sum(r["rw_hist"] for r in res)
    for k in range(3):
        tot = rwh[k].sum()
        w1 = rwh[k, 1]
        w2 = rwh[k, 2]
        w34 = rwh[k, 3:5].sum()
        w58 = rwh[k, 5:9].sum()
        w916 = rwh[k, 9:17].sum()
        print(f"  {names[k]:12s}: w=1 {100*w1/tot:5.2f}% | w=2 {100*w2/tot:5.2f}% | w=3-4 {100*w34/tot:5.2f}% | w=5-8 {100*w58/tot:5.2f}% | w=9-16 {100*w916/tot:5.2f}%")

    print("\n--- Maximal literal bands (row order, queue-rank contiguous) ---")
    lbc = sum(r["lb_cnt"] for r in res)
    lbv = sum(r["lb_visits"] for r in res)
    lbt = sum(r["lb_total"] for r in res)
    print(f"  Total literal bands: {lbt:,} ({lbt/nb:.1f}/blk, mean width {vc[0]/lbt:.2f} rows)")
    for j, lb in enumerate(blabels):
        print(f"  w {lb:5s}: {lbc[j]:8,} bands ({100*lbc[j]/lbt:5.2f}%)  {lbv[j]:10,} visits ({100*lbv[j]/vc[0]:5.2f}% of lit)")
    npair = sum(r["n_pair"] for r in res)
    ncr = sum(r["n_contig_r"] for r in res)
    nblt = sum(r["n_both_lit_tgt"] for r in res)
    nstb = sum(r["n_same_tgt_band"] for r in res)
    print(f"  Adjacent pairs inside same lit band: {npair:,} ({100*npair/vc[0]:.2f}% of lit rows)")
    print(f"    tgt R-ranks contiguous (nr1==nr0+1): {ncr:,} ({100*ncr/npair:.2f}% of band pairs)")
    print(f"    both targets are lit:                {nblt:,} ({100*nblt/npair:.2f}%)")
    print(f"    both targets in SAME lit band (2-step closure): {nstb:,} ({100*nstb/npair:.2f}%)")
    qcr = sum(r["q_contig_r"] for r in res)
    qcb = sum(r["q_contig_bwt"] for r in res)
    print(f"  Queue-order adjacent entries with R-rank diff==1: {qcr:,} ({100*qcr/M:.2f}% of m); BWT-row diff==1: {qcb:,} ({100*qcb/M:.2f}%)")

    print("\n--- Physical layout & cache-line (64B = 16 links) occupancy ---")
    ncl = sum(r["n_cl"] for r in res)
    print(f"  Total 64B cache lines in links: {ncl:,} ({ncl/nb:.1f}/blk, {64*ncl/nb/1024:.1f} KiB/blk)")
    print(f"  Lit-ONLY lines:    {sum(r['cl_lit_only'] for r in res):,} ({100*sum(r['cl_lit_only'] for r in res)/ncl:.2f}%)")
    print(f"  Mixed lit+nonlit:  {sum(r['cl_mixed'] for r in res):,} ({100*sum(r['cl_mixed'] for r in res)/ncl:.2f}%)")
    print(f"  Nonlit-ONLY lines: {sum(r['cl_nonlit_only'] for r in res):,} ({100*sum(r['cl_nonlit_only'] for r in res)/ncl:.2f}%)")
    print(f"  ANY literal line:  {sum(r['cl_any_lit'] for r in res):,} ({100*sum(r['cl_any_lit'] for r in res)/ncl:.2f}%)")
    sc_vc = sum(r["same_cl_by_vc"] for r in res)
    sp_vc = sum(r["same_pg_by_vc"] for r in res)
    for k in range(3):
        print(f"  Hop locality {names[k]:12s}: same 64B line {100*sc_vc[k]/vc[k]:5.2f}% | same 4KiB page {100*sp_vc[k]/vc[k]:5.2f}%")

    print("\n--- Chase 96-anchor dependency depth & lane drain ---")
    lsteps = sum(r["lane_steps"] for r in res)
    print(f"  Total lane-steps: {lsteps:,} vs m={M:,} ({lsteps/M:.4f}x, waste {100*(lsteps-M)/lsteps:.2f}%)")
    print(f"  Segment len: min={min(r['seg_min'] for r in res)}, max={max(r['seg_max'] for r in res)}, mean_max={sum(r['seg_max'] for r in res)/nb:.1f}, mean={M/(nb*96):.1f}")
    print(f"  Critical-path ratio (max_seg / mean_seg): {sum(r['seg_max']/r['seg_mean'] for r in res)/nb:.2f}x")
    print(f"  Segment literal fraction: min={min(r['seg_lit_min'] for r in res):.3f}, max={max(r['seg_lit_max'] for r in res):.3f}")

    print("\n--- Boundary absorption ceiling (lit adjacent to long/short) ---")
    l2l = sum(r["long_to_lit_cnt"] for r in res)
    lt2l = sum(r["lit_to_long_cnt"] for r in res)
    ld = sum(r["n_long_dist"] for r in res)
    lnd = sum(r["n_long_nxt_lit_dist"] for r in res)
    lpd = sum(r["n_long_prv_lit_dist"] for r in res)
    s2l = sum(r["short_to_lit_cnt"] for r in res)
    sd = sum(r["n_short_dist"] for r in res)
    snd = sum(r["n_short_nxt_lit_dist"] for r in res)
    print(f"  long -> lit:  {l2l:,} ({100*l2l/M:.2f}% of m); distinct long {ld/nb:.1f}/blk -> (long,lit) {lnd/nb:.1f}/blk ({lnd/ld:.2f}x blowup)")
    print(f"  lit -> long:  {lt2l:,} ({100*lt2l/M:.2f}% of m); distinct (lit,long) {lpd/nb:.1f}/blk ({lpd/ld:.2f}x blowup)")
    print(f"  short -> lit: {s2l:,} ({100*s2l/M:.2f}% of m); distinct short {sd/nb:.1f}/blk -> (short,lit) {snd/nb:.1f}/blk ({snd/sd:.2f}x blowup)")
    print()


if __name__ == "__main__":
    for sset in ("x1", "distinct"):
        tr, _ = B.split(sset)
        summarize(sset, tr)
