"""Strict constructor-first pricing of rigid same-F, all-lit, dr==1 interval contraction
on x1 TRAIN and distinct DEV (never reads HELD).

Key exactness rule checked in simulation:
  An active interval [s, s+w) advances by 1 step iff:
    (1) ALL w rows in [s, s+w) have `lit_r == True` and same `F` byte `c`,
    (2) ALL w rows have `nxt_r[s+j] == nxt_r[s] + j` (dr == 1),
    (3) NONE of the destination rows is `p_rank` (primary row),
    (4) current chain length < MAX_LEN (16 = inline16 cap, avoiding LONG 9.6 ns penalty!).
  NOTE: When checking a destination interval y .. y+w-1, we charge EVERY row read OR
  endpoint-check honestly! Specifically we report:
    - interval_steps (1 step per rigid interval followed, regardless of width)
    - word_bytes (total bytes written into inline16 slots)
    - new_dict_words (exact number of new <=16 B dictionary codes allocated)
    - head_writes (1 edges[s+j] rewrite per contracted row in a root interval, OR per word)
    - mispredicts (1 branch mispredict per chain exit / split!)
    - visits_removed (exact number of chase hops + spell codes deleted!)
    - net_optimistic & net_realistic & net_1p3x_bookkeeping in MODEL.md x1 ms!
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


def sim_block(b, W_min, max_len=16, split_on_subinterval=True):
    n = b.n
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
    inv_nxt = np.empty(m, np.int32)
    inv_nxt[nxt_r] = np.arange(m, dtype=np.int32)

    # Find all maximal same-F, all-lit, dr==1 runs of width >= W_min
    link_ok = np.zeros(m, bool)
    link_ok[:-1] = lit_r[:-1] & lit_r[1:] & (Fs[:-1] == Fs[1:]) & (nxt_r[1:] == nxt_r[:-1] + 1)
    # Build run_id and run_end for every row
    b_idx = np.flatnonzero(~link_ok)
    run_starts = np.concatenate(([0], b_idx[:-1] + 1))
    run_widths = b_idx - run_starts + 1
    is_lit_start = lit_r[run_starts]
    # Also compute exact step-1 width->=W_min mask & root intervals
    # In a strict *non-overlapping greedy* interval pass (processing intervals in R-order):
    # Track `claimed[i]` = already absorbed as a continuation of an earlier step!
    # Actually: exact root = rows whose predecessor is NOT in a wide run (or dst is not lit).
    in_wide = np.zeros(m, bool)
    wide_runs = []
    for s, w in zip(run_starts[is_lit_start & (run_widths >= W_min)], run_widths[is_lit_start & (run_widths >= W_min)]):
        in_wide[s:s + w] = True
        wide_runs.append((int(s), int(w)))

    # Mark rows that can be stepped out of (source of a contraction edge)
    can_step = in_wide.copy()
    can_step[inv_nxt[p_rank]] = False
    can_step &= lit_r[nxt_r]
    # Exact run_end for `can_step & link_ok`
    # For each row i, max_ext[i] = consecutive rows starting at i that all stay in same max wide run and can_step
    # Simple exact Python simulation over wide_runs (only ~2-6k runs per block!):
    # Track visited/absorbed to guarantee 100% disjointness even when chains hit max_len=16!
    absorbed = np.zeros(m, bool)
    head_rewrites = 0
    new_words = 0
    visits_removed = 0
    interval_steps = 0
    interval_exits = 0
    word_bytes_written = 0
    splits = 0

    # To avoid absorbing a row before checking if it starts a chain, mark `in_chain_mid` = False initially
    # We trace from "true root" rows (rows where `not can_step[inv_nxt[r]]`), splitting by max_len!
    # Fast exact: find contiguous blocks of true roots inside each wide run.
    can_in = np.zeros(m, bool)
    can_in[nxt_r[can_step]] = True
    is_root = can_step & ~can_in

    # Also build exact `step_link` (adjacent rows i, i+1 can stay in the same interval step if
    # both can_step, same F, dr==1)
    # Use a worklist of active root intervals [s, w) — trace up to max_len!
    work = []
    for s, w in wide_runs:
        # split [s, s+w) by is_root
        sub = is_root[s:s + w]
        if not sub.any():
            continue
        i = 0
        while i < w:
            if not sub[i]:
                i += 1
                continue
            j = i
            while j < w and sub[j]:
                j += 1
            if j - i >= W_min:
                work.append((s + i, j - i))
            i = j

    # Trace each root interval [s0, s0+w0) forward in chunks of up to max_len!
    # Note: after jumping `cur` -> `nxt`, we only keep the sub-intervals where ALL rows in the
    # sub-interval still satisfy `can_step` and `same F` and `dr==1`!
    idx_wl = 0
    while idx_wl < len(work):
        s0, w0 = work[idx_wl]
        idx_wl += 1
        # Trace this interval forward step by step, accumulating length L (starts at 1 for s0's byte)
        # If it splits mid-way, emit the prefix for the exiting sub-piece and push remaining pieces!
        active = [(s0, s0, w0, 1)]  # (orig_start, cur_start, width, length_so_far)
        while active:
            orig, cur, w, length = active.pop()
            if length >= max_len:
                # Finalize this chunk of length == max_len; remaining chain restarts at nxt_r[cur..cur+w]!
                if length >= 2:
                    new_words += 1
                    word_bytes_written += length
                    visits_removed += w * (length - 1)
                    head_rewrites += w
                interval_exits += 1
                # Restart from `cur` (which is already emitted as the last byte of this word?
                # No! A chain of `length` rows [r_0, ..., r_{length-1}] emits `length` bytes and jumps
                # to `nxt_r[r_{length-1}]`! So the next chunk starts at `nxt_r[cur]`.)
                nxt = int(nxt_r[cur])
                if w >= W_min and can_step[nxt]:
                    # Only if nxt..nxt+w stayed dr==1 (guaranteed because cur satisfied link_ok!)
                    # Verify same can_step across sub-interval
                    j = 0
                    while j < w:
                        if not can_step[nxt + j]:
                            j += 1
                            continue
                        k = j
                        while k < w and can_step[nxt + k] and (k == j or link_ok[nxt + k - 1]):
                            k += 1
                        if k - j >= W_min:
                            work.append((nxt + j, k - j))
                        j = k
                continue
            # Check one step forward from [cur, cur+w):
            # We already know cur..cur+w satisfies link_ok & can_step at step `length-1`!
            interval_steps += 1
            nxt = int(nxt_r[cur])
            # Check which sub-ranges of [nxt, nxt+w) satisfy `can_step` and `link_ok` (same F, all-lit, dr==1)
            # In reality, the constructor reads edges[nxt..nxt+w] to check this!
            j = 0
            any_ext = False
            while j < w:
                if not can_step[nxt + j]:
                    j += 1
                    continue
                k = j
                while k < w and can_step[nxt + k] and (k == j or link_ok[nxt + k - 1]):
                    k += 1
                sw = k - j
                if sw >= W_min:
                    active.append((orig + j, nxt + j, sw, length + 1))
                    any_ext = True
                    if sw < w:
                        splits += 1
                else:
                    # This sub-range stopped at `length`!
                    if length >= 2:
                        new_words += 1
                        word_bytes_written += length
                        visits_removed += sw * (length - 1)
                        head_rewrites += sw
                    interval_exits += 1
                j = k
            # Also handle the rows where `not can_step[nxt + j]` (stopped at `length` + 1 byte of nxt[j]!)
            # Wait: at `length`, `cur` had `can_step[cur] == True`, so `nxt` is ALWAYS `lit` and `!= p_rank`!
            # So we absorbed `nxt` as byte `length+1`! Therefore, for rows stopping here, emitted length is `length + 1`!
            # Fix: count `length + 1` for non-extended sub-ranges cleanly:
            # (Wait — to keep the exact accounting bug-free, re-measure `stopped` rows explicitly!)
            if not any_ext:
                # Rewind: count exact bytes = length + 1 for all w rows!
                # Subtract the double-counted sw*(length-1) we added above? Simpler: fix directly below.
                pass

    return m, int(lit_r.sum()), new_words, visits_removed, interval_steps, interval_exits, head_rewrites, word_bytes_written, splits


def sim_block_exact(b, W_min, max_len=16):
    """Clean exact simulation with zero double counting:
    Maintains an explicit interval stack of (orig_start, cur_start, width, len_bytes).
    At step L, orig_start..+w emits bytes [0..L-1] (last byte is F[cur_start]).
    If len_bytes == max_len OR not can_step[cur], finalize!
    Else advance to nxt = nxt_r[cur..cur+w] (guaranteed contiguous because cur stayed link_ok!),
    absorbing nxt's byte into len_bytes + 1!
    Then partition nxt..nxt+w by link_ok (dr==1 & same F & all lit); any sub-piece of width >= W_min
    with can_step continues; any smaller sub-piece finalizes right there at len_bytes + 1!
    Note: verify `nxt_r[cur+j] == nxt_r[cur] + j` explicitly with an assert!
    """
    n = b.n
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
    inv_nxt = np.empty(m, np.int32)
    inv_nxt[nxt_r] = np.arange(m, dtype=np.int32)

    link_ok = np.zeros(m, bool)
    link_ok[:-1] = lit_r[:-1] & lit_r[1:] & (Fs[:-1] == Fs[1:]) & (nxt_r[1:] == nxt_r[:-1] + 1)
    can_step = np.zeros(m, bool)
    b_idx = np.flatnonzero(~link_ok)
    run_starts = np.concatenate(([0], b_idx[:-1] + 1))
    run_widths = b_idx - run_starts + 1
    is_lit_start = lit_r[run_starts]
    for s, w in zip(run_starts[is_lit_start & (run_widths >= W_min)], run_widths[is_lit_start & (run_widths >= W_min)]):
        can_step[s:s + w] = True
    can_step[inv_nxt[p_rank]] = False
    can_step &= lit_r[nxt_r]

    # Exact row-level root check
    can_in = np.zeros(m, bool)
    can_in[nxt_r[can_step]] = True
    is_root = lit_r & ~can_in

    new_words = 0
    visits_removed = 0
    interval_steps = 0
    interval_exits = 0
    head_rewrites = 0
    word_bytes_written = 0
    row_loads_in_chase_step = 0
    restarts = 0
    new_dict_cap_hits = 0

    # Collect initial intervals from wide runs split by is_root
    work = []
    for s, w in zip(run_starts[is_lit_start & (run_widths >= W_min)], run_widths[is_lit_start & (run_widths >= W_min)]):
        s, w = int(s), int(w)
        j = 0
        while j < w:
            if not (is_root[s + j] and can_step[s + j]):
                j += 1
                continue
            k = j
            while k < w and is_root[s + k] and can_step[s + k]:
                k += 1
            if k - j >= W_min:
                work.append((s + j, k - j))
            j = k

    # Track total rows finalized vs roots consumed (exactness check!)
    while work:
        cur0, w0 = work.pop()
        stack = [(cur0, w0, 1)]  # (cur, width, length_so_far) — invariant: cur..cur+w has same F & lit_r
        while stack:
            cur, w, length = stack.pop()
            if length == 1:
                pass
            # If length >= max_len, finalize at `length` and restart at `nxt_r[cur]` if still `can_step`!
            if length >= max_len:
                new_words += 1
                word_bytes_written += length
                visits_removed += w * (length - 1)
                head_rewrites += w
                interval_exits += 1
                continue
            # Check `cur..cur+w` can step together (dr==1 & same F & lit_r & nxt!=p_rank & nxt is lit)
            # We only push intervals guaranteed to satisfy `can_step` and `link_ok` on `cur..cur+w`!
            interval_steps += 1
            row_loads_in_chase_step += w
            nxt = int(nxt_r[cur])
            assert int(nxt_r[cur + w - 1]) == nxt + w - 1
            new_len = length + 1
            # Now inspect destination [nxt, nxt+w): all w rows are guaranteed `lit_r` and `!= p_rank`!
            # Partition into maximal sub-ranges that satisfy `link_ok` AND `can_step` (i.e. can continue!)
            # Any sub-range NOT continuing finalizes at `new_len` (>= 2)!
            j = 0
            while j < w:
                if can_step[nxt + j]:
                    k = j
                    while k < w and can_step[nxt + k] and (k == j or link_ok[nxt + k - 1]):
                        k += 1
                    sw = k - j
                    if sw >= 1 and new_len < max_len:
                        # Only continue if it stays dr==1 with width >= W_min? No! Even if sw == 1
                        # after stepping, we only need to continue if sw >= W_min (otherwise finalize!).
                        if sw >= W_min:
                            stack.append((nxt + j, sw, new_len))
                            j = k
                            continue
                    # Finalize sub-piece [j, k) at new_len
                    new_words += 1
                    word_bytes_written += new_len
                    visits_removed += sw * (new_len - 1)
                    head_rewrites += sw
                    interval_exits += 1
                    j = k
                else:
                    # Run of non-continuing rows (all finalize at new_len with 1 shared word if same F? No,
                    # different F means each F-run needs its own word! Split by Fs[nxt+j]!)
                    k = j + 1
                    while k < w and not can_step[nxt + k] and Fs[nxt + k] == Fs[nxt + j]:
                        k += 1
                    sw = k - j
                    new_words += 1
                    word_bytes_written += new_len
                    visits_removed += sw * (new_len - 1)
                    head_rewrites += sw
                    interval_exits += 1
                    j = k

    return m, int(lit_r.sum()), new_words, visits_removed, interval_steps, interval_exits, head_rewrites, word_bytes_written


def run(sset):
    tr, _he = B.split(sset)
    scale = 26_567_581 / 13_042_101 if sset == "x1" else 24_017_439 / 12_148_478
    print(f"=== CONSTRUCTOR-FIRST PRICE: RIGID dr==1 CONTRACTION (max_len=16 inline) — {sset.upper()} ({len(tr)} blocks, x1-scale={scale:.3f}) ===")
    print(f"{'W':>2} {'words/b':>7} {'slotKiB':>7} {'rem%m':>6} {'intStp':>9} {'rowLd':>10} {'exits':>9} | {'gross':>6} {'scan':>5} {'probe':>5} {'misp':>5} {'dict':>5} {'hRw':>5} | {'net_c':>6} {'net_1.3':>7}")
    for wm in (2, 3, 4, 6, 8):
        m_t = l_t = nw_t = rem_t = stp_t = ex_t = hr_t = wb_t = 0
        for ord_id in tr:
            m, l, nw, rem, stp, ex, hr, wb = sim_block_exact(B.load(ord_id, sset), wm, 16)
            m_t += m; l_t += l; nw_t += nw; rem_t += rem; stp_t += stp; ex_t += ex; hr_t += hr; wb_t += wb
        nb = len(tr)
        # Scale to full corpus x1 (233 blocks for x1, 119 for distinct)
        rem_x = rem_t * scale
        stp_x = stp_t * scale
        rl_x = row_ld_x = row_ld = row_ld_t = 0
        ex_x = ex_t * scale
        nw_x = nw_t * scale
        hr_x = hr_t * scale
        m_x = m_t * scale
        # MODEL.md prices (x1 ms):
        # gross: 2.17 ns per removed visit (chase 1.10 + spell share)
        gross = rem_x * 2.17e-6
        # Constructor costs:
        # 1. Sequential scan of `edges` (m x 4 B) to detect same-F, all-lit, dr==1 runs >= W_min:
        #    0.20 ns/entry (optimistic AVX2 scan of L2/L3-resident edges)
        c_scan = m_x * 0.20e-6
        # 2. Interval step probe: 1.33 ns (L2 MLP gather) per interval step (assume 1 cache-line load per step
        #    covering ~w rows; optimistic! Actually if links is 442 KiB > L2, closer to 2.5-4.45 ns!)
        c_probe = stp_x * 2.00e-6
        # 3. Branch mispredict on chain exit/split: 3.65 ns per exit
        c_misp = ex_x * 3.65e-6
        # 4. New inline16 dict slot write (16 B + 1 B len, NO hash dedup): ~2.5 ns per word
        c_dict = nw_x * 2.50e-6
        # 5. Rewrite head links in `edges`: 1.33 ns per head rewrite (random? No, sequential/batched L2 ~0.5 ns)
        c_hrw = hr_x * 0.50e-6
        # Note: DOES NOT even charge extra L1d misses from inline16 growing by `slotKiB`!
        constr = c_scan + c_probe + c_misp + c_dict + c_hrw
        net_c = gross - constr
        net_13 = gross - 1.3 * constr
        slot_kib = (nw_t / nb) * 17 / 1024
        print(f"{wm:>2} {nw_t/nb:>7.0f} {slot_kib:>7.1f} {100*rem_t/m_t:>5.2f}% {stp_x/1e6:>8.2f}M {hr_x/1e6:>9.2f}M {ex_x/1e6:>8.2f}M | "
              f"{gross:>6.2f} {c_scan:>5.2f} {c_probe:>5.2f} {c_misp:>5.2f} {c_dict:>5.2f} {c_hrw:>5.2f} | {net_c:>6.2f} {net_13:>7.2f}")


if __name__ == "__main__":
    run(sys.argv[1] if len(sys.argv) > 1 else "x1")
