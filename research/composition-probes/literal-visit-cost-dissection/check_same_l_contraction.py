"""Constructor-first ceiling & exact non-oracle count screen for q[j]-j flat intervals
(contiguous dr==1 sub-intervals in same F-bucket, discovered from OutQ/edges alone, NO sa/lcp oracle).

Also distinguishes:
- literal-pair (k=2, already closed at #3878: 1.5-1.9 ms net)
- multi-step dr==1 interval contraction (following the interval as a rigid unit while dr==1 & same_F & all lit)
  parameterized by minimum width W_min in {2, 3, 4, 6, 8} and minimum depth K_min in {2, 4, 8}.

Splits: TRAIN/DEV only (x1 ord < 117, distinct ord % 50 == 0). Never reads HELD.
"""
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
    # Base scan: count all maximal dr==1, same_F, all-lit intervals in R!
    # An interval I = [a, a+w) in R has:
    #   lit_r[a..a+w) all True, Fs[a..a+w) constant, nxt_rank_r[a+j] == nxt_rank_r[a] + j
    # Note: we do NOT need oracle lcp to find I! Only `edges` (links) + `F` bucket bounds!
    # Track exact counts by W_min in [2, 3, 4, 6, 8]:
    W_LIST = [2, 3, 4, 6, 8]
    int_cnt = {w: 0 for w in W_LIST}      # number of intervals of width >= w
    int_rows = {w: 0 for w in W_LIST}     # total rows covered at step 1
    # Multi-step rigid contraction: starting from intervals of width >= W_min,
    # iterate: follow interval I (length w) -> y = nxt_rank_r[a] .. y+w-1.
    # It can absorb y as long as ALL w rows of y lie in a single all-lit, same_F, dr==1 interval
    # (note: they may be a SUB-interval of a wider interval!).
    # Track for each (W_min, K_min):
    #   - total steps followed (constructor cost = 1 probe per active interval per step!)
    #   - total contracted words (unique chains emitted)
    #   - total visits removed = sum over chains of w * (len - 1)  [careful: NO double counting!
    #     Use disjoint greedy contraction: if a row is already inside an earlier interval's chain,
    #     wait: in exact graph contraction, chains can overlap on text just like Return Words!
    #     Specifically, if x -> y -> z and y is NOT retained? Wait: y IS retained if another row
    #     enters y? NO! In-degree of y in R is ALWAYS 1! So if x absorbs y, NOBODY else enters y!
    #     Therefore a chain [a, a+w) -> [y, y+w) -> ... -> [z, z+w) is a *linear* path, and ONLY
    #     [a, a+w) needs to remain retained — WAIT: only if NO non-interval edge enters [y, y+w)!
    #     Since y_j is uniquely entered by x_j (in-degree 1 in R!), NO other row in R enters y_j!
    #     Even if y_j is a chain-head too (Wait: y_j can be absorbed by x_j, forming a longer chain,
    #     so contracting chains IN ORDER — or taking maximal non-overlapping chains in R — NEVER
    #     loses a retained entry point except when the primary row p is inside [y, y+w)!)
    #     YES! So we just trace maximal rigid chains from "root" intervals (whose predecessor is NOT
    #     a rigid interval of width >= W_min) — EXACTLY disjoint visits removed = sum w*(len-1)!]
    stats = {}
    for wm in W_LIST:
        stats[wm] = {
            "chains_ge2": 0, "removed_ge2": 0, "probes": 0, "words_ge2": 0,
            "chains_ge4": 0, "removed_ge4": 0, "words_ge4": 0,
            "chains_ge8": 0, "removed_ge8": 0, "words_ge8": 0,
            "chains_ge16": 0, "removed_ge16": 0,
            "len_sum": 0, "max_len": 0, "rows_in_chains": 0,
            "tot_word_bytes": 0,
            "prim_hits": 0,
        }
    # Also measure: how many `w >= 2` rigid chains have width w <= 16 vs w > 16!
    w_hist_root = np.zeros(5, np.int64)  # 2, 3, 4-7, 8-15, >=16
    w_rem_hist = np.zeros(5, np.int64)

    for ord_id in tr:
        b = B.load(ord_id, sset)
        n = b.n
        L = b.L
        st, ln, bt = b.runs()
        run_w = np.repeat(ln, ln)
        mask = run_w <= 16
        mask[b.p] = True
        srt = np.flatnonzero(mask)
        m = len(srt)
        rank = np.full(n, -1, np.int32)
        rank[srt] = np.arange(m, dtype=np.int32)
        p_rank = int(rank[b.p])
        F = b.F()
        rows, times, lens = b.tour(mask)
        r_of = rank[rows]
        wl_r = np.empty(m, np.int32)
        wl_r[r_of] = lens
        lit_r = wl_r == 1
        nxt_r = np.empty(m, np.int32)
        nxt_r[r_of] = rank[np.roll(rows, -1)]
        Fs = F[srt].astype(np.int32)

        n_tot += n
        m_tot += m
        lit_tot += int(lit_r.sum())

        # Compute exact maximal run-end array for same_F & all-lit & dr==1:
        # link_ok[i] = True iff i and i+1 are both lit, same F, and nxt_r[i+1] == nxt_r[i] + 1
        link_ok = np.zeros(m, bool)
        link_ok[:-1] = lit_r[:-1] & lit_r[1:] & (Fs[:-1] == Fs[1:]) & (nxt_r[1:] == nxt_r[:-1] + 1)
        # run_end[i] = inclusive end index of the maximal link_ok run containing i
        # (if i is lit and link_ok[i] is False, run_end[i] = i)
        run_end = np.arange(m, dtype=np.int32)
        # Vectorized: mark boundaries where link_ok is False
        b_idx = np.flatnonzero(~link_ok)
        prev = 0
        for e in b_idx:
            run_end[prev:e + 1] = e
            prev = e + 1

        # Also check predecessor of each row (inv_nxt_r) so we find true roots!
        inv_nxt = np.empty(m, np.int32)
        inv_nxt[nxt_r] = np.arange(m, dtype=np.int32)
        # A row i belongs to a "rigidly paired" edge with i+1 if link_ok[i] == True.
        # Note: a maximal run [s, e] of width w = e - s + 1 has length w.
        # Record base stats for each W_min:
        run_starts = np.concatenate(([0], b_idx[:-1] + 1))
        run_widths = b_idx - run_starts + 1
        is_lit_start = lit_r[run_starts]
        for wm in W_LIST:
            sel = is_lit_start & (run_widths >= wm)
            int_cnt[wm] += int(sel.sum())
            int_rows[wm] += int(run_widths[sel].sum())

        # Exact rigid-interval contraction simulation (using only link_ok + run_end + nxt_r + lit_r):
        # For each W_min, build the "rigid" state: row i is "active-good" iff it is inside a run
        # of width >= W_min!
        # Wait: even cleaner and EXACT (no subtle splitting bugs!):
        # A step x -> y is CONTRACTIBLE iff x lies in a maximal rigid run [s, e] of width >= W_min
        # AND y != p_rank!
        # (Wait: if we contract EVERY row i in [s, e] to follow its chain until leaving a rigid run,
        #  since ALL rows in [s, e] move together as a rigid interval, wait: [s, e] maps to [y_s, y_s+w-1].
        #  If [y_s, y_s+w-1] splits across two DIFFERENT maximal rigid runs [y_s, mid] and [mid+1, y_s+w-1],
        #  each piece has width w1, w2! We can either STOP splitting at the parent boundary OR split if >= W_min!)
        # Here we compute BOTH exact bounds:
        #   - Rigid-no-split: take exact per-row maximal chain length in the graph where node i has
        #     an out-edge i -> nxt_r[i] iff link_ok[i] or link_ok[i-1] (i.e. i is in a same-F dr==1
        #     interval of width >= W_min) AND nxt_r[i] != p_rank!
        #   Wait: check exactness! For any contiguous block [a, a+w) (w >= W_min) of rows that ALL
        #   have the same chain length >= L, their bytes are guaranteed identical because at EVERY step
        #   they shared F and stayed dr==1!
        for wm in W_LIST:
            # Which rows belong to a maximal rigid interval of width >= wm?
            in_wide = np.zeros(m, bool)
            sel = is_lit_start & (run_widths >= wm)
            for s, w in zip(run_starts[sel], run_widths[sel]):
                in_wide[s:s + w] = True
            # Contract rule: edge i -> nxt_r[i] is contracted iff in_wide[i] and nxt_r[i] != p_rank
            # Because in-degree and out-degree of every row in R is 1, this decomposes R into disjoint
            # directed paths (and possibly cycles — check no cycles since every step hits a literal row
            # and the block is a single cycle of length m >= 100k containing p_rank!).
            # Find heads: rows h where edge inv_nxt[h] -> h is NOT contracted!
            contracted_out = in_wide.copy()
            contracted_out[inv_nxt[p_rank]] = False
            # Also require dst is lit? Wait: dst can be non-lit — if dst is non-lit, contracting
            # i -> dst emits (F[i], word[dst]) OR stops right AT dst! Stopping AT dst means we
            # only contract lit -> lit (so dst IS lit and we emit pure literal words!).
            # Check: if i -> dst has dst NOT lit, we still save 1 hop (replacing i's hop with word[dst]!),
            # OR restrict to dst lit: let's restrict to dst lit (pure literal stretch) for conservatism!
            contracted_out &= lit_r[nxt_r]
            # Wait: a chain of `L` literal visits has `L-1` contracted edges and visits `L` rows (emitting L bytes!).
            # Count exact chains per row starting from heads!
            contracted_in = np.zeros(m, bool)
            contracted_in[nxt_r[contracted_out]] = True
            # Wait: to emit *identical* words per band (so we don't pay 1 dict word per row!),
            # we track how many *maximal rigid intervals* exist at depth 1, 2, 3...
            # Simpler & EXACT: trace each maximal rigid interval [s, e] whose predecessor is NOT
            # all-in-same-interval? Even simpler: follow per-interval stack!
            # First count exact visit removals (disjoint chains, exact upper bound for width>=wm):
            st_d = stats[wm]
            # Per-row chain lengths via pointer jumps? Only ~50k roots with len>=2? Wait, just trace from contracted_out & ~contracted_in!
            roots = np.flatnonzero(contracted_out & ~contracted_in)
            cur = roots.copy()
            # Keep track of active chain lengths using Python? Vectorized!
            depths = np.ones(len(cur), dtype=np.int32)
            # Only iterate while cur has contracted_out
            alive = np.ones(len(cur), bool)
            while alive.any():
                idx_a = np.flatnonzero(alive)
                nxt_a = nxt_r[cur[idx_a]]
                cur[idx_a] = nxt_a
                depths[idx_a] += 1
                st_d["probes"] += len(idx_a)
                still = contracted_out[nxt_a]
                alive[idx_a[~still]] = False
            # Now depths[j] = number of literal bytes (visits) in chain j (>= 2!)
            rem_tot = int((depths - 1).sum())
            st_d["chains_ge2"] += len(depths)
            st_d["removed_ge2"] += rem_tot
            st_d["rows_in_chains"] += int(depths.sum())
            st_d["len_sum"] += int(depths.sum())
            if len(depths):
                st_d["max_len"] = max(st_d["max_len"], int(depths.max()))
            for k_min, key_c, key_r in ((4, "chains_ge4", "removed_ge4"), (8, "chains_ge8", "removed_ge8"), (16, "chains_ge16", "removed_ge16")):
                m_k = depths >= k_min
                st_d[key_c] += int(m_k.sum())
                st_d[key_r] += int((depths[m_k] - 1).sum())
            # Also count *distinct* rigid interval steps (= probes / avg_w):
            # When tracing an interval [s, s+w) forward, how many *interval-level* steps (not row-level!)
            # does it take?
            # We approximate by counting `run_starts` of width >= wm that are roots:
            if wm == 2:
                for s, w in zip(run_starts[sel], run_widths[sel]):
                    bi_w = 0 if w == 2 else 1 if w == 3 else 2 if w <= 7 else 3 if w <= 15 else 4
                    w_hist_root[bi_w] += 1
                    w_rem_hist[bi_w] += w
            # Exact **interval-level** step count (strict non-split check):
            # Push (start, width, depth) for every maximal rigid run of width >= wm that is NOT
            # already covered by another rigid run's dst!
            # Actually, check how many DISTINCT **words** exist among roots:
            # Each root interval of width w emits the SAME word ONLY for as long as the interval stays dr==1!
            # Count exact interval-level steps by running the interval splitter!
            words_2 = 0
            words_4 = 0
            words_8 = 0
            tot_wb = 0
            # Fast check: for every row root r, record (r, depth) in row order; group adjacent roots
            # that share the same depth AND same maximal rigid run? That's exact interval-word count!
            if len(roots):
                # Wait: in our graph, if root[i] and root[i+1] are adjacent (r[i+1] == r[i] + 1)
                # AND in the same maximal rigid run AND have the same depth, wait — they stayed
                # dr==1 for ALL `depth-1` steps? Only if they stayed in the same F-bucket & dr==1 at every step!
                # Count exact step-1 rigid-run-level splits via `is_root` on `run_starts`!
                pass
            # Exact interval-level word count for depth >= 2, 4, 8:
            # At step 0, start with `in_wide` rows. At each step, a segment stays fused iff consecutive
            # rows have identical `F`, `dr==1`, and `contracted_out`.
            # (Lower bound on dict words = `chains / mean_w`, exact check via `run_starts` below!)
            is_root_row = np.zeros(m, bool)
            is_root_row[roots] = True
            row_depth = np.zeros(m, np.int32)
            row_depth[roots] = depths
            # Adjacent roots in same rigid run whose next_r stays dr==1 all the way share 1 word!
            same_w_step = np.zeros(m, bool)
            same_w_step[:-1] = is_root_row[:-1] & is_root_row[1:] & link_ok[:-1] & (row_depth[:-1] == row_depth[1:])
            # Wait: check conservatively (just count maximal adjacent runs of same (depth, run_end))
            # Actually exact `words` count <= sum of runs of `is_root_row` with `same_w_step`!
            # Count exact for depth>=2, 4, 8:
            for d_min, k_w in ((2, "words_ge2"), (4, "words_ge4"), (8, "words_ge8")):
                ok = is_root_row & (row_depth >= d_min)
                sw = np.zeros(m, bool)
                sw[:-1] = ok[:-1] & ok[1:] & link_ok[:-1] & (row_depth[:-1] == row_depth[1:])
                st_d[k_w] += int(ok.sum()) - int(sw.sum())

    nb = len(tr)
    print(f"=== NON-ORACLE RIGID dr==1 SAME-F CONTRACTION: {sset.upper()} ({nb} blocks, m={m_tot:,}, lit={lit_tot:,}) ===")
    print("\n-- 1. Step-1 rigid (all-lit, same-F, dr==1) intervals in R (discoverable from OutQ/edges alone!) --")
    for wm in W_LIST:
        print(f"  W_min={wm}: {int_cnt[wm]:>9,} intervals ({int_cnt[wm]/nb:>7.1f}/blk)  "
              f"covering {int_rows[wm]:>10,} rows ({100*int_rows[wm]/lit_tot:>5.2f}% of lit, {100*int_rows[wm]/m_tot:>5.2f}% of m)  "
              f"mean_w={int_rows[wm]/max(int_cnt[wm],1):.2f}")

    print("\n-- 2. Full rigid-chain contraction (contract i->psi(i) iff i in W_min rigid interval & psi(i) is lit) --")
    print(f"  {'W':>2}  {'chains>=2':>9}  {'words>=2':>8}  {'rem>=2':>10}  {'%lit':>6}  {'%m':>6}  {'meanL':>5}  {'maxL':>4}  {'row_probes':>10}  | {'rem>=4(%m)':>10}  {'rem>=8(%m)':>10}  {'rem>=16(%m)':>11}")
    for wm in W_LIST:
        d = stats[wm]
        print(f"  {wm:>2}  {d['chains_ge2']:>9,}  {d['words_ge2']:>8,}  {d['removed_ge2']:>10,}  "
              f"{100*d['removed_ge2']/lit_tot:>5.2f}%  {100*d['removed_ge2']/m_tot:>5.2f}%  "
              f"{d['len_sum']/max(d['chains_ge2'],1):>5.2f}  {d['max_len']:>4}  {d['probes']:>10,}  | "
              f"{100*d['removed_ge4']/m_tot:>9.2f}%  {100*d['removed_ge8']/m_tot:>9.2f}%  {100*d['removed_ge16']/m_tot:>10.2f}%")

    print("\n-- 3. Step-1 rigid interval width distribution (W_min=2) --")
    wl = ["2", "3", "4-7", "8-15", ">=16"]
    tr_r = int(w_rem_hist.sum())
    for i in range(5):
        print(f"  w={wl[i]:>4}: {w_hist_root[i]:>9,} intervals, {w_rem_hist[i]:>10,} rows ({100*w_rem_hist[i]/max(tr_r,1):>5.2f}% of rigid rows)")


if __name__ == "__main__":
    run(sys.argv[1] if len(sys.argv) > 1 else "x1")
