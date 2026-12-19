#!/usr/bin/env python3
"""Score bench-par-fused-i9 against plan.py and re-predict worker levers.

Can be run both inside run.sh (to emit report.md, summary.tsv, plan_comparison.json,
outcome.txt) and offline on an unpacked evidence bundle during readback.
"""

from __future__ import annotations

import argparse
from collections import defaultdict
import json
import math
from pathlib import Path
import statistics
import sys
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
COST_MAP = ROOT / "research/cost-map"
if str(COST_MAP) not in sys.path:
    sys.path.insert(0, str(COST_MAP))

from plan import CostPlanner, IdeaSpec  # noqa: E402

STAGES = [
    "magic_scan",
    "huffman_scan",
    "mtf_rle2",
    "pass1",
    "induction",
    "wiring",
    "chase_or_walk",
    "fallback_bwt",
    "spelling",
    "spell_settle",
    "rle1",
    "crc",
    "other_overhead",
]

STAGE_UNITS = {
    "magic_scan": "out_bytes_all",
    "huffman_scan": "huff_syms_all",
    "mtf_rle2": "mtf_runs_all",
    "pass1": "mtf_runs_all",
    "induction": "steps",
    "wiring": "m",
    "chase_or_walk": "m",
    "fallback_bwt": "out_bytes_all",
    "spelling": "m",
    "spell_settle": "m",
    "rle1": "out_bytes_all",
    "crc": "out_bytes_all",
    "other_overhead": "out_bytes_all",
}


def load_jsonl(path: Path) -> list[dict[str, Any]]:
    """Read newline-delimited JSON records from path if it exists."""
    rows: list[dict[str, Any]] = []
    if not path.exists():
        return rows
    for line in path.read_text().splitlines():
        line = line.strip()
        if line:
            rows.append(json.loads(line))
    return rows


def paired_log_ci95(ratios: list[float]) -> tuple[float, float, float]:
    """Geometric mean and 95% t-interval on log ratios (falls back cleanly for n <= 1)."""
    if not ratios:
        return (1.0, 1.0, 1.0)
    logs = [math.log(max(r, 1e-12)) for r in ratios]
    mean = sum(logs) / len(logs)
    if len(logs) < 2:
        g = math.exp(mean)
        return (g, g, g)
    var = sum((x - mean) ** 2 for x in logs) / (len(logs) - 1)
    se = math.sqrt(var / len(logs))
    # Critical t_0.975 table for small df, 1.96 for large df.
    t_crit = {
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
        13: 2.160,
        14: 2.145,
        15: 2.131,
    }.get(len(logs) - 1, 1.96)
    return (
        math.exp(mean),
        math.exp(mean - t_crit * se),
        math.exp(mean + t_crit * se),
    )


