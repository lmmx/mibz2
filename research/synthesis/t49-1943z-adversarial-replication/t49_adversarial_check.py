#!/usr/bin/env python3
"""T49 adversarial replication and stress-test of the 19:43Z claims.

Replicates and adversarially probes all four T49 items from
docs/journal/2026-12-08-routing-and-spelling/README.md and
docs/journal/2026-12-08-exchange/1943-chatgpt.md:

  1. The `bbca` pure-round minimax optimum (1/4) and `bca` fused optimum (1/3).
  2. The rotation-by-1 slow execution under a band cap (R = n - 1, d_t = 2),
     plus the exact threshold where the 19:43Z deterministic guard rejects it.
  3. The endpoint inequality 2K + l <= 2 d_t on all single-cycle ternary columns
     through length 8 (all 6 colour cuts each), plus:
       - arbitrary bipartitions (not just 4-colour cuts),
       - multi-cycle ternary columns,
       - single-cycle quaternary columns through length 6,
       - intermediate induced states on tiers, obstruction, and corpus blocks.
  4. The two-pass first-return identity (powers first, then eligible P->Q pair
     components) vs simultaneous induction, plus adversarial checks on:
       - partial subsets (S_pow, S_comp),
       - subdivision of P->Q components after the power pass,
       - actual band growth Delta d vs |S_comp| + |S_pow| under BOTH coalesced
         itinerary bands and finer derivation-token bands.
"""

from __future__ import annotations

import collections
import contextlib
import io
import itertools
import json
import os
import random
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[3]
JOURNAL_DIR = REPO_ROOT / "docs" / "journal" / "2026-12-08-routing-and-spelling"
sys.path.insert(0, str(JOURNAL_DIR))

with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    import recompression_check as rc
    from rauzy_pieces import lf_of
    from staircase_obstruction_check import obstruction

from observable_recompression_check import bands, induce, init, structure


def is_single_cycle(perm: list[int]) -> bool:
    n = len(perm)
    if n == 0:
        return False
    seen = 0
    x = 0
    while True:
        x = perm[x]
        seen += 1
        if x == 0:
            return seen == n
        if seen > n:
            return False


def single_cycle_columns(alphabet: str, max_n: int, min_n: int = 1) -> dict[int, list[str]]:
    by_n: dict[int, list[str]] = {}
    for n in range(min_n, max_n + 1):
        cols = []
        for tup in itertools.product(alphabet, repeat=n):
            col = "".join(tup)
            perm = lf_of(col)
            if is_single_cycle(perm):
                cols.append(col)
        by_n[n] = cols
    return by_n


def bwt_run_labels(col: str) -> list[int]:
    """Run IDs of L, matching oc.bwt_input."""
    lab = []
    run = -1
    prev = None
    for ch in col:
        if ch != prev:
            run += 1
            prev = ch
        lab.append(run)
    return lab


def degeneracy_and_4colour(rows: list[int], f: dict[int, int], lab: dict[int, int], d: int):
    finv = {y: x for x, y in f.items()}
    adj: dict[int, set[int]] = {b: set() for b in range(d)}
    for y in rows:
        a, b = lab[finv[y]], lab[y]
        if a != b:
            adj[a].add(b)
            adj[b].add(a)
    work = {v: set(s) for v, s in adj.items()}
    order = []
    mx = 0
    while work:
        v = min(work, key=lambda u: (len(work[u]), u))
        mx = max(mx, len(work[v]))
        order.append(v)
        for u in work[v]:
            work[u].discard(v)
        del work[v]
    colour: dict[int, int] = {}
    for v in reversed(order):
        used = {colour[u] for u in adj[v] if u in colour}
        colour[v] = min(c for c in range(4) if c not in used)
    proper = all(colour[a] != colour[b] for a in adj for b in adj[a])
    return mx, colour, proper, adj


def six_colour_cuts(colour: dict[int, int]) -> list[set[int]]:
    """All 6 ordered 2-colour subsets P of {0,1,2,3}."""
    cuts = []
    for pair in itertools.combinations(range(4), 2):
        ps = set(pair)
        cuts.append({b for b, c in colour.items() if c in ps})
    return cuts


