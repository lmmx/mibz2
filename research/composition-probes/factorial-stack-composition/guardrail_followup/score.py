#!/usr/bin/env python3
"""Score a bench-factorial-sstar-guardrail-followup-i9 bundle.

Verdicts:
  - STOP:               hard-gate failure (exactness, #3820 asm_check, SHA-256/bytes/blocks,
                        fallback, invalid cpu/rss, < min_rounds, or missing/multiplexed required
                        perf stat counters)
  - UNRESOLVED:         any cell straddles 1.015 (lo <= 1.015 < hi) with half_width > 0.010
  - RESOLVED_PASS:      all cells have gmean <= 1.015 in both builds and RSS <= 1.10x
  - ALIGNMENT_ARTIFACT: any gmean > 1.015 is default-only (jcc32 <= 1.015 on that cell) AND
                        default instructions <= 1.005 AND branch-misses <= 1.015 (RSS <= 1.10x)
  - REAL_REGRESSION:    any gmean > 1.015 persists in jcc32, OR default-only > 1.015 has
                        instructions > 1.005 or branch-misses > 1.015, OR RSS > 1.10x
"""
from __future__ import annotations

import json
import math
import sys
import tempfile
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent

T_975 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306,
    9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145, 15: 2.131,
    16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086, 25: 2.060, 29: 2.045, 30: 2.042,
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
    return [json.loads(ln) for ln in path.read_text().splitlines() if ln.strip()]


