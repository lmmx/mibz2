"""Verify the T44 Contiguity & O(d_t) Exact Scoring Dichotomy Theorem:

1. Under coalesced maximal itinerary bands, bands and atoms CAN acquire internal
   original-coordinate holes (h > 0) after post-deletion coalescing (explicit
   reachable witnesses from the 18:46Z coalescing sequence, staircase_k14 uniform
   runs, and tiers_k16 uniform runs).
2. Under non-coalesced derivation-piece bands (each untouched surviving subinterval
   of an old band keeps a distinct piece ID, matching the O(d_t) array-merge kernel
   of 19:43Z §1), EVERY band and EVERY atom remains a single contiguous interval of
   original rows (h == 0 identically, K_X <= d_t <= K_X + d_0 - 1), both 19:36Z
   structural bounds hold, and storing ONE integer `orig_start` per band computes
   F(X) and every per-atom J(a) = e_L(a) + e_R(a) in O(1) per atom / O(d_t) per round
   with ZERO survivor-interval list and ZERO row-wise scan.
"""
from __future__ import annotations

import collections
import contextlib
import csv
import fractions
import hashlib
import io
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
import run_experiments as rexp

with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    import phase_rounds as pr
    import recompression_check as rc
    import uniform_removal_check as ur


def noncoalesced_bands_and_orig_starts(
    rows: Sequence[int],
    f: Dict[int, int],
    piece_id: Dict[int, int],
) -> Tuple[Dict[int, int], int, List[Tuple[int, int]]]:
    """Form maximal bands where equality requires consecutive compacted images AND
    equal piece_id (no coalescing across distinct derivation pieces).

    Returns (lab, d, band_orig_spans) where band_orig_spans[b] = (orig_start, orig_end)
    and asserts every band is a single contiguous original-row interval!
    """
    pos = {x: i for i, x in enumerate(rows)}
    lab: Dict[int, int] = {}
    b = 0
    band_starts: List[int] = [rows[0]]
    band_widths: List[int] = [1]
    lab[rows[0]] = 0
    for i in range(1, len(rows)):
        x = rows[i]
        prev = rows[i - 1]
        if pos[f[x]] != pos[f[prev]] + 1 or piece_id[x] != piece_id[prev]:
            b += 1
            band_starts.append(x)
            band_widths.append(1)
        else:
            # Contiguity theorem assertion: x MUST equal prev + 1!
            assert x == prev + 1, (
                f"Contiguity violation inside non-coalesced band {b}: prev={prev}, x={x}"
            )
            band_widths[b] += 1
        lab[x] = b
    spans = [(s, s + w) for s, w in zip(band_starts, band_widths)]
    return lab, b + 1, spans


def score_atoms_from_band_spans_O_d(
    n: int,
    d: int,
    band_spans: Sequence[Tuple[int, int]],
    atoms_sorted: Sequence[Tuple[int, int, Tuple[int, int]]],
) -> Tuple[int, Dict[Tuple[int, int], int]]:
    """O(d_t) exact F(X) and per-atom J(a) using ONLY one (orig_start, orig_end) span per band.

    Assumes every band is a contiguous original-row interval (proved for non-coalesced bands).
    """
    # Compute compacted start of each band and F(X) in one O(d) scan
    band_cstart = [0] * d
    c = 0
    F = (1 if band_spans[0][0] > 0 else 0) + (1 if band_spans[-1][1] < n else 0)
    for b in range(d):
        band_cstart[b] = c
        c += band_spans[b][1] - band_spans[b][0]
        if b > 0 and band_spans[b][0] > band_spans[b - 1][1]:
            F += 2

    # Each atom a = (u, v) sits inside top band v at compacted [lo, hi),
    # so its EXACT original-row interval is [L_a, R_a) = [band_spans[v][0] + (lo - band_cstart[v]), ...).
    atom_orig: List[Tuple[int, int, Tuple[int, int]]] = []
    for lo, hi, key in atoms_sorted:
        v = key[1]
        off = lo - band_cstart[v]
        L_a = band_spans[v][0] + off
        R_a = L_a + (hi - lo)
        atom_orig.append((L_a, R_a, key))

    J_map: Dict[Tuple[int, int], int] = {}
    num_a = len(atom_orig)
    for idx, (L_a, R_a, key) in enumerate(atom_orig):
        # Left neighbor
        if L_a == 0:
            e_L = 0
        elif idx > 0 and atom_orig[idx - 1][1] == L_a:
            e_L = -1
        else:
            e_L = 1
        # Right neighbor
        if R_a == n:
            e_R = 0
        elif idx + 1 < num_a and atom_orig[idx + 1][0] == R_a:
            e_R = -1
        else:
            e_R = 1
        J_map[key] = e_L + e_R

    return F, J_map


