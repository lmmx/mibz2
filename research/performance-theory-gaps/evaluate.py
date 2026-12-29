#!/usr/bin/env python3
"""Executable retrospective evaluation for mibz2 performance-theory-gaps.

Evaluates:
1. Forecast calibration models on chronological (fixed cutoffs + expanding walk-forward)
   and mechanism-family (Leave-One-Mechanism-Family-Out) holdouts, on both the full
   non-repeat idea ledger and the homogeneous Wikidata-x4-10T subset.
2. Queue-ordering / experiment-selection regret (offline ceiling + causal 24h/48h online
   windows) comparing FIFO, Oracle, Raw, Shrink 0.40/0.92, Simple EVI, MISO CKG, and UCB.
3. Multi-attempt stopping policies across 12 recovered investigation trajectories (54 attempts,
   11 adopted wins, 933.24 i9 min), including explicit counterexamples.

Run:
    python3 research/performance-theory-gaps/evaluate.py
Outputs:
    research/performance-theory-gaps/results/eval_summary.json
    research/performance-theory-gaps/results/eval_report.md
"""

from __future__ import annotations

import csv
import json
import math
import random
import subprocess
from collections import Counter, defaultdict
from datetime import datetime
from pathlib import Path
from typing import Callable

from models import (
    ForecastModel,
    IdeaRecord,
    KOHHierarchicalStudentTModel,
    MISOMultiSourceModel,
    Prediction,
    all_models,
    knowledge_gradient_single,
)

ROOT = Path(__file__).resolve().parent
DATA = ROOT / "data"
RESULTS = ROOT / "results"


# ---------- Data loading & idea-level aggregation ----------

def load_idea_records(
    include_repeats: bool = False,
    x4_10t_only: bool = False,
) -> list[IdeaRecord]:
    """Load forecast_readback_ledger.tsv and collapse D/J rows to 1 record per idea_id.

    Collapsing D/J rows via geometric mean of ratios (= arithmetic mean of log ratios)
    respects Brynjarsdottir & O'Hagan (2014) Section 4.1: paired builds of the same arm
    share the same structural model discrepancy delta(x) and are not independent draws.
    """
    path = DATA / "forecast_readback_ledger.tsv"
    with path.open() as fh:
        raw = list(csv.DictReader(fh, delimiter="\t"))
    grouped: dict[str, list[dict]] = defaultdict(list)
    for r in raw:
        if not include_repeats and r["is_repeat_same_arm"] == "1":
            continue
        if x4_10t_only and r["is_wikidata_x4_10t"] != "1":
            continue
        grouped[r["idea_id"]].append(r)

    ideas: list[IdeaRecord] = []
    for iid, grp in grouped.items():
        r0 = grp[0]
        xs = [-math.log(float(r["forecast_ratio"])) for r in grp]
        ys = [-math.log(float(r["measured_ratio"])) for r in grp]
        vms = [-math.log(float(r["vm_or_kernel_ratio"])) for r in grp if r["vm_or_kernel_ratio"] != "NA"]
        # Measurement SE from reported 95% CI width when available, else default 0.008
        ses = []
        for r in grp:
            if r["measured_ci_lo"] != "NA" and r["measured_ci_hi"] != "NA":
                lo = float(r["measured_ci_lo"])
                hi = float(r["measured_ci_hi"])
                se = max((math.log(hi) - math.log(lo)) / (2.0 * 1.96), 0.002)
                ses.append(se)
        ci_se = (sum(ses) / len(ses)) if ses else 0.008
        # Active i9 minutes: use max across builds (both builds run inside one recipe invocation)
        actual_min = max(float(r["actual_i9_min"]) for r in grp)
        expect_min = max(float(r["expect_i9_min"]) for r in grp)
        adopted = max(int(r["adopted_to_default"]) for r in grp)
        ideas.append(
            IdeaRecord(
                idea_id=iid,
                date_forecast=min(r["date_forecast"] for r in grp),
                date_i9=min(r["date_i9"] for r in grp),
                started_utc=min(r["started_utc"] for r in grp),
                recipe=r0["recipe"],
                op_class=r0["op_class"],
                mechanism_family=r0["mechanism_family"],
                evidence_tier=r0["evidence_tier"],
                x_pred=sum(xs) / len(xs),
                y_meas=sum(ys) / len(ys),
                vm_x=(sum(vms) / len(vms)) if vms else None,
                stage_room_pct=float(r0["stage_room_pct"]),
                parent_ms=sum(float(r["parent_ms"]) for r in grp) / len(grp),
                actual_i9_min=actual_min,
                expect_i9_min=expect_min,
                adopted=adopted,
                is_repeat=max(int(r["is_repeat_same_arm"]) for r in grp),
                is_x4_10t=min(int(r["is_wikidata_x4_10t"]) for r in grp),
                n_builds=len(grp),
                ci_se=ci_se,
                route=r0["route"],
                verdict=r0["verdict"],
            )
        )
    ideas.sort(key=lambda r: (r.started_utc, r.idea_id))
    return ideas


# ---------- Scoring metrics ----------

def _ranks(vals: list[float]) -> list[float]:
    n = len(vals)
    order = sorted(range(n), key=lambda i: vals[i])
    r = [0.0] * n
    i = 0
    while i < n:
        j = i
        while j + 1 < n and abs(vals[order[j + 1]] - vals[order[i]]) < 1e-12:
            j += 1
        avg_rank = 0.5 * (i + j) + 1.0
        for k in range(i, j + 1):
            r[order[k]] = avg_rank
        i = j + 1
    return r


def spearman_rho(scores: list[float], ys: list[float]) -> float:
    n = len(scores)
    if n < 2:
        return 0.0
    rx = _ranks(scores)
    ry = _ranks(ys)
    mx, my = sum(rx) / n, sum(ry) / n
    num = sum((a - mx) * (b - my) for a, b in zip(rx, ry))
    dx = math.sqrt(sum((a - mx) ** 2 for a in rx))
    dy = math.sqrt(sum((b - my) ** 2 for b in ry))
    return (num / (dx * dy)) if (dx > 1e-12 and dy > 1e-12) else 0.0


def kendall_tau(scores: list[float], ys: list[float]) -> float:
    n = len(scores)
    conc = disc = ties_x = ties_y = 0
    for i in range(n):
        for j in range(i + 1, n):
            dx = scores[i] - scores[j]
            dy = ys[i] - ys[j]
            if abs(dx) < 1e-12 and abs(dy) < 1e-12:
                continue
            elif abs(dx) < 1e-12:
                ties_x += 1
            elif abs(dy) < 1e-12:
                ties_y += 1
            elif dx * dy > 0:
                conc += 1
            else:
                disc += 1
    den = math.sqrt((conc + disc + ties_x) * (conc + disc + ties_y))
    return (conc - disc) / den if den > 1e-12 else 0.0


def roc_auc(probs: list[float], labels: list[int]) -> float | None:
    pos = [p for p, y in zip(probs, labels) if y == 1]
    neg = [p for p, y in zip(probs, labels) if y == 0]
    if not pos or not neg:
        return None
    wins = 0.0
    for p in pos:
        for q in neg:
            if p > q + 1e-12:
                wins += 1.0
            elif abs(p - q) <= 1e-12:
                wins += 0.5
    return wins / (len(pos) * len(neg))