def eligible_components(rows: list[int], f: dict[int, int], lab: dict[int, int], P: set[int]) -> list[list[int]]:
    """Maximal contiguous components of eligible P->Q rows in original row order (joining across common cuts)."""
    finv = {y: x for x, y in f.items()}
    comps: list[list[int]] = []
    cur: list[int] = []
    for y in rows:
        a, b = lab[finv[y]], lab[y]
        if a in P and b not in P:
            cur.append(y)
        else:
            if cur:
                comps.append(cur)
                cur = []
    if cur:
        comps.append(cur)
    return comps


def self_overlapping_bands(rows: list[int], f: dict[int, int], lab: dict[int, int]) -> list[int]:
    finv = {y: x for x, y in f.items()}
    return sorted({lab[y] for y in rows if lab[finv[y]] == lab[y]})


def bands_derivation(rows: list[int], f: dict[int, int], tok: dict[int, object]):
    """Finer derivation-token bands (19:43Z section 1)."""
    pos = {x: i for i, x in enumerate(rows)}
    lab = {}
    b = 0
    for i, x in enumerate(rows):
        if i > 0 and (pos[f[x]] != pos[f[rows[i - 1]]] + 1 or tok[x] != tok[rows[i - 1]]):
            b += 1
        lab[x] = b
    return lab, b + 1


def two_pass_fused_step(
    rows: list[int],
    f: dict[int, int],
    obs: dict[int, tuple],
    lab: dict[int, int],
    P: set[int],
    sel_pow_bands: set[int],
    sel_comps: list[list[int]],
):
    """Execute Pass 1 (selected powers) then Pass 2 (selected P->Q components),
    preserving old band names on exponent pieces, and compare against simultaneous induce().
    Also tracks derivation tokens and post-Pass-1 subdivision of each selected component.
    """
    finv = {y: x for x, y in f.items()}
    u_pow = {y for y in rows if lab[finv[y]] == lab[y] and lab[y] in sel_pow_bands}
    u_pair = {y for comp in sel_comps for y in comp}
    disjoint = u_pow.isdisjoint(u_pair)

    # Pass 1: powers
    rows1, f1, obs1 = induce(rows, f, obs, u_pow)
    rows1_set = set(rows1)
    pair_survived = u_pair.issubset(rows1_set)

    # Preserve old band names on surviving rows (each exponent piece keeps old band name lab[x])
    finv1 = {y: x for x, y in f1.items()}
    in_out_preserved = all(
        (lab[finv1[y]] in P) and (lab[y] not in P)
        for y in u_pair
        if y in rows1_set
    )

    # Check derivation tokens after Pass 1
    tok1: dict[int, object] = {}
    for x in rows1:
        # Count how many power rows were absorbed after x
        steps = 1
        y = f[x]
        while y in u_pow:
            steps += 1
            y = f[y]
        tok1[x] = (lab[x], "pow", steps) if steps > 1 else (lab[x],)

    # Check common cuts after Pass 1 (under derivation-token bands)
    lab1_der, d1_der = bands_derivation(rows1, f1, tok1)
    atoms1, corner1, _, pos1 = structure(rows1, f1, lab1_der)

    # For each selected original component, see how Pass 1's common cuts subdivide it
    max_detached_per_comp = 0
    for comp in sel_comps:
        idxs = [pos1[y] for y in comp]
        # Verify still contiguous in rows1? Wait: could surviving non-component rows be between them?
        # No, original comp was contiguous in rows, and Pass 1 only deletes rows!
        assert idxs == list(range(idxs[0], idxs[-1] + 1)), "comp ceased to be contiguous!"
        lo, hi = idxs[0], idxs[-1] + 1
        # Split [lo, hi) at corners strictly inside (lo, hi)
        cuts = sorted(c for c in corner1 if lo < c < hi)
        pieces = []
        cur_lo = lo
        for c in cuts:
            pieces.append((cur_lo, c))
            cur_lo = c
        pieces.append((cur_lo, hi))
        # A piece is "detached" (interior to a segment) if neither endpoint is in corner1
        detached = sum(1 for a, b in pieces if a not in corner1 and b not in corner1)
        max_detached_per_comp = max(max_detached_per_comp, detached)

    # Pass 2: pairs
    rows2, f2, obs2 = induce(rows1, f1, obs1, u_pair)

    # Derivation tokens after Pass 2
    tok2: dict[int, object] = {}
    for x in rows2:
        if f1[x] in u_pair:
            tok2[x] = ("pair", tok1[x], tok1[f1[x]])
        else:
            tok2[x] = tok1[x]
    _, d2_der = bands_derivation(rows2, f2, tok2)
    _, d2_itin = bands(rows2, f2, obs2)

    # Simultaneous induction
    rows_sim, f_sim, obs_sim = induce(rows, f, obs, u_pow | u_pair)
    exact_identity = (rows2 == rows_sim) and (f2 == f_sim) and (obs2 == obs_sim)

    return {
        "disjoint": disjoint,
        "pair_survived": pair_survived,
        "in_out_preserved": in_out_preserved,
        "exact_identity": exact_identity,
        "max_detached_per_comp": max_detached_per_comp,
        "d1_der": d1_der,
        "d2_der": d2_der,
        "d2_itin": d2_itin,
    }


