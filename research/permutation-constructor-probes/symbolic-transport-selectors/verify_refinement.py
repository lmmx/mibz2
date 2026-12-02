#!/usr/bin/env python3
"""Stage 0 exhaustive verification & synthetic witness generator for Theorem 1:
   m(c * u) = r_c(I(u)) + h_c(u)
and Corollaries 1-5 (PROOFS.md).

Pure Python standard library only. Deterministic seeds.
"""

from __future__ import annotations

import itertools
import json
import random
from pathlib import Path
from typing import Dict, List, Tuple


def compute_lf_fl(L: List[int]) -> Tuple[List[int], List[int], List[int], Dict[int, int]]:
    """Compute LF, FL (p), F, and cumulative starts C for an arbitrary finite array L."""
    n = len(L)
    alphabet = sorted(set(L))
    counts = {c: 0 for c in alphabet}
    for b in L:
        counts[b] += 1
    C: Dict[int, int] = {}
    acc = 0
    for c in alphabet:
        C[c] = acc
        acc += counts[c]
    LF = [0] * n
    seen = {c: 0 for c in alphabet}
    for y, b in enumerate(L):
        LF[y] = C[b] + seen[b]
        seen[b] += 1
    FL = [0] * n
    for y, x in enumerate(LF):
        FL[x] = y
    F = [0] * n
    for x in range(n):
        F[x] = L[FL[x]]
    return LF, FL, F, C


def extract_l_runs(L: List[int], LF: List[int]) -> List[Tuple[int, int, int, int]]:
    """Return maximal L-runs as (u_lo, length, v_lo, byte)."""
    n = len(L)
    runs: List[Tuple[int, int, int, int]] = []
    i = 0
    while i < n:
        b = L[i]
        j = i + 1
        while j < n and L[j] == b:
            j += 1
        runs.append((i, j - i, LF[i], b))
        i = j
    return runs


def exact_word_segments_oracle(
    L: List[int], FL: List[int], F: List[int], k: int
) -> Dict[Tuple[int, ...], Tuple[int, int, List[Tuple[int, int, int]]]]:
    """Ground-truth oracle: compute exact I(w) = [lo, hi) and maximal affine segments S(w)
    for every occurring k-word w by direct row inspection."""
    n = len(L)
    if k == 0:
        return {(): (0, n, [(0, 0, n)])}

    words: List[Tuple[int, ...]] = []
    dests: List[int] = []
    for x in range(n):
        cur = x
        w = []
        for _ in range(k):
            w.append(F[cur])
            cur = FL[cur]
        words.append(tuple(w))
        dests.append(cur)

    # Group contiguous occurrences (Theorem 1(2) guarantees contiguity; verify it!)
    seen_words: Dict[Tuple[int, ...], Tuple[int, int, List[Tuple[int, int, int]]]] = {}
    i = 0
    while i < n:
        w = words[i]
        assert w not in seen_words, f"Non-contiguous I(w) for {w}"
        j = i + 1
        while j < n and words[j] == w:
            j += 1
        # Partition [i, j) into maximal affine segments where dests[x+1] == dests[x] + 1
        segs: List[Tuple[int, int, int]] = []
        s = i
        while s < j:
            e = s + 1
            while e < j and dests[e] == dests[e - 1] + 1:
                e += 1
            segs.append((s, dests[s], e - s))
            s = e
        seen_words[w] = (i, j, segs)
        i = j
    return seen_words


