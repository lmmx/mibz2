#!/usr/bin/env python3
"""Evaluate frozen predictions of all 4 competing models against archived physical i9 holdouts.

Strictly read-only with respect to parameters: reads `frozen_predictions.json` and never refits.
Outputs:
  - results/evaluation.json
  - results/report.txt
  - results/counterexamples.json
"""
from __future__ import annotations

import json
import math
import statistics
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import data_loader as dl

MODELS = ("additive", "occupancy_only", "ws_traffic", "overlap_aware")
FROZEN_PATH = HERE / "frozen_predictions.json"
OUT_DIR = HERE / "results"


def _err_stats(pairs: list[tuple[float, float, list[float] | None]]) -> dict[str, Any]:
    """pairs = [(pred, meas, ci90_or_None), ...]. Returns bias%, MAPE%, worst%, ci_coverage."""
    if not pairs:
        return {"n": 0, "bias_pct": None, "mape_pct": None, "worst_pct": None, "ci90_cov": None}
    errs = [100.0 * (p - m) / m for p, m, _ in pairs if m > 0]
    cov_pairs = [(m, ci) for _, m, ci in pairs if ci is not None]
    cov = (
        sum(1 for m, ci in cov_pairs if ci[0] <= m <= ci[1]) / len(cov_pairs)
        if cov_pairs
        else None
    )
    return {
        "n": len(errs),
        "bias_pct": round(statistics.mean(errs), 2),
        "mape_pct": round(statistics.mean(abs(e) for e in errs), 2),
        "median_abs_pct": round(statistics.median(abs(e) for e in errs), 2),
        "worst_pct": round(max(abs(e) for e in errs), 2),
        "ci90_cov": round(cov, 3) if cov is not None else None,
    }


def _sign_ok(pred: float, meas: float, tol: float = 0.5) -> bool:
    if abs(meas) <= tol and abs(pred) <= max(tol, 1.5):
        return True
    return (pred >= 0 and meas >= 0) or (pred <= 0 and meas <= 0)


def decide_verdict(group_scores: dict[str, dict[str, Any]], h5_summary: dict[str, Any]) -> str:
    """Apply frozen falsification rules identically."""
    core_groups = ["H1_text8", "H2_december", "H3_diverse_inmem", "H4_history_v0543"]
    wins = 0
    beats_simple = 0
    for g in core_groups:
        gs = group_scores.get(g, {})
        if not all(m in gs and gs[m]["mape_pct"] is not None for m in MODELS):
            continue
        oa = gs["overlap_aware"]["mape_pct"]
        if oa < min(gs["additive"]["mape_pct"], gs["occupancy_only"]["mape_pct"], gs["ws_traffic"]["mape_pct"]):
            wins += 1
        if oa < gs["additive"]["mape_pct"] and oa < gs["occupancy_only"]["mape_pct"]:
            beats_simple += 1
    h4_mape = group_scores.get("H4_history_v0543", {}).get("overlap_aware", {}).get("mape_pct")
    consume_ok = h5_summary.get("consume_100us_memory_improved", False)
    if wins >= 3 and (h4_mape is not None and h4_mape <= 10.0) and consume_ok:
        return "SUPPORTED"
    if beats_simple >= 3 or (wins >= 2) or consume_ok:
        return "PARTIAL"
    return "NOT_SUPPORTED"