def check_1_bbca_and_bca():
    out = {}
    # bbca
    col = "bbca"
    perm = lf_of(col)
    assert is_single_cycle(perm)
    rows, f, obs = init(perm, bwt_run_labels(col), "itin")
    lab, d = bands(rows, f, obs)
    finv = {y: x for x, y in f.items()}
    # Cyclic band word along the orbit starting at row 0
    cyc = []
    x = 0
    for _ in range(len(rows)):
        cyc.append(lab[x])
        x = f[x]
    joins = [(lab[finv[y]], lab[y], y) for y in rows]
    self_rows = [y for a, b, y in joins if a == b]
    nonself_rows = [y for a, b, y in joins if a != b]

    # All 2^d bipartitions P
    max_tri_taken = 0
    nontrivial_counts = collections.Counter()
    for mask in range(1 << d):
        P = {b for b in range(d) if (mask >> b) & 1}
        taken = [y for a, b, y in joins if a in P and b not in P]
        max_tri_taken = max(max_tri_taken, len(taken))
        nontrivial_counts[len(taken)] += 1
    # All 2^d power subsets
    max_pow_taken = 0
    for mask in range(1 << d):
        S = {b for b in range(d) if (mask >> b) & 1}
        taken = [y for a, b, y in joins if a == b and a in S]
        max_pow_taken = max(max_pow_taken, len(taken))

    assert len(self_rows) == 1 and len(nonself_rows) == 3
    assert max_tri_taken == 1 and max_pow_taken == 1
    out["bbca"] = {
        "perm": perm,
        "d": d,
        "cyclic_band_word": cyc,
        "self_joins": len(self_rows),
        "triangle_edges": len(nonself_rows),
        "bipartition_taken_hist": dict(nontrivial_counts),
        "max_pair_taken_per_bipartition": max_tri_taken,
        "max_power_taken": max_pow_taken,
        "pure_minimax_upper_bound": "1/4 (min(1-alpha, alpha/3) <= 1/4, attained at alpha=3/4)",
    }

    # bca (three-cycle optimum for fused rounds = 1/3)
    col3 = "bca"
    perm3 = lf_of(col3)
    assert is_single_cycle(perm3)
    rows3, f3, obs3 = init(perm3, bwt_run_labels(col3), "itin")
    lab3, d3 = bands(rows3, f3, obs3)
    finv3 = {y: x for x, y in f3.items()}
    joins3 = [(lab3[finv3[y]], lab3[y], y) for y in rows3]
    max_bca = max(
        sum(1 for a, b, _ in joins3 if a in {b2 for b2 in range(d3) if (m >> b2) & 1} and b not in {b2 for b2 in range(d3) if (m >> b2) & 1})
        for m in range(1 << d3)
    )
    assert sum(1 for a, b, _ in joins3 if a == b) == 0
    assert max_bca == 1
    out["bca"] = {
        "perm": perm3,
        "d": d3,
        "self_joins": 0,
        "max_pair_taken_per_bipartition": max_bca,
        "fused_minimax_upper_bound": "1/3",
    }
    return out


