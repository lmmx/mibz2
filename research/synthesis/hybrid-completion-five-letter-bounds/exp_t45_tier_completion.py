"""Part 1 — T45: Random unlocked-band completion distribution, biased p_P
phase transition, deterministic parity completions, and interior-release
mechanics on `tier_double(k)` for k in {8, 16, 32, 48, 64}.

Outputs (under this directory):
  - t45_seed_runs.csv        (every individual seed run for tries=1,4,16)
  - t45_distribution.csv     (summary mean/median/iqr/p90/p95/max per (k, tries))
  - t45_bias_sweep.csv       (biased p_P phase transition summary)
  - t45_deterministic.csv    (all_P, all_Q, parity_even, parity_odd, parity_best, phases_only)
  - t45_k32_telemetry.json   (round-by-round interior release at k=32)
"""

from __future__ import annotations

import csv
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
import observable_recompression_check as oc


def percentile(sorted_vals: list[float], p: float) -> float:
    if not sorted_vals:
        return 0.0
    if len(sorted_vals) == 1:
        return float(sorted_vals[0])
    pos = (len(sorted_vals) - 1) * p
    lo = int(math.floor(pos))
    hi = int(math.ceil(pos))
    if lo == hi:
        return float(sorted_vals[lo])
    frac = pos - lo
    return sorted_vals[lo] * (1.0 - frac) + sorted_vals[hi] * frac


def summarize(vals: list[float]) -> dict[str, float]:
    s = sorted(float(v) for v in vals)
    q25 = percentile(s, 0.25)
    q75 = percentile(s, 0.75)
    return dict(
        mean=statistics.fmean(s),
        std=statistics.pstdev(s),
        min=s[0],
        p25=q25,
        median=percentile(s, 0.50),
        p75=q75,
        iqr=q75 - q25,
        p90=percentile(s, 0.90),
        p95=percentile(s, 0.95),
        max=s[-1],
    )


