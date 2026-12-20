#!/usr/bin/env python3
"""Score a retained-rank-stack i9 bundle under PERFORMANCE-POLICY §§1-2c
AND the standing owner direction requiring counter-backed mechanism verification.

Verdicts:
  - STOP:        hard gate failure (byte/SHA-256 mismatch, fallback, malformed mismatch, non-positive cpu/rss)
  - HOLD:        policy failure in default or jcc32 (Wikidata gain not beyond noise, guardrail breach, RSS breach)
  - UNEXPLAINED: timing passes policy in both builds, BUT required mechanism counters do NOT confirm
                 (instructions and L1-dcache-load-misses/l2_rqsts.miss did not drop as predicted)
  - PROMOTE:     policy passes in both builds AND required mechanism counters confirm in both builds
"""
from __future__ import annotations

import json
import math
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent.parent
sys.path.insert(0, str(ROOT / "bench"))
from primary_tradeoff import assess as assess_primary_tradeoff  # noqa: E402

# Student t 97.5% two-sided critical values for df = 1..30 (normal approx 1.96 beyond).
T_975 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306,
    9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145, 15: 2.131,
    16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086, 25: 2.060, 30: 2.042,
}


def t_crit(df: int) -> float:
    if df <= 0:
        return 12.706
    if df in T_975:
        return T_975[df]
    return 2.042 if df < 60 else 1.96


