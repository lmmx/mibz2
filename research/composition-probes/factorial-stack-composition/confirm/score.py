#!/usr/bin/env python3
"""Score a frozen S* (arm15_RBSM vs arm00_BASE) paired i9 confirmation bundle.

Verdicts:
  - STOP:        hard gate failure (exactness/malformed mismatch, #3820 asm_check failure,
                 SHA-256/bytes/blocks mismatch, fallback, non-positive cpu/rss, incomplete cells)
  - HOLD:        policy failure in default or jcc32 (no Wikidata gain beyond noise, Wikidata loss
                 beyond noise, primary_tradeoff=owner outside #3822 1.5% envelope, secondary
                 guardrail gmean > 1.015, or RSS > 1.10x)
  - UNEXPLAINED: policy passes in both builds, BUT required unmultiplexed Comet Lake mechanism
                 counters do NOT confirm in both builds
  - PROMOTE:     policy passes in both builds AND mechanism counters confirm in both builds

Also records `unresolved_1p5_cells` (secondary cells where (hi - lo)/2 > 0.015 or
lo <= 1.0 < 1.015 < hi) purely as metadata for deciding whether to register a separate guardrail
follow-up after this frozen confirmation completes. It never alters the frozen verdict.
"""
from __future__ import annotations

import json
import math
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent.parent.parent
sys.path.insert(0, str(ROOT / "bench"))
from primary_tradeoff import assess as assess_primary_tradeoff  # noqa: E402

T_975 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306,
    9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145, 15: 2.131,
    16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086, 25: 2.060, 30: 2.042,
}


def t_crit(df: int) -> float:
    """Return two-sided 95% Student t critical value for df."""
    if df <= 0:
        return 12.706
    if df in T_975:
        return T_975[df]
    return 2.042 if df < 60 else 1.96


def log_gmean_ci(ratios: list[float]) -> tuple[float, float, float]:
    """Return geometric mean and 95% t-confidence interval for paired ratios."""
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
    """Load non-empty JSON lines from timings.jsonl."""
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
    """Verify counter predictions for one build's wikidata_x4_10t perf_stat entry."""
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
        if not math.isfinite(d["ratio"]):
            return False
        return d["ratio"] <= float(pred_counters[ev]["max_ratio_to_confirm"])

    inst_ok = _ok("instructions")
    cyc_ok = _ok("cycles")
    bm_ok = _ok("branch-misses")
    l1_ok = _ok("L1-dcache-load-misses")
    l2_ok = _ok("l2_rqsts.miss")
    if not inst_ok:
        notes.append("instructions did not confirm (missing, multiplexed, or > max_ratio_to_confirm)")
    if not cyc_ok:
        notes.append("cycles did not confirm (missing, multiplexed, or > max_ratio_to_confirm)")
    if not (bm_ok or l1_ok or l2_ok):
        notes.append("none of branch-misses, L1-dcache-load-misses, or l2_rqsts.miss confirmed")
    return (inst_ok and cyc_ok and (bm_ok or l1_ok or l2_ok)), notes, details