def prescore_children_nonmaterialising(
    i_lo: int,
    i_hi: int,
    parent_segs: List[Tuple[int, int, int]],
    runs: List[Tuple[int, int, int, int]],
) -> Tuple[Dict[int, Tuple[int, int, int, int]], int, int]:
    """Corollary 3: Non-materialising O(m(u) + r(I(u))) two-pointer sweep.

    Returns:
      per_c: {c: (occ, r_c, h_c, src_lo)} for all c occurring in L[i_lo..i_hi)
      r_u:   total maximal L-runs overlapping [i_lo, i_hi)
      c_coinc: interior parent breakpoints coinciding with an L-run boundary inside I(u)
    Zero child segments are allocated or constructed.
    """
    # Locate first overlapping run via binary search
    lo_r, hi_r = 0, len(runs)
    while lo_r < hi_r:
        mid = (lo_r + hi_r) // 2
        if runs[mid][0] + runs[mid][1] <= i_lo:
            lo_r = mid + 1
        else:
            hi_r = mid
    ri = lo_r

    # Parent interior breakpoints B(u) = [s_j + len_j for j in 0..m(u)-2]
    # Note: parent_segs partitions [i_lo, i_hi) contiguously.
    num_segs = len(parent_segs)
    si = 0  # index of current interior breakpoint parent_segs[si][0] + parent_segs[si][2]
    cur_bp = parent_segs[0][0] + parent_segs[0][2] if num_segs > 1 else i_hi

    occ: Dict[int, int] = {}
    rc: Dict[int, int] = {}
    hc: Dict[int, int] = {}
    src_lo: Dict[int, int] = {}
    r_u = 0
    c_coinc = 0

    while ri < len(runs):
        u_lo, r_len, v_lo, byte = runs[ri]
        if u_lo >= i_hi:
            break
        clip_lo = u_lo if u_lo > i_lo else i_lo
        r_end_full = u_lo + r_len
        clip_hi = r_end_full if r_end_full < i_hi else i_hi
        if clip_lo < clip_hi:
            r_u += 1
            if byte not in occ:
                occ[byte] = 0
                rc[byte] = 0
                hc[byte] = 0
                src_lo[byte] = v_lo + (clip_lo - u_lo)
            occ[byte] += clip_hi - clip_lo
            rc[byte] += 1

            # Count parent interior breakpoints strictly inside (clip_lo, clip_hi)
            while si < num_segs - 1 and cur_bp < clip_hi:
                assert cur_bp > clip_lo, "breakpoint out of order"
                hc[byte] += 1
                si += 1
                cur_bp = parent_segs[si][0] + parent_segs[si][2] if si < num_segs - 1 else i_hi
            # Coincident breakpoint exactly on clip_hi (and strictly inside I(u))
            if si < num_segs - 1 and cur_bp == clip_hi:
                c_coinc += 1
                si += 1
                cur_bp = parent_segs[si][0] + parent_segs[si][2] if si < num_segs - 1 else i_hi
        ri += 1

    per_c = {c: (occ[c], rc[c], hc[c], src_lo[c]) for c in occ}
    return per_c, r_u, c_coinc


def verify_array(L: List[int], max_k: int) -> Tuple[int, int]:
    """Verify Theorem 1 and Corollaries 1-3 on array L for all depths 0..max_k-1.
    Returns (num_parent_words_checked, num_child_checks)."""
    LF, FL, F, _ = compute_lf_fl(L)
    runs = extract_l_runs(L, LF)
    alphabet = sorted(set(L))

    levels = [exact_word_segments_oracle(L, FL, F, k) for k in range(max_k + 1)]
    parent_checks = 0
    child_checks = 0

    for k in range(max_k):
        parents = levels[k]
        children = levels[k + 1]
        for u, (i_lo, i_hi, p_segs) in parents.items():
            parent_checks += 1
            m_u = len(p_segs)
            per_c, r_u, c_coinc = prescore_children_nonmaterialising(i_lo, i_hi, p_segs, runs)

            # Verify Corollary 2: sum_c h_c(u) = m(u) - 1 - c_coinc(u)
            sum_hc = sum(v[2] for v in per_c.values())
            sum_rc = sum(v[1] for v in per_c.values())
            assert sum_rc == r_u, f"sum r_c {sum_rc} != r_u {r_u}"
            assert sum_hc == m_u - 1 - c_coinc, (
                f"sum h_c {sum_hc} != m(u)-1-c_coinc {m_u - 1 - c_coinc} for L={L}, u={u}"
            )

            sum_m_cu = 0
            for c in alphabet:
                child_checks += 1
                cu = (c,) + u
                if cu in children:
                    c_lo, c_hi, c_segs = children[cu]
                    actual_occ = c_hi - c_lo
                    actual_m = len(c_segs)
                    assert c in per_c, f"Missing occurring child {cu} in prescore"
                    p_occ, p_rc, p_hc, p_src_lo = per_c[c]
                    assert p_occ == actual_occ, f"occ mismatch: {p_occ} vs {actual_occ}"
                    assert p_src_lo == c_lo, f"src_lo mismatch: {p_src_lo} vs {c_lo}"
                    # Theorem 1: m(cu) == r_c(I(u)) + h_c(u)
                    assert actual_m == p_rc + p_hc, (
                        f"Theorem 1 FAILED: m({cu})={actual_m} != r_c={p_rc} + h_c={p_hc} on L={L}"
                    )
                    # Corollary 1: h_c == 0 <=> m(cu) == r_c
                    assert (p_hc == 0) == (actual_m == p_rc)
                    sum_m_cu += actual_m
                else:
                    assert c not in per_c, f"Phantom child {cu} in prescore"

            # Global conservation identity (#2264 Thm 3)
            assert sum_m_cu == m_u + r_u - 1 - c_coinc

    return parent_checks, child_checks


