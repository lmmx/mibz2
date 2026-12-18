"""T35: 19:01Z full-stretch hybrid induction at scale on synthetic families.

Families:
- tier_double(k) for k in {8, 16, 32, 48, 64}
- staircase_obstruction_check.obstruction(k) for k in {14, 26, 50} (both first-half and full run)
- minimal_stratum_chain_check.family(m) for m in {2, 3, 5, 8, 12, 20, 30, 40} (k = 4m+1 up to 161)

Outputs:
- t35_scaling.csv
"""

from __future__ import annotations

import contextlib
import csv
import io
import math
import random
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import engine

with contextlib.redirect_stdout(io.StringIO()):
    import minimal_stratum_chain_check as msc
    import observable_recompression_check as oc
    import staircase_obstruction_check as soc


def minimal_stratum_input(m: int) -> tuple[list[int], list[int], int]:
    """Build the minimal-stratum chain permutation and top-order band labels for parameter m."""
    k, b = msc.family(m)
    p = msc.perm_of(b)
    n = len(p)
    lab = [0] * n
    order = {i: r for r, i in enumerate(sorted(b, key=lambda i: b[i].top))}
    for i, x in b.items():
        for j in range(x.width):
            lab[x.top + j] = order[i]
    assert engine.single_cycle(p)
    return p, lab, k