def summarize_ab(rows: list[dict[str, Any]]) -> dict[str, dict[str, Any]]:
    """Aggregate unmodified paired A/B rows by build -> mode."""
    by_bm: dict[str, dict[str, list[dict[str, Any]]]] = defaultdict(lambda: defaultdict(list))
    for r in rows:
        by_bm[r["build"]][r["mode"]].append(r)

    out: dict[str, dict[str, Any]] = {}
    for build, modes in by_bm.items():
        b_out: dict[str, Any] = {"modes": {}, "paired_ratios": {}}
        for mode, mrows in modes.items():
            walls_ms = [r["wall_s"] * 1e3 for r in mrows]
            cpus_ms = [r["cpu_s"] * 1e3 for r in mrows]
            sys_ms = [r["sys_s"] * 1e3 for r in mrows]
            minflts = [r["minflt"] for r in mrows]
            rss_kbs = [r["rss_kb"] for r in mrows]
            out_bytes = mrows[0]["out_bytes"]
            med_w = statistics.median(walls_ms)
            min_w = min(walls_ms)
            b_out["modes"][mode] = {
                "n": len(mrows),
                "out_bytes": out_bytes,
                "wall_ms_med": med_w,
                "wall_ms_min": min_w,
                "gb_s_med": (out_bytes / 1e9) / (med_w / 1e3) if med_w > 0 else 0.0,
                "gb_s_max": (out_bytes / 1e9) / (min_w / 1e3) if min_w > 0 else 0.0,
                "cpu_ms_med": statistics.median(cpus_ms),
                "sys_ms_med": statistics.median(sys_ms),
                "minflt_med": statistics.median(minflts),
                "rss_kb_med": statistics.median(rss_kbs),
            }
        # Paired ratios vs 10t_stream and 10t_direct by round
        by_round: dict[int, dict[str, dict[str, Any]]] = defaultdict(dict)
        for mode, mrows in modes.items():
            for r in mrows:
                by_round[int(r["round"])][mode] = r
        for cand in ("10t_par_fused", "10t_par_fused_inmem", "10t_inmem"):
            for ref in ("10t_stream", "10t_direct", "10t_inmem"):
                if cand == ref:
                    continue
                wall_ratios = []
                cpu_ratios = []
                rss_ratios = []
                for rd in sorted(by_round):
                    if cand in by_round[rd] and ref in by_round[rd]:
                        c, b = by_round[rd][cand], by_round[rd][ref]
                        if b["wall_s"] > 0:
                            wall_ratios.append(c["wall_s"] / b["wall_s"])
                        if b["cpu_s"] > 0:
                            cpu_ratios.append(c["cpu_s"] / b["cpu_s"])
                        if b["rss_kb"] > 0:
                            rss_ratios.append(c["rss_kb"] / b["rss_kb"])
                if wall_ratios:
                    g, lo, hi = paired_log_ci95(wall_ratios)
                    b_out["paired_ratios"][f"{cand}_vs_{ref}"] = {
                        "n": len(wall_ratios),
                        "wall_ratio_geomean": g,
                        "wall_ratio_ci95": [lo, hi],
                        "wall_ratio_med": statistics.median(wall_ratios),
                        "cpu_ratio_med": statistics.median(cpu_ratios) if cpu_ratios else None,
                        "rss_ratio_med": statistics.median(rss_ratios) if rss_ratios else None,
                    }
        out[build] = b_out
    return out


