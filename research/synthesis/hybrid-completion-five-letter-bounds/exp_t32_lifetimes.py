"""Part 3 — T32: Bought-band record lifetimes and original-gap fringe-charge
lifetimes under soft-budgeted hybrid (eps in {0.05, 0.1, 0.25, 0.5}) vs
19:22Z uniform removal (eps in {0.5, 1.0}).

Tests:
  - Are exact band-record lifetimes and original-gap fringe-charge lifetimes O(1)
    at fixed eps?
  - Does E[fringe lifetime] <= 5 / eps hold under uniform removal, and how does
    soft-budgeted hybrid compare?
  - Does W <= R * d_0 + O(sum B_t) hold in practice (measuring both (W - R*d0)/sum_B
    and sum(max(0, d_t - d_0))/sum_B)?

Outputs (under this directory):
  - t32_lifetimes.csv         (per-(case, policy, eps) mean over 3 seeds)
  - t32_lifetimes_runs.csv    (individual seed runs)
"""

from __future__ import annotations

import contextlib
import csv
import io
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
    import observable_recompression_check as oc
    import recompression_check as rc
    from staircase_obstruction_check import obstruction


def percentile(vals: list[int | float], p: float) -> float:
    if not vals:
        return 0.0
    s = sorted(float(v) for v in vals)
    if len(s) == 1:
        return s[0]
    pos = (len(s) - 1) * p
    lo = int(math.floor(pos))
    hi = int(math.ceil(pos))
    if lo == hi:
        return s[lo]
    frac = pos - lo
    return s[lo] * (1.0 - frac) + s[hi] * frac


def summarize_run(case_name: str, n: int, d0: int, policy: str, eps: float, seed: int, res: dict):
    R = res["R"]
    D = res["D"]
    W = res["W"]
    max_d = res["max_d"]
    prods = res["prods"]
    sum_B_used = res["sum_budget_used"]
    sum_B_allowed = res["sum_budget_allowed"]

    # Band record lifetimes (exclude initial t=0 records to focus on newly created bands,
    # and separately isolate bands born on net-growth rounds d_t > d_{t-1})
    new_band_lives = [life for (b, _d, life, _g) in res["band_lifetimes"] if b > 0]
    grew_band_lives = [life for (b, _d, life, g) in res["band_lifetimes"] if b > 0 and g]
    fringe_lives = [life for (_b, _d, life) in res["fringe_lifetimes"]]

    excess_W = W - R * d0
    excess_pos_W = sum(max(0, dt - d0) for dt in D)
    ratio_pos_over_used = (excess_pos_W / sum_B_used) if sum_B_used > 0 else 0.0
    ratio_pos_over_allowed = (excess_pos_W / sum_B_allowed) if sum_B_allowed > 0 else 0.0
    norm_W = W / (d0 * (1.0 + math.log(n / d0)))

    return dict(
        case=case_name,
        n=n,
        d0=d0,
        policy=policy,
        eps=eps,
        seed=seed,
        R=R,
        W=W,
        W_norm=round(norm_W, 4),
        max_d_over_d0=round(max_d / d0, 4),
        prods=prods,
        sum_B_used=sum_B_used,
        sum_B_allowed=sum_B_allowed,
        excess_W=excess_W,
        excess_pos_W=excess_pos_W,
        excess_pos_over_B_used=round(ratio_pos_over_used, 4),
        excess_pos_over_B_allowed=round(ratio_pos_over_allowed, 4),
        new_band_count=len(new_band_lives),
        new_band_life_mean=round(statistics.fmean(new_band_lives), 4) if new_band_lives else 0.0,
        new_band_life_p90=round(percentile(new_band_lives, 0.90), 4),
        new_band_life_max=max(new_band_lives) if new_band_lives else 0,
        grew_band_count=len(grew_band_lives),
        grew_band_life_mean=round(statistics.fmean(grew_band_lives), 4) if grew_band_lives else 0.0,
        grew_band_life_p90=round(percentile(grew_band_lives, 0.90), 4),
        grew_band_life_max=max(grew_band_lives) if grew_band_lives else 0,
        fringe_count=len(fringe_lives),
        fringe_life_mean=round(statistics.fmean(fringe_lives), 4) if fringe_lives else 0.0,
        fringe_life_p90=round(percentile(fringe_lives, 0.90), 4),
        fringe_life_max=max(fringe_lives) if fringe_lives else 0,
        uniform_bound_5_over_eps=round(5.0 / eps, 4) if eps > 0 else 0.0,
    )


