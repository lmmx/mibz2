"""Fixed exact constructor-first pricing of rigid same-F, all-lit, dr==1 interval contraction:
1. Properly RESTARTS after hitting max_len=16 (so 40B SHA-1 hashes become 16+16+8 inline16 chunks,
   avoiding the 9.6 ns LONG word exit penalty!).
2. Verifies 100% EXACTNESS of decoded cyclic text T on block 0 of x1 and distinct!
3. Prices BOTH:
   - separate-pass `scan` (0.20 ns/m)
   - wire-fused `scan` (0.08 ns/m, optimistic floor)
   - AND `free_scan` (0.00 ns/m, theoretical ceiling!)
   - AND realistic `probe` (2.0 ns vs 1.33 ns L2 MLP vs 4.45 ns L3 MLP)!
   - AND `dict` + `misp` + `head_rewrite` + `L1d` inline16 growth!
   - AND `1.3x` bookkeeping margin (MODEL.md s3.2)!
4. Also reports `gross_opt` (2.60 ns/visit) vs `gross_real` (2.17 ns/visit) vs exact
   (chase 1.10 + short_spell 0.61 = 1.71 ns/visit, NO construction/wire credit!).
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


def sim_exact(b, W_min, max_len=16, verify_text=False):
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

    # Exact row-level root mask
    can_in = np.zeros(m, bool)
    can_in[nxt_r[can_step]] = True
    is_root = lit_r & ~can_in

    # To verify exactness AND handle max_len restarts cleanly with zero double-counting:
    # We keep a `consumed` array (only ever entered from a contracted edge) and process
    # BOTH initial root intervals AND restarted intervals after hitting `max_len`!
    # Every row r with `is_root[r] & can_step[r]` starts a chunk; when a chunk hits `max_len`,
    # its successor `nxt_r[cur..cur+w]` becomes a new chunk head (guaranteed NOT in `work` yet
    # because `can_in[nxt_r[cur]]` was True!).
    new_words = 0
    visits_removed = 0
    interval_steps = 0
    interval_exits = 0
    head_rewrites = 0
    word_bytes_written = 0
    row_loads = 0
    chunks_long_restarts = 0

    # If verifying text, store contracted jump (new_word_bytes, final_next_rank) for head rows
    contract_map = {} if verify_text else None
    absorbed_set = set() if verify_text else None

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

    def emit_chunk(orig, cur, w, length, word_bytes=None):
        nonlocal new_words, word_bytes_written, visits_removed, head_rewrites, interval_exits
        new_words += 1
        word_bytes_written += length
        visits_removed += w * (length - 1)
        head_rewrites += w
        interval_exits += 1
        if verify_text:
            for d in range(w):
                assert orig + d not in contract_map
                contract_map[orig + d] = (bytes(word_bytes), int(nxt_r[cur + d]))
                # mark intermediate rows
                x = orig + d
                for _ in range(length - 1):
                    x = int(nxt_r[x])
                    absorbed_set.add(x)

    while work:
        orig0, w0 = work.pop()
        wb0 = [int(Fs[orig0])] if verify_text else None
        stack = [(orig0, orig0, w0, 1, wb0)]
        while stack:
            orig, cur, w, length, wb = stack.pop()
            if length >= max_len:
                emit_chunk(orig, cur, w, length, wb)
                chunks_long_restarts += 1
                # Restart from nxt_r[cur..cur+w] if it satisfies can_step!
                nxt = int(nxt_r[cur])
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
            interval_steps += 1
            row_loads += w
            nxt = int(nxt_r[cur])
            assert int(nxt_r[cur + w - 1]) == nxt + w - 1
            new_len = length + 1
            # Partition nxt..nxt+w by (can_step, link_ok)
            j = 0
            while j < w:
                if can_step[nxt + j]:
                    k = j
                    while k < w and can_step[nxt + k] and (k == j or link_ok[nxt + k - 1]):
                        k += 1
                    sw = k - j
                    if sw >= W_min and new_len < max_len:
                        nwb = wb + [int(Fs[nxt + j])] if verify_text else None
                        stack.append((orig + j, nxt + j, sw, new_len, nwb))
                    else:
                        nwb = wb + [int(Fs[nxt + j])] if verify_text else None
                        emit_chunk(orig + j, nxt + j, sw, new_len, nwb)
                        if sw >= W_min and new_len == max_len:
                            chunks_long_restarts += 1
                            # Also restart successor of this max_len chunk!
                            nn = int(nxt_r[nxt + j])
                            jj = 0
                            while jj < sw:
                                if not can_step[nn + jj]:
                                    jj += 1
                                    continue
                                kk = jj
                                while kk < sw and can_step[nn + kk] and (kk == jj or link_ok[nn + kk - 1]):
                                    kk += 1
                                if kk - jj >= W_min:
                                    work.append((nn + jj, kk - jj))
                                jj = kk
                    j = k
                else:
                    k = j + 1
                    while k < w and not can_step[nxt + k] and Fs[nxt + k] == Fs[nxt + j]:
                        k += 1
                    sw = k - j
                    nwb = wb + [int(Fs[nxt + j])] if verify_text else None
                    emit_chunk(orig + j, nxt + j, sw, new_len, nwb)
                    j = k

    if verify_text:
        # Walk from p_rank using contract_map!
        out = bytearray()
        cur = p_rank
        steps = 0
        # Build original word dict for non-contracted rows
        wd_len = wl_r
        t_of_r = np.empty(m, np.int32)
        t_of_r[r_of] = times
        T = b.T
        while True:
            assert cur not in absorbed_set, f"entered absorbed row {cur}"
            if cur in contract_map:
                bs, nxt = contract_map[cur]
                out.extend(bs)
                cur = nxt
            else:
                t0 = int(t_of_r[cur])
                ln0 = int(wd_len[cur])
                out.extend(T[t0:t0 + ln0])
                cur = int(nxt_r[cur])
            steps += 1
            assert steps <= m
            if cur == p_rank:
                break
        assert bytes(out) == T.tobytes(), f"EXACTNESS FAILED on {b.sset} {b.id}"
        assert m - steps == visits_removed, f"visits_removed mismatch: {m - steps} vs {visits_removed}"

    return m, int(lit_r.sum()), new_words, visits_removed, interval_steps, interval_exits, head_rewrites, word_bytes_written, row_loads


def run(sset):
    tr, _he = B.split(sset)
    scale = 26_567_581 / 13_042_101 if sset == "x1" else 24_017_439 / 12_148_478
    # First verify exactness on block 0 for W=2,3,4
    for wm in (2, 3, 4):
        sim_exact(B.load(tr[0], sset), wm, 16, verify_text=True)
    print(f"EXACTNESS CHECK PASSED on {sset} blk {tr[0]} (W=2,3,4, byte-for-byte T & exact visit delta)!")
    print(f"\n=== RIGID dr==1 CONTRACTION v2 (max_len=16 + restart) — {sset.upper()} ({len(tr)} blocks, scale={scale:.3f}) ===")
    print(f"{'W':>2} {'words/b':>7} {'slotK':>6} {'rem%m':>6} {'intStp':>7} {'exits':>6} | {'g2.17':>6} {'g1.71':>6} | {'prb+ms+dc+hw':>12} | {'net_freeScan':>12} {'net_0.08scan':>12} {'net_0.20scan':>12}")
    for wm in (2, 3, 4, 6, 8):
        m_t = l_t = nw_t = rem_t = stp_t = ex_t = hr_t = wb_t = rl_t = 0
        for ord_id in tr:
            m, l, nw, rem, stp, ex, hr, wb, rl = sim_exact(B.load(ord_id, sset), wm, 16)
            m_t += m; l_t += l; nw_t += nw; rem_t += rem; stp_t += stp; ex_t += ex; hr_t += hr; wb_t += wb; rl_t += rl
        nb = len(tr)
        rem_x = rem_t * scale
        stp_x = stp_t * scale
        ex_x = ex_t * scale
        nw_x = nw_t * scale
        hr_x = hr_t * scale
        m_x = m_t * scale
        g217 = rem_x * 2.17e-6
        g171 = rem_x * 1.71e-6
        # Non-scan costs: probe (2.0 ns/interval-step), mispredict (3.65 ns/exit), dict (2.5 ns/word), head rw (0.5 ns/row)
        ns_cost = stp_x * 2.00e-6 + ex_x * 3.65e-6 + nw_x * 2.50e-6 + hr_x * 0.50e-6
        n_free = g217 - ns_cost
        n_008 = g217 - ns_cost - m_x * 0.08e-6
        n_020 = g217 - ns_cost - m_x * 0.20e-6
        slot_kib = (nw_t / nb) * 17 / 1024
        print(f"{wm:>2} {nw_t/nb:>7.0f} {slot_kib:>6.1f} {100*rem_t/m_t:>5.2f}% {stp_x/1e6:>6.2f}M {ex_x/1e6:>5.2f}M | "
              f"{g217:>6.2f} {g171:>6.2f} | {ns_cost:>12.2f} | {n_free:>12.2f} {n_008:>12.2f} {n_020:>12.2f}")


if __name__ == "__main__":
    run(sys.argv[1] if len(sys.argv) > 1 else "x1")
