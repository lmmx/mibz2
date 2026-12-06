#!/usr/bin/env python3
"""Stage 1 exhaustive oracle for monochromatic composed jumps (Theorems 1-4).

Independently verifies over ALL extended BWTs L in {a,b}^{1..12} (8,190) and
{a,b,c}^{1..8} (9,840) (18,030 strings total, including non-primitive and
multi-cycle) plus explicit orig_ptr / periodic / Sturmian edge cases:

  - Theorem 1: Whole-band FL-unary jump contraction (J1_FL): width monotonicity,
    A-disjoint cycle handling, exact first-hit gaps, hit depths, touch stops,
    deaths, and forward chase word factors.
  - Theorem 2: Span-deferred wavefront group jumping (J2_span): O(1) group
    advances when active seed span stays inside one F-band disjoint from A,
    exact parity on hits, depths, and chase word factors.
  - Theorem 3: Dual LF-unary contraction (S2_LF) and exact Seed/Non-Unary
    Duality: a width->=2 L-run R_j with B_j disjoint from A is LF-non-unary iff
    B_j's interior contains an L-run boundary; contracted LF-unary spelling
    matches direct LF word spelling byte-for-byte.
  - Theorem 4: Bijective orbit disjointness of LF spelling across derived runs
    (zero row collisions across all r_D representatives before hitting A), plus
    exact forward FL-unary spelling (S3_FL) staying strictly inside single
    F-bands on every derived run.
"""

from __future__ import annotations

import itertools
import json
import sys
import time
from collections import defaultdict
from pathlib import Path


def build_lf_fl_runs(L: str):
    """Build LF, FL, L-runs R_j, and F-bands B_m for arbitrary string L."""
    n = len(L)
    alpha = sorted(set(L))
    counts = {c: 0 for c in alpha}
    for c in L:
        counts[c] += 1
    C = {}
    acc = 0
    for c in alpha:
        C[c] = acc
        acc += counts[c]

    # LF[i] = C[L[i]] + rank(L[i], i)
    seen = {c: 0 for c in alpha}
    LF = [0] * n
    FL = [0] * n
    F = [""] * n
    for i, c in enumerate(L):
        pos = C[c] + seen[c]
        seen[c] += 1
        LF[i] = pos
        FL[pos] = i
        F[pos] = c

    # Maximal equal-letter L-runs R_j = (u_j, len_j, c_j, a_j)
    l_runs = []
    l_run_of = [0] * n
    i = 0
    while i < n:
        c = L[i]
        j = i + 1
        while j < n and L[j] == c:
            j += 1
        idx = len(l_runs)
        l_runs.append((i, j - i, c, LF[i]))
        for k in range(i, j):
            l_run_of[k] = idx
        i = j

    # F-bands sorted by a_m: B_m = (a_m, len_m, c_m, u_m, l_idx)
    f_bands_raw = sorted(
        [(a, ln, c, u, idx) for idx, (u, ln, c, a) in enumerate(l_runs)],
        key=lambda x: x[0],
    )
    f_band_of = [0] * n
    for m, (a, ln, _c, _u, _lidx) in enumerate(f_bands_raw):
        for k in range(a, a + ln):
            f_band_of[k] = m

    return alpha, C, F, LF, FL, l_runs, l_run_of, f_bands_raw, f_band_of


def context_interval(L: str, C: dict[str, int], LF: list[int], w: str):
    """Exact BWT interval [lo, hi) for prefix context w via backward search."""
    n = len(L)
    lo, hi = 0, n
    for c in reversed(w):
        if c not in C:
            return (0, 0)
        # count occurrences of c in L[0..lo) and L[0..hi)
        r_lo = L.count(c, 0, lo)
        r_hi = r_lo + L.count(c, lo, hi)
        lo = C[c] + r_lo
        hi = C[c] + r_hi
        if lo >= hi:
            return (0, 0)
    return (lo, hi)


def make_anchor_sets(n: int, lo: int, hi: int, orig_ptr: int | None):
    """Return anchor set A (sorted rows), hitting gaps G_in, touching gaps G_touch."""
    A = set(range(lo, hi))
    if orig_ptr is not None:
        A.add(orig_ptr)
    A_sorted = sorted(A)
    g_in = set()
    g_touch = set()
    for g in range(n - 1):
        in0 = g in A
        in1 = (g + 1) in A
        if in0 and in1:
            g_in.add(g)
        elif in0 or in1:
            g_touch.add(g)
    return A, A_sorted, g_in, g_touch