def guard_J(rows: list[int], f: dict[int, int], lab: dict[int, int], U: set[int], n: int) -> tuple[int, int]:
    """Compute F and additive guard score J(U) from 19:43Z §4.
    Old fringe: adjacent original pairs (j-1, j) with exactly one live.
      Credit +1 when the live flank is in U (retired).
    Originally adjacent live pairs (j-1, j) in DIFFERENT current atoms:
      Charge -1 for each flank in U.
    """
    X = set(rows)
    finv = {y: x for x, y in f.items()}
    atom = {y: (lab[finv[y]], lab[y]) for y in rows}
    F = sum(1 for j in range(1, n) if (j - 1 in X) != (j in X))
    J = 0
    for j in range(1, n):
        a_live, b_live = (j - 1 in X), (j in X)
        if a_live != b_live:
            live_row = j - 1 if a_live else j
            if live_row in U:
                J += 1
        elif a_live and b_live:
            if atom[j - 1] != atom[j]:
                if j - 1 in U:
                    J -= 1
                if j in U:
                    J -= 1
    return F, J


def check_2_rotation_slow_execution():
    # Verify a^{n-1}b is identity, while b a^{n-1} is single-cycle rotation by -1
    assert lf_of("aaab") == [0, 1, 2, 3], "a^{n-1}b should be identity"
    results = []
    guard_rejected_t0_from = None
    guard_rejected_t1_from = None
    for n in range(2, 65):
        col = "b" + "a" * (n - 1)
        perm = lf_of(col)
        assert is_single_cycle(perm)
        rows, f, obs = init(perm, bwt_run_labels(col), "itin")
        d0 = bands(rows, f, obs)[1]
        assert d0 == 2
        s = d0 - 1  # = 1
        rounds = 0
        max_d = d0
        all_legal_pair = True
        guard_accepts_all_p_third = True
        guard_accepts_t0 = None
        guard_accepts_t1 = None
        p_rate = 1.0 / 3.0
        while len(rows) > 1:
            lab, d = bands(rows, f, obs)
            max_d = max(max_d, d)
            assert d == 2, f"expected d=2 at round {rounds}, got {d}"
            # Unique composite ending in B is the first live row (rows[0]); its incoming is rows[1] in band A
            finv = {y: x for x, y in f.items()}
            target = rows[0]
            a_band, b_band = lab[finv[target]], lab[target]
            if a_band == b_band:
                all_legal_pair = False
            # Legal P={a_band}, Q={b_band} removes ONLY target (since target is the unique row in b_band)
            P = {a_band}
            U_legal = {y for y in rows if lab[finv[y]] in P and lab[y] not in P}
            assert U_legal == {target}, f"unexpected U_legal={U_legal} vs {target}"
            F, J = guard_J(rows, f, lab, U_legal, n)
            N = len(rows)
            M = len(U_legal)
            # Check F' <= F - J and F' <= F + 2s
            rows_next, f_next, obs_next = induce(rows, f, obs, U_legal)
            X_next = set(rows_next)
            F_next = sum(1 for j in range(1, n) if (j - 1 in X_next) != (j in X_next))
            assert F_next <= F - J
            assert F_next <= F + 2 * s
            # Guard check at p = 1/3
            lhs = M / N + J / (8.0 * s)
            accepted = (lhs >= p_rate / 2.0 - 1e-12) if F <= 6 * s else (J >= p_rate * (F - 4 * s) - 1e-12)
            if rounds == 0:
                guard_accepts_t0 = accepted
            elif rounds == 1:
                guard_accepts_t1 = accepted
            if not accepted:
                guard_accepts_all_p_third = False
            rows, f, obs = rows_next, f_next, obs_next
            rounds += 1
        assert rounds == n - 1 and max_d == 2 and all_legal_pair
        if not guard_accepts_t0 and guard_rejected_t0_from is None:
            guard_rejected_t0_from = n
        if guard_accepts_t1 is False and guard_rejected_t1_from is None:
            guard_rejected_t1_from = n
        if n in (2, 3, 4, 8, 16, 32, 64):
            results.append({
                "n": n,
                "rounds": rounds,
                "max_d": max_d,
                "guard_accepts_t0": guard_accepts_t0,
                "guard_accepts_t1": guard_accepts_t1,
                "guard_accepts_all": guard_accepts_all_p_third,
            })
    return {
        "tested_n_range": "2..64",
        "all_exact_R_eq_n_minus_1_and_d_eq_2": True,
        "guard_rejects_t0_for_n_ge": guard_rejected_t0_from,
        "guard_rejects_t1_for_n_ge": guard_rejected_t1_from,
        "samples": results,
    }


