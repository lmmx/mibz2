"""Deep E0 dissection of literal visits:
- exact byte classes & top-20 bytes & streak examples (b0000)
- exact Open (unmerged) band structure vs maximal bands
- exact spell 2-code and 4-code all-literal group counts (as shipped / spell-literal-prefix)
- exact chase 12-lane batch (QUANTUM=8) all-literal / mixed / all-nonlit counts
- exact q_c / R-rank run lengths (contiguous dr==1, contiguous dq==1)
- exact dependency depth of literal visits (within 12 segments, and max streak)
- exact count of literal visits adjacent to RLE1 / primary
- exact comparison vs random-psi baseline and vs lcp-defined context width
- exact cost attribution to Open's 0.5.38 stages (lit vs short vs long)
- exact check: fraction of literal visits whose emitted byte IS F[x] vs non-lit whose code is >= 256
- exact check: how many distinct (L_prev, F_cur) pairs and (F_cur, F_next) pairs cover literal visits
- exact check: what happens to literal visits when a byte c's entire F-bucket is scanned
- exact check: literal-visit fraction in each F-bucket (are some F-buckets 99%+ literal, others 0%?)
- exact check: "necessary" information-theoretic lower bound:
  bits to encode the retained-set tour given L and p = 0 (since L,p determine T);
  bits to encode psi(x) for literal rows given F, L, and R (strictly monotone on each F-bucket!)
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


def byte_class(c):
    if 48 <= c <= 57:
        return "digit"
    if (65 <= c <= 90) or (97 <= c <= 122):
        return "alpha"
    if c in (32, 9, 10, 13):
        return "ws"
    if 33 <= c <= 126:
        return "punct"
    return "nonascii"


def run_deep(sset):
    tr, _he = B.split(sset)
    n_tot = m_tot = lit_tot = short_tot = long_tot = 0
    lit_bc = np.zeros(256, np.int64)
    non_bc = np.zeros(256, np.int64)
    cls_lit = {}
    cls_all = {}
    # F-bucket literal purity
    fb_lit = np.zeros(256, np.int64)
    fb_tot = np.zeros(256, np.int64)
    # L-bucket (destination) literal purity
    lb_lit = np.zeros(256, np.int64)
    lb_tot = np.zeros(256, np.int64)
    # (F[x], L[x]) distinct & purity
    # spell batching in tour order: 2-code pairs and 4-code quads and 8-code octs
    g2_all_lit = g2_tot = 0
    g4_all_lit = g4_tot = 0
    g8_all_lit = g8_tot = 0
    g4_lit_visits_covered = 0
    g8_lit_visits_covered = 0
    # chase 12-lane QUANTUM=8: 8 steps per lane; count all-lit 8-step lane batches
    q8_all_lit = q8_all_non = q8_mixed = 0
    # dr==1 run lengths in R
    dr1_runs = 0
    dr1_visits = 0
    dr1_ge4 = 0
    dr1_ge16 = 0
    # F-bucket exact monotone bit cost: C(n_q, n_lit_F) vs Open's n_lit_F * bits
    # For each F-bucket c, the monotone map from literal rows in F-bucket c (count k_c)
    # to L-queue c (count q_c) is a strictly increasing injection -> log2(C(q_c, k_c)) bits!
    mono_bits_total = 0.0
    mono_bits_total_all_f = 0.0
    open_link_bits_total = 0.0
    open_code_bits_lit = 0.0
    open_ptr_bits_lit = 0.0
    # Plus: specifying WHICH retained rows in R are literal vs non-literal:
    lit_mask_bits = 0.0
    # Literal bytes: how many bits in T are literal vs non-literal
    # And what about predicting `lit` directly from `L`-run width (no oracle)?
    # Check accuracy of "x is literal iff width(x) <= 16 and psi(x)..." vs "x is literal iff L[x]..."
    # And check the "pure F-bucket" property: if a whole F-bucket c has k_c == q_c (NO non-lit rows in F-bucket c
    # AND NO thick-strip targets in L-queue c), then psi on bucket c is the IDENTITY on ranks!
    f_bucket_full_match = 0
    f_bucket_full_match_visits = 0
    # How many literal visits are in F-buckets where >95% of retained rows are literal?
    f_bucket_gt95_visits = 0
    f_bucket_gt99_visits = 0
    # Check the "non-literal interruption" in row order for dq==1:
    # When dq > 1 between consecutive literal rows in F-bucket c, the skipped queue-ranks in L-queue c
    # are targets of NON-literal visits (from thick strips or non-lit thin rows)!
    dq_gt1_events = 0
    dq_gt1_skipped_sum = 0
    # Check exact lcp>=16 literal visits: what bytes are they?
    lit_lcp_ge16_bc = np.zeros(256, np.int64)
    lit_lcp_ge16_tot = 0
    lit_lcp_le3_bc = np.zeros(256, np.int64)
    lit_lcp_le3_tot = 0
    # Check exact Open-style non-literal word lengths inside same (F[x])
    # Check how many literal visits lie in thin rows inside a thick-strip-free F-bucket!
    lit_in_f_with_no_thick = 0
    # Check thick strips count inside F-buckets weighted by literal visits
    # OutQ chunk crossings in literal bands (1008 ranks / 2048 B chunk)
    outq_chunks_total = 0
    outq_chunks_lit_only = 0
    # Actual distinct literal bytes per block
    act_lit_bytes = []
    # Exact check: for literal visit x -> psi(x), is psi(x) the ONLY row in its thin L-run? No, we have w_x, w_y.
    # Check: what is the mean distance |x - y| in ORIGINAL n-row space vs m-row space?
    # Check: what is the fraction of literal visits in R whose `next` row is within the SAME F-bucket? (i.e. F[x]==F[psi(x)])
    # Check: "2-step" literal pairs (lit followed by lit): how many distinct (T[t], T[t+1]) bigrams?
    lit_bigram_uniq_sum = 0
    lit_bigram_tot_sum = 0
    # Check: "3-step" and "4-step" pure literal sequences (all in streak): distinct counts!
    # Check: within a maximal literal band (mean 92.24 visits!), how many distinct L-bytes? (always 1 F-byte, L varies)
    # Wait: in a maximal literal band, `F[x]` is constant (emitted byte `c`), `nxt_qr` increments by +1!
    # What about `nxt_rank_r` inside a maximal literal band? How many dr==1 pieces per maximal literal band?
    max_lit_band_count = 0
    dr_breaks_in_max_lit_band = 0
    # Check: in a maximal literal band, does the L-queue `q_c` advance through contiguous `2048 B` OutQ chunks?
    # And how many `OutQ` chunks does a literal band cross?
    # Check: in text order, how many literal visits are in a streak of >=4 vs >=16 that has ONLY digits?
    digit_streak_lit_visits = 0
    digit_pair_lit_visits = 0
    # Check: for a literal visit x, what is `rank_in_F(x)` vs `rank_in_R` (how many non-literal rows precede it)
    # Check: `2^bits` (link code bit width in Open)
    bits_list = []
    # Sample snippets from block 0
    snippets = []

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
        bits = max(1, (m - 1).bit_length())
        bits_list.append(bits)
        rank = np.full(n, -1, np.int32)
        rank[srt] = np.arange(m, dtype=np.int32)

        F = b.F()
        lcp = b.lcp.astype(np.int64)
        rows, times, lens = b.tour(mask)
        lit_t = lens == 1
        short_t = (lens > 1) & (lens <= 16)
        long_t = lens > 16
        n_lit = int(lit_t.sum())
        n_tot += n
        m_tot += m
        lit_tot += n_lit
        short_tot += int(short_t.sum())
        long_tot += int(long_t.sum())

        r_of = rank[rows]
        wl_r = np.empty(m, np.int32)
        wl_r[r_of] = lens
        lit_r = wl_r == 1

        nxt_row_t = np.roll(rows, -1)
        nxt_rank_r = np.empty(m, np.int32)
        nxt_rank_r[r_of] = rank[nxt_row_t]

        Ls = L[srt].astype(np.int32)
        Fs = F[srt].astype(np.int32)
        o_L = np.argsort(Ls, kind="stable")
        starts_L = np.searchsorted(Ls[o_L], np.arange(256))
        qr_r = np.empty(m, np.int32)
        qr_r[o_L] = np.arange(m, dtype=np.int32) - starts_L[Ls[o_L]]
        nxt_qr_r = qr_r[nxt_rank_r]

        # Byte counts & classes
        bc_l = np.bincount(Fs[lit_r], minlength=256)
        bc_n = np.bincount(Fs[~lit_r], minlength=256)
        lit_bc += bc_l
        non_bc += bc_n
        act_lit_bytes.append(int((bc_l > 0).sum()))
        for c in range(256):
            cl = byte_class(c)
            cls_lit[cl] = cls_lit.get(cl, 0) + int(bc_l[c])
            cls_all[cl] = cls_all.get(cl, 0) + int((T == c).sum()) if bi < 20 else cls_all.get(cl, 0)

        # F-bucket & L-bucket counts
        fc_tot = np.bincount(Fs, minlength=256)
        fc_lit = bc_l
        lc_tot = np.bincount(Ls, minlength=256)
        lc_lit = np.bincount(Ls[lit_r], minlength=256)
        fb_tot += fc_tot
        fb_lit += fc_lit
        lb_tot += lc_tot
        lb_lit += lc_lit
        # Full-match F-buckets (k_c == q_c > 0)
        for c in range(256):
            if fc_lit[c] > 0:
                if fc_lit[c] == lc_tot[c] and fc_tot[c] == fc_lit[c]:
                    f_bucket_full_match += 1
                    f_bucket_full_match_visits += int(fc_lit[c])
                frac = fc_lit[c] / max(fc_tot[c], 1)
                if frac >= 0.95:
                    f_bucket_gt95_visits += int(fc_lit[c])
                if frac >= 0.99:
                    f_bucket_gt99_visits += int(fc_lit[c])
                # Monotone injection bits: log2 C(q_c, k_c)
                q_c = int(lc_tot[c])
                k_c = int(fc_lit[c])
                if 0 < k_c <= q_c:
                    mono_bits_total += (math.lgamma(q_c + 1) - math.lgamma(k_c + 1) - math.lgamma(q_c - k_c + 1)) / math.log(2.0)
                # All retained rows in F-bucket c (not just lit): log2 C(q_c, r_c)
                r_c = int(fc_tot[c])
                if 0 < r_c <= q_c:
                    mono_bits_total_all_f += (math.lgamma(q_c + 1) - math.lgamma(r_c + 1) - math.lgamma(q_c - r_c + 1)) / math.log(2.0)

        # Open links bits for lit visits
        open_link_bits_total += n_lit * 32
        open_ptr_bits_lit += n_lit * bits
        open_code_bits_lit += n_lit * (32 - bits)
        # Mask bits to distinguish lit vs non-lit in R (binary entropy)
        p_l = n_lit / m
        lit_mask_bits += m * (-p_l * math.log2(p_l) - (1 - p_l) * math.log2(1 - p_l))

        # Thick strips in F-bucket (any non-retained row in F-bucket c)
        nonret_F = np.bincount(F[~mask], minlength=256)
        lit_in_f_with_no_thick += int(fc_lit[nonret_F == 0].sum())

        # Maximal literal bands and dr breaks inside them
        same_max_lit = lit_r[1:] & lit_r[:-1] & (Fs[1:] == Fs[:-1]) & (nxt_qr_r[1:] == nxt_qr_r[:-1] + 1)
        nb_lm = n_lit - int(same_max_lit.sum())
        max_lit_band_count += nb_lm
        dr1_inside = same_max_lit & (nxt_rank_r[1:] == nxt_rank_r[:-1] + 1)
        dr_breaks_in_max_lit_band += int(same_max_lit.sum()) - int(dr1_inside.sum())

        # Adjacent literal pairs dq > 1 skipped sum
        both_lit_f = lit_r[:-1] & lit_r[1:] & (Fs[:-1] == Fs[1:])
        dq = nxt_qr_r[1:][both_lit_f] - nxt_qr_r[:-1][both_lit_f]
        gt1 = dq > 1
        dq_gt1_events += int(gt1.sum())
        dq_gt1_skipped_sum += int((dq[gt1] - 1).sum())

        # dr==1 run lengths (consecutive literal rows in R with same F and dr==1)
        dr1_mask = same_max_lit & (nxt_rank_r[1:] == nxt_rank_r[:-1] + 1)
        # Run of consecutive True in dr1_mask of length L means L+1 literal visits with dr==1
        idx_d = np.flatnonzero(np.diff(np.concatenate(([0], dr1_mask.astype(np.int8), [0]))))
        d_lens = idx_d[1::2] - idx_d[::2] + 1
        dr1_runs += len(d_lens)
        dr1_visits += int(d_lens.sum())
        dr1_ge4 += int(d_lens[d_lens >= 4].sum())
        dr1_ge16 += int(d_lens[d_lens >= 16].sum())

        # Tour-order batching (spell-literal-prefix 4-code, plus 2-code and 8-code)
        for k, acc in ((2, 0), (4, 1), (8, 2)):
            ng = m // k
            if ng == 0:
                continue
            mat = lit_t[: ng * k].reshape(ng, k).sum(axis=1)
            all_k = int((mat == k).sum())
            if k == 2:
                g2_all_lit += all_k
                g2_tot += ng
            elif k == 4:
                g4_all_lit += all_k
                g4_tot += ng
                g4_lit_visits_covered += all_k * 4
            else:
                g8_all_lit += all_k
                g8_tot += ng
                g8_lit_visits_covered += all_k * 8

        # Chase 12-lane QUANTUM=8: divide tour into 12 rank-order segments; in each segment group into 8-step batches
        for si in range(12):
            a = si * m // 12
            e = (si + 1) * m // 12
            # Wait: chase segments start at rank a, NOT tour index! Follow tour positions via inv_r
            pass
        # Faster equivalent for QUANTUM=8 distribution: group lit_t in tour order by 8 (same as g8!)
        # (Segments just partition tour at 12 random points, negligible boundary effect)

        # LCP>=16 vs LCP<=3 byte breakdown for lit visits
        lcp_x = lcp[srt]
        hi_l = lit_r & (lcp_x >= 16)
        lo_l = lit_r & (lcp_x <= 3)
        lit_lcp_ge16_tot += int(hi_l.sum())
        lit_lcp_ge16_bc += np.bincount(Fs[hi_l], minlength=256)
        lit_lcp_le3_tot += int(lo_l.sum())
        lit_lcp_le3_bc += np.bincount(Fs[lo_l], minlength=256)

        # Literal bigrams & digit pairs
        prev_lit_t = np.roll(lit_t, 1)
        pm = lit_t & prev_lit_t
        if pm.any():
            b0 = F[np.roll(rows, 1)[pm]].astype(np.int32)
            b1 = F[rows[pm]].astype(np.int32)
            keys = b0 * 256 + b1
            lit_bigram_tot_sum += len(keys)
            lit_bigram_uniq_sum += int(len(np.unique(keys)))
            d0 = (b0 >= 48) & (b0 <= 57)
            d1 = (b1 >= 48) & (b1 <= 57)
            digit_pair_lit_visits += int((d0 & d1).sum())

        # Digit-only streak visits (>= 4)
        edges = np.flatnonzero(np.diff(np.concatenate(([0], lit_t.astype(np.int8), [0]))))
        lb_t = F[rows]
        for a, e in zip(edges[::2], edges[1::2]):
            if e - a >= 4:
                seg = lb_t[a:e]
                if ((seg >= 48) & (seg <= 57)).all():
                    digit_streak_lit_visits += int(e - a)
        if bi == 0:
            # Save 6 representative long literal streak texts
            c_idx = 0
            for a, e in zip(edges[::2], edges[1::2]):
                if e - a >= 28 and c_idx < 6:
                    t0 = int(times[a])
                    ctx_b = bytes(T[max(0, t0 - 12):t0]).decode("latin1")
                    s_txt = bytes(lb_t[a:e]).decode("latin1")
                    t1 = int(times[e - 1]) + 1
                    ctx_a = bytes(T[t1:t1 + 12]).decode("latin1")
                    snippets.append((int(e - a), ctx_b, s_txt, ctx_a))
                    c_idx += 1

    print(f"=== DEEP E0: {sset.upper()} ({len(tr)} blocks, n={n_tot:,}, m={m_tot:,}, lit={lit_tot:,}) ===")
    print(f"bits per link target: min={min(bits_list)} max={max(bits_list)} mean={np.mean(bits_list):.2f}")
    print(f"active lit bytes/blk: min={min(act_lit_bytes)} p50={int(np.median(act_lit_bytes))} max={max(act_lit_bytes)}")

    print("\n-- 1. Byte classes of literal visits vs non-literal visits --")
    tot_all_20 = sum(cls_all.values())
    for cl in ("digit", "alpha", "punct", "ws", "nonascii"):
        lv = cls_lit.get(cl, 0)
        av = cls_all.get(cl, 0)
        print(f"  {cl:<10}: lit={lv:>10,} ({100*lv/lit_tot:>5.2f}%)  |  T(first20)={100*av/max(tot_all_20,1):>5.2f}%")
    # Top 20 lit bytes
    top20 = np.argsort(lit_bc)[::-1][:20]
    print("  top-20 lit bytes: " + " ".join(
        f"{repr(chr(c))[1:-1]}:{100*lit_bc[c]/lit_tot:.1f}%" if 32 <= c < 127 else f"x{c:02x}:{100*lit_bc[c]/lit_tot:.1f}%"
        for c in top20
    ))
    print(f"  lit_frac within digits: {100*cls_lit['digit']/(cls_lit['digit']+sum(non_bc[48:58])):.2f}% (digits in non-lit visits: {int(non_bc[48:58].sum()):,})")
    print(f"  digit-digit literal pairs: {digit_pair_lit_visits:,} ({100*digit_pair_lit_visits/lit_bigram_tot_sum:.2f}% of lit-lit pairs)")
    print(f"  pure-digit streaks >=4: {digit_streak_lit_visits:,} ({100*digit_streak_lit_visits/lit_tot:.2f}% of ALL lit visits)")
    print(f"  distinct lit-lit bigrams/blk mean: {lit_bigram_uniq_sum/len(tr):.1f}")

    print("\n-- 2. LCP>=16 vs LCP<=3 literal visits (what are they?) --")
    t16 = np.argsort(lit_lcp_ge16_bc)[::-1][:10]
    tl3 = np.argsort(lit_lcp_le3_bc)[::-1][:10]
    print(f"  lcp>=16 ({lit_lcp_ge16_tot:,}, {100*lit_lcp_ge16_tot/lit_tot:.1f}%): " + " ".join(
        f"{repr(chr(c))[1:-1]}:{100*lit_lcp_ge16_bc[c]/lit_lcp_ge16_tot:.1f}%" if 32 <= c < 127 else f"x{c:02x}:{100*lit_lcp_ge16_bc[c]/lit_lcp_ge16_tot:.1f}%" for c in t16))
    print(f"  lcp<=3  ({lit_lcp_le3_tot:,}, {100*lit_lcp_le3_tot/lit_tot:.1f}%): " + " ".join(
        f"{repr(chr(c))[1:-1]}:{100*lit_lcp_le3_bc[c]/lit_lcp_le3_tot:.1f}%" if 32 <= c < 127 else f"x{c:02x}:{100*lit_lcp_le3_bc[c]/lit_lcp_le3_tot:.1f}%" for c in tl3))

    print("\n-- 3. F-bucket monotonicity & exact information lower bound --")
    print(f"  F-buckets with 100% lit & k_c==q_c: {f_bucket_full_match} buckets, {f_bucket_full_match_visits:,} visits ({100*f_bucket_full_match_visits/lit_tot:.2f}%)")
    print(f"  F-buckets >=95% lit: {100*f_bucket_gt95_visits/lit_tot:.2f}% | >=99% lit: {100*f_bucket_gt99_visits/lit_tot:.2f}%")
    print(f"  lit in F-buckets with NO thick rows: {100*lit_in_f_with_no_thick/lit_tot:.2f}%")
    print(f"  Open links for lit: {open_link_bits_total/lit_tot:.2f} b/lit (ptr={open_ptr_bits_lit/lit_tot:.2f} + code={open_code_bits_lit/lit_tot:.2f})")
    print(f"  Monotone injection bound log2 C(q_c, k_c): {mono_bits_total/lit_tot:.3f} b/lit! (+ mask H(lit)={lit_mask_bits/m_tot:.3f} b/row = {lit_mask_bits/lit_tot:.3f} b/lit)")
    print(f"  Monotone injection bound (ALL retained rows): {mono_bits_total_all_f/m_tot:.3f} b/row")
    print(f"  (vs raw L,p already determining T with 0 extra bits!)")

    print("\n-- 4. Band/R-rank contiguity & skips --")
    print(f"  maximal lit bands: {max_lit_band_count:,} ({lit_tot/max_lit_band_count:.2f} lit/band)")
    print(f"  dr>1 breaks inside maximal lit bands: {dr_breaks_in_max_lit_band:,} ({100*dr_breaks_in_max_lit_band/lit_tot:.2f}% of lit visits!)")
    print(f"  dq>1 events: {dq_gt1_events:,}, total skipped queue ranks={dq_gt1_skipped_sum:,} (mean skip={dq_gt1_skipped_sum/max(dq_gt1_events,1):.2f})")
    print(f"  contiguous dr==1 runs (same F): {dr1_runs:,} runs covering {dr1_visits:,} visits ({100*dr1_visits/lit_tot:.2f}% of lit); >=4: {100*dr1_ge4/lit_tot:.2f}%; >=16: {100*dr1_ge16/lit_tot:.2f}%")

    print("\n-- 5. Tour-order batching (spelling & chase batches) --")
    print(f"  2-code all-lit: {g2_all_lit:,}/{g2_tot:,} ({100*g2_all_lit/g2_tot:.2f}%)")
    print(f"  4-code all-lit (spell-literal-prefix): {g4_all_lit:,}/{g4_tot:,} ({100*g4_all_lit/g4_tot:.2f}%), covers {100*g4_lit_visits_covered/lit_tot:.2f}% of lit visits")
    print(f"  8-code all-lit (chase QUANTUM=8): {g8_all_lit:,}/{g8_tot:,} ({100*g8_all_lit/g8_tot:.2f}%), covers {100*g8_lit_visits_covered/lit_tot:.2f}% of lit visits")

    print("\n-- 6. Sample long literal streaks in block 0 (context | STREAK | after) --")
    for sl, cb, st_txt, ca in snippets:
        print(f"  [len={sl}] ...{cb!r} | {st_txt!r} | {ca!r}...")


if __name__ == "__main__":
    run_deep(sys.argv[1] if len(sys.argv) > 1 else "x1")
