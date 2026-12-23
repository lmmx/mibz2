"""Score a complete, verified cooperative bundle for bench-factorial-v5-i9.

Frozen Resolution-V design: 2^(5-1)_V (I = -R*B*S*M*P) over R, B, S, M, P (F and X dropped).
Computes per-arm paired geometric mean ratios vs arm00_BASE across the 16 interleaved rounds,
all 5 unaliased main effects and all 10 unaliased 2FIs on ln(wall) with 95% t-CIs (df = 15),
overlap comparison on arm15_RBSM vs plan.py (COMPOSITION_OVERLAP_ALPHA = 0.1641), breadth
guardrail checks against #3822's 1.5% secondary-loss envelope, and the selected S*.
"""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "bench"))
import coop_measure as measure  # noqa: E402

PLAN = ROOT / "bench/cooperative/bench-factorial-v5-i9.json"
PRED = HERE / "prediction.json"

CORPORA = {
    "wikidata": dict(
        role="primary",
        out_bytes={1: 209_700_196, 10: 838_800_784},
        digest="a8830caee5c511a6",
    ),
    "text": dict(
        role="guardrail",
        out_bytes={1: 63_501_400, 10: 63_501_400},
        digest="826eacf18008d332",
    ),
    "runs": dict(
        role="guardrail",
        out_bytes={1: 20_003_552, 10: 20_003_552},
        digest="0836604d6a8dbb0b",
    ),
    "pattern": dict(
        role="guardrail",
        out_bytes={1: 39_200_000, 10: 39_200_000},
        digest="7a63ce698ad422c9",
    ),
    "records": dict(
        role="guardrail",
        out_bytes={1: 9_600_000, 10: 9_600_000},
        digest="c0438d80f5ae7ca5",
    ),
    "random": dict(
        role="guardrail",
        out_bytes={1: 8_000_000, 10: 8_000_000},
        digest="e5b9c8cd76497abb",
    ),
}

T_CRIT_95 = {
    1: 12.7062,
    2: 4.3027,
    3: 3.1824,
    4: 2.7764,
    5: 2.5706,
    6: 2.4469,
    7: 2.3646,
    8: 2.3060,
    9: 2.2622,
    10: 2.2281,
    11: 2.2010,
    12: 2.1788,
    15: 2.1314,
    19: 2.0930,
    23: 2.0687,
}

# Frozen Resolution-V 2^(5-1)_V: idx = R + 2*B + 4*S + 8*M, P = R^B^S^M (I = -R*B*S*M*P).
FACTORS = ("R", "B", "S", "M", "P")
TWO_FI_PAIRS = (
    ("R", "B"),
    ("R", "S"),
    ("R", "M"),
    ("R", "P"),
    ("B", "S"),
    ("B", "M"),
    ("B", "P"),
    ("S", "M"),
    ("S", "P"),
    ("M", "P"),
)
RBSM_2FIS = ("RB", "RS", "RM", "BS", "BM", "SM")


def arm_signs(idx: int) -> dict[str, int]:
    """Return {-1, +1} factor levels for Yates arm index 0..15."""
    r = (idx >> 0) & 1
    b = (idx >> 1) & 1
    s = (idx >> 2) & 1
    m = (idx >> 3) & 1
    p = r ^ b ^ s ^ m
    bits = {"R": r, "B": b, "S": s, "M": m, "P": p}
    return {k: (1 if v else -1) for k, v in bits.items()}


def yates_columns() -> tuple[list[tuple[str, list[int]]], list[tuple[str, list[int]]]]:
    """Return the 15 mutually orthogonal (-1, +1) contrast vectors (5 mains + 10 2FIs)."""
    signs = [arm_signs(i) for i in range(16)]
    mains = [(f, [s[f] for s in signs]) for f in FACTORS]
    two_fis = [(f"{a}{b}", [s[a] * s[b] for s in signs]) for a, b in TWO_FI_PAIRS]
    all_cols = [v for _, v in mains + two_fis]
    for i, a in enumerate(all_cols):
        assert sum(a) == 0, f"column {i} not balanced"
        for j in range(i + 1, len(all_cols)):
            dot = sum(x * y for x, y in zip(a, all_cols[j]))
            assert dot == 0, f"columns {i},{j} not orthogonal (dot={dot})"
    return mains, two_fis