def bwt_of_string(text: List[int]) -> Tuple[List[int], int]:
    """Compute true single-cycle BWT (L, orig_ptr) of a primitive text (cyclic rotations)."""
    n = len(text)
    rotations = [tuple(text[i:] + text[:i]) for i in range(n)]
    order = sorted(range(n), key=lambda i: rotations[i])
    # Check primitivity (all rotations distinct => single cycle)
    assert len(set(rotations)) == n, "Text is not primitive (rotations not distinct)"
    L = [text[(i - 1) % n] for i in order]
    orig_ptr = order.index(0)
    # Verify single cycle
    LF, FL, F, _ = compute_lf_fl(L)
    cur = orig_ptr
    out = []
    for _ in range(n):
        out.append(F[cur])
        cur = FL[cur]
    assert cur == orig_ptr and out == text, "BWT round-trip failed"
    return L, orig_ptr


def build_synthetic_families() -> Dict[str, dict]:
    """Construct and verify controlled synthetic valid single-cycle BWT families E1a, E1b, E2, E3."""
    families: Dict[str, dict] = {}

    # ------------------------------------------------------------------
    # Family E1a vs E1b: Match (|I(cu)| = 64, m(cu) = 8) on valid single-cycle BWTs!
    # Target child word cu = (c, u) where u = (10,), c = 20.
    #
    # E1a (Pure run fragmentation: r_c = 8, h_c = 0, m(cu) = 8):
    #   Make u = (10,) have a SINGLE parent transport segment (m(u) = 1 -> h_c = 0 automatically!)
    #   by ensuring EVERY occurrence of byte 10 is followed by distinct suffixes or ordered identically?
    #   Wait: m(u) = 1 for k=1 iff all occurrences of 10 in L form ONE single contiguous L-run?
    #   NO! S(10) for k=1 has segments = maximal L-runs of byte 10!
    #   Wait: p^1(I(10)) = positions where L[y] == 10!
    #   So m((10,)) == 1 iff all positions y with L[y] == 10 are contiguous in [0, n) — i.e.,
    #   all occurrences of byte 10 in T are immediately preceded? No, L[y] is the byte BEFORE F[y]!
    #   So L[y] == 10 means the rotation starting at y is preceded by 10, i.e., `10 <suffix_y>`!
    #   For all such y to be contiguous in sorted rotation order, all suffixes following `10` must
    #   form a single contiguous block in sorted order (e.g. every `10` is followed by `11`, and `11`
    #   NEVER appears except right after `10`!).
    #   Then inside I(10), the preceding bytes L[I(10)] are the bytes BEFORE `10 11`!
    #   By placing 8 groups of 8 copies of `20 10 11` separated in lexicographic order of what follows `11`
    #   by 8 groups of `21 10 11`, inside I(10) byte 20 appears in 8 disjoint L-runs of length 8:
    #   r_20(I(10)) = 8, m((10,)) = 1 => h_20((10,)) = 0 => m((20, 10)) = 8 + 0 = 8!
    # ------------------------------------------------------------------
    M = 8
    Q = 8
    # Unique trailing markers after `10 11` to control exact sort order inside I(10):
    # Use 2-byte markers (100 + g, 50 + j) for g in 0..2*M, j in 0..Q-1.
    # Even g => preceded by c=20; odd g => preceded by 21.
    # Add a unique sentinel 0 at start so text is primitive.
    t_e1a: List[int] = [0]
    for g in range(2 * M):
        prev_b = 20 if (g % 2 == 0) else 21
        for j in range(Q):
            # separator 30 prevents accidental collisions with 10/11
            t_e1a.extend([30, prev_b, 10, 11, 100 + g, 50 + j])
    L_e1a, ptr_e1a = bwt_of_string(t_e1a)
    LF_a, FL_a, F_a, _ = compute_lf_fl(L_e1a)
    runs_a = extract_l_runs(L_e1a, LF_a)
    lvl1_a = exact_word_segments_oracle(L_e1a, FL_a, F_a, 1)
    lvl2_a = exact_word_segments_oracle(L_e1a, FL_a, F_a, 2)
    u = (10,)
    c = 20
    cu = (20, 10)
    i_lo, i_hi, p_segs = lvl1_a[u]
    per_c_a, r_u_a, coinc_a = prescore_children_nonmaterialising(i_lo, i_hi, p_segs, runs_a)
    occ_a, rc_a, hc_a, _ = per_c_a[c]
    m_cu_a = len(lvl2_a[cu][2])
    assert occ_a == M * Q and rc_a == M and hc_a == 0 and m_cu_a == M, (occ_a, rc_a, hc_a, m_cu_a)

    # ------------------------------------------------------------------
    # E1b (Pure boundary-shredded: r_c = 1, h_c = 7, m(cu) = 8, SAME |I(cu)| = 64, m(cu) = 8):
    #   Inside I(10), EVERY occurrence of `10` is preceded by `20` (so L[I(10)] is ONE single
    #   contiguous 20-run of length 64 => r_20(I(10)) = 1!).
    #   Meanwhile, the suffixes following `10` fall into M=8 disjoint blocks in the sorted rotation
    #   table, separated by filler rotations starting with `11, 100+g, 99` (NOT preceded by 10!).
    #   Because filler rotations sit BETWEEN the M=8 groups of `11, 100+g, 50+j`, the positions y
    #   with L[y] == 10 are split into M=8 disjoint segments => m((10,)) = 8, with all M-1 = 7
    #   interior breakpoints falling STRICTLY inside the single 20-run covering I(10)!
    #   Hence r_20(I(10)) = 1, h_20((10,)) = 7, m((20, 10)) = 1 + 7 = 8!
    # ------------------------------------------------------------------
    t_e1b: List[int] = [0]
    for g in range(M):
        for j in range(Q):
            t_e1b.extend([30, 20, 10, 11, 100 + g, 50 + j])
        # Insert a filler starting with `11, 100+g, 99` preceded by 31 (NOT 10)
        # to split the destination block of `10` after group g!
        if g < M - 1:
            t_e1b.extend([31, 11, 100 + g, 99])
    L_e1b, ptr_e1b = bwt_of_string(t_e1b)
    LF_b, FL_b, F_b, _ = compute_lf_fl(L_e1b)
    runs_b = extract_l_runs(L_e1b, LF_b)
    lvl1_b = exact_word_segments_oracle(L_e1b, FL_b, F_b, 1)
    lvl2_b = exact_word_segments_oracle(L_e1b, FL_b, F_b, 2)
    i_lo, i_hi, p_segs = lvl1_b[u]
    per_c_b, r_u_b, coinc_b = prescore_children_nonmaterialising(i_lo, i_hi, p_segs, runs_b)
    occ_b, rc_b, hc_b, _ = per_c_b[c]
    m_cu_b = len(lvl2_b[cu][2])
    assert occ_b == M * Q and rc_b == 1 and hc_b == M - 1 and m_cu_b == M, (
        occ_b,
        rc_b,
        hc_b,
        m_cu_b,
    )

    families["E1a_run_fragmented"] = {
        "description": "Valid single-cycle BWT: |I(20,10)|=64, m=8 with r_c=8, h_c=0",
        "n": len(L_e1a),
        "r": len(runs_a),
        "orig_ptr": ptr_e1a,
        "u": list(u),
        "c": c,
        "occ_u": lvl1_a[u][1] - lvl1_a[u][0],
        "m_u": len(lvl1_a[u][2]),
        "occ_cu": occ_a,
        "r_c": rc_a,
        "h_c": hc_a,
        "m_cu": m_cu_a,
        "L": L_e1a,
    }
    families["E1b_boundary_shredded"] = {
        "description": "Valid single-cycle BWT: |I(20,10)|=64, m=8 with r_c=1, h_c=7",
        "n": len(L_e1b),
        "r": len(runs_b),
        "orig_ptr": ptr_e1b,
        "u": list(u),
        "c": c,
        "occ_u": lvl1_b[u][1] - lvl1_b[u][0],
        "m_u": len(lvl1_b[u][2]),
        "occ_cu": occ_b,
        "r_c": rc_b,
        "h_c": hc_b,
        "m_cu": m_cu_b,
        "L": L_e1b,
    }

    # ------------------------------------------------------------------
    # Family E2 (Corollary 5 — Non-monotone kappa increase):
    #   Parent u=(10,) has low kappa(u) <= 2.0 (48 scattered single-row segments for other bytes),
    #   yet child cu=(20, 10) has r_c=1, h_c=0, m(cu)=1, |I(cu)|=32 => kappa(cu) = 32.0!
    # ------------------------------------------------------------------
    t_e2: List[int] = [0]
    # 32 clean copies of `20 10 11 50+j` -> one unbroken block in I(10) and in L^{-1}(10)
    for j in range(32):
        t_e2.extend([30, 20, 10, 11, 50 + j])
    # 48 fragmented copies of `(40 + (g%5)) 10 12 100+g`, each separated by a filler `31 12 100+g 99`
    # so each of the 48 copies forms its OWN isolated segment of S((10,))!
    for g in range(48):
        prev_b = 40 + (g % 5)
        t_e2.extend([30, prev_b, 10, 12, 100 + g, 1])
        t_e2.extend([31, 12, 100 + g, 99])
    L_e2, ptr_e2 = bwt_of_string(t_e2)
    LF_2, FL_2, F_2, _ = compute_lf_fl(L_e2)
    runs_2 = extract_l_runs(L_e2, LF_2)
    lvl1_2 = exact_word_segments_oracle(L_e2, FL_2, F_2, 1)
    lvl2_2 = exact_word_segments_oracle(L_e2, FL_2, F_2, 2)
    i_lo, i_hi, p_segs = lvl1_2[u]
    occ_u2 = i_hi - i_lo
    m_u2 = len(p_segs)
    kappa_u2 = occ_u2 / m_u2
    per_c_2, _, _ = prescore_children_nonmaterialising(i_lo, i_hi, p_segs, runs_2)
    occ_c2, rc_c2, hc_c2, _ = per_c_2[c]
    m_cu2 = len(lvl2_2[cu][2])
    kappa_cu2 = occ_c2 / m_cu2
    assert kappa_u2 < 2.0 and rc_c2 == 1 and hc_c2 == 0 and m_cu2 == 1 and kappa_cu2 == 32.0, (
        kappa_u2,
        rc_c2,
        hc_c2,
        m_cu2,
        kappa_cu2,
    )
    families["E2_nonmonotone_kappa"] = {
        "description": "Valid single-cycle BWT: parent kappa(u)<2.0 yet child kappa(cu)=32.0 (h_c=0)",
        "n": len(L_e2),
        "r": len(runs_2),
        "orig_ptr": ptr_e2,
        "u": list(u),
        "c": c,
        "occ_u": occ_u2,
        "m_u": m_u2,
        "kappa_u": round(kappa_u2, 4),
        "occ_cu": occ_c2,
        "r_c": rc_c2,
        "h_c": hc_c2,
        "m_cu": m_cu2,
        "kappa_cu": kappa_cu2,
        "L": L_e2,
    }

    # ------------------------------------------------------------------
    # Family E3 (Single-defect rotation from labelled-band-composition):
    #   L = [1, 0, 0, ..., 0] of length n=32 (single cycle BWT of 0^{31} 1 rotated).
    #   Verify exact m(0^k) and h_0(0^{k-1}) for all k=1..32.
    # ------------------------------------------------------------------
    n_e3 = 32
    L_e3 = [1] + [0] * (n_e3 - 1)
    LF_3, FL_3, F_3, _ = compute_lf_fl(L_e3)
    runs_3 = extract_l_runs(L_e3, LF_3)
    e3_trace = []
    for k in range(1, n_e3):
        lvl_p = exact_word_segments_oracle(L_e3, FL_3, F_3, k)
        lvl_c = exact_word_segments_oracle(L_e3, FL_3, F_3, k + 1)
        u_z = (0,) * k
        cu_z = (0,) * (k + 1)
        if u_z in lvl_p and cu_z in lvl_c:
            i_lo, i_hi, p_segs = lvl_p[u_z]
            per_c_3, _, _ = prescore_children_nonmaterialising(i_lo, i_hi, p_segs, runs_3)
            occ_z, rc_z, hc_z, _ = per_c_3[0]
            m_z = len(lvl_c[cu_z][2])
            assert m_z == rc_z + hc_z
            e3_trace.append({"k_child": k + 1, "occ": occ_z, "r_c": rc_z, "h_c": hc_z, "m": m_z})
    families["E3_single_defect_rotation"] = {
        "description": "Single-defect rotation L=[1,0,...,0] (n=32, r=2): exact m(0^k)=r_0+h_0",
        "n": n_e3,
        "r": len(runs_3),
        "orig_ptr": 0,
        "trace_sample": e3_trace[:6],
        "L": L_e3,
    }

    return families