def summarize_stage_counters(stage_dir: Path) -> dict[str, dict[str, Any]]:
    """Aggregate stage-counter JSONL files (`<build>__<mode>__<pass>.jsonl`)."""
    result: dict[str, dict[str, Any]] = defaultdict(lambda: defaultdict(dict))
    if not stage_dir.exists():
        return {}
    # Collect per (build, mode, pass) rows
    grouped: dict[tuple[str, str], dict[str, list[dict[str, Any]]]] = defaultdict(
        lambda: defaultdict(list)
    )
    for path in sorted(stage_dir.glob("*.jsonl")):
        parts = path.stem.split("__")
        if len(parts) != 3:
            continue
        build, mode, pass_name = parts
        grouped[(build, mode)][pass_name].extend(load_jsonl(path))

    for (build, mode), passes in grouped.items():
        # Prefer `core` pass if available, else first pass (e.g. `wall`)
        primary = "core" if "core" in passes else sorted(passes)[0]
        rows = passes[primary]
        if not rows:
            continue
        # Drop rep 0 cold-start spike if >= 4 reps and rep 0 > 1.35 * median(rep 1..)
        if len(rows) >= 4:
            rest_med = statistics.median(r["wall_s"] for r in rows[1:])
            if rows[0]["wall_s"] > 1.35 * rest_med:
                rows = rows[1:]

        stage_ms: dict[str, list[float]] = defaultdict(list)
        stage_cyc: dict[str, list[float]] = defaultdict(list)
        stage_ins: dict[str, list[float]] = defaultdict(list)
        stage_brm: dict[str, list[float]] = defaultdict(list)
        wall_ms_all: list[float] = []

        for r in rows:
            wall_ms_all.append(r["wall_s"] * 1e3)
            per_st_ns: dict[str, float] = defaultdict(float)
            per_st_cyc: dict[str, float] = defaultdict(float)
            per_st_ins: dict[str, float] = defaultdict(float)
            per_st_brm: dict[str, float] = defaultdict(float)
            perf = r.get("perf", {})
            pmu_event_labels: dict[str, list[tuple[str, float]]] = {}
            for pmu in perf.get("pmus", []):
                pmu_event_labels[pmu["name"]] = [
                    (ev["label"], float(ev.get("scale", 1.0))) for ev in pmu.get("events", [])
                ]
            for role_rec in perf.get("roles", {}).values():
                for st, st_rec in role_rec.get("stages", {}).items():
                    per_st_ns[st] += float(st_rec.get("ns", 0.0))
                    for pmu_name, bucket in st_rec.get("pmus", {}).items():
                        vals = bucket.get("v", [])
                        labels = pmu_event_labels.get(pmu_name, [])
                        for idx, (lbl, scale) in enumerate(labels):
                            if idx >= len(vals):
                                break
                            v = float(vals[idx]) * scale
                            if lbl == "cycles":
                                per_st_cyc[st] += v
                            elif lbl == "instructions":
                                per_st_ins[st] += v
                            elif lbl == "branch-misses":
                                per_st_brm[st] += v
            for st in STAGES:
                stage_ms[st].append(per_st_ns.get(st, 0.0) / 1e6)
                stage_cyc[st].append(per_st_cyc.get(st, 0.0))
                stage_ins[st].append(per_st_ins.get(st, 0.0))
                stage_brm[st].append(per_st_brm.get(st, 0.0))

        stages_summary: dict[str, Any] = {}
        total_stage_ms = 0.0
        for st in STAGES:
            ms_med = statistics.median(stage_ms[st]) if stage_ms[st] else 0.0
            cyc_med = statistics.median(stage_cyc[st]) if stage_cyc[st] else 0.0
            ins_med = statistics.median(stage_ins[st]) if stage_ins[st] else 0.0
            brm_med = statistics.median(stage_brm[st]) if stage_brm[st] else 0.0
            total_stage_ms += ms_med
            stages_summary[st] = {
                "ms_med": ms_med,
                "cycles_med": cyc_med,
                "insns_med": ins_med,
                "brmiss_med": brm_med,
                "ipc": (ins_med / cyc_med) if cyc_med > 0 else None,
            }
        result[build][mode] = {
            "primary_pass": primary,
            "n_reps": len(rows),
            "wall_ms_med": statistics.median(wall_ms_all),
            "total_stage_ms": total_stage_ms,
            "stages": stages_summary,
        }
    return {b: dict(m) for b, m in result.items()}


