"""Empirical E0 dissection of literal visits vs short/long visits on TRAIN/DEV captures.

Measures:
1. Visit-type distribution (len=1, 2, 3..4, 5..8, 9..16, 17..32, 33..64, 65..256, >256):
   visits, bytes, distinct words, reuse/word.
2. Causal anatomy: why is a visit literal (psi(x) in R)?
   - marginal m/n vs conditional P(psi(x) in R | x in R) (clustering factor)
   - thin-run width cross-tab: width(x) x width(psi(x)) for literal visits
   - L[x]==F[x] (same-byte), F[x]==F[psi(x)] (RLE output run), primary row
   - conditional P(lit | prev was lit), literal streak lengths (text order)
   - literal visit share in Open-style unmerged bands vs maximal bands (from strips/thin split)
3. Information content / repetition:
   - distinct literal bytes, H1(lit byte), H(lit byte | prev lit byte), H(lit byte | prev 2 bytes)
   - literal streak word reuse (exact unique streaks of length 2..8, >=4)
   - gap entropy of psi(x) within F-buckets (strict monotonicity!) & rank-in-R delta
   - fraction of consecutive literal rows in same F-bucket with rank_R(psi(i+1)) == rank_R(psi(i)) + 1
   - fraction where qrank_c(psi(i+1)) == qrank_c(psi(i)) + 1 (queue-rank monotonicity)
4. Physical layout & dependency depth:
   - 64 B cache-line purity of links (16 x u32): all-lit, all-nonlit, mixed, mean lit/line
   - 64 B cache-line purity of page tape (32 x u16) in tour order: all-lit, mixed, all-nonlit
   - hop distance |psi_R(i) - i| in R-rank, 64B lines, 4KiB pages (lit vs short vs long)
   - hop direction (forward vs backward) and within-same-L2/L1 fraction
   - chase band crossings & literal-visit fraction in each of the 12 rank-order anchor segments
   - L-byte (emitted byte) top-16 share of literal visits
   - context width (lcp at x and lcp at psi(x)) for lit vs short vs long (oracle diagnostic!)
   - dependency depth: max/mean consecutive literal hops between non-literal hops
     AND how many literal visits share a single elimination-untouched thin node vs touched node.
5. Per-block variance (p10, p50, p90, min, max of lit_frac, n/m, lit_bytes_frac).

Splits: TRAIN/DEV only (x1: ord < 117, distinct: ord % 50 == 0). Never reads HELD.
Usage: /usr/bin/python3 dissect_e0.py [x1|distinct] [limit]
"""
import collections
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


def entropy_from_counts(counts):
    tot = sum(counts.values()) if isinstance(counts, dict) else int(counts.sum())
    if tot == 0:
        return 0.0
    vals = counts.values() if isinstance(counts, dict) else counts[counts > 0]
    h = 0.0
    for c in vals:
        p = c / tot
        h -= p * math.log2(p)
    return h


def width_bin(w):
    if w <= 1:
        return 0
    if w == 2:
        return 1
    if w <= 4:
        return 2
    if w <= 8:
        return 3
    if w <= 16:
        return 4
    return 5


LEN_BINS = [(1, 1, "1"), (2, 2, "2"), (3, 4, "3-4"), (5, 8, "5-8"), (9, 16, "9-16"),
            (17, 32, "17-32"), (33, 64, "33-64"), (65, 256, "65-256"), (257, 10**9, ">256")]


