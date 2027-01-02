#!/usr/bin/env python3
"""Evaluate frozen v3 LFCO predictions, blind interventions, and #4271/#4289 known diagnostic.

Strictly read-only on `frozen_predictions_v3.json`: never refits or edits any prior version.
Preserves v1 (`PARTIAL`) and v2 (`NOT_SUPPORTED`) untouched.
"""
from __future__ import annotations

import collections
import json
import math
import statistics
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import data_loader as dl
import interface as I
import models_v3 as M3

FROZEN_PATH = HERE / "frozen_predictions_v3.json"
V2_EVAL_PATH = HERE / "results/v2_evaluation.json"
OUT_EVAL = HERE / "results/v3_evaluation.json"
OUT_CE = HERE / "results/v3_counterexamples.json"
OUT_REPORT = HERE / "results/v3_report.txt"
OUT_DIAG = HERE / "results/v3_diagnostic_4271.json"


def _pct_err(pred: float, actual: float) -> float:
    return 100.0 * (pred - actual) / max(1e-9, actual)


def _score_rows(rows: list[dict[str, Any]], counterexamples: list[dict[str, Any]], group_name: str, thresh: float) -> dict[str, Any]:
    by_m: dict[str, list[float]] = {m: [] for m in M3.MODELS_V3}
    by_m_signed: dict[str, list[float]] = {m: [] for m in M3.MODELS_V3}
    for r in rows:
        act = r["actual_wall_ms"]
        errs: dict[str, float] = {}
        for m in M3.MODELS_V3:
            pe = _pct_err(r["models"][m]["wall_ms"], act)
            by_m[m].append(abs(pe))
            by_m_signed[m].append(pe)
            errs[m] = pe
        best_rival = min(abs(errs[m]) for m in M3.MODELS_V3 if m != "decoupled_v3")
        if abs(errs["decoupled_v3"]) > thresh or (abs(errs["decoupled_v3"]) - best_rival) > 2.0:
            counterexamples.append({
                "group": group_name,
                "label": r["label"],
                "family": r.get("family"),
                "concurrency": r.get("concurrency"),
                "fold": r.get("fold"),
                "actual_wall_ms": round(act, 3),
                "actual_cpu_ms": round(r["actual_cpu_ms"], 3) if r.get("actual_cpu_ms") is not None else None,
                "pred_wall_ms": {m: round(r["models"][m]["wall_ms"], 3) for m in M3.MODELS_V3},
                "pred_cpu_ms": {m: round(r["models"][m]["cpu_ms"], 3) for m in M3.MODELS_V3},
                "pct_err": {m: round(errs[m], 2) for m in M3.MODELS_V3},
                "engine": r["models"]["decoupled_v3"]["engine"],
                "workers": r["models"]["decoupled_v3"]["workers"],
                "copiers": r["models"]["decoupled_v3"]["copiers"],
                "segmented_blocks": r["models"]["decoupled_v3"]["segmented_blocks"],
            })
    out: dict[str, Any] = {}
    for m in M3.MODELS_V3:
        vals = by_m[m]
        svals = by_m_signed[m]
        out[m] = {
            "n": len(vals),
            "mape_pct": round(statistics.mean(vals), 2) if vals else 0.0,
            "median_ape_pct": round(statistics.median(vals), 2) if vals else 0.0,
            "bias_pct": round(statistics.mean(svals), 2) if svals else 0.0,
            "max_ape_pct": round(max(vals), 2) if vals else 0.0,
        }
    return out


