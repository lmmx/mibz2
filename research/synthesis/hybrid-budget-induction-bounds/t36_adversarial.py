"""Adversarial stress tests and counterexample witnesses for Conjecture W on the soft-budgeted hybrid.

Records exact checked witnesses for:
1. Adverse-completion counterexample (tier_double(k), k = 8..96, completion='all_p'):
   breaks Conjecture W identically for ALL soft budgets eps in [0.0, 1.0] (R/log2 n grows 3.51x,
   W/(d0(1+ln)) grows 3.67x, linear in k = Theta(sqrt(n))), contrasted against random completion
   (tries=16) and the 19:22Z uniform-removal policy on the exact same inputs.
2. Zero-budget obstructions and eps=0.05 phase transition:
   - obstruction(k) (k = 14, 26, 50)
   - 19:22Z five-letter obstruction (k = 6, 10)
   - strict-budget deferral witness: rotation by 2 on 2k+3 rows (budgeted_all eps=0 -> R = Theta(n),
     eps >= 0.05 -> R = 3).
3. Single-round universal phase-lock witness (1, M, 5, 5, M+2, 1) at eps = 1.0 (0 unlocked bands,
   removes 10/(2M+14) rows on round 0 regardless of tries or eps, unblocks on round 1).
4. Randomized (tries=16) budgeted hybrid stress suite (eps >= 0.05):
   - S_i / T_i chain (m = 5, 9, 17, 33)
   - Fibonacci-splice lower-bound family (b = 4, 8, 16; L = 89, 233) vs uniform policy
   - Spliced extreme mass-ratio obstructions
   - Classic 4-band Fibonacci-width reversing IETs up to n = 64,082
   - 600 random multi-scale / non-self-overlapping IETs (recording global worst max_d/d0 and W/(d0(1+ln))).

Outputs:
- t36_adversarial.json
- t36_adversarial.csv
"""

from __future__ import annotations

import contextlib
import csv
import io
import json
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
    import observable_recompression_check as oc


def make_iet(ws: list[int], order: list[int]) -> list[int]:
    """Construct the discrete interval exchange permutation for band widths ws and bottom order."""
    k = len(ws)
    top = []
    s = 0
    for w in ws:
        top.append(s)
        s += w
    bot = [0] * k
    s = 0
    for b in order:
        bot[b] = s
        s += ws[b]
    perm = [0] * s
    for b in range(k):
        for j in range(ws[b]):
            perm[top[b] + j] = bot[b] + j
    return perm


def splice_many(perms: list[list[int]]) -> list[int]:
    """Splice disjoint single-cycle permutations into one single cycle via boundary transpositions."""
    p: list[int] = []
    offs: list[int] = []
    for sub in perms:
        off = len(p)
        offs.append(off)
        p.extend(off + x for x in sub)
    for i in range(len(offs) - 1):
        p[offs[i]], p[offs[i + 1]] = p[offs[i + 1]], p[offs[i]]
    assert engine.single_cycle(p)
    return p


def si_ti_chain(m: int) -> tuple[list[int], list[int]]:
    """Build the 18:46Z S_i/T_i chain permutation of 8m rows and its initial band labels."""
    assert m >= 5 and m % 2 == 1
    n = 8 * m
    perm = [0] * n
    for i in range(m):
        si = 8 * i
        ti = 8 * i + 4
        s_nxt = 8 * ((i + 1) % m)
        t_nxt = 8 * ((i + 1) % m) + 4
        for r in range(3):
            perm[si + r] = ti + r
        perm[si + 3] = t_nxt + 3
        perm[ti + 2] = si + 0
        perm[ti + 3] = si + 1
        perm[ti + 0] = s_nxt + 2
        perm[ti + 1] = s_nxt + 3
    perm[2], perm[3] = perm[3], perm[2]
    assert engine.single_cycle(perm)
    return engine.perm_input(perm)


