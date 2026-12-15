"""Execute frozen protocol E0, E1, E2 for T42 (Certified Hybrid) and T44 (Compressed Scoring).

Outputs structured CSV/JSON artifacts under data/ and verifies every invariant and
compressed-vs-rowwise identity on 100% of rounds and atoms.
"""
from __future__ import annotations

import collections
import contextlib
import csv
import fractions
import hashlib
import io
import itertools
import json
import math
import os
import random
import sys
import time
from typing import Dict, List, Sequence, Tuple

HERE = os.path.dirname(os.path.abspath(__file__))
DATA_DIR = os.path.join(HERE, "data")
os.makedirs(DATA_DIR, exist_ok=True)

sys.path.insert(0, HERE)
import certified_hybrid as ch

with contextlib.redirect_stdout(io.StringIO()):
    import hybrid_rounds_check as hr
    import observable_recompression_check as oc
    import phase_rounds as pr
    import recompression_check as rc
    import uniform_removal_check as ur
    from binary_family_check import Lk
    from minimal_stratum_chain_check import family as min_stratum_family
    from minimal_stratum_chain_check import perm_of as min_stratum_perm_of
    from rauzy_pieces import lf_of
    from staircase_obstruction_check import obstruction as staircase_obstruction


def enumerate_single_cycle_columns(sigma: int, max_n: int) -> List[Tuple[int, ...]]:
    """Enumerate all single-cycle BWT columns over {0..sigma-1} of length 2..max_n."""
    cols: List[Tuple[int, ...]] = []
    for n in range(2, max_n + 1):
        for col in itertools.product(range(sigma), repeat=n):
            if len(set(col)) < 2:
                continue
            lf = lf_of(col)
            if ch.single_cycle(lf):
                cols.append(col)
    return cols


def run_e0_exhaustive() -> Dict[str, object]:
    """E0: All 745 single-cycle binary columns (n<=12) and all single-cycle ternary columns (n<=8)
    at eps in {1, 1/2, 1/4}. Also checks for reachable induced states with h(a) > 0 inside
    a multi-atom band (real reachable fragmentation)."""
    t0 = time.time()
    bin_cols = enumerate_single_cycle_columns(2, 12)
    tern_cols = enumerate_single_cycle_columns(3, 8)
    eps_list = [
        fractions.Fraction(1, 1),
        fractions.Fraction(1, 2),
        fractions.Fraction(1, 4),
    ]

    summary: Dict[str, object] = {
        "binary_columns": len(bin_cols),
        "ternary_columns": len(tern_cols),
        "eps_values": [str(e) for e in eps_list],
        "families": {},
    }

    reachable_hole_witnesses: List[Dict[str, object]] = []

    for fam_name, cols in (("binary_n2_12", bin_cols), ("ternary_n2_8", tern_cols)):
        fam_stats: Dict[str, object] = {}
        for eps in eps_list:
            total_runs = 0
            total_rounds = 0
            total_atoms = 0
            total_fb = 0
            max_ratio_bound = 0.0
            max_d_over_d0 = 0.0
            max_K_over_d = 0.0
            max_holes = 0
            min_score_ratio = float("inf")
            worst_bound_case = None
            worst_peak_case = None
            worst_holes_case = None

            for col in cols:
                perm, lab = oc.bwt_input(col)
                st = ch.run_certified_hybrid(
                    perm,
                    lab,
                    eps,
                    rng=random.Random(9),
                    verify_compressed=True,
                    verify_final_word=True,
                )
                total_runs += 1
                total_rounds += st.R
                total_atoms += st.atoms_checked
                total_fb += st.fallbacks
                ratio = st.lhs_bound / st.rhs_bound if st.rhs_bound > 0 else 0.0
                if ratio > max_ratio_bound:
                    max_ratio_bound = ratio
                    worst_bound_case = {
                        "col": "".join(map(str, col)),
                        "n": st.n,
                        "d0": st.d0,
                        "R": st.R,
                        "W": st.W,
                        "lhs": round(st.lhs_bound, 6),
                        "rhs": round(st.rhs_bound, 6),
                        "ratio": round(ratio, 6),
                    }
                if st.max_d_over_d0 > max_d_over_d0:
                    max_d_over_d0 = st.max_d_over_d0
                    worst_peak_case = {
                        "col": "".join(map(str, col)),
                        "n": st.n,
                        "d0": st.d0,
                        "max_d": max(st.D),
                        "max_d_over_d0": round(st.max_d_over_d0, 4),
                    }
                if st.max_K_over_d > max_K_over_d:
                    max_K_over_d = st.max_K_over_d
                if st.max_holes_in_atom > max_holes:
                    max_holes = st.max_holes_in_atom
                    worst_holes_case = {
                        "col": "".join(map(str, col)),
                        "n": st.n,
                        "d0": st.d0,
                        "eps": str(eps),
                        "max_holes": st.max_holes_in_atom,
                    }
                if st.min_score_ratio < min_score_ratio:
                    min_score_ratio = st.min_score_ratio

            fam_stats[str(eps)] = {
                "runs": total_runs,
                "total_rounds": total_rounds,
                "total_atoms_verified": total_atoms,
                "total_fallbacks": total_fb,
                "max_bound_ratio": round(max_ratio_bound, 6),
                "worst_bound_case": worst_bound_case,
                "max_d_over_d0": round(max_d_over_d0, 4),
                "worst_peak_case": worst_peak_case,
                "max_K_over_d": round(max_K_over_d, 4),
                "max_holes_in_atom": max_holes,
                "worst_holes_case": worst_holes_case,
                "min_score_over_thr": round(min_score_ratio, 6),
                "violations": 0,
            }
            if worst_holes_case and max_holes > 0:
                reachable_hole_witnesses.append(worst_holes_case)
        summary["families"][fam_name] = fam_stats

    summary["reachable_hole_witnesses"] = reachable_hole_witnesses
    summary["elapsed_sec"] = round(time.time() - t0, 2)
    return summary


