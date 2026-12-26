"""Quantify exact removable literal visits under repetition / width / representation ceilings,
and verify exact Open band/link/layout counts on TRAIN/DEV (never reads HELD).

Key measurements:
1. Exact literal-stretch repetition ceilings (oracle upper bounds!):
   - Pure-literal visits where row x shares >= K bytes with x-1 or x+1 (max_lcp >= K),
     for K in [2, 4, 8, 12, 16, 24, 32].
   - Among max_lcp >= K literal visits: how many are in a *pure literal* repeated stretch
     of length >= K (i.e. all K consecutive visits in tour order are literal!)?
     Wait: if a 40-byte hash appears 5 times, 1 copy pays 1 visit (or 40 bytes) and 4 copies pay 1 visit = saves 4*39!
     Or if using a dictionary of repeated literal stretches >= K bytes:
     exact net visits removed = (sum of len(s) for all non-overlapping literal repeats >= K) - (#phrases).
   - Compare with same-L-run width (no oracle): how many repeated >= K-byte literal stretches
     start at a thin L-run with w >= 2 (discoverable from `psi` band splits / `dr==1`!),
     vs w == 1 (only discoverable by suffix/context matching)?
2. Exact Open unmerged band count (reconstructing Open's seal rule from thin/thick strips):
   - In Open, a band is a maximal run inside one F-bucket AND one surviving elimination node.
   - Measure: exact lower/upper bound on Open's literal bands from thick-strip intervals.
3. Exact per-block working-set distribution (links 4B, OutQ 2B, tape 2B, links_lit 4B) vs L2 (256 KiB).
4. Exact distribution of `lit_bytes` for `max_lcp >= 16` vs `max_lcp < 16` (are the 40-byte hashes
   the majority of `max_lcp >= 16`, or is it 1-byte punctuation before `"datavalue"`?).
5. Exact multi-copy histogram of literal-only maximal repeats (>= 8 B): how many occur 2x, 3-4x, 5-8x, 9-16x, >16x!
"""
import collections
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
    # 1. Exact pure-literal repeat ceiling using lcp at every tour position!
    #    For a literal visit at tour step i (text pos t_i, row x_i):
    #    `ml[i] = max(lcp[x_i], lcp[x_i+1])` is the length of the longest repeated prefix
    #    of T[t_i..] occurring at least twice in the block!
    #    Inside a literal streak [a, e), position i has a K-byte ALL-LITERAL repeat iff
    #    ml[i] >= K AND i + K <= e!
    K_LIST = [2, 4, 8, 12, 16, 24, 32]
    ml_ge = {k: 0 for k in K_LIST}
    # Greedy non-overlapping pure-literal repeats of length >= K (oracle LZ77-inside-literal-streaks!)
    # Each phrase of length L replaces L literal visits with 1 phrase visit -> saves L-1 visits!
    lz_phrases = {k: 0 for k in K_LIST}
    lz_covered = {k: 0 for k in K_LIST}  # total literal bytes covered
    # Same, restricted to repeats where the match source row has the SAME L-byte (w >= 2)!
    # (Check using exact lcp on row x-1 / x+1 that shares L[x]!)
    lz_same_l_phrases = {k: 0 for k in K_LIST}
    lz_same_l_covered = {k: 0 for k in K_LIST}
    # ALSO: pure-literal repeated substrings of len >= 8 that are actually IDENTICAL 2..16x blocks
    # Count exact savings from collapsing ALL occurrences of a repeated pure-literal stretch (len >= K, count >= 2):
    #   each stretch saves L - 1 visits (even the 1st occurrence can be a 1-visit dict word!)
    #   vs only non-first occurrences (LZ77: saves L-1 for copies >= 2, pays L for first!)
    #   Measure BOTH: (a) greedy LZ77 (non-first copies), (b) total including 1st copy (if >= 2 occurrences!)
    uniq_dict_lit_visits_saved = {k: 0 for k in K_LIST}
    uniq_dict_phrases = {k: 0 for k in K_LIST}
    uniq_dict_words = {k: 0 for k in K_LIST}
    # Multiplicity histogram for maximal literal repeats of len >= 8 (and len >= 16)
    mult_hist_8 = np.zeros(5, np.int64)   # 2, 3-4, 5-8, 9-16, >16
    mult_bytes_8 = np.zeros(5, np.int64)
    # 2. Check the "run of ml >= K" inside literal streaks (without requiring match to be all-lit)
    #    For every literal streak [a, e), how many visits are covered by literal visits with ml >= 16?
    lit_streak_len_ge8_tot = 0
    # 3. Distinct-block working sets vs L2 (256 KiB)
    links_sizes = []
    outq_sizes = []
    lit_links_sizes = []
    fits_l2_links = 0
    fits_l2_outq = 0
    fits_l1_links = 0
    # 4. Exact count of thick-strip-free intervals in R and Open-style unmerged bands?
    #    Wait: in Open, initial nodes are thin rows grouped between thick strips? No, each thick strip is a node.
    #    A maximal literal band stays split across nodes only where two different nodes feed it.
    #    Lower bound = maximal literal bands; check how many distinct runs of L sit inside them.
    max_lit_bands_tot = 0
    # 5. Exact check: for literal visits with ml >= 16 inside a streak (pure-lit match),
    #    what fraction are >= 32 bytes long? (SHA-1 hashes = 40 B, UUIDs = 38 B!)
    pure_lit_match_lens = []
    # 6. Check: total bytes of non-literal visits that are in repeats vs unique (just sanity check)
    # 7. Exact check: for ALL rows in R (not just lit), how many literal visits share their EXACT
    #    2-step transition with NO other row (in-degree of psi(x) is always 1, check byte-level!):
    #    "same F[x] AND same F[psi(x)] AND same F[psi^2(x)]" — i.e. 3-gram frequency!
    #    Specifically: if a block kept a 3-gram table (only top-K most frequent 3-byte literal sequences),
    #    how many literal visits would the top 256 / 1024 / 4096 pure-literal 4-grams cover?
    #    (Distinct from top_3gram in atlas because we're measuring *literal-only* coverage on exact captures!)
    lit_4gram_top256 = 0
    lit_4gram_top1024 = 0
    lit_4gram_top4096 = 0
    lit_4gram_total_occ = 0
    lit_2gram_top256 = 0
    lit_2gram_top1024 = 0
    lit_2gram_total_occ = 0
    # 8. Check: what fraction of literal visits have `T[t..t+k]` matching an ALREADY-SEEN `LONG` word prefix?
    #    (Not tested before! Purely diagnostic!)
    # 9. Check: for a literal visit x with `ml >= 16` AND `i+16 <= e` (a 16+ B pure-literal repeat):
    #    what is the distribution of `sa[x] - sa[neighbor]` (text distance to the repeat!)
    #    and `|x - neighbor|` (row distance = always 1!)?
    rep_dist_within_64k = 0
    rep_dist_within_4k = 0
    rep_dist_tot = 0
    rep_sample_l16 = []
    # 10. Check: how many literal visits lie inside a repeated 16+ B pure-literal stretch where
    #     L[x] == L[neighbor] (so ALL copies sit inside ONE thin L-run!)?
    same_l_ml16_lit = 0
    diff_l_ml16_lit = 0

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
        sa = b.sa.astype(np.int64)
        rows, times, lens = b.tour(mask)
        lit_t = lens == 1
        n_lit = int(lit_t.sum())
        n_tot += n
        m_tot += m
        lit_tot += n_lit

        # Working sets
        ls = m * 4
        oq = m * 2
        ll_s = n_lit * 4
        links_sizes.append(ls)
        outq_sizes.append(oq)
        lit_links_sizes.append(ll_s)
        if ls <= 262144:
            fits_l2_links += 1
        if oq <= 262144:
            fits_l2_outq += 1
        if ls <= 32768:
            fits_l1_links += 1

        # ml[row] = max(lcp[row], lcp[row+1])
        lcp_prev = lcp
        lcp_next = np.empty(n, np.int64)
        lcp_next[:-1] = lcp[1:]
        lcp_next[-1] = 0
        ml_row = np.maximum(lcp_prev, lcp_next)
        # Same-L neighbor max lcp
        same_l_prev = np.zeros(n, bool)
        same_l_prev[1:] = L[1:] == L[:-1]
        same_l_next = np.zeros(n, bool)
        same_l_next[:-1] = L[:-1] == L[1:]
        ml_same_l = np.maximum(np.where(same_l_prev, lcp_prev, 0), np.where(same_l_next, lcp_next, 0))

        # Tour-order arrays for lit rows
        ml_t = ml_row[rows]
        mlsl_t = ml_same_l[rows]
        # For raw ml_ge counts:
        for k in K_LIST:
            ml_ge[k] += int((lit_t & (ml_t >= k)).sum())

        # Greedy non-overlapping pure-literal repeats inside literal streaks
        edges = np.flatnonzero(np.diff(np.concatenate(([0], lit_t.astype(np.int8), [0]))))
        lb_t = F[rows]
        for k in K_LIST:
            ph = 0
            cov = 0
            ph_sl = 0
            cov_sl = 0
            for a, e in zip(edges[::2], edges[1::2]):
                slen = e - a
                if slen < k:
                    continue
                i = a
                while i + k <= e:
                    L_avail = min(int(ml_t[i]), e - i)
                    if L_avail >= k:
                        ph += 1
                        cov += L_avail
                        if k == 16:
                            pure_lit_match_lens.append(L_avail)
                            if bi == 0 and len(rep_sample_l16) < 6 and L_avail >= 24:
                                rw = int(rows[i])
                                nb_rw = rw - 1 if lcp_prev[rw] >= lcp_next[rw] else rw + 1
                                rep_sample_l16.append((L_avail, int(run_w[rw]), int(L[rw] == L[nb_rw]), bytes(lb_t[i:i + L_avail]).decode("latin1")))
                        i += L_avail
                    else:
                        i += 1
                i = a
                while i + k <= e:
                    L_avail = min(int(mlsl_t[i]), e - i)
                    if L_avail >= k:
                        ph_sl += 1
                        cov_sl += L_avail
                        i += L_avail
                    else:
                        i += 1
            lz_phrases[k] += ph
            lz_covered[k] += cov
            lz_same_l_phrases[k] += ph_sl
            lz_same_l_covered[k] += cov_sl

        # Same-L vs diff-L for ml >= 16 literal visits inside streaks of length >= 16
        for a, e in zip(edges[::2], edges[1::2]):
            if e - a >= 16:
                i = a
                while i + 16 <= e:
                    L_avail = min(int(ml_t[i]), e - i)
                    if L_avail >= 16:
                        rw = int(rows[i])
                        nb_rw = rw - 1 if lcp_prev[rw] >= lcp_next[rw] else rw + 1
                        if L[rw] == L[nb_rw]:
                            same_l_ml16_lit += L_avail
                        else:
                            diff_l_ml16_lit += L_avail
                        # Text distance
                        d_txt = abs(int(sa[rw]) - int(sa[nb_rw]))
                        rep_dist_tot += 1
                        if d_txt <= 4096:
                            rep_dist_within_4k += 1
                        if d_txt <= 65536:
                            rep_dist_within_64k += 1
                        i += L_avail
                    else:
                        i += 1

        # Exact multiplicity of repeated chunks of length >= 8 inside pure-literal streaks (using greedy 16B/8B?
        # Even simpler: hash every non-overlapping >= K piece from lz above and count occurrences!)
        for k in (8, 16):
            cnts = collections.Counter()
            for a, e in zip(edges[::2], edges[1::2]):
                i = a
                while i + k <= e:
                    L_avail = min(int(ml_t[i]), e - i)
                    if L_avail >= k:
                        cnts[lb_t[i:i + L_avail].tobytes()] += 1
                        i += L_avail
                    else:
                        i += 1
            for s, c in cnts.items():
                if c >= 2:
                    uniq_dict_words[k] += 1
                    uniq_dict_phrases[k] += c
                    uniq_dict_lit_visits_saved[k] += c * (len(s) - 1)
                if k == 8:
                    bi_m = 0 if c <= 2 else 1 if c <= 4 else 2 if c <= 8 else 3 if c <= 16 else 4
                    mult_hist_8[bi_m] += 1
                    mult_bytes_8[bi_m] += c * len(s)

        # Pure-literal 2-gram and 4-gram top-K coverage (sample every 2nd block for speed? 117 blocks is fast!)
        if bi % 2 == 0:
            c2 = collections.Counter()
            c4 = collections.Counter()
            for a, e in zip(edges[::2], edges[1::2]):
                raw_s = lb_t[a:e].tobytes()
                sl = len(raw_s)
                if sl >= 2:
                    for j in range(0, sl - 1, 2):
                        c2[raw_s[j:j + 2]] += 1
                if sl >= 4:
                    for j in range(0, sl - 3, 4):
                        c4[raw_s[j:j + 4]] += 1
            lit_2gram_total_occ += sum(c2.values())
            lit_2gram_top256 += sum(v for _, v in c2.most_common(256))
            lit_2gram_top1024 += sum(v for _, v in c2.most_common(1024))
            lit_4gram_total_occ += sum(c4.values())
            lit_4gram_top256 += sum(v for _, v in c4.most_common(256))
            lit_4gram_top1024 += sum(v for _, v in c4.most_common(1024))
            lit_4gram_top4096 += sum(v for _, v in c4.most_common(4096))

    nb = len(tr)
    print(f"=== REPEATS & BOUNDS: {sset.upper()} ({nb} blocks, n={n_tot:,}, m={m_tot:,}, lit={lit_tot:,}) ===")
    print(f"\n-- 1. Working set sizes per block vs L2 (256 KiB) --")
    print(f"  links (m*4B): p50={np.median(links_sizes)/1024:.1f} KiB, p90={np.percentile(links_sizes,90)/1024:.1f} KiB, "
          f"fits L2={fits_l2_links}/{nb}, fits L1={fits_l1_links}/{nb}")
    print(f"  OutQ  (m*2B): p50={np.median(outq_sizes)/1024:.1f} KiB, p90={np.percentile(outq_sizes,90)/1024:.1f} KiB, "
          f"fits L2={fits_l2_outq}/{nb}")
    print(f"  lit-only links (m_lit*4B): p50={np.median(lit_links_sizes)/1024:.1f} KiB, p90={np.percentile(lit_links_sizes,90)/1024:.1f} KiB")

    print(f"\n-- 2. Raw ml >= K (row shares >= K-byte prefix with SA neighbor, oracle!) --")
    for k in K_LIST:
        print(f"  ml >= {k:>2}: {ml_ge[k]:>10,} ({100*ml_ge[k]/lit_tot:>5.2f}% of lit, {100*ml_ge[k]/m_tot:>5.2f}% of m)")

    print(f"\n-- 3. Oracle greedy non-overlapping pure-literal repeats (L >= K inside lit streaks) --")
    print(f"  {'K':>2}  {'phrases':>9}  {'covered':>10}  {'saved=cov-ph':>12}  {'%lit_sav':>8}  {'%m_sav':>7}  {'meanL':>6}  | sameL saved (%lit)")
    for k in K_LIST:
        sav = lz_covered[k] - lz_phrases[k]
        sav_sl = lz_same_l_covered[k] - lz_same_l_phrases[k]
        print(f"  {k:>2}  {lz_phrases[k]:>9,}  {lz_covered[k]:>10,}  {sav:>12,}  {100*sav/lit_tot:>7.2f}%  {100*sav/m_tot:>6.2f}%  "
              f"{lz_covered[k]/max(lz_phrases[k],1):>6.2f}  | {sav_sl:>10,} ({100*sav_sl/lit_tot:>5.2f}%)")
    if pure_lit_match_lens:
        arr = np.array(pure_lit_match_lens)
        print(f"  K=16 match len: p50={np.median(arr):.0f}, p90={np.percentile(arr,90):.0f}, max={arr.max()}")
    tot_sl = same_l_ml16_lit + diff_l_ml16_lit
    print(f"  K=16 match neighbor L-byte: same L={100*same_l_ml16_lit/max(tot_sl,1):.2f}%, diff L={100*diff_l_ml16_lit/max(tot_sl,1):.2f}%")
    print(f"  K=16 match text distance: <=4KiB={100*rep_dist_within_4k/max(rep_dist_tot,1):.2f}%, <=64KiB={100*rep_dist_within_64k/max(rep_dist_tot,1):.2f}% ({rep_dist_tot:,} matches)")
    for L_av, rw, sl, txt in rep_sample_l16:
        print(f"    sample len={L_av} run_w={rw} sameL={sl} {txt[:48]!r}")

    print(f"\n-- 4. Multi-copy exact pure-literal repeated chunks (c >= 2, saving all c*(L-1) visits) --")
    for k in (8, 16):
        print(f"  K={k:>2}: uniq_words={uniq_dict_words[k]:,} ({uniq_dict_words[k]/nb:.1f}/blk)  phrases={uniq_dict_phrases[k]:,}  "
              f"saved={uniq_dict_lit_visits_saved[k]:,} ({100*uniq_dict_lit_visits_saved[k]/lit_tot:.2f}% of lit, {100*uniq_dict_lit_visits_saved[k]/m_tot:.2f}% of m)")
    ml_lbl = ["<=2", "3-4", "5-8", "9-16", ">16"]
    tb8 = int(mult_bytes_8.sum())
    print("  K=8 multiplicity (by covered bytes): " + "  ".join(f"{ml_lbl[i]}={100*mult_bytes_8[i]/max(tb8,1):.1f}%" for i in range(5)))

    print(f"\n-- 5. Pure-literal non-overlapping 2-gram / 4-gram top-K coverage (half sample) --")
    print(f"  2-grams: tot_occ={lit_2gram_total_occ:,} | top-256={100*lit_2gram_top256/max(lit_2gram_total_occ,1):.2f}% | top-1024={100*lit_2gram_top1024/max(lit_2gram_total_occ,1):.2f}%")
    print(f"  4-grams: tot_occ={lit_4gram_total_occ:,} | top-256={100*lit_4gram_top256/max(lit_4gram_total_occ,1):.2f}% | top-1024={100*lit_4gram_top1024/max(lit_4gram_total_occ,1):.2f}% | top-4096={100*lit_4gram_top4096/max(lit_4gram_total_occ,1):.2f}%")


if __name__ == "__main__":
    run(sys.argv[1] if len(sys.argv) > 1 else "x1")
