#!/usr/bin/env python3
"""Exhaustive finite verification for sparse-regime return-band theorems.

Frozen registration:
  research/permutation-product-probes/return-bands-sparse-limits/registration.md
Checks:
1. Claim 1a (L-run union monotonicity of d_reach):
   - All binary BWTs n = 1..=6 and ternary BWTs n = 1..=5: every nested pair
     (A_1, A_2) with A_1 a union of maximal L-runs and nonempty A_2 <= A_1.
   - All binary BWTs n = 7..=8 and ternary BWTs n = 6: every L-run union A_1
     x every nonempty contiguous interval A_2 <= A_1.
   Verifies D_reach(A_2) <= D_reach(A_1) and d_reach(A_2) <= d_reach(A_1).
2. Claim 1b (General non-monotonicity of d_reach and B under anchor coarsening):
   Exhaustive search over binary BWTs n = 1..=8 and ternary BWTs n = 1..=6 for
   nested single contiguous intervals A_2 < A_1 (a(A_1) = a(A_2) = 1) with
   d_reach(A_2) > d_reach(A_1) and B(A_2) > B(A_1); reports the exact minimal
   counterexample(s).
3. Claim 1c (e_reach <= 2 * a), Claim 2a (k-gram BWT interval contiguity,
   a <= 2, e_reach <= 4), and Claim 2b (exact return-word conservation
   L_1 + U_1 + R_emit == n on single-cycle BWTs) over all 86,870 binary
   (BWT, A) (n = 1..=8) and all 54,894 ternary (BWT, A) (n = 1..=6).
"""

import itertools
import sys


def bwt_from_string(s: tuple[int, ...]):
    """Compute BWT columns (L, F) and forward/backward bijections (FL, LF) for cyclic string s."""
    n = len(s)
    rots = [s[i:] + s[:i] for i in range(n)]
    order = sorted(range(n), key=lambda i: rots[i])
    L = [rots[i][-1] for i in order]
    F = [rots[i][0] for i in order]
    counts: dict[int, int] = {}
    for c in L:
        counts[c] = counts.get(c, 0) + 1
    starts: dict[int, int] = {}
    acc = 0
    for c in sorted(counts):
        starts[c] = acc
        acc += counts[c]
    FL = [0] * n
    LF = [0] * n
    pos = dict(starts)
    for y, c in enumerate(L):
        x = pos[c]
        FL[x] = y
        LF[y] = x
        pos[c] = x + 1
    return L, F, FL, LF


def is_single_cycle(p: list[int]) -> bool:
    """Return True iff permutation p consists of a single cycle of length len(p)."""
    n = len(p)
    x = 0
    for _ in range(n):
        x = p[x]
        if x == 0:
            return _ == n - 1
    return False


def exact_bwt_decomp(L: list[int], F: list[int], FL: list[int], LF: list[int], mask: list[bool]):
    """Compute exact BWT band decomposition (a, D_reach, E_reach) for anchor mask."""
    n = len(FL)
    a = sum(1 for x in range(n) if mask[x] and (x == 0 or not mask[x - 1]))

    def is_d_break(z: int) -> bool:
        return F[z] != F[z - 1] or FL[z] != FL[z - 1] + 1

    def trace_back_from_non_anchor_step(start_z: int) -> bool:
        if L[start_z - 1] != L[start_z]:
            return False
        u = LF[start_z]
        steps = 0
        while steps <= n:
            if mask[u - 1] and mask[u]:
                return True
            if mask[u - 1] != mask[u]:
                return False
            if L[u - 1] != L[u]:
                return False
            u = LF[u]
            steps += 1
        return False

    d_set: set[int] = set()
    e_set: set[int] = set()
    for z in range(1, n):
        if mask[z - 1] != mask[z]:
            if trace_back_from_non_anchor_step(z):
                e_set.add(z)
        elif is_d_break(z):
            if mask[z - 1] and mask[z]:
                d_set.add(z)
            elif trace_back_from_non_anchor_step(z):
                d_set.add(z)
    return a, d_set, e_set