def ece_bins(probs: list[float], labels: list[int], n_bins: int = 5) -> float:
    n = len(probs)
    if n == 0:
        return 0.0
    ece = 0.0
    for b in range(n_bins):
        lo = b / n_bins
        hi = (b + 1) / n_bins
        idx = [i for i, p in enumerate(probs) if (lo <= p < hi) or (b == n_bins - 1 and p == 1.0)]
        if not idx:
            continue
        mp = sum(probs[i] for i in idx) / len(idx)
        my = sum(labels[i] for i in idx) / len(idx)
        ece += (len(idx) / n) * abs(mp - my)
    return ece


def top_k_alignment(scores: list[float], ys: list[float], k: int = 5) -> float:
    """Ho (2000) alignment overlap: fraction of true top-k found in predicted top-k."""
    n = len(ys)
    k_eff = min(k, n)
    if k_eff == 0:
        return 0.0
    true_top = set(sorted(range(n), key=lambda i: ys[i], reverse=True)[:k_eff])
    pred_top = set(sorted(range(n), key=lambda i: scores[i], reverse=True)[:k_eff])
    return len(true_top & pred_top) / k_eff


def score_predictions(records: list[IdeaRecord], preds: list[Prediction]) -> dict:
    n = len(records)
    assert n == len(preds) and n > 0
    ys = [r.y_meas for r in records]
    yhats = [p.mean_y for p in preds]
    rscores = [p.rank_score for p in preds]
    errs = [yh - y for yh, y in zip(yhats, ys)]
    abs_errs = sorted(abs(e) for e in errs)

    mae_log = sum(abs_errs) / n
    rmse_log = math.sqrt(sum(e * e for e in errs) / n)
    med_ae_log = abs_errs[n // 2] if n % 2 == 1 else 0.5 * (abs_errs[n // 2 - 1] + abs_errs[n // 2])
    bias_log = sum(errs) / n

    # Gate probabilities at 0% (sign), 1%, 2%, 3%
    gates_out = {}
    for g_pct in (0.0, 1.0, 2.0, 3.0):
        g_y = -math.log(1.0 - g_pct / 100.0) if g_pct > 0.0 else 0.0
        labels = [1 if y >= g_y else 0 for y in ys]
        probs = [p.prob_clear(g_pct) for p in preds]
        brier = sum((p - y) ** 2 for p, y in zip(probs, labels)) / n
        nll = -sum(y * math.log(p) + (1 - y) * math.log(1.0 - p) for p, y in zip(probs, labels)) / n
        auc = roc_auc(probs, labels)
        ece = ece_bins(probs, labels, n_bins=5)
        # False negatives on adopted wins if we screen out P(clear gate) < 0.25
        adopted_idx = [i for i, r in enumerate(records) if r.adopted == 1]
        fn_prob_25 = [records[i].idea_id for i in adopted_idx if probs[i] < 0.25]
        # False negatives if point forecast < gate
        fn_point = [records[i].idea_id for i in adopted_idx if yhats[i] < g_y]
        gates_out[f"g{int(g_pct)}pct"] = {
            "base_rate": round(sum(labels) / n, 4),
            "brier": round(brier, 4),
            "nll": round(nll, 4),
            "auc": round(auc, 4) if auc is not None else None,
            "ece": round(ece, 4),
            "adopted_fn_p_lt_025": fn_prob_25,
            "adopted_fn_point_lt_gate": fn_point,
        }

    return {
        "n": n,
        "mae_log": round(mae_log, 5),
        "mae_pp": round(mae_log * 100.0, 2),
        "rmse_log": round(rmse_log, 5),
        "rmse_pp": round(rmse_log * 100.0, 2),
        "med_ae_pp": round(med_ae_log * 100.0, 2),
        "bias_pp": round(bias_log * 100.0, 2),
        "spearman": round(spearman_rho(rscores, ys), 4),
        "kendall": round(kendall_tau(rscores, ys), 4),
        "top5_align": round(top_k_alignment(rscores, ys, k=5), 4),
        "top10_align": round(top_k_alignment(rscores, ys, k=10), 4),
        "gates": gates_out,
    }


def add_brier_skill(results_by_model: dict[str, dict]) -> None:
    """Add Brier Skill Score relative to class_base_rate (02-implications-mibz2.md stop rule)."""
    ref = results_by_model["class_base_rate"]["gates"]
    for mname, res in results_by_model.items():
        for gk, gdict in res["gates"].items():
            ref_b = ref[gk]["brier"]
            gdict["bss_vs_class_base"] = round(1.0 - gdict["brier"] / ref_b, 4) if ref_b > 1e-9 else 0.0


def paired_bootstrap_summary(
    records: list[IdeaRecord],
    preds_by_model: dict[str, list[Prediction]],
    n_boot: int = 2000,
    seed: int = 42,
) -> dict:
    """Paired nonparametric bootstrap 95% CIs on key metric deltas vs baselines.

    Negative delta_mae or negative delta_brier means the candidate model is BETTER
    than the reference baseline.
    """
    n = len(records)
    rng = random.Random(seed)
    ys = [r.y_meas for r in records]
    idx_samples = [[rng.randrange(n) for _ in range(n)] for _ in range(n_boot)]

    def pct_ci(vals: list[float]) -> list[float]:
        sv = sorted(vals)
        lo = sv[int(0.025 * len(sv))]
        hi = sv[min(len(sv) - 1, int(0.975 * len(sv)))]
        return [round(lo, 4), round(hi, 4)]

    focus_models = [
        "raw_forecast",
        "shrink_fixed_040_092",
        "shrink_origin_ols",
        "koh_hierarchical_t",
        "miso_multi_source",
        "ordinal_logistic",
        "regime_mixture",
    ]
    focus_models = [m for m in focus_models if m in preds_by_model]

    # Precompute per-item losses
    ae_map: dict[str, list[float]] = {}
    br_map: dict[tuple[str, float], list[float]] = {}
    rscore_map: dict[str, list[float]] = {}
    for mname, plist in preds_by_model.items():
        ae_map[mname] = [abs(p.mean_y - y) * 100.0 for p, y in zip(plist, ys)]
        rscore_map[mname] = [p.rank_score for p in plist]
        for gp in (0.0, 1.0, 3.0):
            gy = -math.log(1.0 - gp / 100.0) if gp > 0.0 else 0.0
            br_map[(mname, gp)] = [(p.prob_clear(gp) - (1.0 if y >= gy else 0.0)) ** 2 for p, y in zip(plist, ys)]

    out: dict[str, dict] = {}
    for m in focus_models:
        d_mae_vs_raw = []
        d_mae_vs_base = []
        d_br0_vs_base = []
        d_br1_vs_base = []
        d_br3_vs_base = []
        rhos = []
        for idxs in idx_samples:
            d_mae_vs_raw.append(sum(ae_map[m][i] - ae_map["raw_forecast"][i] for i in idxs) / n)
            d_mae_vs_base.append(sum(ae_map[m][i] - ae_map["class_base_rate"][i] for i in idxs) / n)
            d_br0_vs_base.append(sum(br_map[(m, 0.0)][i] - br_map[("class_base_rate", 0.0)][i] for i in idxs) / n)
            d_br1_vs_base.append(sum(br_map[(m, 1.0)][i] - br_map[("class_base_rate", 1.0)][i] for i in idxs) / n)
            d_br3_vs_base.append(sum(br_map[(m, 3.0)][i] - br_map[("class_base_rate", 3.0)][i] for i in idxs) / n)
            rhos.append(spearman_rho([rscore_map[m][i] for i in idxs], [ys[i] for i in idxs]))
        out[m] = {
            "spearman_ci95": pct_ci(rhos),
            "delta_mae_pp_vs_raw_ci95": pct_ci(d_mae_vs_raw),
            "delta_mae_pp_vs_class_base_ci95": pct_ci(d_mae_vs_base),
            "delta_brier0_vs_class_base_ci95": pct_ci(d_br0_vs_base),
            "delta_brier1_vs_class_base_ci95": pct_ci(d_br1_vs_base),
            "delta_brier3_vs_class_base_ci95": pct_ci(d_br3_vs_base),
        }
    return out


# ---------- Holdout Protocols ----------

def run_fixed_date_split(ideas: list[IdeaRecord], cutoff_date: str, with_boot: bool = True) -> dict:
    train = [r for r in ideas if r.date_i9 <= cutoff_date]
    test = [r for r in ideas if r.date_i9 > cutoff_date]
    assert train and test, f"Empty split at {cutoff_date}"
    out = {}
    preds_by_model: dict[str, list[Prediction]] = {}
    for m in all_models():
        m.fit(train)
        preds = [m.predict(r) for r in test]
        preds_by_model[m.name] = preds
        out[m.name] = score_predictions(test, preds)
    add_brier_skill(out)
    res = {
        "split": f"chronological_cutoff_{cutoff_date}",
        "n_train": len(train),
        "n_test": len(test),
        "models": out,
    }
    if with_boot:
        res["bootstrap_ci95"] = paired_bootstrap_summary(test, preds_by_model)
    return res


def run_walk_forward_split(ideas: list[IdeaRecord], min_train: int = 10, with_boot: bool = True) -> dict:
    """Expanding-window chronological holdout: train ONLY on runs strictly earlier in started_utc."""
    test_recs: list[IdeaRecord] = []
    preds_by_model: dict[str, list[Prediction]] = defaultdict(list)

    for i in range(min_train, len(ideas)):
        cur = ideas[i]
        # Exclude any idea from the exact same recipe invocation (started_utc equal) to prevent leakage!
        train = [r for r in ideas[:i] if r.started_utc < cur.started_utc]
        if len(train) < min_train:
            continue
        test_recs.append(cur)
        for m in all_models():
            m.fit(train)
            preds_by_model[m.name].append(m.predict(cur))

    out = {mname: score_predictions(test_recs, plist) for mname, plist in preds_by_model.items()}
    add_brier_skill(out)
    res = {
        "split": f"chronological_walk_forward_min{min_train}",
        "n_eval": len(test_recs),
        "models": out,
    }
    if with_boot:
        res["bootstrap_ci95"] = paired_bootstrap_summary(test_recs, preds_by_model)
    return res


def run_lomo_split(ideas: list[IdeaRecord], with_boot: bool = True) -> dict:
    """Leave-One-Mechanism-Family-Out CV across all mechanism families (strict extrapolation test)."""
    fams = sorted({r.mechanism_family for r in ideas})
    eval_recs: list[IdeaRecord] = []
    preds_by_model: dict[str, list[Prediction]] = defaultdict(list)
    per_family_koh: dict[str, dict] = {}

    for fam in fams:
        train = [r for r in ideas if r.mechanism_family != fam]
        test = [r for r in ideas if r.mechanism_family == fam]
        eval_recs.extend(test)
        for m in all_models():
            m.fit(train)
            ps = [m.predict(r) for r in test]
            preds_by_model[m.name].extend(ps)
            if m.name == "koh_hierarchical_t":
                errs = [abs(p.mean_y - r.y_meas) * 100.0 for p, r in zip(ps, test)]
                per_family_koh[fam] = {
                    "n": len(test),
                    "mae_pp": round(sum(errs) / len(errs), 2),
                    "mean_pred_pp": round(sum(p.mean_y * 100.0 for p in ps) / len(ps), 2),
                    "mean_meas_pp": round(sum(r.y_meas * 100.0 for r in test) / len(test), 2),
                }

    out = {mname: score_predictions(eval_recs, plist) for mname, plist in preds_by_model.items()}
    add_brier_skill(out)
    res = {
        "split": "leave_one_mechanism_family_out",
        "n_families": len(fams),
        "n_eval": len(eval_recs),
        "models": out,
        "per_family_koh": per_family_koh,
    }
    if with_boot:
        res["bootstrap_ci95"] = paired_bootstrap_summary(eval_recs, preds_by_model)
    return res


# ---------- Queue-Ordering & Experiment-Selection Regret Replay ----------

def _realized_gain_ms(r: IdeaRecord, utility: str = "adopted_default") -> float:
    """Realized ms saved on parent under three explicit utility definitions:
    - adopted_default: shipped/ordered to default (adopted == 1)
    - accepted_or_adopted: adopted == 1 OR passed contract awaiting owner sign-off (ACCEPT_OWNER)
    - primary_positive: any positive primary-workload speedup regardless of breadth guardrails
    """
    if r.y_meas <= 0.0:
        return 0.0
    if utility == "adopted_default":
        if r.adopted == 0:
            return 0.0
    elif utility == "accepted_or_adopted":
        if r.adopted == 0 and r.verdict != "ACCEPT_OWNER":
            return 0.0
    elif utility == "primary_positive":
        pass
    else:
        raise ValueError(f"Unknown utility: {utility}")
    return r.parent_ms * (1.0 - math.exp(-r.y_meas))


def _eval_queue_order(
    ordered: list[IdeaRecord],
    oracle_order: list[IdeaRecord],
    utility: str = "adopted_default",
) -> dict:
    """Compute cumulative gain curve, AUCG, simple regret at 25/50/75% budget, and minutes-to-threshold."""
    total_min = sum(r.actual_i9_min for r in ordered)
    total_gain = sum(_realized_gain_ms(r, utility) for r in ordered)

    def cum_gain_at(order: list[IdeaRecord], frac: float) -> float:
        budget = frac * total_min
        used = 0.0
        gain = 0.0
        for r in order:
            if used + r.actual_i9_min <= budget + 1e-9:
                used += r.actual_i9_min
                gain += _realized_gain_ms(r, utility)
            else:
                break
        return gain

    def auc_gain(order: list[IdeaRecord]) -> float:
        """Step area under cumulative gain vs active i9 minutes (normalized by total_min * total_gain)."""
        if total_min <= 0 or total_gain <= 0:
            return 0.0
        area = 0.0
        cum = 0.0
        for r in order:
            g = _realized_gain_ms(r, utility)
            area += cum * r.actual_i9_min
            cum += g
        return area / (total_min * total_gain)

    def mins_to_frac(order: list[IdeaRecord], target_frac: float) -> float:
        target = target_frac * total_gain
        used = 0.0
        cum = 0.0
        for r in order:
            used += r.actual_i9_min
            cum += _realized_gain_ms(r, utility)
            if cum >= target - 1e-9:
                return used
        return total_min

    regret_25 = cum_gain_at(oracle_order, 0.25) - cum_gain_at(ordered, 0.25)
    regret_50 = cum_gain_at(oracle_order, 0.50) - cum_gain_at(ordered, 0.50)
    regret_75 = cum_gain_at(oracle_order, 0.75) - cum_gain_at(ordered, 0.75)

    return {
        "total_min": round(total_min, 2),
        "total_gain_ms": round(total_gain, 2),
        "aucg": round(auc_gain(ordered), 4),
        "gain_at_25pct_ms": round(cum_gain_at(ordered, 0.25), 2),
        "gain_at_50pct_ms": round(cum_gain_at(ordered, 0.50), 2),
        "gain_at_75pct_ms": round(cum_gain_at(ordered, 0.75), 2),
        "regret_at_25pct_ms": round(regret_25, 2),
        "regret_at_50pct_ms": round(regret_50, 2),
        "regret_at_75pct_ms": round(regret_75, 2),
        "min_to_50pct_gain": round(mins_to_frac(ordered, 0.50), 1),
        "min_to_80pct_gain": round(mins_to_frac(ordered, 0.80), 1),
        "min_to_100pct_gain": round(mins_to_frac(ordered, 1.00), 1),
    }


def _rank_pool(
    pool: list[IdeaRecord],
    policy: str,
    model_preds: dict[str, Prediction],
    guard_pass_probs: dict[str, float] | None = None,
    utility: str = "adopted_default",
) -> list[IdeaRecord]:
    """Order a pool of ready runs under a given queue policy."""
    if policy == "fifo_historical":
        return sorted(pool, key=lambda r: (r.started_utc, r.idea_id))
    if policy == "oracle_gain_per_min":
        return sorted(pool, key=lambda r: (_realized_gain_ms(r, utility) / max(r.actual_i9_min, 0.1)), reverse=True)
    if policy == "raw_forecast_gain":
        return sorted(pool, key=lambda r: r.parent_ms * max(1.0 - math.exp(-r.x_pred), 0.0), reverse=True)
    if policy == "raw_forecast_per_min":
        return sorted(
            pool,
            key=lambda r: r.parent_ms * max(1.0 - math.exp(-r.x_pred), 0.0) / max(r.expect_i9_min, 1.0),
            reverse=True,
        )
    if policy == "shrink_040_092_per_min":
        def score_sh(r: IdeaRecord) -> float:
            s = 0.92 if r.op_class == "recombined" else 0.40
            ms = r.parent_ms * max(1.0 - math.exp(-s * r.x_pred), 0.0)
            return ms / max(r.expect_i9_min, 1.0)
        return sorted(pool, key=score_sh, reverse=True)
    if policy == "simple_evi_per_min":
        # Section 2 of 02-implications-mibz2.md: P(clear 1% gate) * ms_at_stake / expect_min
        def score_evi(r: IdeaRecord) -> float:
            p = model_preds[r.idea_id]
            ms_stake = r.parent_ms * max(1.0 - math.exp(-max(p.mean_y, 0.005)), 0.005)
            return (p.prob_clear(1.0) * ms_stake) / max(r.expect_i9_min, 1.0)
        return sorted(pool, key=score_evi, reverse=True)
    if policy == "guardrail_aware_evi_per_min":
        # Two-factor adoption EVI: P(primary >= 1%) * P(pass guardrails/adopt | route, class) * ms_stake / expect_min
        gmap = guard_pass_probs or {}
        def score_gevi(r: IdeaRecord) -> float:
            p = model_preds[r.idea_id]
            pg = gmap.get(r.idea_id, 0.5)
            ms_stake = r.parent_ms * max(1.0 - math.exp(-max(p.mean_y, 0.005)), 0.005)
            return (p.prob_clear(1.0) * pg * ms_stake) / max(r.expect_i9_min, 1.0)
        return sorted(pool, key=score_gevi, reverse=True)
    if policy == "miso_ckg_per_min":
        # Poloczek, Wang & Frazier (2017): sequential Cost-Sensitive Knowledge Gradient
        remaining = list(pool)
        chosen: list[IdeaRecord] = []
        incumbent_ms = 0.0
        while remaining:
            mus = []
            sds = []
            for r in remaining:
                p = model_preds[r.idea_id]
                mu_ms = r.parent_ms * (1.0 - math.exp(-p.mean_y))
                sd_log = p.scale * (math.sqrt(3.0) if p.df == 3.0 else 1.0)
                sd_ms = r.parent_ms * sd_log
                mus.append(mu_ms)
                sds.append(sd_ms)
            best_idx = 0
            best_ckg = -1e18
            for i, r in enumerate(remaining):
                others = [incumbent_ms] + [mus[j] for j in range(len(remaining)) if j != i]
                mu_other = max(others)
                obs_var = (r.parent_ms * r.ci_se) ** 2
                post_var = sds[i] ** 2
                sig_tilde = post_var / math.sqrt(post_var + obs_var) if post_var > 1e-12 else 0.0
                ckg = knowledge_gradient_single(mus[i], mu_other, sig_tilde) / max(r.expect_i9_min, 1.0)
                if ckg > best_ckg:
                    best_ckg = ckg
                    best_idx = i
            pick = remaining.pop(best_idx)
            chosen.append(pick)
            incumbent_ms = max(incumbent_ms, _realized_gain_ms(pick, utility))
        return chosen
    if policy == "ucb_explore_per_min":
        def score_ucb(r: IdeaRecord) -> float:
            p = model_preds[r.idea_id]
            sd_log = p.scale * (math.sqrt(3.0) if p.df == 3.0 else 1.0)
            ucb_log = p.mean_y + 1.5 * sd_log
            ms = r.parent_ms * max(1.0 - math.exp(-ucb_log), 0.0)
            return ms / max(r.expect_i9_min, 1.0)
        return sorted(pool, key=score_ucb, reverse=True)
    raise ValueError(f"Unknown queue policy: {policy}")


def run_queue_replay(
    ideas: list[IdeaRecord],
    cutoff_date: str = "2026-12-21",
    utility: str = "adopted_default",
) -> dict:
    """Replay queue policies both offline (upper bound) and causally online (24h and 48h arrival windows)."""
    test_pool = [r for r in ideas if r.date_i9 > cutoff_date]
    all_sorted = sorted(ideas, key=lambda r: (r.started_utc, r.idea_id))

    # Build strictly causal out-of-sample predictions & guardrail conversion rates for each test item
    causal_preds: dict[str, Prediction] = {}
    guard_pass_probs: dict[str, float] = {}
    for r in test_pool:
        train = [t for t in all_sorted if t.started_utc < r.started_utc]
        m = MISOMultiSourceModel().fit(train)
        causal_preds[r.idea_id] = m.predict(r)
        # Strictly causal Laplace-smoothed conversion rate: among positive-primary prior runs
        # on the same route (or overall fallback), what fraction cleared guardrails & were adopted?
        pos_route = [t for t in train if t.y_meas > 0.0 and t.route == r.route]
        pos_all = [t for t in train if t.y_meas > 0.0]
        if len(pos_route) >= 2:
            k_ad = sum(t.adopted for t in pos_route)
            guard_pass_probs[r.idea_id] = (k_ad + 1.0) / (len(pos_route) + 2.0)
        elif pos_all:
            k_ad = sum(t.adopted for t in pos_all)
            # Mild structural penalty for non-default routes (decode_parallel_repeat / stream_reader)
            base_p = (k_ad + 1.0) / (len(pos_all) + 2.0)
            guard_pass_probs[r.idea_id] = base_p * (0.5 if r.route != "decode_parallel_api" else 1.0)
        else:
            guard_pass_probs[r.idea_id] = 0.5

    policies = [
        "fifo_historical",
        "oracle_gain_per_min",
        "raw_forecast_gain",
        "raw_forecast_per_min",
        "shrink_040_092_per_min",
        "simple_evi_per_min",
        "guardrail_aware_evi_per_min",
        "miso_ckg_per_min",
        "ucb_explore_per_min",
    ]

    oracle_off = _rank_pool(test_pool, "oracle_gain_per_min", causal_preds, guard_pass_probs, utility)
    offline = {}
    for pol in policies:
        ord_pol = _rank_pool(test_pool, pol, causal_preds, guard_pass_probs, utility)
        offline[pol] = _eval_queue_order(ord_pol, oracle_off, utility)
        offline[pol]["first_5"] = [r.idea_id for r in ord_pol[:5]]

    def simulate_online(window_hours: float) -> dict:
        ts = {r.idea_id: datetime.fromisoformat(r.started_utc.replace("Z", "+00:00")).timestamp() for r in test_pool}
        t0 = min(ts.values())
        ready_at = {r.idea_id: max(t0, ts[r.idea_id] - window_hours * 3600.0) for r in test_pool}

        def sim_one(pol: str) -> list[IdeaRecord]:
            if pol == "fifo_historical":
                return sorted(test_pool, key=lambda r: (r.started_utc, r.idea_id))
            rem = list(test_pool)
            done: list[IdeaRecord] = []
            clock = t0
            while rem:
                avail = [r for r in rem if ready_at[r.idea_id] <= clock + 1e-6]
                if not avail:
                    clock = min(ready_at[r.idea_id] for r in rem)
                    avail = [r for r in rem if ready_at[r.idea_id] <= clock + 1e-6]
                ranked = _rank_pool(avail, pol, causal_preds, guard_pass_probs, utility)
                pick = ranked[0]
                rem.remove(pick)
                done.append(pick)
                clock += pick.actual_i9_min * 60.0
            return done

        oracle_on = sim_one("oracle_gain_per_min")
        out_on = {}
        for pol in policies:
            ord_pol = sim_one(pol)
            out_on[pol] = _eval_queue_order(ord_pol, oracle_on, utility)
        return out_on

    return {
        "window": f"post_{cutoff_date}",
        "utility": utility,
        "n_runs": len(test_pool),
        "n_positive_utility": sum(1 for r in test_pool if _realized_gain_ms(r, utility) > 0.0),
        "offline_ceiling": offline,
        "online_24h_window": simulate_online(24.0),
        "online_48h_window": simulate_online(48.0),
    }


# ---------- Historical Queue Utilization & Dead-Ends Audit ----------

def audit_historical_queue_and_dead_ends() -> dict:
    """Measure exact Dec 12-29 i9 utilization, Dec 26-29 enqueue-to-start backlog, and dead-ends.tsv stages."""
    repo_root = ROOT.parent.parent
    result: dict = {}

    # 1. Dead-ends audit (frontier/dead-ends.tsv)
    de_path = repo_root / "frontier" / "dead-ends.tsv"
    if de_path.exists():
        with de_path.open() as fh:
            rows = list(csv.DictReader(fh, delimiter="\t"))
        verdicts = Counter(r.get("verdict", "") for r in rows)
        no_i9 = 0
        mentions_i9 = 0
        for r in rows:
            txt = (r.get("what it showed", "") + " " + r.get("evidence", "")).lower()
            explicitly_no_i9 = any(k in txt for k in ("no i9", "zero i9", "no workstation", "not queued"))
            has_i9_readback = any(k in txt for k in ("i9 readback", "i9-12900", "on i9", "workstation readback", "bench-"))
            if explicitly_no_i9 and not has_i9_readback:
                no_i9 += 1
            elif any(k in txt for k in ("i9", "workstation", "12900")):
                mentions_i9 += 1
            else:
                no_i9 += 1
        result["dead_ends_audit"] = {
            "total_rows": len(rows),
            "top_verdicts": dict(verdicts.most_common(6)),
            "pre_i9_or_local_kills": no_i9,
            "pre_i9_pct": round(100.0 * no_i9 / len(rows), 1),
            "mentions_i9_or_workstation": mentions_i9,
            "mentions_i9_pct": round(100.0 * mentions_i9 / len(rows), 1),
        }

    # 2. Workstation utilization & Dec 26-29 exact concurrent queue depth from origin/evidence
    try:
        tree = subprocess.check_output(
            ["git", "ls-tree", "-r", "--name-only", "origin/evidence", "receipts/"],
            text=True,
            cwd=repo_root,
        ).strip().splitlines()
        runs_map: dict[tuple[str, str], dict[str, str]] = defaultdict(dict)
        for p in tree:
            parts = p.split("/")
            if len(parts) == 4 and parts[3] in ("started.json", "ended.json"):
                runs_map[(parts[1], parts[2])][parts[3]] = p
        all_runs = []
        for (recipe, run_id), files in runs_map.items():
            if "started.json" not in files or "ended.json" not in files or run_id < "20261212":
                continue
            s = json.loads(subprocess.check_output(["git", "show", f"origin/evidence:{files['started.json']}"], text=True, cwd=repo_root))
            e = json.loads(subprocess.check_output(["git", "show", f"origin/evidence:{files['ended.json']}"], text=True, cwd=repo_root))
            st = s.get("started_at") or s.get("ts") or ""
            en = e.get("ended_at") or e.get("ts") or ""
            if st and en:
                all_runs.append((recipe, run_id, st, en))

        def to_ts(iso: str) -> float:
            return datetime.fromisoformat(iso.replace("Z", "+00:00")).timestamp()

        intervals = sorted((to_ts(st), to_ts(en), rec) for rec, _, st, en in all_runs)
        merged: list[list] = []
        for s_ts, e_ts, rec in intervals:
            if not merged or s_ts > merged[-1][1]:
                merged.append([s_ts, e_ts])
            else:
                merged[-1][1] = max(merged[-1][1], e_ts)
        span_h = (intervals[-1][1] - intervals[0][0]) / 3600.0
        busy_h = sum(e - s for s, e in merged) / 3600.0
        idle_gaps_h = [(merged[i + 1][0] - merged[i][1]) / 3600.0 for i in range(len(merged) - 1)]

        # Exact enqueue timestamps for Dec 26-29 newly queued recipes
        log_out = subprocess.check_output(
            ["git", "log", "--reverse", "--format=%H %cI", "--", "bench/workstation-queue.txt"],
            text=True,
            cwd=repo_root,
        ).strip().splitlines()
        seen_at_root: set[str] = set()
        added_after_root: dict[str, str] = {}
        for idx, line in enumerate(log_out):
            sha, dt = line.split(" ", 1)
            blob = subprocess.check_output(["git", "show", f"{sha}:bench/workstation-queue.txt"], text=True, cwd=repo_root)
            recs = [bl.strip().split()[0] for bl in blob.splitlines() if bl.strip() and not bl.strip().startswith("#")]
            if idx == 0:
                seen_at_root = set(recs)
            else:
                for rec in recs:
                    if rec not in seen_at_root and rec not in added_after_root:
                        added_after_root[rec] = dt

        dec26_events = []
        for rec, q_dt in sorted(added_after_root.items(), key=lambda kv: kv[1]):
            q_ts = to_ts(q_dt)
            matched = sorted(
                [r for r in all_runs if (r[0] == rec or r[0].startswith(rec + "-")) and to_ts(r[2]) >= q_ts - 3600],
                key=lambda r: r[2],
            )
            if matched:
                st_dt = matched[0][2]
                lag_m = (to_ts(st_dt) - q_ts) / 60.0
                dec26_events.append((rec, q_dt, st_dt, lag_m))

        depth_dist: Counter = Counter()
        event_rows = []
        for rec, q_dt, st_dt, lag_m in dec26_events:
            sts = to_ts(st_dt)
            waiting = [o for o, oq, ost, _ in dec26_events if to_ts(oq) <= sts and to_ts(ost) >= sts]
            depth_dist[len(waiting)] += 1
            event_rows.append({"recipe": rec, "queued_at": q_dt, "started_at": st_dt, "wait_min": round(lag_m, 1), "concurrent_pending": len(waiting)})

        # Excluded/overhead workstation minute share from excluded_or_invalid_runs.tsv
        with (DATA / "excluded_or_invalid_runs.tsv").open() as fh:
            excl_rows = list(csv.DictReader(fh, delimiter="\t"))
        overhead_min = sum(float(r["actual_i9_min"]) for r in excl_rows if r["category"] == "non_rankable_overhead")
        result["workstation_utilization_dec12_29"] = {
            "total_receipt_runs": len(all_runs),
            "calendar_span_hours": round(span_h, 1),
            "busy_wall_hours": round(busy_h, 1),
            "busy_pct": round(100.0 * busy_h / span_h, 1),
            "idle_pct": round(100.0 * (1.0 - busy_h / span_h), 1),
            "idle_gaps_gt_1h": sum(1 for g in idle_gaps_h if g > 1.0),
            "idle_gaps_gt_6h": sum(1 for g in idle_gaps_h if g > 6.0),
            "max_idle_gap_hours": round(max(idle_gaps_h), 1) if idle_gaps_h else 0.0,
            "release_recal_overhead_min": round(overhead_min, 1),
            "dec26_29_newly_queued_recipes": len(event_rows),
            "dec26_29_pending_depth_dist": dict(sorted(depth_dist.items())),
            "dec26_29_events": event_rows,
        }
    except Exception as exc:
        result["workstation_utilization_error"] = str(exc)

    return result


# ---------- Stopping-Policy Replay ----------

def run_stopping_replay() -> dict:
    """Replay stopping rules over 11 deduplicated multi-attempt investigation trajectories."""
    obj = json.loads((DATA / "stopping_trajectories.json").read_text())
    trajs = obj["trajectories"]
    total_attempts = sum(len(t["attempts"]) for t in trajs)
    total_i9_min = sum(sum(a["i9_min"] for a in t["attempts"]) for t in trajs)
    all_adopted = [
        f"{t['id']}:{a['name']}"
        for t in trajs
        for a in t["attempts"]
        if a["adopted"]
    ]

    def replay_policy(
        name: str,
        fn: Callable[[dict], list[dict]],
    ) -> dict:
        kept_attempts = 0
        kept_i9_min = 0.0
        kept_adopted: list[str] = []
        lost_adopted: list[str] = []
        for t in trajs:
            ran = fn(t)
            ran_names = {a["name"] for a in ran}
            kept_attempts += len(ran)
            kept_i9_min += sum(a["i9_min"] for a in ran)
            for a in t["attempts"]:
                if a["adopted"]:
                    tag = f"{t['id']}:{a['name']}"
                    if a["name"] in ran_names:
                        kept_adopted.append(tag)
                    else:
                        lost_adopted.append(tag)
        att_saved_pct = 100.0 * (total_attempts - kept_attempts) / total_attempts
        min_saved_pct = 100.0 * (total_i9_min - kept_i9_min) / total_i9_min
        passes_stop_bar = (att_saved_pct >= 20.0) and (len(lost_adopted) == 0)
        return {
            "policy": name,
            "attempts_run": kept_attempts,
            "attempts_saved": total_attempts - kept_attempts,
            "attempts_saved_pct": round(att_saved_pct, 1),
            "i9_min_run": round(kept_i9_min, 1),
            "i9_min_saved_pct": round(min_saved_pct, 1),
            "adopted_kept": len(kept_adopted),
            "adopted_lost_count": len(lost_adopted),
            "adopted_lost": lost_adopted,
            "passes_20pct_zero_loss_bar": passes_stop_bar,
        }

    def _prereq_ok(a: dict, ran_idxs: set[int]) -> bool:
        req = a.get("requires_idx")
        return (req is None) or (req in ran_idxs)

    def pol_none(t: dict) -> list[dict]:
        return list(t["attempts"])

    def pol_shrink_gate(gate_pct: float, slope_new: float = 0.40, slope_rec: float = 0.92):
        def _fn(t: dict) -> list[dict]:
            ran = []
            ran_idxs: set[int] = set()
            for a in t["attempts"]:
                if not _prereq_ok(a, ran_idxs):
                    continue
                s = slope_rec if a["op_class"] == "recombined" else slope_new
                if s * a["forecast_pct"] >= gate_pct:
                    ran.append(a)
                    ran_idxs.add(a["idx"])
            return ran
        return _fn

    def pol_raw_gate(gate_pct: float):
        def _fn(t: dict) -> list[dict]:
            ran = []
            ran_idxs: set[int] = set()
            for a in t["attempts"]:
                if not _prereq_ok(a, ran_idxs):
                    continue
                if a["forecast_pct"] >= gate_pct:
                    ran.append(a)
                    ran_idxs.add(a["idx"])
            return ran
        return _fn

    def pol_patience(w: int):
        def _fn(t: dict) -> list[dict]:
            ran = []
            stall = 0
            for a in t["attempts"]:
                if stall >= w:
                    break
                ran.append(a)
                stall = 0 if a["progress"] else (stall + 1)
            return ran
        return _fn

    def pol_mech_reset_patience(w: int):
        def _fn(t: dict) -> list[dict]:
            ran = []
            ran_idxs: set[int] = set()
            stall = 0
            for a in t["attempts"]:
                if not _prereq_ok(a, ran_idxs):
                    continue
                if a.get("switched_mechanism", False):
                    stall = 0
                if stall >= w:
                    continue
                ran.append(a)
                ran_idxs.add(a["idx"])
                stall = 0 if a["progress"] else (stall + 1)
            return ran
        return _fn

    def pol_sol_headroom_patience(min_headroom: float, w: int):
        def _fn(t: dict) -> list[dict]:
            if t["stage_headroom_pct"] < min_headroom:
                return []
            return pol_patience(w)(t)
        return _fn

    def pol_two_stage_vm_patience(w_vm: int, w_i9: int):
        def _fn(t: dict) -> list[dict]:
            ran = []
            ran_idxs: set[int] = set()
            vm_stall = 0
            i9_stall = 0
            for a in t["attempts"]:
                if not _prereq_ok(a, ran_idxs):
                    continue
                if a.get("switched_mechanism", False):
                    vm_stall = 0
                if a["level"] == "vm_kernel":
                    if vm_stall >= w_vm:
                        continue
                    ran.append(a)
                    ran_idxs.add(a["idx"])
                    vm_stall = 0 if a["progress"] else (vm_stall + 1)
                else:
                    if i9_stall >= w_i9:
                        continue
                    ran.append(a)
                    ran_idxs.add(a["idx"])
                    i9_stall = 0 if a["progress"] else (i9_stall + 1)
            return ran
        return _fn

    def pol_vm_only_same_mech_patience(w_vm: int):
        """Conservative local-only rule: cap repeated failed VM/kernel variants within the same
        mechanism at w_vm, never auto-stopping i9 runs or mechanism pivots."""
        def _fn(t: dict) -> list[dict]:
            ran = []
            vm_stall = 0
            for a in t["attempts"]:
                if a.get("switched_mechanism", False):
                    vm_stall = 0
                if a["level"] == "vm_kernel":
                    if vm_stall >= w_vm:
                        continue
                    ran.append(a)
                    vm_stall = 0 if a["progress"] else (vm_stall + 1)
                else:
                    ran.append(a)
            return ran
        return _fn

    def pol_failed_i9_budget_cap(cap_min: float):
        """Resource-budget stop rule: stop a trajectory once cumulative failed i9 minutes
        (since last progress) exceeds cap_min."""
        def _fn(t: dict) -> list[dict]:
            ran = []
            failed_min = 0.0
            for a in t["attempts"]:
                if failed_min >= cap_min:
                    break
                ran.append(a)
                if a["progress"]:
                    failed_min = 0.0
                elif a["level"] == "i9":
                    failed_min += a["i9_min"]
            return ran
        return _fn

    policies = [
        ("no_early_stop", pol_none),
        ("raw_forecast_gate_3pct", pol_raw_gate(3.0)),
        ("shrink_040_gate_3pct", pol_shrink_gate(3.0, 0.40, 0.92)),
        ("shrink_040_gate_1pct", pol_shrink_gate(1.0, 0.40, 0.92)),
        ("shrink_055_gate_1pct", pol_shrink_gate(1.0, 0.55, 0.85)),
        ("patience_w1", pol_patience(1)),
        ("patience_w2", pol_patience(2)),
        ("patience_w3", pol_patience(3)),
        ("patience_w4", pol_patience(4)),
        ("mech_reset_patience_w1", pol_mech_reset_patience(1)),
        ("mech_reset_patience_w2", pol_mech_reset_patience(2)),
        ("vm_same_mech_patience_w1", pol_vm_only_same_mech_patience(1)),
        ("sol_headroom10_patience_w2", pol_sol_headroom_patience(10.0, 2)),
        ("two_stage_vm1_i9_w3", pol_two_stage_vm_patience(1, 3)),
        ("budget_cap_90m_failed_i9", pol_failed_i9_budget_cap(90.0)),
        ("budget_cap_120m_failed_i9", pol_failed_i9_budget_cap(120.0)),
    ]

    return {
        "n_trajectories": len(trajs),
        "total_attempts": total_attempts,
        "total_i9_min": round(total_i9_min, 2),
        "total_adopted": len(all_adopted),
        "policies": [replay_policy(name, fn) for name, fn in policies],
    }


# ---------- Markdown Report Generator ----------

def render_markdown_report(summary: dict) -> str:
    lines: list[str] = [
        "# Retrospective Evaluation Report: Performance-Theory Gaps in mibz2",
        "",
        "Generated deterministically by `python3 research/performance-theory-gaps/evaluate.py`.",
        "",
        "## 1. Dataset Summary",
        "",
        f"- Non-repeat ideas (all workloads): **{summary['dataset_counts']['non_repeat_all_ideas']}** across **{summary['dataset_counts']['mechanism_families_all']}** mechanism families",
        f"- Non-repeat ideas (homogeneous Wikidata x4 10T): **{summary['dataset_counts']['non_repeat_x4_10t_ideas']}** across **{summary['dataset_counts']['mechanism_families_x4']}** mechanism families",
        f"- Sensitivity set (with same-arm repeats): **{summary['dataset_counts']['with_repeat_all_ideas']}** ideas",
        "",
    ]

    def md_holdout(title: str, block: dict) -> None:
        n = block.get("n_test", block.get("n_eval"))
        lines.append(f"## {title} (n={n})")
        lines.append("")
        lines.append("| Model | MAE (pp) | MedAE (pp) | Bias (pp) | Spearman | Top-5 | Brier 0% | BSS 0% | NLL 0% | Brier 1% | BSS 1% | Brier 3% | BSS 3% | AUC 3% | FN@3% (p<0.25) | FN@3% (point) |")
        lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for m, r in block["models"].items():
            g0, g1, g3 = r["gates"]["g0pct"], r["gates"]["g1pct"], r["gates"]["g3pct"]
            a3 = f"{g3['auc']:.3f}" if g3["auc"] is not None else "NA"
            lines.append(
                f"| `{m}` | {r['mae_pp']:.2f} | {r['med_ae_pp']:.2f} | {r['bias_pp']:+.2f} | "
                f"{r['spearman']:.3f} | {r['top5_align']:.2f} | "
                f"{g0['brier']:.3f} | {g0['bss_vs_class_base']:+.3f} | {g0['nll']:.2f} | "
                f"{g1['brier']:.3f} | {g1['bss_vs_class_base']:+.3f} | "
                f"{g3['brier']:.3f} | {g3['bss_vs_class_base']:+.3f} | {a3} | "
                f"{len(g3['adopted_fn_p_lt_025'])} | {len(g3['adopted_fn_point_lt_gate'])} |"
            )
        lines.append("")
        if "bootstrap_ci95" in block:
            lines.append("### Paired Bootstrap 95% CIs (negative delta = better than baseline)")
            lines.append("")
            lines.append("| Model | Spearman 95% CI | dMAE vs raw (pp) | dMAE vs class_base (pp) | dBrier@0% vs class_base | dBrier@1% vs class_base | dBrier@3% vs class_base |")
            lines.append("|---|---|---|---|---|---|---|")
            for m, b in block["bootstrap_ci95"].items():
                lines.append(
                    f"| `{m}` | [{b['spearman_ci95'][0]:+.3f}, {b['spearman_ci95'][1]:+.3f}] | "
                    f"[{b['delta_mae_pp_vs_raw_ci95'][0]:+.2f}, {b['delta_mae_pp_vs_raw_ci95'][1]:+.2f}] | "
                    f"[{b['delta_mae_pp_vs_class_base_ci95'][0]:+.2f}, {b['delta_mae_pp_vs_class_base_ci95'][1]:+.2f}] | "
                    f"[{b['delta_brier0_vs_class_base_ci95'][0]:+.3f}, {b['delta_brier0_vs_class_base_ci95'][1]:+.3f}] | "
                    f"[{b['delta_brier1_vs_class_base_ci95'][0]:+.3f}, {b['delta_brier1_vs_class_base_ci95'][1]:+.3f}] | "
                    f"[{b['delta_brier3_vs_class_base_ci95'][0]:+.3f}, {b['delta_brier3_vs_class_base_ci95'][1]:+.3f}] |"
                )
            lines.append("")

    md_holdout("2. Holdout A: All Non-Repeat Chronological (<= Dec 21 -> Dec 22-29)", summary["holdouts_all_non_repeat"]["chrono_dec21"])
    md_holdout("3. Holdout B: All Non-Repeat Chronological Walk-Forward", summary["holdouts_all_non_repeat"]["chrono_walk_forward"])
    md_holdout("4. Holdout C: All Non-Repeat Leave-One-Mechanism-Family-Out (LOMO)", summary["holdouts_all_non_repeat"]["lomo"])
    md_holdout("5. Holdout D: Homogeneous Wikidata x4 10T LOMO", summary["holdouts_x4_10t_homogeneous"]["lomo"])
    md_holdout("6. Holdout E: Homogeneous Wikidata x4 10T Chronological (<= Dec 21 -> Dec 22-29)", summary["holdouts_x4_10t_homogeneous"]["chrono_dec21"])

    lines.append("## 7. Queue-Ordering Replay (Post-Dec-21, All Non-Repeat)")
    lines.append("")
    for util_key, label in [
        ("queue_replay_all_adopted", "Utility A: Adopted to Default Only"),
        ("queue_replay_all_accepted", "Utility A+: Adopted + Contract-Accepted Owner-Pending"),
        ("queue_replay_all_primary", "Utility B: Any Positive Primary Speedup (Ignoring Guardrails)"),
    ]:
        qr = summary[util_key]
        lines.append(f"### {label} (n={qr['n_runs']}, positive={qr['n_positive_utility']})")
        lines.append("")
        lines.append("| Policy | Offline AUCG | Offline R@50% (ms) | Offline min to 80% | Online 24h AUCG | Online 48h AUCG |")
        lines.append("|---|---:|---:|---:|---:|---:|")
        for pol in qr["offline_ceiling"]:
            o = qr["offline_ceiling"][pol]
            a24 = qr["online_24h_window"][pol]
            a48 = qr["online_48h_window"][pol]
            lines.append(f"| `{pol}` | {o['aucg']:.4f} | {o['regret_at_50pct_ms']:.2f} | {o['min_to_80pct_gain']:.1f} | {a24['aucg']:.4f} | {a48['aucg']:.4f} |")
        lines.append("")

    audit = summary.get("historical_queue_and_dead_ends", {})
    if "workstation_utilization_dec12_29" in audit:
        wu = audit["workstation_utilization_dec12_29"]
        lines.append("## 8. Historical Queue Backlog & Dead-Ends Audit")
        lines.append("")
        lines.append(f"- Dec 12–29 workstation calendar span: **{wu['calendar_span_hours']} h**; busy wall: **{wu['busy_wall_hours']} h ({wu['busy_pct']}%)**; idle: **{wu['idle_pct']}%** ({wu['idle_gaps_gt_1h']} idle gaps > 1h, {wu['idle_gaps_gt_6h']} > 6h, max {wu['max_idle_gap_hours']}h).")
        lines.append(f"- Release/recalibration/History overhead (non-rankable): **{wu['release_recal_overhead_min']} min**.")
        lines.append(f"- Exact Dec 26–29 newly queued recipes ({wu['dec26_29_newly_queued_recipes']}): concurrent pending depth distribution = `{wu['dec26_29_pending_depth_dist']}`.")
    if "dead_ends_audit" in audit:
        de = audit["dead_ends_audit"]
        lines.append(f"- `frontier/dead-ends.tsv` ({de['total_rows']} rows): **{de['pre_i9_or_local_kills']} ({de['pre_i9_pct']}%)** killed before i9/workstation spend; **{de['mentions_i9_or_workstation']} ({de['mentions_i9_pct']}%)** mention i9/workstation.")
        lines.append("")

    sr = summary["stopping_replay"]
    lines.append(f"## 9. Stopping-Policy Replay ({sr['n_trajectories']} trajectories, {sr['total_attempts']} attempts, {sr['total_adopted']} adopted wins, {sr['total_i9_min']} active i9 min)")
    lines.append("")
    lines.append("| Policy | Attempts Saved % | i9 Min Saved % | Adopted Kept | Adopted Lost | Passes >=20% & 0-Loss Bar | Lost Adopted Examples |")
    lines.append("|---|---:|---:|---:|---:|---|---|")
    for p in sr["policies"]:
        lost_s = "; ".join(p["adopted_lost"][:3]) + ("..." if len(p["adopted_lost"]) > 3 else "")
        lines.append(
            f"| `{p['policy']}` | {p['attempts_saved_pct']:.1f}% | {p['i9_min_saved_pct']:.1f}% | "
            f"{p['adopted_kept']} | {p['adopted_lost_count']} | {p['passes_20pct_zero_loss_bar']} | {lost_s} |"
        )
    lines.append("")
    return "\n".join(lines)


def main() -> None:
    RESULTS.mkdir(parents=True, exist_ok=True)
    ideas_all = load_idea_records(include_repeats=False, x4_10t_only=False)
    ideas_x4 = load_idea_records(include_repeats=False, x4_10t_only=True)
    ideas_with_rep = load_idea_records(include_repeats=True, x4_10t_only=False)

    summary = {
        "dataset_counts": {
            "non_repeat_all_ideas": len(ideas_all),
            "non_repeat_x4_10t_ideas": len(ideas_x4),
            "with_repeat_all_ideas": len(ideas_with_rep),
            "mechanism_families_all": len({r.mechanism_family for r in ideas_all}),
            "mechanism_families_x4": len({r.mechanism_family for r in ideas_x4}),
        },
        "holdouts_all_non_repeat": {
            "chrono_dec21": run_fixed_date_split(ideas_all, "2026-12-21", with_boot=True),
            "chrono_dec24": run_fixed_date_split(ideas_all, "2026-12-24", with_boot=True),
            "chrono_walk_forward": run_walk_forward_split(ideas_all, min_train=10, with_boot=True),
            "lomo": run_lomo_split(ideas_all, with_boot=True),
        },
        "holdouts_x4_10t_homogeneous": {
            "chrono_dec21": run_fixed_date_split(ideas_x4, "2026-12-21", with_boot=True),
            "chrono_walk_forward": run_walk_forward_split(ideas_x4, min_train=8, with_boot=True),
            "lomo": run_lomo_split(ideas_x4, with_boot=True),
        },
        "sensitivity_with_repeats": {
            "chrono_walk_forward": run_walk_forward_split(ideas_with_rep, min_train=10, with_boot=False),
            "lomo": run_lomo_split(ideas_with_rep, with_boot=False),
        },
        "queue_replay_all_adopted": run_queue_replay(ideas_all, cutoff_date="2026-12-21", utility="adopted_default"),
        "queue_replay_all_accepted": run_queue_replay(ideas_all, cutoff_date="2026-12-21", utility="accepted_or_adopted"),
        "queue_replay_all_primary": run_queue_replay(ideas_all, cutoff_date="2026-12-21", utility="primary_positive"),
        "queue_replay_x4_adopted": run_queue_replay(ideas_x4, cutoff_date="2026-12-21", utility="adopted_default"),
        "historical_queue_and_dead_ends": audit_historical_queue_and_dead_ends(),
        "stopping_replay": run_stopping_replay(),
    }

    out_json = RESULTS / "eval_summary.json"
    out_json.write_text(json.dumps(summary, indent=2) + "\n")
    out_md = RESULTS / "eval_report.md"
    out_md.write_text(render_markdown_report(summary) + "\n")
    print(f"Wrote {out_json} and {out_md}")

    # Compact console summary
    sr = summary["stopping_replay"]
    print(f"Stopping replay ({sr['n_trajectories']} trajs, {sr['total_attempts']} att, {sr['total_i9_min']}m): "
          f"passes_bar={sum(1 for p in sr['policies'] if p['passes_20pct_zero_loss_bar'])}/{len(sr['policies'])}")


if __name__ == "__main__":
    main()