def score_run(run_dir: Path, prediction_path: Path | None = None, *, min_rounds: int = 6) -> dict[str, Any]:
    """Score a confirmation run directory against prediction.json and return the verdict report."""
    pred = json.loads((prediction_path or (HERE / "prediction.json")).read_text())
    envelope = float(pred.get("secondary_loss_envelope", 1.015))
    rss_ceil = float(pred.get("rss_ceiling", 1.10))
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

    asm_file = run_dir / "asm_check.txt"
    expected_asm = {"default:base", "default:cand", "jcc32:base", "jcc32:cand"}
    seen_asm: set[str] = set()
    if not asm_file.exists() or not asm_file.read_text().strip():
        hard_failures.append("missing or empty asm_check.txt")
    else:
        for ln in asm_file.read_text().splitlines():
            s = ln.strip()
            if not s:
                continue
            if not s.startswith("OK "):
                hard_failures.append(f"asm_check: {s}")
            else:
                parts = s.split()
                if len(parts) >= 2:
                    seen_asm.add(parts[1])
        missing_asm = sorted(expected_asm - seen_asm)
        if missing_asm:
            hard_failures.append(f"missing #3820 asm_check entries: {', '.join(missing_asm)}")

    timings_path = run_dir / "timings.jsonl"
    if not timings_path.exists():
        return {"verdict": "STOP", "hard_failures": hard_failures + ["missing timings.jsonl"]}
    rows = load_paired_jsonl(timings_path)

    perf_path = run_dir / "perf_stat.json"
    perf_all: dict[str, Any] = json.loads(perf_path.read_text()) if perf_path.exists() else {}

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
    unresolved_1p5_cells: list[str] = []

    for build in ("default", "jcc32"):
        cells_summary: dict[str, Any] = {}
        primary_wall_cells: list[dict[str, Any]] = []
        primary_gain_beyond_noise = False
        policy_failures: list[str] = []
        policy_notes: list[str] = []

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
                "half_width": round((hi - lo) / 2.0, 5),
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
        if status == "owner":
            policy_failures.append(f"{build}: primary_tradeoff={status}: {'; '.join(lines)}")
        elif status == "delegated":
            policy_notes.append(f"{build}: primary_tradeoff=delegated: {'; '.join(lines)}")

        # Secondary guardrails (#3822 1.5% envelope) and peak RSS
        for cell, info in cells_summary.items():
            if any(cell.startswith(p) for p in ("runs_", "pattern_", "records_", "random_")):
                lo, hi = info["ci95"]
                if info["gmean"] > envelope:
                    policy_failures.append(
                        f"{build}:{cell} secondary wall {info['gmean']:.4f} > {envelope:.3f} (#3822 1.5% envelope)"
                    )
                if info["half_width"] > (envelope - 1.0) or (lo <= 1.0 and hi > envelope):
                    unresolved_1p5_cells.append(
                        f"{build}:{cell} gmean={info['gmean']:.4f} ci=[{lo:.4f}, {hi:.4f}] hw={info['half_width']:.4f}"
                    )
            if info["rss_ratio"] > rss_ceil:
                policy_failures.append(
                    f"{build}:{cell} rss_ratio {info['rss_ratio']:.4f} > {rss_ceil:.2f} (+{info['rss_delta_mib']:.1f} MiB)"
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
            "policy_notes": policy_notes,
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
        "unresolved_1p5_cells": unresolved_1p5_cells,
        "builds": build_reports,
    }


