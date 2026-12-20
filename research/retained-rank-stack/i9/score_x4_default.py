#!/usr/bin/env python3
"""Score a `bench-retained-rank-stack-x4-default-i9` run bundle (CI-tightening rerun).

Verdicts:
  - STOP:        hard/completeness gate failure (bad/missing exactness.txt, bad/missing asm_check.txt,
                 SHA/bytes/blocks mismatch, fallback, invalid cpu/rss, < min_rounds paired rounds)
  - NO_WIN:      default:wikidata_x4_10t 95% CI upper bound >= 1.0
  - UNEXPLAINED: timing beats base beyond noise (CI upper < 1.0), BUT required counters missing,
                 multiplexed (< 95% enabled / non-finite), or did not confirm
  - PASS:        timing beats base beyond noise (CI upper < 1.0) AND counters confirm
"""
from __future__ import annotations

import argparse
import json
import statistics
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from score import check_mechanism_counters, load_paired_jsonl, log_gmean_ci  # noqa: E402


def check_ok_file(path: Path, label: str) -> list[str]:
    if not path.is_file():
        return [f"missing {label}"]
    lines = [ln.strip() for ln in path.read_text().splitlines() if ln.strip()]
    if not lines:
        return [f"empty {label}"]
    return [f"{label}: {ln}" for ln in lines if not ln.startswith("OK ")]


def score_run(run_dir: Path, prediction_path: Path | None = None, *, min_rounds: int = 24) -> dict[str, Any]:
    pred = json.loads((prediction_path or (HERE / "prediction.json")).read_text())
    hard_failures: list[str] = []
    hard_failures.extend(check_ok_file(run_dir / "exactness.txt", "exactness.txt"))
    hard_failures.extend(check_ok_file(run_dir / "asm_check.txt", "asm_check.txt"))

    timings_path = run_dir / "timings.jsonl"
    if not timings_path.is_file():
        return {"verdict": "STOP", "hard_failures": hard_failures + ["missing timings.jsonl"]}
    rows = [
        r for r in load_paired_jsonl(timings_path)
        if r.get("build") == "default" and r.get("cell") == "wikidata_x4_10t"
    ]
    for r in rows:
        for arm in ("base", "cand"):
            a = r[arm]
            if a.get("fallback"):
                hard_failures.append(f"round {r['round']} {arm} fallback=true")
            if float(a.get("cpu_s", 0)) <= 0 or int(a.get("rss_kb", 0)) <= 0:
                hard_failures.append(f"round {r['round']} {arm} invalid cpu/rss")
        if r["base"]["sha256"] != r["cand"]["sha256"]:
            hard_failures.append(f"round {r['round']} sha256 mismatch")
        if r["base"]["bytes"] != r["cand"]["bytes"] or r["base"]["blocks"] != r["cand"]["blocks"]:
            hard_failures.append(f"round {r['round']} size/blocks mismatch")

    if len(rows) < min_rounds:
        hard_failures.append(f"incomplete default:wikidata_x4_10t: {len(rows)} rounds < {min_rounds}")

    if hard_failures:
        return {"verdict": "STOP", "hard_failures": hard_failures}

    ratios = [float(r["cand"]["wall_ms"]) / float(r["base"]["wall_ms"]) for r in rows]
    base_ms = [float(r["base"]["wall_ms"]) for r in rows]
    cand_ms = [float(r["cand"]["wall_ms"]) for r in rows]
    rss_ratios = [float(r["cand"]["rss_kb"]) / float(r["base"]["rss_kb"]) for r in rows]
    gmean, lo, hi = log_gmean_ci(ratios)

    perf_path = run_dir / "perf_stat.json"
    perf_all = json.loads(perf_path.read_text()) if perf_path.is_file() else {}
    mech_ok, mech_notes, mech_details = check_mechanism_counters(
        perf_all.get("default:wikidata_x4_10t", {}), pred["counter_predictions_10t_x4"]
    )

    if hi >= 1.0:
        verdict = "NO_WIN"
    elif not mech_ok:
        verdict = "UNEXPLAINED"
    else:
        verdict = "PASS"

    return {
        "schema": 1,
        "verdict": verdict,
        "hard_failures": [],
        "rounds": len(rows),
        "base_med_ms": round(statistics.median(base_ms), 4),
        "cand_med_ms": round(statistics.median(cand_ms), 4),
        "gmean": round(gmean, 5),
        "ci95": [round(lo, 5), round(hi, 5)],
        "ci_width": round(hi - lo, 5),
        "rss_ratio": round(statistics.median(rss_ratios), 5),
        "mechanism_confirmed": mech_ok,
        "mechanism_notes": mech_notes,
        "counters_10t_x4": mech_details,
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("run_dir", type=Path)
    ap.add_argument("prediction", type=Path)
    ap.add_argument("--min-rounds", type=int, default=24)
    args = ap.parse_args()
    res = score_run(args.run_dir, args.prediction, min_rounds=args.min_rounds)
    (args.run_dir / "score.json").write_text(json.dumps(res, indent=2) + "\n")
    print(f"VERDICT: {res['verdict']}")
    if res["hard_failures"]:
        for hf in res["hard_failures"][:5]:
            print(f"  HARD FAIL: {hf}")
    else:
        print(
            f"  [default] wd_x4_10t rounds={res['rounds']} med={res['base_med_ms']:.2f}->{res['cand_med_ms']:.2f} ms "
            f"gmean={res['gmean']:.5f} ci=[{res['ci95'][0]:.5f}, {res['ci95'][1]:.5f}] "
            f"width={res['ci_width']:.5f} mechanism_confirmed={res['mechanism_confirmed']}"
        )
        for n in res["mechanism_notes"]:
            print(f"    MECH NOTE: {n}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
