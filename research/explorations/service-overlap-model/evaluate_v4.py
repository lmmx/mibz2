#!/usr/bin/env python3
"""Evaluate frozen v4 LFCO predictions, blind interventions, and #4271/#4289 known diagnostic.

Strictly read-only on `frozen_predictions_v4.json`. Preserves v1/v2/v3 untouched.
"""
from __future__ import annotations

import collections
import json
import statistics
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import data_loader as dl
import interface_v4 as I4
import models_v4 as M4

FROZEN_PATH = HERE / "frozen_predictions_v4.json"
V2_EVAL_PATH = HERE / "results/v2_evaluation.json"
V3_EVAL_PATH = HERE / "results/v3_evaluation.json"
OUT_EVAL = HERE / "results/v4_evaluation.json"
OUT_CE = HERE / "results/v4_counterexamples.json"
OUT_REPORT = HERE / "results/v4_report.txt"
OUT_DIAG = HERE / "results/v4_diagnostic_4271.json"


def _pct_err(pred: float, actual: float) -> float:
    return 100.0 * (pred - actual) / max(1e-9, actual)


def _score_rows(rows: list[dict[str, Any]], counterexamples: list[dict[str, Any]], group_name: str, thresh: float) -> dict[str, Any]:
    by_m: dict[str, list[float]] = {m: [] for m in M4.MODELS_V4}
    by_m_signed: dict[str, list[float]] = {m: [] for m in M4.MODELS_V4}
    for r in rows:
        act = r["actual_wall_ms"]
        errs: dict[str, float] = {}
        for m in M4.MODELS_V4:
            pe = _pct_err(r["models"][m]["wall_ms"], act)
            by_m[m].append(abs(pe))
            by_m_signed[m].append(pe)
            errs[m] = pe
        best_rival = min(abs(errs[m]) for m in M4.MODELS_V4 if m != "decoupled_v4")
        if abs(errs["decoupled_v4"]) > thresh or (abs(errs["decoupled_v4"]) - best_rival) > 2.0:
            counterexamples.append({
                "group": group_name,
                "label": r["label"],
                "family": r.get("family"),
                "concurrency": r.get("concurrency"),
                "fold": r.get("fold"),
                "actual_wall_ms": round(act, 3),
                "actual_cpu_ms": round(r["actual_cpu_ms"], 3) if r.get("actual_cpu_ms") is not None else None,
                "pred_wall_ms": {m: round(r["models"][m]["wall_ms"], 3) for m in M4.MODELS_V4},
                "pred_cpu_ms": {m: round(r["models"][m]["cpu_ms"], 3) for m in M4.MODELS_V4},
                "pct_err": {m: round(errs[m], 2) for m in M4.MODELS_V4},
                "engine": r["models"]["decoupled_v4"]["engine"],
                "workers": r["models"]["decoupled_v4"]["workers"],
                "copiers": r["models"]["decoupled_v4"]["copiers"],
                "segmented_blocks": r["models"]["decoupled_v4"]["segmented_blocks"],
            })
    return {
        m: {
            "n": len(by_m[m]),
            "mape_pct": round(statistics.mean(by_m[m]), 2) if by_m[m] else 0.0,
            "median_ape_pct": round(statistics.median(by_m[m]), 2) if by_m[m] else 0.0,
            "bias_pct": round(statistics.mean(by_m_signed[m]), 2) if by_m_signed[m] else 0.0,
            "max_ape_pct": round(max(by_m[m]), 2) if by_m[m] else 0.0,
        }
        for m in M4.MODELS_V4
    }