def recalibrate_and_repredict(
    build: str,
    ab_build: dict[str, Any],
    stage_build: dict[str, Any] | None,
    pred_doc: dict[str, Any],
) -> dict[str, Any]:
    """Compare measured 10t_par_fused against prediction.json and re-predict worker levers."""
    planner = CostPlanner(build=build)
    pred_b = pred_doc["builds"].get(build, pred_doc["builds"]["default"])
    pred_pf = pred_b["10t_par_fused"]
    pred_stream = pred_b["10t_stream"]

    modes = ab_build["modes"]
    pf_ab = modes.get("10t_par_fused")
    st_ab = modes.get("10t_stream")
    if not pf_ab or not st_ab:
        return {"error": "missing 10t_par_fused or 10t_stream in A/B data"}

    meas_wall_ms = pf_ab["wall_ms_med"]
    meas_gb_s = pf_ab["gb_s_med"]
    meas_stream_ms = st_ab["wall_ms_med"]
    meas_ratio = meas_wall_ms / meas_stream_ms
    pred_ratio_1p04 = pred_pf["wall_ms"] / pred_stream["wall_ms"]
    pred_ratio_ideal = pred_pf["ideal_wall_ms"] / pred_stream["wall_ms"]

    wall_err_pct = 100.0 * (meas_wall_ms / pred_pf["wall_ms"] - 1.0)
    ratio_err_pp = 100.0 * (meas_ratio - pred_ratio_1p04)
    in_pred_band = pred_pf["ideal_wall_ms"] * 0.98 <= meas_wall_ms <= pred_pf["wall_ms"] * 1.02
    miss_gt_2pp = abs(ratio_err_pp) > 2.0 and not in_pred_band

    # Stage residual analysis (if stage counters exist for 10t_par_fused)
    stage_residuals: list[dict[str, Any]] = []
    meas_cpu_ms = pf_ab["cpu_ms_med"]
    meas_eff = meas_wall_ms / (meas_cpu_ms / 10.0) if meas_cpu_ms > 0 else 1.04
    eff_delta_ms = (meas_eff - 1.04) * (meas_cpu_ms / 10.0)

    measured_stage_prices_ns: dict[str, float] = {}
    if stage_build and "10t_par_fused" in stage_build:
        pf_sc = stage_build["10t_par_fused"]
        # Use active CPU from stage counters (sum of all stages except idle wait).
        # Compute stage-by-stage delta vs prediction.json.
        pred_stages = pred_pf["stages_ms"]
        for st in STAGES:
            if st == "spelling":
                continue  # 10t_par_fused uses fused spell_settle
            st_rec = pf_sc["stages"][st]
            if st == "other_overhead" and st_rec["cycles_med"] > 0:
                # Match plan.py: active other_overhead from cycles / ghz_10t (excludes idle wait ns).
                meas_st_ms = st_rec["cycles_med"] / (planner.ghz_10t * 1e6)
            else:
                meas_st_ms = st_rec["ms_med"]
            pred_st_ms = float(pred_stages.get(st, 0.0))
            delta_ms = meas_st_ms - pred_st_ms
            stage_residuals.append(
                {
                    "stage": st,
                    "pred_ms": pred_st_ms,
                    "meas_ms": meas_st_ms,
                    "delta_ms": delta_ms,
                    "wall_impact_ms": delta_ms / 10.0,
                }
            )
            ukey = STAGE_UNITS[st]
            cnt = planner.c4[ukey]
            if cnt > 0 and meas_st_ms > 0:
                if st == "induction":
                    sh = planner.shares
                    measured_stage_prices_ns["elim_construct"] = (
                        meas_st_ms * sh["elim_construct"] * 1e6 / planner.c4["strips"]
                    )
                    measured_stage_prices_ns["elimination"] = (
                        meas_st_ms * sh["elimination"] * 1e6 / planner.c4["steps"]
                    )
                    measured_stage_prices_ns["elim_seal"] = (
                        meas_st_ms * sh["elim_seal"] * 1e6 / planner.c4["bands"]
                    )
                else:
                    measured_stage_prices_ns[st] = meas_st_ms * 1e6 / cnt
        stage_residuals.sort(key=lambda r: abs(r["delta_ms"]), reverse=True)
        sc_tot = sum(r["meas_ms"] for r in stage_residuals)
        if sc_tot > 0:
            meas_eff = meas_wall_ms / (sc_tot / 10.0)
            eff_delta_ms = (meas_eff - 1.04) * (sc_tot / 10.0)

    # Re-predict V6b, P6, T5, pass1 zero-fill removal, and combined stack under measured 10t_par_fused!
    # Patch planner's _combine_wall efficiency and base stage prices with measured 10t_par_fused values.
    orig_base_tbl = planner._base_stage_table
    orig_combine = planner._combine_wall

    def calibrated_base_tbl(mode: str) -> dict[str, dict[str, Any]]:
        tbl = orig_base_tbl(mode)
        if mode == "10t_par_fused" and measured_stage_prices_ns:
            for st, ns in measured_stage_prices_ns.items():
                if st in tbl and tbl[st]["ns"] > 0:
                    scale = ns / tbl[st]["ns"]
                    tbl[st]["ns"] = ns
                    tbl[st]["ns_lo"] *= scale
                    tbl[st]["ns_hi"] *= scale
        return tbl

    def calibrated_combine(
        mode: str, stage_ms: dict[str, dict[str, float]], extra_ms_x4: float
    ) -> dict[str, Any]:
        res = orig_combine(mode, stage_ms, extra_ms_x4)
        if mode == "10t_par_fused":
            tot_cpu = res["total_cpu_ms"]
            tot_lo = res["wall_lo"] * 10.0 / 1.04
            tot_hi = res["wall_hi"] * 10.0 / 1.04
            res["wall_ms"] = (tot_cpu / 10.0) * meas_eff
            res["wall_lo"] = (tot_lo / 10.0) * meas_eff
            res["wall_hi"] = (tot_hi / 10.0) * meas_eff
            res["kappa_worker"] = meas_eff / 10.0
            res["parallel_overhead_factor"] = meas_eff
        return res

    planner._base_stage_table = calibrated_base_tbl  # type: ignore[method-assign]
    planner._combine_wall = calibrated_combine  # type: ignore[method-assign]

    levers = [
        IdeaSpec(
            name="V6b (direct link stores)",
            impls={"elimination": "V6_in_ctx", "elim_construct": "V6b"},
        ),
        IdeaSpec(
            name="V6c (V6b + hoisted asserts ceiling)",
            impls={"elimination": "V6_in_ctx", "elim_construct": "V6c"},
        ),
        IdeaSpec(
            name="P6 (2x in-loop + AVX2 LONG inside spell_settle)",
            impls={"spelling": "P6"},
        ),
        IdeaSpec(
            name="T5 (outlined LONG + AVX2 inside spell_settle)",
            impls={"spelling": "T5"},
        ),
        IdeaSpec(
            name="pass1 zero-fill removal (-23% pass1)",
            price_deltas={"pass1": "-23%"},
        ),
        IdeaSpec(
            name="Combined: V6b + P6 + pass1 zero-fill removal",
            impls={"elimination": "V6_in_ctx", "elim_construct": "V6b", "spelling": "P6"},
            price_deltas={"pass1": "-23%"},
        ),
        IdeaSpec(
            name="Combined: V6c + P6 + pass1 zero-fill removal",
            impls={"elimination": "V6_in_ctx", "elim_construct": "V6c", "spelling": "P6"},
            price_deltas={"pass1": "-23%"},
        ),
    ]

    repredictions: list[dict[str, Any]] = []
    for idea in levers:
        pr = planner.predict(idea, mode="10t_par_fused")
        repredictions.append(
            {
                "name": idea.name,
                "base_wall_ms": pr["baseline"]["wall_ms"],
                "pred_wall_ms": pr["predicted"]["wall_ms"],
                "delta_wall_ms": pr["delta"]["wall_ms"],
                "delta_wall_pct": pr["delta"]["wall_pct"],
                "delta_cpu_ms": pr["delta"]["cpu_ms"],
                "base_gb_s": pr["baseline"]["gb_s"],
                "pred_gb_s": pr["predicted"]["gb_s"],
                "delta_gb_s": pr["delta"]["gb_s"],
                "kappa_worker": pr["predicted"]["kappa_worker"],
            }
        )

    return {
        "build": build,
        "measured": {
            "wall_ms": meas_wall_ms,
            "gb_s": meas_gb_s,
            "stream_wall_ms": meas_stream_ms,
            "ratio_vs_stream": meas_ratio,
            "eff_factor": meas_eff,
            "kappa_worker": meas_eff / 10.0,
        },
        "predicted": {
            "ideal_wall_ms": pred_pf["ideal_wall_ms"],
            "wall_ms_1p04": pred_pf["wall_ms"],
            "gb_s_range": [pred_pf["gb_s"], pred_pf["ideal_gb_s"]],
            "ratio_vs_stream_ideal": pred_ratio_ideal,
            "ratio_vs_stream_1p04": pred_ratio_1p04,
            "eff_factor": 1.04,
        },
        "comparison": {
            "wall_err_pct_vs_1p04": wall_err_pct,
            "ratio_err_pp_vs_1p04": ratio_err_pp,
            "in_predicted_band": in_pred_band,
            "miss_gt_2pp": miss_gt_2pp,
            "eff_delta_wall_ms": eff_delta_ms,
            "verdict": "MISS_GT_2PP_DIAGNOSE" if miss_gt_2pp else "MATCH_WITHIN_2PP",
        },
        "stage_residuals": stage_residuals,
        "repredictions": repredictions,
    }


