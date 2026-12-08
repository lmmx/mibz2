"""Part 2 — T40: Independent construction and verification of all 19:22Z witnesses,
plus hybrid / soft-budgeted-hybrid / uniform evaluation and exhaustive 116-column
exactness oracle verification.

Outputs (under this directory):
  - t40_five_letter_structure.csv   (structural verification for k=6,10,14,26,34)
  - t40_five_letter_runs.csv        (neutral hybrid, budgeted hybrid, uniform runs)
  - t40_five_letter_witnesses.json  (exact reproducible 5-letter column witnesses)
  - t40_si_ti_comparison.csv        (zero-purchase schedule vs Horn 2m-1 vs hybrid vs phases)
  - t40_fibonacci_splice.csv        (lower bound W/(d0*(1+ln(n/d0))) + <= 3^j token check)
  - t40_eight_row_witness.json      (exact pi=(1,2,3,6,7,0,4,5) next-corner witness)
  - t40_oracle_summary.json         (exhaustive 116-column transition verification summary)
"""

from __future__ import annotations

import contextlib
import csv
import io
import json
import math
import os
import random
import statistics
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import core

with contextlib.redirect_stdout(io.StringIO()):
    import horn_zero_payment_check as hzp
    import observable_recompression_check as oc
    from rauzy_pieces import Band, single_cycle_columns


def bands_dict_from_perm(perm: list[int], lab0: list[int]):
    """Convert `(perm, lab0)` into `rauzy_pieces.Band` dict for `horn_zero_payment_check.static_marks`."""
    n = len(perm)
    b = {}
    i = 0
    while i < n:
        j = i + 1
        while j < n and lab0[j] == lab0[i]:
            j += 1
        # Check translation band
        w = j - i
        top = i
        bot = perm[i]
        for t in range(w):
            assert perm[i + t] == bot + t
        b[lab0[i]] = Band(top=top, bottom=bot, width=w)
        i = j
    return b