def self_test() -> None:
    """Exercise all synthetic verdict branches of score_run."""
    import tempfile

    def make_synth(
        tmp: Path,
        name: str,
        *,
        wd_ratio: float = 0.959,
        text_ratio: float = 0.992,
        text_jitter: float = 0.0005,
        guard_ratio: float = 1.000,
        guard_jitter: float = 0.0005,
        rss_ratio: float = 1.000,
        inst_ratio: float = 0.920,
        cyc_ratio: float = 0.958,
        bm_ratio: float = 0.955,
        l1_ratio: float = 0.975,
        l2_ratio: float = 0.980,
        hash_mismatch: bool = False,
        fallback: bool = False,
        bad_asm: bool = False,
        mux: bool = False,
    ) -> Path:
        d = tmp / name
        d.mkdir(parents=True, exist_ok=True)
        rows = []
        cells = [
            ("wikidata_x4_10t", 102.97, wd_ratio, 0.0005),
            ("wikidata_x1_1t", 211.71, wd_ratio, 0.0005),
            ("text_10t", 80.0, text_ratio, text_jitter),
            ("text_1t", 181.0, 0.978, 0.0005),
            ("runs_10t", 2.0, guard_ratio, guard_jitter),
            ("runs_1t", 7.6, 1.0, 0.0005),
            ("pattern_10t", 25.5, 1.0, 0.0005),
            ("pattern_1t", 35.5, 1.0, 0.0005),
            ("records_10t", 20.2, 1.0, 0.0005),
            ("records_1t", 90.0, 0.975, 0.0005),
            ("random_10t", 18.7, 0.989, 0.0005),
            ("random_1t", 77.7, 0.984, 0.0005),
        ]
        for build in ("default", "jcc32"):
            for cell, base_ms, ratio, jit in cells:
                for r in range(1, 13):
                    j = 1.0 + (r - 6.5) * jit
                    rows.append({
                        "build": build,
                        "cell": cell,
                        "round": r,
                        "base": {"wall_ms": base_ms, "cpu_s": 0.1, "rss_kb": 10000, "bytes": 100, "blocks": 1, "fallback": False, "sha256": "aaa"},
                        "cand": {"wall_ms": base_ms * ratio * j, "cpu_s": 0.1, "rss_kb": int(10000 * rss_ratio), "bytes": 100, "blocks": 1, "fallback": fallback, "sha256": "bbb" if hash_mismatch else "aaa"},
                    })
        (d / "timings.jsonl").write_text("\n".join(json.dumps(x) for x in rows) + "\n")
        perf = {}
        for build in ("default", "jcc32"):
            perf[f"{build}:wikidata_x4_10t"] = {
                "instructions": {"base": 1e10, "cand": 1e10 * inst_ratio, "base_pct_enabled": 80.0 if mux else 100.0, "cand_pct_enabled": 100.0},
                "cycles": {"base": 5e9, "cand": 5e9 * cyc_ratio, "base_pct_enabled": 100.0, "cand_pct_enabled": 100.0},
                "branch-misses": {"base": 4.2e7, "cand": 4.2e7 * bm_ratio, "base_pct_enabled": 100.0, "cand_pct_enabled": 100.0},
                "L1-dcache-load-misses": {"base": 2e8, "cand": 2e8 * l1_ratio, "base_pct_enabled": 100.0, "cand_pct_enabled": 100.0},
                "l2_rqsts.miss": {"base": 1.7e8, "cand": 1.7e8 * l2_ratio, "base_pct_enabled": 100.0, "cand_pct_enabled": 100.0},
                "l2_rqsts.references": {"base": 3.8e8, "cand": 3.8e8 * 0.98, "base_pct_enabled": 100.0, "cand_pct_enabled": 100.0},
                "LLC-load-misses": {"base": 1e6, "cand": 1.05e6, "base_pct_enabled": 100.0, "cand_pct_enabled": 100.0},
            }
        (d / "perf_stat.json").write_text(json.dumps(perf))
        (d / "exactness.txt").write_text("OK default:wikidata_x4_10t abc\nOK malformed:default:foo.bz2_1t ERR RunTooLong\n")
        if bad_asm:
            (d / "asm_check.txt").write_text("OK default:base flags=[]\nFAIL default:cand flags=[R,B,S,M]\n")
        else:
            (d / "asm_check.txt").write_text(
                "OK default:base flags=[]\nOK default:cand flags=[R,B,S,M]\n"
                "OK jcc32:base flags=[]\nOK jcc32:cand flags=[R,B,S,M]\n"
            )
        return d

    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        assert score_run(make_synth(tmp, "promote"))["verdict"] == "PROMOTE"
        # Delegated text loss <= 1.5% with Wikidata gain -> PROMOTE
        r_del = score_run(make_synth(tmp, "promote_del", text_ratio=1.010, text_jitter=0.0002))
        assert r_del["verdict"] == "PROMOTE", r_del
        # Unresolved 1.5% metadata flagged when guard_jitter is wide (still PROMOTE if gmean <= 1.015)
        r_unres = score_run(make_synth(tmp, "promote_unres", guard_ratio=1.005, guard_jitter=0.012))
        assert r_unres["verdict"] == "PROMOTE" and any("runs_10t" in x for x in r_unres["unresolved_1p5_cells"]), r_unres
        # UNEXPLAINED on flat counters or multiplexed required counter
        assert score_run(make_synth(tmp, "unexp_flat", inst_ratio=0.99, cyc_ratio=0.995, bm_ratio=1.0, l1_ratio=1.0, l2_ratio=1.0))["verdict"] == "UNEXPLAINED"
        assert score_run(make_synth(tmp, "unexp_mux", mux=True))["verdict"] == "UNEXPLAINED"
        # HOLD on secondary guardrail > 1.015, Wikidata noise, or RSS > 1.10
        assert score_run(make_synth(tmp, "hold_guard", guard_ratio=1.020))["verdict"] == "HOLD"
        assert score_run(make_synth(tmp, "hold_wd", wd_ratio=1.005))["verdict"] == "HOLD"
        assert score_run(make_synth(tmp, "hold_rss", rss_ratio=1.12))["verdict"] == "HOLD"
        # STOP on hash mismatch, fallback, bad asm, missing exactness/asm, missing cell, incomplete rounds
        assert score_run(make_synth(tmp, "stop_hash", hash_mismatch=True))["verdict"] == "STOP"
        assert score_run(make_synth(tmp, "stop_fb", fallback=True))["verdict"] == "STOP"
        assert score_run(make_synth(tmp, "stop_asm", bad_asm=True))["verdict"] == "STOP"
        d_noex = make_synth(tmp, "stop_noex")
        (d_noex / "exactness.txt").unlink()
        assert score_run(d_noex)["verdict"] == "STOP"
        d_noasm = make_synth(tmp, "stop_noasm")
        (d_noasm / "asm_check.txt").unlink()
        assert score_run(d_noasm)["verdict"] == "STOP"
        d_inc = make_synth(tmp, "stop_inc")
        kept = [ln for ln in (d_inc / "timings.jsonl").read_text().splitlines() if not (json.loads(ln)["build"] == "jcc32" and json.loads(ln)["cell"] == "runs_1t" and json.loads(ln)["round"] > 1)]
        (d_inc / "timings.jsonl").write_text("\n".join(kept) + "\n")
        assert score_run(d_inc)["verdict"] == "STOP"
        d_miss = make_synth(tmp, "stop_miss")
        kept2 = [ln for ln in (d_miss / "timings.jsonl").read_text().splitlines() if '"random_1t"' not in ln]
        (d_miss / "timings.jsonl").write_text("\n".join(kept2) + "\n")
        assert score_run(d_miss)["verdict"] == "STOP"
    print("OK: confirm/score.py self-test passed (all verdict branches)")


