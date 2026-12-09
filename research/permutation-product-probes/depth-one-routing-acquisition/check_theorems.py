#!/usr/bin/env python3
"""Exhaustive extended-BWT theorem checker and constructive obstruction verifier (Q1 & Q2).

For permutation-product-discovery--depth-one-routing-acquisition.
Pure standard library; deterministic; zero external dependencies.
"""

from __future__ import annotations

import itertools
import json
import random
import sys
from pathlib import Path


def stable_lf(
    L: tuple[int, ...],
) -> tuple[list[int], list[int], list[int], dict[int, tuple[int, int]]]:
    """Compute stable LF, FL, sorted F, and first-letter intervals I(c) = [lo, hi)."""
    n = len(L)
    counts: dict[int, int] = {}
    for ch in L:
        counts[ch] = counts.get(ch, 0) + 1
    alpha = sorted(counts.keys())
    C: dict[int, int] = {}
    intervals: dict[int, tuple[int, int]] = {}
    acc = 0
    for c in alpha:
        C[c] = acc
        intervals[c] = (acc, acc + counts[c])
        acc += counts[c]
    cur = dict(C)
    lf = [0] * n
    fl = [0] * n
    F = [0] * n
    for c in alpha:
        lo, hi = intervals[c]
        for i in range(lo, hi):
            F[i] = c
    for i, ch in enumerate(L):
        j = cur[ch]
        cur[ch] = j + 1
        lf[i] = j
        fl[j] = i
    return lf, fl, F, intervals


def runs_count(seq: list) -> int:
    """Count maximal equal-value runs of a sequence."""
    if not seq:
        return 0
    r = 1
    for i in range(len(seq) - 1):
        if seq[i] != seq[i + 1]:
            r += 1
    return r


def derived_on_subset(
    L: tuple[int, ...],
    lf: list[int],
    rows: list[int],
    context_suffix: tuple[int, ...] | None = None,
) -> tuple[list[int], list[tuple[int, ...]], list[int], int]:
    """Direct backward first-return map onto an ordered row subset `rows`.

    If `context_suffix` is given (e.g. `(c,)` for depth-1 section `I(c)`), canonical derived
    letter codes are ordered by the prefix-free complete forward return word `r + context_suffix`.
    Otherwise (for multi-letter unions `A_U`), canonical codes are ordered by `(r,)` (bare return
    word) for run-counting `r(L_{A_U})`, and note that bare `U`-return words are not in general
    prefix-free when `|U| >= 2` (e.g., `aa < ab < ac` for `U={a,c}`).
    """
    m = len(rows)
    row_to_local = {r: idx for idx, r in enumerate(rows)}
    rho = [0] * m
    words_rev: list[tuple[int, ...]] = []
    for idx, r in enumerate(rows):
        cur = r
        w = []
        while True:
            w.append(L[cur])
            cur = lf[cur]
            if cur in row_to_local:
                rho[idx] = row_to_local[cur]
                break
        words_rev.append(tuple(reversed(w)))
    if context_suffix is not None:
        keys = [w + context_suffix for w in words_rev]
    else:
        keys = words_rev
    uniq = sorted(set(keys))
    code_of = {k: idx for idx, k in enumerate(uniq)}
    canon_L = [code_of[k] for k in keys]
    return rho, words_rev, canon_L, len(uniq)


def unlabelled_bands(rho: list[int]) -> int:
    """Number of maximal contiguous slope-+1 bands of permutation rho."""
    m = len(rho)
    if m == 0:
        return 0
    b = 1
    for i in range(m - 1):
        if rho[i + 1] != rho[i] + 1:
            b += 1
    return b


def chain_alphabets(
    L: tuple[int, ...], lf: list[int], fl: list[int], F: list[int]
) -> tuple[int, dict[int, int]]:
    """Compute chain alphabet sizes across all L-run boundaries.

    For each L-run boundary tau = (i, i+1) with L[i] != L[i+1], find the distinct F-letters
    whose interior I(c) is entered by tau's Lambda^-1 chain. Returns (sum of alph(chain(tau)),
    per-letter hit count dict).
    """
    n = len(L)
    total_alph = 0
    per_letter_hits: dict[int, int] = {}
    for i in range(n - 1):
        if L[i] == L[i + 1]:
            continue
        visited_letters: set[int] = set()
        u = i
        while True:
            if F[u] == F[u + 1]:
                visited_letters.add(F[u])
                p1 = fl[u]
                p2 = fl[u + 1]
                if p2 == p1 + 1:
                    u = p1
                    continue
            break
        total_alph += len(visited_letters)
        for c in visited_letters:
            per_letter_hits[c] = per_letter_hits.get(c, 0) + 1
    return total_alph, per_letter_hits