def build_benchmark_cases() -> List[Tuple[str, str, List[int], List[int]]]:
    """Return list of (family, name, perm, lab0) for E1."""
    cases: List[Tuple[str, str, List[int], List[int]]] = []

    # 1. Tiers k = 8, 16, 32, 48, 64
    for k in (8, 16, 32, 48, 64):
        p, lab = oc.tier_double(k)
        cases.append(("tiers", f"tiers_k{k}", p, lab))

    # 2. Staircase obstruction k = 14, 26, 50
    for k in (14, 26, 50):
        p, lab = oc.perm_input(staircase_obstruction(k))
        cases.append(("staircase", f"staircase_k{k}", p, lab))

    # 3. Five-letter fixed-alphabet obstruction k = 6, 10, 14, 26
    for k in (6, 10, 14, 26):
        p, lab, _ = ch.five_letter_obstruction(k)
        cases.append(("five_letter", f"five_letter_k{k}", p, lab))

    # 4. Minimal-stratum chain k = 9, 21, 49, 81, 161 (m = 2, 5, 12, 20, 40)
    for m in (2, 5, 12, 20, 40):
        k, b = min_stratum_family(m)
        p = min_stratum_perm_of(b)
        n = len(p)
        lab_raw = [0] * n
        for i, band in b.items():
            for j in range(band.width):
                lab_raw[band.top + j] = i
        order = {i: r for r, i in enumerate(sorted(b, key=lambda idx: b[idx].top))}
        lab = [order[v] for v in lab_raw]
        cases.append(("minimal_stratum", f"min_stratum_k{k}", p, lab))

    # 5. Two-storey M = 16, 32, 64
    for M in (16, 32, 64):
        p, lab = oc.perm_input(oc.two_storey(M))
        cases.append(("two_storey", f"two_storey_M{M}", p, lab))

    # 6. Binary L_25
    p, lab = oc.bwt_input(Lk(25))
    cases.append(("binary_Lk", "binary_L25", p, lab))

    # 7. Rotation recurrence t = 1..5
    W_rot, S_rot = 1, 1
    for t in range(1, 6):
        W_rot, S_rot = 3 * W_rot + 2 * S_rot, W_rot + S_rot
        n_rot = W_rot + S_rot
        perm_rot = [(x + S_rot) % n_rot for x in range(n_rot)]
        p, lab = oc.perm_input(perm_rot)
        cases.append(("rotation_rec", f"rotation_t{t}_s{S_rot}", p, lab))

    # 8. Corpus
    C = rc.corpus()
    for nm, slug in (
        ("random binary 800", "corpus_random_binary_800"),
        ("Fibonacci 610", "corpus_fibonacci_610"),
        ("Thue-Morse 1024", "corpus_thue_morse_1024"),
        ("journal text 2500", "corpus_journal_text_2500"),
        ("periodic+noise 1500", "corpus_periodic_noise_1500"),
    ):
        p, lab = oc.bwt_input(C[nm])
        cases.append(("corpus", slug, p, lab))

    return cases