def evaluate(frozen: dict[str, Any], holdouts: dict[str, Any]) -> tuple[dict[str, Any], list[dict[str, Any]]]:
    preds = frozen["predictions"]
    rules = frozen["falsification_rules"]
    ce_thr = float(rules["counterexample_threshold_pct"])
    rival_thr = float(rules["rival_loss_threshold_pct"])

    counterexamples: list[dict[str, Any]] = []
    group_pairs: dict[str, dict[str, list[tuple[float, float, list[float] | None]]]] = {}
    cpu_pairs: dict[str, dict[str, list[tuple[float, float, list[float] | None]]]] = {}

    def record(group: str, label: str, model_map: dict[str, Any], meas_wall: float, meas_cpu: float | None = None, meta: dict[str, Any] | None = None) -> None:
        gp = group_pairs.setdefault(group, {m: [] for m in MODELS})
        cp = cpu_pairs.setdefault(group, {m: [] for m in MODELS})
        errs_w: dict[str, float] = {}
        for m in MODELS:
            pw = float(model_map[m]["wall_ms"])
            ci = model_map[m].get("wall_ci90_ms")
            gp[m].append((pw, meas_wall, ci))
            errs_w[m] = 100.0 * (pw - meas_wall) / meas_wall
            if meas_cpu is not None:
                pc = float(model_map[m]["cpu_ms"])
                cp[m].append((pc, meas_cpu, None))
        oa_abs = abs(errs_w["overlap_aware"])
        best_rival_name = min(("additive", "occupancy_only", "ws_traffic"), key=lambda r: abs(errs_w[r]))
        best_rival_abs = abs(errs_w[best_rival_name])
        if oa_abs > ce_thr or (oa_abs - best_rival_abs) > rival_thr:
            counterexamples.append({
                "group": group,
                "label": label,
                "meas_wall_ms": round(meas_wall, 3),
                "meas_cpu_ms": round(meas_cpu, 3) if meas_cpu is not None else None,
                "pred_wall_ms": {m: round(float(model_map[m]["wall_ms"]), 3) for m in MODELS},
                "err_pct": {m: round(errs_w[m], 2) for m in MODELS},
                "oa_abs_err_pct": round(oa_abs, 2),
                "best_rival": best_rival_name,
                "best_rival_abs_err_pct": round(best_rival_abs, 2),
                "reason": "over_10pct" if oa_abs > ce_thr else "lost_to_rival_gt_2pct",
                "meta": meta or {},
            })

    # H1: text8
    h1_idx = {(r["contract"], r["threads"]): r["models"] for r in preds["H1_text8"]}
    for obs in holdouts["H1_text8"]:
        key = (obs["contract"], obs["threads"])
        if key in h1_idx:
            # Score wall (and cpu separately) — exclude 1T stream/memory/whole from main H1 or include clearly
            record("H1_text8", f"text8 {obs['contract']} {obs['threads']}T", h1_idx[key], obs["wall_ms"], obs["cpu_ms"], {"contract": obs["contract"], "threads": obs["threads"]})
            if obs["threads"] == 1 and obs["contract"] != "one":
                record("H1_text8_1t_cells", f"text8 {obs['contract']} 1T", h1_idx[key], obs["wall_ms"], obs["cpu_ms"])
            elif obs["threads"] >= 2 or obs["contract"] == "one":
                record("H1_text8_main", f"text8 {obs['contract']} {obs['threads']}T", h1_idx[key], obs["wall_ms"], obs["cpu_ms"])

    # H2a: SCT December (excluding c05 which contributed to training v43 edge_ms, and c07 missing counts)
    h2_sct_idx = {(r["file"], r["contract"], r["threads"]): r["models"] for r in preds["H2_sct_december"]}
    for obs in holdouts["H2_sct_december"]:
        key = (obs["file"], obs["contract"], obs["threads"])
        if key in h2_sct_idx:
            record("H2_december", f"sct:{obs['file']} {obs['contract']} {obs['threads']}T", h2_sct_idx[key], obs["wall_ms"], obs["cpu_ms"], {"source": "sct", "file": obs["file"], "threads": obs["threads"]})
            if obs["threads"] >= 2:
                record("H2_sct_ge2", f"sct:{obs['file']} {obs['contract']} {obs['threads']}T", h2_sct_idx[key], obs["wall_ms"], obs["cpu_ms"])

    # H2b: CPM December (c00, c03, c04)
    h2_cpm_idx = {(r["file"], r["contract"], r["threads"]): r["models"] for r in preds["H2_cpm_december"]}
    for obs in holdouts["H2_cpm_december"]:
        key = (obs["file"], obs["contract"], obs["threads"])
        if key in h2_cpm_idx:
            record("H2_december", f"cpm:{obs['file']} {obs['contract']} {obs['threads']}T", h2_cpm_idx[key], obs["wall_ms"], None, {"source": "cpm", "file": obs["file"], "threads": obs["threads"]})
            if obs["threads"] >= 2:
                record("H2_cpm_ge2", f"cpm:{obs['file']} {obs['contract']} {obs['threads']}T", h2_cpm_idx[key], obs["wall_ms"], None)

    # H2c: v0.5.43 validation c02
    for obs in holdouts["H2_v43_c02"]:
        key = ("c02", obs["contract"], obs["threads"])
        if key in h2_sct_idx:
            record("H2_v43_c02", f"v43:c02 {obs['contract']} {obs['threads']}T", h2_sct_idx[key], obs["wall_ms"], None)

    # H2d: busy-neighbours c04 & cache-or-traffic c04 (held-out file!)
    bn_c04_meas = holdouts["H2_bn_c04"]
    bn_c04_res: dict[str, Any] = {}
    for arm in ("five beside spinning", "five beside a decode"):
        meas_r = float(bn_c04_meas["over_five"][arm]["value"])
        pr = preds["H2_bn_c04"][arm]
        bn_c04_res[arm] = {
            "meas_rise_pct": round(100 * meas_r, 2),
            "pred_rise_pct": {m: round(100 * pr[m]["rise_over_five"], 2) for m in MODELS},
            "abs_err_pp": {m: round(abs(100 * (pr[m]["rise_over_five"] - meas_r)), 2) for m in MODELS},
        }
    cot_c04_meas = holdouts["H2_cot_c04"]["arms"]
    cot_c04_errs: dict[str, list[float]] = {m: [] for m in MODELS}
    cot_c04_rows: dict[str, Any] = {}
    for arm, am in cot_c04_meas.items():
        if arm == "alone":
            continue
        meas_r = float(am["rise"]["value"])
        pr = preds["H2_cot_c04"][arm]
        row_e = {}
        for m in MODELS:
            e = abs(100.0 * (pr[m]["rise"] - meas_r))
            cot_c04_errs[m].append(e)
            row_e[m] = round(e, 2)
        cot_c04_rows[arm] = {
            "meas_rise_pct": round(100 * meas_r, 2),
            "pred_rise_pct": {m: round(100 * pr[m]["rise"], 2) for m in MODELS},
            "abs_err_pp": row_e,
        }
    cot_c04_mae_pp = {m: round(statistics.mean(cot_c04_errs[m]), 2) for m in MODELS}

    # H3: diverse corpora lent & Read (inmem-low-threads & inmem-lent-delivery)
    h3_idx = {(r["corpus"], r["contract"], r["threads"], r["pinned"]): r["models"] for r in preds["H3_diverse_inmem"]}
    for obs in holdouts["H3_diverse_inmem"]:
        key = (obs["corpus"], obs["contract"], obs["threads"], obs["pinned"])
        if key in h3_idx:
            tag = f"{obs['corpus']} {obs['contract']} {obs['threads']}T{'(pin)' if obs['pinned'] else ''}"
            record("H3_diverse_inmem", tag, h3_idx[key], obs["wall_ms"], obs["cpu_ms"], {"corpus": obs["corpus"], "contract": obs["contract"], "threads": obs["threads"]})
            record(f"H3_{obs['contract']}", tag, h3_idx[key], obs["wall_ms"], obs["cpu_ms"])

    # H4: 0.5.43 History concurrency sweeps (low 1/2/4, mid 8/10, high/SMT 12/16/20)
    h4_idx = {(r["file"], r["contract"], r["threads"]): r["models"] for r in preds["H4_history_v0543"]}
    for obs in holdouts["H4_history_v0543"]:
        key = (obs["file"], obs["contract"], obs["threads"])
        if key in h4_idx:
            t = obs["threads"]
            regime = "low_1_4t" if t <= 4 else ("mid_8_10t" if t <= 10 else "high_smt_12_20t")
            tag = f"hist:{obs['file']} {obs['contract']} {t}T"
            record("H4_history_v0543", tag, h4_idx[key], obs["wall_ms"], obs.get("cpu_ms"), {"contract": obs["contract"], "threads": t, "regime": regime})
            record(f"H4_{regime}", tag, h4_idx[key], obs["wall_ms"], obs.get("cpu_ms"))
            record(f"H4_{obs['contract']}", tag, h4_idx[key], obs["wall_ms"], obs.get("cpu_ms"))

    # H5: causal interventions + wait-reasons + retrospective #4258/#4243
    cpm_iv_meas = {
        (r["id"], r["contract"], int(r["threads"]), r["file"]): r
        for r in holdouts["H5_interventions"]["cpm_interventions"]
    }
    iv_rows: list[dict[str, Any]] = []
    iv_abs_err = {m: [] for m in MODELS}
    consume_mem_improved = False
    for pr in preds["H5_interventions"]["cpm_interventions"]:
        key = (pr["id"], pr["contract"], int(pr["threads"]), pr["file"])
        obs = cpm_iv_meas.get(key)
        if not obs:
            continue
        meas_d = float(obs["measured_ms"])
        old_d = float(obs["delta_ms"])
        errs = {}
        for m in MODELS:
            e = abs(pr["deltas_ms"][m] - meas_d)
            iv_abs_err[m].append(e)
            errs[m] = round(e, 3)
        if pr["id"] == "consume+100us" and pr["contract"] == "memory":
            consume_mem_improved = abs(pr["deltas_ms"]["overlap_aware"] - meas_d) < abs(old_d - meas_d)
        iv_rows.append({
            "id": pr["id"],
            "contract": pr["contract"],
            "threads": pr["threads"],
            "file": pr["file"],
            "meas_delta_ms": round(meas_d, 3),
            "old_replay_delta_ms": round(old_d, 3),
            "pred_delta_ms": pr["deltas_ms"],
            "abs_err_ms": errs,
        })

    # Wait-reasons x4 ends vs hash & both_x4 check
    wr_cells = holdouts["H5_interventions"]["wait_reasons"]["cells"]
    wr_summary: dict[str, Any] = {}
    for c in wr_cells:
        if c.get("build") == "0.5.42" and c.get("file") in ("x4", "c05") and c.get("sink") in ("ends", "hash"):
            lev = c.get("lever", "base")
            if lev in ("base", "both_x4", "both limits x4", "window x4", "unread bytes x4"):
                k_lev = {"both limits x4": "both_x4", "window x4": "window_x4", "unread bytes x4": "unread_x4"}.get(lev, lev)
                pk = f"{c['file']}_{c['sink']}_{k_lev}"
                if pk in preds["H5_interventions"]["wait_reasons"]:
                    pr = preds["H5_interventions"]["wait_reasons"][pk]
                    wr_summary[pk] = {
                        "meas_wall_ms": c.get("wall_ms"),
                        "pred_overlap_wall_ms": pr["overlap_aware"]["wall_ms"],
                        "pred_ws_traffic_wall_ms": pr["ws_traffic_wall_ms"],
                        "pred_occ_wall_ms": pr["occupancy_only_wall_ms"],
                        "pred_wait_parts": pr["overlap_aware"]["wait_parts"],
                    }

    h5_summary = {
        "cpm_intervention_mae_ms": {m: round(statistics.mean(iv_abs_err[m]), 3) for m in MODELS},
        "consume_100us_memory_improved": consume_mem_improved,
        "cpm_interventions": iv_rows,
        "wait_reasons_summary": wr_summary,
        "retrospective": preds["H5_interventions"]["retrospective"],
    }

    group_scores = {
        g: {m: _err_stats(ps[m]) for m in MODELS}
        for g, ps in sorted(group_pairs.items())
    }
    cpu_scores = {
        g: {m: _err_stats(ps[m]) for m in MODELS}
        for g, ps in sorted(cpu_pairs.items())
    }

    verdict = decide_verdict(group_scores, h5_summary)
    counterexamples.sort(key=lambda r: -r["oa_abs_err_pct"])

    result = {
        "schema": 1,
        "measurement_kind": "PHYSICAL_I9",
        "frozen_sha256": dl.sha256_file(FROZEN_PATH),
        "verdict": verdict,
        "falsification_rules": rules,
        "group_wall_scores": group_scores,
        "group_cpu_scores": cpu_scores,
        "H2_bn_c04": bn_c04_res,
        "H2_cot_c04_mae_pp": cot_c04_mae_pp,
        "H2_cot_c04_rows": cot_c04_rows,
        "H5_summary": h5_summary,
        "counterexamples_count": len(counterexamples),
    }
    return result, counterexamples