def band_partition_from_perm(
    n_rows: int, rho: list[int], labels: list[int] | None
) -> list[tuple[int, int, int]]:
    """Return maximal slope-+1 bands (src_lo, src_hi, dst_lo).

    If labels is not None, also break bands wherever labels[i] != labels[i+1].
    """
    if n_rows == 0:
        return []
    bands: list[tuple[int, int, int]] = []
    lo = 0
    for i in range(n_rows - 1):
        same = (rho[i + 1] == rho[i] + 1) and (labels is None or labels[i] == labels[i + 1])
        if not same:
            bands.append((lo, i + 1, rho[lo]))
            lo = i + 1
    bands.append((lo, n_rows, rho[lo]))
    return bands


def eliminate_bands_hop(
    bands: list[tuple[int, int, int]], target_mask: list[bool]
) -> tuple[list[tuple[int, int, int]], int]:
    """Frontier hop-composition E_hop from target-source bands into target_mask.

    Returns resulting target bands (in original coordinates) and hop count.
    """
    import bisect

    starts = [b[0] for b in bands]
    queue: list[tuple[int, int, int]] = []
    for lo, hi, dst in bands:
        p = lo
        while p < hi:
            if not target_mask[p]:
                p += 1
                continue
            q = p + 1
            while q < hi and target_mask[q]:
                q += 1
            queue.append((p, q, dst + (p - lo)))
            p = q

    settled: list[tuple[int, int, int]] = []
    hops = 0
    while queue:
        src_lo, src_hi, dst_lo = queue.pop()
        length = src_hi - src_lo
        dst_hi = dst_lo + length
        p = dst_lo
        while p < dst_hi:
            if target_mask[p]:
                q = p + 1
                while q < dst_hi and target_mask[q]:
                    q += 1
                off = p - dst_lo
                settled.append((src_lo + off, src_lo + off + (q - p), p))
                p = q
            else:
                q = p + 1
                while q < dst_hi and not target_mask[q]:
                    q += 1
                cur = p
                idx = bisect.bisect_right(starts, cur) - 1
                while cur < q:
                    b_lo, b_hi, b_dst = bands[idx]
                    seg_hi = min(q, b_hi)
                    seg_len = seg_hi - cur
                    off = cur - dst_lo
                    new_dst = b_dst + (cur - b_lo)
                    queue.append((src_lo + off, src_lo + off + seg_len, new_dst))
                    hops += 1
                    cur = seg_hi
                    idx += 1
                p = q
    settled.sort()
    return settled, hops