def main():
    C = rc.corpus()
    cases: dict[str, tuple[list[int], list[int]]] = {}
    for k in (8, 16, 32):
        cases[f"tiers k={k}"] = oc.tier_double(k)
    for k in (14, 26):
        cases[f"staircase k={k}"] = oc.perm_input(obstruction(k))
    for k in (6, 10, 14):
        _, pf, lf, _ = core.build_five_letter_obstruction(k)
        cases[f"five-letter k={k}"] = (pf, lf)
    cases["two-storey M=64"] = oc.perm_input(oc.two_storey(64))
    for nm in (
        "random binary 800",
        "Fibonacci 610",
        "Thue-Morse 1024",
        "journal text 2500",
        "periodic+noise 1500",
    ):
        cases[nm] = oc.bwt_input(C[nm])

    seeds = (9, 19, 29)
    all_runs = []
    agg_rows = []

    print("=== T32: Bought-band & original-gap fringe lifetimes (mean over 3 seeds) ===")
    print(
        f"{'case':20s} {'pol':>6s} {'eps':>4s} | {'R':>5s} {'W_n':>5s} {'md/d0':>5s} | "
        f"{'bandL':>5s} {'grewL':>5s} {'frgL':>5s} {'frgMx':>5s} {'5/eps':>5s} | {'ex+/Bu':>6s}"
    )

    configs = [
        ("hybrid", 0.05),
        ("hybrid", 0.10),
        ("hybrid", 0.25),
        ("hybrid", 0.50),
        ("uniform", 0.50),
        ("uniform", 1.00),
    ]

    for cname, (perm, lab0) in cases.items():
        n = len(perm)
        d0 = core.compute_bands(*core.init_state(perm, lab0))[1]
        for pol, eps in configs:
            sub = []
            for seed in seeds:
                if pol == "hybrid":
                    res = core.run_hybrid(
                        perm,
                        lab0,
                        rng=random.Random(seed),
                        tries=16,
                        eps=eps,
                        track_lifetimes=True,
                        verify_oracle=(seed == 9 and n <= 1500),
                    )
                else:
                    res = core.run_uniform_lifetimes(
                        perm,
                        lab0,
                        eps=eps,
                        rng=random.Random(seed),
                        verify_oracle=(seed == 9 and n <= 1500),
                    )
                row = summarize_run(cname, n, d0, pol, eps, seed, res)
                all_runs.append(row)
                sub.append(row)

            agg = dict(
                case=cname,
                n=n,
                d0=d0,
                policy=pol,
                eps=eps,
                n_seeds=len(seeds),
                R_mean=round(statistics.fmean(r["R"] for r in sub), 3),
                W_norm_mean=round(statistics.fmean(r["W_norm"] for r in sub), 4),
                max_d_over_d0_max=round(max(r["max_d_over_d0"] for r in sub), 4),
                prods_mean=round(statistics.fmean(r["prods"] for r in sub), 2),
                sum_B_used_mean=round(statistics.fmean(r["sum_B_used"] for r in sub), 2),
                excess_pos_W_mean=round(statistics.fmean(r["excess_pos_W"] for r in sub), 2),
                excess_pos_over_B_used_mean=round(
                    statistics.fmean(r["excess_pos_over_B_used"] for r in sub), 4
                ),
                new_band_life_mean=round(statistics.fmean(r["new_band_life_mean"] for r in sub), 4),
                new_band_life_max=max(r["new_band_life_max"] for r in sub),
                grew_band_life_mean=round(statistics.fmean(r["grew_band_life_mean"] for r in sub), 4),
                grew_band_life_max=max(r["grew_band_life_max"] for r in sub),
                fringe_life_mean=round(statistics.fmean(r["fringe_life_mean"] for r in sub), 4),
                fringe_life_p90_mean=round(statistics.fmean(r["fringe_life_p90"] for r in sub), 4),
                fringe_life_max=max(r["fringe_life_max"] for r in sub),
                uniform_bound_5_over_eps=round(5.0 / eps, 4),
                fringe_mean_le_5_over_eps=all(r["fringe_life_mean"] <= 5.0 / eps + 1e-9 for r in sub),
            )
            agg_rows.append(agg)
            print(
                f"{cname:20s} {pol:>6s} {eps:4.2f} | {agg['R_mean']:5.1f} {agg['W_norm_mean']:5.2f} "
                f"{agg['max_d_over_d0_max']:5.2f} | {agg['new_band_life_mean']:5.2f} "
                f"{agg['grew_band_life_mean']:5.2f} {agg['fringe_life_mean']:5.2f} "
                f"{agg['fringe_life_max']:5d} {5.0/eps:5.1f} | {agg['excess_pos_over_B_used_mean']:6.2f}",
                flush=True,
            )

    def write_csv(filename: str, rows: list[dict]):
        path = os.path.join(HERE, filename)
        with open(path, "w", newline="") as f:
            w = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
            w.writeheader()
            w.writerows(rows)

    write_csv("t32_lifetimes_runs.csv", all_runs)
    write_csv("t32_lifetimes.csv", agg_rows)
    print("\nSaved T32 CSV outputs.")


if __name__ == "__main__":
    main()