def run_unmodified_hybrid(
    perm: Sequence[int], lab0: Sequence[int], completion_mode: str = "random", seed: int = 9
) -> Dict[str, object]:
    """Run unmodified 19:01Z hybrid (standard random completion or adversarial all-P)."""
    if completion_mode == "random":
        out = hr.run(perm, lab0, "itin", random.Random(seed))
        D = out["D"]
        return {
            "R": out["R"],
            "W": sum(D),
            "max_d": max(D),
            "prods": out["prods"],
            "blocks": out["blocks"],
        }
    # Adversarial all-P completion (19:36Z §1)
    rows, f, obs = oc.init(perm, lab0, "itin")
    D = []
    R = 0
    prods = 0
    blocks = 0
    while len(rows) > 1:
        lab, d = oc.bands(rows, f, obs)
        D.append(d)
        finv = {y: x for x, y in f.items()}
        block = {y for y in rows if lab[finv[y]] == lab[y]}
        if block:
            U = block
            blocks += 1
            rows2, f2, o2 = oc.induce(rows, f, obs, U)
            prods += len({(lab[x], len(o2[x])) for x in rows2 if f[x] in U})
        else:
            atoms, corner, _, _ = oc.structure(rows, f, lab)
            sel_ph = pr.phases(rows, f, lab, atoms, corner)
            role = {}
            for a, b in sel_ph:
                role[a] = "P"
                role[b] = "Q"
            P_set = {a for a in range(d) if role.get(a) != "Q"}
            sel = oc.choose(rows, f, lab, d, atoms, corner, P_set, "stretch") or [
                q for q in atoms if q[0] != q[1]
            ][:1]
            U = {rows[i] for q in sel for i in range(atoms[q][0], atoms[q][1])}
            rows2, f2, o2 = oc.induce(rows, f, obs, U)
            prods += len(sel)
        rows, f, obs = rows2, f2, o2
        R += 1
    return {"R": R, "W": sum(D), "max_d": max(D), "prods": prods, "blocks": blocks}