def first_return_stats(F: list[int], FL: list[int], mask: list[bool]):
    """Count maximal labelled first-return bands and exact L1/U1/reused word bytes."""
    n = len(FL)
    anchors = [x for x in range(n) if mask[x]]
    words: dict[tuple[int, ...], int] = {}
    bands = 0
    prev_x = -2
    prev_shift = 0
    prev_w = ()
    L1 = 0
    for x in anchors:
        w_list = []
        y = x
        while True:
            w_list.append(F[y])
            y = FL[y]
            if mask[y]:
                break
        w = tuple(w_list)
        if len(w) == 1:
            L1 += 1
        else:
            words[w] = words.get(w, 0) + 1
        sx = y - x
        if not (prev_x + 1 == x and prev_shift == sx and prev_w == w):
            bands += 1
            prev_shift = sx
            prev_w = w
        prev_x = x
    U1 = sum(len(w) for w, c in words.items() if c == 1)
    U_reused = sum(len(w) for w, c in words.items() if c >= 2)
    R_emit = sum(len(w) * c for w, c in words.items() if c >= 2)
    return bands, L1, U1, U_reused, R_emit


def l_runs_of(L: list[int]) -> list[tuple[int, int]]:
    """Return maximal equal-character half-open intervals [lo, hi) of L."""
    runs = []
    n = len(L)
    i = 0
    while i < n:
        j = i + 1
        while j < n and L[j] == L[i]:
            j += 1
        runs.append((i, j))
        i = j
    return runs