def main():
    seed_counts = {8: 64, 16: 64, 32: 64, 48: 32, 64: 20}
    tries_list = (1, 4, 16)

    seed_rows = []
    dist_rows = []
    det_rows = []
    bias_rows = []

    print("=== T45 Part 1A: Random completion seed distribution on tier_double(k) ===")
    print(
        f"{'k':>3s} {'n':>5s} {'d0':>4s} {'tries':>5s} {'N':>3s} | "
        f"{'R mean':>6s} {'med':>5s} {'p90':>5s} {'p95':>5s} {'max':>4s} | "
        f"{'R/lg n':>6s} {'p95/lg':>6s} {'W/(d0 lg)':>9s} {'maxd/d0':>7s} {'prods':>7s}"
    )

    tier_cache = {}
    for k in (8, 16, 32, 48, 64):
        p, lab0 = oc.tier_double(k)
        n = len(p)
        d0 = core.compute_bands(*core.init_state(p, lab0))[1]
        r2f = core.floor_r2(p, lab0)
        lgn = math.log2(n)
        tier_cache[k] = (p, lab0, n, d0, r2f, lgn)

        n_seeds = seed_counts[k]
        for tries in tries_list:
            Rs = []
            Ws = []
            Mds = []
            Ps = []
            for seed in range(n_seeds):
                res = core.run_hybrid(
                    p,
                    lab0,
                    rng=random.Random(seed),
                    tries=tries,
                    p_P=0.5,
                    completion_mode="random",
                    verify_oracle=(seed == 0),
                )
                assert res["prods"] >= r2f
                Rs.append(res["R"])
                Ws.append(res["W"])
                Mds.append(res["max_d"] / d0)
                Ps.append(res["prods"])
                seed_rows.append(
                    dict(
                        k=k,
                        n=n,
                        d0=d0,
                        r2_floor=r2f,
                        tries=tries,
                        seed=seed,
                        R=res["R"],
                        R_over_log2n=round(res["R"] / lgn, 6),
                        W=res["W"],
                        W_over_d0_log2n=round(res["W"] / (d0 * lgn), 6),
                        max_d=res["max_d"],
                        max_d_over_d0=round(res["max_d"] / d0, 6),
                        prods=res["prods"],
                        blocks=res["blocks"],
                        fallbacks=res["fallbacks"],
                    )
                )
            sr = summarize(Rs)
            sw = summarize([w / (d0 * lgn) for w in Ws])
            sm = summarize(Mds)
            sp = summarize(Ps)
            dist_rows.append(
                dict(
                    k=k,
                    n=n,
                    d0=d0,
                    log2_n=round(lgn, 6),
                    tries=tries,
                    n_seeds=n_seeds,
                    R_mean=round(sr["mean"], 4),
                    R_std=round(sr["std"], 4),
                    R_min=int(sr["min"]),
                    R_median=round(sr["median"], 4),
                    R_iqr=round(sr["iqr"], 4),
                    R_p90=round(sr["p90"], 4),
                    R_p95=round(sr["p95"], 4),
                    R_max=int(sr["max"]),
                    R_mean_over_log2n=round(sr["mean"] / lgn, 4),
                    R_p95_over_log2n=round(sr["p95"] / lgn, 4),
                    R_max_over_log2n=round(sr["max"] / lgn, 4),
                    W_norm_mean=round(sw["mean"], 4),
                    W_norm_p95=round(sw["p95"], 4),
                    W_norm_max=round(sw["max"], 4),
                    maxd_over_d0_mean=round(sm["mean"], 4),
                    maxd_over_d0_max=round(sm["max"], 4),
                    prods_mean=round(sp["mean"], 2),
                    prods_max=int(sp["max"]),
                )
            )
            print(
                f"{k:3d} {n:5d} {d0:4d} {tries:5d} {n_seeds:3d} | "
                f"{sr['mean']:6.2f} {sr['median']:5.1f} {sr['p90']:5.1f} {sr['p95']:5.1f} {int(sr['max']):4d} | "
                f"{sr['mean']/lgn:6.3f} {sr['p95']/lgn:6.3f} {sw['mean']:9.3f} {sm['max']:7.3f} {sp['mean']:7.1f}",
                flush=True,
            )

    print("\n=== T45 Part 1B: Deterministic completions on tier_double(k) ===")
    print(
        f"{'k':>3s} {'mode':>12s} | {'R':>4s} {'R/lg n':>6s} {'R/k':>6s} | "
        f"{'W':>7s} {'W/(d0 lg)':>9s} {'maxd/d0':>7s} {'prods':>6s}"
    )
    det_modes = ("all_P", "all_Q", "parity_even", "parity_odd", "parity_best", "phases_only")
    for k in (8, 16, 32, 48, 64):
        p, lab0, n, d0, r2f, lgn = tier_cache[k]
        for mode in det_modes:
            res = core.run_hybrid(
                p, lab0, rng=random.Random(0), tries=1, completion_mode=mode, verify_oracle=(k <= 32)
            )
            det_rows.append(
                dict(
                    k=k,
                    n=n,
                    d0=d0,
                    mode=mode,
                    R=res["R"],
                    R_over_log2n=round(res["R"] / lgn, 4),
                    R_over_k=round(res["R"] / k, 4),
                    W=res["W"],
                    W_over_d0_log2n=round(res["W"] / (d0 * lgn), 4),
                    W_over_k2=round(res["W"] / (k * k), 4),
                    max_d=res["max_d"],
                    max_d_over_d0=round(res["max_d"] / d0, 4),
                    prods=res["prods"],
                    blocks=res["blocks"],
                    fallbacks=res["fallbacks"],
                )
            )
            print(
                f"{k:3d} {mode:>12s} | {res['R']:4d} {res['R']/lgn:6.3f} {res['R']/k:6.3f} | "
                f"{res['W']:7d} {res['W']/(d0*lgn):9.3f} {res['max_d']/d0:7.3f} {res['prods']:6d}",
                flush=True,
            )

    print("\n=== T45 Part 1C: Biased p_P phase transition (tries=1, 16 seeds) ===")
    p_grid = (0.0, 0.25, 0.5, 0.75, 0.85, 0.90, 0.95, 0.98, 1.0)
    for k in (8, 16, 32, 48):
        p, lab0, n, d0, r2f, lgn = tier_cache[k]
        parts = []
        for pP in p_grid:
            Rs = []
            Ws = []
            Mds = []
            Ps = []
            n_s = 1 if pP in (0.0, 1.0) else 16
            for seed in range(n_s):
                res = core.run_hybrid(
                    p, lab0, rng=random.Random(100 + seed), tries=1, p_P=pP, completion_mode="random"
                )
                Rs.append(res["R"])
                Ws.append(res["W"])
                Mds.append(res["max_d"] / d0)
                Ps.append(res["prods"])
            sr = summarize(Rs)
            sw = summarize([w / (d0 * lgn) for w in Ws])
            bias_rows.append(
                dict(
                    k=k,
                    n=n,
                    d0=d0,
                    p_P=pP,
                    n_seeds=n_s,
                    R_mean=round(sr["mean"], 4),
                    R_median=round(sr["median"], 4),
                    R_max=int(sr["max"]),
                    R_mean_over_log2n=round(sr["mean"] / lgn, 4),
                    W_norm_mean=round(sw["mean"], 4),
                    maxd_over_d0_max=round(max(Mds), 4),
                    prods_mean=round(statistics.fmean(Ps), 2),
                )
            )
            parts.append(f"{pP:.2f}:{sr['mean']:.1f}({int(sr['max'])})")
        print(f"k={k:2d}: " + "  ".join(parts), flush=True)

    # Part 1D: Round-by-round interior-release telemetry at k=32
    p32, lab32, n32, d032, _, _ = tier_cache[32]
    k32_t1 = [r for r in seed_rows if r["k"] == 32 and r["tries"] == 1]
    k32_t1_sorted = sorted(k32_t1, key=lambda r: (r["R"], r["W"]))
    best_seed = k32_t1_sorted[0]["seed"]
    med_seed = k32_t1_sorted[len(k32_t1_sorted) // 2]["seed"]
    worst_seed = k32_t1_sorted[-1]["seed"]

    telemetry = {}
    for label, kwargs in [
        (f"tries1_best_seed_{best_seed}", dict(rng=random.Random(best_seed), tries=1, completion_mode="random")),
        (f"tries1_median_seed_{med_seed}", dict(rng=random.Random(med_seed), tries=1, completion_mode="random")),
        (f"tries1_worst_seed_{worst_seed}", dict(rng=random.Random(worst_seed), tries=1, completion_mode="random")),
        ("tries16_seed_9", dict(rng=random.Random(9), tries=16, completion_mode="random")),
        ("all_P", dict(rng=random.Random(0), tries=1, completion_mode="all_P")),
        ("all_Q", dict(rng=random.Random(0), tries=1, completion_mode="all_Q")),
        ("parity_best", dict(rng=random.Random(0), tries=1, completion_mode="parity_best")),
    ]:
        res = core.run_hybrid(p32, lab32, record_rounds=True, verify_oracle=True, **kwargs)
        telemetry[label] = dict(
            R=res["R"],
            W=res["W"],
            max_d=res["max_d"],
            prods=res["prods"],
            rounds=res["rounds"],
        )

    def write_csv(filename: str, rows: list[dict]):
        path = os.path.join(HERE, filename)
        with open(path, "w", newline="") as f:
            w = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
            w.writeheader()
            w.writerows(rows)

    write_csv("t45_seed_runs.csv", seed_rows)
    write_csv("t45_distribution.csv", dist_rows)
    write_csv("t45_deterministic.csv", det_rows)
    write_csv("t45_bias_sweep.csv", bias_rows)
    with open(os.path.join(HERE, "t45_k32_telemetry.json"), "w") as f:
        json.dump(telemetry, f, indent=2)
    print("\nSaved T45 CSV/JSON outputs.")


if __name__ == "__main__":
    main()