def run_t35() -> list[dict]:
    """Run all T35 scaling experiments and write t35_scaling.csv."""
    rows_out: list[dict] = []
    t0 = time.time()

    # 1. Tiers k = 8, 16, 32, 48, 64
    print("=== T35 Part A: tier_double(k) ===", flush=True)
    for k in (8, 16, 32, 48, 64):
        p, lab = oc.tier_double(k)
        r2 = engine.floor_r2(p, lab)
        for pol, comp, seeds in (
            ("phases", "det", [0]),
            ("hybrid", "all_p", [0]),
            ("stretch", "random", [9, 19, 29, 39, 49]),
            ("hybrid", "random", [9, 19, 29, 39, 49]),
        ):
            for seed in seeds:
                out = engine.run_policy(
                    p,
                    lab,
                    policy=pol,
                    eps=0.0,
                    variant="block_free",
                    completion=comp if pol == "hybrid" else "random",
                    rng=random.Random(seed),
                    verify_oracle=(k <= 16 and seed in (0, 9)),
                )
                assert out["final_rows"] == 1
                assert out["prods"] >= r2
                row = {
                    "family": "tiers",
                    "param": f"k={k}",
                    "scope": "full",
                    "policy": f"{pol}_{comp}" if pol == "hybrid" and comp != "random" else pol,
                    "seed": seed,
                    "n": out["n"],
                    "d0": out["d0"],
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
                }
                rows_out.append(row)
        # Print concise summary for this k
        for pol_name in ("phases", "hybrid_all_p", "stretch", "hybrid"):
            sub = [
                r
                for r in rows_out
                if r["family"] == "tiers" and r["param"] == f"k={k}" and r["policy"] == pol_name
            ]
            Rs = [r["R"] for r in sub]
            Rls = [r["R_over_log2n"] for r in sub]
            Wls = [r["W_over_d0_log2n"] for r in sub]
            Prs = [r["prods"] for r in sub]
            Mds = [r["max_d_ratio"] for r in sub]
            print(
                f"  tiers k={k:2d} n={sub[0]['n']:5d} d0={sub[0]['d0']:3d} | {pol_name:12s} "
                f"R={min(Rs):2d}..{max(Rs):2d} ({min(Rls):.3f}..{max(Rls):.3f} log2n) "
                f"W/(d0 log2n)={min(Wls):.3f}..{max(Wls):.3f} maxd/d0={max(Mds):.3f} prods={min(Prs)}..{max(Prs)}",
                flush=True,
            )

    # 2. Staircase obstruction k = 14, 26, 50 (first-half and full)
    print("\n=== T35 Part B: obstruction(k) ===", flush=True)
    for k in (14, 26, 50):
        perm = soc.obstruction(k)
        p, lab = engine.perm_input(perm)
        r2 = engine.floor_r2(p, lab)
        n = len(p)
        for scope, stop_rows in (("first_half", n // 2), ("full", 1)):
            for pol, seeds in (("phases", [0]), ("stretch", [9, 19, 29]), ("hybrid", [9, 19, 29])):
                for seed in seeds:
                    out = engine.run_policy(
                        p,
                        lab,
                        policy=pol,
                        eps=0.0,
                        variant="block_free",
                        rng=random.Random(seed),
                        verify_oracle=(k == 14 and scope == "full" and seed in (0, 9)),
                        stop_at_rows=stop_rows,
                    )
                    row = {
                        "family": "obstruction",
                        "param": f"k={k}",
                        "scope": scope,
                        "policy": pol,
                        "seed": seed,
                        "n": out["n"],
                        "d0": out["d0"],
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
                    }
                    rows_out.append(row)
            for pol_name in ("phases", "stretch", "hybrid"):
                sub = [
                    r
                    for r in rows_out
                    if r["family"] == "obstruction"
                    and r["param"] == f"k={k}"
                    and r["scope"] == scope
                    and r["policy"] == pol_name
                ]
                Rs = [r["R"] for r in sub]
                Rls = [r["R_over_log2n"] for r in sub]
                Wls = [r["W_over_d0_log2n"] for r in sub]
                Mds = [r["max_d_ratio"] for r in sub]
                Prs = [r["prods"] for r in sub]
                print(
                    f"  obstr k={k:2d} ({scope:10s}) n={n:5d} d0={sub[0]['d0']:3d} | {pol_name:8s} "
                    f"R={min(Rs):3d}..{max(Rs):3d} ({min(Rls):.3f}..{max(Rls):.3f} log2n) "
                    f"W/(d0 log2n)={min(Wls):.3f}..{max(Wls):.3f} maxd/d0={max(Mds):.3f} prods={min(Prs)}..{max(Prs)}",
                    flush=True,
                )

    # 3. Minimal-stratum chain m = 2..40 (k = 9..161)
    print("\n=== T35 Part C: minimal_stratum_chain(m) ===", flush=True)
    for m in (2, 3, 5, 8, 12, 20, 30, 40):
        p, lab, k = minimal_stratum_input(m)
        r2 = engine.floor_r2(p, lab)
        for pol, comp, seeds in (
            ("phases", "det", [0]),
            ("hybrid", "all_p", [0]),
            ("stretch", "random", [9, 19, 29]),
            ("hybrid", "random", [9, 19, 29]),
        ):
            for seed in seeds:
                out = engine.run_policy(
                    p,
                    lab,
                    policy=pol,
                    eps=0.0,
                    variant="block_free",
                    completion=comp if pol == "hybrid" else "random",
                    rng=random.Random(seed),
                    verify_oracle=(m <= 8 and seed in (0, 9)),
                )
                assert out["final_rows"] == 1
                assert out["prods"] >= r2
                row = {
                    "family": "minimal_stratum_chain",
                    "param": f"k={k}",
                    "scope": "full",
                    "policy": f"{pol}_{comp}" if pol == "hybrid" and comp != "random" else pol,
                    "seed": seed,
                    "n": out["n"],
                    "d0": out["d0"],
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
                }
                rows_out.append(row)
        for pol_name in ("phases", "hybrid_all_p", "stretch", "hybrid"):
            sub = [
                r
                for r in rows_out
                if r["family"] == "minimal_stratum_chain"
                and r["param"] == f"k={k}"
                and r["policy"] == pol_name
            ]
            Rs = [r["R"] for r in sub]
            Rls = [r["R_over_log2n"] for r in sub]
            Wls = [r["W_over_d0_log2n"] for r in sub]
            Prs = [r["prods"] for r in sub]
            Mds = [r["max_d_ratio"] for r in sub]
            print(
                f"  mchain k={k:3d} n={sub[0]['n']:3d} d0={sub[0]['d0']:3d} | {pol_name:12s} "
                f"R={min(Rs):2d}..{max(Rs):2d} ({min(Rls):.3f}..{max(Rls):.3f} log2n) "
                f"W/(d0 log2n)={min(Wls):.3f}..{max(Wls):.3f} maxd/d0={max(Mds):.3f} prods={min(Prs)}..{max(Prs)}",
                flush=True,
            )

    out_path = HERE / "t35_scaling.csv"
    with out_path.open("w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=list(rows_out[0].keys()))
        w.writeheader()
        w.writerows(rows_out)
    print(f"\nWrote {len(rows_out)} rows to {out_path.name} in {time.time() - t0:.1f}s")
    return rows_out


if __name__ == "__main__":
    run_t35()