def check_instance(L: str, lo: int, hi: int, orig_ptr: int | None, stats: dict):
    """Verify Theorems 1-5 and forward FL-unary spelling on one (L, [lo, hi), orig_ptr) case."""
    n = len(L)
    if hi <= lo:
        return
    alpha, C, F, LF, FL, l_runs, l_run_of, f_bands, f_band_of = build_lf_fl_runs(L)
    r = len(l_runs)
    A, A_sorted, g_in, g_touch = make_anchor_sets(n, lo, hi, orig_ptr)

    # Initial seeds S_0: all L-run boundaries u_j - 1 (j >= 1) union touching cuts
    seeds_set = set()
    for u, _ln, _c, _a in l_runs[1:]:
        seeds_set.add(u - 1)
    seeds_set |= g_touch
    seeds = sorted(seeds_set)

    # ------------------------------------------------------------------
    # Reference single-step Lambda^-1 chase from every seed in S_0
    # ------------------------------------------------------------------
    def single_step_chase(g0: int):
        if g0 in g_in:
            return ("hit", g0, 0, "")
        m = f_band_of[g0]
        a, ln, c, u, _ = f_bands[m]
        if g0 + 1 >= a + ln:
            return ("dead", g0, 0, "")
        g = g0
        word = []
        depth = 0
        seen_g = {g}
        while True:
            m = f_band_of[g]
            a, ln, c, u, _ = f_bands[m]
            if g + 1 >= a + ln:
                return ("dead", g, depth, "".join(word))
            g = g + (u - a)
            depth += 1
            word.append(c)
            if g in g_in:
                return ("hit", g, depth, "".join(word))
            if g in g_touch:
                return ("touch", g, depth, "".join(word))
            if g in seen_g:
                return ("cycle", g, depth, "".join(word))
            seen_g.add(g)

    ref_chases = {s: single_step_chase(s) for s in seeds}

    # ------------------------------------------------------------------
    # Theorem 1: Whole-band FL-unary jump contraction (J1_FL)
    # ------------------------------------------------------------------
    # Edge m -> m' iff ln >= 2, R_m disjoint from A, and R_m subset B_{m'}.
    # Note: R_m subset B_{m'} implies ln' >= ln >= 2.
    fl_next = [-1] * r
    fl_unary_edges = 0
    for m, (a, ln, c, u, _lidx) in enumerate(f_bands):
        if ln < 2:
            continue
        # Check R_m = [u, u+ln) disjoint from A
        # (equivalently no row in [u, u+ln) belongs to A; note this guarantees
        #  [u, u+ln-1) contains no gap in g_in U g_touch)
        if any(row in A for row in range(u, u + ln)):
            continue
        m2 = f_band_of[u]
        a2, ln2, _c2, _u2, _ = f_bands[m2]
        if u >= a2 and u + ln <= a2 + ln2:
            # Verify Theorem 1 width monotonicity
            if ln > ln2:
                raise AssertionError(f"Width monotonicity violated: {ln} > {ln2} on L={L}")
            fl_next[m] = m2
            fl_unary_edges += 1
    stats["fl_unary_edges"] += fl_unary_edges

    # Contract paths in fl_next with cycle detection
    # jump_dest[m] = (end_band, total_delta, step_count, word_str, is_cycle)
    # A jump from m applies the step OUT of m, then OUT of fl_next[m], ...,
    # stopping when it enters a band m_end with fl_next[m_end] == -1 (so the
    # state is now inside m_end, NOT yet stepping out of m_end).
    # Wait: if fl_next[m] != -1, then stepping out of m lands inside fl_next[m]
    # and we can compose all consecutive fl_next edges!
    # Convention: for any band m with fl_next[m] != -1, jump[m] moves a gap g in B_m
    # across k >= 1 unary steps into B_{end_band} where fl_next[end_band] == -1
    # (or flags is_cycle = True if the chain is an A-disjoint periodic cycle).
    jump_fl = [None] * r
    state = [0] * r  # 0=unvisited, 1=visiting, 2=done

    for m0 in range(r):
        if fl_next[m0] == -1 or state[m0] == 2:
            continue
        path = []
        cur = m0
        while cur != -1 and fl_next[cur] != -1 and state[cur] == 0:
            state[cur] = 1
            path.append(cur)
            cur = fl_next[cur]
        if cur != -1 and state[cur] == 1:
            # Periodic cycle disjoint from A: verify equal width
            cyc_start = path.index(cur)
            cyc = path[cyc_start:]
            w0 = f_bands[cyc[0]][1]
            for cm in cyc:
                if f_bands[cm][1] != w0:
                    raise AssertionError(f"Cycle width mismatch on L={L}")
            for pm in path:
                jump_fl[pm] = (-1, 0, 0, "", True)
                state[pm] = 2
            stats["fl_cycles"] += 1
        else:
            # Either cur has fl_next[cur] == -1 (terminal band) or state[cur] == 2
            if cur != -1 and state[cur] == 2 and jump_fl[cur] is not None:
                dest, d_acc, s_acc, w_acc, is_cyc = jump_fl[cur]
            else:
                dest, d_acc, s_acc, w_acc, is_cyc = cur, 0, 0, "", False
            for pm in reversed(path):
                if is_cyc:
                    jump_fl[pm] = (-1, 0, 0, "", True)
                else:
                    a, _ln, c, u, _ = f_bands[pm]
                    d_acc = (u - a) + d_acc
                    s_acc = 1 + s_acc
                    w_acc = c + w_acc
                    jump_fl[pm] = (dest, d_acc, s_acc, w_acc, False)
                state[pm] = 2

    # Run J1_FL chase from every seed and compare with ref_chases
    for s in seeds:
        if s in g_in:
            got = ("hit", s, 0, "")
        else:
            m = f_band_of[s]
            a, ln, _c, _u, _ = f_bands[m]
            if s + 1 >= a + ln:
                got = ("dead", s, 0, "")
            else:
                g = s
                depth = 0
                words = []
                seen_g = {g}
                got = None
                while True:
                    m = f_band_of[g]
                    a, ln, c, u, _ = f_bands[m]
                    if g + 1 >= a + ln:
                        got = ("dead", g, depth, "".join(words))
                        break
                    jf = jump_fl[m]
                    if jf is not None:
                        dest, d_tot, st, w_str, is_cyc = jf
                        if is_cyc:
                            got = ("cycle", g, depth, "".join(words))
                            break
                        g += d_tot
                        depth += st
                        words.append(w_str)
                        # After unary jump we are strictly inside B_{dest} disjoint from A
                        if f_band_of[g] != dest:
                            raise AssertionError(f"J1_FL landed in wrong band on L={L}")
                        if g in g_in or g in g_touch:
                            raise AssertionError(f"J1_FL landed in A on L={L}")
                        if g in seen_g:
                            got = ("cycle", g, depth, "".join(words))
                            break
                        seen_g.add(g)
                    else:
                        # Single non-unary step out of B_m
                        g = g + (u - a)
                        depth += 1
                        words.append(c)
                        if g in g_in:
                            got = ("hit", g, depth, "".join(words))
                            break
                        if g in g_touch:
                            got = ("touch", g, depth, "".join(words))
                            break
                        if g in seen_g:
                            got = ("cycle", g, depth, "".join(words))
                            break
                        seen_g.add(g)
        ref = ref_chases[s]
        if ref[0] == "cycle":
            if got[0] != "cycle":
                raise AssertionError(f"J1_FL cycle mismatch on L={L}, s={s}: {got} vs {ref}")
        elif got != ref:
            raise AssertionError(f"J1_FL mismatch on L={L}, s={s}: {got} vs {ref}")

    # ------------------------------------------------------------------
    # Theorem 2: Span-deferred wavefront group jumping (J2_span)
    # ------------------------------------------------------------------
    # Group step-0 surviving seeds by initial F-band
    init_groups = defaultdict(list)
    j2_results = {}
    for s in seeds:
        if s in g_in:
            j2_results[s] = ("hit", s, 0, "")
            continue
        m = f_band_of[s]
        a, ln, _c, _u, _ = f_bands[m]
        if s + 1 >= a + ln:
            j2_results[s] = ("dead", s, 0, "")
            continue
        init_groups[m].append(s)

    # Queue of active groups: (band_m, base_g, rel_offsets_with_orig_seed, depth, word, seen_bases)
    # rel_offsets_with_orig_seed = list of (delta_from_base, orig_seed), sorted by delta, first delta == 0
    queue = []
    for m, slist in init_groups.items():
        slist.sort()
        b0 = slist[0]
        queue.append((m, b0, [(x - b0, x) for x in slist], 0, "", frozenset({b0})))

    while queue:
        m, base, elems, depth, word, seen_b = queue.pop()
        a, ln, c, u, _ = f_bands[m]
        # First apply whole-band unary jump if available
        jf = jump_fl[m]
        if jf is not None:
            dest, d_tot, st, w_str, is_cyc = jf
            if is_cyc:
                for _d, os in elems:
                    j2_results[os] = ("cycle", base, depth, word)
                continue
            new_base = base + d_tot
            if new_base in seen_b:
                for _d, os in elems:
                    j2_results[os] = ("cycle", new_base, depth + st, word + w_str)
                continue
            queue.append((dest, new_base, elems, depth + st, word + w_str, seen_b | {new_base}))
            continue

        # Single-step FL on span [base, base + max_delta + 1)
        max_delta = elems[-1][0]
        nb = base + (u - a)
        span_lo = nb
        span_hi = (
            nb + max_delta + 2
        )  # exclusive row upper bound covering last gap (nb+max_delta, nb+max_delta+1)
        new_depth = depth + 1
        new_word = word + c
        m2 = f_band_of[span_lo]
        a2, ln2, _c2, _u2, _ = f_bands[m2]
        # O(1) span containment check: strictly inside B_{m2} AND disjoint from A
        span_in_band = (span_lo >= a2) and (span_hi <= a2 + ln2)
        span_hits_a = any(row in A for row in range(span_lo, span_hi))
        if span_in_band and not span_hits_a:
            if nb in seen_b:
                for _d, os in elems:
                    j2_results[os] = ("cycle", nb, new_depth, new_word)
                continue
            queue.append((m2, nb, elems, new_depth, new_word, seen_b | {nb}))
            if len(elems) >= 2:
                stats["j2_multi_group_jumps"] += 1
        else:
            # Partition elements by status / destination F-band
            sub = defaultdict(list)
            for delta, os in elems:
                g = nb + delta
                if g in g_in:
                    j2_results[os] = ("hit", g, new_depth, new_word)
                elif g in g_touch:
                    j2_results[os] = ("touch", g, new_depth, new_word)
                else:
                    mg = f_band_of[g]
                    ag, lng, _cg, _ug, _ = f_bands[mg]
                    if g + 1 >= ag + lng:
                        j2_results[os] = ("dead", g, new_depth, new_word)
                    else:
                        sub[mg].append((g, os))
            for mg, glist in sub.items():
                glist.sort()
                b1 = glist[0][0]
                if b1 in seen_b:
                    for _g, os in glist:
                        j2_results[os] = ("cycle", b1, new_depth, new_word)
                else:
                    queue.append(
                        (
                            mg,
                            b1,
                            [(g - b1, os) for g, os in glist],
                            new_depth,
                            new_word,
                            seen_b | {b1},
                        )
                    )

    for s in seeds:
        ref = ref_chases[s]
        got = j2_results[s]
        if ref[0] == "cycle":
            if got[0] != "cycle":
                raise AssertionError(f"J2_span cycle mismatch on L={L}, s={s}: {got} vs {ref}")
        elif got != ref:
            raise AssertionError(f"J2_span mismatch on L={L}, s={s}: {got} vs {ref}")

    # ------------------------------------------------------------------
    # Theorem 3: Dual LF-unary contraction (S2_LF) & Seed/Non-Unary Duality
    # ------------------------------------------------------------------
    l_boundaries = {u - 1 for u, _ln, _c, _a in l_runs[1:]}
    lf_next = [-1] * r
    for j, (u, ln, c, a) in enumerate(l_runs):
        # B_j = [a, a + ln)
        disjoint_a = not any(row in A for row in range(a, a + ln))
        # Check B_j subset single L-run R_{j'}
        j2 = l_run_of[a]
        u2, ln2, _c2, _a2 = l_runs[j2]
        in_single_lrun = (a >= u2) and (a + ln <= u2 + ln2)
        if disjoint_a and in_single_lrun:
            lf_next[j] = j2
            stats["lf_unary_edges"] += 1

        # Verify Theorem 3 exact Seed/Non-Unary Duality:
        if ln == 1:
            if disjoint_a and lf_next[j] == -1:
                raise AssertionError(f"Width-1 run outside A not LF-unary on L={L}")
        elif disjoint_a:
            has_l_bnd_inside = any(g in l_boundaries for g in range(a, a + ln - 1))
            if (lf_next[j] == -1) != has_l_bnd_inside:
                raise AssertionError(
                    f"Theorem 3 duality violated on L={L}, j={j}: lf_next={lf_next[j]}, has_bnd={has_l_bnd_inside}"
                )

    # Contract LF-unary paths: jump_lf[j] = (end_lrun, delta_tot, steps, rev_word_str, is_cycle)
    # Applying jump_lf[j] to row y in R_j steps OUT of R_j, OUT of lf_next[j], ...,
    # landing at row y + delta_tot strictly inside R_{end_lrun} where lf_next[end_lrun] == -1
    # (and disjoint from A at every intermediate row).
    jump_lf = [None] * r
    lstate = [0] * r
    for j0 in range(r):
        if lf_next[j0] == -1 or lstate[j0] == 2:
            continue
        path = []
        cur = j0
        while cur != -1 and lf_next[cur] != -1 and lstate[cur] == 0:
            lstate[cur] = 1
            path.append(cur)
            cur = lf_next[cur]
        if cur != -1 and lstate[cur] == 1:
            for pj in path:
                jump_lf[pj] = (-1, 0, 0, "", True)
                lstate[pj] = 2
            stats["lf_cycles"] += 1
        else:
            if cur != -1 and lstate[cur] == 2 and jump_lf[cur] is not None:
                dest, d_acc, s_acc, w_acc, is_cyc = jump_lf[cur]
            else:
                dest, d_acc, s_acc, w_acc, is_cyc = cur, 0, 0, "", False
            for pj in reversed(path):
                if is_cyc:
                    jump_lf[pj] = (-1, 0, 0, "", True)
                else:
                    u, _ln, c, a = l_runs[pj]
                    d_acc = (a - u) + d_acc
                    s_acc = 1 + s_acc
                    w_acc = (
                        w_acc + c
                    )  # forward-order factor: c emitted first in LF is last in forward word
                    jump_lf[pj] = (dest, d_acc, s_acc, w_acc, False)
                lstate[pj] = 2

    # ------------------------------------------------------------------
    # Derived runs on A, Theorem 4 (Bijective Orbit Disjointness),
    # Contracted LF-unary spelling (S2_LF), and Forward FL-unary spelling (S3_FL)
    # ------------------------------------------------------------------
    # Build derived run starts inside A_sorted using ref_chases hits
    hit_gaps = {res[1] for res in ref_chases.values() if res[0] == "hit"}
    # A run inside A_sorted breaks between A_sorted[k] and A_sorted[k+1] iff
    # A_sorted[k+1] != A_sorted[k] + 1 OR A_sorted[k] in hit_gaps.
    runs_a = []
    cur_start = 0
    for idx in range(len(A_sorted)):
        is_last = idx + 1 == len(A_sorted)
        if is_last or A_sorted[idx + 1] != A_sorted[idx] + 1 or A_sorted[idx] in hit_gaps:
            runs_a.append(A_sorted[cur_start : idx + 1])
            cur_start = idx + 1

    # Theorem 4: Bijective orbit disjointness of LF spelling across runs_a
    # Theorem 5: Universal L-run coverage: visited L-runs == all L-runs intersecting an A-hitting cycle
    visited_lf_rows = set()
    visited_l_runs = set()
    for run_rows in runs_a:
        rep = run_rows[0]
        # Direct reference LF walk from rep back to A
        y = rep
        ref_rev = []
        while True:
            if y in visited_lf_rows:
                raise AssertionError(f"Theorem 4 orbit collision at row {y} on L={L}")
            visited_lf_rows.add(y)
            visited_l_runs.add(l_run_of[y])
            ref_rev.append(L[y])
            y = LF[y]
            if y in A:
                break
        ref_src = y
        ref_word = "".join(reversed(ref_rev))

        # Contracted LF-unary walk (S2_LF) from rep back to A
        y2 = rep
        got_rev = []
        while True:
            lj = l_run_of[y2]
            jl = jump_lf[lj]
            if jl is not None:
                dest, d_tot, _st, w_str, is_cyc = jl
                if is_cyc:
                    raise AssertionError(f"S2_LF hit A-disjoint cycle from A on L={L}")
                got_rev.append(w_str)
                y2 += d_tot
                if l_run_of[y2] != dest or y2 in A:
                    raise AssertionError(f"S2_LF landed invalidly on L={L}")
            else:
                u, _ln, c, a = l_runs[lj]
                got_rev.append(c)
                y2 += a - u
                if y2 in A:
                    break
        got_word = "".join(reversed(got_rev))
        if y2 != ref_src or got_word != ref_word:
            raise AssertionError(
                f"S2_LF spelling mismatch on L={L}, rep={rep}: ({y2},{got_word}) vs ({ref_src},{ref_word})"
            )

        # Verify every row in run_rows has the exact same return word & slope-1 FL map
        # AND check forward FL-unary spelling (S3_FL) stays strictly inside single F-bands!
        # Wait: note that a run in A_sorted is a *destination* run of LF_D (an L_D run!),
        # whereas its FL image is a source run of FL_D! Wait: let's check both!
        # In L_D: runs_a are maximal runs of equal backward return word (from rep via LF to ref_src).
        # Every row r_i = rep + delta in run_rows has LF^d(r_i) = ref_src + delta,
        # so starting at source interval [ref_src, ref_src + len(run_rows)),
        # forward FL walks strictly inside single F-bands for all d steps back to run_rows!
        w_run = len(run_rows)
        x_lo = ref_src
        x_hi = ref_src + w_run
        fwd_parts = []
        x = x_lo
        steps_fwd = 0
        while True:
            # Verify entire interval [x, x + w_run) stays inside ONE F-band!
            m = f_band_of[x]
            a, ln, c, u, _ = f_bands[m]
            if x + w_run > a + ln:
                raise AssertionError(
                    f"Forward source run [{x},{x + w_run}) split across F-band [{a},{a + ln}) on L={L}"
                )
            jf = jump_fl[m]
            if jf is not None and steps_fwd > 0:
                # Note: at steps_fwd == 0 we start IN A, so R_m might hit A (already checked by fl_next)
                dest, d_tot, st, w_str, is_cyc = jf
                if is_cyc:
                    raise AssertionError(f"S3_FL cycle on L={L}")
                fwd_parts.append(w_str)
                x += d_tot
                steps_fwd += st
            elif jf is not None and steps_fwd == 0:
                dest, d_tot, st, w_str, is_cyc = jf
                if is_cyc:
                    raise AssertionError(f"S3_FL cycle on L={L}")
                fwd_parts.append(w_str)
                x += d_tot
                steps_fwd += st
            else:
                fwd_parts.append(c)
                x += u - a
                steps_fwd += 1
                if x in A:
                    break
        fwd_word = "".join(fwd_parts)
        if x != rep or fwd_word != ref_word:
            raise AssertionError(
                f"S3_FL forward spelling mismatch on L={L}, src={ref_src}: ({x},{fwd_word}) vs ({rep},{ref_word})"
            )

    # Verify Theorem 5: visited_l_runs == exact set of L-runs intersecting any A-hitting cycle
    reachable = set()
    for a0 in A_sorted:
        cur = a0
        while cur not in reachable:
            reachable.add(cur)
            cur = LF[cur]
    expected_l_runs = {l_run_of[row] for row in reachable}
    if visited_l_runs != expected_l_runs:
        raise AssertionError(
            f"Theorem 5 L-run coverage mismatch on L={L}, A={A_sorted}: "
            f"visited={sorted(visited_l_runs)} vs expected={sorted(expected_l_runs)}"
        )
    if len(reachable) == n:
        stats["full_coverage_cases"] = stats.get("full_coverage_cases", 0) + 1

    stats["cases"] += 1
    stats["runs_checked"] += len(runs_a)


