#!/usr/bin/env python3
"""Score a bench-worker-stack-split-flatq-i9 run directory under its frozen prediction.json rule."""
from __future__ import annotations

import csv
import json
import math
import statistics
import sys
from collections import defaultdict
from pathlib import Path

T_CRIT_95 = {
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
}


def paired_stats(rows: list[dict[str, str]]) -> dict:
    """Compute paired geometric mean wall/CPU/RSS ratios and 95% Student-t CI."""
    by_r: dict[int, dict[str, dict[str, str]]] = defaultdict(dict)
    for row in rows:
        by_r[int(row["round"])][row["arm"]] = row

    ratios: list[float] = []
    cpu_ratios: list[float] = []
    rss_ratios: list[float] = []
    b_wall: list[float] = []
    c_wall: list[float] = []
    b_rss: list[float] = []
    c_rss: list[float] = []

    for r in sorted(by_r):
        if "stack" not in by_r[r] or "stack_sf" not in by_r[r]:
            continue
        bw = float(by_r[r]["stack"]["wall_ms"])
        cw = float(by_r[r]["stack_sf"]["wall_ms"])
        br = float(by_r[r]["stack"]["rss_kb"])
        cr = float(by_r[r]["stack_sf"]["rss_kb"])
        bc = float(by_r[r]["stack"]["user_s"]) + float(by_r[r]["stack"]["sys_s"])
        cc = float(by_r[r]["stack_sf"]["user_s"]) + float(by_r[r]["stack_sf"]["sys_s"])
        b_wall.append(bw)
        c_wall.append(cw)
        ratios.append(cw / bw)
        if bc > 0 and cc > 0:
            cpu_ratios.append(cc / bc)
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
        "stack_med_ms": statistics.median(b_wall),
        "stack_sf_med_ms": statistics.median(c_wall),
        "gmean": gmean,
        "ci95": [math.exp(mu - half), math.exp(mu + half)],
        "wins": sum(1 for x in ratios if x < 1.0),
        "cpu_ratio": math.exp(sum(math.log(x) for x in cpu_ratios) / len(cpu_ratios))
        if cpu_ratios
        else 1.0,
        "rss_ratio": statistics.median(rss_ratios) if rss_ratios else 1.0,
        "stack_rss_mib": statistics.median(b_rss) / 1024.0 if b_rss else 0.0,
        "stack_sf_rss_mib": statistics.median(c_rss) / 1024.0 if c_rss else 0.0,
    }


def parse_perf_csv(path: Path) -> dict[str, float]:
    """Parse perf stat -x, CSV into event -> numeric count."""
    out: dict[str, float] = {}
    if not path.is_file():
        return out
    for line in path.read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        parts = line.split(",")
        if len(parts) < 3:
            continue
        val_s, ev = parts[0].strip(), parts[2].strip()
        try:
            out[ev] = float(val_s)
        except ValueError:
            continue
    return out