def log_gmean_ci(ratios: list[float]) -> tuple[float, float, float]:
    n = len(ratios)
    logs = [math.log(r) for r in ratios]
    mean = sum(logs) / n
    if n < 2:
        g = math.exp(mean)
        return g, g, g
    var = sum((x - mean) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    tc = t_crit(n - 1)
    return math.exp(mean), math.exp(mean - tc * se), math.exp(mean + tc * se)


def load_paired_jsonl(path: Path) -> list[dict[str, Any]]:
    rows = []
    for ln in path.read_text().splitlines():
        ln = ln.strip()
        if ln:
            rows.append(json.loads(ln))
    return rows


def check_mechanism_counters(
    perf: dict[str, dict[str, float]],
    pred_counters: dict[str, Any],
) -> tuple[bool, list[str], dict[str, Any]]:
    """Verify counter predictions for one build's 10t_x4 perf_stat entry."""
    details: dict[str, Any] = {}
    notes: list[str] = []
    if not perf:
        return False, ["missing perf_stat counters"], details

    for name, spec in pred_counters.items():
        if name not in perf:
            details[name] = {"present": False}
            if spec.get("required_for_mechanism"):
                notes.append(f"missing required counter {name}")
            continue
        base_v = float(perf[name]["base"])
        cand_v = float(perf[name]["cand"])
        base_pct = perf[name].get("base_pct_enabled")
        cand_pct = perf[name].get("cand_pct_enabled")
        if base_pct is not None:
            base_pct = float(base_pct)
        if cand_pct is not None:
            cand_pct = float(cand_pct)
        ratio = cand_v / base_v if base_v > 0 else float("nan")
        lo, hi = spec["ratio_range"]
        in_range = lo <= ratio <= hi
        if base_pct is not None and (not math.isfinite(base_pct) or base_pct < 95.0):
            notes.append(f"multiplexed or invalid base counter {name} ({base_pct}% enabled < 95%)")
            multiplexed = True
        elif cand_pct is not None and (not math.isfinite(cand_pct) or cand_pct < 95.0):
            notes.append(f"multiplexed or invalid cand counter {name} ({cand_pct}% enabled < 95%)")
            multiplexed = True
        else:
            multiplexed = False
        details[name] = {
            "base": base_v,
            "cand": cand_v,
            "ratio": round(ratio, 5),
            "pred_range": [lo, hi],
            "in_range": in_range,
            "base_pct_enabled": base_pct,
            "cand_pct_enabled": cand_pct,
            "multiplexed": multiplexed,
        }

    def _ok(ev: str) -> bool:
        d = details.get(ev)
        if not d or not d.get("present", True) or d.get("multiplexed"):
            return False
        return d["ratio"] <= float(pred_counters[ev]["max_ratio_to_confirm"])

    inst_ok = _ok("instructions")
    l1_ok = _ok("L1-dcache-load-misses")
    l2_ok = _ok("l2_rqsts.miss")
    if not inst_ok:
        notes.append("instructions did not confirm (missing, multiplexed, or > max_ratio_to_confirm)")
    if not (l1_ok or l2_ok):
        notes.append("neither L1-dcache-load-misses nor l2_rqsts.miss confirmed (missing, multiplexed, or > max_ratio_to_confirm)")
    return (inst_ok and (l1_ok or l2_ok)), notes, details


def score_run(run_dir: Path, prediction_path: Path | None = None, *, min_rounds: int = 6) -> dict[str, Any]:
    pred = json.loads((prediction_path or (HERE / "prediction.json")).read_text())
    hard_failures: list[str] = []

    exactness_file = run_dir / "exactness.txt"
    if not exactness_file.exists() or not exactness_file.read_text().strip():
        hard_failures.append("missing or empty exactness.txt")
    else:
        for ln in exactness_file.read_text().splitlines():
            s = ln.strip()
            if not s:
                continue
            if not s.startswith("OK ") or s.startswith(("FAIL", "MISMATCH", "ERR")):
                hard_failures.append(f"exactness: {s}")

    timings_path = run_dir / "timings.jsonl"
    if not timings_path.exists():
        return {"verdict": "STOP", "hard_failures": hard_failures + ["missing timings.jsonl"]}
    rows = load_paired_jsonl(timings_path)

    perf_path = run_dir / "perf_stat.json"
    perf_all: dict[str, Any] = json.loads(perf_path.read_text()) if perf_path.exists() else {}

    # Group by (build, cell)
    grouped: dict[tuple[str, str], list[dict[str, Any]]] = {}
    for r in rows:
        for arm in ("base", "cand"):
            a = r[arm]
            if a.get("fallback"):
                hard_failures.append(f"{r['build']}:{r['cell']} round {r['round']} {arm} fallback=true")
            if float(a.get("cpu_s", 0)) <= 0 or int(a.get("rss_kb", 0)) <= 0:
                hard_failures.append(f"{r['build']}:{r['cell']} round {r['round']} {arm} invalid cpu/rss")
        if r["base"]["sha256"] != r["cand"]["sha256"]:
            hard_failures.append(f"{r['build']}:{r['cell']} round {r['round']} sha256 mismatch")
        if r["base"]["bytes"] != r["cand"]["bytes"] or r["base"]["blocks"] != r["cand"]["blocks"]:
            hard_failures.append(f"{r['build']}:{r['cell']} round {r['round']} size/blocks mismatch")
        grouped.setdefault((r["build"], r["cell"]), []).append(r)

    # Completeness gate: all expected builds and cells with >= min_rounds paired rounds each
    for build in ("default", "jcc32"):
        expected_cells = sorted(pred["timing_predictions"][build].keys())
        for cell in expected_cells:
            rs = grouped.get((build, cell), [])
            if not rs:
                hard_failures.append(f"missing cell {build}:{cell}")
            elif len(rs) < min_rounds:
                hard_failures.append(f"incomplete cell {build}:{cell}: {len(rs)} rounds < {min_rounds}")

    if hard_failures:
        return {"verdict": "STOP", "hard_failures": hard_failures}

    build_reports: dict[str, Any] = {}
    all_policy_pass = True
    all_mech_pass = True

    for build in ("default", "jcc32"):
        cells_summary: dict[str, Any] = {}
        primary_wall_cells: list[dict[str, Any]] = []
        primary_gain_beyond_noise = False
        policy_failures: list[str] = []

        for (b, cell), rs in sorted(grouped.items()):
            if b != build:
                continue
            wall_ratios = [float(x["cand"]["wall_ms"]) / float(x["base"]["wall_ms"]) for x in rs]
            rss_ratios = [float(x["cand"]["rss_kb"]) / float(x["base"]["rss_kb"]) for x in rs]
            base_med = sorted(float(x["base"]["wall_ms"]) for x in rs)[len(rs) // 2]
            cand_med = sorted(float(x["cand"]["wall_ms"]) for x in rs)[len(rs) // 2]
            gmean, lo, hi = log_gmean_ci(wall_ratios)
            rss_med = sorted(rss_ratios)[len(rss_ratios) // 2]
            rss_delta_mib = sorted((float(x["cand"]["rss_kb"]) - float(x["base"]["rss_kb"])) / 1024.0 for x in rs)[len(rs) // 2]

            cells_summary[cell] = {
                "rounds": len(rs),
                "base_med_ms": round(base_med, 4),
                "cand_med_ms": round(cand_med, 4),
                "gmean": round(gmean, 5),
                "ci95": [round(lo, 5), round(hi, 5)],
                "rss_ratio": round(rss_med, 5),
                "rss_delta_mib": round(rss_delta_mib, 3),
            }

            if cell.startswith("wikidata_"):
                threads = 10 if "10t" in cell else 1
                primary_wall_cells.append({"corpus": "wikidata", "threads": threads, "point": gmean, "lo": lo, "hi": hi})
                if hi < 1.0:
                    primary_gain_beyond_noise = True
            elif cell.startswith("text_"):
                threads = 10 if "10t" in cell else 1
                primary_wall_cells.append({"corpus": "text", "threads": threads, "point": gmean, "lo": lo, "hi": hi})

        if not primary_gain_beyond_noise:
            policy_failures.append(f"{build}: no Wikidata cell improved beyond 95% CI noise")

        status, lines = assess_primary_tradeoff(primary_wall_cells)
        if status != "none":
            policy_failures.append(f"{build}: primary_tradeoff={status}: {'; '.join(lines)}")

        # Secondary guardrails (§2 rule 3) and peak RSS (§2 rule 4)
        for cell, info in cells_summary.items():
            if any(cell.startswith(p) for p in ("runs_", "pattern_", "records_", "random_")):
                threads_sfx = "10t" if "10t" in cell else "1t"
                wd_key = f"wikidata_x4_10t" if threads_sfx == "10t" else "wikidata_x1_1t"
                wd_gain = 1.0 - cells_summary[wd_key]["gmean"] if wd_key in cells_summary else 0.0
                if info["gmean"] > 1.10:
                    policy_failures.append(f"{build}:{cell} secondary wall {info['gmean']:.4f} > 1.10")
                elif info["gmean"] > 1.05 and wd_gain < 2.0 * (info["gmean"] - 1.0):
                    policy_failures.append(
                        f"{build}:{cell} secondary wall {info['gmean']:.4f} > 1.05 without 2x primary gain ({wd_gain:.4f})"
                    )
            if info["rss_ratio"] > 1.10:
                wd_10t = cells_summary.get("wikidata_x4_10t", {"gmean": 1.0, "ci95": [1.0, 1.0]})
                if not (wd_10t["gmean"] <= 0.95 and wd_10t["ci95"][1] < 1.0 and info["rss_delta_mib"] <= 64.0):
                    policy_failures.append(
                        f"{build}:{cell} rss_ratio {info['rss_ratio']:.4f} > 1.10 (+{info['rss_delta_mib']:.1f} MiB)"
                    )

        perf_key = f"{build}:wikidata_x4_10t"
        mech_ok, mech_notes, mech_details = check_mechanism_counters(
            perf_all.get(perf_key, {}), pred["counter_predictions_10t_x4"]
        )
        if policy_failures:
            all_policy_pass = False
        if not mech_ok:
            all_mech_pass = False

        build_reports[build] = {
            "cells": cells_summary,
            "policy_pass": not policy_failures,
            "policy_failures": policy_failures,
            "mechanism_confirmed": mech_ok,
            "mechanism_notes": mech_notes,
            "counters_10t_x4": mech_details,
        }

    if not all_policy_pass:
        verdict = "HOLD"
    elif not all_mech_pass:
        verdict = "UNEXPLAINED"
    else:
        verdict = "PROMOTE"

    return {
        "schema": 1,
        "verdict": verdict,
        "hard_failures": [],
        "builds": build_reports,
    }


def main() -> None:
    if len(sys.argv) < 2:
        print("usage: score.py <run_dir> [prediction.json]", file=sys.stderr)
        sys.exit(2)
    run_dir = Path(sys.argv[1])
    pred_path = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    report = score_run(run_dir, pred_path)
    out_path = run_dir / "score.json"
    out_path.write_text(json.dumps(report, indent=2) + "\n")
    print(f"VERDICT: {report['verdict']}")
    for hf in report.get("hard_failures", []):
        print(f"  HARD FAIL: {hf}")
    for b, br in report.get("builds", {}).items():
        wd = br["cells"].get("wikidata_x4_10t", {})
        print(
            f"  [{b}] policy_pass={br['policy_pass']} mechanism_confirmed={br['mechanism_confirmed']} "
            f"wd_x4_10t={wd.get('gmean', 'n/a')} ci={wd.get('ci95', 'n/a')}"
        )
        for pf in br["policy_failures"]:
            print(f"    POLICY FAIL: {pf}")
        for mn in br["mechanism_notes"]:
            print(f"    MECHANISM NOTE: {mn}")


if __name__ == "__main__":
    main()