def render_report(
    ab_summary: dict[str, dict[str, Any]],
    stage_summary: dict[str, dict[str, Any]],
    comparisons: dict[str, dict[str, Any]],
) -> str:
    """Format the A/B summary, planner comparison, and lever re-predictions as Markdown."""
    lines: list[str] = []
    lines.append("# `bench-par-fused-i9` Report & Cost-Planner Readback\n")
    for build in sorted(ab_summary):
        lines.append(f"## Build: `{build}`\n")
        lines.append("### Paired A/B Summary (Unmodified Release Binaries)\n")
        lines.append(
            "| Mode | N | Wall med (ms) | Wall min (ms) | GB/s (med) | CPU (ms) | Sys (ms) | minflt | RSS (MiB) |"
        )
        lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|")
        for mode, m in ab_summary[build]["modes"].items():
            lines.append(
                f"| `{mode}` | {m['n']} | {m['wall_ms_med']:.2f} | {m['wall_ms_min']:.2f} "
                f"| {m['gb_s_med']:.2f} | {m['cpu_ms_med']:.1f} | {m['sys_ms_med']:.1f} "
                f"| {int(m['minflt_med'])} | {m['rss_kb_med'] / 1024.0:.1f} |"
            )
        lines.append("")
        if ab_summary[build]["paired_ratios"]:
            lines.append("### Paired Ratios (Geometric Mean & 95% t-CI)\n")
            lines.append("| Comparison | N | Wall ratio [95% CI] | CPU ratio | RSS ratio |")
            lines.append("|---|---:|---|---:|---:|")
            for k, pr in ab_summary[build]["paired_ratios"].items():
                lo, hi = pr["wall_ratio_ci95"]
                cpu_s = f"{pr['cpu_ratio_med']:.4f}" if pr["cpu_ratio_med"] is not None else "—"
                rss_s = f"{pr['rss_ratio_med']:.4f}" if pr["rss_ratio_med"] is not None else "—"
                lines.append(
                    f"| `{k}` | {pr['n']} | **{pr['wall_ratio_geomean']:.4f}** [{lo:.4f}, {hi:.4f}] | {cpu_s} | {rss_s} |"
                )
            lines.append("")

        cmp = comparisons.get(build, {})
        if cmp and "error" not in cmp:
            m = cmp["measured"]
            p = cmp["predicted"]
            c = cmp["comparison"]
            lines.append("### Cost-Planner Prediction vs Measured (`plan.py`)\n")
            lines.append(
                f"- **Predicted:** `{p['ideal_wall_ms']:.2f}–{p['wall_ms_1p04']:.2f} ms` "
                f"(`{p['gb_s_range'][0]:.2f}–{p['gb_s_range'][1]:.2f} GB/s`, "
                f"ratio `{p['ratio_vs_stream_1p04']:.4f}x` vs `10t_stream`)"
            )
            lines.append(
                f"- **Measured:** **`{m['wall_ms']:.2f} ms`** (**`{m['gb_s']:.2f} GB/s`**, "
                f"ratio **`{m['ratio_vs_stream']:.4f}x`** vs `10t_stream`, "
                f"effective tail factor `eff = {m['eff_factor']:.4f}`, `κ = {m['kappa_worker']:.4f}`)"
            )
            lines.append(
                f"- **Error:** `{c['wall_err_pct_vs_1p04']:+.2f}%` vs 1.04× wall "
                f"(`{c['ratio_err_pp_vs_1p04']:+.2f} pp` on ratio) → **`{c['verdict']}`**"
            )
            lines.append("")

            if cmp["stage_residuals"]:
                lines.append(
                    "### Per-Stage Residual (`measured - predicted`, sorted by `|delta|`)\n"
                )
                lines.append(
                    "| Stage | Predicted CPU (ms) | Measured CPU (ms) | Delta CPU (ms) | Wall impact (/10, ms) |"
                )
                lines.append("|---|---:|---:|---:|---:|")
                for sr in cmp["stage_residuals"]:
                    lines.append(
                        f"| `{sr['stage']}` | {sr['pred_ms']:.2f} | {sr['meas_ms']:.2f} "
                        f"| {sr['delta_ms']:+.2f} | {sr['wall_impact_ms']:+.2f} |"
                    )
                lines.append(
                    f"| *Tail/sync factor (`eff` {m['eff_factor']:.3f} vs 1.040)* | — | — | — | {c['eff_delta_wall_ms']:+.2f} |"
                )
                lines.append("")

            lines.append(
                "### Re-Predicted Worker Levers Under Measured `10t_par_fused` (`κ > 0`)\n"
            )
            lines.append(
                "| Lever | Base (ms) | Pred (ms) | Delta wall (ms / %) | Delta CPU (ms) | Pred GB/s |"
            )
            lines.append("|---|---:|---:|---:|---:|---:|")
            for rp in cmp["repredictions"]:
                lines.append(
                    f"| {rp['name']} | {rp['base_wall_ms']:.2f} | {rp['pred_wall_ms']:.2f} "
                    f"| {rp['delta_wall_ms']:+.2f} ({rp['delta_wall_pct']:+.2f}%) "
                    f"| {rp['delta_cpu_ms']:+.1f} | **{rp['pred_gb_s']:.2f}** ({rp['delta_gb_s']:+.2f}) |"
                )
            lines.append("")
    return "\n".join(lines) + "\n"