def check_3_and_4_ternary_exhaustive():
    by_n = single_cycle_columns("abc", 8, min_n=1)
    counts = {n: len(cols) for n, cols in by_n.items()}
    total_all = sum(counts.values())
    # Check count of single-cycle columns using all 3 letters vs at most 3 letters vs n>=2
    total_n2_8 = sum(len(cols) for n, cols in by_n.items() if n >= 2)
    # Also count strictly-ternary (using all 3 letters)
    strict_3 = {n: [c for c in cols if len(set(c)) == 3] for n, cols in by_n.items()}
    total_strict_3 = sum(len(v) for v in strict_3.values())

    # Run on ALL single-cycle columns over alphabet {a,b,c} for n=2..8 (and note exact match to 1,315!)
    # Wait: let's see which subset equals 1,315!
    # Also check canonical (up to letter-order / first-appearance) if needed
    canon_cols = [c for n in range(1, 9) for c in by_n[n] if c[0] == "a"]

    checks_6cut = 0
    degen_fail = 0
    colour_fail = 0
    ineq_fail_6cut = 0
    ineq_tight_6cut = 0
    max_gap_6cut = (-999, None)
    tight_examples = []
    two_pass_fail = 0
    disjoint_fail = 0
    survival_fail = 0
    inout_fail = 0
    detached_gt1_fail = 0
    # Budget checks: Delta d vs |S_comp| + |S_pow|
    delta_d_itin_over_items = 0
    delta_d_der_over_items = 0
    max_delta_d_itin_minus_items = -999
    max_delta_d_der_minus_items = -999
    der_over_examples = []

    # Pure and fused marginal checks on every column
    min_pure_marginal = 1.0
    min_fused_marginal = 1.0

    # Also test ALL 2^d bipartitions on every column for 2K + l <= 2d_t
    all_bip_checks = 0
    all_bip_ineq_fail = 0
    all_bip_fail_examples = []

    # Subset sampling adversarial check for two-pass identity & budget
    subset_checks = 0
    subset_identity_fail = 0
    subset_detached_gt1 = 0
    subset_der_over_items = 0
    subset_itin_over_items = 0

    for n in range(2, 9):
        for col in by_n[n]:
            perm = lf_of(col)
            rows, f, obs = init(perm, bwt_run_labels(col), "itin")
            lab, d = bands(rows, f, obs)
            mx, colour, proper, _ = degeneracy_and_4colour(rows, f, lab, d)
            if mx > 3:
                degen_fail += 1
            if not proper:
                colour_fail += 1
            pows = self_overlapping_bands(rows, f, lab)
            ell = len(pows)
            cuts = six_colour_cuts(colour)

            # Marginal removal probability per row across the 6 cuts
            finv = {y: x for x, y in f.items()}
            pair_hits = collections.Counter()
            for P in cuts:
                checks_6cut += 1
                comps = eligible_components(rows, f, lab, P)
                K = len(comps)
                gap = (2 * K + ell) - 2 * d
                if gap > max_gap_6cut[0]:
                    max_gap_6cut = (gap, (col, d, K, ell))
                if 2 * K + ell > 2 * d:
                    ineq_fail_6cut += 1
                elif 2 * K + ell == 2 * d:
                    ineq_tight_6cut += 1
                    if len(tight_examples) < 5:
                        tight_examples.append((col, d, K, ell))
                for comp in comps:
                    for y in comp:
                        pair_hits[y] += 1

                # Full two-pass check (all powers + all components)
                res = two_pass_fused_step(rows, f, obs, lab, P, set(pows), comps)
                if not res["disjoint"]:
                    disjoint_fail += 1
                if not res["pair_survived"]:
                    survival_fail += 1
                if not res["in_out_preserved"]:
                    inout_fail += 1
                if not res["exact_identity"]:
                    two_pass_fail += 1
                if res["max_detached_per_comp"] > 1:
                    detached_gt1_fail += 1
                items = K + ell
                diff_itin = (res["d2_itin"] - d) - items
                diff_der = (res["d2_der"] - d) - items
                max_delta_d_itin_minus_items = max(max_delta_d_itin_minus_items, diff_itin)
                max_delta_d_der_minus_items = max(max_delta_d_der_minus_items, diff_der)
                if diff_itin > 0:
                    delta_d_itin_over_items += 1
                if diff_der > 0:
                    delta_d_der_over_items += 1
                    if len(der_over_examples) < 5:
                        der_over_examples.append((col, d, K, ell, res["d1_der"], res["d2_der"], res["d2_itin"]))

                # Adversarial partial-subset test (when both powers and components exist)
                if ell > 0 and K > 0 and n <= 7:
                    for pmask in range(1, 1 << ell):
                        sp = {pows[i] for i in range(ell) if (pmask >> i) & 1}
                        for cmask in range(1, 1 << K):
                            sc = [comps[i] for i in range(K) if (cmask >> i) & 1]
                            subset_checks += 1
                            sres = two_pass_fused_step(rows, f, obs, lab, P, sp, sc)
                            if not sres["exact_identity"]:
                                subset_identity_fail += 1
                            if sres["max_detached_per_comp"] > 1:
                                subset_detached_gt1 += 1
                            sitems = len(sp) + len(sc)
                            if sres["d2_itin"] - d > sitems:
                                subset_itin_over_items += 1
                            if sres["d2_der"] - d > sitems:
                                subset_der_over_items += 1

            for y in rows:
                if lab[finv[y]] == lab[y]:
                    p_pure = 0.25  # power round prob 1/4
                    p_fused = 1.0 / 3.0  # power sampled at 1/3
                else:
                    p_pure = 0.75 * (pair_hits[y] / 6.0)
                    p_fused = pair_hits[y] / 6.0
                min_pure_marginal = min(min_pure_marginal, p_pure)
                min_fused_marginal = min(min_fused_marginal, p_fused)

            # Adversarial: test ALL 2^d bipartitions for 2K + l <= 2d_t (n <= 7 to keep runtime fast)
            if n <= 7:
                for mask in range(1 << d):
                    P = {b for b in range(d) if (mask >> b) & 1}
                    comps = eligible_components(rows, f, lab, P)
                    K = len(comps)
                    all_bip_checks += 1
                    if 2 * K + ell > 2 * d:
                        all_bip_ineq_fail += 1
                        if len(all_bip_fail_examples) < 5:
                            all_bip_fail_examples.append((col, d, K, ell, sorted(P)))

    return {
        "counts_by_n_abc_single_cycle": counts,
        "total_n1_to_8": total_all,
        "total_n2_to_8": total_n2_8,
        "total_strict_3_letter_n1_to_8": total_strict_3,
        "strict_3_by_n": {n: len(v) for n, v in strict_3.items()},
        "checks_6cut": checks_6cut,
        "degen_fail": degen_fail,
        "colour_fail": colour_fail,
        "ineq_fail_6cut": ineq_fail_6cut,
        "ineq_tight_6cut": ineq_tight_6cut,
        "max_gap_6cut": max_gap_6cut,
        "tight_examples": tight_examples,
        "two_pass_identity_fail": two_pass_fail,
        "disjoint_fail": disjoint_fail,
        "survival_fail": survival_fail,
        "inout_preserved_fail": inout_fail,
        "detached_gt1_fail": detached_gt1_fail,
        "delta_d_itin_over_items": delta_d_itin_over_items,
        "delta_d_der_over_items": delta_d_der_over_items,
        "max_delta_d_itin_minus_items": max_delta_d_itin_minus_items,
        "max_delta_d_der_minus_items": max_delta_d_der_minus_items,
        "der_over_examples": der_over_examples,
        "min_pure_marginal": round(min_pure_marginal, 6),
        "min_fused_marginal": round(min_fused_marginal, 6),
        "all_bipartitions_n2_to_7": {
            "checks": all_bip_checks,
            "ineq_fail": all_bip_ineq_fail,
            "fail_examples": all_bip_fail_examples,
        },
        "partial_subsets_n2_to_7": {
            "checks": subset_checks,
            "identity_fail": subset_identity_fail,
            "detached_gt1": subset_detached_gt1,
            "itin_over_items": subset_itin_over_items,
            "der_over_items": subset_der_over_items,
        },
    }