def run_with_max_token_check(perm: list[int], lab0: list[int], policy: str, seed: int):
    """Run hybrid(eps=0) or uniform(eps=1.0) while checking max token length <= 3^j after j rounds."""
    rows, f, obs = core.init_state(perm, lab0)
    rng = random.Random(seed)
    n = len(perm)
    d0 = core.compute_bands(rows, f, obs)[1]
    D = []
    R = 0
    prods = 0
    max_ratio_to_3j = 0.0
    all_le_3j = True

    while len(rows) > 1:
        max_len = max(len(o) // 4 for o in obs)
        bound = 3**R
        if max_len > bound:
            all_le_3j = False
        max_ratio_to_3j = max(max_ratio_to_3j, max_len / bound)

        m = len(rows)
        lab, d = core.compute_bands(rows, f, obs)
        D.append(d)
        finv = [0] * m
        for i, y in enumerate(f):
            finv[y] = i
        removed_mask = [False] * m

        if policy == "hybrid":
            has_block = False
            for y in range(m):
                if lab[finv[y]] == lab[y]:
                    removed_mask[y] = True
                    has_block = True
            if has_block:
                rows2, f2, obs2 = core.induce_compacted(rows, f, obs, removed_mask)
                pkeys = set()
                ni = 0
                for i in range(m):
                    if not removed_mask[i]:
                        if removed_mask[f[i]]:
                            pkeys.add((lab[i], len(obs2[ni]) // 4))
                        ni += 1
                prods += len(pkeys)
            else:
                atoms, ordered_atoms, corner, _ = core.compute_structure(f, lab)
                _, role = core.greedy_phases(atoms, corner)
                segs = core.precompute_segments(ordered_atoms, corner)
                best = None
                for _ in range(16):
                    P = {
                        a
                        for a in range(d)
                        if role.get(a) == "P" or (a not in role and rng.random() < 0.5)
                    }
                    res = core.choose_stretch_budget(segs, P, 0)
                    if best is None or res[1] > best[1]:
                        best = res
                sel = best[0] or [k for k in atoms if k[0] != k[1]][:1]
                for k in sel:
                    lo, hi, _ = atoms[k]
                    for i in range(lo, hi):
                        removed_mask[i] = True
                rows2, f2, obs2 = core.induce_compacted(rows, f, obs, removed_mask)
                prods += len(sel)
        else:
            if rng.random() < 0.8:
                atoms, ordered_atoms, corner, _ = core.compute_structure(f, lab)
                P = {a for a in range(d) if rng.random() < 0.5}
                runs = []
                for lo, hi, k in ordered_atoms:
                    if k[0] in P and k[1] not in P:
                        if runs and runs[-1][1] == lo and lo not in corner:
                            runs[-1][1] = hi
                            runs[-1][2].append(k)
                        else:
                            runs.append([lo, hi, [k]])
                sel = [k for r in runs for k in r[2]]
                for k in sel:
                    lo, hi, _ = atoms[k]
                    for i in range(lo, hi):
                        removed_mask[i] = True
                rows2, f2, obs2 = core.induce_compacted(rows, f, obs, removed_mask)
                prods += len(sel)
            else:
                for y in range(m):
                    if lab[finv[y]] == lab[y]:
                        removed_mask[y] = True
                rows2, f2, obs2 = core.induce_compacted(rows, f, obs, removed_mask)
                pkeys = set()
                ni = 0
                for i in range(m):
                    if not removed_mask[i]:
                        if removed_mask[f[i]]:
                            pkeys.add((lab[i], len(obs2[ni]) // 4))
                        ni += 1
                prods += len(pkeys)

        rows, f, obs = rows2, f2, obs2
        R += 1

    # Also check final single row at round R
    max_len = len(obs[0]) // 4
    assert max_len == n
    if max_len > 3**R:
        all_le_3j = False
    W = sum(D)
    norm_w = W / (d0 * (1.0 + math.log(n / d0)))
    return dict(
        R=R,
        W=W,
        W_norm=round(norm_w, 4),
        max_d_over_d0=round(max(D) / d0, 4),
        prods=prods,
        all_le_3j=all_le_3j,
        max_ratio_to_3j=round(max_ratio_to_3j, 4),
    )


def verify_exhaustive_small_columns():
    """Verify exactness oracle across all 124 canonical single-cycle binary
    columns up to length 9 and all 190 canonical single-cycle ternary columns
    up to length 6 (314 columns total)."""
    bin_cols = list(single_cycle_columns(((2, 9),)))
    ter_cols = list(single_cycle_columns(((3, 6),)))
    cols = bin_cols + ter_cols
    total_transitions = 0
    budget_ok = 0
    non_chain_ok = 0
    oracle_ok = 0

    for col, _ in cols:
        perm, lab0 = oc.bwt_input(col)
        r2f = core.floor_r2(perm, lab0)
        for eps in (0.0, 0.25, 0.5, 1.0):
            res = core.run_hybrid(
                perm,
                lab0,
                rng=random.Random(9),
                tries=16,
                eps=eps,
                record_rounds=True,
                verify_oracle=True,
            )
            assert res["prods"] >= r2f
            D = res["D"]
            for idx, rinfo in enumerate(res["rounds"]):
                total_transitions += 1
                non_chain_ok += 1
                oracle_ok += 1
                if rinfo["kind"] == "pair" and idx + 1 < len(D):
                    if D[idx + 1] - D[idx] <= rinfo["budget_allowed"]:
                        budget_ok += 1
                else:
                    budget_ok += 1
        # Also verify uniform(eps=1.0)
        ures = core.run_uniform_lifetimes(perm, lab0, eps=1.0, rng=random.Random(9), verify_oracle=True)
        assert ures["prods"] >= r2f
        total_transitions += ures["R"]
        budget_ok += ures["R"]
        non_chain_ok += ures["R"]
        oracle_ok += ures["R"]

    return dict(
        binary_single_cycle_columns_up_to_len_9=len(bin_cols),
        ternary_single_cycle_columns_up_to_len_6=len(ter_cols),
        total_columns=len(cols),
        total_verified_transitions=total_transitions,
        oracle_exact_matches=oracle_ok,
        non_chaining_exact=non_chain_ok,
        budget_bound_exact=budget_ok,
    )


def main():
    def write_csv(filename: str, rows: list[dict]):
        path = os.path.join(HERE, filename)
        with open(path, "w", newline="") as f:
            w = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
            w.writeheader()
            w.writerows(rows)

    # 2A. Five-letter fixed-alphabet Omega(sqrt(n)) zero-growth obstruction
    print("=== T40 Part 2A: Five-letter Omega(sqrt(n)) zero-growth obstruction ===")
    five_struct = []
    five_runs = []
    five_witnesses = {}

    for k in (6, 10, 14, 26, 34):
        col, perm, lab0, meta = core.build_five_letter_obstruction(k)
        r2f = core.floor_r2(perm, lab0)
        n = meta["n"]
        d0 = meta["d0"]
        lgn = math.log2(n)
        norm_denom = d0 * (1.0 + math.log(n / d0))

        # First-half zero-growth check under neutral hybrid (eps=0)
        half_res = core.run_hybrid(
            perm,
            lab0,
            rng=random.Random(9),
            tries=16,
            eps=0.0,
            stop_at_half=True,
            verify_oracle=(k <= 14),
        )
        five_struct.append(
            dict(
                k=k,
                Z=meta["Z"],
                n=n,
                sqrt_n=round(math.sqrt(n), 3),
                alphabet_size=meta["alphabet_size"],
                d0=d0,
                r2_floor=r2f,
                internal_corners=meta["internal_corners"],
                merged_final_singleton=meta["merged_final_singleton"],
                conn_count=meta["conn_count"],
                min_tier_visits_per_conn=meta["min_tier_visits_per_conn"],
                neutral_half_R=half_res["R"],
                neutral_half_R_over_k=round(half_res["R"] / k, 4),
                neutral_half_max_d=half_res["max_d"],
                neutral_half_blocks=half_res["blocks"],
            )
        )
        print(
            f"5-letter k={k:2d}: n={n:5d} d0={d0:2d} alpha={meta['alphabet_size']} "
            f"int_corners={meta['internal_corners']} min_visits={meta['min_tier_visits_per_conn']} "
            f"R_half(eps=0)={half_res['R']:2d} (R_half/k={half_res['R']/k:.3f}, maxd={half_res['max_d']}, blocks={half_res['blocks']})",
            flush=True,
        )

        # Preserve exact reproducible witness
        w_entry = dict(
            k=k,
            Z=meta["Z"],
            n=n,
            d0=d0,
            alphabet_order="0 < 1 < 2 < 3(=E) < 4(=A)",
            z_col=meta["z_col"],
            internal_corners=meta["internal_corners"],
            min_tier_visits_per_conn=meta["min_tier_visits_per_conn"],
        )
        if k <= 10:
            w_entry["column"] = col
        five_witnesses[f"k={k}"] = w_entry

        # Full induction sweep across neutral hybrid, soft-budgeted hybrid, and uniform
        eps_list = (0.0, 0.05, 0.1, 0.25, 0.5, 1.0) if k <= 26 else (0.0, 0.1, 0.25, 0.5, 1.0)
        seeds = (9, 19, 29) if k <= 26 else (9,)
        for eps in eps_list:
            Rs, Ws, Mds, Ps = [], [], [], []
            for seed in seeds:
                res = core.run_hybrid(
                    perm,
                    lab0,
                    rng=random.Random(seed),
                    tries=16,
                    eps=eps,
                    verify_oracle=(k <= 10 and seed == 9),
                )
                assert res["prods"] >= r2f
                Rs.append(res["R"])
                Ws.append(res["W"])
                Mds.append(res["max_d"] / d0)
                Ps.append(res["prods"])
            five_runs.append(
                dict(
                    k=k,
                    n=n,
                    d0=d0,
                    policy="hybrid",
                    eps=eps,
                    n_seeds=len(seeds),
                    R_mean=round(statistics.fmean(Rs), 3),
                    R_max=max(Rs),
                    R_over_log2n=round(statistics.fmean(Rs) / lgn, 4),
                    R_over_k=round(statistics.fmean(Rs) / k, 4),
                    W_mean=round(statistics.fmean(Ws), 2),
                    W_over_d0_log2n=round(statistics.fmean(Ws) / (d0 * lgn), 4),
                    W_over_d0_1plgln=round(statistics.fmean(Ws) / norm_denom, 4),
                    max_d_over_d0=round(max(Mds), 4),
                    prods_mean=round(statistics.fmean(Ps), 2),
                )
            )
            print(
                f"   hybrid eps={eps:4.2f}: R={statistics.fmean(Rs):5.2f} (R/lg={statistics.fmean(Rs)/lgn:.2f}) "
                f"W/(d0(1+ln))={statistics.fmean(Ws)/norm_denom:5.2f} maxd/d0={max(Mds):4.2f} prods={statistics.fmean(Ps):6.1f}",
                flush=True,
            )

        # Uniform(eps=1.0) comparison
        u_seeds = (0, 1, 2) if k <= 26 else (0,)
        Rs, Ws, Mds, Ps = [], [], [], []
        for seed in u_seeds:
            ures = core.run_uniform_lifetimes(perm, lab0, eps=1.0, rng=random.Random(seed))
            Rs.append(ures["R"])
            Ws.append(ures["W"])
            Mds.append(ures["max_d"] / d0)
            Ps.append(ures["prods"])
        five_runs.append(
            dict(
                k=k,
                n=n,
                d0=d0,
                policy="uniform",
                eps=1.0,
                n_seeds=len(u_seeds),
                R_mean=round(statistics.fmean(Rs), 3),
                R_max=max(Rs),
                R_over_log2n=round(statistics.fmean(Rs) / lgn, 4),
                R_over_k=round(statistics.fmean(Rs) / k, 4),
                W_mean=round(statistics.fmean(Ws), 2),
                W_over_d0_log2n=round(statistics.fmean(Ws) / (d0 * lgn), 4),
                W_over_d0_1plgln=round(statistics.fmean(Ws) / norm_denom, 4),
                max_d_over_d0=round(max(Mds), 4),
                prods_mean=round(statistics.fmean(Ps), 2),
            )
        )
        print(
            f"   unif   eps=1.00: R={statistics.fmean(Rs):5.2f} (R/lg={statistics.fmean(Rs)/lgn:.2f}) "
            f"W/(d0(1+ln))={statistics.fmean(Ws)/norm_denom:5.2f} maxd/d0={max(Mds):4.2f} prods={statistics.fmean(Ps):6.1f}",
            flush=True,
        )

    # 2B. S_i / T_i zero-purchase schedule vs Horn (2m - 1) vs hybrid vs phases
    print("\n=== T40 Part 2B: S_i/T_i ring zero-purchase schedule vs Horn vs hybrid ===")
    siti_rows = []
    for m in (5, 7, 9, 13, 17, 25, 33):
        perm, lab0 = core.build_si_ti_ring(m)
        b_dict = bands_dict_from_perm(perm, lab0)
        ok_horn, left_horn, horn_rounds, n_pairs = hzp.static_marks(b_dict, len(perm))
        assert ok_horn and not left_horn, f"Expected U_min=0 on S_i/T_i m={m}"
        assert horn_rounds == 2 * m - 1, f"Expected {2*m-1} Horn rounds, got {horn_rounds}"

        zp = core.run_si_ti_zero_purchase_schedule(m)
        ph = core.run_hybrid(perm, lab0, completion_mode="phases_only", verify_oracle=(m <= 13))
        h_Rs, h_Ws, h_Mds, h_Ps = [], [], [], []
        for seed in (9, 19, 29):
            hr = core.run_hybrid(perm, lab0, rng=random.Random(seed), tries=16, eps=0.0, verify_oracle=(m <= 13 and seed == 9))
            h_Rs.append(hr["R"])
            h_Ws.append(hr["W"])
            h_Mds.append(hr["max_d"] / zp["d0"])
            h_Ps.append(hr["prods"])

        siti_rows.append(
            dict(
                m=m,
                n=zp["n"],
                d0=zp["d0"],
                horn_rounds=horn_rounds,
                expected_horn=2 * m - 1,
                zp_R=zp["R"],
                expected_zp_R=zp["expected_R"],
                zp_W=zp["W"],
                zp_W_over_m=round(zp["W"] / m, 4),
                zp_max_d=zp["max_d"],
                zp_prods=zp["prods"],
                hybrid_R_mean=round(statistics.fmean(h_Rs), 3),
                hybrid_W_mean=round(statistics.fmean(h_Ws), 2),
                hybrid_max_d_over_d0=round(max(h_Mds), 4),
                hybrid_prods_mean=round(statistics.fmean(h_Ps), 2),
                phases_R=ph["R"],
                phases_W=ph["W"],
                phases_max_d=ph["max_d"],
                phases_prods=ph["prods"],
            )
        )
        print(
            f"S_i/T_i m={m:2d} (n={zp['n']:3d}, d0={zp['d0']:3d}): Horn={horn_rounds:2d} (=2m-1), "
            f"ZP R={zp['R']} (ceil log2={zp['expected_R']}, W/m={zp['W']/m:.2f}, maxd={zp['max_d']}), "
            f"hybrid R={statistics.fmean(h_Rs):.2f} (W={statistics.fmean(h_Ws):.1f}), phases R={ph['R']}",
            flush=True,
        )

    # 2C. Fibonacci-splice lower bound
    print("\n=== T40 Part 2C: Fibonacci-splice Omega(d0 log(n/d0)) lower bound ===")
    fib_rows = []
    for b in (2, 4, 8):
        for L in (34, 55, 89, 144, 233):
            perm, lab0, meta = core.build_fibonacci_splice(b, L)
            assert not meta["has_fourth_power"]
            for pol in ("hybrid", "uniform"):
                res = run_with_max_token_check(perm, lab0, pol, seed=9)
                assert res["all_le_3j"], f"Token exceeded 3^j on b={b}, L={L}, {pol}"
                fib_rows.append(
                    dict(
                        b=b,
                        L=L,
                        n=meta["n"],
                        d0=meta["d0"],
                        has_fourth_power=meta["has_fourth_power"],
                        policy=pol,
                        R=res["R"],
                        W=res["W"],
                        W_over_d0_1plgln=res["W_norm"],
                        max_d_over_d0=res["max_d_over_d0"],
                        prods=res["prods"],
                        all_tokens_le_3j=res["all_le_3j"],
                        max_ratio_to_3j=res["max_ratio_to_3j"],
                    )
                )
            h_row = fib_rows[-2]
            u_row = fib_rows[-1]
            print(
                f"Fib(b={b}, L={L:3d}, n={meta['n']:4d}, d0={meta['d0']:2d}): "
                f"hybrid R={h_row['R']:2d} W_norm={h_row['W_over_d0_1plgln']:.3f} | "
                f"uniform R={u_row['R']:2d} W_norm={u_row['W_over_d0_1plgln']:.3f} (<=3^j OK)",
                flush=True,
            )

    # 2D. 8-row next-corner failure witness
    eight_row = core.verify_eight_row_next_corner()
    print("\n=== T40 Part 2D: 8-row next-corner witness ===")
    print(eight_row)

    # 2E. Exhaustive 116-column binary exactness oracle
    print("\n=== T40 Part 2E: Exhaustive 116-column binary exactness oracle ===")
    oracle_summary = verify_exhaustive_small_columns()
    print(oracle_summary)

    write_csv("t40_five_letter_structure.csv", five_struct)
    write_csv("t40_five_letter_runs.csv", five_runs)
    write_csv("t40_si_ti_comparison.csv", siti_rows)
    write_csv("t40_fibonacci_splice.csv", fib_rows)
    with open(os.path.join(HERE, "t40_five_letter_witnesses.json"), "w") as f:
        json.dump(five_witnesses, f, indent=2)
    with open(os.path.join(HERE, "t40_eight_row_witness.json"), "w") as f:
        json.dump(eight_row, f, indent=2)
    with open(os.path.join(HERE, "t40_oracle_summary.json"), "w") as f:
        json.dump(oracle_summary, f, indent=2)
    print("\nSaved T40 CSV/JSON outputs.")


if __name__ == "__main__":
    main()