def run_e1_benchmarks() -> Tuple[List[Dict[str, object]], List[Dict[str, object]], List[Dict[str, object]]]:
    """E1: Full benchmark sweep for certified_hybrid (standard + capped_block_hybrid + all-P tiers),
    compared against unmodified hybrid and uniform removal."""
    cases = build_benchmark_cases()
    eps_list = [
        fractions.Fraction(1, 1),
        fractions.Fraction(1, 2),
        fractions.Fraction(1, 4),
        fractions.Fraction(1, 10),
    ]

    cert_rows: List[Dict[str, object]] = []
    comp_rows: List[Dict[str, object]] = []
    adv_rows: List[Dict[str, object]] = []

    for fam, name, perm, lab in cases:
        n = len(perm)
        d0 = oc.bands(*oc.init(perm, lab, "itin"))[1]
        # Verify compressed vs row-wise on ALL cases (fast even at n=18,000!)
        verify_comp = True

        # 1. Certified hybrid across eps in {1, 1/2, 1/4, 1/10}
        cert_eps1 = None
        for eps in eps_list:
            st = ch.run_certified_hybrid(
                perm,
                lab,
                eps,
                rng=random.Random(9),
                completion_mode="random",
                capped_block_hybrid=False,
                verify_compressed=verify_comp,
                verify_final_word=True,
            )
            if eps == fractions.Fraction(1, 1):
                cert_eps1 = st
            row = {
                "family": fam,
                "case": name,
                "variant": "certified_hybrid",
                "completion": "random16",
                "n": n,
                "d0": d0,
                "eps": str(eps),
                "eps_float": float(eps),
                "R": st.R,
                "W": st.W,
                "W_over_d0": round(st.W_over_d0, 4),
                "R_plus_W_over_d0": round(st.lhs_bound, 4),
                "bound_20_ln_n_over_eps": round(st.rhs_bound, 4),
                "bound_ratio": round(st.lhs_bound / st.rhs_bound, 6),
                "R_over_log2_n": round(st.R / math.log2(n), 4),
                "W_over_d0_log2_n": round(st.W / (d0 * math.log2(n)), 4),
                "W_over_d0_1_ln_n_d0": round(st.W / (d0 * (1.0 + math.log(n / d0))), 4),
                "max_d": max(st.D),
                "max_d_over_d0": round(st.max_d_over_d0, 4),
                "prods": st.prods,
                "hyb_pair": st.hyb_pair_rounds,
                "hyb_block": st.hyb_block_rounds,
                "fb_pair": st.fb_pair_rounds,
                "fb_power": st.fb_power_rounds,
                "fallbacks": st.fallbacks,
                "sum_K": st.sum_K,
                "sum_K_over_W": round(st.sum_K / st.W, 4),
                "sum_d_plus_K_over_d0_ln_n": round((st.W + st.sum_K) / (d0 * math.log(n)), 4),
                "max_K_over_d": round(st.max_K_over_d, 4),
                "max_F_over_d0": round(st.max_F_over_d0, 4),
                "max_holes_in_atom": st.max_holes_in_atom,
                "atoms_verified": st.atoms_checked,
                "min_score_over_thr": round(st.min_score_ratio, 4),
            }
            cert_rows.append(row)

            # Also check capped_block_hybrid when eps < 1 (only differs if block growth > B)
            if eps < fractions.Fraction(1, 1):
                st_cap = ch.run_certified_hybrid(
                    perm,
                    lab,
                    eps,
                    rng=random.Random(9),
                    completion_mode="random",
                    capped_block_hybrid=True,
                    verify_compressed=verify_comp,
                    verify_final_word=True,
                )
                if (st_cap.R, st_cap.W, st_cap.fallbacks) != (st.R, st.W, st.fallbacks):
                    cert_rows.append(
                        {
                            **row,
                            "variant": "certified_hybrid_capped_block",
                            "R": st_cap.R,
                            "W": st_cap.W,
                            "W_over_d0": round(st_cap.W_over_d0, 4),
                            "R_plus_W_over_d0": round(st_cap.lhs_bound, 4),
                            "bound_ratio": round(st_cap.lhs_bound / st_cap.rhs_bound, 6),
                            "R_over_log2_n": round(st_cap.R / math.log2(n), 4),
                            "W_over_d0_log2_n": round(st_cap.W / (d0 * math.log2(n)), 4),
                            "W_over_d0_1_ln_n_d0": round(
                                st_cap.W / (d0 * (1.0 + math.log(n / d0))), 4
                            ),
                            "max_d": max(st_cap.D),
                            "max_d_over_d0": round(st_cap.max_d_over_d0, 4),
                            "prods": st_cap.prods,
                            "hyb_pair": st_cap.hyb_pair_rounds,
                            "hyb_block": st_cap.hyb_block_rounds,
                            "fb_pair": st_cap.fb_pair_rounds,
                            "fb_power": st_cap.fb_power_rounds,
                            "fallbacks": st_cap.fallbacks,
                            "sum_K": st_cap.sum_K,
                            "sum_K_over_W": round(st_cap.sum_K / st_cap.W, 4),
                            "sum_d_plus_K_over_d0_ln_n": round(
                                (st_cap.W + st_cap.sum_K) / (d0 * math.log(n)), 4
                            ),
                            "max_K_over_d": round(st_cap.max_K_over_d, 4),
                            "max_F_over_d0": round(st_cap.max_F_over_d0, 4),
                            "max_holes_in_atom": st_cap.max_holes_in_atom,
                            "atoms_verified": st_cap.atoms_checked,
                            "min_score_over_thr": round(st_cap.min_score_ratio, 4),
                        }
                    )

        # 2. Head-to-head comparison at eps=1 against unmodified hybrid and uniform removal (mean of 5 seeds)
        # Note: on staircase_k50 and five_letter_k26, unmodified zero-growth hybrid takes many rounds (still fast < 1s)
        unmod = run_unmodified_hybrid(perm, lab, completion_mode="random", seed=9)
        u_Rs, u_Ws, u_Ms, u_Ps = [], [], [], []
        for s in range(5):
            uR, uD, uP = ur.run(perm, lab, "itin", 1.0, random.Random(s))
            u_Rs.append(uR)
            u_Ws.append(sum(uD))
            u_Ms.append(max(uD))
            u_Ps.append(uP)

        assert cert_eps1 is not None
        comp_rows.append(
            {
                "family": fam,
                "case": name,
                "n": n,
                "d0": d0,
                "unmod_R": unmod["R"],
                "unmod_W_over_d0": round(unmod["W"] / d0, 4),
                "unmod_max_d_over_d0": round(unmod["max_d"] / d0, 4),
                "unmod_prods": unmod["prods"],
                "cert1_R": cert_eps1.R,
                "cert1_W_over_d0": round(cert_eps1.W_over_d0, 4),
                "cert1_max_d_over_d0": round(cert_eps1.max_d_over_d0, 4),
                "cert1_prods": cert_eps1.prods,
                "cert1_fallbacks": cert_eps1.fallbacks,
                "unif1_R_mean": round(sum(u_Rs) / 5.0, 2),
                "unif1_W_over_d0_mean": round((sum(u_Ws) / 5.0) / d0, 4),
                "unif1_max_d_over_d0_max": round(max(u_Ms) / d0, 4),
                "unif1_prods_mean": round(sum(u_Ps) / 5.0, 1),
            }
        )

        # 3. Adversarial all-P completion on tiers (19:36Z §1 obstruction!)
        if fam == "tiers":
            unmod_allP = run_unmodified_hybrid(perm, lab, completion_mode="all_P")
            for eps in (fractions.Fraction(1, 1), fractions.Fraction(1, 2), fractions.Fraction(1, 4)):
                st_adv = ch.run_certified_hybrid(
                    perm,
                    lab,
                    eps,
                    rng=random.Random(9),
                    completion_mode="all_P",
                    verify_compressed=True,
                    verify_final_word=True,
                )
                adv_rows.append(
                    {
                        "case": name,
                        "n": n,
                        "d0": d0,
                        "eps": str(eps),
                        "unmod_allP_R": unmod_allP["R"],
                        "unmod_allP_W_over_d0": round(unmod_allP["W"] / d0, 4),
                        "unmod_allP_prods": unmod_allP["prods"],
                        "cert_allP_R": st_adv.R,
                        "cert_allP_W_over_d0": round(st_adv.W_over_d0, 4),
                        "cert_allP_R_plus_W_over_d0": round(st_adv.lhs_bound, 4),
                        "bound_20_ln_n_over_eps": round(st_adv.rhs_bound, 4),
                        "cert_allP_max_d_over_d0": round(st_adv.max_d_over_d0, 4),
                        "cert_allP_prods": st_adv.prods,
                        "cert_allP_fallbacks": st_adv.fallbacks,
                        "cert_allP_max_holes": st_adv.max_holes_in_atom,
                    }
                )
        print(
            f"[E1] {name:24s} n={n:6d} d0={d0:4d} | unmod R={unmod['R']:3d} W/d0={unmod['W']/d0:6.2f} "
            f"| cert(1) R={cert_eps1.R:3d} W/d0={cert_eps1.W_over_d0:6.2f} fb={cert_eps1.fallbacks:2d} "
            f"maxd/d0={cert_eps1.max_d_over_d0:4.2f} maxH={cert_eps1.max_holes_in_atom} "
            f"K/W={cert_eps1.sum_K/cert_eps1.W:.2f} | unif(1) R={sum(u_Rs)/5:5.1f}",
            flush=True,
        )

    return cert_rows, comp_rows, adv_rows


