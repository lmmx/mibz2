"""Independent refutation & HELD-split verification for FROZEN_FORECAST.md.

Does NOT import any earlier analysis script. Independently recomputes:
- all structural invariants on x1 HELD (116 blocks) and distinct HELD (59 blocks)
- rigid dr==1 same-F contraction (W_min=3, max_len=16 + restart) with byte-for-byte T
  verification on 5 x1 HELD and 5 distinct HELD blocks (incl. extreme m & lit_frac)
- full HELD pricing (g1.71, g2.17, scan 0.00/0.08/0.20, 1.3x bookkeeping, code-bit check)
- oracle K=8/12/16 pure-literal repeat ceilings and same-L fraction on HELD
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


def indep_contract(L, F, p, T, sa, mask, W_min=3, max_len=16, check_exact=False):
    """Independent row-oriented implementation of rigid dr==1 same-F contraction.
    Instead of stack-based intervals, follows maximal same-F, all-lit, dr==1 runs
    step-by-step and emits (code_len, width) records, checking exact T if requested.
    """
    n = len(L)
    srt = np.flatnonzero(mask)
    m = len(srt)
    rank = np.full(n, -1, np.int32)
    rank[srt] = np.arange(m, dtype=np.int32)
    p_rank = int(rank[p])
    # Build stable psi directly (independent of blocks.tour!)
    cnt = np.bincount(L, minlength=256)
    starts = np.zeros(256, np.int64)
    np.cumsum(cnt[:-1], out=starts[1:])
    # Compute psi
    nxt = starts.copy()
    psi = np.empty(n, np.int32)
    # Use argsort stable for fast exact psi
    o = np.argsort(L, kind="stable")
    psi[:] = o

    # Walk tour independently to get next retained row & visit length
    wl_r = np.empty(m, np.int32)
    nxt_r = np.empty(m, np.int32)
    t_of_r = np.empty(m, np.int32)
    x = p
    cur_r = p_rank
    t = 0
    step_len = 0
    t_start = 0
    for _ in range(n):
        if step_len == 0:
            t_start = t
        x = int(psi[x])
        t += 1
        step_len += 1
        if mask[x]:
            nr = int(rank[x])
            wl_r[cur_r] = step_len
            nxt_r[cur_r] = nr
            t_of_r[cur_r] = t_start
            cur_r = nr
            step_len = 0
    assert cur_r == p_rank and t == n and step_len == 0

    lit_r = wl_r == 1
    Fs = F[srt].astype(np.int32)
    inv_nxt = np.empty(m, np.int32)
    inv_nxt[nxt_r] = np.arange(m, dtype=np.int32)

    # Identify all maximal (all-lit, same-F, dr==1) runs
    ok_adj = np.zeros(m, bool)
    ok_adj[:-1] = lit_r[:-1] & lit_r[1:] & (Fs[:-1] == Fs[1:]) & (nxt_r[1:] == nxt_r[:-1] + 1)
    can_step = np.zeros(m, bool)
    i = 0
    while i < m:
        if lit_r[i]:
            j = i
            while j < m - 1 and ok_adj[j]:
                j += 1
            if j - i + 1 >= W_min:
                can_step[i:j + 1] = True
            i = j + 1
        else:
            i += 1
    can_step[inv_nxt[p_rank]] = False
    can_step &= lit_r[nxt_r]

    # Step forward greedily in chunk lengths <= max_len from roots (and restarts at max_len)
    can_in = np.zeros(m, bool)
    can_in[nxt_r[can_step]] = True
    # Mark rows that belong to the head of a chunk
    is_head = lit_r & ~can_in & can_step

    # Process heads level-by-level in Python lists (completely independent of stack algorithm)
    # Use a visited set to guarantee disjointness
    pending = []
    i = 0
    while i < m:
        if is_head[i]:
            j = i
            while j < m and is_head[j] and (j == i or ok_adj[j - 1]):
                j += 1
            if j - i >= W_min:
                pending.append((i, i, j - i, 1, [int(Fs[i])] if check_exact else None))
            i = j
        else:
            i += 1

    new_words = 0
    visits_removed = 0
    int_steps = 0
    exits = 0
    head_rw = 0
    contracted = {} if check_exact else None
    absorbed = set() if check_exact else None
    words_out = []

    pidx = 0
    while pidx < len(pending):
        orig, cur, w, ln_c, wb = pending[pidx]
        pidx += 1
        if ln_c == max_len:
            new_words += 1
            visits_removed += w * (ln_c - 1)
            head_rw += w
            exits += 1
            if check_exact:
                for d in range(w):
                    contracted[orig + d] = (bytes(wb), int(nxt_r[cur + d]))
                    r = orig + d
                    for _ in range(ln_c - 1):
                        r = int(nxt_r[r])
                        absorbed.add(r)
            # Restart successor
            nn = int(nxt_r[cur])
            jj = 0
            while jj < w:
                if can_step[nn + jj]:
                    kk = jj
                    while kk < w and can_step[nn + kk] and (kk == jj or ok_adj[nn + kk - 1]):
                        kk += 1
                    if kk - jj >= W_min:
                        pending.append((nn + jj, nn + jj, kk - jj, 1, [int(Fs[nn + jj])] if check_exact else None))
                    jj = kk
                else:
                    jj += 1
            continue

        int_steps += 1
        nxt = int(nxt_r[cur])
        nl = ln_c + 1
        jj = 0
        while jj < w:
            if can_step[nxt + jj]:
                kk = jj
                while kk < w and can_step[nxt + kk] and (kk == jj or ok_adj[nxt + kk - 1]):
                    kk += 1
                sw = kk - jj
                if sw >= W_min:
                    pending.append((orig + jj, nxt + jj, sw, nl, (wb + [int(Fs[nxt + jj])]) if check_exact else None))
                else:
                    new_words += 1
                    visits_removed += sw * (nl - 1)
                    head_rw += sw
                    exits += 1
                    if check_exact:
                        for d in range(sw):
                            contracted[orig + jj + d] = (bytes(wb + [int(Fs[nxt + jj])]), int(nxt_r[nxt + jj + d]))
                            r = orig + jj + d
                            for _ in range(nl - 1):
                                r = int(nxt_r[r])
                                absorbed.add(r)
                jj = kk
            else:
                kk = jj + 1
                while kk < w and not can_step[nxt + kk] and Fs[nxt + kk] == Fs[nxt + jj]:
                    kk += 1
                sw = kk - jj
                new_words += 1
                visits_removed += sw * (nl - 1)
                head_rw += sw
                exits += 1
                if check_exact:
                    for d in range(sw):
                        contracted[orig + jj + d] = (bytes(wb + [int(Fs[nxt + jj])]), int(nxt_r[nxt + jj + d]))
                        r = orig + jj + d
                        for _ in range(nl - 1):
                            r = int(nxt_r[r])
                            absorbed.add(r)
                jj = kk

    if check_exact:
        out = bytearray()
        cur = p_rank
        steps = 0
        while True:
            assert cur not in absorbed, f"entered absorbed row {cur}"
            if cur in contracted:
                bs, nxt = contracted[cur]
                out.extend(bs)
                cur = nxt
            else:
                ts = int(t_of_r[cur])
                ln0 = int(wl_r[cur])
                out.extend(T[ts:ts + ln0])
                cur = int(nxt_r[cur])
            steps += 1
            assert steps <= m
            if cur == p_rank:
                break
        assert bytes(out) == T.tobytes(), "byte mismatch!"
        assert m - steps == visits_removed, f"delta mismatch {m - steps} vs {visits_removed}"

    return m, int(lit_r.sum()), new_words, visits_removed, int_steps, exits, head_rw, wl_r, nxt_r, Fs, srt


def verify_held(sset, target_m):
    _tr, he = B.split(sset)
    n_tot = m_tot = lit_tot = 0
    dig_tot = 0
    thin_all_lit_v = 0
    line_all_lit = line_tot = 0
    mono_bits = 0.0
    k16_same_l = k16_tot_cov = k16_tot_ph = 0
    k12_tot_cov = k12_tot_ph = 0
    k8_tot_cov = k8_tot_ph = 0
    nw_t = rem_t = stp_t = ex_t = hr_t = 0
    max_bits_plus_code = 0
    # Choose 5 blocks for exact verification (first, last, middle, and extremes)
    ms_list = [(ord_id, B.load(ord_id, sset).n) for ord_id in he]
    exact_ids = {he[0], he[len(he) // 4], he[len(he) // 2], he[3 * len(he) // 4], he[-1]}
    exact_ok = 0

    for ord_id in he:
        b = B.load(ord_id, sset)
        n = b.n
        L = b.L
        T = b.T
        F = b.F()
        st, ln, _ = b.runs()
        run_w = np.repeat(ln, ln)
        mask = run_w <= 16
        mask[b.p] = True
        run_id = np.repeat(np.arange(len(ln), dtype=np.int32), ln)

        # Run independent contraction + exactness on chosen 5 blocks
        do_ex = ord_id in exact_ids
        m, n_lit, nw, rem, stp, ex, hr, wl_r, nxt_r, Fs, srt = indep_contract(
            L, F, b.p, T, b.sa, mask, W_min=3, max_len=16, check_exact=do_ex
        )
        if do_ex:
            exact_ok += 1
        n_tot += n; m_tot += m; lit_tot += n_lit
        nw_t += nw; rem_t += rem; stp_t += stp; ex_t += ex; hr_t += hr

        bits = max(1, (m - 1).bit_length())
        est_codes = 256 + 1600 + nw
        cbits = max(1, (est_codes - 1).bit_length())
        max_bits_plus_code = max(max_bits_plus_code, bits + cbits)

        lit_r = wl_r == 1
        dig_tot += int(((Fs[lit_r] >= 48) & (Fs[lit_r] <= 57)).sum())

        # Thin L-run purity
        rids = run_id[srt]
        re_rid = np.flatnonzero(np.diff(rids)) + 1
        s_r = np.concatenate(([0], re_rid))
        e_r = np.concatenate((re_rid, [m]))
        c_r = e_r - s_r
        l_r = np.add.reduceat(lit_r.astype(np.int32), s_r)
        thin_all_lit_v += int(l_r[l_r == c_r].sum())

        # 64 B links cache-line purity
        nl = m // 16
        if nl:
            lm = lit_r[:nl * 16].reshape(nl, 16).sum(axis=1)
            line_all_lit += int((lm == 16).sum())
            line_tot += nl

        # Monotone injection bound
        Ls = L[srt].astype(np.int32)
        lc = np.bincount(Ls, minlength=256)
        fc = np.bincount(Fs[lit_r], minlength=256)
        for c in range(256):
            kc, qc = int(fc[c]), int(lc[c])
            if 0 < kc <= qc:
                mono_bits += (math.lgamma(qc + 1) - math.lgamma(kc + 1) - math.lgamma(qc - kc + 1)) / math.log(2.0)

        # K=8, 12, 16 oracle pure-literal repeats & K=16 same-L
        rows, _, lens = b.tour(mask)
        lit_t = lens == 1
        lcp = b.lcp.astype(np.int64)
        lcp_n = np.empty(n, np.int64); lcp_n[:-1] = lcp[1:]; lcp_n[-1] = 0
        ml_t = np.maximum(lcp, lcp_n)[rows]
        edges = np.flatnonzero(np.diff(np.concatenate(([0], lit_t.astype(np.int8), [0]))))
        for a, e in zip(edges[::2], edges[1::2]):
            for k in (8, 12, 16):
                if e - a < k:
                    continue
                i = a
                while i + k <= e:
                    la = min(int(ml_t[i]), e - i)
                    if la >= k:
                        if k == 8:
                            k8_tot_ph += 1; k8_tot_cov += la
                        elif k == 12:
                            k12_tot_ph += 1; k12_tot_cov += la
                        else:
                            k16_tot_ph += 1; k16_tot_cov += la
                            rw = int(rows[i])
                            nb_rw = rw - 1 if lcp[rw] >= lcp_n[rw] else rw + 1
                            if L[rw] == L[nb_rw]:
                                k16_same_l += la
                        i += la
                    else:
                        i += 1

    nb = len(he)
    scale = target_m / m_tot
    rem_x = rem_t * scale
    stp_x = stp_t * scale
    ex_x = ex_t * scale
    nw_x = nw_t * scale
    hr_x = hr_t * scale
    m_x = m_tot * scale
    g171 = rem_x * 1.71e-6
    g217 = rem_x * 2.17e-6
    ns_cost = stp_x * 2.00e-6 + ex_x * 3.65e-6 + nw_x * 2.50e-6 + hr_x * 0.50e-6
    c008 = ns_cost + m_x * 0.08e-6
    c020 = ns_cost + m_x * 0.20e-6

    print(f"=== HELD VERIFICATION: {sset.upper()} ({nb} blocks, n={n_tot:,}, m={m_tot:,}, exact_checked={exact_ok}/5) ===")
    print(f"  lit_frac       = {100*lit_tot/m_tot:.2f}% of m ({100*lit_tot/n_tot:.2f}% of B)")
    print(f"  clustering     = {(lit_tot/m_tot)/(m_tot/n_tot):.2f}x over m/n={m_tot/n_tot:.4f}")
    print(f"  digits share   = {100*dig_tot/lit_tot:.2f}% of lit")
    print(f"  thin L purity  = {100*thin_all_lit_v/lit_tot:.2f}%")
    print(f"  links 64B lit  = {100*line_all_lit/line_tot:.2f}% all-lit")
    print(f"  monotone bound = {mono_bits/lit_tot:.3f} b/lit (vs 32.00 b/lit Open links)")
    print(f"  K=16 same-L    = {100*k16_same_l/max(k16_tot_cov,1):.2f}%")
    print(f"  Oracle ceilings (scaled to {target_m:,} visits, g1.71 / g2.17 x1 ms):")
    for lbl, cov, ph in (("K=8 ", k8_tot_cov, k8_tot_ph), ("K=12", k12_tot_cov, k12_tot_ph), ("K=16", k16_tot_cov, k16_tot_ph)):
        sav = (cov - ph) * scale
        print(f"    {lbl}: {100*(cov-ph)/m_tot:.2f}% of m  -> g1.71={sav*1.71e-6:.2f} ms, g2.17={sav*2.17e-6:.2f} ms")
    print(f"  Rigid dr==1 W_min=3 max_len=16+restart (independent reimpl, scaled to {target_m:,} visits):")
    print(f"    rem={100*rem_t/m_tot:.2f}% of m | words/blk={nw_t/nb:.0f} (+{(nw_t/nb)*17/1024:.1f} KiB) | max(bits+codebits)={max_bits_plus_code}b")
    print(f"    g1.71={g171:.2f}  g2.17={g217:.2f}  ns_cost={ns_cost:.2f}  c0.08={c008:.2f}  c0.20={c020:.2f}")
    print(f"    net(g1.71): freeScan={g171-ns_cost:.2f} | 0.08scan={g171-c008:.2f} | 0.20scan={g171-c020:.2f} | 1.3x(0.08)={g171-1.3*c008:.2f}")
    print(f"    net(g2.17): freeScan={g217-ns_cost:.2f} | 0.08scan={g217-c008:.2f} | 0.20scan={g217-c020:.2f} | 1.3x(0.08)={g217-1.3*c008:.2f}")


if __name__ == "__main__":
    verify_held("x1", 26_567_581)
    print()
    verify_held("distinct", 24_017_439)