def format_report(res: dict[str, Any], ce: list[dict[str, Any]]) -> str:
    lines = [
        f"VERDICT (frozen falsification rules): {res['verdict']}",
        f"frozen_predictions.json sha256: {res['frozen_sha256'][:16]}...",
        "",
        "=== Wall-Time MAPE% (bias%) across Holdout Groups (PHYSICAL_I9) ===",
        f"{'Group':22s} {'n':>4s} | {'additive':>13s} | {'occupancy':>13s} | {'ws_traffic':>13s} | {'overlap_aware':>13s} | {'CI90':>5s}",
        "-" * 98,
    ]
    for g, gs in res["group_wall_scores"].items():
        n = gs["overlap_aware"]["n"]
        cov = gs["overlap_aware"]["ci90_cov"]
        cov_s = f"{cov:.2f}" if cov is not None else "  -  "
        cols = " | ".join(
            f"{gs[m]['mape_pct']:5.1f}% ({gs[m]['bias_pct']:+5.1f})"
            if gs[m]["mape_pct"] is not None
            else f"{'-':>13s}"
            for m in MODELS
        )
        lines.append(f"{g:22s} {n:4d} | {cols} | {cov_s:>5s}")

    lines += ["", "=== CPU-Time MAPE% (bias%) where measured (PHYSICAL_I9) ==="]
    for g, gs in res["group_cpu_scores"].items():
        n = gs["overlap_aware"]["n"]
        if n == 0:
            continue
        cols = " | ".join(f"{gs[m]['mape_pct']:5.1f}% ({gs[m]['bias_pct']:+5.1f})" for m in MODELS)
        lines.append(f"{g:22s} {n:4d} | {cols}")

    lines += [
        "",
        "=== H2_bn_c04 (standby vs active neighbour rise over five cores) ===",
    ]
    for arm, d in res["H2_bn_c04"].items():
        lines.append(f"  {arm:22s}: meas={d['meas_rise_pct']:+5.1f}% | pred={d['pred_rise_pct']}")

    lines += [
        "",
        f"=== H2_cot_c04 MAE (percentage points of rise over alone) ===",
        f"  {res['H2_cot_c04_mae_pp']}",
        "",
        "=== H5 Causal Interventions MAE (ms) ===",
        f"  {res['H5_summary']['cpm_intervention_mae_ms']}",
        f"  consume+100us memory improved over old replay: {res['H5_summary']['consume_100us_memory_improved']}",
        f"  Retrospective checks: {res['H5_summary']['retrospective']}",
        "",
        f"=== Top 12 Counterexamples ({len(ce)} total logged to counterexamples.json) ===",
    ]
    for row in ce[:12]:
        lines.append(
            f"  [{row['group']}] {row['label']:34s} meas={row['meas_wall_ms']:7.2f}ms "
            f"OA={row['pred_wall_ms']['overlap_aware']:7.2f} ({row['err_pct']['overlap_aware']:+6.1f}%) "
            f"best_rival={row['best_rival']}({row['err_pct'][row['best_rival']]:+6.1f}%)"
        )
    return "\n".join(lines) + "\n"


def main() -> None:
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("--frozen", type=Path, default=FROZEN_PATH)
    ap.add_argument("--prefix", type=str, default="")
    args = ap.parse_args()
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    frozen = json.loads(args.frozen.read_text())
    holdouts = dl.load_holdouts_i9()
    res, ce = evaluate(frozen, holdouts)
    res["frozen_file"] = args.frozen.name
    res["frozen_sha256"] = dl.sha256_file(args.frozen)
    (OUT_DIR / f"{args.prefix}evaluation.json").write_text(json.dumps(res, indent=2) + "\n")
    (OUT_DIR / f"{args.prefix}counterexamples.json").write_text(json.dumps(ce, indent=2) + "\n")
    report = format_report(res, ce)
    (OUT_DIR / f"{args.prefix}report.txt").write_text(report)
    if args.prefix:
        (OUT_DIR / "evaluation.json").write_text(json.dumps(res, indent=2) + "\n")
        (OUT_DIR / "counterexamples.json").write_text(json.dumps(ce, indent=2) + "\n")
        (OUT_DIR / "report.txt").write_text(report)
    print(report)


if __name__ == "__main__":
    main()