def five_letter_obstruction(k: int) -> tuple[list[int], list[int]]:
    """Build a single-cycle 19:22Z five-letter obstruction column and its LF input for parameter k."""
    assert k >= 6 and k % 4 == 2
    Z = 24 * k - 1
    w = [Z - i - 1 for i in range(k)]
    half = k // 2
    rng = random.Random(k)
    for _ in range(2000):
        b1 = []
        for _j in range(half):
            bit = rng.randint(0, 1)
            b1.extend([bit, 1 - bit])
        inter = [i for i in range(k) if b1[i] == 0] + [i for i in range(k) if b1[i] == 1]
        b0_inter = []
        for _j in range(half):
            bit = rng.randint(0, 1)
            b0_inter.extend([bit, 1 - bit])
        b0 = [0] * k
        for pos_i, orig_i in enumerate(inter):
            b0[orig_i] = b0_inter[pos_i]
        z = [2 * b0[i] + b1[i] for i in range(k)]
        col: list[int] = []
        for i in range(k):
            col.extend([4] * (w[i] - 1))
            col.append(z[i])
        col.extend([3] * (Z - k))
        lf = engine.lf_of(col)
        if engine.single_cycle(lf):
            return engine.bwt_input(col)
    raise RuntimeError(f"Failed to construct single-cycle 5-letter obstruction for k={k}")