def run_negative_assumption_tests() -> int:
    """Verify that breaking Theorem 1's assumptions produces explicit counterexamples."""
    passed = 0

    # Negative test 1: Unmerged adjacent same-byte runs break m(cu) = r_c + h_c
    L = [0, 0, 1, 0]
    LF, FL, F, _ = compute_lf_fl(L)
    # Artificially split the maximal 0-run [0, 2) into [0, 1) and [1, 2)
    bad_runs = [(0, 1, LF[0], 0), (1, 1, LF[1], 0), (2, 1, LF[2], 1), (3, 1, LF[3], 0)]
    lvl0 = exact_word_segments_oracle(L, FL, F, 0)
    lvl1 = exact_word_segments_oracle(L, FL, F, 1)
    per_c_bad, _, _ = prescore_children_nonmaterialising(0, 4, lvl0[()][2], bad_runs)
    actual_m0 = len(lvl1[(0,)][2])
    pred_m0 = per_c_bad[0][1] + per_c_bad[0][2]
    assert pred_m0 != actual_m0, "Expected non-maximal runs to violate Theorem 1"
    passed += 1

    # Negative test 2: Counting coincident breakpoints in h_c breaks Theorem 1
    L2 = [0, 1, 0, 1, 0]
    LF2, FL2, F2, _ = compute_lf_fl(L2)
    runs2 = extract_l_runs(L2, LF2)
    lvl1_2 = exact_word_segments_oracle(L2, FL2, F2, 1)
    lvl2_2 = exact_word_segments_oracle(L2, FL2, F2, 2)
    found_coinc_violation = False
    for u, (i_lo, i_hi, p_segs) in lvl1_2.items():
        per_c, _, coinc = prescore_children_nonmaterialising(i_lo, i_hi, p_segs, runs2)
        if coinc > 0:
            # Adding coinc to total predicted segments would overcount sum m(cu)
            actual_sum = sum(len(lvl2_2[(c,) + u][2]) for c in per_c)
            pred_sum = sum(v[1] + v[2] for v in per_c.values())
            assert actual_sum == pred_sum and actual_sum != pred_sum + coinc
            found_coinc_violation = True
            break
    assert found_coinc_violation, "Expected coincident boundary witness"
    passed += 1

    return passed