def main() -> None:
    frozen = json.loads(FROZEN_PATH.read_text())
    rules = frozen["falsification_rules"]
    thresh = float(rules["counterexample_threshold_pct"])
    ho = dl.load_holdouts_i9()
    preds = frozen["predictions"]

    # Build lookup tables for physical i9 observations
    h1_obs = {(r["contract"], r["threads"]): r for r in ho["H1_text8"]}
    h2_sct_obs = {(r["file"], r["contract"], r["threads"]): r for r in ho["H2_sct_december"]}
    h2_cpm_obs = {(r["file"], r["contract"], r["threads"]): r for r in ho["H2_cpm_december"]}
    h4_obs = {(r["file"], r["contract"], r["threads"]): r for r in ho["H4_history_v0543"]}

    # Load H3 including wikidata/wikidata-x4 stock-lent-D / stock-read-D directly from verdict.json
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
            h3_obs[(corp, contr, t, pinned)] = {
                "wall_ms": float(wall_ms),
                "cpu_ms": float(vd["cpu_ms"][k]),
                "source": src_name,
            }

    def match_rows(pred_list: list[dict[str, Any]], key_fn, obs_map, label_fn) -> list[dict[str, Any]]:
        matched = []
        for p in pred_list:
            k = key_fn(p)
            if k not in obs_map:
                continue
            o = obs_map[k]
            matched.append({
                "label": label_fn(p),
                "family": p["family"],
                "concurrency": p["concurrency"],
                "fold": p["fold"],
                "contract": p["contract"],
                "threads": p["threads"],
                "actual_wall_ms": o["wall_ms"],
                "actual_cpu_ms": o.get("cpu_ms"),
                "models": p["models"],
            })
        return matched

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

    # Deduplicated LFCO pool by family and by concurrency regime (avoiding double counting)
    all_lfco = rows_h1 + rows_h2_sct + rows_h2_cpm + rows_h3 + rows_h4
    by_family: dict[str, list[dict[str, Any]]] = collections.defaultdict(list)
    by_conc: dict[str, list[dict[str, Any]]] = collections.defaultdict(list)
    for r in all_lfco:
        by_family[r["family"]].append(r)
        by_conc[r["concurrency"]].append(r)

    counterexamples: list[dict[str, Any]] = []
    group_scores: dict[str, Any] = {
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

    family_scores = {fam: _score_rows(by_family[fam], [], f"FAM_{fam}", thresh) for fam in I.ALL_FAMILIES}
    conc_scores = {c: _score_rows(by_conc[c], [], f"CONC_{c}", thresh) for c in I.ALL_CONCURRENCY_REGIMES}

    unweighted_family_mape = {
        m: round(statistics.mean(family_scores[f][m]["mape_pct"] for f in I.ALL_FAMILIES), 2)
        for m in M3.MODELS_V3
    }
    unweighted_conc_mape = {
        m: round(statistics.mean(conc_scores[c][m]["mape_pct"] for c in I.ALL_CONCURRENCY_REGIMES), 2)
        for m in M3.MODELS_V3
    }

    # Blind H5 interventions: cpm_interventions, wait-reasons levers, bn_c04, cot_c04
    iv_obs = {(x["id"], x["contract"], int(x["threads"]), x["file"]): x for x in ho["H5_interventions"]["cpm_interventions"]}
    cpm_iv_report = []
    for p in preds["H5_blind_interventions"]["cpm_interventions"]:
        k = (p["id"], p["contract"], int(p["threads"]), p["file"])
        if k not in iv_obs:
            continue
        o = iv_obs[k]
        cpm_iv_report.append({
            "id": p["id"], "contract": p["contract"], "threads": p["threads"], "file": p["file"],
            "measured_delta_ms": o.get("measured_ms", o.get("delta_ms")),
            "old_replay_delta_ms": o.get("old_ms", o.get("replay_ms")),
            "pred_delta_ms": p["deltas_ms"],
        })

    # Wait-reasons levers (`both_x4`, `window_x4`, `unread_x4` — NOT used in fit!)
    wr_obs_map = {(c["file"], c["sink"]): c for c in ho["H5_interventions"]["wait_reasons"]["cells"]}
    wr_report = {}
    for key, val in preds["H5_blind_interventions"]["wait_reasons"].items():
        fn, sk, lever = key.split("_", 2)
        obs_c = wr_obs_map.get((fn, sk))
        if not obs_c:
            continue
        lv_map = {
            "base": "as shipped",
            "both_x4": "both limits x4",
            "window_x4": "window x4",
            "unread_x4": "unread bytes x4",
        }
        lv_name = lv_map[lever]
        lv_entry = obs_c["levers"].get(lv_name, {})
        act_w = lv_entry.get("stock") if isinstance(lv_entry, dict) else None
        if act_w is None:
            continue
        wr_report[key] = {
            "actual_wall_ms": round(float(act_w), 2),
            "decoupled_v3_wall_ms": val["decoupled_v3"]["wall_ms"],
            "ws_traffic_wall_ms": val["ws_traffic_wall_ms"],
            "occupancy_only_wall_ms": val["occupancy_only_wall_ms"],
            "v3_err_pct": round(_pct_err(val["decoupled_v3"]["wall_ms"], float(act_w)), 2),
        }

    # bn_c04 & cot_c04 blind file comparisons
    bn_c04_actual = {}
    for arm, v in ho["H2_bn_c04"].get("over_five", {}).items():
        if isinstance(v, dict) and "value" in v:
            bn_c04_actual[f"five beside {arm}" if arm != "ten" else "ten"] = v["value"]
    cot_c04_actual = {
        arm: v["rise"]["value"]
        for arm, v in ho["H2_cot_c04"].get("arms", {}).items()
        if isinstance(v, dict) and "rise" in v and isinstance(v["rise"], dict) and "value" in v["rise"]
    }
    cot_errs = {m: [] for m in M3.MODELS_V3}
    cot_table = {}
    for arm, act_r in cot_c04_actual.items():
        p = preds["H5_blind_interventions"]["cot_c04"].get(arm)
        if not p:
            continue
        row = {"actual_rise": round(act_r, 4)}
        for m in M3.MODELS_V3:
            pr = p[m]["rise"]
            row[m] = round(pr, 4)
            cot_errs[m].append(abs(pr - act_r) * 100.0)
        cot_table[arm] = row
    cot_mae_pp = {m: round(statistics.mean(v), 2) if v else None for m, v in cot_errs.items()}

    # KNOWN DIAGNOSTIC: #4271 / #4289 (explicitly NOT a blind test!)
    diag_in = preds["KNOWN_DIAGNOSTIC_4271"]
    diag_check = diag_in["cells"]["x4_inmem_lent_hash_10t_pin"]
    diag_pass = diag_check["wall_saving_pct"] <= float(rules["diagnostic_4271_max_false_pos_pct"])
    v2_fp_saving_pct = 9.9  # Prior v2 false-positive forecast from c851ecaf7
    diag_out = {
        "schema": 1,
        "role": "KNOWN_DIAGNOSTIC",
        "is_blind_test": False,
        "physical_i9_reference": {
            "source": "PR #4289 (MERGED LOSS record for PR #4271)",
            "wikidata_x4_10t_lent_wall_ratio": 0.982,
            "wikidata_x4_10t_lent_ci95": [0.972, 0.993],
            "wikidata_x4_10t_read_wall_ratio": 0.980,
            "wikidata_x4_10t_read_ci95": [0.956, 1.005],
            "wikidata_x4_10t_cpu_drop_pct": -11.0,
            "wikidata_x4_10t_wall_drop_pct": -1.8,
            "json_x16_10t_lent_wall_ratio": 1.032,
            "json_x16_10t_read_wall_ratio": 1.081,
            "json_x16_note": "No json-x16 block counts checked into repo; excluded from numerical sim.",
        },
        "v2_prior_false_positive": {
            "verdict": "NOT_SUPPORTED (preserved untouched)",
            "predicted_worker_cut_saving_pct": v2_fp_saving_pct,
            "failure_reason": "hash priced at 72 ms/GB without consumer L3 pressure caused false-positive wall win.",
        },
        "v3_decoupled_diagnostic": {
            "max_false_pos_threshold_pct": float(rules["diagnostic_4271_max_false_pos_pct"]),
            "passed": diag_pass,
            "cells": diag_in["cells"],
        },
    }
    OUT_DIAG.parent.mkdir(parents=True, exist_ok=True)
    OUT_DIAG.write_text(json.dumps(diag_out, indent=2) + "\n")

    # Compare against preserved v2 evaluation (read-only!)
    v2_ev = json.loads(V2_EVAL_PATH.read_text()) if V2_EVAL_PATH.exists() else {}
    v2_cmp = {}
    for g in ("H1_text8", "H3_diverse_inmem", "H4_history_v0543"):
        v2_m = v2_ev.get("group_wall_scores", {}).get(g, {}).get("overlap_aware", {}).get("mape_pct")
        v3_m = group_scores[g]["decoupled_v3"]["mape_pct"]
        v2_cmp[g] = {"v2_overlap_aware_mape_pct": v2_m, "v3_decoupled_mape_pct": v3_m, "delta_pp": round(v3_m - v2_m, 2) if v2_m is not None else None}

    # Verdict under pre-registered rules
    beats_all_fam = all(unweighted_family_mape["decoupled_v3"] < unweighted_family_mape[m] for m in ("additive", "occupancy_only", "ws_traffic"))
    beats_all_conc = all(unweighted_conc_mape["decoupled_v3"] < unweighted_conc_mape[m] for m in ("additive", "occupancy_only", "ws_traffic"))
    beats_simple_fam = all(unweighted_family_mape["decoupled_v3"] < unweighted_family_mape[m] for m in ("additive", "occupancy_only"))
    beats_simple_conc = all(unweighted_conc_mape["decoupled_v3"] < unweighted_conc_mape[m] for m in ("additive", "occupancy_only"))
    beats_v2_all = all(v["delta_pp"] is not None and v["delta_pp"] < 0 for v in v2_cmp.values())
    big_gain_over_v2 = all(v["delta_pp"] is not None and v["delta_pp"] <= -10.0 for v in v2_cmp.values())
    wiki_ok = family_scores["F_wikidata_dec"]["decoupled_v3"]["mape_pct"] <= 12.0
    overall_ok = unweighted_family_mape["decoupled_v3"] <= 15.0
    ws_gap_fam = unweighted_family_mape["decoupled_v3"] - unweighted_family_mape["ws_traffic"]
    ws_gap_conc = unweighted_conc_mape["decoupled_v3"] - unweighted_conc_mape["ws_traffic"]

    if beats_all_fam and beats_all_conc and beats_v2_all and wiki_ok and overall_ok and diag_pass:
        verdict = "SUPPORTED"
    elif beats_simple_fam and beats_simple_conc and big_gain_over_v2 and diag_pass and ws_gap_fam <= 2.0 and ws_gap_conc <= 2.0:
        verdict = "PARTIAL"
    else:
        verdict = "NOT_SUPPORTED"

    eval_out = {
        "schema": 3,
        "verdict": verdict,
        "prior_verdicts_unchanged": {"v1": "PARTIAL", "v2": "NOT_SUPPORTED"},
        "frozen_sha256": dl.sha256_file(FROZEN_PATH),
        "unweighted_lfco_family_mape_pct": unweighted_family_mape,
        "unweighted_lfco_concurrency_mape_pct": unweighted_conc_mape,
        "family_scores": family_scores,
        "concurrency_scores": conc_scores,
        "group_wall_scores": group_scores,
        "v2_vs_v3_comparison": v2_cmp,
        "cot_c04_mae_pp": cot_mae_pp,
        "cot_c04_table": cot_table,
        "wait_reasons_blind_levers": wr_report,
        "cpm_interventions": cpm_iv_report,
        "diagnostic_4271_summary": {
            "role": "KNOWN_DIAGNOSTIC",
            "is_blind_test": False,
            "passed": diag_pass,
            "x4_lent_hash_10t_pin_saving_pct": diag_check["wall_saving_pct"],
            "x4_lent_hash_10t_pin_cpu_ratio": diag_check["cpu_ratio"],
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
    OUT_CE.write_text(json.dumps({"schema": 3, "count": len(counterexamples), "items": counterexamples}, indent=2) + "\n")

    lines = [
        f"=== v3 LFCO Evaluation Report — VERDICT: {verdict} ===",
        "Prior verdicts preserved untouched: v1=PARTIAL, v2=NOT_SUPPORTED",
        "",
        "--- Unweighted LFCO Family MAPE (%) ---",
        "  " + ", ".join(f"{m}: {unweighted_family_mape[m]:.2f}%" for m in M3.MODELS_V3),
        "--- Unweighted LFCO Concurrency MAPE (%) ---",
        "  " + ", ".join(f"{m}: {unweighted_conc_mape[m]:.2f}%" for m in M3.MODELS_V3),
        "",
        "--- Per-Family LFCO MAPE (%) ---",
    ]
    for fam in I.ALL_FAMILIES:
        s = family_scores[fam]
        lines.append(f"  {fam:16s} (n={s['decoupled_v3']['n']:3d}): " +
                     "  ".join(f"{m}={s[m]['mape_pct']:5.2f}%" for m in M3.MODELS_V3))
    lines.append("")
    lines.append("--- Per-Concurrency LFCO MAPE (%) ---")
    for c in I.ALL_CONCURRENCY_REGIMES:
        s = conc_scores[c]
        lines.append(f"  {c:12s} (n={s['decoupled_v3']['n']:3d}): " +
                     "  ".join(f"{m}={s[m]['mape_pct']:5.2f}%" for m in M3.MODELS_V3))
    lines.append("")
    lines.append("--- Group Wall MAPE (%) ---")
    for g, s in group_scores.items():
        lines.append(f"  {g:20s} (n={s['decoupled_v3']['n']:3d}): " +
                     "  ".join(f"{m}={s[m]['mape_pct']:5.2f}%" for m in M3.MODELS_V3))
    lines.append("")
    lines.append("--- v2 (NOT_SUPPORTED) vs v3 (LFCO) Comparison ---")
    for g, d in v2_cmp.items():
        lines.append(f"  {g:20s}: v2={d['v2_overlap_aware_mape_pct']}% -> v3={d['v3_decoupled_mape_pct']}% (delta={d['delta_pp']:+.2f} pp)")
    lines.append("")
    lines.append("--- #4271/#4289 KNOWN DIAGNOSTIC (NOT blind test) ---")
    lines.append(f"  v2 false-positive saving: {v2_fp_saving_pct:.1f}% | v3 x4 lent hash 10T pin: {diag_check['wall_saving_pct']:+.2f}% wall (cpu ratio {diag_check['cpu_ratio']:.3f}) | pass={diag_pass}")
    lines.append(f"  Counterexamples logged: {len(counterexamples)}")
    report = "\n".join(lines) + "\n"
    OUT_REPORT.write_text(report)
    print(report)


if __name__ == "__main__":
    main()