def main() -> None:
    """Parse timings, L2 residency, and perf counters, then emit verdict and report."""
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
    lines = [
        "# `bench-worker-stack-split-flatq-i9` Readback Report",
        "",
        "| Build | Cell | `stack` med (ms) | `stack_sf` med (ms) | Gmean ratio [95% CI] | Wins | CPU ratio | RSS ratio |",
        "|---|---|---:|---:|---|---:|---:|---:|",
    ]
    for (build, cell), rows in sorted(grouped.items()):
        st = paired_stats(rows)
        summary[f"{build}:{cell}"] = st
        lines.append(
            f"| `{build}` | `{cell}` | {st['stack_med_ms']:.2f} | {st['stack_sf_med_ms']:.2f} | "
            f"**{st['gmean']:.4f}x** [{st['ci95'][0]:.4f}, {st['ci95'][1]:.4f}] | "
            f"{st['wins']}/{st['n']} | {st['cpu_ratio']:.3f}x | {st['rss_ratio']:.3f}x |"
        )

    # Queue L2 residency summary
    l2_path = out_dir / "l2_residency_summary.json"
    l2_summary: dict = {}
    if l2_path.is_file():
        l2_summary = json.loads(l2_path.read_text())
        lines += [
            "",
            "## Queue L2 Residency Census (256 KiB L2 Limit)",
            "",
            "| Corpus | Admitted / Total | FlatQ16 fit <= 256 KiB | OutQ16 fit <= 256 KiB | FlatQ16 mean / p95 (KiB) | OutQ16 mean / p95 (KiB) |",
            "|---|---:|---:|---:|---:|---:|",
        ]
        for cname, info in l2_summary.items():
            lines.append(
                f"| `{cname}` | {info['admitted_blocks']}/{info['total_blocks']} | "
                f"{info['flatq_fits_256k']}/{info['admitted_blocks']} | "
                f"{info['outq_fits_256k']}/{info['admitted_blocks']} | "
                f"{info['flatq_mean_kib']:.1f} / {info['flatq_p95_kib']:.1f} | "
                f"{info['outq_mean_kib']:.1f} / {info['outq_p95_kib']:.1f} |"
            )

    # Hardware perf stat L2 & core counters
    perf_dir = out_dir / "perf_stat"
    perf_summary: dict[str, dict[str, float]] = {}
    if perf_dir.is_dir():
        perf_rows: list[str] = []
        for build in ("default", "jcc32"):
            for cell in ("10t_x4", "1t_x1"):
                s_core = parse_perf_csv(perf_dir / f"{build}__{cell}__stack__core.csv")
                c_core = parse_perf_csv(perf_dir / f"{build}__{cell}__stack_sf__core.csv")
                s_l2 = parse_perf_csv(perf_dir / f"{build}__{cell}__stack__l2.csv")
                c_l2 = parse_perf_csv(perf_dir / f"{build}__{cell}__stack_sf__l2.csv")
                if not s_core and not s_l2:
                    continue
                key = f"{build}:{cell}"
                entry: dict[str, float] = {}
                for metric, s_src, c_src in (
                    ("cycles", s_core, c_core),
                    ("instructions", s_core, c_core),
                    ("branch-misses", s_core, c_core),
                    ("l2_rqsts.references", s_l2, c_l2),
                    ("l2_rqsts.miss", s_l2, c_l2),
                    ("L1-dcache-load-misses", s_l2, c_l2),
                    ("LLC-load-misses", s_l2, c_l2),
                ):
                    sv, cv = s_src.get(metric, 0.0), c_src.get(metric, 0.0)
                    if sv > 0 and cv > 0:
                        entry[f"{metric}_ratio"] = cv / sv
                        entry[f"{metric}_stack"] = sv
                        entry[f"{metric}_stack_sf"] = cv
                perf_summary[key] = entry
                if entry:
                    cyc_r = entry.get("cycles_ratio", 0.0)
                    l2m_r = entry.get("l2_rqsts.miss_ratio", 0.0)
                    l2r_r = entry.get("l2_rqsts.references_ratio", 0.0)
                    l1m_r = entry.get("L1-dcache-load-misses_ratio", 0.0)
                    llcm_r = entry.get("LLC-load-misses_ratio", 0.0)
                    brm_r = entry.get("branch-misses_ratio", 0.0)
                    perf_rows.append(
                        f"| `{build}` | `{cell}` | {cyc_r:.4f}x | {brm_r:.4f}x | "
                        f"{l2r_r:.4f}x | {l2m_r:.4f}x | {l1m_r:.4f}x | {llcm_r:.4f}x |"
                    )
        if perf_rows:
            lines += [
                "",
                "## Hardware Counters (`stack_sf / stack`)",
                "",
                "| Build | Cell | Cycles | Br-misses | L2 refs | L2 misses | L1d misses | LLC misses |",
                "|---|---|---:|---:|---:|---:|---:|---:|",
                *perf_rows,
            ]

    # Frozen decision rule evaluation
    prim_keys = [k for k in summary if k.endswith(":wikidata_x4_10t_par_fused")]
    text_keys = [k for k in summary if ":text_" in k]
    sec_keys = [
        k
        for k in summary
        if any(f":{c}_" in k for c in ("runs", "pattern", "records", "random"))
    ]

    keep = len(prim_keys) >= 2
    stop = False
    for k in prim_keys:
        st = summary[k]
        if not (
            st["gmean"] <= rule["keep_max_gmean_wikidata_x4_10t_both_builds"]
            and st["ci95"][1] <= rule["keep_max_ci95_hi_wikidata_x4_10t_both_builds"]
        ):
            keep = False
        if st["gmean"] >= rule["stop_min_gmean_wikidata_x4_10t_either_build"]:
            stop = True
    for k in text_keys:
        st = summary[k]
        if st["gmean"] > rule["keep_max_primary_text_gmean"]:
            keep = False
        if st["gmean"] > rule["stop_max_primary_text_gmean"]:
            stop = True
    for k in sec_keys:
        st = summary[k]
        if st["gmean"] > rule["keep_max_secondary_gmean"]:
            keep = False
        if st["gmean"] > rule["stop_max_secondary_gmean"]:
            stop = True
    for st in summary.values():
        if st["rss_ratio"] > rule["keep_max_rss_ratio"]:
            keep = False

    verdict = "KEEP" if keep else ("STOP" if stop else "HOLD")
    (out_dir / "summary.json").write_text(
        json.dumps(
            {
                "verdict": verdict,
                "cells": summary,
                "l2_residency": l2_summary,
                "perf_stat": perf_summary,
            },
            indent=2,
        )
        + "\n"
    )
    (out_dir / "outcome.txt").write_text(f"{verdict}\n")
    lines += ["", f"## Frozen Verdict: **{verdict}**", ""]
    print("\n".join(lines))


if __name__ == "__main__":
    main()
