#!/usr/bin/env python3
"""Scorer for `bench-atlas-stack-i9` (`report.md`, `summary.json`, `outcome.txt`)."""

from __future__ import annotations

import argparse
import csv
import json
import math
import statistics
from pathlib import Path

T95 = {
    1: 12.706,
    2: 4.303,
    3: 3.182,
    4: 2.776,
    5: 2.571,
    6: 2.447,
    7: 2.365,
    8: 2.306,
    9: 2.262,
    10: 2.228,
    11: 2.201,
    12: 2.179,
    15: 2.131,
    19: 2.093,
    23: 2.069,
}


def t_crit(df: int) -> float:
    if df in T95:
        return T95[df]
    return 1.96 if df >= 30 else 2.045


def load_jsonl(path: Path) -> list[dict]:
    if not path.is_file():
        return []
    return [json.loads(line) for line in path.read_text().splitlines() if line.strip()]


def paired_ratio(rows: list[dict], build: str, cell: str, ref: str, arm: str, field: str) -> dict | None:
    by_r: dict[int, dict[str, float]] = {}
    for r in rows:
        if r.get("build") == build and r.get("cell") == cell and r.get("arm") in (ref, arm):
            by_r.setdefault(int(r["round"]), {})[r["arm"]] = float(r[field])
    lrs = [math.log(d[arm] / d[ref]) for d in by_r.values() if ref in d and arm in d and d[ref] > 0 and d[arm] > 0]
    n = len(lrs)
    if n == 0:
        return None
    mu = sum(lrs) / n
    sd = statistics.stdev(lrs) if n > 1 else 0.0
    hw = t_crit(n - 1) * sd / math.sqrt(n) if n > 1 else 0.0
    arm_vals = [d[arm] for d in by_r.values() if arm in d]
    ref_vals = [d[ref] for d in by_r.values() if ref in d]
    return {
        "n": n,
        "ref_med": statistics.median(ref_vals),
        "arm_med": statistics.median(arm_vals),
        "ratio": math.exp(mu),
        "ci_lo": math.exp(mu - hw),
        "ci_hi": math.exp(mu + hw),
    }


