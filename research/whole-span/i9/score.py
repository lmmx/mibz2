#!/usr/bin/env python3
"""Score a bench-split-flatq-i9 run directory under the frozen prediction.json decision rule."""
from __future__ import annotations

import csv
import json
import math
import statistics
import sys
from collections import defaultdict
from pathlib import Path

T_CRIT_95 = {5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179}


def paired_stats(rows: list[dict[str, str]]) -> dict:
    by_r: dict[int, dict[str, dict[str, str]]] = defaultdict(dict)
    for row in rows:
        by_r[int(row["round"])][row["arm"]] = row
    ratios, rss_ratios, b_wall, c_wall, b_rss, c_rss = [], [], [], [], [], []
    for r in sorted(by_r):
        if "base" not in by_r[r] or "cand" not in by_r[r]:
            continue
        bw = float(by_r[r]["base"]["wall_ms"])
        cw = float(by_r[r]["cand"]["wall_ms"])
        br = float(by_r[r]["base"]["rss_kb"])
        cr = float(by_r[r]["cand"]["rss_kb"])
        b_wall.append(bw)
        c_wall.append(cw)
        ratios.append(cw / bw)
        if br > 0 and cr > 0:
            b_rss.append(br)
            c_rss.append(cr)
            rss_ratios.append(cr / br)
    n = len(ratios)
    logs = [math.log(x) for x in ratios]
    mu = sum(logs) / n
    sd = statistics.stdev(logs) if n > 1 else 0.0
    tcrit = T_CRIT_95.get(n - 1, 2.201)
    half = tcrit * sd / math.sqrt(n) if n > 1 else 0.0
    gmean = math.exp(mu)
    return {
        "n": n,
        "base_med_ms": statistics.median(b_wall),
        "cand_med_ms": statistics.median(c_wall),
        "gmean": gmean,
        "ci95": [math.exp(mu - half), math.exp(mu + half)],
        "wins": sum(1 for x in ratios if x < 1.0),
        "rss_ratio": statistics.median(rss_ratios) if rss_ratios else 1.0,
        "base_rss_mib": statistics.median(b_rss) / 1024.0 if b_rss else 0.0,
        "cand_rss_mib": statistics.median(c_rss) / 1024.0 if c_rss else 0.0,
    }


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit("Usage: score.py <run_dir>")
    out_dir = Path(sys.argv[1])
    pred = json.loads((out_dir / "prediction.json").read_text())
    rule = pred["frozen_decision_rule"]

    grouped: dict[tuple[str, str], list[dict[str, str]]] = defaultdict(list)
    with (out_dir / "timings.tsv").open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            grouped[(row["build"], row["cell"])].append(row)

    summary: dict[str, dict] = {}
    lines = ["# `bench-split-flatq-i9` Readback Report", "", "| Build | Cell | Base med (ms) | Cand med (ms) | Gmean ratio [95% CI] | Wins | RSS ratio |", "|---|---|---:|---:|---|---:|---:|"]
    for (build, cell), rows in sorted(grouped.items()):
        st = paired_stats(rows)
        summary[f"{build}:{cell}"] = st
        lines.append(
            f"| `{build}` | `{cell}` | {st['base_med_ms']:.2f} | {st['cand_med_ms']:.2f} | "
            f"**{st['gmean']:.4f}×** [{st['ci95'][0]:.4f}, {st['ci95'][1]:.4f}] | {st['wins']}/{st['n']} | {st['rss_ratio']:.3f}× |"
        )

    # Evaluate frozen decision rule on wikidata_x4_10t (or highest thread cell)
    prim_cells = [k for k in summary if "wikidata_x4_" in k]
    guard_cells = [k for k in summary if any(g in k for g in ("text_", "runs_", "pattern_"))]
    confirm = len(prim_cells) >= 2
    stop = False
    for k in prim_cells:
        st = summary[k]
        if not (st["gmean"] <= rule["confirm_max_gmean_ratio_10t_both_builds"] and st["ci95"][1] <= rule["confirm_max_ci95_hi_10t_both_builds"]):
            confirm = False
        if st["gmean"] >= rule["stop_min_gmean_ratio_either_build"]:
            stop = True
        if st["rss_ratio"] > rule["rss_max_ratio"]:
            confirm = False
    for k in guard_cells:
        st = summary[k]
        if st["gmean"] > rule["guard_max_regression_ratio"]:
            confirm = False
        if st["gmean"] > 1.05:
            stop = True

    verdict = "CONFIRM" if confirm else ("STOP" if stop else "MARGINAL")
    (out_dir / "summary.json").write_text(json.dumps({"verdict": verdict, "cells": summary}, indent=2) + "\n")
    (out_dir / "outcome.txt").write_text(f"{verdict}\n")
    lines += ["", f"## Frozen Verdict: **{verdict}**", ""]
    print("\n".join(lines))


if __name__ == "__main__":
    main()
