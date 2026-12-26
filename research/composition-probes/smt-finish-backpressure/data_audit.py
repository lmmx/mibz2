#!/usr/bin/env python3
"""Audit real 29ce1ebc Wikidata block telemetry from 0d055ac5 for VM CFS quantum artifacts.

Reads wd-x1-blocks.csv (431 blocks) and wd-x4-blocks.csv (1,724 blocks = 4 copies of x1)
directly from git object 0d055ac5798d815749a3bc34a2e9dde37f2a84e8, computes min-of-4,
min-of-5, and de-quantized (removing residual +4,000 us VM CFS quantum) distributions,
and writes results/block-audit.json.
"""
from __future__ import annotations

import csv
import io
import json
import math
import statistics
import subprocess
from pathlib import Path

REV = "0d055ac5798d815749a3bc34a2e9dde37f2a84e8"
BASE = "research/composition-probes/direct-plan-finish-split/results"
OUT = Path(__file__).resolve().parent / "results" / "block-audit.json"


def load_csv(name: str) -> list[dict[str, str]]:
    txt = subprocess.check_output(
        ["git", "show", f"{REV}:{BASE}/{name}"],
        text=True,
        cwd=Path(__file__).resolve().parents[3],
    )
    return list(csv.DictReader(io.StringIO(txt)))


def summary(vals: list[float]) -> dict[str, float]:
    sv = sorted(vals)
    n = len(sv)
    mean = statistics.mean(sv)
    sd = statistics.stdev(sv) if n > 1 else 0.0
    def pct(p: float) -> float:
        return sv[min(n - 1, max(0, int(round(p * (n - 1)))))]
    return {
        "n": n,
        "sum": sum(sv),
        "mean": mean,
        "sd": sd,
        "cv": sd / mean if mean else 0.0,
        "min": sv[0],
        "p50": pct(0.50),
        "p90": pct(0.90),
        "p95": pct(0.95),
        "p99": pct(0.99),
        "max": sv[-1],
    }


def pearson(xs: list[float], ys: list[float]) -> float:
    mx, my = statistics.mean(xs), statistics.mean(ys)
    num = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
    dx = sum((x - mx) ** 2 for x in xs)
    dy = sum((y - my) ** 2 for y in ys)
    return num / math.sqrt(dx * dy) if dx > 0 and dy > 0 else 0.0