def main() -> None:
    frozen = json.loads(FROZEN_PATH.read_text())
    rules = frozen["falsification_rules"]
    thresh = float(rules["counterexample_threshold_pct"])
    ho = dl.load_holdouts_i9()
    preds = frozen["predictions"]

    h1_obs = {(r["contract"], r["threads"]): r for r in ho["H1_text8"]}
    h2_sct_obs = {(r["file"], r["contract"], r["threads"]): r for r in ho["H2_sct_december"]}
    h2_cpm_obs = {(r["file"], r["contract"], r["threads"]): r for r in ho["H2_cpm_december"]}
    h4_obs = {(r["file"], r["contract"], r["threads"]): r for r in ho["H4_history_v0543"]}

    h3_obs: dict[tuple[str, str, int, bool], dict[str, Any]] = {}
    for src_name, vpath in [
        ("inmem-low-threads", dl.INMEM_LOW_DIR / "readback/verdict.json"),
        ("inmem-lent-delivery", dl.INMEM_LENT_DIR / "readback/verdict.json"),
    ]:
        if not vpath.exists():
            continue
        vd = json.loads(vpath.read_text())
        for k, wall_ms in vd.get("wall_ms", {}).items():
            if "stock" not in k or ("lent-D" not in k and "read-D" not in k):
                continue
            left, right = k.split(" ", 1)
            corp, t_str = left.split("@")
            raw_t = int(t_str.rstrip("T"))
            pinned = raw_t in (13, 14)
            t = raw_t - 10 if pinned else raw_t
            contr = "inmem_lent" if "lent-D" in right else "inmem_read"
            h3_obs[(corp, contr, t, pinned)] = {"wall_ms": float(wall_ms), "cpu_ms": float(vd["cpu_ms"][k]), "source": src_name}

    def match_rows(pred_list, key_fn, obs_map, label_fn):
        return [
            {
                "label": label_fn(p), "family": p["family"], "concurrency": p["concurrency"],
                "fold": p["fold"], "contract": p["contract"], "threads": p["threads"],
                "actual_wall_ms": obs_map[key_fn(p)]["wall_ms"],
                "actual_cpu_ms": obs_map[key_fn(p)].get("cpu_ms"),
                "models": p["models"],
            }
            for p in pred_list if key_fn(p) in obs_map
        ]

    rows_h1 = match_rows(preds["H1_text8_lfco"], lambda p: (p["contract"], p["threads"]), h1_obs,
                         lambda p: f"text8 {p['contract']} {p['threads']}T")
    rows_h2_sct = match_rows(preds["H2_sct_december_lfco"], lambda p: (p["file"], p["contract"], p["threads"]), h2_sct_obs,
                             lambda p: f"{p['file']} {p['contract']} {p['threads']}T (sct)")
    rows_h2_cpm = match_rows(preds["H2_cpm_december_lfco"], lambda p: (p["file"], p["contract"], p["threads"]), h2_cpm_obs,
                             lambda p: f"{p['file']} {p['contract']} {p['threads']}T (cpm)")
    rows_h3 = match_rows(preds["H3_diverse_inmem_lfco"], lambda p: (p["corpus"], p["contract"], p["threads"], p["pinned"]), h3_obs,
                         lambda p: f"{p['corpus']} {p['contract']} {p['threads']}T pin={p['pinned']}")
    rows_h4 = match_rows(preds["H4_history_v0543_lfco"], lambda p: (p["file"], p["contract"], p["threads"]), h4_obs,
                         lambda p: f"{p['file']} {p['contract']} {p['threads']}T pin={p['pinned']}")

    by_family: dict[str, list[dict[str, Any]]] = collections.defaultdict(list)
    by_conc: dict[str, list[dict[str, Any]]] = collections.defaultdict(list)
    for r in rows_h1 + rows_h2_sct + rows_h2_cpm + rows_h3 + rows_h4:
        by_family[r["family"]].append(r)
        by_conc[r["concurrency"]].append(r)

    counterexamples: list[dict[str, Any]] = []
    group_scores = {
        "H1_text8": _score_rows(rows_h1, counterexamples, "H1_text8", thresh),
        "H1_text8_1t": _score_rows([r for r in rows_h1 if r["threads"] == 1], [], "H1_text8_1t", thresh),
        "H1_text8_ge2": _score_rows([r for r in rows_h1 if r["threads"] >= 2], [], "H1_text8_ge2", thresh),
        "H2_sct_ge2": _score_rows([r for r in rows_h2_sct if r["threads"] >= 2], counterexamples, "H2_sct_ge2", thresh),
        "H2_cpm_ge2": _score_rows([r for r in rows_h2_cpm if r["threads"] >= 2], counterexamples, "H2_cpm_ge2", thresh),
        "H3_diverse_inmem": _score_rows(rows_h3, counterexamples, "H3_diverse_inmem", thresh),
        "H3_non_wikidata": _score_rows([r for r in rows_h3 if r["family"] != "F_wikidata_dec"], [], "H3_non_wikidata", thresh),
        "H3_inmem_lent": _score_rows([r for r in rows_h3 if r["contract"] == "inmem_lent"], [], "H3_inmem_lent", thresh),
        "H3_inmem_read": _score_rows([r for r in rows_h3 if r["contract"] == "inmem_read"], [], "H3_inmem_read", thresh),
        "H4_history_v0543": _score_rows(rows_h4, counterexamples, "H4_history_v0543", thresh),
        "H4_stream": _score_rows([r for r in rows_h4 if r["contract"] == "stream"], [], "H4_stream", thresh),
        "H4_whole": _score_rows([r for r in rows_h4 if r["contract"] == "whole"], [], "H4_whole", thresh),
        "H4_inmem_lent": _score_rows([r for r in rows_h4 if r["contract"] == "inmem_lent"], [], "H4_inmem_lent", thresh),
        "H4_inmem_read": _score_rows([r for r in rows_h4 if r["contract"] == "inmem_read"], [], "H4_inmem_read", thresh),
        "H4_low_1_4t": _score_rows([r for r in rows_h4 if r["threads"] <= 4], [], "H4_low_1_4t", thresh),
        "H4_mid_8_10t": _score_rows([r for r in rows_h4 if 8 <= r["threads"] <= 10], [], "H4_mid_8_10t", thresh),
        "H4_high_smt_12_20t": _score_rows([r for r in rows_h4 if r["threads"] >= 12], [], "H4_high_smt_12_20t", thresh),
    }

    family_scores = {fam: _score_rows(by_family[fam], [], f"FAM_{fam}", thresh) for fam in I4.ALL_FAMILIES}
    conc_scores = {c: _score_rows(by_conc[c], [], f"CONC_{c}", thresh) for c in I4.ALL_CONCURRENCY_REGIMES}

    unweighted_family_mape = {m: round(statistics.mean(family_scores[f][m]["mape_pct"] for f in I4.ALL_FAMILIES), 2) for m in M4.MODELS_V4}
    unweighted_conc_mape = {m: round(statistics.mean(conc_scores[c][m]["mape_pct"] for c in I4.ALL_CONCURRENCY_REGIMES), 2) for m in M4.MODELS_V4}

    # Wait-reasons blind levers
    wr_obs_map = {(c["file"], c["sink"]): c for c in ho["H5_interventions"]["wait_reasons"]["cells"]}
    wr_report = {}
    for key, val in preds["H5_blind_interventions"]["wait_reasons"].items():
        fn, sk, lever = key.split("_", 2)
        obs_c = wr_obs_map.get((fn, sk))
        if not obs_c:
            continue
        lv_name = {"base": "as shipped", "both_x4": "both limits x4", "window_x4": "window x4", "unread_x4": "unread bytes x4"}[lever]
        act_w = (obs_c["levers"].get(lv_name) or {}).get("stock")
        if act_w is None:
            continue
        wr_report[key] = {
            "actual_wall_ms": round(float(act_w), 2),
            "decoupled_v4_wall_ms": val["decoupled_v4"]["wall_ms"],
            "ws_traffic_wall_ms": val["ws_traffic_wall_ms"],
            "occupancy_only_wall_ms": val["occupancy_only_wall_ms"],
            "v4_err_pct": round(_pct_err(val["decoupled_v4"]["wall_ms"], float(act_w)), 2),
        }

    # cot_c04 blind file
    cot_c04_actual = {
        arm: v["rise"]["value"]
        for arm, v in ho["H2_cot_c04"].get("arms", {}).items()
        if isinstance(v, dict) and isinstance(v.get("rise"), dict) and "value" in v["rise"]
    }
    cot_errs = {m: [] for m in M4.MODELS_V4}
    for arm, act_r in cot_c04_actual.items():
        p = preds["H5_blind_interventions"]["cot_c04"].get(arm)
        if not p:
            continue
        for m in M4.MODELS_V4:
            cot_errs[m].append(abs(p[m]["rise"] - act_r) * 100.0)
    cot_mae_pp = {m: round(statistics.mean(v), 2) if v else None for m, v in cot_errs.items()}

    # KNOWN DIAGNOSTIC: #4271 / #4289
    diag_in = preds["KNOWN_DIAGNOSTIC_4271"]
    dc = diag_in["cells"]["x4_inmem_lent_hash_10t_pin"]
    diag_pass = dc["wall_saving_pct"] <= float(rules["diagnostic_4271_max_false_pos_pct"])
    diag_out = {
        "schema": 1,
        "role": "KNOWN_DIAGNOSTIC",
        "is_blind_test": False,
        "physical_i9_reference": {
            "source": "PR #4289 (MERGED LOSS record for PR #4271)",
            "wikidata_x4_10t_lent_wall_ratio": 0.982,
            "wikidata_x4_10t_read_wall_ratio": 0.980,
            "wikidata_x4_10t_cpu_drop_pct": -11.0,
            "wikidata_x4_10t_wall_drop_pct": -1.8,
            "json_x16_10t_lent_wall_ratio": 1.032,
            "json_x16_10t_read_wall_ratio": 1.081,
        },
        "v2_prior_false_positive_pct": 9.9,
        "v4_decoupled_diagnostic": {
            "max_false_pos_threshold_pct": float(rules["diagnostic_4271_max_false_pos_pct"]),
            "passed": diag_pass,
            "cells": diag_in["cells"],
        },
    }
    OUT_DIAG.write_text(json.dumps(diag_out, indent=2) + "\n")

    # Compare v2 vs v3 vs v4
    v2_ev = json.loads(V2_EVAL_PATH.read_text()) if V2_EVAL_PATH.exists() else {}
    v3_ev = json.loads(V3_EVAL_PATH.read_text()) if V3_EVAL_PATH.exists() else {}
    cmp = {}
    for g in ("H1_text8", "H3_diverse_inmem", "H4_history_v0543", "H4_stream", "H4_whole", "H4_inmem_lent", "H4_inmem_read", "H4_low_1_4t"):
        v2_m = v2_ev.get("group_wall_scores", {}).get(g, {}).get("overlap_aware", {}).get("mape_pct")
        v3_m = v3_ev.get("group_wall_scores", {}).get(g, {}).get("decoupled_v3", {}).get("mape_pct")
        v4_m = group_scores[g]["decoupled_v4"]["mape_pct"]
        cmp[g] = {"v2": v2_m, "v3": v3_m, "v4": v4_m, "v4_minus_v2_pp": round(v4_m - v2_m, 2) if v2_m is not None else None}

    beats_all_fam = all(unweighted_family_mape["decoupled_v4"] < unweighted_family_mape[m] for m in ("additive", "occupancy_only", "ws_traffic"))
    beats_all_conc = all(unweighted_conc_mape["decoupled_v4"] < unweighted_conc_mape[m] for m in ("additive", "occupancy_only", "ws_traffic"))
    beats_simple_fam = all(unweighted_family_mape["decoupled_v4"] < unweighted_family_mape[m] for m in ("additive", "occupancy_only"))
    beats_simple_conc = all(unweighted_conc_mape["decoupled_v4"] < unweighted_conc_mape[m] for m in ("additive", "occupancy_only"))
    beats_v2_all = all(cmp[g]["v4_minus_v2_pp"] is not None and cmp[g]["v4_minus_v2_pp"] < 0 for g in ("H1_text8", "H3_diverse_inmem", "H4_history_v0543"))
    big_gain_v2 = all(cmp[g]["v4_minus_v2_pp"] is not None and cmp[g]["v4_minus_v2_pp"] <= -10.0 for g in ("H1_text8", "H3_diverse_inmem", "H4_history_v0543"))
    wiki_ok = family_scores["F_wikidata_dec"]["decoupled_v4"]["mape_pct"] <= 12.0
    overall_ok = unweighted_family_mape["decoupled_v4"] <= 15.0
    ws_gap_fam = unweighted_family_mape["decoupled_v4"] - unweighted_family_mape["ws_traffic"]
    ws_gap_conc = unweighted_conc_mape["decoupled_v4"] - unweighted_conc_mape["ws_traffic"]

    if beats_all_fam and beats_all_conc and beats_v2_all and wiki_ok and overall_ok and diag_pass:
        verdict = "SUPPORTED"
    elif beats_simple_fam and beats_simple_conc and big_gain_v2 and diag_pass and ws_gap_fam <= 2.0 and ws_gap_conc <= 2.0:
        verdict = "PARTIAL"
    else:
        verdict = "NOT_SUPPORTED"

    eval_out = {
        "schema": 4,
        "verdict": verdict,
        "prior_verdicts_unchanged": {"v1": "PARTIAL", "v2": "NOT_SUPPORTED", "v3": "NOT_SUPPORTED"},
        "frozen_sha256": dl.sha256_file(FROZEN_PATH),
        "unweighted_lfco_family_mape_pct": unweighted_family_mape,
        "unweighted_lfco_concurrency_mape_pct": unweighted_conc_mape,
        "family_scores": family_scores,
        "concurrency_scores": conc_scores,
        "group_wall_scores": group_scores,
        "v2_v3_v4_comparison": cmp,
        "cot_c04_mae_pp": cot_mae_pp,
        "wait_reasons_blind_levers": wr_report,
        "diagnostic_4271_summary": {
            "role": "KNOWN_DIAGNOSTIC",
            "is_blind_test": False,
            "passed": diag_pass,
            "x4_lent_hash_10t_pin_saving_pct": dc["wall_saving_pct"],
            "x4_lent_hash_10t_pin_cpu_ratio": dc["cpu_ratio"],
        },
        "checks": {
            "beats_all_fam": beats_all_fam,
            "beats_all_conc": beats_all_conc,
            "beats_v2_all": beats_v2_all,
            "wiki_ok_le_12pct": wiki_ok,
            "overall_ok_le_15pct": overall_ok,
            "diag_4271_pass": diag_pass,
        },
        "n_counterexamples": len(counterexamples),
    }

    OUT_EVAL.write_text(json.dumps(eval_out, indent=2) + "\n")
    OUT_CE.write_text(json.dumps({"schema": 4, "count": len(counterexamples), "items": counterexamples}, indent=2) + "\n")

    lines = [
        f"=== v4 LFCO Evaluation Report — VERDICT: {verdict} ===",
        "Prior verdicts preserved untouched: v1=PARTIAL, v2=NOT_SUPPORTED, v3=NOT_SUPPORTED",
        "",
        "--- Unweighted LFCO Family MAPE (%) ---",
        "  " + ", ".join(f"{m}: {unweighted_family_mape[m]:.2f}%" for m in M4.MODELS_V4),
        "--- Unweighted LFCO Concurrency MAPE (%) ---",
        "  " + ", ".join(f"{m}: {unweighted_conc_mape[m]:.2f}%" for m in M4.MODELS_V4),
        "",
        "--- Per-Family LFCO MAPE (%) ---",
    ]
    for fam in I4.ALL_FAMILIES:
        s = family_scores[fam]
        lines.append(f"  {fam:16s} (n={s['decoupled_v4']['n']:3d}): " +
                     "  ".join(f"{m}={s[m]['mape_pct']:5.2f}%" for m in M4.MODELS_V4))
    lines.append("")
    lines.append("--- Per-Concurrency LFCO MAPE (%) ---")
    for c in I4.ALL_CONCURRENCY_REGIMES:
        s = conc_scores[c]
        lines.append(f"  {c:12s} (n={s['decoupled_v4']['n']:3d}): " +
                     "  ".join(f"{m}={s[m]['mape_pct']:5.2f}%" for m in M4.MODELS_V4))
    lines.append("")
    lines.append("--- Group Wall MAPE (%) ---")
    for g, s in group_scores.items():
        lines.append(f"  {g:20s} (n={s['decoupled_v4']['n']:3d}): " +
                     "  ".join(f"{m}={s[m]['mape_pct']:5.2f}%" for m in M4.MODELS_V4))
    lines.append("")
    lines.append("--- v2 -> v3 -> v4 Comparison (MAPE %) ---")
    for g, d in cmp.items():
        lines.append(f"  {g:20s}: v2={d['v2']}% -> v3={d['v3']}% -> v4={d['v4']}% (v4-v2={d['v4_minus_v2_pp']:+.2f} pp)")
    lines.append("")
    lines.append(f"--- cot_c04 MAE (pp): {cot_mae_pp} ---")
    lines.append(f"--- #4271/#4289 KNOWN DIAGNOSTIC (NOT blind test): v4={dc['wall_saving_pct']:+.2f}% wall (cpu ratio {dc['cpu_ratio']:.3f}) | pass={diag_pass} ---")
    lines.append(f"  Counterexamples logged: {len(counterexamples)}")
    report = "\n".join(lines) + "\n"
    OUT_REPORT.write_text(report)
    print(report)


if __name__ == "__main__":
    main()