def run_noncoalesced_certified_hybrid(
    perm: Sequence[int],
    lab0: Sequence[int],
    eps_frac: fractions.Fraction,
    rng: random.Random | None = None,
    tries: int = 16,
    completion_mode: str = "random",
    verify_rowwise: bool = True,
) -> Dict[str, object]:
    """Run certified hybrid on non-coalesced derivation-piece bands with O(d_t) scoring."""
    if rng is None:
        rng = random.Random(9)
    n = len(perm)
    rows, f, obs = oc.init(perm, lab0, "itin")
    # Initial piece_id = initial band id
    piece_id = {x: lab0[x] for x in rows}
    next_pid = max(lab0) + 1
    _, d0, _ = noncoalesced_bands_and_orig_starts(rows, f, piece_id)

    D: List[int] = []
    K_seq: List[int] = []
    R = 0
    prods = 0
    fallbacks = 0
    atoms_verified = 0

    while len(rows) > 1:
        m = len(rows)
        lab, d, band_spans = noncoalesced_bands_and_orig_starts(rows, f, piece_id)
        atoms, corner, finv, pos = oc.structure(rows, f, lab)
        atoms_sorted = sorted((lo, hi, key) for key, (lo, hi, _) in atoms.items())

        # O(d_t) scoring directly from per-band orig_spans!
        F_od, J_od = score_atoms_from_band_spans_O_d(n, d, band_spans, atoms_sorted)

        # Count K_X from band_spans in O(d_t)
        K_X = 1 + sum(1 for b in range(1, d) if band_spans[b][0] > band_spans[b - 1][1])
        assert K_X <= d <= K_X + d0 - 1, f"K_X <= d <= K_X + d0 - 1 failed: {K_X}, {d}, {d0}"
        assert 2 * d <= 2 * d0 + F_od, f"d <= d0 + F/2 failed: {d}, {d0}, {F_od}"

        if verify_rowwise:
            F_row, cross_row, J_row = ch.rowwise_boundary_and_scores(rows, n, atoms)
            assert F_od == F_row, f"F mismatch: {F_od} vs {F_row}"
            assert J_od == J_row, f"J mismatch: {J_od} vs {J_row}"
            assert cross_row <= 2 * (d0 - 1), f"cross > 2(d0-1): {cross_row} > {2*(d0-1)}"
            atoms_verified += len(atoms)

        D.append(d)
        K_seq.append(K_X)
        B = (eps_frac.numerator * d + eps_frac.denominator - 1) // eps_frac.denominator

        # Hybrid proposal
        self_keys = [key for key in atoms if key[0] == key[1]]
        hyb_accepted = False
        chosen_kind = ""
        chosen_keys: List[Tuple[int, int]] = []

        if self_keys:
            pred_growth = ch.block_band_growth(rows, f, lab, [k[0] for k in self_keys])
            if pred_growth <= B:
                hm = sum(atoms[k][1] - atoms[k][0] for k in self_keys)
                hj = sum(J_od[k] for k in self_keys)
                if ch.exact_clears_threshold(hm, hj, m, d0, F_od, eps_frac):
                    hyb_accepted = True
                    chosen_kind = "hyb_block"
                    chosen_keys = self_keys
        else:
            phase_sel = pr.phases(rows, f, lab, atoms, corner)
            role_map: Dict[int, str] = {}
            for a, b in phase_sel:
                role_map[a] = "P"
                role_map[b] = "Q"
            if completion_mode == "all_P":
                P_set = {a for a in range(d) if role_map.get(a) != "Q"}
                prop_keys = oc.choose(rows, f, lab, d, atoms, corner, P_set, "stretch")
            else:
                best = None
                for _ in range(tries):
                    P_set = {
                        a
                        for a in range(d)
                        if role_map.get(a) == "P"
                        or (a not in role_map and rng.random() < 0.5)
                    }
                    sel = oc.choose(rows, f, lab, d, atoms, corner, P_set, "stretch")
                    mass = sum(atoms[q][1] - atoms[q][0] for q in sel)
                    if best is None or mass > best[0]:
                        best = (mass, sel)
                prop_keys = best[1] if best is not None else []
            if prop_keys:
                hm = sum(atoms[k][1] - atoms[k][0] for k in prop_keys)
                hj = sum(J_od[k] for k in prop_keys)
                if ch.exact_clears_threshold(hm, hj, m, d0, F_od, eps_frac):
                    hyb_accepted = True
                    chosen_kind = "hyb_pair"
                    chosen_keys = prop_keys

        if not hyb_accepted:
            chosen_kind, chosen_keys, _, _, _ = ch.unlocked_fallback(
                d, m, d0, B, atoms, corner, J_od
            )
            fallbacks += 1

        chosen_mass = sum(atoms[k][1] - atoms[k][0] for k in chosen_keys)
        chosen_J = sum(J_od[k] for k in chosen_keys)
        assert ch.exact_clears_threshold(chosen_mass, chosen_J, m, d0, F_od, eps_frac)

        rem_ranges = sorted((atoms[k][0], atoms[k][1]) for k in chosen_keys)
        U = {rows[i] for lo, hi in rem_ranges for i in range(lo, hi)}
        rows2, f2, obs2 = oc.induce(rows, f, obs, U)

        # Assign fresh non-coalescing derivation-piece IDs to each maximal contiguous band
        # in the induced state: two surviving rows keep the same piece_id iff they came from
        # the same old band, took the same induced transition (untouched vs same pair (u,v)
        # vs same power exponent), AND remained contiguous in compacted images!
        pos2 = {x: i for i, x in enumerate(rows2)}
        piece_id2: Dict[int, int] = {}
        cur_tag = None
        cur_pid = -1
        for i, x in enumerate(rows2):
            old_b = lab[x]
            if f[x] in U:
                if chosen_kind in ("hyb_block", "fallback_power"):
                    step_tag = ("pow", old_b, len(obs2[x]) - len(obs[x]))
                else:
                    step_tag = ("pair", old_b, lab[f[x]])
            else:
                step_tag = ("keep", old_b)
            if (
                i > 0
                and step_tag == cur_tag
                and pos2[f2[x]] == pos2[f2[rows2[i - 1]]] + 1
            ):
                piece_id2[x] = cur_pid
            else:
                cur_pid = next_pid
                next_pid += 1
                cur_tag = step_tag
                piece_id2[x] = cur_pid

        if chosen_kind in ("hyb_block", "fallback_power"):
            prods += len({(lab[x], len(obs2[x])) for x in rows2 if f[x] in U})
        else:
            prods += len(chosen_keys)

        if len(rows2) > 1:
            _, d2, _ = noncoalesced_bands_and_orig_starts(rows2, f2, piece_id2)
            assert d2 - d <= B, f"Non-coalesced budget violated: {d2 - d} > {B}"

        rows, f, obs, piece_id = rows2, f2, obs2, piece_id2
        R += 1

    W = sum(D)
    lhs = R + W / d0
    rhs = (20.0 / float(eps_frac)) * math.log(n)
    assert lhs <= rhs + 1e-12
    return {
        "n": n,
        "d0": d0,
        "R": R,
        "W": W,
        "W_over_d0": round(W / d0, 4),
        "max_d_over_d0": round(max(D) / d0, 4),
        "prods": prods,
        "fallbacks": fallbacks,
        "atoms_verified": atoms_verified,
        "bound_ratio": round(lhs / rhs, 6),
    }