def main() -> None:
    r1 = load_csv("wd-x1-blocks.csv")
    r4 = load_csv("wd-x4-blocks.csv")
    n1 = len(r1)
    assert len(r4) == 4 * n1, (len(r4), n1)

    for i in range(n1):
        for c in range(4):
            assert r1[i]["out_bytes"] == r4[i + c * n1]["out_bytes"]
            if i < n1 - 1:
                assert r1[i]["in_bytes"] == r4[i + c * n1]["in_bytes"], (i, c, r1[i]["in_bytes"], r4[i + c * n1]["in_bytes"])
            assert r1[i]["is_program"] == r4[i + c * n1]["is_program"]
            assert r1[i]["tape_bytes"] == r4[i + c * n1]["tape_bytes"]

    plan5 = [
        [int(r1[i]["plan_ns"]) / 1e3] + [int(r4[i + c * n1]["plan_ns"]) / 1e3 for c in range(4)]
        for i in range(n1)
    ]
    fwarm5 = [
        [int(r1[i]["finish_warm_ns"]) / 1e3] + [int(r4[i + c * n1]["finish_warm_ns"]) / 1e3 for c in range(4)]
        for i in range(n1)
    ]
    ffresh5 = [
        [int(r1[i]["finish_fresh_ns"]) / 1e3] + [int(r4[i + c * n1]["finish_fresh_ns"]) / 1e3 for c in range(4)]
        for i in range(n1)
    ]

    open_idx = [i for i in range(n1) if r1[i]["is_program"] == "1"]
    tiny_idx = [i for i in range(n1) if r1[i]["is_program"] != "1"]

    p_min4_all = [min(plan5[i][1:]) for i in range(n1)]
    p_min5_all = [min(plan5[i]) for i in range(n1)]
    p_deq_all = [x - 4000.0 if (r1[i]["is_program"] == "1" and x > 4000.0) else x for i, x in enumerate(p_min5_all)]
    fw_min5_all = [min(fwarm5[i]) for i in range(n1)]
    ff_min5_all = [min(ffresh5[i]) for i in range(n1)]

    # Identify blocks where all 4 copies in x4 had a residual +4ms quantum
    cfs_4ms_in_min4 = []
    for i in open_idx:
        m4 = min(plan5[i][1:])
        m5 = min(plan5[i])
        if m4 > 4000.0:
            cfs_4ms_in_min4.append({
                "blk": i,
                "x1_us": round(plan5[i][0], 1),
                "x4_us": [round(v, 1) for v in plan5[i][1:]],
                "min4_us": round(m4, 1),
                "min5_us": round(m5, 1),
                "dropped_on_5th": m5 < 4000.0,
                "tape_kib": round(int(r1[i]["tape_bytes"]) / 1024, 1),
                "long_kib": round(int(r1[i]["long_bytes"]) / 1024, 1),
            })

    # Memory footprint per Open block
    open_prog_heap = [int(r1[i]["prog_heap_bytes"]) for i in open_idx]
    open_tape = [int(r1[i]["tape_bytes"]) for i in open_idx]
    open_total_buf = [h + t for h, t in zip(open_prog_heap, open_tape)]
    open_out = [int(r1[i]["out_bytes"]) for i in open_idx]
    pre_caps_x1 = [int(r1[i]["pre_cap"]) for i in range(n1)]

    # Build clean per-block arrays (x1, 431 blocks) for simulator consumption
    blocks_x1 = []
    for i in range(n1):
        blocks_x1.append({
            "idx": i,
            "is_open": r1[i]["is_program"] == "1",
            "in_bytes": int(r1[i]["in_bytes"]),
            "out_bytes": int(r1[i]["out_bytes"]),
            "prog_heap_bytes": int(r1[i]["prog_heap_bytes"]),
            "tape_bytes": int(r1[i]["tape_bytes"]),
            "buf_bytes": int(r1[i]["prog_heap_bytes"]) + int(r1[i]["tape_bytes"]),
            "plan_min4_us": round(p_min4_all[i], 2),
            "plan_min5_us": round(p_min5_all[i], 2),
            "plan_deq_us": round(p_deq_all[i], 2),
            "fwarm_min5_us": round(fw_min5_all[i], 2),
            "ffresh_min5_us": round(ff_min5_all[i], 2),
        })

    # Clean correlations (excluding >4000us spikes)
    clean_idx = [i for i in open_idx if p_min5_all[i] < 4000.0]
    corrs = {
        "plan_vs_fwarm": pearson([p_min5_all[i] for i in clean_idx], [fw_min5_all[i] for i in clean_idx]),
        "plan_vs_ffresh": pearson([p_min5_all[i] for i in clean_idx], [ff_min5_all[i] for i in clean_idx]),
        "plan_vs_in_bytes": pearson([p_min5_all[i] for i in clean_idx], [float(r1[i]["in_bytes"]) for i in clean_idx]),
        "plan_vs_tape_bytes": pearson([p_min5_all[i] for i in clean_idx], [float(r1[i]["tape_bytes"]) for i in clean_idx]),
        "plan_vs_slots_bytes": pearson([p_min5_all[i] for i in clean_idx], [float(r1[i]["slots_bytes"]) for i in clean_idx]),
        "plan_vs_long_bytes": pearson([p_min5_all[i] for i in clean_idx], [float(r1[i]["long_bytes"]) for i in clean_idx]),
        "lag1_autocorr_plan_open": pearson(
            [p_deq_all[i] for i in open_idx[:-1]],
            [p_deq_all[i] for i in open_idx[1:]],
        ),
    }

    report = {
        "source_rev": REV,
        "x1_blocks": n1,
        "x1_open": len(open_idx),
        "x1_tiny": len(tiny_idx),
        "x1_out_bytes": sum(int(r1[i]["out_bytes"]) for i in range(n1)),
        "x4_out_bytes": 4 * sum(int(r1[i]["out_bytes"]) for i in range(n1)),
        "cfs_4ms_in_min4": cfs_4ms_in_min4,
        "open_plan_us": {
            "min4": summary([p_min4_all[i] for i in open_idx]),
            "min5": summary([p_min5_all[i] for i in open_idx]),
            "deq_4ms": summary([p_deq_all[i] for i in open_idx]),
        },
        "all_plan_us": {
            "min4": summary(p_min4_all),
            "min5": summary(p_min5_all),
            "deq_4ms": summary(p_deq_all),
        },
        "open_finish_warm_us": summary([fw_min5_all[i] for i in open_idx]),
        "open_finish_fresh_us": summary([ff_min5_all[i] for i in open_idx]),
        "all_finish_fresh_us": summary(ff_min5_all),
        "open_memory_kib": {
            "prog_heap": summary([v / 1024 for v in open_prog_heap]),
            "tape": summary([v / 1024 for v in open_tape]),
            "prog_plus_tape": summary([v / 1024 for v in open_total_buf]),
            "out": summary([v / 1024 for v in open_out]),
            "pre_cap_max_bytes": max(pre_caps_x1),
        },
        "correlations_clean_open": corrs,
        "window_residency_mib": {
            f"W{w}": {
                "mean_open_buf_mib": round(w * statistics.mean(open_total_buf) / (1024 * 1024), 2),
                "p95_open_buf_mib": round(w * summary(open_total_buf)["p95"] / (1024 * 1024), 2),
                "max_open_buf_mib": round(w * max(open_total_buf) / (1024 * 1024), 2),
                "worst_case_with_900k_pre_and_20_inflight_mib": round(
                    (w + 20) * (max(pre_caps_x1) + max(open_prog_heap)) / (1024 * 1024), 2
                ),
            }
            for w in [8, 12, 16, 20, 24, 32, 40]
        },
        "blocks_x1": blocks_x1,
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(report, indent=2) + "\n")

    print(f"Wrote {OUT}")
    print(f"Open plan_us: min4 sum={report['open_plan_us']['min4']['sum']/1e3:.2f}ms (cv={report['open_plan_us']['min4']['cv']:.3f})")
    print(f"              min5 sum={report['open_plan_us']['min5']['sum']/1e3:.2f}ms (cv={report['open_plan_us']['min5']['cv']:.3f})")
    print(f"           deq_4ms sum={report['open_plan_us']['deq_4ms']['sum']/1e3:.2f}ms (cv={report['open_plan_us']['deq_4ms']['cv']:.3f})")
    print(f"CFS +4ms spikes surviving min-of-4: {len(cfs_4ms_in_min4)} (dropped on 5th obs: {sum(1 for c in cfs_4ms_in_min4 if c['dropped_on_5th'])})")
    print(f"Correlations (clean Open): { {k: round(v, 3) for k, v in corrs.items()} }")
    print(f"Buffer residency (Open mean={report['open_memory_kib']['prog_plus_tape']['mean']:.1f} KiB, max={report['open_memory_kib']['prog_plus_tape']['max']:.1f} KiB, pre_cap_max={max(pre_caps_x1)} B):")
    for k, v in report["window_residency_mib"].items():
        print(f"  {k:4s}: mean={v['mean_open_buf_mib']:5.2f} MiB, p95={v['p95_open_buf_mib']:5.2f} MiB, max_open={v['max_open_buf_mib']:5.2f} MiB, worst_900K+20={v['worst_case_with_900k_pre_and_20_inflight_mib']:5.2f} MiB")


if __name__ == "__main__":
    main()