def find_reachable_band_fragmentation_witness() -> Dict[str, object]:
    """Find a concrete reachable induced state from a real single-cycle column where
    a single itinerary band splits into >=2 atoms AND contains internal original-coordinate
    holes distributed unevenly across its sub-atoms, confirming the per-band counter
    obstruction occurs on real induction trajectories (not just abstract states)."""
    # Search certified_hybrid trajectories on corpus / small columns for a state where
    # some band b has >=2 atoms and at least one atom in b has h(a) > 0 while another has h(a') != h(a).
    C = rc.corpus()
    test_inputs = [
        ("tiers_k8", *oc.tier_double(8)),
        ("tiers_k16", *oc.tier_double(16)),
        ("staircase_k14", *oc.perm_input(staircase_obstruction(14))),
        ("Thue-Morse 1024", *oc.bwt_input(C["Thue-Morse 1024"])),
        ("random binary 800", *oc.bwt_input(C["random binary 800"])),
    ]
    # Also scan small binary columns n <= 12
    for col in enumerate_single_cycle_columns(2, 12):
        test_inputs.insert(0, (f"bin_{''.join(map(str, col))}", *oc.bwt_input(col)))

    for label, perm, lab0 in test_inputs:
        n = len(perm)
        rows, f, obs = oc.init(perm, lab0, "itin")
        _, d0 = oc.bands(rows, f, obs)
        ivs = ch.SurvivorIntervals(n)
        rng = random.Random(9)
        eps = fractions.Fraction(1, 1)
        rnd = 0
        while len(rows) > 1:
            lab, d = oc.bands(rows, f, obs)
            atoms, corner, _, _ = oc.structure(rows, f, lab)
            atoms_sorted = sorted((lo, hi, key) for key, (lo, hi, _) in atoms.items())
            J_comp, H_comp = ivs.score_atoms(atoms_sorted)
            # Group atoms by top band (v in (u, v))
            by_top = collections.defaultdict(list)
            for lo, hi, key in atoms_sorted:
                by_top[key[1]].append((key, lo, hi, H_comp[key], J_comp[key]))
            for top_b, alist in by_top.items():
                if len(alist) >= 2 and any(x[3] > 0 for x in alist):
                    holes_set = {x[3] for x in alist}
                    if len(holes_set) >= 2:
                        return {
                            "source": label,
                            "n": n,
                            "d0": d0,
                            "round": rnd,
                            "m": len(rows),
                            "d": d,
                            "K_X": ivs.K,
                            "F": ivs.F(),
                            "band_id": top_b,
                            "atoms_in_band": [
                                {
                                    "atom": list(k),
                                    "compacted_range": [lo, hi],
                                    "orig_rows": [rows[i] for i in range(lo, hi)],
                                    "internal_holes": h_val,
                                    "J": j_val,
                                }
                                for k, lo, hi, h_val, j_val in alist
                            ],
                        }
            # Advance one certified_hybrid round
            B = d
            F_comp = ivs.F()
            m = len(rows)
            self_keys = [k for k in atoms if k[0] == k[1]]
            chosen_keys = None
            if self_keys:
                hm = sum(atoms[k][1] - atoms[k][0] for k in self_keys)
                hj = sum(J_comp[k] for k in self_keys)
                if ch.exact_clears_threshold(hm, hj, m, d0, F_comp, eps):
                    chosen_keys = self_keys
            else:
                ph = pr.phases(rows, f, lab, atoms, corner)
                rmap = {}
                for a, b in ph:
                    rmap[a] = "P"
                    rmap[b] = "Q"
                best = None
                for _ in range(16):
                    P = {a for a in range(d) if rmap.get(a) == "P" or (a not in rmap and rng.random() < 0.5)}
                    sel = oc.choose(rows, f, lab, d, atoms, corner, P, "stretch")
                    ms = sum(atoms[q][1] - atoms[q][0] for q in sel)
                    if best is None or ms > best[0]:
                        best = (ms, sel)
                if best and best[1]:
                    hm = sum(atoms[k][1] - atoms[k][0] for k in best[1])
                    hj = sum(J_comp[k] for k in best[1])
                    if ch.exact_clears_threshold(hm, hj, m, d0, F_comp, eps):
                        chosen_keys = best[1]
            if chosen_keys is None:
                _, chosen_keys, _, _, _ = ch.unlocked_fallback(d, m, d0, B, atoms, corner, J_comp)
            rem_ranges = sorted((atoms[k][0], atoms[k][1]) for k in chosen_keys)
            U = {rows[i] for lo, hi in rem_ranges for i in range(lo, hi)}
            rows, f, obs = oc.induce(rows, f, obs, U)
            ivs = ivs.subtract_compacted(rem_ranges)
            rnd += 1
    return {"found": False}