def ci_log_mean(vals: list[float]) -> tuple[float, float, float]:
    """Return (gmean, lo95, hi95) from log-scale round contrasts."""
    n = len(vals)
    mean = sum(vals) / n
    if n < 2:
        val = math.exp(mean)
        return val, val, val
    var = sum((x - mean) ** 2 for x in vals) / (n - 1)
    se = math.sqrt(var / n)
    tcrit = T_CRIT_95.get(n - 1, 1.96)
    return math.exp(mean), math.exp(mean - tcrit * se), math.exp(mean + tcrit * se)


def split_arm(arm: str) -> tuple[str, str]:
    """Split an arm specification into (build, short_name)."""
    short = arm.split("@", 1)[0]
    if short.startswith("d_"):
        return "default", short[2:]
    if short.startswith("j_"):
        return "jcc32", short[2:]
    raise ValueError(f"unexpected arm name: {arm}")


def score_bundle(plan: dict, batches: list[dict], pred: dict | None = None) -> dict:
    """Verify and score a complete cooperative bundle for bench-factorial-v5-i9."""
    if pred is None:
        pred = json.loads(PRED.read_text())
    samples = measure.verify_grid(plan, batches)
    arm_names = [a["name"] for a in pred["arms"]]
    alpha_pred = float(pred["overlap_alpha"])
    envelope = float(pred["secondary_loss_envelope"])
    rss_ceil = float(pred["rss_ceiling"])

    data: dict[str, dict[str, dict[int, dict[int, dict[str, dict]]]]] = {
        "default": {},
        "jcc32": {},
    }
    for s in samples:
        build, aname = split_arm(s["arm"])
        stem = Path(s["file"]).stem
        t = int(s["threads"])
        r = int(s["round"])
        data[build].setdefault(stem, {}).setdefault(t, {}).setdefault(r, {})[aname] = s

    mains_cols, two_fi_cols = yates_columns()
    results: dict[str, dict] = {"builds": {}, "overlap": {}, "hard_gates": []}

    for build in ("default", "jcc32"):
        b_out: dict[str, dict] = {"cells": {}, "yates": {}}
        for stem, cinfo in CORPORA.items():
            if stem not in data[build]:
                continue
            for t in sorted(data[build][stem]):
                rounds_map = data[build][stem][t]
                r_ids = sorted(rounds_map)
                cell_arms: dict[str, dict] = {}
                out_bytes = cinfo["out_bytes"][t]
                for aname in arm_names:
                    ratios = [
                        rounds_map[r][aname]["wall"] / rounds_map[r]["arm00_BASE"]["wall"]
                        for r in r_ids
                    ]
                    gm, lo, hi = ci_log_mean([math.log(x) for x in ratios])
                    w_med = median(rounds_map[r][aname]["wall"] for r in r_ids)
                    rss_ratio = (
                        max(rounds_map[r][aname]["rss_kb"] for r in r_ids)
                        / max(rounds_map[r]["arm00_BASE"]["rss_kb"] for r in r_ids)
                    )
                    cell_arms[aname] = dict(
                        wall_ms=w_med * 1000.0,
                        gb_s=(out_bytes / 1e9) / w_med,
                        ratio_gmean=gm,
                        ci95=[lo, hi],
                        rss_peak_ratio=rss_ratio,
                    )
                    if rss_ratio > rss_ceil:
                        results["hard_gates"].append(
                            f"{build}/{stem}/{t}T/{aname}: RSS {rss_ratio:.4f} > {rss_ceil}"
                        )
                b_out["cells"][f"{stem}:{t}T"] = cell_arms

        for key in ("wikidata:10T", "wikidata:1T"):
            stem, t_str = key.split(":")
            t = int(t_str[:-1])
            if stem not in data[build] or t not in data[build][stem]:
                continue
            rounds_map = data[build][stem][t]
            r_ids = sorted(rounds_map)
            yates_key: dict[str, dict] = {"main": {}, "2fi": {}}
            for group_name, cols in (("main", mains_cols), ("2fi", two_fi_cols)):
                for label, vec in cols:
                    effs = [
                        sum(
                            vec[i] * math.log(rounds_map[r][arm_names[i]]["wall"])
                            for i in range(16)
                        )
                        / 8.0
                        for r in r_ids
                    ]
                    gm, lo, hi = ci_log_mean(effs)
                    yates_key[group_name][label] = dict(
                        log_mean=sum(effs) / len(effs),
                        ratio_gmean=gm,
                        ci95=[lo, hi],
                    )
            b_out["yates"][key] = yates_key

        if "wikidata:10T" in b_out["yates"]:
            ym = b_out["yates"]["wikidata:10T"]["main"]
            y2 = b_out["yates"]["wikidata:10T"]["2fi"]
            sum_pos_rbsm = sum(max(0.0, -ym[f]["log_mean"]) for f in ("R", "B", "S", "M"))
            combo = b_out["cells"]["wikidata:10T"]["arm15_RBSM"]["ratio_gmean"]
            actual_combo_saving = -math.log(combo)
            rbsm_2fi_sum = sum(y2[lbl]["log_mean"] for lbl in RBSM_2FIS)
            measured_alpha = (
                1.0 - (actual_combo_saving / sum_pos_rbsm) if sum_pos_rbsm > 1e-9 else None
            )
            results["overlap"][build] = dict(
                sum_pos_rbsm_log=sum_pos_rbsm,
                actual_combo_saving_log=actual_combo_saving,
                expected_penalty_log=alpha_pred * sum_pos_rbsm,
                measured_rbsm_2fi_sum_log=rbsm_2fi_sum,
                predicted_alpha=alpha_pred,
                measured_alpha=measured_alpha,
                alpha_diff=(measured_alpha - alpha_pred) if measured_alpha is not None else None,
            )

        results["builds"][build] = b_out

    # Selection rule for S* (both builds, #3822 1.5% secondary-loss envelope).
    selected: list[str] = []
    factor_decisions: dict[str, str] = {}
    yd = results["builds"]["default"]["yates"]["wikidata:10T"]
    yj = results["builds"]["jcc32"]["yates"]["wikidata:10T"]
    yd1 = results["builds"]["default"]["yates"].get("wikidata:1T", {})
    yj1 = results["builds"]["jcc32"]["yates"].get("wikidata:1T", {})

    for f in FACTORS:
        md, mj = yd["main"][f], yj["main"][f]
        both_x4_win = (md["ratio_gmean"] < 1.0) and (mj["ratio_gmean"] < 1.0)
        one_ci_win_no_reg = (
            (md["ci95"][1] < 1.0 and mj["ci95"][0] <= 1.0)
            or (mj["ci95"][1] < 1.0 and md["ci95"][0] <= 1.0)
        )
        x1_win_no_x4_reg = (
            bool(yd1 and yj1)
            and yd1["main"][f]["ratio_gmean"] < 1.0
            and yj1["main"][f]["ratio_gmean"] < 1.0
            and md["ci95"][0] <= 1.0
            and mj["ci95"][0] <= 1.0
        )
        if both_x4_win or one_ci_win_no_reg or x1_win_no_x4_reg:
            selected.append(f)
            factor_decisions[f] = "INCLUDE"
        else:
            factor_decisions[f] = "EXCLUDE"

    # Unaliased H33 (B*P) check: admit P with B if conditional effect (main_P + BP) < 0 in both builds.
    if "B" in selected and "P" not in selected:
        cond_d = yd["main"]["P"]["log_mean"] + yd["2fi"]["BP"]["log_mean"]
        cond_j = yj["main"]["P"]["log_mean"] + yj["2fi"]["BP"]["log_mean"]
        if cond_d < 0.0 and cond_j < 0.0:
            selected.append("P")
            factor_decisions["P"] = "INCLUDE (via unaliased BP H33 interaction)"

    s_set = set(selected)
    exact_arm = next((a["name"] for a in pred["arms"] if set(a["on"]) == s_set), None)
    guard_failures: list[str] = []
    if exact_arm is not None:
        for build in ("default", "jcc32"):
            for cell_key, cell_arms in results["builds"][build]["cells"].items():
                stem = cell_key.split(":")[0]
                if CORPORA[stem]["role"] != "guardrail":
                    continue
                ratio = cell_arms[exact_arm]["ratio_gmean"]
                if ratio > envelope:
                    guard_failures.append(f"{build}/{cell_key}/{exact_arm}: {ratio:.4f} > {envelope}")

    results["selection"] = dict(
        selected_factors=selected,
        factor_decisions=factor_decisions,
        exact_measured_arm=exact_arm,
        needs_paired_confirmation=True,
        guardrail_envelope=envelope,
        guardrail_failures=guard_failures,
        verdict=(
            "STOP (hard gate)"
            if results["hard_gates"]
            else ("HOLD (guardrail > 1.5%)" if guard_failures else "PROPOSE_CONFIRMATION")
        ),
    )
    return results