def main() -> None:
    """Run --self-test or score a confirmation run directory from argv."""
    if len(sys.argv) == 2 and sys.argv[1] == "--self-test":
        self_test()
        return
    if len(sys.argv) < 2:
        print("usage: score.py <run_dir> [prediction.json] | --self-test", file=sys.stderr)
        sys.exit(2)
    run_dir = Path(sys.argv[1])
    pred_path = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    report = score_run(run_dir, pred_path)
    out_path = run_dir / "score.json"
    out_path.write_text(json.dumps(report, indent=2) + "\n")
    print(f"VERDICT: {report['verdict']}")
    for hf in report.get("hard_failures", []):
        print(f"  HARD FAIL: {hf}")
    for u in report.get("unresolved_1p5_cells", []):
        print(f"  UNRESOLVED_1P5: {u}")
    for b, br in report.get("builds", {}).items():
        wd = br["cells"].get("wikidata_x4_10t", {})
        print(
            f"  [{b}] policy_pass={br['policy_pass']} mechanism_confirmed={br['mechanism_confirmed']} "
            f"wd_x4_10t={wd.get('gmean', 'n/a')} ci={wd.get('ci95', 'n/a')}"
        )
        for pn in br.get("policy_notes", []):
            print(f"    POLICY NOTE: {pn}")
        for pf in br["policy_failures"]:
            print(f"    POLICY FAIL: {pf}")
        for mn in br["mechanism_notes"]:
            print(f"    MECHANISM NOTE: {mn}")


if __name__ == "__main__":
    main()