def main() -> int:
    """Run all Part A finite exhaustive checks and print summary."""
    c1a_pairs_all = 0
    c1a_pairs_contig = 0
    c1a_fail = 0
    c1a_B_increases_under_lrun = 0

    c1b_checked = 0
    c1b_hits = 0
    c1b_min_example = None

    c1c_checked = 0
    c1c_fail = 0
    c1c_max_ratio = 0.0

    c2a_kgrams_checked = 0
    c2a_fail = 0

    c2b_checked = 0
    c2b_fail = 0

    for label, alphabet, max_n, full_pair_n in (
        ("binary", (0, 1), 8, 6),
        ("ternary", (0, 1, 2), 6, 5),
    ):
        for n in range(1, max_n + 1):
            for s in itertools.product(alphabet, repeat=n):
                L, F, FL, LF = bwt_from_string(s)
                single_cyc = is_single_cycle(FL)
                runs = l_runs_of(L)
                n_runs = len(runs)

                # Precompute decomp for all masks when n <= full_pair_n,
                # or on demand otherwise.
                all_decomp = {}
                for bits in range(1, 1 << n):
                    mask = [bool((bits >> i) & 1) for i in range(n)]
                    a, d_set, e_set = exact_bwt_decomp(L, F, FL, LF, mask)
                    B = a + len(d_set) + len(e_set)

                    # Claim 1c: e_reach <= 2 * a
                    c1c_checked += 1
                    if len(e_set) > 2 * a:
                        c1c_fail += 1
                    if a > 0:
                        c1c_max_ratio = max(c1c_max_ratio, len(e_set) / a)

                    # Claim 2b: exact return-word conservation + band identity
                    bands, L1, U1, U_reused, R_emit = first_return_stats(F, FL, mask)
                    if bands != B:
                        print(
                            f"FATAL B mismatch on {s} mask={bits}: {bands} != {B}", file=sys.stderr
                        )
                        return 1
                    if single_cyc:
                        c2b_checked += 1
                        if L1 + U1 + R_emit != n:
                            c2b_fail += 1
                            print(f"FATAL conservation fail on {s} mask={bits}", file=sys.stderr)
                            return 1

                    if n <= full_pair_n:
                        all_decomp[bits] = (a, d_set, e_set, B)

                # Claim 1a: L-run union monotonicity
                lrun_masks = []
                for rbits in range(1, 1 << n_runs):
                    bmask = 0
                    for ri, (lo, hi) in enumerate(runs):
                        if (rbits >> ri) & 1:
                            for idx in range(lo, hi):
                                bmask |= 1 << idx
                    lrun_masks.append(bmask)

                if n <= full_pair_n:
                    for m1 in lrun_masks:
                        _, d1, _, B1 = all_decomp[m1]
                        # iterate all nonempty submasks m2 of m1
                        m2 = m1
                        while m2:
                            _, d2, _, B2 = all_decomp[m2]
                            c1a_pairs_all += 1
                            if not d2.issubset(d1):
                                c1a_fail += 1
                            if B2 > B1:
                                c1a_B_increases_under_lrun += 1
                            m2 = (m2 - 1) & m1
                else:
                    # For larger n (7,8 binary; 6 ternary), check all contiguous A_2 <= A_1
                    for m1 in lrun_masks:
                        mask1 = [bool((m1 >> i) & 1) for i in range(n)]
                        _, d1, _ = exact_bwt_decomp(L, F, FL, LF, mask1)
                        for lo in range(n):
                            if not mask1[lo]:
                                continue
                            for hi in range(lo + 1, n + 1):
                                if not mask1[hi - 1]:
                                    break
                                mask2 = [lo <= i < hi for i in range(n)]
                                _, d2, _ = exact_bwt_decomp(L, F, FL, LF, mask2)
                                c1a_pairs_contig += 1
                                if not d2.issubset(d1):
                                    c1a_fail += 1

                # Claim 1b: search nested single contiguous intervals A_2 < A_1
                # with d_reach(A_2) > d_reach(A_1) and B(A_2) > B(A_1)
                contig_decomp = {}
                for lo in range(n):
                    for hi in range(lo + 1, n + 1):
                        mask = [lo <= i < hi for i in range(n)]
                        a, d_set, e_set = exact_bwt_decomp(L, F, FL, LF, mask)
                        contig_decomp[(lo, hi)] = (
                            len(d_set),
                            a + len(d_set) + len(e_set),
                            d_set,
                            e_set,
                        )
                for lo1 in range(n):
                    for hi1 in range(lo1 + 1, n + 1):
                        d1_cnt, B1, d1_s, e1_s = contig_decomp[(lo1, hi1)]
                        for lo2 in range(lo1, hi1):
                            for hi2 in range(lo2 + 1, hi1 + 1):
                                if lo2 == lo1 and hi2 == hi1:
                                    continue
                                c1b_checked += 1
                                d2_cnt, B2, d2_s, e2_s = contig_decomp[(lo2, hi2)]
                                if d2_cnt > d1_cnt and B2 > B1:
                                    c1b_hits += 1
                                    if c1b_min_example is None:
                                        c1b_min_example = (
                                            label,
                                            n,
                                            s,
                                            L,
                                            F,
                                            FL,
                                            (lo1, hi1),
                                            (lo2, hi2),
                                            (d1_cnt, B1, sorted(d1_s), sorted(e1_s)),
                                            (d2_cnt, B2, sorted(d2_s), sorted(e2_s)),
                                        )

                # Claim 2a: k-gram BWT interval contiguity (k in 1..=3)
                for k in (1, 2, 3):
                    if k > n:
                        continue
                    groups: dict[tuple[int, ...], list[int]] = {}
                    for x in range(n):
                        w = []
                        y = x
                        for _ in range(k):
                            w.append(F[y])
                            y = FL[y]
                        groups.setdefault(tuple(w), []).append(x)
                    for w, rows in groups.items():
                        c2a_kgrams_checked += 1
                        lo, hi = rows[0], rows[-1] + 1
                        if rows != list(range(lo, hi)):
                            c2a_fail += 1
                            continue
                        # Check A = I(w) U {orig_ptr} for orig_ptr = 0
                        mask = [(lo <= i < hi) or i == 0 for i in range(n)]
                        a, _, e_set = exact_bwt_decomp(L, F, FL, LF, mask)
                        if a > 2 or len(e_set) > 4:
                            c2a_fail += 1

    print(
        f"Claim 1a (L-run union monotonicity): all_submasks={c1a_pairs_all} contig_submasks={c1a_pairs_contig} fail={c1a_fail} (B_increased_via_a_or_e={c1a_B_increases_under_lrun})"
    )
    print(
        f"Claim 1b (nested contiguous non-monotonicity): pairs_checked={c1b_checked} strict_d_and_B_increases={c1b_hits}"
    )
    if c1b_min_example is not None:
        label, n, s, L, F, FL, i1, i2, st1, st2 = c1b_min_example
        print(f"  minimal witness: {label} n={n} s={''.join(map(str, s))} L={L} F={F} FL={FL}")
        print(f"  A1={i1} -> d_reach={st1[0]} (d={st1[2]}, e={st1[3]}), B={st1[1]}")
        print(f"  A2={i2} -> d_reach={st2[0]} (d={st2[2]}, e={st2[3]}), B={st2[1]}")
    print(
        f"Claim 1c (e_reach <= 2*a): cases={c1c_checked} fail={c1c_fail} max_e_over_a={c1c_max_ratio:.4f}"
    )
    print(f"Claim 2a (k-gram contiguity & a<=2, e<=4): kgrams={c2a_kgrams_checked} fail={c2a_fail}")
    print(f"Claim 2b (single-cycle return-word conservation): cases={c2b_checked} fail={c2b_fail}")

    if c1a_fail or c1c_fail or c2a_fail or c2b_fail or c1b_hits == 0:
        return 1
    print("PART A FINITE CHECK: PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