def self_test() -> None:
    """Verify orthogonality, exact main+2FI recovery, H33 selection, guardrail HOLD, and bad hash."""
    plan = json.loads(PLAN.read_text())
    pred = json.loads(PRED.read_text())
    yates_columns()

    true_main = {"R": -0.025, "B": -0.010, "S": -0.010, "M": -0.012, "P": 0.004}
    true_2fi = {"RB": 0.003, "RS": 0.0, "RM": 0.004, "RP": 0.0, "BS": 0.0, "BM": 0.0, "BP": -0.008, "SM": 0.002, "SP": 0.0, "MP": 0.0}

    def make_batches(guard_mult: float = 1.0, bad_hash: bool = False) -> list[dict]:
        batches = []
        for i in range(plan["batches"]):
            samples = []
            for r, f, t, a, k in measure.expected_cells(plan, measure.batch_rounds(plan, i)):
                stem = Path(f).stem
                _, aname = split_arm(a)
                idx = int(aname[3:5])
                sg = arm_signs(idx)
                base_w = 0.100 if stem == "wikidata" and t == 10 else 0.050
                if stem == "wikidata":
                    y = sum(0.5 * true_main[fn] * sg[fn] for fn in FACTORS)
                    y += sum(0.5 * val * sg[p[0]] * sg[p[1]] for p, val in true_2fi.items())
                    y += 0.0004 * (1 if (r % 2 == 0) else -1) * (1 if idx % 3 == 0 else -1)
                    w = base_w * math.exp(y)
                else:
                    w = base_w * (guard_mult if aname != "arm00_BASE" else 1.0)
                h = "deadbeef00000000" if bad_hash and r == 0 and k == 0 else CORPORA[stem]["digest"]
                samples.append(
                    dict(
                        round=r,
                        file=f,
                        threads=t,
                        arm=a,
                        position=k,
                        hash=h,
                        wall=w,
                        cpu=w * t,
                        rss_kb=100_000,
                        termination="success",
                    )
                )
            batches.append(dict(index=i, machine={}, samples=samples))
        return batches

    res = score_bundle(plan, make_batches(), pred)
    assert res["selection"]["verdict"] == "PROPOSE_CONFIRMATION", res["selection"]
    yd = res["builds"]["default"]["yates"]["wikidata:10T"]
    for fn, exp in true_main.items():
        got = yd["main"][fn]["log_mean"]
        assert abs(got - exp) < 1e-3, f"main {fn}: got {got:.5f} != {exp:.5f}"
    for lbl, exp in true_2fi.items():
        got = yd["2fi"][lbl]["log_mean"]
        assert abs(got - exp) < 1e-3, f"2fi {lbl}: got {got:.5f} != {exp:.5f}"
    assert "P" in res["selection"]["selected_factors"], res["selection"]

    # When guardrail exceeds 1.5% on an exact measured arm, HOLD triggers.
    res_g = score_bundle(plan, make_batches(guard_mult=1.02), pred)
    if res_g["selection"]["exact_measured_arm"] is not None:
        assert res_g["selection"]["verdict"] == "HOLD (guardrail > 1.5%)", res_g["selection"]

    try:
        score_bundle(plan, make_batches(bad_hash=True), pred)
    except measure.MeasureError:
        print("v5/score.py --self-test: PASS")
        return
    raise AssertionError("damaged hash was not rejected")


def main() -> int:
    """CLI entrypoint for self-test or scoring a completed bundle directory."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("bundle", nargs="?")
    args = ap.parse_args()
    if args.self_test:
        self_test()
        return 0
    if not args.bundle:
        ap.error("bundle path required unless --self-test")
    plan = json.loads(PLAN.read_text())
    bdir = Path(args.bundle)
    batches = [json.loads(p.read_text()) for p in sorted(bdir.glob("batch-*.json"))]
    print(json.dumps(score_bundle(plan, batches), indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
