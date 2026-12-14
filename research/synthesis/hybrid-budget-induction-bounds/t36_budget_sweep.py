"""T36: Soft band budget B_t <= ceil(eps * d_t) sweep for the 19:01Z hybrid induction policy.

Sweeps eps in {0.0, 0.05, 0.1, 0.25, 0.5, 1.0} across both budget variants:
- block_free: mandatory block rounds, soft budget B_t on pair rounds (matches hybrid_rounds_check at eps=0).
- budgeted_all: strict soft budget B_t on BOTH block splits (v > 0) and pair rounds (d_{t+1} - d_t <= B_t everywhere).

Inputs:
- tier_double(k) for k in {8, 16, 32, 48, 64}
- obstruction(k) for k in {14, 26, 50}
- minimal_stratum_chain(m) for m in {2, 8, 20, 40} (k = 9, 33, 81, 161)
- two_storey(M) for M in {16, 32, 64}
- corpus: random binary 800, Fibonacci 610, Thue-Morse 1024, journal text 2500, periodic+noise 1500

Outputs:
- t36_budget_sweep.csv
"""

from __future__ import annotations

import contextlib
import csv
import io
import random
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import engine
from t35_scaling import minimal_stratum_input

with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    import recompression_check as rc
    import staircase_obstruction_check as soc


def build_cases() -> list[tuple[str, str, list[int], list[int]]]:
    """Build all T36 synthetic and corpus input permutations with initial band labels."""
    cases: list[tuple[str, str, list[int], list[int]]] = []
    for k in (8, 16, 32, 48, 64):
        p, lab = oc.tier_double(k)
        cases.append(("tiers", f"k={k}", p, lab))
    for k in (14, 26, 50):
        p, lab = engine.perm_input(soc.obstruction(k))
        cases.append(("obstruction", f"k={k}", p, lab))
    for m in (2, 8, 20, 40):
        p, lab, k = minimal_stratum_input(m)
        cases.append(("minimal_stratum_chain", f"k={k}", p, lab))
    for M in (16, 32, 64):
        p, lab = engine.perm_input(oc.two_storey(M))
        cases.append(("two_storey", f"M={M}", p, lab))
    C = rc.corpus()
    for nm in (
        "random binary 800",
        "Fibonacci 610",
        "Thue-Morse 1024",
        "journal text 2500",
        "periodic+noise 1500",
    ):
        p, lab = engine.bwt_input(C[nm])
        cases.append(("corpus", nm, p, lab))
    return cases


def run_t36() -> list[dict]:
    """Run the T36 soft-budget sweep across both variants and write t36_budget_sweep.csv."""
    t0 = time.time()
    cases = build_cases()
    eps_grid = (0.0, 0.05, 0.1, 0.25, 0.5, 1.0)
    seeds = (9, 19, 29)
    rows_out: list[dict] = []

    for family, param, p, lab in cases:
        r2 = engine.floor_r2(p, lab)
        n = len(p)
        d0 = max(lab) + 1
        print(f"\n--- {family} {param} (n={n}, d0={d0}, r2={r2}) ---", flush=True)
        for variant in ("block_free", "budgeted_all"):
            for eps in eps_grid:
                # For budgeted_all at eps=0 on Fibonacci/rotations, cap protects against Omega(n) deferral
                cap = 2000 if (variant == "budgeted_all" and eps == 0.0) else 10**5
                sub = []
                for seed in seeds:
                    verify = n <= 400 and seed == 9 and eps in (0.0, 0.25, 1.0)
                    out = engine.run_policy(
                        p,
                        lab,
                        policy="hybrid",
                        eps=eps,
                        variant=variant,
                        rng=random.Random(seed),
                        verify_oracle=verify,
                        cap=cap,
                    )
                    if out["final_rows"] == 1:
                        assert out["prods"] >= r2
                    assert out["max_price_violation"] == 0, (
                        f"Budget violation on {family} {param} {variant} eps={eps}"
                    )
                    row = {
                        "family": family,
                        "param": param,
                        "variant": variant,
                        "eps": eps,
                        "seed": seed,
                        "n": n,
                        "d0": d0,
                        "r2_floor": r2,
                        "R": out["R"],
                        "R_over_log2n": round(out["R_over_log2n"], 4),
                        "W": out["W"],
                        "W_over_d0": round(out["W_over_d0"], 4),
                        "W_over_d0_log2n": round(out["W_over_d0_log2n"], 4),
                        "W_over_d0_1p_ln": round(out["W_over_d0_1p_ln"], 4),
                        "max_d": out["max_d"],
                        "max_d_ratio": round(out["max_d_ratio"], 4),
                        "prods": out["prods"],
                        "block_rounds": out["block_rounds"],
                        "fallbacks": out["fallbacks"],
                        "budget_purchases_total": out["budget_purchases_total"],
                        "completed": out["final_rows"] == 1,
                    }
                    rows_out.append(row)
                    sub.append(row)
                Rs = [r["R"] for r in sub]
                Wls = [r["W_over_d0_log2n"] for r in sub]
                Wns = [r["W_over_d0_1p_ln"] for r in sub]
                Mds = [r["max_d_ratio"] for r in sub]
                Prs = [r["prods"] for r in sub]
                comp_str = "" if all(r["completed"] for r in sub) else " [CAPPED]"
                print(
                    f"  {variant:12s} eps={eps:4.2f} | R={min(Rs):3d}..{max(Rs):3d} "
                    f"W/(d0 log2n)={min(Wls):5.3f}..{max(Wls):5.3f} "
                    f"W/(d0(1+ln))={min(Wns):5.2f}..{max(Wns):5.2f} "
                    f"maxd/d0={max(Mds):5.3f} prods={min(Prs):4d}..{max(Prs):4d}{comp_str}",
                    flush=True,
                )

    out_path = HERE / "t36_budget_sweep.csv"
    with out_path.open("w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=list(rows_out[0].keys()))
        w.writeheader()
        w.writerows(rows_out)
    print(f"\nWrote {len(rows_out)} rows to {out_path.name} in {time.time() - t0:.1f}s")
    return rows_out


if __name__ == "__main__":
    run_t36()