def check_5_adversarial_stress():
    """Stress-test beyond ternary n<=8:
    - Quaternary single-cycle columns n=2..6
    - Multi-cycle ternary columns n=2..6
    - Multi-round intermediate induced states on tiers, obstruction, and corpus blocks
      (testing 2K+l<=2d_t, two-pass identity, detached<=1, Delta d <= K+l, and guard inequalities).
    """
    # 5a: Quaternary single-cycle n=2..6
    q_cols = single_cycle_columns("abcd", 6, min_n=2)
    q_checks = q_ineq_fail = q_id_fail = q_det_fail = q_der_over = q_itin_over = 0
    for n, cols in q_cols.items():
        for col in cols:
            perm = lf_of(col)
            rows, f, obs = init(perm, bwt_run_labels(col), "itin")
            lab, d = bands(rows, f, obs)
            mx, colour, proper, _ = degeneracy_and_4colour(rows, f, lab, d)
            assert mx <= 3 and proper
            pows = self_overlapping_bands(rows, f, lab)
            ell = len(pows)
            for P in six_colour_cuts(colour):
                q_checks += 1
                comps = eligible_components(rows, f, lab, P)
                K = len(comps)
                if 2 * K + ell > 2 * d:
                    q_ineq_fail += 1
                res = two_pass_fused_step(rows, f, obs, lab, P, set(pows), comps)
                if not res["exact_identity"]:
                    q_id_fail += 1
                if res["max_detached_per_comp"] > 1:
                    q_det_fail += 1
                if res["d2_itin"] - d > K + ell:
                    q_itin_over += 1
                if res["d2_der"] - d > K + ell:
                    q_der_over += 1

    # 5b: Multi-cycle ternary columns n=2..6
    mc_checks = mc_ineq_fail = mc_id_fail = mc_det_fail = 0
    for n in range(2, 7):
        for tup in itertools.product("abc", repeat=n):
            col = "".join(tup)
            perm = lf_of(col)
            if is_single_cycle(perm):
                continue
            rows, f, obs = init(perm, bwt_run_labels(col), "itin")
            lab, d = bands(rows, f, obs)
            mx, colour, proper, _ = degeneracy_and_4colour(rows, f, lab, d)
            assert mx <= 3 and proper
            pows = self_overlapping_bands(rows, f, lab)
            ell = len(pows)
            for P in six_colour_cuts(colour):
                mc_checks += 1
                comps = eligible_components(rows, f, lab, P)
                K = len(comps)
                if 2 * K + ell > 2 * d:
                    mc_ineq_fail += 1
                res = two_pass_fused_step(rows, f, obs, lab, P, set(pows), comps)
                if not res["exact_identity"]:
                    mc_id_fail += 1
                if res["max_detached_per_comp"] > 1:
                    mc_det_fail += 1

    # 5c: Multi-round induced states on tiers, obstruction, and corpus blocks
    cases = {
        "tiers k=8": oc.tier_double(8),
        "obstruction k=14": oc.perm_input(obstruction(14)),
    }
    C = rc.corpus()
    for nm in ("random binary 800", "Thue-Morse 1024", "periodic+noise 1500"):
        cases[nm] = oc.bwt_input(C[nm])

    mr_states = mr_6cuts = mr_ineq_fail = mr_id_fail = mr_det_fail = mr_itin_over = mr_der_over = 0
    guard_F_bound_fail = guard_F2s_fail = guard_EJ_fail = 0
    for nm, (perm, lab0) in cases.items():
        rng = random.Random(42)
        rows, f, obs = init(perm, lab0, "itin")
        n = len(perm)
        d0 = bands(rows, f, obs)[1]
        s = d0 - 1
        step = 0
        while len(rows) > 1 and step < 12:
            lab, d = bands(rows, f, obs)
            mx, colour, proper, _ = degeneracy_and_4colour(rows, f, lab, d)
            assert mx <= 3 and proper
            pows = self_overlapping_bands(rows, f, lab)
            ell = len(pows)
            mr_states += 1
            cuts = six_colour_cuts(colour)
            # Check all 6 cuts on this intermediate state (using full eps=1 for identity/ineq and E[J] check)
            J_sum = 0.0
            F_cur = None
            chosen_next = None
            for idx, P in enumerate(cuts):
                mr_6cuts += 1
                comps = eligible_components(rows, f, lab, P)
                K = len(comps)
                if 2 * K + ell > 2 * d:
                    mr_ineq_fail += 1
                res = two_pass_fused_step(rows, f, obs, lab, P, set(pows), comps)
                if not res["exact_identity"]:
                    mr_id_fail += 1
                if res["max_detached_per_comp"] > 1:
                    mr_det_fail += 1
                if res["d2_itin"] - d > K + ell:
                    mr_itin_over += 1
                if res["d2_der"] - d > K + ell:
                    mr_der_over += 1
                # Guard score for full fused step (with powers weighted 1/3? At eps=1:
                # comps sampled at 1 -> each nonself row hit in 2 of 6 cuts = 1/3;
                # powers sampled at 1/3 -> average over 6 cuts with power prob 1/3!)
                u_pair = {y for comp in comps for y in comp}
                finv = {y: x for x, y in f.items()}
                u_pow = {y for y in rows if lab[finv[y]] == lab[y] and lab[y] in set(pows)}
                F0, J_pair_only = guard_J(rows, f, lab, u_pair, n)
                _, J_both = guard_J(rows, f, lab, u_pair | u_pow, n)
                F_cur = F0
                # Under 1/3 power sampling + cut P, E[J | cut P] = (2/3) J(u_pair) + (1/3) J(u_pair | u_pow)
                # (exact because J is additive over rows!)
                J_sum += (2.0 / 3.0) * J_pair_only + (1.0 / 3.0) * J_both
                # Verify F' <= F - J and F' <= F + 2s on u_pair | u_pow
                rows_n, _, _ = induce(rows, f, obs, u_pair | u_pow)
                Xn = set(rows_n)
                Fn = sum(1 for j in range(1, n) if (j - 1 in Xn) != (j in Xn))
                if Fn > F0 - J_both:
                    guard_F_bound_fail += 1
                if Fn > F0 + 2 * s:
                    guard_F2s_fail += 1
                if idx == rng.randrange(6) or chosen_next is None:
                    # Pick a random cut with power sampling at 1/3 to advance
                    sp = {b for b in pows if rng.random() < 1.0 / 3.0}
                    up = {y for y in rows if lab[finv[y]] == lab[y] and lab[y] in sp}
                    chosen_next = induce(rows, f, obs, u_pair | up)
            EJ = J_sum / 6.0
            if EJ < (1.0 / 3.0) * (F_cur - 4 * s) - 1e-9:
                guard_EJ_fail += 1
            rows, f, obs = chosen_next
            step += 1

    return {
        "quaternary_single_cycle_n2_to_6": {
            "columns": sum(len(v) for v in q_cols.values()),
            "checks_6cut": q_checks,
            "ineq_fail": q_ineq_fail,
            "identity_fail": q_id_fail,
            "detached_gt1": q_det_fail,
            "itin_over_items": q_itin_over,
            "der_over_items": q_der_over,
        },
        "multicycle_ternary_n2_to_6": {
            "checks_6cut": mc_checks,
            "ineq_fail": mc_ineq_fail,
            "identity_fail": mc_id_fail,
            "detached_gt1": mc_det_fail,
        },
        "multiround_corpus_and_constructions": {
            "states": mr_states,
            "checks_6cut": mr_6cuts,
            "ineq_fail": mr_ineq_fail,
            "identity_fail": mr_id_fail,
            "detached_gt1": mr_det_fail,
            "itin_over_items": mr_itin_over,
            "der_over_items": mr_der_over,
            "guard_F_bound_fail": guard_F_bound_fail,
            "guard_F2s_fail": guard_F2s_fail,
            "guard_EJ_fail": guard_EJ_fail,
        },
    }


def main():
    report = {
        "claim_1_minimax": check_1_bbca_and_bca(),
        "claim_2_rotation_slow_execution": check_2_rotation_slow_execution(),
        "claims_3_and_4_ternary_exhaustive": check_3_and_4_ternary_exhaustive(),
        "claim_5_adversarial_stress": check_5_adversarial_stress(),
    }
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