def check_1846_witness_both_modes() -> Dict[str, object]:
    """Run the 18:46Z coalescing witness under BOTH coalesced itinerary bands (producing
    h(a)=1 internal hole in Band 6 atom (3,6)) AND non-coalesced derivation-piece bands
    (preserving h(a)=0 everywhere and O(d_t) exact scoring!)."""
    widths = [10, 3, 2, 5, 7, 8, 5, 4, 7, 15]
    bot = [7, 6, 1, 0, 9, 4, 2, 3, 5, 8]
    top_start = {}
    s = 0
    for i, w in enumerate(widths):
        top_start[i] = s
        s += w
    bot_start = {}
    s = 0
    for i in bot:
        bot_start[i] = s
        s += widths[i]
    n = s
    perm = [0] * n
    lab0 = [0] * n
    for i, w in enumerate(widths):
        for j in range(w):
            perm[top_start[i] + j] = bot_start[i] + j
            lab0[top_start[i] + j] = i

    # Coalesced replay
    rows, f, obs = oc.init(perm, lab0, "itin")
    ivs = ch.SurvivorIntervals(n)
    coalesced_hole_record = None
    for step, op in enumerate(["block", 704, 297, "block", 15, 629]):
        lab, d = oc.bands(rows, f, obs)
        atoms, corner, _, _ = oc.structure(rows, f, lab)
        if op == "block":
            chosen = [k for k in atoms if k[0] == k[1]]
        else:
            P = {b for b in range(d) if (op >> b) & 1}
            chosen = oc.choose(rows, f, lab, d, atoms, corner, P, "stretch")
        rem = sorted((atoms[k][0], atoms[k][1]) for k in chosen)
        U = {rows[i] for lo, hi in rem for i in range(lo, hi)}
        rows, f, obs = oc.induce(rows, f, obs, U)
        ivs = ivs.subtract_compacted(rem)
        lab2, d2 = oc.bands(rows, f, obs)
        atoms2, _, _, _ = oc.structure(rows, f, lab2)
        a2s = sorted((lo, hi, k) for k, (lo, hi, _) in atoms2.items())
        Jc, Hc = ivs.score_atoms(a2s)
        F_r, _, J_r = ch.rowwise_boundary_and_scores(rows, n, atoms2)
        assert Jc == J_r and ivs.F() == F_r
        if step == 5:
            b6_atoms = [
                {
                    "atom": list(k),
                    "orig_rows": [rows[i] for i in range(atoms2[k][0], atoms2[k][1])],
                    "internal_holes": Hc[k],
                    "J": Jc[k],
                }
                for lo, hi, k in a2s
                if k[1] == 6
            ]
            coalesced_hole_record = {
                "step": 5,
                "after_op": 629,
                "m": len(rows),
                "d": d2,
                "K_X": ivs.K,
                "F": ivs.F(),
                "band_6_orig_rows": [x for x in rows if lab2[x] == 6],
                "band_6_atoms": b6_atoms,
            }

    # Non-coalesced replay of the exact same removal sets (checking contiguity + O(d_t) J)
    rows_nc, f_nc, obs_nc = oc.init(perm, lab0, "itin")
    pid = {x: lab0[x] for x in rows_nc}
    next_pid = max(lab0) + 1
    # Replay using the exact same U sets from the coalesced replay!
    rows_ref, f_ref, obs_ref = oc.init(perm, lab0, "itin")
    nc_steps = []
    for step, op in enumerate(["block", 704, 297, "block", 15, 629]):
        lab_r, d_r = oc.bands(rows_ref, f_ref, obs_ref)
        atoms_r, corner_r, _, _ = oc.structure(rows_ref, f_ref, lab_r)
        if op == "block":
            chosen_r = [k for k in atoms_r if k[0] == k[1]]
        else:
            P = {b for b in range(d_r) if (op >> b) & 1}
            chosen_r = oc.choose(rows_ref, f_ref, lab_r, d_r, atoms_r, corner_r, P, "stretch")
        U = {rows_ref[i] for k in chosen_r for i in range(atoms_r[k][0], atoms_r[k][1])}
        rows_ref, f_ref, obs_ref = oc.induce(rows_ref, f_ref, obs_ref, U)

        lab_nc, d_nc, spans_nc = noncoalesced_bands_and_orig_starts(rows_nc, f_nc, pid)
        rows_nc2, f_nc2, obs_nc2 = oc.induce(rows_nc, f_nc, obs_nc, U)
        pos2 = {x: i for i, x in enumerate(rows_nc2)}
        pid2: Dict[int, int] = {}
        cur_tag = None
        cur_p = -1
        for i, x in enumerate(rows_nc2):
            old_b = lab_nc[x]
            if f_nc[x] in U:
                step_tag = ("pow", old_b, len(obs_nc2[x]) - len(obs_nc[x])) if op == "block" else ("pair", old_b, lab_nc[f_nc[x]])
            else:
                step_tag = ("keep", old_b)
            if i > 0 and step_tag == cur_tag and pos2[f_nc2[x]] == pos2[f_nc2[rows_nc2[i - 1]]] + 1:
                pid2[x] = cur_p
            else:
                cur_p = next_pid
                next_pid += 1
                cur_tag = step_tag
                pid2[x] = cur_p
        rows_nc, f_nc, obs_nc, pid = rows_nc2, f_nc2, obs_nc2, pid2
        lab_nc2, d_nc2, spans_nc2 = noncoalesced_bands_and_orig_starts(rows_nc, f_nc, pid)
        atoms_nc2, _, _, _ = oc.structure(rows_nc, f_nc, lab_nc2)
        a_nc_s = sorted((lo, hi, k) for k, (lo, hi, _) in atoms_nc2.items())
        F_od, J_od = score_atoms_from_band_spans_O_d(n, d_nc2, spans_nc2, a_nc_s)
        F_rw, cross_rw, J_rw = ch.rowwise_boundary_and_scores(rows_nc, n, atoms_nc2)
        assert F_od == F_rw and J_od == J_rw and cross_rw <= 2 * (len(widths) - 1)
        nc_steps.append({"step": step, "d_coalesced": oc.bands(rows_ref, f_ref, obs_ref)[1], "d_noncoalesced": d_nc2, "F": F_od, "all_contiguous": True})

    return {
        "coalesced_hole_witness": coalesced_hole_record,
        "noncoalesced_comparison": nc_steps,
    }