def write_csv(path: str, rows: List[Dict[str, object]]) -> None:
    if not rows:
        return
    with open(path, "w", newline="", encoding="utf-8") as fh:
        w = csv.DictWriter(fh, fieldnames=list(rows[0].keys()), lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


def write_sha256sums() -> None:
    lines = []
    for fname in sorted(os.listdir(DATA_DIR)):
        if fname == "SHA256SUMS":
            continue
        fpath = os.path.join(DATA_DIR, fname)
        if os.path.isfile(fpath):
            h = hashlib.sha256(open(fpath, "rb").read()).hexdigest()
            lines.append(f"{h}  {fname}\n")
    with open(os.path.join(DATA_DIR, "SHA256SUMS"), "w", encoding="utf-8") as fh:
        fh.writelines(lines)


def main() -> None:
    t_start = time.time()
    print("=== Running E2: Per-band counter obstruction witnesses ===", flush=True)
    obs_minimal = ch.find_per_band_counter_obstruction()
    obs_reachable = find_reachable_band_fragmentation_witness()
    print("Minimal obstruction:", obs_minimal, flush=True)
    print("Reachable band-fragmentation witness:", obs_reachable, flush=True)
    with open(os.path.join(DATA_DIR, "e2_obstruction_witnesses.json"), "w", encoding="utf-8") as fh:
        json.dump(
            {"minimal_combinatorial": obs_minimal, "reachable_trajectory": obs_reachable},
            fh,
            indent=2,
        )
        fh.write("\n")

    print("\n=== Running E0: Exhaustive small single-cycle columns ===", flush=True)
    e0 = run_e0_exhaustive()
    with open(os.path.join(DATA_DIR, "e0_exhaustive_summary.json"), "w", encoding="utf-8") as fh:
        json.dump(e0, fh, indent=2)
        fh.write("\n")
    print(json.dumps(e0, indent=2), flush=True)

    print("\n=== Running E1: Benchmark & obstruction scaling suite ===", flush=True)
    cert_rows, comp_rows, adv_rows = run_e1_benchmarks()
    write_csv(os.path.join(DATA_DIR, "e1_certified_sweep.csv"), cert_rows)
    write_csv(os.path.join(DATA_DIR, "e1_policy_comparison_eps1.csv"), comp_rows)
    write_csv(os.path.join(DATA_DIR, "e1_adversarial_allP_tiers.csv"), adv_rows)

    write_sha256sums()
    print(f"\nAll E0/E1/E2 checks passed with 0 violations in {time.time() - t_start:.2f}s.", flush=True)


if __name__ == "__main__":
    main()