def load_perf_medians(perf_dir: Path, build: str, arm: str) -> dict[str, float]:
    path = perf_dir / f"{build}__10t_par_fused__{arm}.csv"
    if not path.is_file():
        return {}
    buckets: dict[str, list[float]] = {}
    for line in path.read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        parts = next(csv.reader([line]))
        if len(parts) < 3:
            continue
        val_s, _unit, event = parts[0].strip(), parts[1].strip(), parts[2].strip()
        if val_s in ("", "<not counted>", "<not supported>"):
            continue
        try:
            buckets.setdefault(event, []).append(float(val_s))
        except ValueError:
            continue
    return {ev: statistics.median(vs) for ev, vs in buckets.items() if vs}


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("run_dir", type=Path)
    ap.add_argument("--prediction", type=Path, required=True)
    args = ap.parse_args()

    out_dir: Path = args.run_dir
    pred = json.loads(args.prediction.read_text())
    pf_rows = load_jsonl(out_dir / "ab_par_fused.jsonl")
    br_rows = load_jsonl(out_dir / "ab_breadth.jsonl")
    t1_rows = load_jsonl(out_dir / "ab_1t.jsonl")
    builds = ["default", "jcc32"]

    summary: dict = {"recipe": pred["recipe"], "builds": {}, "breadth": {}, "counters": {}}
    lines: list[str] = [f"# {pred['recipe']} report", ""]

    # Primary & ablation comparisons
    primary_ok: dict[str, bool] = {}
    primary_dir: dict[str, bool] = {}
    lines.append("## 1. Wikidata x4 `10t_par_fused` & `10t_par_fused_inmem`")
    lines.append("")
    lines.append("| Build | Cell | Comparison | n | Ref med (ms) | Arm med (ms) | Wall ratio [95% CI] | CPU ratio [95% CI] |")
    lines.append("|---|---|---|--:|--:|--:|--:|--:|")
    pairs = [
        ("10t_par_fused", "pf_wk", "pf_wk_atlas"),
        ("10t_par_fused", "pf_wk", "pf_wk_i1b"),
        ("10t_par_fused", "pf_wk", "pf_wk_d1d9"),
        ("10t_par_fused", "pf_wk", "pf_wk_d5"),
        ("10t_par_fused", "pf_wk", "pf_wk_h2"),
        ("10t_par_fused", "pf_base", "pf_base_atlas"),
        ("10t_par_fused_inmem", "pf_wk", "pf_wk_atlas"),
        ("10t_par_fused_inmem", "pf_base", "pf_base_atlas"),
    ]
    for b in builds:
        summary["builds"][b] = {}
        for cell, ref, arm in pairs:
            wr = paired_ratio(pf_rows, b, cell, ref, arm, "wall_s")
            cr = paired_ratio(pf_rows, b, cell, ref, arm, "cpu_s")
            if wr is None or cr is None:
                continue
            key = f"{cell}:{arm}_vs_{ref}"
            summary["builds"][b][key] = {"wall": wr, "cpu": cr}
            lines.append(
                f"| `{b}` | `{cell}` | `{arm}` / `{ref}` | {wr['n']} | "
                f"{wr['ref_med']*1e3:.2f} | {wr['arm_med']*1e3:.2f} | "
                f"{wr['ratio']:.4f} [{wr['ci_lo']:.4f}, {wr['ci_hi']:.4f}] | "
                f"{cr['ratio']:.4f} [{cr['ci_lo']:.4f}, {cr['ci_hi']:.4f}] |"
            )
            if cell == "10t_par_fused" and ref == "pf_wk" and arm == "pf_wk_atlas":
                primary_ok[b] = wr["ci_hi"] < 0.990
                primary_dir[b] = wr["ratio"] < 1.000

    # Breadth guardrails
    breadth_reg: list[str] = []
    lines += ["", "## 2. Breadth & 1T Guardrails (`pf_wk_atlas` / `pf_wk`)", ""]
    lines.append("| Build | Cell | n | Wall ratio [95% CI] | CPU ratio [95% CI] | Guard |")
    lines.append("|---|---|--:|--:|--:|---|")
    breadth_cells = [f"breadth_{c}" for c in ("text", "runs", "pattern", "records", "random")]
    for b in builds:
        summary["breadth"][b] = {}
        for src, cells in ((br_rows, breadth_cells), (t1_rows, ["1t_oneshot", "text_1t"])):
            for cell in cells:
                wr = paired_ratio(src, b, cell, "pf_wk", "pf_wk_atlas", "wall_s")
                cr = paired_ratio(src, b, cell, "pf_wk", "pf_wk_atlas", "cpu_s")
                if wr is None or cr is None:
                    continue
                is_guard = cell in breadth_cells or cell == "text_1t"
                reg = is_guard and wr["ci_lo"] > 1.015
                if reg:
                    breadth_reg.append(f"{b}:{cell}({wr['ci_lo']:.4f})")
                summary["breadth"][b][cell] = {"wall": wr, "cpu": cr, "regressed": reg}
                lines.append(
                    f"| `{b}` | `{cell}` | {wr['n']} | "
                    f"{wr['ratio']:.4f} [{wr['ci_lo']:.4f}, {wr['ci_hi']:.4f}] | "
                    f"{cr['ratio']:.4f} [{cr['ci_lo']:.4f}, {cr['ci_hi']:.4f}] | "
                    f"{'REGRESS' if reg else 'ok'} |"
                )

    # Hardware counters
    perf_dir = out_dir / "perf_stat"
    if perf_dir.is_dir():
        lines += ["", "## 3. Hardware Counters (`10t_par_fused`, median ratio vs `pf_wk`)", ""]
        lines.append("| Build | Arm | cycles | instructions | branches | branch-misses | LLC-load-misses |")
        lines.append("|---|---|--:|--:|--:|--:|--:|")
        evs = ["cycles", "instructions", "branches", "branch-misses", "LLC-load-misses"]
        for b in builds:
            ref_c = load_perf_medians(perf_dir, b, "pf_wk")
            if not ref_c:
                continue
            summary["counters"][b] = {}
            for arm in ("pf_wk_i1b", "pf_wk_d1d9", "pf_wk_d5", "pf_wk_h2", "pf_wk_atlas"):
                arm_c = load_perf_medians(perf_dir, b, arm)
                if not arm_c:
                    continue
                ratios = {
                    ev: (arm_c[ev] / ref_c[ev] if ev in arm_c and ev in ref_c and ref_c[ev] > 0 else None)
                    for ev in evs
                }
                summary["counters"][b][arm] = ratios
                fmt = [f"{ratios[ev]:.4f}" if ratios[ev] is not None else "n/a" for ev in evs]
                lines.append(f"| `{b}` | `{arm}` | " + " | ".join(fmt) + " |")

    # Verdict
    if breadth_reg:
        verdict = f"STOP (breadth regression: {', '.join(breadth_reg)})"
    elif all(primary_ok.get(b, False) for b in builds) and len(primary_ok) == 2:
        verdict = "KEEP (both default and jcc32 beat pf_wk with ci_hi < 0.990, zero breadth regression)"
    elif any(primary_ok.get(b, False) for b in builds) or (
        len(primary_dir) == 2 and all(primary_dir.values())
    ):
        verdict = "HOLD (directional or single-build win; review CIs and counters)"
    else:
        verdict = "STOP (no win on primary 10t_par_fused comparison)"

    summary["verdict"] = verdict
    lines += ["", f"## Verdict: **{verdict}**", ""]
    (out_dir / "report.md").write_text("\n".join(lines))
    (out_dir / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    (out_dir / "outcome.txt").write_text(f"pf_wk_atlas: {verdict}\n")


if __name__ == "__main__":
    main()