def score_run(run_dir: Path, prediction_path: Path | None = None, *, min_rounds: int = 15) -> dict[str, Any]:
    """Score a guardrail follow-up run directory against prediction.json."""
    pred = json.loads((prediction_path or (HERE / "prediction.json")).read_text())
    envelope = float(pred["secondary_loss_envelope"])
    rss_ceil = float(pred["rss_ceiling"])
    max_hw = float(pred["max_unresolved_half_width"])
    max_inst = float(pred["alignment_check_thresholds"]["max_instructions_ratio"])
    max_bm = float(pred["alignment_check_thresholds"]["max_branch_misses_ratio"])
    expected_cells = sorted(pred["cells"].keys())
    required_counters = list(pred["required_counters"])
    hard_failures: list[str] = []

    exactness_file = run_dir / "exactness.txt"
    if not exactness_file.exists() or not exactness_file.read_text().strip():
        hard_failures.append("missing or empty exactness.txt")
    else:
        for ln in exactness_file.read_text().splitlines():
            s = ln.strip()
            if s and (not s.startswith("OK ") or s.startswith(("FAIL", "MISMATCH", "ERR"))):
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
    if not perf_path.exists():
        return {"verdict": "STOP", "hard_failures": hard_failures + ["missing perf_stat.json"]}
    perf_all: dict[str, Any] = json.loads(perf_path.read_text())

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

    counters_out: dict[str, dict[str, Any]] = {}
    for build in ("default", "jcc32"):
        for cell in expected_cells:
            rs = grouped.get((build, cell), [])
            if not rs:
                hard_failures.append(f"missing cell {build}:{cell}")
            elif len(rs) < min_rounds:
                hard_failures.append(f"incomplete cell {build}:{cell}: {len(rs)} rounds < {min_rounds}")
            pkey = f"{build}:{cell}"
            pcell = perf_all.get(pkey, {})
            if not pcell:
                hard_failures.append(f"missing perf_stat entry {pkey}")
                continue
            parsed: dict[str, Any] = {}
            for ev, vals in pcell.items():
                bv = float(vals["base"])
                cv = float(vals["cand"])
                bp = vals.get("base_pct_enabled")
                cp = vals.get("cand_pct_enabled")
                bp_f = float(bp) if bp is not None else None
                cp_f = float(cp) if cp is not None else None
                mux = False
                if bp_f is not None and (not math.isfinite(bp_f) or bp_f < 95.0):
                    mux = True
                if cp_f is not None and (not math.isfinite(cp_f) or cp_f < 95.0):
                    mux = True
                ratio = cv / bv if bv > 0 else float("nan")
                parsed[ev] = {
                    "base": bv,
                    "cand": cv,
                    "ratio": round(ratio, 5) if math.isfinite(ratio) else None,
                    "base_pct_enabled": bp_f,
                    "cand_pct_enabled": cp_f,
                    "multiplexed": mux,
                }
            for req in required_counters:
                if req not in parsed:
                    hard_failures.append(f"missing required counter {pkey}:{req}")
                elif parsed[req]["multiplexed"]:
                    hard_failures.append(f"multiplexed required counter {pkey}:{req} (<95% enabled)")
                elif parsed[req]["ratio"] is None:
                    hard_failures.append(f"invalid ratio for required counter {pkey}:{req}")
            counters_out[pkey] = parsed

    if hard_failures:
        return {"verdict": "STOP", "hard_failures": hard_failures}

    cells_out: dict[str, dict[str, Any]] = {"default": {}, "jcc32": {}}
    unresolved: list[str] = []
    rss_breaches: list[str] = []
    jcc32_breaches: list[str] = []
    default_only_alignment: list[str] = []
    default_real_regressions: list[str] = []

    for build in ("default", "jcc32"):
        for cell in expected_cells:
            rs = grouped[(build, cell)]
            wall_ratios = [float(x["cand"]["wall_ms"]) / float(x["base"]["wall_ms"]) for x in rs]
            rss_ratios = [float(x["cand"]["rss_kb"]) / float(x["base"]["rss_kb"]) for x in rs]
            base_med = sorted(float(x["base"]["wall_ms"]) for x in rs)[len(rs) // 2]
            cand_med = sorted(float(x["cand"]["wall_ms"]) for x in rs)[len(rs) // 2]
            gmean, lo, hi = log_gmean_ci(wall_ratios)
            hw = (hi - lo) / 2.0
            rss_med = sorted(rss_ratios)[len(rss_ratios) // 2]
            cells_out[build][cell] = {
                "rounds": len(rs),
                "base_med_ms": round(base_med, 4),
                "cand_med_ms": round(cand_med, 4),
                "gmean": round(gmean, 5),
                "ci95": [round(lo, 5), round(hi, 5)],
                "half_width": round(hw, 5),
                "rss_ratio": round(rss_med, 5),
            }
            if rss_med > rss_ceil:
                rss_breaches.append(f"{build}:{cell} rss_ratio={rss_med:.4f} > {rss_ceil:.2f}")
            if lo <= envelope < hi and hw > max_hw:
                unresolved.append(f"{build}:{cell} gmean={gmean:.5f} ci=[{lo:.5f}, {hi:.5f}] hw={hw:.5f}")

    for cell in expected_cells:
        dg = cells_out["default"][cell]["gmean"]
        jg = cells_out["jcc32"][cell]["gmean"]
        if jg > envelope:
            jcc32_breaches.append(f"jcc32:{cell} gmean={jg:.5f} > {envelope:.3f}")
        elif dg > envelope:
            dc = counters_out[f"default:{cell}"]
            ir = dc["instructions"]["ratio"]
            br = dc["branch-misses"]["ratio"]
            if ir <= max_inst and br <= max_bm:
                default_only_alignment.append(
                    f"default:{cell} gmean={dg:.5f} (jcc32={jg:.5f}, instr={ir:.5f}, br_miss={br:.5f})"
                )
            else:
                default_real_regressions.append(
                    f"default:{cell} gmean={dg:.5f} (jcc32={jg:.5f}, instr={ir:.5f}, br_miss={br:.5f})"
                )

    if rss_breaches or jcc32_breaches or default_real_regressions:
        verdict = "REAL_REGRESSION"
    elif unresolved:
        verdict = "UNRESOLVED"
    elif default_only_alignment:
        verdict = "ALIGNMENT_ARTIFACT"
    else:
        verdict = "RESOLVED_PASS"

    return {
        "schema": 1,
        "verdict": verdict,
        "hard_failures": [],
        "unresolved": unresolved,
        "rss_breaches": rss_breaches,
        "jcc32_breaches": jcc32_breaches,
        "default_only_alignment": default_only_alignment,
        "default_real_regressions": default_real_regressions,
        "builds": cells_out,
        "counters": counters_out,
    }


def self_test() -> None:
    """Exercise all five verdicts of score_run with synthetic bundles."""
    def make_synth(
        tmp: Path,
        name: str,
        *,
        d_runs: float = 1.005,
        j_runs: float = 1.004,
        jitter: float = 0.0004,
        d_inst: float = 0.995,
        d_bm: float = 0.990,
        rss_ratio: float = 1.000,
        hash_mismatch: bool = False,
        bad_asm: bool = False,
        mux: bool = False,
    ) -> Path:
        d = tmp / name
        d.mkdir(parents=True, exist_ok=True)
        rows = []
        for build in ("default", "jcc32"):
            for cell, base_ms, ratio in (
                ("runs_10t", 2.0, d_runs if build == "default" else j_runs),
                ("pattern_10t", 26.0, 1.003),
            ):
                for r in range(1, 31):
                    j = 1.0 + (r - 15.5) * jitter
                    rows.append({
                        "build": build,
                        "cell": cell,
                        "round": r,
                        "base": {"wall_ms": base_ms, "cpu_s": 0.1, "rss_kb": 10000, "bytes": 100, "blocks": 1, "fallback": False, "sha256": "aaa"},
                        "cand": {"wall_ms": base_ms * ratio * j, "cpu_s": 0.1, "rss_kb": int(10000 * rss_ratio), "bytes": 100, "blocks": 1, "fallback": False, "sha256": "bbb" if hash_mismatch else "aaa"},
                    })
        (d / "timings.jsonl").write_text("\n".join(json.dumps(x) for x in rows) + "\n")
        perf = {}
        for build in ("default", "jcc32"):
            for cell in ("runs_10t", "pattern_10t"):
                perf[f"{build}:{cell}"] = {
                    "instructions": {"base": 1e9, "cand": 1e9 * (d_inst if build == "default" and cell == "runs_10t" else 0.995), "base_pct_enabled": 80.0 if mux else 100.0, "cand_pct_enabled": 100.0},
                    "cycles": {"base": 5e8, "cand": 5e8 * 1.005, "base_pct_enabled": 100.0, "cand_pct_enabled": 100.0},
                    "branch-misses": {"base": 1e6, "cand": 1e6 * (d_bm if build == "default" and cell == "runs_10t" else 0.995), "base_pct_enabled": 100.0, "cand_pct_enabled": 100.0},
                }
        (d / "perf_stat.json").write_text(json.dumps(perf))
        (d / "exactness.txt").write_text("OK default:runs_x8_10t abc\n")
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
        assert score_run(make_synth(tmp, "pass"))["verdict"] == "RESOLVED_PASS"
        assert score_run(make_synth(tmp, "align", d_runs=1.022, j_runs=1.004, d_inst=0.998, d_bm=1.002))["verdict"] == "ALIGNMENT_ARTIFACT"
        assert score_run(make_synth(tmp, "real_j", d_runs=1.022, j_runs=1.020))["verdict"] == "REAL_REGRESSION"
        assert score_run(make_synth(tmp, "real_d_ctr", d_runs=1.022, j_runs=1.004, d_inst=1.015, d_bm=1.002))["verdict"] == "REAL_REGRESSION"
        assert score_run(make_synth(tmp, "real_rss", rss_ratio=1.15))["verdict"] == "REAL_REGRESSION"
        assert score_run(make_synth(tmp, "unres", d_runs=1.012, jitter=0.004))["verdict"] == "UNRESOLVED"
        assert score_run(make_synth(tmp, "stop_hash", hash_mismatch=True))["verdict"] == "STOP"
        assert score_run(make_synth(tmp, "stop_asm", bad_asm=True))["verdict"] == "STOP"
        assert score_run(make_synth(tmp, "stop_mux", mux=True))["verdict"] == "STOP"
    print("OK: guardrail_followup/score.py self-test passed (all 5 verdicts)")


def main() -> None:
    """Run --self-test or score a guardrail follow-up run directory."""
    if len(sys.argv) == 2 and sys.argv[1] == "--self-test":
        self_test()
        return
    if len(sys.argv) < 2:
        print("usage: score.py <run_dir> [prediction.json] | --self-test", file=sys.stderr)
        sys.exit(2)
    run_dir = Path(sys.argv[1])
    pred_path = Path(sys.argv[2]) if len(sys.argv) > 2 else None
    report = score_run(run_dir, pred_path)
    (run_dir / "score.json").write_text(json.dumps(report, indent=2) + "\n")
    print(f"VERDICT: {report['verdict']}")
    for k in ("hard_failures", "unresolved", "rss_breaches", "jcc32_breaches", "default_only_alignment", "default_real_regressions"):
        for item in report.get(k, []):
            print(f"  {k}: {item}")
    for b, cells in report.get("builds", {}).items():
        for c, info in cells.items():
            print(f"  [{b}:{c}] {info['base_med_ms']:.4f} -> {info['cand_med_ms']:.4f} ms gmean={info['gmean']:.5f} ci={info['ci95']} hw={info['half_width']:.5f} rss={info['rss_ratio']:.5f}")


if __name__ == "__main__":
    main()