def main() -> None:
    """CLI entry point: score a bench-par-fused-i9 run directory and emit reports."""
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument(
        "run_dir", type=Path, help="Run directory containing ab.jsonl and optional stage_counters/"
    )
    ap.add_argument("--prediction", type=Path, default=HERE / "prediction.json")
    args = ap.parse_args()

    run_dir = args.run_dir
    pred_doc = json.loads(args.prediction.read_text())
    ab_rows = load_jsonl(run_dir / "ab.jsonl")
    ab_summary = summarize_ab(ab_rows)
    stage_summary = summarize_stage_counters(run_dir / "stage_counters")

    comparisons: dict[str, dict[str, Any]] = {}
    for build in sorted(ab_summary):
        comparisons[build] = recalibrate_and_repredict(
            build, ab_summary[build], stage_summary.get(build), pred_doc
        )

    out_json = {
        "ab": ab_summary,
        "stages": stage_summary,
        "plan_comparison": comparisons,
    }
    (run_dir / "plan_comparison.json").write_text(json.dumps(out_json, indent=2) + "\n")
    report_md = render_report(ab_summary, stage_summary, comparisons)
    (run_dir / "report.md").write_text(report_md)

    # Emit compact TSV summary
    tsv_lines = [
        "build\tmode\tn\twall_ms_med\twall_ms_min\tgb_s_med\tcpu_ms_med\tsys_ms_med\tminflt_med\trss_kb_med"
    ]
    for build in sorted(ab_summary):
        for mode, m in ab_summary[build]["modes"].items():
            tsv_lines.append(
                f"{build}\t{mode}\t{m['n']}\t{m['wall_ms_med']:.4f}\t{m['wall_ms_min']:.4f}"
                f"\t{m['gb_s_med']:.4f}\t{m['cpu_ms_med']:.2f}\t{m['sys_ms_med']:.2f}"
                f"\t{int(m['minflt_med'])}\t{int(m['rss_kb_med'])}"
            )
    (run_dir / "summary.tsv").write_text("\n".join(tsv_lines) + "\n")

    # One-line outcome
    def_cmp = comparisons.get("default", {})
    if def_cmp and "error" not in def_cmp:
        m = def_cmp["measured"]
        v = def_cmp["comparison"]["verdict"]
        outcome = (
            f"RECORDED: par_fused={m['wall_ms']:.2f}ms ({m['gb_s']:.2f}GB/s) "
            f"vs stream={m['stream_wall_ms']:.2f}ms (ratio={m['ratio_vs_stream']:.4f}x) "
            f"eff={m['eff_factor']:.3f} verdict={v}"
        )
    else:
        outcome = f"RECORDED: builds={','.join(sorted(ab_summary))}"
    (run_dir / "outcome.txt").write_text(outcome + "\n")
    print(outcome)


if __name__ == "__main__":
    main()