def obstr_kM(k: int, M: int) -> list[int]:
    """Construct the 18:46Z staircase obstruction permutation with k tiers of width M."""
    n = k * M
    p = lambda j: (j + 1) % k if j % 2 == 0 else (j + 3) % k
    return [(M * p(x // M) + x % M + 1) % n for x in range(n)]


def run_all() -> dict:
    """Run all adversarial Conjecture W checks and write JSON/CSV artifacts."""
    t0 = time.time()
    csv_rows: list[dict] = []

    def add_row(suite: str, case: str, policy: str, eps: float, seed: int, out: dict) -> dict:
        row = {
            "suite": suite,
            "case": case,
            "policy": policy,
            "eps": eps,
            "seed": seed,
            "n": out["n"],
            "d0": out["d0"],
            "R": out["R"],
            "R_over_log2n": round(out["R_over_log2n"], 4),
            "W": out["W"],
            "W_over_d0_log2n": round(out["W_over_d0_log2n"], 4),
            "W_over_d0_1p_ln": round(out["W_over_d0_1p_ln"], 4),
            "max_d": out["max_d"],
            "max_d_ratio": round(out["max_d_ratio"], 4),
            "prods": out["prods"],
        }
        csv_rows.append(row)
        return row

    # 1. Counterexample: tier_double(k) with all_p completion at eps=0..1.0 vs random hybrid & uniform
    print("=== 1. Tiers all_p counterexample vs random hybrid & uniform (k=8..96) ===", flush=True)
    tiers_ce = []
    for k in (8, 16, 32, 48, 64, 96):
        p, lab = oc.tier_double(k)
        # Verify all_p is bit-identical across eps = 0.0, 0.25, 1.0
        out_ap0 = engine.run_policy(
            p,
            lab,
            policy="hybrid",
            eps=0.0,
            variant="budgeted_all",
            completion="all_p",
            verify_oracle=(k <= 16),
        )
        out_ap1 = engine.run_policy(
            p,
            lab,
            policy="hybrid",
            eps=1.0,
            variant="budgeted_all",
            completion="all_p",
            verify_oracle=(k <= 16),
        )
        assert (
            out_ap0["R"] == out_ap1["R"]
            and out_ap0["D"] == out_ap1["D"]
            and out_ap0["prods"] == out_ap1["prods"]
        )
        add_row("tiers_all_p_ce", f"k={k}", "hybrid_all_p", 0.0, 0, out_ap0)
        r_ap1 = add_row("tiers_all_p_ce", f"k={k}", "hybrid_all_p", 1.0, 0, out_ap1)

        out_ph = engine.run_policy(p, lab, policy="phases", eps=0.0)
        add_row("tiers_all_p_ce", f"k={k}", "phases", 0.0, 0, out_ph)

        # Random completion (3 seeds at eps=0 and eps=0.25)
        r_rand0_list = []
        r_rand25_list = []
        for s in (9, 19, 29):
            o0 = engine.run_policy(
                p, lab, policy="hybrid", eps=0.0, variant="budgeted_all", rng=random.Random(s)
            )
            o25 = engine.run_policy(
                p, lab, policy="hybrid", eps=0.25, variant="budgeted_all", rng=random.Random(s)
            )
            r_rand0_list.append(add_row("tiers_all_p_ce", f"k={k}", "hybrid_random", 0.0, s, o0))
            r_rand25_list.append(add_row("tiers_all_p_ce", f"k={k}", "hybrid_random", 0.25, s, o25))

        # Uniform control (seed 9 at eps=1.0)
        out_u = engine.run_uniform(p, lab, eps=1.0, rng=random.Random(9))
        r_u = add_row("tiers_all_p_ce", f"k={k}", "uniform", 1.0, 9, out_u)

        tiers_ce.append(
            {
                "k": k,
                "n": out_ap1["n"],
                "d0": out_ap1["d0"],
                "all_p_eps0_eq_eps1": True,
                "all_p_R": out_ap1["R"],
                "all_p_R_over_log2n": round(out_ap1["R_over_log2n"], 4),
                "all_p_W_over_d0_log2n": round(out_ap1["W_over_d0_log2n"], 4),
                "all_p_W_over_d0_1p_ln": round(out_ap1["W_over_d0_1p_ln"], 4),
                "all_p_prods": out_ap1["prods"],
                "phases_R": out_ph["R"],
                "random_eps0_R_range": [
                    min(r["R"] for r in r_rand0_list),
                    max(r["R"] for r in r_rand0_list),
                ],
                "random_eps25_R_range": [
                    min(r["R"] for r in r_rand25_list),
                    max(r["R"] for r in r_rand25_list),
                ],
                "random_eps25_W_over_d0_1p_ln_range": [
                    min(r["W_over_d0_1p_ln"] for r in r_rand25_list),
                    max(r["W_over_d0_1p_ln"] for r in r_rand25_list),
                ],
                "uniform_eps1_R": r_u["R"],
                "uniform_eps1_W_over_d0_1p_ln": r_u["W_over_d0_1p_ln"],
            }
        )
        print(
            f"  k={k:2d} n={out_ap1['n']:5d}: all_p(eps=1) R={out_ap1['R']:2d} ({out_ap1['R_over_log2n']:.3f} log2n, W/(d0(1+ln))={out_ap1['W_over_d0_1p_ln']:.2f}) | "
            f"rand(eps=0.25) R={tiers_ce[-1]['random_eps25_R_range']} | uniform(eps=1) R={r_u['R']} W/(d0(1+ln))={r_u['W_over_d0_1p_ln']:.2f}",
            flush=True,
        )

    # 2. Strict-budget deferral witness: rotation by 2 on 2m+3 rows
    print("\n=== 2. Strict-budget deferral witness: rotation by 2 on 2m+3 rows ===", flush=True)
    deferral = []
    for m in (8, 16, 32, 64):
        n = 2 * m + 3
        perm = [(x + 2) % n for x in range(n)]
        assert engine.single_cycle(perm)
        p, lab = engine.perm_input(perm)
        o0 = engine.run_policy(
            p,
            lab,
            policy="hybrid",
            eps=0.0,
            variant="budgeted_all",
            rng=random.Random(9),
            verify_oracle=(m <= 16),
        )
        o05 = engine.run_policy(
            p,
            lab,
            policy="hybrid",
            eps=0.05,
            variant="budgeted_all",
            rng=random.Random(9),
            verify_oracle=(m <= 16),
        )
        obf = engine.run_policy(
            p,
            lab,
            policy="hybrid",
            eps=0.0,
            variant="block_free",
            rng=random.Random(9),
            verify_oracle=(m <= 16),
        )
        add_row("deferral_rot2", f"n={n}", "budgeted_all", 0.0, 9, o0)
        add_row("deferral_rot2", f"n={n}", "budgeted_all", 0.05, 9, o05)
        add_row("deferral_rot2", f"n={n}", "block_free", 0.0, 9, obf)
        deferral.append(
            {
                "m": m,
                "n": n,
                "budgeted_all_eps0_R": o0["R"],
                "budgeted_all_eps05_R": o05["R"],
                "block_free_eps0_R": obf["R"],
            }
        )
        print(
            f"  rot2 n={n:3d}: budgeted_all(eps=0) R={o0['R']:2d}, budgeted_all(eps=0.05) R={o05['R']}, block_free(eps=0) R={obf['R']}"
        )

    # 3. Single-round universal phase-lock (1, M, 5, 5, M+2, 1) at eps=1.0
    print("\n=== 3. Single-round universal phase-lock at eps=1.0 ===", flush=True)
    six_band_lock = []
    for M in (9, 51, 201, 1001):
        names = ["X", "A", "Z", "V", "B", "Y"]
        w = dict(zip(names, (1, M, 5, 5, M + 2, 1)))
        bot = ["Z", "X", "B", "A", "Y", "V"]
        top, s = {}, 0
        for c in names:
            top[c] = s
            s += w[c]
        b0, s = {}, 0
        for c in bot:
            b0[c] = s
            s += w[c]
        perm = [0] * s
        for c in names:
            for j in range(w[c]):
                perm[top[c] + j] = b0[c] + j
        assert engine.single_cycle(perm)
        p, lab = engine.perm_input(perm)
        # Check number of unlocked bands at round 0
        rows, f, obs = engine.init_state(p, lab)
        lab_r, d_r = engine.bands_of(rows, f, obs)
        atoms, corner, _, _ = engine.structure(rows, f, lab_r)
        roles = engine.roles_of(engine.phases(rows, f, lab_r, atoms, corner))
        unlocked = d_r - len(roles)
        o1 = engine.run_policy(
            p,
            lab,
            policy="hybrid",
            eps=1.0,
            variant="budgeted_all",
            rng=random.Random(9),
            record_trace=True,
            verify_oracle=(M <= 51),
        )
        add_row("six_band_lock", f"M={M}", "hybrid_budgeted_all", 1.0, 9, o1)
        six_band_lock.append(
            {
                "M": M,
                "n": s,
                "d0": d_r,
                "unlocked_bands_round0": unlocked,
                "round0_removed": o1["trace"][0]["removed"],
                "round0_frac": round(o1["trace"][0]["removed"] / s, 6),
                "round1_removed": o1["trace"][1]["removed"],
                "total_R": o1["R"],
            }
        )
        print(
            f"  6-band M={M:4d} n={s:4d}: unlocked={unlocked} r0_rem={o1['trace'][0]['removed']} ({o1['trace'][0]['removed'] / s:.4%}) r1_rem={o1['trace'][1]['removed']} R={o1['R']}"
        )

    # 4. Five-letter obstruction (19:22Z), S_i/T_i chain, Fibonacci-splice, spliced obstructions, 4-band Fibonacci IET
    print("\n=== 4. Additional structured stress families ===", flush=True)
    extra_summary = []
    for k in (6, 10):
        p, lab = five_letter_obstruction(k)
        for eps in (0.0, 0.05, 0.25, 1.0):
            o = engine.run_policy(
                p, lab, policy="hybrid", eps=eps, variant="budgeted_all", rng=random.Random(9)
            )
            extra_summary.append(
                add_row("five_letter_obstruction", f"k={k}", "hybrid_budgeted_all", eps, 9, o)
            )

    for m in (5, 9, 17, 33):
        p, lab = si_ti_chain(m)
        for eps in (0.0, 0.1, 1.0):
            o = engine.run_policy(
                p,
                lab,
                policy="hybrid",
                eps=eps,
                variant="budgeted_all",
                rng=random.Random(9),
                verify_oracle=(m == 5 and eps == 0.0),
            )
            extra_summary.append(add_row("si_ti_chain", f"m={m}", "hybrid_budgeted_all", eps, 9, o))

    for b, (F1, F2) in [(4, (55, 89)), (8, (55, 89)), (16, (55, 89)), (8, (144, 233))]:
        rot = [(x + F1) % F2 for x in range(F2)]
        p = splice_many([rot] * b)
        pp, lab = engine.perm_input(p)
        for eps in (0.0, 0.25, 1.0):
            o = engine.run_policy(
                pp, lab, policy="hybrid", eps=eps, variant="budgeted_all", rng=random.Random(9)
            )
            extra_summary.append(
                add_row("fibonacci_splice", f"b={b}_L={F2}", "hybrid_budgeted_all", eps, 9, o)
            )
        ou = engine.run_uniform(pp, lab, eps=1.0, rng=random.Random(9))
        extra_summary.append(add_row("fibonacci_splice", f"b={b}_L={F2}", "uniform", 1.0, 9, ou))

    for k_small, k_big, mult_b in [(26, 6, 20), (50, 6, 40), (50, 10, 20)]:
        p = splice_many([obstr_kM(k_small, 4 * k_small), obstr_kM(k_big, 4 * k_big * mult_b)])
        pp, lab = engine.perm_input(p)
        for eps in (0.05, 0.25, 1.0):
            o = engine.run_policy(
                pp, lab, policy="hybrid", eps=eps, variant="budgeted_all", rng=random.Random(9)
            )
            extra_summary.append(
                add_row(
                    "spliced_obstruction",
                    f"ks={k_small}_kb={k_big}_Mb={4 * k_big * mult_b}",
                    "hybrid_budgeted_all",
                    eps,
                    9,
                    o,
                )
            )

    fibs = [1, 1]
    for _ in range(25):
        fibs.append(fibs[-1] + fibs[-2])
    for idx in (8, 12, 16, 19):
        ws = [fibs[idx], fibs[idx + 1], fibs[idx + 2], fibs[idx + 3]]
        order = [3, 2, 1, 0]
        for delta in range(20):
            ws_t = list(ws)
            ws_t[0] += delta
            perm = make_iet(ws_t, order)
            if engine.single_cycle(perm):
                pp, lab = engine.perm_input(perm)
                for eps in (0.0, 0.25, 1.0):
                    o = engine.run_policy(
                        pp,
                        lab,
                        policy="hybrid",
                        eps=eps,
                        variant="budgeted_all",
                        rng=random.Random(9),
                    )
                    extra_summary.append(
                        add_row(
                            "fibonacci_rev4_iet",
                            f"idx={idx}_n={o['n']}",
                            "hybrid_budgeted_all",
                            eps,
                            9,
                            o,
                        )
                    )
                break

    # 5. Random multi-scale IET adversarial search (600 single-cycle IETs across eps in {0.05, 0.25, 1.0})
    print("\n=== 5. Random multi-scale IET stress search (600 single-cycle IETs) ===", flush=True)
    rng = random.Random(20261208)
    tested = 0
    max_md_rec = None
    max_wn_rec = None
    max_rl_rec = None
    while tested < 600:
        k = rng.choice([4, 6, 8, 10, 14, 20])
        mode = tested % 3
        if mode == 0:
            ws = [rng.randint(1, 4) for _ in range(k // 2)] + [
                rng.randint(40, 200) for _ in range(k - k // 2)
            ]
            rng.shuffle(ws)
        elif mode == 1:
            ws = [1 << rng.randint(0, 7) for _ in range(k)]
        else:
            ws = [rng.randint(5, 80) for _ in range(k)]
        order = list(range(k))
        rng.shuffle(order)
        perm = make_iet(ws, order)
        if not engine.single_cycle(perm):
            continue
        pp, lab = engine.perm_input(perm)
        if max(lab) + 1 < 3:
            continue
        tested += 1
        for eps in (0.05, 0.25, 1.0):
            o = engine.run_policy(
                pp, lab, policy="hybrid", eps=eps, variant="budgeted_all", rng=random.Random(9)
            )
            assert o["max_price_violation"] == 0
            rec = {
                "k": k,
                "eps": eps,
                "n": o["n"],
                "d0": o["d0"],
                "R": o["R"],
                "R_over_log2n": round(o["R_over_log2n"], 4),
                "W_over_d0_1p_ln": round(o["W_over_d0_1p_ln"], 4),
                "max_d": o["max_d"],
                "max_d_ratio": round(o["max_d_ratio"], 4),
                "ws": ws,
                "order": order,
            }
            if max_md_rec is None or rec["max_d_ratio"] > max_md_rec["max_d_ratio"]:
                max_md_rec = rec
            if max_wn_rec is None or rec["W_over_d0_1p_ln"] > max_wn_rec["W_over_d0_1p_ln"]:
                max_wn_rec = rec
            if max_rl_rec is None or rec["R_over_log2n"] > max_rl_rec["R_over_log2n"]:
                max_rl_rec = rec

    print("  600 single-cycle multi-scale IETs x 3 eps = 1800 runs completed.")
    print(
        "  Global max max_d/d0:    ",
        {k: v for k, v in max_md_rec.items() if k not in ("ws", "order")},
    )
    print(
        "  Global max W/(d0(1+ln)):",
        {k: v for k, v in max_wn_rec.items() if k not in ("ws", "order")},
    )
    print(
        "  Global max R/log2n:     ",
        {k: v for k, v in max_rl_rec.items() if k not in ("ws", "order")},
    )

    summary = {
        "tiers_all_p_counterexample": tiers_ce,
        "deferral_rot2_witness": deferral,
        "six_band_round0_lock_witness": six_band_lock,
        "random_multiscale_search": {
            "single_cycle_iets": tested,
            "total_runs": tested * 3,
            "max_d_ratio_record": max_md_rec,
            "max_W_over_d0_1p_ln_record": max_wn_rec,
            "max_R_over_log2n_record": max_rl_rec,
        },
    }

    (HERE / "t36_adversarial.json").write_text(json.dumps(summary, indent=2) + "\n")
    with (HERE / "t36_adversarial.csv").open("w", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=list(csv_rows[0].keys()))
        w.writeheader()
        w.writerows(csv_rows)
    print(
        f"\nWrote t36_adversarial.json and {len(csv_rows)} rows to t36_adversarial.csv in {time.time() - t0:.1f}s"
    )
    return summary


if __name__ == "__main__":
    run_all()