def main() -> None:
    print("=== Stage 0: Exhaustive Verification of Theorem 1: m(cu) = r_c(I(u)) + h_c(u) ===")

    # 1. All 510 binary L (n = 1..8), depths k = 0..n-1
    bin_arrays = 0
    bin_parents = 0
    bin_children = 0
    for n in range(1, 9):
        for tup in itertools.product((0, 1), repeat=n):
            p_chk, c_chk = verify_array(list(tup), max_k=n)
            bin_arrays += 1
            bin_parents += p_chk
            bin_children += c_chk
    print(f"[PASS] Exhaustive binary (n=1..8): {bin_arrays} arrays, {bin_parents} parents, {bin_children} child checks, 0 failures")

    # 2. All 363 ternary L (n = 1..5), wrap-around depths k = 0..n+2
    ter_arrays = 0
    ter_parents = 0
    ter_children = 0
    for n in range(1, 6):
        for tup in itertools.product((0, 1, 2), repeat=n):
            p_chk, c_chk = verify_array(list(tup), max_k=n + 2)
            ter_arrays += 1
            ter_parents += p_chk
            ter_children += c_chk
    print(f"[PASS] Exhaustive ternary wrap-around (n=1..5, k<=n+2): {ter_arrays} arrays, {ter_parents} parents, {ter_children} child checks, 0 failures")

    # 3. 300 seeded random multicycle / periodic / fixed-point arrays
    rng = random.Random(20261202)
    rand_parents = 0
    rand_children = 0
    for idx in range(300):
        n = rng.randint(8, 128)
        alpha = rng.choice([2, 3, 4, 8, 16])
        if idx % 5 == 0:
            # Periodic / structured L
            period = rng.randint(2, min(12, n))
            base = [rng.randrange(alpha) for _ in range(period)]
            L = (base * ((n // period) + 1))[:n]
        elif idx % 5 == 1:
            # Run-heavy L
            L = []
            while len(L) < n:
                b = rng.randrange(alpha)
                rl = rng.randint(1, 8)
                L.extend([b] * min(rl, n - len(L)))
        else:
            L = [rng.randrange(alpha) for _ in range(n)]
        p_chk, c_chk = verify_array(L, max_k=6)
        rand_parents += p_chk
        rand_children += c_chk
    print(f"[PASS] Seeded multicycle/periodic/run-heavy stress: 300 arrays (n=8..128), {rand_parents} parents, {rand_children} child checks, 0 failures")

    # 4. Negative assumption tests
    neg_passed = run_negative_assumption_tests()
    print(f"[PASS] Negative assumption tests: {neg_passed}/2 expected violations confirmed")

    # 5. Controlled synthetic separation families E1a, E1b, E2, E3
    families = build_synthetic_families()
    for name, info in families.items():
        # Also run full Theorem 1 verification on each family up to k=5
        verify_array(info["L"], max_k=5)
        summary = {k: v for k, v in info.items() if k != "L"}
        print(f"[PASS] Synthetic family {name}: {summary}")

    out_dir = Path(__file__).resolve().parent / "data"
    out_dir.mkdir(parents=True, exist_ok=True)
    out_path = out_dir / "synthetic_families.json"
    out_path.write_text(json.dumps(families, indent=2) + "\n")
    print(f"Wrote synthetic separation fixtures to {out_path}")


if __name__ == "__main__":
    main()