def fib_word(k: int) -> str:
    """Return the k-th Fibonacci (Sturmian) word."""
    a, b = "b", "a"
    for _ in range(k):
        a, b = b, b + a
    return a


def bwt_of(text: str) -> tuple[str, int]:
    """Return (L, orig_ptr) for the BWT of text."""
    n = len(text)
    rots = sorted((text[i:] + text[:i], i) for i in range(n))
    L = "".join(r[-1] for r, _ in rots)
    orig = next(idx for idx, (_r, pos) in enumerate(rots) if pos == 0)
    return L, orig


def main() -> None:
    """Run exhaustive Stage 1 verification and write data/stage1_oracle.json."""
    t0 = time.perf_counter()
    stats = {
        "strings": 0,
        "cases": 0,
        "runs_checked": 0,
        "fl_unary_edges": 0,
        "lf_unary_edges": 0,
        "fl_cycles": 0,
        "lf_cycles": 0,
        "j2_multi_group_jumps": 0,
        "synthetic_cases": 0,
    }

    # 1. Exhaustive {a,b}^{1..12} (8,190) and {a,b,c}^{1..8} (9,840)
    for alphabet, max_n in (("ab", 12), ("abc", 8)):
        for n in range(1, max_n + 1):
            for tup in itertools.product(alphabet, repeat=n):
                L = "".join(tup)
                stats["strings"] += 1
                _alpha, C, _F, LF, _FL, _lr, _lro, _fb, _fbo = build_lf_fl_runs(L)
                # Test every occurring context w with 1 <= |w| <= 3
                tested_intervals = set()
                for wlen in (1, 2, 3):
                    for wt in itertools.product(alphabet, repeat=wlen):
                        w = "".join(wt)
                        lo, hi = context_interval(L, C, LF, w)
                        if hi > lo and (lo, hi) not in tested_intervals:
                            tested_intervals.add((lo, hi))
                            check_instance(L, lo, hi, None, stats)

    # 2. Explicit orig_ptr, periodic, multi-cycle, and Sturmian/Fibonacci edge cases
    syn_texts = [
        "aaaaaaa",
        "abababab",
        "abcabcabc",
        "aababb",
        "aabbab",
        "aabbcc",
        "aaccbb",
        "mississippi",
        "banana",
        fib_word(5),
        fib_word(7),
        fib_word(9),
        "a" * 31 + "b",
    ]
    for txt in syn_texts:
        L, orig = bwt_of(txt)
        _alpha, C, _F, LF, _FL, _lr, _lro, _fb, _fbo = build_lf_fl_runs(L)
        for c in sorted(set(L)):
            lo, hi = context_interval(L, C, LF, c)
            if hi > lo:
                check_instance(L, lo, hi, orig, stats)
                stats["synthetic_cases"] += 1
        # Also test all orig_ptr placements on small texts
        if len(L) <= 12:
            lo, hi = context_interval(L, C, LF, sorted(set(L))[0])
            for op in range(len(L)):
                check_instance(L, lo, hi, op, stats)
                stats["synthetic_cases"] += 1

    # Multi-cycle extended BWTs with explicit orig_ptr
    for L in ("abaa", "baaa", "abbaab", "aabbcc", "abcabc"):
        _alpha, C, _F, LF, _FL, _lr, _lro, _fb, _fbo = build_lf_fl_runs(L)
        lo, hi = context_interval(L, C, LF, "a")
        for op in range(len(L)):
            check_instance(L, lo, hi, op, stats)
            stats["synthetic_cases"] += 1

    elapsed = time.perf_counter() - t0
    stats["elapsed_s"] = round(elapsed, 3)
    stats["failures"] = 0

    out_dir = Path(__file__).resolve().parent / "data"
    out_dir.mkdir(parents=True, exist_ok=True)
    out_path = out_dir / "stage1_oracle.json"
    out_path.write_text(json.dumps(stats, indent=2) + "\n")
    print(json.dumps(stats, indent=2))


if __name__ == "__main__":
    main()