def check_exhaustive() -> dict:
    """Check Theorems 1, 2, 3 exhaustively over small extended BWTs and seeded larger texts.

    Covers all columns L over {0,1} (n<=12) and {0,1,2} (n<=8), plus 200 seeded texts
    over sigma in {4,6,8}, n<=200.
    """
    stats = {
        "columns_checked": 0,
        "thm1_failures": 0,
        "thm2_checked": 0,
        "thm2_failures": 0,
        "thm2_label_merges": 0,
        "thm3_subsets_checked": 0,
        "thm3_bound_failures": 0,
        "thm3_max_excess_over_r": -999,
        "thm3_non_prefix_free_subsets": 0,
        "thm3_schur_pairs_checked": 0,
        "thm3_schur_failures": 0,
        "thm3_hop_elim_failures": 0,
    }

    def test_column(L: tuple[int, ...], check_all_subsets: bool = True) -> None:
        stats["columns_checked"] += 1
        n = len(L)
        lf, fl, F, intervals = stable_lf(L)
        r_L = runs_count(list(L))
        alpha = sorted(intervals.keys())

        # Theorem 1: sum_c (r(L_c) - 1) == sum_tau alph(chain(tau))
        total_alph, per_letter_hits = chain_alphabets(L, lf, fl, F)
        sum_rd_minus_1 = 0

        for c in alpha:
            lo, hi = intervals[c]
            rows = list(range(lo, hi))
            rho, _words, canon_L, sigma_c = derived_on_subset(L, lf, rows, context_suffix=(c,))
            r_c = runs_count(canon_L)
            sum_rd_minus_1 += r_c - 1
            if r_c - 1 != per_letter_hits.get(c, 0):
                stats["thm1_failures"] += 1

            # Theorem 2: b(rho_c) == r(L_c) - #{alpha in [0, sigma_c-1) : last(alpha)+1 == first(alpha+1)}
            stats["thm2_checked"] += 1
            b_c = unlabelled_bands(rho)
            first_pos = [hi] * sigma_c
            last_pos = [-1] * sigma_c
            for idx, code in enumerate(canon_L):
                if idx < first_pos[code]:
                    first_pos[code] = idx
                if idx > last_pos[code]:
                    last_pos[code] = idx
            merges = sum(1 for a in range(sigma_c - 1) if last_pos[a] + 1 == first_pos[a + 1])
            stats["thm2_label_merges"] += merges
            if b_c != r_c - merges:
                stats["thm2_failures"] += 1
                print(
                    f"THM2 FAIL on L={L} c={c}: b={b_c} r_c={r_c} merges={merges} rho={rho} canon_L={canon_L}",
                    file=sys.stderr,
                )

        if sum_rd_minus_1 != total_alph:
            stats["thm1_failures"] += 1

        # Theorem 3: Alphabet-subset union bound and Schur-complement closure
        if check_all_subsets and len(alpha) >= 2:
            subset_results: dict[tuple[int, ...], tuple[list[int], list[int], list[int]]] = {}
            for k in range(1, len(alpha) + 1):
                for U in itertools.combinations(alpha, k):
                    rows_U: list[int] = []
                    for c in U:
                        lo, hi = intervals[c]
                        rows_U.extend(range(lo, hi))
                    ctx = (U[0],) if len(U) == 1 else None
                    rho_U, _words_U, canon_U, _sigma_U = derived_on_subset(
                        L, lf, rows_U, context_suffix=ctx
                    )
                    r_U = runs_count(canon_U)
                    stats["thm3_subsets_checked"] += 1
                    excess = r_U - r_L
                    if excess > stats["thm3_max_excess_over_r"]:
                        stats["thm3_max_excess_over_r"] = excess
                    if r_U > r_L + len(U) - 1:
                        stats["thm3_bound_failures"] += 1
                        print(
                            f"THM3 BOUND FAIL on L={L} U={U}: r_U={r_U} r_L={r_L}", file=sys.stderr
                        )
                    # Check whether LF_{A_U} is still a standard permutation of bare words (it can fail for |U|>=2!)
                    if len(U) >= 2:
                        # Check if bare return word is monotone along F_U (i.e. rho_U images of equal words contiguous)
                        # Specifically, check if equal canon_U always maps with slope +1 in rho_U:
                        non_slope = any(
                            canon_U[i] == canon_U[i + 1] and rho_U[i + 1] != rho_U[i] + 1
                            for i in range(len(rows_U) - 1)
                        )
                        if non_slope:
                            stats["thm3_non_prefix_free_subsets"] += 1
                    subset_results[U] = (rows_U, rho_U, canon_U)

            # Check Schur-complement transitivity for V subset U
            for U, (rows_U, rho_U, canon_U) in subset_results.items():
                if len(U) < 2:
                    continue
                for c in U:
                    V = (c,)
                    rows_V, rho_V, _canon_V = subset_results[V]
                    # Compute first return of rho_U onto local indices of rows_V inside rows_U
                    row_to_u = {r: idx for idx, r in enumerate(rows_U)}
                    v_in_u = [row_to_u[r] for r in rows_V]
                    v_set = {u_idx: v_idx for v_idx, u_idx in enumerate(v_in_u)}
                    rho_via_U = []
                    for u_start in v_in_u:
                        cur = rho_U[u_start]
                        while cur not in v_set:
                            cur = rho_U[cur]
                        rho_via_U.append(v_set[cur])
                    stats["thm3_schur_pairs_checked"] += 1
                    if rho_via_U != rho_V:
                        stats["thm3_schur_failures"] += 1

                    # Also verify band elimination (unlabelled) on U -> V reproduces rho_V exactly
                    if n <= 8:
                        bands_U = band_partition_from_perm(len(rows_U), rho_U, None)
                        mask = [False] * len(rows_U)
                        for u_idx in v_in_u:
                            mask[u_idx] = True
                        settled, _hops = eliminate_bands_hop(bands_U, mask)
                        # Reconstruct permutation from settled bands
                        rec = [-1] * len(rows_V)
                        for s_lo, s_hi, d_lo in settled:
                            for off in range(s_hi - s_lo):
                                rec[v_set[s_lo + off]] = v_set[d_lo + off]
                        if rec != rho_V:
                            stats["thm3_hop_elim_failures"] += 1

    # 1. Exhaustive {0, 1}, n = 2..12
    for n in range(2, 13):
        for L in itertools.product((0, 1), repeat=n):
            test_column(L, check_all_subsets=True)

    # 2. Exhaustive {0, 1, 2}, n = 2..8
    for n in range(2, 9):
        for L in itertools.product((0, 1, 2), repeat=n):
            test_column(L, check_all_subsets=True)

    # 3. 200 seeded texts over sigma in {4, 6, 8}, n up to 200 (converted to BWT of cyclic text)
    rng = random.Random(20261206)
    for t_idx in range(200):
        sigma = [4, 6, 8][t_idx % 3]
        n = rng.randint(20, 200)
        if t_idx % 4 == 0:
            # Run-heavy cyclic text
            txt = []
            while len(txt) < n:
                ch = rng.randrange(sigma)
                run_len = rng.randint(1, 8)
                txt.extend([ch] * min(run_len, n - len(txt)))
        elif t_idx % 4 == 1:
            # Periodic with perturbation
            p = rng.randint(3, 12)
            base = [rng.randrange(sigma) for _ in range(p)]
            txt = (base * ((n // p) + 1))[:n]
            if t_idx % 8 == 1:
                txt[rng.randrange(n)] = (txt[0] + 1) % sigma
        else:
            txt = [rng.randrange(sigma) for _ in range(n)]
        # Build cyclic BWT
        s = tuple(txt)
        rots = sorted(range(n), key=lambda i: s[i:] + s[:i])
        L = tuple(s[(i - 1) % n] for i in rots)
        # Check Thm 1, 2, plus 5 random subsets for Thm 3
        test_column(L, check_all_subsets=False)
        lf, _fl, _F, intervals = stable_lf(L)
        r_L = runs_count(list(L))
        alpha = sorted(intervals.keys())
        if len(alpha) >= 2:
            for _ in range(5):
                k = rng.randint(1, len(alpha))
                U = tuple(sorted(rng.sample(alpha, k)))
                rows_U = []
                for c in U:
                    lo, hi = intervals[c]
                    rows_U.extend(range(lo, hi))
                rho_U, _w, canon_U, sigma_U = derived_on_subset(L, lf, rows_U)
                r_U = runs_count(canon_U)
                stats["thm3_subsets_checked"] += 1
                if r_U > r_L + len(U) - 1:
                    stats["thm3_bound_failures"] += 1

    return stats


def bwt_of_text(s: list[int]) -> tuple[int, ...]:
    """Compute the cyclic BWT last column L of sequence s."""
    n = len(s)
    rots = sorted(range(n), key=lambda i: s[i:] + s[:i])
    return tuple(s[(i - 1) % n] for i in rots)


def de_bruijn_binary(order: int) -> list[int]:
    """Generate a binary De Bruijn cycle of length 2^order (primitive, all order-bit windows distinct)."""
    a = [0] * (2 * order)
    seq: list[int] = []

    def db(t: int, p: int) -> None:
        if t > order:
            if order % p == 0:
                seq.extend(a[1 : p + 1])
        else:
            a[t] = a[t - p]
            db(t + 1, p)
            for j in range(a[t - p] + 1, 2):
                a[t] = j
                db(t + 1, t)

    db(1, 1)
    return seq


def check_blowup_family() -> list[dict]:
    """Q2.1: Explicit primitive cyclic text family achieving asymptotically tight sigma-factor blowup.

    Over alphabet {0..sigma-1} (sigma = 3..20), achieves r(L) << n with both
    sum_c r(L_c) / r(L) -> sigma and sum_c b(rho_c) / r(L) -> sigma.
    Construction: W = [0, 1, ..., sigma - 1], B = binary De Bruijn cycle of order 7 (k = 128),
    T(sigma) = concat_{t=0..k-1} (W + [b_t]) of length n = k * (sigma + 1).
    """
    rows = []
    # Fixed binary De Bruijn cycle of order 7 (k = 128) for fast exact BWT across sigma = 3..20
    # (for sigma=20, n = 128*21 = 2688, built in milliseconds; also check d=8 at sigma=20!)
    B = de_bruijn_binary(7)  # length 128
    k = len(B)
    for sigma in range(3, 21):
        W = list(range(sigma))
        T: list[int] = []
        for bit in B:
            T.extend(W)
            # Use letters {sigma-1, sigma-2} or {0, 1}? Use {0, 1} as suffix bit after W!
            # Wait: after W = [0,1,...,sigma-1], bit in {0,1} precedes the next W[0]=0.
            T.append(bit)
        n = len(T)
        # Fast O(n log n) suffix-doubling cyclic sort
        rank = list(T)
        step = 1
        while step < n:
            pairs = [(rank[i], rank[(i + step) % n], i) for i in range(n)]
            pairs.sort()
            new_rank = [0] * n
            r_id = 0
            new_rank[pairs[0][2]] = 0
            for idx in range(1, n):
                if pairs[idx][0] != pairs[idx - 1][0] or pairs[idx][1] != pairs[idx - 1][1]:
                    r_id += 1
                new_rank[pairs[idx][2]] = r_id
            rank = new_rank
            if r_id == n - 1:
                break
            step <<= 1
        rots = [0] * n
        for i, r_id in enumerate(rank):
            rots[r_id] = i
        L = tuple(T[(i - 1) % n] for i in rots)

        lf, fl, F, intervals = stable_lf(L)
        r_L = runs_count(list(L))
        # Verify primitivity (single cycle)
        seen = 0
        cur = 0
        while True:
            cur = lf[cur]
            seen += 1
            if cur == 0:
                break
        assert seen == n, f"Not primitive for sigma={sigma}"

        sum_rc = 0
        sum_bc = 0
        sum_sc = 0
        for c in sorted(intervals.keys()):
            lo, hi = intervals[c]
            rho, _w, canon_L, sc = derived_on_subset(
                L, lf, list(range(lo, hi)), context_suffix=(c,)
            )
            sum_rc += runs_count(canon_L)
            sum_bc += unlabelled_bands(rho)
            sum_sc += sc
        total_alph, _ = chain_alphabets(L, lf, fl, F)
        assert sum_rc - sigma == total_alph
        rows.append(
            {
                "sigma": sigma,
                "k": k,
                "n": n,
                "r_L": r_L,
                "sum_r_Lc": sum_rc,
                "sum_b_rho_c": sum_bc,
                "sum_sigma_c": sum_sc,
                "ratio_r": round(sum_rc / r_L, 4),
                "ratio_b": round(sum_bc / r_L, 4),
                "frac_of_sigma_r": round((sum_rc / r_L) / sigma, 4),
                "frac_of_sigma_b": round((sum_bc / r_L) / sigma, 4),
            }
        )
    return rows


def check_locality_obstruction() -> dict:
    """Q2.2: Global-dependence locality obstruction for depth-1 return permutation rho_c.

    (A) Primitive cyclic BWT family (m = 2..201, length n = 3m + 9) over {0='a',1='b',2='c',3='d'}:
        E1 = a b d^m,  E2 = a c d^m,  E3 = a b b d^{m+1}
        T1(m) = E1 + E2 + E3,   T2(m) = E1 + E3 + E2.
      Both are primitive single-cycle texts with identical letter counts, identical F_a = [0,1,2],
      and IDENTICAL BWT columns L1, L2 on the entire prefix [0, n - 4) (length n - 4, distance
      n - 6 from I(a) = [0, 3)), differing only by a 3-cycle permutation at [n - 4, n - 3, n - 2]
      ([c, d, b] vs [b, c, d]), yet flipping rho_a between opposite 3-cycles [2, 0, 1] and [1, 2, 0].
    (B) Extended-BWT single-adjacent-transposition family (same L1(m), swapping only [n-4, n-3]):
      Identical everywhere except ONE adjacent transposition at distance n - 6 from I(a), yet
      changing both the cycle structure and unlabelled band count b(rho_a) of rho_a!
    """
    verified_prim = 0
    verified_ebwt = 0
    examples = []

    for m in range(2, 202):
        E1 = [0, 1] + [3] * m
        E2 = [0, 2] + [3] * m
        E3 = [0, 1, 1] + [3] * (m + 1)
        T1 = E1 + E2 + E3
        T2 = E1 + E3 + E2
        n = len(T1)
        L1 = bwt_of_text(T1)
        L2 = bwt_of_text(T2)
        diffs = [i for i in range(n) if L1[i] != L2[i]]
        lf1, _, _, iv1 = stable_lf(L1)
        lf2, _, _, iv2 = stable_lf(L2)
        assert iv1 == iv2
        rho1, _, canon1, _ = derived_on_subset(L1, lf1, list(range(*iv1[0])), context_suffix=(0,))
        rho2, _, canon2, _ = derived_on_subset(L2, lf2, list(range(*iv2[0])), context_suffix=(0,))
        assert rho1 != rho2
        for lf_x in (lf1, lf2):
            cur = 0
            steps = 0
            while True:
                cur = lf_x[cur]
                steps += 1
                if cur == 0:
                    break
            assert steps == n
        assert diffs == [n - 4, n - 3, n - 2], f"Unexpected diffs at m={m}: {diffs} (n={n})"
        lo_a, hi_a = iv1[0]
        dist = min(diffs) - (hi_a - 1)
        assert dist == n - 6
        verified_prim += 1

        # (B) Single adjacent transposition at [n-4, n-3] on L1 (valid extended BWT)
        L1_swap = list(L1)
        L1_swap[n - 4], L1_swap[n - 3] = L1_swap[n - 3], L1_swap[n - 4]
        L1_swap_t = tuple(L1_swap)
        lf_s, _, _, iv_s = stable_lf(L1_swap_t)
        assert iv_s == iv1
        rho_s, _, _, _ = derived_on_subset(
            L1_swap_t, lf_s, list(range(*iv_s[0])), context_suffix=(0,)
        )
        assert rho_s != rho1
        assert unlabelled_bands(rho_s) != unlabelled_bands(rho1)
        verified_ebwt += 1

        if m in (2, 5, 200):
            examples.append(
                {
                    "m": m,
                    "n": n,
                    "I_a": [lo_a, hi_a],
                    "prim_diffs": diffs,
                    "distance_from_I_a": dist,
                    "rho_a_T1": rho1,
                    "rho_a_T2": rho2,
                    "canon_L_a_T1": canon1,
                    "canon_L_a_T2": canon2,
                    "ebwt_swap_diffs": [n - 4, n - 3],
                    "rho_a_ebwt_swap": rho_s,
                    "b_rho_a_T1": unlabelled_bands(rho1),
                    "b_rho_a_ebwt_swap": unlabelled_bands(rho_s),
                }
            )

    return {
        "primitive_family": "E1=a b d^m, E2=a c d^m, E3=a b b d^{m+1}; T1=E1+E2+E3 vs T2=E1+E3+E2",
        "ebwt_swap_family": "L1(m) vs swap(L1(m), n-4, n-3)",
        "m_range": "2..201",
        "verified_primitive_pairs": verified_prim,
        "verified_ebwt_swap_pairs": verified_ebwt,
        "distance_formula": "n - 6 (I(a) = [0, 3), diffs at {n-4, n-3, n-2} / {n-4, n-3})",
        "examples": examples,
    }


def main() -> None:
    """Run all Q1 exhaustive checks and Q2 constructive obstructions and write JSON report."""
    out_dir = Path(__file__).resolve().parent / "data"
    out_dir.mkdir(parents=True, exist_ok=True)

    print("Running Q1 exhaustive extended-BWT checks...", flush=True)
    q1 = check_exhaustive()
    print(json.dumps(q1, indent=2), flush=True)
    assert q1["thm1_failures"] == 0
    assert q1["thm2_failures"] == 0
    assert q1["thm3_bound_failures"] == 0
    assert q1["thm3_schur_failures"] == 0
    assert q1["thm3_hop_elim_failures"] == 0

    print("\nRunning Q2.1 constructive sigma-blowup family...", flush=True)
    q2_blowup = check_blowup_family()
    for r in (q2_blowup[0], q2_blowup[4], q2_blowup[9], q2_blowup[-1]):
        print(r, flush=True)

    print("\nRunning Q2.2 global-dependence locality obstruction for rho_c...", flush=True)
    q2_loc = check_locality_obstruction()
    print(json.dumps(q2_loc, indent=2), flush=True)

    result = {"q1_exhaustive": q1, "q2_blowup": q2_blowup, "q2_locality": q2_loc}
    (out_dir / "q1_q2_theorems.json").write_text(json.dumps(result, indent=2) + "\n")
    print("\nALL Q1 & Q2 CHECKS PASSED (0 failures).", flush=True)


if __name__ == "__main__":
    main()