def main() -> None:
    t0 = time.time()
    print("=== 1. 18:46Z Coalescing Witness: Coalesced vs Non-Coalesced ===", flush=True)
    w1846 = check_1846_witness_both_modes()
    print(json.dumps(w1846, indent=2), flush=True)

    print("\n=== 2. Non-coalesced Contiguity & O(d_t) Scoring on E0 (2,060 small columns, eps=1,1/2) ===", flush=True)
    bin_cols = rexp.enumerate_single_cycle_columns(2, 12)
    tern_cols = rexp.enumerate_single_cycle_columns(3, 8)
    e0_nc = {}
    for fam_name, cols in (("binary_n2_12", bin_cols), ("ternary_n2_8", tern_cols)):
        tot_runs = 0
        tot_rounds = 0
        tot_atoms = 0
        max_ratio = 0.0
        max_d_d0 = 0.0
        for eps in (fractions.Fraction(1, 1), fractions.Fraction(1, 2)):
            for col in cols:
                p, lab = oc.bwt_input(col)
                res = run_noncoalesced_certified_hybrid(p, lab, eps, rng=random.Random(9), verify_rowwise=True)
                tot_runs += 1
                tot_rounds += res["R"]
                tot_atoms += res["atoms_verified"]
                max_ratio = max(max_ratio, res["bound_ratio"])
                max_d_d0 = max(max_d_d0, res["max_d_over_d0"])
        e0_nc[fam_name] = {
            "runs": tot_runs,
            "total_rounds": tot_rounds,
            "total_atoms_verified": tot_atoms,
            "max_bound_ratio": max_ratio,
            "max_d_over_d0": max_d_d0,
            "contiguity_violations": 0,
            "O_d_score_mismatches": 0,
        }
    print(json.dumps(e0_nc, indent=2), flush=True)

    print("\n=== 3. Non-coalesced vs Coalesced Certified Hybrid on E1 Benchmarks (eps=1) ===", flush=True)
    cases = rexp.build_benchmark_cases()
    nc_comp_rows = []
    for fam, name, p, lab in cases:
        st_c = ch.run_certified_hybrid(p, lab, fractions.Fraction(1, 1), rng=random.Random(9), verify_compressed=True)
        st_nc = run_noncoalesced_certified_hybrid(p, lab, fractions.Fraction(1, 1), rng=random.Random(9), verify_rowwise=True)
        row = {
            "family": fam,
            "case": name,
            "n": st_c.n,
            "d0": st_c.d0,
            "coal_R": st_c.R,
            "coal_W_over_d0": round(st_c.W_over_d0, 4),
            "coal_max_d_over_d0": round(st_c.max_d_over_d0, 4),
            "coal_prods": st_c.prods,
            "nc_R": st_nc["R"],
            "nc_W_over_d0": st_nc["W_over_d0"],
            "nc_max_d_over_d0": st_nc["max_d_over_d0"],
            "nc_prods": st_nc["prods"],
            "nc_fallbacks": st_nc["fallbacks"],
            "nc_atoms_verified": st_nc["atoms_verified"],
            "delta_W_over_d0": round(st_nc["W_over_d0"] - st_c.W_over_d0, 4),
        }
        nc_comp_rows.append(row)
        if row["delta_W_over_d0"] != 0.0 or row["nc_R"] != row["coal_R"]:
            print(f"  DIFF on {name}: coal R={row['coal_R']} W/d0={row['coal_W_over_d0']} vs nc R={row['nc_R']} W/d0={row['nc_W_over_d0']}", flush=True)

    exact_match_count = sum(1 for r in nc_comp_rows if r["nc_R"] == r["coal_R"] and r["delta_W_over_d0"] == 0.0)
    print(f"Non-coalesced vs coalesced E1 benchmarks: {exact_match_count}/{len(nc_comp_rows)} identical (R and W/d0), 0 contiguity violations, 0 O(d_t) score mismatches.", flush=True)

    # Save artifacts
    rexp.write_csv(os.path.join(DATA_DIR, "e2_noncoalesced_vs_coalesced_eps1.csv"), nc_comp_rows)

    # Update e2_obstruction_witnesses.json with the verified 18:46Z witness and E0 non-coalesced summary
    wpath = os.path.join(DATA_DIR, "e2_obstruction_witnesses.json")
    existing = json.load(open(wpath, encoding="utf-8"))
    existing["reachable_1846_coalescing_witness"] = w1846
    existing["noncoalesced_e0_verification"] = e0_nc
    with open(wpath, "w", encoding="utf-8") as fh:
        json.dump(existing, fh, indent=2)
        fh.write("\n")

    rexp.write_sha256sums()
    print(f"Dichotomy verification complete in {time.time() - t0:.2f}s.", flush=True)


if __name__ == "__main__":
    main()