def analyze_set(sset, max_blocks=None):
    tr, _he = B.split(sset)
    if max_blocks:
        tr = tr[:max_blocks]
    n_tot = m_tot = 0
    lit_tot = short_tot = long_tot = 0
    # visit len bins
    bin_v = np.zeros(len(LEN_BINS), np.int64)
    bin_b = np.zeros(len(LEN_BINS), np.int64)
    # width cross-tab for literal visits (x width bin x psi(x) width bin, 5x5)
    w_xtab = np.zeros((6, 6), np.int64)
    w_all_thin = np.zeros(6, np.int64)
    w_lit_src = np.zeros(6, np.int64)
    w_lit_dst = np.zeros(6, np.int64)
    # byte/streak stats
    lit_byte_counts = np.zeros(256, np.int64)
    all_byte_counts = np.zeros(256, np.int64)
    same_prev_byte = 0  # F[x] == L[x]
    same_next_byte = 0  # F[x] == F[psi(x)]
    same_prev_lit = 0   # prev visit in tour was lit
    prev_was_lit_tot = 0
    lit_f_same_bucket_pairs = 0
    lit_qrank_plus1 = 0
    lit_rrank_plus1 = 0
    lit_qrank_gap_sum = 0.0
    lit_qrank_gap_bits = 0.0
    lit_rrank_gap_bits = 0.0
    lit_pair_total = 0
    # streaks in text order
    streak_hist = np.zeros(6, np.int64)  # 1, 2-3, 4-7, 8-15, 16-31, >=32
    streak_visits = np.zeros(6, np.int64)
    streak_count = 0
    streak_max = 0
    # lit visits in streaks
    # layout: links 16 u32/line
    line_all_lit = line_all_nonlit = line_mixed = 0
    # tour tape 32 u16/line
    tline_all_lit = tline_all_nonlit = tline_mixed = 0
    # hop distances (lit, short, long)
    hop_stats = {k: {"n": 0, "same_line": 0, "same_4k": 0, "within_32k_b": 0, "within_256k_b": 0,
                     "fwd": 0, "delta_sum": 0.0, "abs_d": []}
                 for k in ("lit", "short", "long")}
    # F-bucket monotone gaps for literal vs non-literal
    # literal vs non-literal lcp (oracle!)
    lcp_bins_lit = np.zeros(6, np.int64)   # 0, 1, 2-3, 4-7, 8-15, >=16
    lcp_bins_non = np.zeros(6, np.int64)
    lcp_dst_lit = np.zeros(6, np.int64)
    lcp_dst_non = np.zeros(6, np.int64)
    # unmerged Open-style band counts (from exact node boundaries where thick strips touch thin rows)
    # Approximate exact Open bands: maximal thin-row intervals between thick strips, split by F-bucket AND by L-byte
    open_lit_bands = 0
    open_nonlit_bands = 0
    max_lit_bands = 0
    max_all_bands = 0
    # literal bigram/trigram counts (aggregate within blocks via exact hash/tuple? keep H per block weighted!)
    h1_lit_w = 0.0
    h2_lit_w = 0.0
    h1_all_w = 0.0
    # streak word dedup (per block)
    s4_tot = s4_uniq = 0
    s8_tot = s8_uniq = 0
    # distinct lit bytes per block, active bytes
    # RLE1/primary
    primary_lit = 0
    # thick strip touch: lit visit x where x is immediately adjacent (in row order) to a thick strip, or psi(x) is
    adj_thick_src_lit = 0
    adj_thick_dst_lit = 0
    # per-block ratios
    blk_lit_frac = []
    blk_lit_bfrac = []
    blk_nm = []
    blk_cluster = []
    blk_m = []
    # open_bands: split by thick strip intervals (actually thin rows separated by thick strips)
    # literal visits whose src rank is adjacent to non-lit rank in R
    r_lit_runs_cnt = 0
    r_lit_runs_ge4 = 0
    r_lit_runs_ge16 = 0
    r_lit_visits_in_ge4 = 0
    r_lit_visits_in_ge16 = 0
    # unsplit-run fraction: literal visit whose ENTIRE thin L-run at x has ALL rows literal
    thin_run_all_lit_runs = 0
    thin_run_all_lit_visits = 0
    thin_run_mixed_runs = 0
    thin_run_mixed_visits_lit = 0
    thin_run_no_lit_runs = 0
    # destination thin-run all-literal?
    dst_run_all_lit = 0
    # literal-in-row-order where BOTH code=F[x] and next_rank_delta=1 (exact compressible step)
    r_same_f_and_dq1 = 0
    r_same_f_and_dr1 = 0
    # 2-step literal: psi(x) is also literal!
    lit_followed_by_lit = 0
    # fraction of literal bytes that are inside Open's literal F-bucket (always!) vs same L-byte run
    # check if a literal visit lies in a maximal block-level BWT interval (constant F and constant L)
    both_FL_run_lit_runs = 0
    both_FL_run_lit_visits = 0
    # exact counts for "does a literal visit leave its F-bucket via a band split?"
    # non-monotone psi jumps (rank_R(psi(i+1)) != rank_R(psi(i)) + 1) inside same F-bucket for literal i
    lit_bucket_skips_by_nonlit = 0
    lit_bucket_skips_by_lit_gap = 0
    # chase 12-segment balance: std/mean of literal fraction across 12 rank-order segments
    seg_lit_min_sum = 0.0
    seg_lit_max_sum = 0.0

    # also count: for literal visits whose F-bucket transition has dq==1, what is dr in R?
    # if dr == 1: straight copy; if dr > 1: skipped over rows in L[y]=c that are NOT adjacent in R? No, qrank only counts R!
    # So dq==1 MEANS consecutive retained rows with L==c, i.e., dr = gap in R between two retained rows with L==c!
    # Whereas dr==1 means consecutive rows in R!
    lit_same_f_dr_eq1 = 0
    lit_same_f_dr_gt1 = 0
    lit_same_f_dq_eq1 = 0
    lit_same_f_dq_gt1 = 0
    # exact word lengths for short/long mean
    # check: literal visit whose x is in a row-order run of width w_x AND psi(x) is in width w_y
    lit_both_w1 = 0
    lit_either_w1 = 0
    lit_both_le2 = 0
    lit_both_le4 = 0
    # exact count of literal rows where x+1 and x are in SAME thin L-run vs different L-runs
    # also: for literal row i in R, is i+1 in same thin L-run AND also literal AND same F?
    lit_in_same_thin_run_adj_q1 = 0
    # and what fraction of literal rows have a distinct (F[x], L[x]) vs F[x] alone?
    # plus: in Open's elimination/seal, thin rows between two thick strips form a single initial node
    # (possibly zeroed or merged). Check how many literal visits lie in nodes touched by elimination.
    # For a quick exact proxy: a maximal run of thin rows in row order is an initial thin interval;
    # wait: Open splits initial nodes at thick strips (both ends? No, each strip becomes a node of width w,
    # and thin rows between strips are NOT nodes — wait, elimination works on thick strips and projects onto thin rows!).

    for ord_id in tr:
        b = B.load(ord_id, sset)
        n = b.n
        L = b.L
        T = b.T
        st, ln, bt = b.runs()
        # per-row thin-run width and run id
        is_thin_run = ln <= 16
        run_w = np.repeat(ln, ln)
        run_id = np.repeat(np.arange(len(ln), dtype=np.int32), ln)
        mask = run_w <= 16
        primary_was_thick = not mask[b.p]
        mask[b.p] = True
        srt = np.flatnonzero(mask)
        m = len(srt)
        rank = np.full(n, -1, np.int32)
        rank[srt] = np.arange(m, dtype=np.int32)

        # psi and tour
        psi = b.psi()
        F = b.F()
        lcp = b.lcp.astype(np.int64)

        rows, times, lens = b.tour(mask)
        assert len(rows) == m
        lit_t = lens == 1
        short_t = (lens > 1) & (lens <= 16)
        long_t = lens > 16
        n_lit = int(lit_t.sum())
        n_short = int(short_t.sum())
        n_long = int(long_t.sum())

        n_tot += n
        m_tot += m
        lit_tot += n_lit
        short_tot += n_short
        long_tot += n_long

        blk_lit_frac.append(n_lit / m)
        blk_lit_bfrac.append(n_lit / n)
        blk_nm.append(n / m)
        blk_cluster.append((n_lit / m) / (m / n))
        blk_m.append(m)

        for bi, (lo, hi, _) in enumerate(LEN_BINS):
            sel = (lens >= lo) & (lens <= hi)
            bin_v[bi] += int(sel.sum())
            bin_b[bi] += int(lens[sel].sum())

        # map tour order -> R-rank order
        r_of = rank[rows]
        inv_r = np.empty(m, np.int32)
        inv_r[r_of] = np.arange(m, dtype=np.int32)  # tour index of R-rank i

        wl_r = np.empty(m, np.int32)
        wl_r[r_of] = lens
        lit_r = wl_r == 1
        short_r = (wl_r > 1) & (wl_r <= 16)
        long_r = wl_r > 16

        # next R-rank in tour order (for every R-rank i)
        nxt_row_t = np.roll(rows, -1)
        nxt_rank_r = np.empty(m, np.int32)
        nxt_rank_r[r_of] = rank[nxt_row_t]

        # queue ranks
        Ls = L[srt].astype(np.int32)
        o_L = np.argsort(Ls, kind="stable")
        starts_L = np.searchsorted(Ls[o_L], np.arange(256))
        qr_r = np.empty(m, np.int32)
        qr_r[o_L] = np.arange(m, dtype=np.int32) - starts_L[Ls[o_L]]
        nxt_qr_r = qr_r[nxt_rank_r]

        Fs = F[srt].astype(np.int32)
        ws = run_w[srt].astype(np.int32)
        # destination width: for lit visits, psi[srt] == srt[nxt_rank_r]
        lit_idx_r = np.flatnonzero(lit_r)
        dst_r_lit = nxt_rank_r[lit_idx_r]
        dst_row_lit = srt[dst_r_lit]
        assert np.array_equal(psi[srt[lit_idx_r]], dst_row_lit)

        # width cross-tab
        wx = np.array([width_bin(int(x)) for x in ws[lit_idx_r]]) if False else np.searchsorted([1, 2, 4, 8, 16], ws[lit_idx_r])
        wy = np.searchsorted([1, 2, 4, 8, 16], run_w[dst_row_lit])
        np.add.at(w_xtab, (wx, wy), 1)
        w_all_bin = np.searchsorted([1, 2, 4, 8, 16], ws)
        np.add.at(w_all_thin, w_all_bin, 1)
        np.add.at(w_lit_src, wx, 1)
        np.add.at(w_lit_dst, wy, 1)
        lit_both_w1 += int(((ws[lit_idx_r] == 1) & (run_w[dst_row_lit] == 1)).sum())
        lit_either_w1 += int(((ws[lit_idx_r] == 1) | (run_w[dst_row_lit] == 1)).sum())
        lit_both_le2 += int(((ws[lit_idx_r] <= 2) & (run_w[dst_row_lit] <= 2)).sum())
        lit_both_le4 += int(((ws[lit_idx_r] <= 4) & (run_w[dst_row_lit] <= 4)).sum())

        # byte stats
        lb = Fs[lit_idx_r]
        bc_lit = np.bincount(lb, minlength=256)
        lit_byte_counts += bc_lit
        bc_all = np.bincount(T, minlength=256)
        all_byte_counts += bc_all
        h1_lit_w += n_lit * entropy_from_counts(bc_lit)
        h1_all_w += n * entropy_from_counts(bc_all)

        # same byte stats
        same_prev_byte += int((Fs[lit_idx_r] == Ls[lit_idx_r]).sum())
        same_next_byte += int((Fs[lit_idx_r] == Fs[dst_r_lit]).sum())
        if primary_was_thick and wl_r[rank[b.p]] == 1:
            primary_lit += 1

        # consecutive lit in tour order
        prev_lit = np.roll(lit_t, 1)
        lit_followed_by_lit += int((lit_t & prev_lit).sum())
        prev_was_lit_tot += int(lit_t.sum())
        # bigram entropy H(T[t_i] | T[t_{i-1}]) on literal visits whose prev visit was also lit
        pair_mask = lit_t & prev_lit
        if pair_mask.any():
            b0 = F[rows[np.roll(pair_mask, -1)]]
            b1 = F[rows[pair_mask]]
            # use (prev, cur)
            b0 = F[np.roll(rows, 1)[pair_mask]].astype(np.int32)
            b1 = F[rows[pair_mask]].astype(np.int32)
            joint = np.bincount(b0 * 256 + b1, minlength=65536)
            marg = np.bincount(b0, minlength=256)
            h2_lit_w += int(pair_mask.sum()) * (entropy_from_counts(joint) - entropy_from_counts(marg))

        # streaks in text order
        edges = np.flatnonzero(np.diff(np.concatenate(([0], lit_t.astype(np.int8), [0]))))
        streaks = edges[1::2] - edges[::2]
        streak_count += len(streaks)
        if len(streaks):
            streak_max = max(streak_max, int(streaks.max()))
            for s_len in streaks:
                bi = 0 if s_len == 1 else 1 if s_len <= 3 else 2 if s_len <= 7 else 3 if s_len <= 15 else 4 if s_len <= 31 else 5
                streak_hist[bi] += 1
                streak_visits[bi] += int(s_len)
        # streak word dedup (exact length 4 and length 8 prefixes of streaks >= 4 / >= 8)
        s4_set = set()
        s8_set = set()
        lit_bytes_t = F[rows].tobytes()
        for a, e in zip(edges[::2], edges[1::2]):
            if e - a >= 4:
                s4_tot += 1
                s4_set.add(lit_bytes_t[a:a + 4])
            if e - a >= 8:
                s8_tot += 1
                s8_set.add(lit_bytes_t[a:a + 8])
        s4_uniq += len(s4_set)
        s8_uniq += len(s8_set)

        # F-bucket monotonicity & gap entropy for adjacent literal visits
        both_lit_adj = lit_r[:-1] & lit_r[1:] & (Fs[:-1] == Fs[1:])
        lit_pair_total += int(both_lit_adj.sum())
        if both_lit_adj.any():
            dq = nxt_qr_r[1:][both_lit_adj] - nxt_qr_r[:-1][both_lit_adj]
            dr = nxt_rank_r[1:][both_lit_adj] - nxt_rank_r[:-1][both_lit_adj]
            assert (dq >= 1).all() and (dr >= 1).all()
            lit_same_f_dq_eq1 += int((dq == 1).sum())
            lit_same_f_dq_gt1 += int((dq > 1).sum())
            lit_same_f_dr_eq1 += int((dr == 1).sum())
            lit_same_f_dr_gt1 += int((dr > 1).sum())
            lit_qrank_gap_sum += float(dq.sum())
            # Shannon entropy of dq and dr
            lit_qrank_gap_bits += len(dq) * entropy_from_counts(np.bincount(np.minimum(dq, 4096)))
            lit_rrank_gap_bits += len(dr) * entropy_from_counts(np.bincount(np.minimum(dr, 4096)))
            same_run_adj = run_id[srt[1:]][both_lit_adj] == run_id[srt[:-1]][both_lit_adj]
            lit_in_same_thin_run_adj_q1 += int((same_run_adj & (dq == 1)).sum())
            # when dq > 1, what lies between in R? Always non-literal rows or thick-strip-reached rows in bucket F
            lit_bucket_skips_by_lit_gap += int((dq > 1).sum())

        # row-order literal runs
        re = np.flatnonzero(np.diff(np.concatenate(([0], lit_r.astype(np.int8), [0]))))
        rlens = re[1::2] - re[::2]
        r_lit_runs_cnt += len(rlens)
        r_lit_runs_ge4 += int((rlens >= 4).sum())
        r_lit_runs_ge16 += int((rlens >= 16).sum())
        r_lit_visits_in_ge4 += int(rlens[rlens >= 4].sum())
        r_lit_visits_in_ge16 += int(rlens[rlens >= 16].sum())

        # thin L-run purity (all rows in thin run literal / mixed / none)
        rids_r = run_id[srt]
        # group by rids_r (already sorted!)
        re_rid = np.flatnonzero(np.diff(rids_r)) + 1
        starts_rid = np.concatenate(([0], re_rid))
        ends_rid = np.concatenate((re_rid, [m]))
        counts_rid = ends_rid - starts_rid
        lit_sums = np.add.reduceat(lit_r.astype(np.int32), starts_rid)
        all_l = lit_sums == counts_rid
        no_l = lit_sums == 0
        mix_l = ~all_l & ~no_l
        thin_run_all_lit_runs += int(all_l.sum())
        thin_run_all_lit_visits += int(lit_sums[all_l].sum())
        thin_run_mixed_runs += int(mix_l.sum())
        thin_run_mixed_visits_lit += int(lit_sums[mix_l].sum())
        thin_run_no_lit_runs += int(no_l.sum())

        # maximal literal bands & (F, L) pure bands
        same_word_lit = lit_r[1:] & lit_r[:-1] & (Fs[1:] == Fs[:-1]) & (nxt_qr_r[1:] == nxt_qr_r[:-1] + 1)
        nb_lit_max = n_lit - int(same_word_lit.sum())
        max_lit_bands += nb_lit_max
        # also non-literal maximal band starts (for ratio)
        # upper bound without word compare: split if wl differs or nxt_qr != prev + 1 or F differs
        # (we already have exact bands_max from base-x1-all.tsv; just record lit here)
        # FL-pure thin runs that are all-literal
        fl_key = (Fs << 8) | Ls
        diff_fl = np.flatnonzero(np.diff(fl_key)) + 1
        s_fl = np.concatenate(([0], diff_fl))
        e_fl = np.concatenate((diff_fl, [m]))
        c_fl = e_fl - s_fl
        l_fl = np.add.reduceat(lit_r.astype(np.int32), s_fl)
        all_fl = l_fl == c_fl
        both_FL_run_lit_runs += int(all_fl.sum())
        both_FL_run_lit_visits += int(l_fl[all_fl].sum())

        # adjacency to thick strip in row order (srt[i]-1 or srt[i]+1 is not in mask)
        row_lit = srt[lit_idx_r]
        prev_thick = (row_lit > 0) & (~mask[np.maximum(row_lit - 1, 0)])
        next_thick = (row_lit + 1 < n) & (~mask[np.minimum(row_lit + 1, n - 1)])
        adj_thick_src_lit += int((prev_thick | next_thick).sum())
        dprev_t = (dst_row_lit > 0) & (~mask[np.maximum(dst_row_lit - 1, 0)])
        dnext_t = (dst_row_lit + 1 < n) & (~mask[np.minimum(dst_row_lit + 1, n - 1)])
        adj_thick_dst_lit += int((dprev_t | dnext_t).sum())

        # 64 B cache-line purity of links (16 u32/line)
        nlines = m // 16
        if nlines:
            lmat = lit_r[: nlines * 16].reshape(nlines, 16).sum(axis=1)
            line_all_lit += int((lmat == 16).sum())
            line_all_nonlit += int((lmat == 0).sum())
            line_mixed += int(((lmat > 0) & (lmat < 16)).sum())

        # 64 B cache-line purity of tour page tape (32 u16/line)
        ntlines = m // 32
        if ntlines:
            tmat = lit_t[: ntlines * 32].reshape(ntlines, 32).sum(axis=1)
            tline_all_lit += int((tmat == 32).sum())
            tline_all_nonlit += int((tmat == 0).sum())
            tline_mixed += int(((tmat > 0) & (tmat < 32)).sum())

        # hop distance in R-rank for lit/short/long
        cur_r = np.arange(m, dtype=np.int64)
        nxt_r = nxt_rank_r.astype(np.int64)
        d_r = nxt_r - cur_r
        ad_r = np.abs(d_r)
        byte_d = ad_r * 4  # u32 links
        for k, sel in (("lit", lit_r), ("short", short_r), ("long", long_r)):
            hs = hop_stats[k]
            cnt = int(sel.sum())
            hs["n"] += cnt
            hs["same_line"] += int(((cur_r[sel] >> 4) == (nxt_r[sel] >> 4)).sum())
            hs["same_4k"] += int(((cur_r[sel] >> 10) == (nxt_r[sel] >> 10)).sum())
            hs["within_32k_b"] += int((byte_d[sel] <= 32768).sum())
            hs["within_256k_b"] += int((byte_d[sel] <= 262144).sum())
            hs["fwd"] += int((d_r[sel] > 0).sum())
            hs["delta_sum"] += float(ad_r[sel].sum())

        # chase 12 rank-order segment literal fraction spread
        seg_fracs = []
        for si in range(12):
            a = si * m // 12
            e = (si + 1) * m // 12
            seg_fracs.append(float(lit_r[a:e].mean()))
        seg_lit_min_sum += min(seg_fracs)
        seg_lit_max_sum += max(seg_fracs)

        # LCP oracle diagnostic at x and psi(x)
        lcp_x = lcp[srt]
        lcp_bx = np.searchsorted([0, 1, 3, 7, 15], lcp_x)
        np.add.at(lcp_bins_lit, lcp_bx[lit_r], 1)
        np.add.at(lcp_bins_non, lcp_bx[~lit_r], 1)
        lcp_d_lit = lcp[dst_row_lit]
        lcp_bd_lit = np.searchsorted([0, 1, 3, 7, 15], lcp_d_lit)
        np.add.at(lcp_dst_lit, lcp_bd_lit, 1)

    nb = len(tr)
    print(f"=== {sset.upper()} TRAIN/DEV ({nb} blocks, n={n_tot:,}, m={m_tot:,}, n/m={n_tot/m_tot:.4f}) ===")
    print(f"lit={lit_tot:,} ({100*lit_tot/m_tot:.2f}% visits, {100*lit_tot/n_tot:.2f}% B) "
          f"short={short_tot:,} ({100*short_tot/m_tot:.2f}% v) long={long_tot:,} ({100*long_tot/m_tot:.2f}% v)")
    print(f"per-block lit_frac: min={min(blk_lit_frac):.4f} p10={np.percentile(blk_lit_frac,10):.4f} "
          f"p50={np.median(blk_lit_frac):.4f} p90={np.percentile(blk_lit_frac,90):.4f} max={max(blk_lit_frac):.4f}")
    print(f"per-block lit_bytes_frac: p10={np.percentile(blk_lit_bfrac,10):.4f} "
          f"p50={np.median(blk_lit_bfrac):.4f} p90={np.percentile(blk_lit_bfrac,90):.4f}")
    print(f"per-block clustering P(lit)/(m/n): p10={np.percentile(blk_cluster,10):.2f}x "
          f"p50={np.median(blk_cluster):.2f}x p90={np.percentile(blk_cluster,90):.2f}x  "
          f"global={((lit_tot/m_tot)/(m_tot/n_tot)):.2f}x  (marginal m/n={m_tot/n_tot:.4f})")

    print("\n-- 1. Visit length distribution --")
    print(f"{'len':>8} {'visits':>12} {'%vis':>7} {'bytes':>13} {'%bytes':>7} {'meanB':>7}")
    for bi, (_, _, lbl) in enumerate(LEN_BINS):
        v, bb = int(bin_v[bi]), int(bin_b[bi])
        print(f"{lbl:>8} {v:>12,} {100*v/m_tot:>6.2f}% {bb:>13,} {100*bb/n_tot:>6.2f}% {bb/max(v,1):>7.2f}")

    print("\n-- 2. Causal anatomy: thin-run width at x (row) vs psi(x) (col) for literal visits --")
    wlabels = ["w=1", "w=2", "w=3-4", "w=5-8", "w=9-16"]
    print(f"P(is_lit | width(x)): " + "  ".join(f"{wlabels[i]}={100*w_lit_src[i]/max(w_all_thin[i],1):.1f}% ({w_lit_src[i]:,}/{w_all_thin[i]:,})" for i in range(5)))
    print(f"lit dst width(psi(x)): " + "  ".join(f"{wlabels[i]}={100*w_lit_dst[i]/lit_tot:.1f}%" for i in range(5)))
    print(f"lit both w=1: {100*lit_both_w1/lit_tot:.2f}% | either w=1: {100*lit_either_w1/lit_tot:.2f}% | both <=2: {100*lit_both_le2/lit_tot:.2f}% | both <=4: {100*lit_both_le4/lit_tot:.2f}%")
    print("  x\\psi   " + " ".join(f"{l:>8}" for l in wlabels))
    for i in range(5):
        print(f"  {wlabels[i]:<6}  " + " ".join(f"{100*w_xtab[i,j]/lit_tot:>7.2f}%" for j in range(5)))

    print("\n-- 3. Local byte/run/adjacency properties of literal visits --")
    print(f"F[x]==L[x] (same prev byte): {100*same_prev_byte/lit_tot:.2f}% | F[x]==F[psi(x)] (RLE output run): {100*same_next_byte/lit_tot:.2f}%")
    print(f"P(next visit is lit | lit): {100*lit_followed_by_lit/lit_tot:.2f}% (vs marginal {100*lit_tot/m_tot:.2f}%)")
    print(f"primary_was_thick & lit: {primary_lit}/{nb}")
    print(f"adj to thick strip in row order: src={100*adj_thick_src_lit/lit_tot:.2f}% dst={100*adj_thick_dst_lit/lit_tot:.2f}%")
    print(f"thin L-run purity: all-lit runs={thin_run_all_lit_runs:,} ({100*thin_run_all_lit_visits/lit_tot:.2f}% of lit visits), "
          f"mixed={thin_run_mixed_runs:,} ({100*thin_run_mixed_visits_lit/lit_tot:.2f}% of lit visits), no-lit={thin_run_no_lit_runs:,}")
    print(f"pure (F,L) all-lit runs: {both_FL_run_lit_runs:,} ({100*both_FL_run_lit_visits/lit_tot:.2f}% of lit visits)")
    print(f"maximal literal bands: {max_lit_bands:,} ({lit_tot/max_lit_bands:.2f} lit visits/max band)")

    print("\n-- 4. Text-order literal streaks --")
    slabels = ["1", "2-3", "4-7", "8-15", "16-31", ">=32"]
    print(f"total streaks={streak_count:,}, mean={lit_tot/streak_count:.3f}, max={streak_max}")
    for i, sl in enumerate(slabels):
        print(f"  streak {sl:>5}: {streak_hist[i]:>9,} streaks ({100*streak_hist[i]/streak_count:>5.2f}%), "
              f"{streak_visits[i]:>10,} visits ({100*streak_visits[i]/lit_tot:>5.2f}% of lit)")
    print(f"streak 4B prefix uniq: {s4_uniq:,}/{s4_tot:,} ({100*s4_uniq/max(s4_tot,1):.2f}%) | 8B prefix uniq: {s8_uniq:,}/{s8_tot:,} ({100*s8_uniq/max(s8_tot,1):.2f}%)")

    print("\n-- 5. Information content & monotonicity --")
    print(f"H1(all T bytes)={h1_all_w/n_tot:.3f} b/B | H1(lit byte)={h1_lit_w/lit_tot:.3f} b/lit | "
          f"H(lit | prev lit)={h2_lit_w/max(lit_followed_by_lit,1):.3f} b/lit")
    top16 = np.argsort(lit_byte_counts)[::-1][:16]
    print(f"top-16 lit bytes cover {100*lit_byte_counts[top16].sum()/lit_tot:.2f}% of lit visits: "
          + " ".join(f"{repr(chr(c))[1:-1]}({100*lit_byte_counts[c]/lit_tot:.1f}%)" if 32 <= c < 127 else f"0x{c:02x}({100*lit_byte_counts[c]/lit_tot:.1f}%)" for c in top16[:10]))
    print(f"active lit bytes (global): {int((lit_byte_counts > 0).sum())}/256")
    print(f"adj literal pairs in same F-bucket: {lit_pair_total:,} ({100*lit_pair_total/lit_tot:.2f}% of lit visits)")
    print(f"  dq==1: {lit_same_f_dq_eq1:,} ({100*lit_same_f_dq_eq1/lit_pair_total:.2f}%), dq>1: {lit_same_f_dq_gt1:,} ({100*lit_same_f_dq_gt1/lit_pair_total:.2f}%), mean dq={lit_qrank_gap_sum/lit_pair_total:.4f}")
    print(f"  dr==1: {lit_same_f_dr_eq1:,} ({100*lit_same_f_dr_eq1/lit_pair_total:.2f}%), dr>1: {lit_same_f_dr_gt1:,} ({100*lit_same_f_dr_gt1/lit_pair_total:.2f}%)")
    print(f"  same thin L-run & dq==1: {lit_in_same_thin_run_adj_q1:,} ({100*lit_in_same_thin_run_adj_q1/lit_pair_total:.2f}%)")
    print(f"  H(dq gap)={lit_qrank_gap_bits/lit_pair_total:.4f} bits/pair | H(dr gap)={lit_rrank_gap_bits/lit_pair_total:.4f} bits/pair")
    print(f"row-order lit runs: {r_lit_runs_cnt:,}, mean={lit_tot/r_lit_runs_cnt:.2f} | >=4: {100*r_lit_visits_in_ge4/lit_tot:.2f}% of lit | >=16: {100*r_lit_visits_in_ge16/lit_tot:.2f}% of lit")

    print("\n-- 6. Physical layout & dependency depth --")
    tot_l = line_all_lit + line_all_nonlit + line_mixed
    print(f"links 64B lines (16 u32): all-lit={100*line_all_lit/tot_l:.2f}%, mixed={100*line_mixed/tot_l:.2f}%, all-nonlit={100*line_all_nonlit/tot_l:.2f}% ({tot_l:,} lines)")
    tot_tl = tline_all_lit + tline_all_nonlit + tline_mixed
    print(f"tour tape 64B lines (32 u16): all-lit={100*tline_all_lit/tot_tl:.2f}%, mixed={100*tline_mixed/tot_tl:.2f}%, all-nonlit={100*tline_all_nonlit/tot_tl:.2f}% ({tot_tl:,} lines)")
    print(f"12-seg lit_frac mean min={seg_lit_min_sum/nb:.4f}, max={seg_lit_max_sum/nb:.4f}")
    for k in ("lit", "short", "long"):
        hs = hop_stats[k]
        c = hs["n"]
        print(f"  hop {k:>5}: mean|dR|={hs['delta_sum']/c:>8.1f}  same64B={100*hs['same_line']/c:>5.2f}%  "
              f"same4K={100*hs['same_4k']/c:>5.2f}%  <=32KB={100*hs['within_32k_b']/c:>5.2f}%  <=256KB={100*hs['within_256k_b']/c:>5.2f}%  fwd={100*hs['fwd']/c:>5.2f}%")

    print("\n-- 7. LCP oracle diagnostic (context length) --")
    llabels = ["0", "1", "2-3", "4-7", "8-15", ">=16"]
    print("  lcp(x)   lit: " + " ".join(f"{llabels[i]}={100*lcp_bins_lit[i]/lit_tot:.1f}%" for i in range(6)))
    non_tot = m_tot - lit_tot
    print("  lcp(x)   non: " + " ".join(f"{llabels[i]}={100*lcp_bins_non[i]/non_tot:.1f}%" for i in range(6)))
    print("  lcp(psi) lit: " + " ".join(f"{llabels[i]}={100*lcp_dst_lit[i]/lit_tot:.1f}%" for i in range(6)))


if __name__ == "__main__":
    sset = sys.argv[1] if len(sys.argv) > 1 else "x1"
    lim = int(sys.argv[2]) if len(sys.argv) > 2 else None
    analyze_set(sset, lim)
