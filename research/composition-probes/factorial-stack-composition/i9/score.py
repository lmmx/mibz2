"""Score a complete, verified cooperative bundle for bench-factorial-stack-i9.

Computes per-arm paired geometric mean ratios vs arm00_BASE across the 12 interleaved rounds,
orthogonal Yates main effects and 7 aliased 2FI effects on ln(wall) with 95% t-CIs (df = 11),
overlap comparison against plan.py (COMPOSITION_OVERLAP_ALPHA = 0.1641), breadth guardrail
checks against #3822's 1.5% secondary-loss envelope, and the selected optimal combination S*.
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
import cooperative as coop  # noqa: E402

PLAN = ROOT / "bench/cooperative/bench-factorial-stack-i9.json"
PRED = HERE / "prediction.json"

CORPORA = {
    "wikidata-x4": dict(
        role="primary",
        out_bytes=838_800_784,
        digest="8ce2b0adf3117fb8-0000000000042fc4",
    ),
    "wikidata": dict(
        role="primary",
        out_bytes=209_700_196,
        digest=None,  # verified across all arms by verify_grid; exact constant in clock.rs
    ),
    "text": dict(
        role="guardrail",
        out_bytes=63_501_400,
        digest="303ddb958458827e-0000000000002578",
    ),
    "runs": dict(
        role="guardrail",
        out_bytes=20_003_552,
        digest="43db58570b9e4c4b-0000000000000798",
    ),
    "pattern": dict(
        role="guardrail",
        out_bytes=39_200_000,
        digest="889ac9c7441e2e4d-0000000000001338",
    ),
    "records": dict(
        role="guardrail",
        out_bytes=9_600_000,
        digest="d9d1c9f245de0402-0000000000000f88",
    ),
    "random": dict(
        role="guardrail",
        out_bytes=8_000_000,
        digest="0abf880d752e9281-0000000000000d9c",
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

# Frozen 2^(6-2)_IV design: idx = R + 2*B + 4*S + 8*M, X = R^B^M, P = R^B^S.
FACTORS = ("R", "B", "S", "M", "X", "P")


def arm_signs(idx: int) -> dict[str, int]:
    r = (idx >> 0) & 1
    b = (idx >> 1) & 1
    s = (idx >> 2) & 1
    m = (idx >> 3) & 1
    x = r ^ b ^ m
    p = r ^ b ^ s
    bits = {"R": r, "B": b, "S": s, "M": m, "X": x, "P": p}
    return {k: (1 if v else -1) for k, v in bits.items()}


def yates_columns() -> tuple[list[tuple[str, list[int]]], list[tuple[str, list[int]]], list[tuple[str, list[int]]]]:
    """Return orthogonal (-1, +1) contrast vectors of length 16 for mains, 2FIs, and 3FI residuals."""
    signs = [arm_signs(i) for i in range(16)]
    mains = [(f, [s[f] for s in signs]) for f in FACTORS]
    two_fis = [
        ("RB=MX=SP", [s["R"] * s["B"] for s in signs]),
        ("RM=BX", [s["R"] * s["M"] for s in signs]),
        ("BP=RS", [s["B"] * s["P"] for s in signs]),
        ("BM=RX", [s["B"] * s["M"] for s in signs]),
        ("RP=BS", [s["R"] * s["P"] for s in signs]),
        ("SM=XP", [s["S"] * s["M"] for s in signs]),
        ("SX=MP", [s["S"] * s["X"] for s in signs]),
    ]
    res_3fi = [
        ("BMS=RXP", [s["B"] * s["M"] * s["S"] for s in signs]),
        ("RMS=BXP", [s["R"] * s["M"] * s["S"] for s in signs]),
    ]
    # Assert strict orthogonality of all 15 non-intercept columns.
    all_cols = [v for _, v in mains + two_fis + res_3fi]
    for i, a in enumerate(all_cols):
        assert sum(a) == 0, f"column {i} not balanced"
        for j in range(i + 1, len(all_cols)):
            dot = sum(x * y for x, y in zip(a, all_cols[j]))
            assert dot == 0, f"columns {i},{j} not orthogonal (dot={dot})"
    return mains, two_fis, res_3fi


def ci_log_mean(vals: list[float]) -> tuple[float, float, float]:
    n = len(vals)
    mean = sum(vals) / n
    if n < 2:
        return math.exp(mean), math.exp(mean), math.exp(mean)
    var = sum((x - mean) ** 2 for x in vals) / (n - 1)
    se = math.sqrt(var / n)
    tcrit = T_CRIT_95.get(n - 1, 1.96)
    return math.exp(mean), math.exp(mean - tcrit * se), math.exp(mean + tcrit * se)


def load_arm_names(pred: dict) -> list[str]:
    return [a["name"] for a in pred["arms"]]


def split_arm(arm: str) -> tuple[str, str]:
    short = arm.split("@", 1)[0]
    if short.startswith("d_"):
        return "default", short[2:]
    if short.startswith("j_"):
        return "jcc32", short[2:]
    raise ValueError(f"unexpected arm name: {arm}")


def score_bundle(plan: dict, batches: list[dict], pred: dict | None = None) -> dict:
    if pred is None:
        pred = json.loads(PRED.read_text())
    samples = measure.verify_grid(plan, batches)
    arm_names = load_arm_names(pred)
    alpha_pred = float(pred["overlap_alpha"])
    envelope = float(pred["secondary_loss_envelope"])
    rss_ceil = float(pred["rss_ceiling"])

    # Index samples: data[build][corpus_stem][threads][round][arm_name] = sample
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

    mains_cols, two_fi_cols, res_cols = yates_columns()
    results: dict[str, dict] = {"builds": {}, "overlap": {}, "hard_gates": []}

    for build in ("default", "jcc32"):
        b_out: dict[str, dict] = {"cells": {}, "yates": {}}
        for stem in CORPORA:
            if stem not in data[build]:
                continue
            for t in sorted(data[build][stem]):
                rounds_map = data[build][stem][t]
                r_ids = sorted(rounds_map)
                cell_arms: dict[str, dict] = {}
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
                        gb_s=(CORPORA[stem]["out_bytes"] / 1e9) / w_med,
                        ratio_gmean=gm,
                        ci95=[lo, hi],
                        rss_peak_ratio=rss_ratio,
                    )
                    if rss_ratio > rss_ceil:
                        results["hard_gates"].append(
                            f"{build}/{stem}/{t}T/{aname}: RSS {rss_ratio:.4f} > {rss_ceil}"
                        )
                b_out["cells"][f"{stem}:{t}T"] = cell_arms

        # Yates contrasts on primary cells (wikidata-x4:10T and wikidata:1T)
        for key in ("wikidata-x4:10T", "wikidata:1T"):
            stem, t_str = key.split(":")
            t = int(t_str[:-1])
            if stem not in data[build] or t not in data[build][stem]:
                continue
            rounds_map = data[build][stem][t]
            r_ids = sorted(rounds_map)
            yates_key: dict[str, dict] = {"main": {}, "2fi": {}, "3fi": {}}
            for group_name, cols in (("main", mains_cols), ("2fi", two_fi_cols), ("3fi", res_cols)):
                for label, vec in cols:
                    # Effect = mean(ln wall | +1) - mean(ln wall | -1) = (sum vec_i * ln(w_i)) / 8
                    effs = [
                        sum(vec[i] * math.log(rounds_map[r][arm_names[i]]["wall"]) for i in range(16)) / 8.0
                        for r in r_ids
                    ]
                    gm, lo, hi = ci_log_mean(effs)
                    yates_key[group_name][label] = dict(
                        log_mean=sum(effs) / len(effs),
                        ratio_gmean=gm,
                        ci95=[lo, hi],
                    )
            b_out["yates"][key] = yates_key

        # Overlap comparison vs plan.py alpha = 0.1641 on wikidata-x4:10T
        if "wikidata-x4:10T" in b_out["yates"]:
            ym = b_out["yates"]["wikidata-x4:10T"]["main"]
            sum_pos_main = sum(max(0.0, -ym[f]["log_mean"]) for f in FACTORS)
            combo = b_out["cells"]["wikidata-x4:10T"]["arm15_RBSMXP"]["ratio_gmean"]
            actual_combo_saving = -math.log(combo)
            two_fi_sum = sum(v["log_mean"] for v in b_out["yates"]["wikidata-x4:10T"]["2fi"].values())
            measured_alpha = (
                1.0 - (actual_combo_saving / sum_pos_main) if sum_pos_main > 1e-9 else None
            )
            results["overlap"][build] = dict(
                sum_pos_main_log=sum_pos_main,
                actual_combo_saving_log=actual_combo_saving,
                expected_penalty_log=alpha_pred * sum_pos_main,
                measured_2fi_sum_log=two_fi_sum,
                predicted_alpha=alpha_pred,
                measured_alpha=measured_alpha,
                alpha_diff=(measured_alpha - alpha_pred) if measured_alpha is not None else None,
            )

        results["builds"][build] = b_out

    # Selection rule for S* (both builds, incorporating #3822 1.5% secondary-loss envelope).
    selected: list[str] = []
    factor_decisions: dict[str, str] = {}
    yd = results["builds"]["default"]["yates"].get("wikidata-x4:10T", {})
    yj = results["builds"]["jcc32"]["yates"].get("wikidata-x4:10T", {})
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
            yd1
            and yj1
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

    # Special H33 interaction check: if B is included and BP=RS interaction pulls B+P below B alone.
    if "B" in selected and "P" not in selected:
        bp_d = yd["2fi"]["BP=RS"]["log_mean"]
        bp_j = yj["2fi"]["BP=RS"]["log_mean"]
        p_d = yd["main"]["P"]["log_mean"]
        p_j = yj["main"]["P"]["log_mean"]
        # Conditional effect of turning P ON when B=+1 is (main_P + BP_interaction).
        if (p_d + bp_d) < 0.0 and (p_j + bp_j) < 0.0:
            selected.append("P")
            factor_decisions["P"] = "INCLUDE (via H33 B*P interaction)"

    # Find best measured arm matching S* (or exact arm if S* is one of the 16).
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
    plan = json.loads(PLAN.read_text())
    pred = json.loads(PRED.read_text())
    # Verify Yates orthogonality immediately.
    yates_columns()

    # Synthetic ground-truth main effects: R=-0.03, B=-0.01, S=-0.01, M=-0.012, X=-0.002, P=+0.003
    # plus synthetic H33 interaction BP = -0.006 (so conditional P|B=+1 = -0.003 < 0!).
    true_main = {"R": -0.03, "B": -0.01, "S": -0.01, "M": -0.012, "X": -0.002, "P": 0.003}
    true_bp = -0.006

    def make_batches(guard_mult: float = 1.0, bad_hash: bool = False) -> list[dict]:
        batches = []
        for i in range(plan["batches"]):
            samples = []
            for r, f, t, a, k in measure.expected_cells(plan, measure.batch_rounds(plan, i)):
                stem = Path(f).stem
                _, aname = split_arm(a)
                idx = int(aname[3:5])
                sg = arm_signs(idx)
                base_w = 0.100 if stem == "wikidata-x4" else 0.050
                if stem in ("wikidata-x4", "wikidata"):
                    # y = sum(0.5 * main_f * s_f) + 0.5 * bp * s_B * s_P + tiny round noise
                    y = sum(0.5 * true_main[fn] * sg[fn] for fn in FACTORS)
                    y += 0.5 * true_bp * sg["B"] * sg["P"]
                    y += 0.0005 * (1 if (r % 2 == 0) else -1) * (1 if idx % 3 == 0 else -1)
                    w = base_w * math.exp(y)
                else:
                    w = base_w * (guard_mult if aname != "arm00_BASE" else 1.0)
                h = "deadbeef-00000000" if bad_hash and r == 0 and k == 0 else (CORPORA[stem]["digest"] or "1111222233334444-0000000000001234")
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
    ym = res["builds"]["default"]["yates"]["wikidata-x4:10T"]["main"]
    for fn, exp in true_main.items():
        got = ym[fn]["log_mean"]
        assert abs(got - exp) < 1e-3, f"main {fn}: got {got:.5f} != {exp:.5f}"
    got_bp = res["builds"]["default"]["yates"]["wikidata-x4:10T"]["2fi"]["BP=RS"]["log_mean"]
    assert abs(got_bp - true_bp) < 1e-3, f"BP: got {got_bp:.5f} != {true_bp:.5f}"
    assert "P" in res["selection"]["selected_factors"], f"H33 should admit P: {res['selection']}"
    assert res["selection"]["exact_measured_arm"] == "arm15_RBSMXP"

    # Guardrail > 1.5% envelope triggers HOLD.
    res_g = score_bundle(plan, make_batches(guard_mult=1.02), pred)
    assert res_g["selection"]["verdict"] == "HOLD (guardrail > 1.5%)", res_g["selection"]

    # Damaged hash rejected by verify_grid.
    try:
        score_bundle(plan, make_batches(bad_hash=True), pred)
    except measure.MeasureError:
        print("score.py --self-test: PASS")
        return
    raise AssertionError("damaged hash was not rejected")


def main() -> int:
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
    out = score_bundle(plan, batches)
    print(json.dumps(out, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
