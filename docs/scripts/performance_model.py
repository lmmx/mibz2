#!/usr/bin/env python3
"""Build-time exporter for mibz2's performance-model readout (perf-model-readout/v1).

Exports versioned evidence artifacts into a deterministic, scope-separated JSON
readout and a no-JS Markdown summary for the documentation site.

    python3 docs/scripts/performance_model.py [--ref REF] [--out PATH] [--md PATH]

Inputs (all versioned in the repository; no network access required):
- Cargo.toml                                        (current release version)
- research/distillate/checks.tsv                    (233/233 Open-block byte-exact trace coverage)
- research/distillate/results/step5-comparison.tsv  (frozen i9 CPU- and wall-ratio comparisons)
- research/distillate/results/step5-posthoc-i9-summary.tsv (post-hoc L3/DRAM/prefetch variants)
- research/distillate/results/prediction-vm-walk.tsv & walktime-vm.tsv (233-block VM walk)
- research/distillate/results/footprint-233.tsv & footprint-block85.tsv (machine-independent footprint)
- research/distillate/results/validation-block85.tsv (Cachegrind 3.22 & real-binary checks)
- research/distillate/results/i9-score.txt          (i9 m1 spill, m2 L3 curve, m3 233-block walk)
- research/explorations/model-calibration/results/score.tsv (calibrated projector variants)
- research/explorations/core-projector/combine/walk-block85.txt (block 85 core + memory combine)
- research/explorations/core-projector/calibration/i9-1t-default.txt (1T stage calibration + loop bottlenecks)
- research/explorations/core-projector/audit-47b4dd2d91.md (static hot-loop hazard audit)
- research/explorations/core-projector/oos/SCORE.md (frozen OOS Huffman & MTF core-projector scores)
- research/cost-map/price-provenance.json & plan.py (automated price invalidation against REF)
- research/cost-map/results/i9-stage-counters.json  (v0.5.33 i9 PMU top-down slots)
- research/cost-map/results/i9-prices.json          (v0.5.33 i9 station accounting & counts)
- research/cost-map/results/i9-floors.json          (stage floors & 10 GB/s headroom)
- research/cost-map/results/release-prices.json     (0.5.35 profile overlays & unmeasured gaps)
- research/cost-map/results/retrospective-validation.json (18 cost-map retrospective cases)
- frontier/model/receipt.json & 2026-12-08-*.jsonl  (ideal-parts oracle contrasts & fingerprint)
- docs/journal/2026-12-29-count-calibration/results.txt (disjoint held-out count calibration)

Regenerating from identical pinned inputs produces byte-identical outputs.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
import statistics
import subprocess
import sys
import tomllib
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_OUT = ROOT / "docs" / "site" / "assets" / "performance-model.json"
DEFAULT_MD = ROOT / "docs" / "generated" / "performance-model-summary.md"
SCHEMA_ID = "perf-model-readout/v1"
REPO_URL = "https://github.com/lmmx/mibz2"

# Both step-5 models were committed before they were scored, but not before the releases were measured.
# Sources: research/distillate/README.md (step 5) and research/performance-model/REVISIONS.md (v1).
STEP5_HINDSIGHT = (
    "Frozen before scoring, not blind: the releases had already been measured, their ratios were known in "
    "outline when the projector's prediction was committed, and R4 is a replay of known outcomes."
)

# The walk was timed before t_phase_sum_us was written (research/projectors/README.md compares them).
PHASE_AWARE_NOTE = "The phase-aware figure is post hoc: written after the walk was timed, with no fitted parameter; not part of the frozen prediction."

# What a retrospective case's shown ratios are of, where research/cost-map/plan.py's comments say the
# recorded "wall" ratio was measured on something narrower.
RETRO_RATIO_OF = {
    "v6b_in_context": "predicted wall; measured VM stage net",
    "residual_elim_row140": "predicted wall; measured construction + walk",
}
# Each top-down mode is its own route and thread count.
TOPDOWN_SCOPES = {
    "10t_stream": "i9_v0533_10t_stream_stage_counters",
    "10t_direct": "i9_v0533_10t_direct_stage_counters",
    "1t": "i9_v0533_1t_stage_counters",
}
# The composed stacks that plan.py's COMPOSITION_OVERLAP_ALPHA was fitted to.
RETRO_FITTED = {
    "composed_overlap_stack_plus_split_flatq_3780_control",
    "composed_overlap_stack_plus_split_flatq_retained_rank_3786",
}

# Stage display order & labels for v0.5.33 top-down PMU slot chart
STAGE_LABELS = {
    "huffman_scan": "Huffman",
    "mtf_rle2": "MTF / RLE2",
    "pass1": "Pass 1",
    "induction": "Induction",
    "wiring": "Wiring",
    "chase_or_walk": "Walk / chase",
    "spell_settle": "Spell + settle",
    "spelling": "Spelling",
    "rle1": "RLE1",
    "crc": "CRC",
    "magic_scan": "Magic scan",
    "fallback_bwt": "Fallback BWT",
    "other_overhead": "Other overhead",
}

STREAM_PRIMARY_STAGES = [
    "huffman_scan",
    "mtf_rle2",
    "pass1",
    "induction",
    "wiring",
    "chase_or_walk",
    "spell_settle",
]

DIRECT_PRIMARY_STAGES = [
    "magic_scan",
    "huffman_scan",
    "mtf_rle2",
    "pass1",
    "induction",
    "wiring",
    "chase_or_walk",
    "spelling",
    "rle1",
    "crc",
]

SOURCE_INPUT_PATHS = [
    "Cargo.toml",
    "research/distillate/checks.tsv",
    "research/distillate/results/step5-comparison.tsv",
    "research/distillate/results/step5-posthoc-i9-summary.tsv",
    "research/distillate/results/prediction-vm-walk.tsv",
    "research/distillate/results/walktime-vm.tsv",
    "research/distillate/results/footprint-233.tsv",
    "research/distillate/results/footprint-block85.tsv",
    "research/distillate/results/validation-block85.tsv",
    "research/distillate/results/i9-score.txt",
    "research/explorations/model-calibration/results/score.tsv",
    "research/explorations/core-projector/combine/walk-block85.txt",
    "research/explorations/core-projector/calibration/i9-1t-default.txt",
    "research/explorations/core-projector/audit-47b4dd2d91.md",
    "research/explorations/core-projector/oos/SCORE.md",
    "research/cost-map/price-provenance.json",
    "research/explorations/critical-path-model/frozen.json",
    "research/explorations/critical-path-model/results/score.json",
    "research/cost-map/release_account.py",
    "research/cost-map/demand/frozen.json",
    "research/cost-map/demand/census.json",
    "research/cost-map/operation_counts.py",
    "research/cost-map/plan.py",
    "research/cost-map/recalibration/model.py",
    "research/cost-map/recalibration/plan.json",
    "research/cost-map/recalibration/stages.py",
    "research/cost-map/recalibration/driver.rs",
    "research/cost-map/recalibration/counts.rs",
    "research/cost-map/results/i9-stage-counters.json",
    "research/cost-map/results/i9-prices.json",
    "research/cost-map/results/i9-floors.json",
    "research/cost-map/results/release-prices.json",
    "research/cost-map/results/retrospective-validation.json",
    "frontier/model/receipt.json",
    "frontier/model/2026-12-08-wikidata-x4-10T-unpinned-i9-scmrd.jsonl",
    "docs/journal/2026-12-29-count-calibration/results.txt",
]


def _git(root: Path, *args: str) -> tuple[int, str]:
    r = subprocess.run(
        ["git", "-C", str(root), *args],
        capture_output=True,
        text=True,
        check=False,
    )
    return r.returncode, r.stdout.strip()


def read_tsv(path: Path) -> list[dict[str, str]]:
    """Read a tab-separated file, skipping '#' comments and blank lines."""
    rows: list[list[str]] = []
    for line in path.read_text(encoding="utf-8").splitlines():
        s = line.strip()
        if not s or s.startswith("#"):
            continue
        rows.append(s.split("\t"))
    if not rows:
        return []
    header = rows[0]
    return [dict(zip(header, r)) for r in rows[1:]]


def compute_inputs_digest(root: Path, paths: list[str], ref_commit: str) -> str:
    """Deterministic SHA-256 over all pinned input files and target commit."""
    h = hashlib.sha256()
    h.update(f"ref_commit={ref_commit}\n".encode("utf-8"))
    for rel in sorted(paths):
        p = root / rel
        h.update(rel.encode("utf-8"))
        h.update(b"\0")
        if p.exists():
            h.update(p.read_bytes())
        else:
            h.update(b"<MISSING>")
        h.update(b"\0")
    return h.hexdigest()


def parse_current_version(root: Path) -> str:
    """Read the current crate version from Cargo.toml."""
    cargo = root / "Cargo.toml"
    if not cargo.exists():
        return "unknown"
    doc = tomllib.loads(cargo.read_text(encoding="utf-8"))
    return str(doc.get("package", {}).get("version", "unknown"))


def ratio_mae_pp(cells: list[dict[str, Any]], model_key: str) -> float:
    """Mean absolute error in percentage points for time-ratio cells."""
    if not cells:
        raise ValueError("cannot compute MAE on empty cell list")
    errs = [abs(float(c["predictions"][model_key]) - float(c["measured"])) * 100.0 for c in cells]
    return round(sum(errs) / len(errs), 3)


def direction_correct(pred: float, measured: float, threshold: float = 0.0) -> bool:
    """Whether predicted change has the same sign as measured change around 1.0."""
    dp = pred - 1.0
    dm = measured - 1.0
    if abs(dm) <= threshold:
        return abs(dp) <= threshold
    return (dp * dm) > 0.0


def parse_step5(root: Path) -> tuple[dict[str, Any], dict[str, Any]]:
    """Parse step5-comparison.tsv into two strictly separate evaluations: CPU ratios and wall ratios."""
    path = root / "research/distillate/results/step5-comparison.tsv"
    raw = read_tsv(path)

    def build_eval(quantity: str, eval_id: str, title: str) -> dict[str, Any]:
        sub = [r for r in raw if r["quantity"] == quantity]
        cells = []
        for r in sub:
            meas = float(r["measured"])
            lo = float(r["lo"])
            hi = float(r["hi"])
            proj = float(r["projector"])
            r4 = float(r["R4"])
            proj_err_pp = round((proj - meas) * 100.0, 3)
            r4_err_pp = round((r4 - meas) * 100.0, 3)
            proj_recorded_flag = r["projector_gain_over_measured"].strip()
            r4_recorded_flag = r["R4_gain_over_measured"].strip()
            proj_wrong_sign = proj_recorded_flag == "wrong sign" or not direction_correct(proj, meas)
            r4_wrong_sign = r4_recorded_flag == "wrong sign" or not direction_correct(r4, meas)
            cells.append(
                {
                    "id": f"{r['release']}-{r['threads']}T-{quantity}",
                    "label": f"{r['release']} · {r['threads']}T",
                    "release": r["release"],
                    "threads": int(r["threads"]),
                    "workers": r["workers"],
                    "quantity": quantity,
                    "measured": meas,
                    "ci95": [lo, hi],
                    "predictions": {
                        "r4": r4,
                        "distillate_projector": proj,
                    },
                    "error_pp": {
                        "r4": r4_err_pp,
                        "distillate_projector": proj_err_pp,
                    },
                    "abs_error_pp": {
                        "r4": round(abs(r4_err_pp), 3),
                        "distillate_projector": round(abs(proj_err_pp), 3),
                    },
                    "direction_ok": {
                        "r4": not r4_wrong_sign,
                        "distillate_projector": not proj_wrong_sign,
                    },
                    "strict_sign_match": {
                        "r4": direction_correct(r4, meas),
                        "distillate_projector": direction_correct(proj, meas),
                    },
                    "recorded_ratio_flag": {
                        "r4": r4_recorded_flag,
                        "distillate_projector": proj_recorded_flag,
                    },
                }
            )
        mae_r4 = ratio_mae_pp(cells, "r4")
        mae_proj = ratio_mae_pp(cells, "distillate_projector")
        reduction_pct = round((1.0 - (mae_proj / mae_r4)) * 100.0, 2) if mae_r4 > 0 else 0.0
        return {
            "id": eval_id,
            "title": title,
            "scope_id": "i9_step5_release_scaling",
            "metric_kind": "ratio_change",
            "quantity": quantity,
            "unit": "pp",
            "validation_class": "frozen_prediction",
            "hindsight_note": STEP5_HINDSIGHT,
            "source": "research/distillate/results/step5-comparison.tsv",
            "models_compared": [
                {"id": "r4", "label": "Old R4", "validation_class": "retrospective_replay", "commit": "9a2ff28f"},
                {
                    "id": "distillate_projector",
                    "label": "Projector",
                    "validation_class": "frozen_prediction",
                    "commit": "ef1670ce",
                },
            ],
            "cells": cells,
            "summary": {
                "n_cells": len(cells),
                "mae_pp": {
                    "r4": mae_r4,
                    "distillate_projector": mae_proj,
                },
                "mae_reduction_pct": reduction_pct,
                "direction_errors": {
                    "r4": [c["label"] for c in cells if not c["direction_ok"]["r4"]],
                    "distillate_projector": [c["label"] for c in cells if not c["direction_ok"]["distillate_projector"]],
                },
                "inside_ci95": {
                    "r4": sum(1 for c in cells if c["ci95"][0] <= c["predictions"]["r4"] <= c["ci95"][1]),
                    "distillate_projector": sum(
                        1 for c in cells if c["ci95"][0] <= c["predictions"]["distillate_projector"] <= c["ci95"][1]
                    ),
                },
            },
        }

    cpu_eval = build_eval(
        "cpu_ratio",
        "step5_i9_cpu_ratio",
        "Frozen CPU-ratio validation (5 matched historical i9 cells)",
    )
    wall_eval = build_eval(
        "wall_ratio",
        "step5_i9_wall_ratio",
        "Frozen wall-ratio validation (same 5 historical i9 cells, separate metric)",
    )
    return cpu_eval, wall_eval


def parse_chronological_five_cell_models(
    root: Path, cpu_eval: dict[str, Any]
) -> dict[str, Any]:
    """Chronological view of comparable model versions on the exact same 5-cell i9 CPU-ratio set."""
    posthoc = read_tsv(root / "research/distillate/results/step5-posthoc-i9-summary.tsv")
    cal_score = read_tsv(root / "research/explorations/model-calibration/results/score.tsv")

    # Canonical cell order from step5-comparison.tsv cpu_ratio
    cell_keys = [(c["release"], c["threads"]) for c in cpu_eval["cells"]]
    measured_map = {(c["release"], c["threads"]): c["measured"] for c in cpu_eval["cells"]}
    posthoc_map = {(r["release"], int(r["threads"])): r for r in posthoc}
    cal_by_variant = {r["variant"]: r for r in cal_score}

    def score_series(
        rev_id: str,
        label: str,
        date: str,
        validation_class: str,
        preds: dict[tuple[str, int], float],
        note: str,
        source: str,
        walk_w10_us: float | None = None,
    ) -> dict[str, Any]:
        errs = [abs(preds[k] - measured_map[k]) * 100.0 for k in cell_keys]
        mae = round(sum(errs) / len(errs), 3)
        lazy_10 = preds[("0.5.1", 10)]
        lazy_20 = preds[("0.5.1", 20)]
        both_lazy_right_sign = lazy_10 > 1.0 and lazy_20 > 1.0
        # For R4 on 0.5.1@10T, 1.0068 is flagged wrong sign / inside 3% floor in step5-comparison.tsv
        wrong_cells = [
            f"{rel} · {th}T"
            for (rel, th) in cell_keys
            if not direction_correct(preds[(rel, th)], measured_map[(rel, th)])
            or (rev_id == "r4_v1" and rel == "0.5.1" and th == 10)
        ]
        return {
            "id": rev_id,
            "label": label,
            "date": date,
            "validation_class": validation_class,
            "mae_pp": mae,
            "lazy_051_right_sign": both_lazy_right_sign,
            "direction_error_count": len(wrong_cells),
            "direction_errors": wrong_cells,
            "predictions": {f"{rel}-{th}T": round(preds[(rel, th)], 4) for (rel, th) in cell_keys},
            "walk_w10_us": walk_w10_us,
            "note": note,
            "source": source,
        }

    series = [
        score_series(
            "r4_v1",
            "Release model v1 (R4 scratch spill)",
            "2026-12-17",
            "retrospective_replay",
            {(c["release"], c["threads"]): c["predictions"]["r4"] for c in cpu_eval["cells"]},
            "Scratch-size spill assumption; 5–8x too optimistic on 0.5.10, misses 0.5.1 CPU rise.",
            "research/performance-model/predictions.tsv",
        ),
        score_series(
            "distillate_frozen",
            "Distillate projector (frozen step 5)",
            "2026-12-18",
            "frozen_prediction",
            {(c["release"], c["threads"]): c["predictions"]["distillate_projector"] for c in cpu_eval["cells"]},
            "Committed at ef1670ce before comparison. W10 walk is the calibration re-trace (frozen i9 prediction: 351.6 µs). Cuts MAE 52% vs R4; still wrong sign on 0.5.1.",
            "research/distillate/results/step5-comparison.tsv",
            walk_w10_us=350.4,
        ),
        score_series(
            "posthoc_l3",
            "Post-hoc: i9 L3 curve (by core count)",
            "2026-12-18",
            "post_hoc_variant",
            {k: float(posthoc_map[k]["l3"]) for k in cell_keys},
            "Turns 0.5.1 10T (1.010) but not 20T (0.975); post-hoc sensitivity only.",
            "research/distillate/results/step5-posthoc-i9-summary.tsv",
        ),
        score_series(
            "posthoc_l3dram",
            "Post-hoc: i9 L3 + DRAM curves",
            "2026-12-18",
            "post_hoc_variant",
            {k: float(posthoc_map[k]["l3dram"]) for k in cell_keys},
            "Right sign on both 0.5.1 cells (1.052, 1.014), but over-prices 10-worker walk by >50% (621 vs 404 µs).",
            "research/distillate/results/step5-posthoc-i9-summary.tsv",
        ),
        score_series(
            "posthoc_l3dram_rate",
            "Post-hoc: rate-matched L3 + DRAM",
            "2026-12-18",
            "post_hoc_variant",
            {k: float(posthoc_map[k]["l3dram-rate"]) for k in cell_keys},
            "Rate-matched core load fixes walk, loses 0.5.1 sign again.",
            "research/distillate/results/step5-posthoc-i9-summary.tsv",
        ),
        score_series(
            "posthoc_l3dram_prefetch",
            "Post-hoc: L3 + DRAM + stream prefetch",
            "2026-12-18",
            "post_hoc_variant",
            {k: float(posthoc_map[k]["l3dram-prefetch"]) for k in cell_keys},
            "Stream prefetch flips 0.5.10 8T (1.002) and misses 0.5.1 sign.",
            "research/distillate/results/step5-posthoc-i9-summary.tsv",
        ),
    ]

    cal_variants = [
        (
            "settle+spill",
            "cal_settle_spill",
            "Calibration: settle + spill (F=0.131)",
            "Fixes 1W/10W walk level (371/374 vs 358/404 µs); 0.5.10 kernel gains vanish, 0.5.1 wrong sign.",
        ),
        (
            "all",
            "cal_all_primary",
            "Calibration: settle + spill + L3 queue (primary)",
            "NOT CALIBRATED: gets 0.5.1 sign (1.088, 1.049) only by over-pricing 10W walk to 651.9 µs (+61%).",
        ),
        (
            "rate+settle+spill",
            "cal_rate_settle_spill",
            "Calibration: settle + spill + rate-matched L3",
            "Walk within 2% (411.1 vs 404.2 µs); 0.5.1 back to wrong sign (0.912, 0.881).",
        ),
    ]
    for vkey, rid, label, note in cal_variants:
        row = cal_by_variant[vkey]
        preds = {
            ("0.5.10", 8): float(row["T8"]),
            ("0.5.10", 10): float(row["T10"]),
            ("0.5.10", 20): float(row["T20"]),
            ("0.5.1", 10): float(row["S10"]),
            ("0.5.1", 20): float(row["S20"]),
        }
        series.append(
            score_series(
                rid,
                label,
                "2026-12-18",
                "calibration_fit",
                preds,
                note,
                "research/explorations/model-calibration/results/score.tsv",
                walk_w10_us=float(row["W10_pred"]),
            )
        )

    return {
        "id": "chronological_five_cell_cpu_ratio",
        "title": "Chronological model revisions on the same 5-cell i9 CPU-ratio set",
        "scope_id": "i9_step5_release_scaling",
        "metric_kind": "ratio_change",
        "unit": "pp",
        "validation_class": "mixed_labelled_per_revision",
        "source": "research/distillate/results/step5-comparison.tsv; research/distillate/results/step5-posthoc-i9-summary.tsv; research/explorations/model-calibration/results/score.tsv",
        "series": series,
    }


def parse_vm_walk(root: Path) -> tuple[dict[str, Any], dict[str, Any]]:
    """Parse frozen VM 233-block settled walk predictions and measurements."""
    pred_rows = read_tsv(root / "research/distillate/results/prediction-vm-walk.tsv")
    walk_rows = read_tsv(root / "research/distillate/results/walktime-vm.tsv")
    wmap = {r["block"]: r for r in walk_rows}
    if len(pred_rows) != len(walk_rows):
        raise ValueError(f"VM walk block count mismatch: {len(pred_rows)} vs {len(walk_rows)}")

    t_ins = [float(r["t_ins_us"]) for r in pred_rows]
    t_mem = [float(r["t_mem_us"]) for r in pred_rows]
    span = [float(r["span_us"]) for r in pred_rows]
    pred = [float(r["prediction_us"]) for r in pred_rows]
    upper = [float(r["upper_us"]) for r in pred_rows]
    mins = [float(wmap[r["block"]]["min_us"]) for r in pred_rows]
    p25s = [float(wmap[r["block"]]["p25_us"]) for r in pred_rows]
    meds = [float(wmap[r["block"]]["median_us"]) for r in pred_rows]
    ratios = [float(wmap[r["block"]]["min_over_prediction"]) for r in pred_rows]

    mae_min = statistics.mean(abs(p - m) for p, m in zip(pred, mins))
    mae_med = statistics.mean(abs(p - m) for p, m in zip(pred, meds))
    in_band = sum(1 for p, u, m in zip(pred, upper, mins) if p <= m <= u)

    b85_p = next(r for r in pred_rows if r["block"] == "85")
    b85_w = wmap["85"]

    projection = {
        "scope_id": "vm_settled_walk_233",
        "blocks": len(pred_rows),
        "core_issue_floor_us": round(statistics.mean(t_ins), 1),
        "memory_replay_us": round(statistics.mean(t_mem), 1),
        "dependent_span_us": round(statistics.mean(span), 1),
        "full_overlap_us": round(statistics.mean(pred), 1),
        "no_overlap_upper_us": round(statistics.mean(upper), 1),
        "measured_min_us": round(statistics.mean(mins), 1),
        "measured_p25_us": round(statistics.mean(p25s), 1),
        "measured_median_us": round(statistics.mean(meds), 1),
        "mae_vs_min_us": round(mae_min, 1),
        "mae_vs_min_exact_us": round(mae_min, 3),
        "mae_vs_median_us": round(mae_med, 1),
        "mean_measured_over_predicted": round(statistics.mean(ratios), 3),
        "phase_aware_measured_over_predicted": 1.028,
        "phase_aware_source": "research/projectors/README.md (compute projector t_phase_sum_us at 4.0 IPC, zero fitted parameters)",
        "phase_aware_validation_class": "post_hoc_variant",
        "phase_aware_note": PHASE_AWARE_NOTE,
        "blocks_inside_overlap_band": in_band,
        "block85": {
            "m": int(b85_p["m"]),
            "records": int(b85_p["records"]),
            "span_us": float(b85_p["span_us"]),
            "t_mem_us": float(b85_p["t_mem_us"]),
            "t_ins_us": float(b85_p["t_ins_us"]),
            "prediction_us": float(b85_p["prediction_us"]),
            "upper_us": float(b85_p["upper_us"]),
            "measured_min_us": float(b85_w["min_us"]),
            "measured_p25_us": float(b85_w["p25_us"]),
            "measured_median_us": float(b85_w["median_us"]),
        },
        "source": "research/distillate/results/prediction-vm-walk.tsv; research/distillate/results/walktime-vm.tsv",
    }

    evaluation = {
        "id": "vm_settled_walk_absolute_us",
        "title": "Frozen VM settled-walk absolute time (233 Open blocks)",
        "scope_id": "vm_settled_walk_233",
        "metric_kind": "absolute_time",
        "unit": "us",
        "validation_class": "frozen_prediction",
        "source": "research/distillate/results/prediction-vm-walk.tsv; research/distillate/results/walktime-vm.tsv",
        "summary": {
            "blocks": len(pred_rows),
            "predicted_mean_us": round(statistics.mean(pred), 2),
            "measured_min_mean_us": round(statistics.mean(mins), 2),
            "measured_median_mean_us": round(statistics.mean(meds), 2),
            "mae_us": round(mae_min, 3),
            "mae_vs_median_us": round(mae_med, 3),
            "mean_ratio_min_over_pred": round(statistics.mean(ratios), 3),
            "phase_aware_ratio": 1.028,
            "phase_aware_validation_class": "post_hoc_variant",
            "blocks_in_overlap_band": in_band,
        },
        "cells": [
            {
                "label": "233 Open blocks · mean",
                "predicted_us": round(statistics.mean(pred), 1),
                "measured_min_us": round(statistics.mean(mins), 1),
                "measured_median_us": round(statistics.mean(meds), 1),
                "mae_us": round(mae_min, 1),
                "ratio": round(statistics.mean(ratios), 3),
                "note": "Every block falls between full-overlap max(t_mem, t_ins) and no-overlap sum; ~65 us fixed per-byte miss.",
            },
            {
                "label": "Block 85 (median m=101,980)",
                "predicted_us": float(b85_p["prediction_us"]),
                "measured_min_us": float(b85_w["min_us"]),
                "measured_median_us": float(b85_w["median_us"]),
                "mae_us": round(abs(float(b85_p["prediction_us"]) - float(b85_w["min_us"])), 1),
                "ratio": float(b85_w["min_over_prediction"]),
                "note": "Post-hoc phase-aware t_phase_sum_us at 3.0 IPC = 326.7 us (measured min / predicted = 0.951).",
            },
        ],
    }
    return projection, evaluation


def parse_i9_score(root: Path) -> dict[str, Any]:
    """Parse research/distillate/results/i9-score.txt (m1 spill, m2 L3 curve, m3 walk)."""
    text = (root / "research/distillate/results/i9-score.txt").read_text(encoding="utf-8")
    sections = re.split(r"^## ", text, flags=re.MULTILINE)
    m1_rows: list[dict[str, Any]] = []
    m2_rows: list[dict[str, Any]] = []
    m3_rows: list[dict[str, Any]] = []

    def parse_table(block: str) -> list[dict[str, str]]:
        lines = [
            ln.strip()
            for ln in block.splitlines()[1:]
            if ln.strip() and not ln.strip().startswith("#") and "\t" in ln
        ]
        if not lines:
            return []
        hdr = lines[0].split("\t")
        return [dict(zip(hdr, ln.split("\t"))) for ln in lines[1:]]

    for sec in sections[1:]:
        if sec.startswith("Measurement 1:"):
            for r in parse_table(sec):
                m1_rows.append(
                    {
                        "build": r["build"],
                        "tag": r["tag"],
                        "workers": int(r["n"]),
                        "llc_misses": int(r["llc"]),
                        "spill_measured": int(r["spill"]),
                        "spill_predicted": int(r["predicted_fills"]),
                        "spill_over_pred": None if r["spill/pred"] == "nan" else float(r["spill/pred"]),
                        "us_decode": float(r["us_decode"]),
                        "pred_t_max_us": float(r["pred_t_max"]),
                        "ipc": float(r["ipc"]),
                    }
                )
        elif sec.startswith("Measurement 2:"):
            for r in parse_table(sec):
                if r["build"] == "default" and r["size_KiB"] in ("2048", "65536"):
                    m2_rows.append(
                        {
                            "busy_cores": int(r["k"]),
                            "clock_ghz": float(r["clock_GHz"]),
                            "size_kib": int(r["size_KiB"]),
                            "ns_median": float(r["ns_median"]),
                            "cycles_median": float(r["cycles_median"]),
                        }
                    )
        elif sec.startswith("Measurement 3:"):
            for r in parse_table(sec):
                m3_rows.append(
                    {
                        "build": r["build"],
                        "workers": int(r["workers"]),
                        "blocks": int(r["blocks"]),
                        "measured_mean_us": float(r["measured_mean"]),
                        "predicted_mean_us": float(r["pred_mean"]),
                        "ratio": float(r["ratio"]),
                        "mae_mean_gap_us": round(abs(float(r["measured_mean"]) - float(r["pred_mean"])), 1),
                        "in_band": r["in_band"],
                        "slope_ns_row": float(r["slope_ns_row"]),
                        "pred_slope_ns_row": float(r["pred_slope"]),
                        "corr": float(r["corr"]),
                        "secondary_ratio": float(r["secondary_ratio"]),
                    }
                )
    return {
        "source": "research/distillate/results/i9-score.txt",
        "bundle": "distillate-i9/run-20261218T105848Z.tar.gz",
        "bundle_sha256": "b0d5f0f30f8dd99289aa3150d33950b0102e5fcbaf6e26dad0ada2fcba51d40e",
        "predictions_commit": "05c92d65",
        "m1_spill": m1_rows,
        "m2_l3_curve": m2_rows,
        "m3_walk": m3_rows,
    }


def parse_walk_block85_combine(root: Path) -> dict[str, Any]:
    """Parse research/explorations/core-projector/combine/walk-block85.txt."""
    path = root / "research/explorations/core-projector/combine/walk-block85.txt"
    text = path.read_text(encoding="utf-8")
    models: dict[str, dict[str, Any]] = {}
    current_key: str | None = None
    header: list[str] = []

    for line in text.splitlines():
        s = line.strip()
        if not s:
            continue
        if s.startswith("### core model "):
            m = re.match(r"### core model (\S+)\s*\(([^)]+)\)", s)
            if m:
                current_key = m.group(1)
                models[current_key] = {
                    "model": current_key,
                    "dispatch": m.group(2),
                    "clock_ghz": 3.5,
                    "stages": [],
                }
            header = []
        elif s.startswith("#") or current_key is None:
            continue
        elif s.startswith("stage\t"):
            header = s.split("\t")
        elif header:
            row = dict(zip(header, s.split("\t")))
            entry = {
                "stage": row["stage"],
                "iters": int(row["iters"]),
                "core_cyc_iter": float(row["core_cyc_iter"]),
                "core_us": float(row["core_us"]),
                "mem_us": float(row["mem_us"]),
                "miss_penalty_us": float(row["stall_us"]),
                "overlap_us": float(row["overlap_us"]),
                "serial_us": float(row["serial_us"]),
                "mem_cyc_iter": float(row["mem_cyc_iter"]),
                "dominant": row["dominant"],
            }
            if entry["stage"] == "all":
                models[current_key]["all"] = entry
            else:
                models[current_key]["stages"].append(entry)

    return {
        "scope_id": "block85_combined_projector",
        "validation_class": "retrospective_replay",
        "validation_note": (
            "Post hoc: the observed walk timings (walktime-vm.tsv) predate this projection "
            "(docs/journal/2026-12-19-core-projector.md, Combining with memory)."
        ),
        "source": "research/explorations/core-projector/combine/walk-block85.txt",
        "definitions": {
            "core_us": "Core issue/execution projection assuming all loads hit L1 (core cycles at 3.5 GHz).",
            "mem_us": "Memory replay estimate from latency projector (cache levels + fill-buffer replay).",
            "miss_penalty_us": "Replay minus all-L1 replay (stall_us); not a directly measured PMU stall.",
            "overlap_us": "Full-overlap projection: max(core_us, mem_us).",
            "serial_us": "Core plus miss penalty: core_us + miss_penalty_us (named projection, not a universal confidence bound).",
        },
        "models": models,
    }


def parse_core_calibration_and_hazards(root: Path) -> dict[str, Any]:
    """Parse 1T core calibration, stage loop bottlenecks, static hazard audit, and OOS scores."""
    cal_path = root / "research/explorations/core-projector/calibration/i9-1t-default.txt"
    cal_lines = cal_path.read_text(encoding="utf-8").splitlines()
    table_lines = [ln for ln in cal_lines if ln.strip() and not ln.startswith("#")]
    hdr = table_lines[0].split("\t")
    stages = []
    bottlenecks: dict[str, list[str]] = {}
    for ln in cal_lines:
        if ln.startswith("# ") and ":" in ln:
            st, rest = ln[2:].split(":", 1)
            bottlenecks[st.strip()] = [p.strip() for p in rest.split(";") if p.strip()]
    for ln in table_lines[1:]:
        r = dict(zip(hdr, ln.split("\t")))
        st = r["stage"]
        b_list = bottlenecks.get(st, [])
        # Extract the bracketed bottleneck mechanism from the first hot loop
        primary_mech = None
        if b_list:
            m = re.search(r"\[([^\]]+)\]", b_list[0])
            primary_mech = m.group(1) if m else b_list[0]
        stages.append(
            {
                "stage": st,
                "label": STAGE_LABELS.get(st, st),
                "i9_cyc_per_b": float(r["i9_cyc/B"]),
                "core_cyc_per_b": float(r["core_cyc/B"]),
                "ratio": float(r["ratio"]),
                "insn_coverage": float(r["coverage"]),
                "i9_ipc": float(r["i9_IPC"]),
                "core_ipc": float(r["core_IPC"]),
                "i9_bad_spec_pct": float(r["i9_bad_spec%"]),
                "i9_backend_pct": float(r["i9_backend%"]),
                "modelled_primary_bottleneck": primary_mech,
                "hot_loops": b_list[:3],
            }
        )

    # Parse static assembly hazard audit
    audit_path = root / "research/explorations/core-projector/audit-47b4dd2d91.md"
    hazards = []
    for ln in audit_path.read_text(encoding="utf-8").splitlines():
        if not ln.startswith("|") or ln.startswith("| stage") or ln.startswith("|---"):
            continue
        cols = [c.strip().strip("`") for c in ln.strip("|").split("|")]
        if len(cols) >= 11:
            hazards.append(
                {
                    "stage": cols[0],
                    "function": cols[1],
                    "loops": int(cols[2]),
                    "func_rsp_refs": int(cols[3]),
                    "loop_rsp_ld": int(cols[4]),
                    "loop_rsp_st": int(cols[5]),
                    "loop_calls": int(cols[6]),
                    "partial_fwd": int(cols[7]),
                    "reload_cross": int(cols[8]),
                    "reload_same": int(cols[9]),
                    "possible_partial": int(cols[10]),
                    "is_modelled_hazard": True,
                }
            )

    # Parse frozen OOS scores from SCORE.md
    oos_path = root / "research/explorations/core-projector/oos/SCORE.md"
    oos_rows = []
    cur_kernel = ""
    for ln in oos_path.read_text(encoding="utf-8").splitlines():
        if not ln.startswith("|") or ln.startswith("| kernel") or ln.startswith("|---"):
            continue
        cols = [c.strip() for c in ln.strip("|").split("|")]
        if len(cols) >= 7:
            if cols[0]:
                cur_kernel = cols[0]
            oos_rows.append(
                {
                    "kernel": cur_kernel,
                    "arm": cols[1],
                    "pred_emeraldrapids": float(cols[2]),
                    "class_emeraldrapids": int(cols[3]),
                    "pred_skylake": float(cols[4]),
                    "class_skylake": int(cols[5]),
                    "measured": float(cols[6]),
                }
            )

    return {
        "calibration_1t": {
            "scope_id": "i9_v0533_1t_stage_counters",
            "source": "research/explorations/core-projector/calibration/i9-1t-default.txt",
            "note": "Modelled core loop bottlenecks are static/Callgrind-profiled mechanisms; i9_backend% and i9_bad_spec% are measured PMU slots.",
            "stages": stages,
        },
        "static_hazards": {
            "scope_id": "static_asm_audit_47b4dd2d91",
            "source": "research/explorations/core-projector/audit-47b4dd2d91.md",
            "note": "Static binary loop hazards (no branch profile weighting); not measured PMU stall counts.",
            "rows": hazards,
        },
        "oos_ranking": {
            "scope_id": "vm_emeraldrapids_oos_core_projector",
            "validation_class": "frozen_prediction",
            "source": "research/explorations/core-projector/oos/SCORE.md",
            "freeze_commit": "9b10511",
            "verdict": "2/2 misses for host-matched emeraldrapids model; unscored skylake model matched MTF class order (Spearman +0.76) but not Huffman's (+0.07).",
            "rows": oos_rows,
        },
    }


def parse_machine_observations(root: Path) -> dict[str, Any]:
    """Parse v0.5.33 i9 PMU top-down slots and station accounting residuals."""
    sc_doc = json.loads((root / "research/cost-map/results/i9-stage-counters.json").read_text(encoding="utf-8"))
    prices_doc = json.loads((root / "research/cost-map/results/i9-prices.json").read_text(encoding="utf-8"))

    topdown_modes: dict[str, Any] = {}
    for mode, stage_order in [
        ("10t_stream", STREAM_PRIMARY_STAGES),
        ("10t_direct", DIRECT_PRIMARY_STAGES),
        ("1t", [s for s in DIRECT_PRIMARY_STAGES if s != "magic_scan"]),
    ]:
        mdata = sc_doc["builds"]["default"][mode]
        role_all = mdata["roles"]["all"]["stages"]
        rows = []
        for st in stage_order:
            if st not in role_all:
                continue
            v = role_all[st]
            rows.append(
                {
                    "stage": st,
                    "label": STAGE_LABELS.get(st, st),
                    "wall_ms_med": round(float(v["wall_ms_med"]), 2),
                    "retiring_pct": round(float(v["retiring_pct"]), 1),
                    "fe_bound_pct": round(float(v["fe_bound_pct"]), 1),
                    "be_bound_pct": round(float(v["be_bound_pct"]), 1),
                    "bad_spec_pct": round(float(v["bad_spec_pct"]), 1),
                    "ipc": round(float(v["ipc"]), 2),
                    "br_miss_rate_pct": round(float(v["br_miss_rate_pct"]), 2),
                    "cycle_share_pct": round(float(v["cycle_share_pct"]), 1),
                }
            )
        topdown_modes[mode] = {
            "mode": mode,
            "overall": mdata["overall"],
            "unit": "pmu_slot_pct",
            "scope_id": TOPDOWN_SCOPES[mode],
            "note": "Measured Intel Comet Lake top-down CPU slots (SMT-corrected), not wall-clock fractions.",
            "stages": rows,
        }

    # Station accounting for 10t_stream (0.5.33, i9, Wikidata x4, 8 workers)
    st_stream = prices_doc["stage_counters_i9"]["default"]["10t_stream"]
    roles = st_stream["roles"]
    w_stages = roles["worker"]["stages_ms_med"]
    w_threads = int(roles["worker"]["threads"])
    w_other_total = float(w_stages.get("other_overhead", 0.0))
    w_total = sum(float(v) for v in w_stages.values())
    w_timed_total = w_total - w_other_total
    w_timed_per = w_timed_total / w_threads
    w_other_per = w_other_total / w_threads
    w_span_per = w_total / w_threads
    w_timed_pct = (w_timed_total / w_total) * 100.0 if w_total > 0 else 0.0

    s_stages = roles["scanner"]["stages_ms_med"]
    s_other = float(s_stages.get("other_overhead", 0.0))
    s_total = sum(float(v) for v in s_stages.values())
    s_timed = s_total - s_other

    f_total = sum(float(v) for v in roles["feeder"]["stages_ms_med"].values())
    r_total = sum(float(v) for v in roles["reader"]["stages_ms_med"].values())

    station_accounting = {
        "scope_id": "i9_v0533_10t_stream_stage_counters",
        "source": "research/cost-map/results/i9-prices.json (stage_counters_i9.default.10t_stream.roles)",
        "wall_ms_med": round(float(st_stream["wall_ms_x4"]["median"]), 2),
        "wall_ms_ci": [round(float(st_stream["wall_ms_x4"]["lo"]), 2), round(float(st_stream["wall_ms_x4"]["hi"]), 2)],
        "workers_count": w_threads,
        "worker_timed_stages_ms": round(w_timed_per, 2),
        "worker_other_overhead_residual_ms": round(w_other_per, 2),
        "worker_mean_span_ms": round(w_span_per, 2),
        "worker_timed_share_pct": round(w_timed_pct, 1),
        "scanner_timed_ms": round(s_timed, 2),
        "scanner_other_overhead_ms": round(s_other, 2),
        "scanner_service_ms": round(s_total, 2),
        "feeder_thread_ms": round(f_total, 2),
        "reader_delivery_ms": round(r_total, 2),
        "binding_station": "Scanner",
        "residual_is_accounting_only": True,
        "explanation": (
            "Per-worker station accounting residual (other_overhead = total worker span minus timed stages). "
            "Historical analysis attributes this ~39.85 ms residual to waiting on the serial scanner; "
            "it is an accounting residual, not a directly measured memory stall or PMU slot category."
        ),
    }

    return {
        "source_metadata": sc_doc["source"],
        "topdown_slots": {
            "scope_id": "i9_v0533_10t_stream_stage_counters",
            "default_mode": "10t_stream",
            "modes": topdown_modes,
        },
        "station_accounting": station_accounting,
    }


def parse_resource_counts(root: Path, i9_score: dict[str, Any]) -> dict[str, Any]:
    """Parse trace coverage, footprint, Cachegrind validation, cost-map counts, and count-calibration audit."""
    checks = read_tsv(root / "research/distillate/checks.tsv")
    exact_blocks = sum(1 for r in checks if r.get("byte_exact") == "true")
    total_blocks = len(checks)

    fp233 = read_tsv(root / "research/distillate/results/footprint-233.tsv")
    fp_all = [r for r in fp233 if r["stage"] == "ALL"]
    fp_by_stage: dict[str, list[dict[str, str]]] = {}
    for r in fp233:
        fp_by_stage.setdefault(r["stage"], []).append(r)

    stage_summary = []
    for st in ("chase", "spell", "long", "settle", "evac", "ALL"):
        rows = fp_by_stage.get(st, [])
        if not rows:
            continue
        kibs = [float(r["KiB"]) for r in rows]
        m32 = [float(r["miss@32KiB"]) * 100.0 for r in rows]
        m256 = [float(r["miss@256KiB"]) * 100.0 for r in rows]
        stage_summary.append(
            {
                "stage": st,
                "blocks": len(rows),
                "kib_mean": round(statistics.mean(kibs), 1),
                "kib_min": round(min(kibs), 1),
                "kib_max": round(max(kibs), 1),
                "miss_32kib_pct": round(statistics.mean(m32), 2),
                "miss_256kib_pct": round(statistics.mean(m256), 2),
            }
        )

    # Parse block 85 regions from bottom of footprint-block85.tsv
    b85_text = (root / "research/distillate/results/footprint-block85.tsv").read_text(encoding="utf-8")
    b85_regions = []
    in_regions = False
    for ln in b85_text.splitlines():
        s = ln.strip()
        if s.startswith("region\t"):
            in_regions = True
            continue
        if in_regions and s:
            parts = s.split("\t")
            b85_regions.append(
                {
                    "region": parts[0],
                    "lines": int(parts[1]),
                    "kib": float(parts[2]),
                    "line_accesses": int(parts[3]),
                }
            )

    val_rows = read_tsv(root / "research/distillate/results/validation-block85.tsv")
    prices_doc = json.loads((root / "research/cost-map/results/i9-prices.json").read_text(encoding="utf-8"))

    # Parse count-calibration audit
    cc_text = (root / "docs/journal/2026-12-29-count-calibration/results.txt").read_text(encoding="utf-8")
    m_long = re.search(r"probed sealed edited, blocks changed at edit\s+(\d+)\s+(\d+)\s+(\d+)\s+(\d+)", cc_text)
    m_evac = re.search(r"EVAC merged actual missing\s+(\d+)\s+(\d+)\s+(\d+)", cc_text)
    count_audit = {}
    if m_long:
        probed, sealed, edited, blk_chg = map(int, m_long.groups())
        count_audit["long_visits"] = {
            "historical_probe": probed,
            "sealed_original": sealed,
            "post_edit_kernel": edited,
            "missed_by_old_probe": sealed - probed,
            "blocks_changed_at_edit": blk_chg,
        }
    if m_evac:
        merged, actual, missing = map(int, m_evac.groups())
        count_audit["evac_store_records"] = {
            "hypothetical_merged": merged,
            "actual_recorded_trace": actual,
            "lost_if_merged": missing,
            "already_in_recorded_trace": True,
        }

    return {
        "trace_coverage": {
            "open_blocks_exact": exact_blocks,
            "open_blocks_total": total_blocks,
            "all_byte_exact": exact_blocks == total_blocks and total_blocks > 0,
            "whole_walk_footprint_kib_mean": round(statistics.mean(float(r["KiB"]) for r in fp_all), 1),
            "whole_walk_footprint_kib_range": [
                round(min(float(r["KiB"]) for r in fp_all), 1),
                round(max(float(r["KiB"]) for r in fp_all), 1),
            ],
            "source": "research/distillate/checks.tsv; research/distillate/results/footprint-233.tsv",
        },
        "footprint_by_stage_233": stage_summary,
        "footprint_block85_regions": b85_regions,
        "cachegrind_validation": {
            "source": "research/distillate/results/validation-block85.tsv",
            "checks": [
                {
                    "group": r["check"],
                    "quantity": r["quantity"],
                    "reference": int(r["reference"]),
                    "projector": int(r["projector"]),
                    "difference": r["difference"],
                }
                for r in val_rows
            ],
        },
        "i9_spill_confirmation": [r for r in i9_score["m1_spill"] if r["build"] == "default"],
        "cost_map_counts_x1": prices_doc["counts_x1"],
        "count_calibration_audit": count_audit,
    }


def parse_count_calibration_eval(root: Path) -> dict[str, Any]:
    """Parse disjoint held-out timing observations from docs/journal/2026-12-29-count-calibration/results.txt."""
    text = (root / "docs/journal/2026-12-29-count-calibration/results.txt").read_text(encoding="utf-8")
    disjoint_rows = []
    in_disjoint = False
    for ln in text.splitlines():
        s = ln.strip()
        if s.startswith("disjoint w00-05 to w06-11:"):
            in_disjoint = True
            continue
        if in_disjoint:
            if not s:
                break
            parts = s.split()
            if len(parts) >= 7:
                disjoint_rows.append(
                    {
                        "model": parts[0],
                        "rmse_old_us": float(parts[1]),
                        "rmse_frozen_us": float(parts[2]),
                        "rmse_refit_us": float(parts[3]),
                        "delta_rmse_ns": float(parts[4]),
                        "delta_mae_ns": float(parts[5]),
                        "rmse_win": int(parts[6]) == 1,
                    }
                )
    return {
        "id": "count_calibration_disjoint_holdout",
        "title": "Disjoint held-out count calibration (w00–05 → w06–11, 115 strict hold blocks)",
        "scope_id": "wikidata_count_calibration_holdout",
        "metric_kind": "absolute_time",
        "unit": "us",
        "validation_class": "held_out_evaluation",
        "source": "docs/journal/2026-12-29-count-calibration/results.txt",
        "summary": {
            "train_windows": "w00–w05",
            "hold_windows": "w06–w11",
            "strict_hold_blocks": 115,
            "decision": "Correct the work description (+341 missed long visits); keep published prices unchanged because held-out RMSE shifts are nanosecond-scale and flip sign across targets.",
        },
        "cells": disjoint_rows,
    }


def parse_oracle_receipt(root: Path, ref: str) -> dict[str, Any]:
    """Read frontier/model/receipt.json and compute paired contrasts & live freshness via model_pressure.py."""
    sys.path.insert(0, str(root / "frontier/tools"))
    import frontier as frontier_mod  # noqa: E402
    import model_pressure as mp  # noqa: E402

    receipt_path = root / "frontier/model/receipt.json"
    receipt = json.loads(receipt_path.read_text(encoding="utf-8"))
    cell = receipt["cells"][0]
    rows_path = root / cell["rows"]
    rows = [json.loads(ln) for ln in rows_path.read_text(encoding="utf-8").splitlines() if ln.strip()]
    rep = mp.contrasts(rows, cell["parts"])
    direct, pairs = mp.opportunities(rep)

    # Compute live freshness against ref using model_pressure.snapshot
    def fp_at(r: str) -> str | None:
        return frontier_mod.performance_input_fingerprint(r).get("full_sha256")

    def changed_paths() -> list[str] | None:
        rc, out = _git(root, "diff", "--name-only", receipt["baseline"], ref, "--", *frontier_mod.PERFORMANCE_INPUT_PATHS)
        return None if rc != 0 else [p for p in out.splitlines() if p.strip()]

    cur_fp = fp_at(ref)
    state, reason = mp.snapshot(receipt, cur_fp, fp_at, changed_paths)

    singles_out = []
    for part in cell["parts"]:
        mean, lo, hi = rep["singles"][part]
        singles_out.append(
            {
                "part": part,
                "log_saving": round(mean, 4),
                "ci95_log": [round(lo, 4), round(hi, 4)],
                "approx_pct_saving": round((1.0 - math.exp(-mean)) * 100.0, 2),
                "supported_direct": part in direct,
            }
        )
    pairs_out = []
    for (p, q), vals in sorted(pairs.items()):
        i_m, i_lo, i_hi = vals["interaction"]
        j_m, j_lo, j_hi = vals["joint"]
        pairs_out.append(
            {
                "pair": f"{p}×{q}",
                "interaction_log": round(i_m, 4),
                "interaction_ci95": [round(i_lo, 4), round(i_hi, 4)],
                "joint_log_saving": round(j_m, 4),
                "joint_ci95": [round(j_lo, 4), round(j_hi, 4)],
                "joint_approx_pct": round((1.0 - math.exp(-j_m)) * 100.0, 1),
            }
        )

    return {
        "scope_id": "i9_v0524_ideal_parts_oracle",
        "source": "frontier/model/receipt.json; frontier/model/2026-12-08-wikidata-x4-10T-unpinned-i9-scmrd.jsonl",
        "baseline_commit": receipt["baseline"],
        "baseline_fingerprint": receipt["fingerprint"],
        "carried": receipt.get("carried", []),
        "live_state": state,
        "live_reason": reason,
        "current_fingerprint": cur_fp,
        "rounds": rep["rounds"],
        "cell_label": cell["label"],
        "attestations": {
            "oracle_checks": cell["oracle_checks"],
            "paired_controls": cell["paired_controls"],
            "cache_controls": cell["cache_controls"],
        },
        "distinction_note": (
            "Ideal-parts oracle contrasts measure counterfactual room when a stage is replaced by a warm oracle "
            "(opportunity only). They are never a predicted implementation cost or a measured production speedup."
        ),
        "singles": singles_out,
        "complementary_pairs": pairs_out,
    }


def evaluate_price_provenance(root: Path, ref: str, ref_commit: str) -> dict[str, Any]:
    """Run research/cost-map/plan.py provenance_report against ref and classify every entry."""
    sys.path.insert(0, str(root / "research/cost-map"))
    import plan as cost_plan  # noqa: E402

    import release_account  # noqa: E402

    prov_doc = json.loads((root / "research/cost-map/price-provenance.json").read_text(encoding="utf-8"))

    raw_rows = cost_plan.provenance_report(ref, root)
    migration = {}
    try:
        account = release_account.Account(ref, root)
        migration = cost_plan.migration_report(account, raw_rows)
        pricing = {"status": "measured_aggregate", **account.identity, "reported_errors": account.replay(),
                   "untimed_operations": account.census,
                   "fixed_mix_slot_scenario": release_account.screen(account),
                   "frozen_unscored": account.frozen["cells"]}
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        pricing = {"status": "unavailable", "reason": str(exc)}
        # The audit of the earlier prices still holds for the release it was made at, and is shown with that one.
        try:
            migration = cost_plan.migration_report(release_account.Account(release_account.COMMIT, root), raw_rows)
        except (OSError, ValueError, subprocess.CalledProcessError):
            pass
    entries = []
    counts = {"current": 0, "stale": 0, "provisional": 0, "invalidated": 0, "unknown": 0}
    registered_counts = {"current": 0, "stale": 0, "provisional": 0}

    for r in raw_rows:
        reg = r["status"]
        live = r["state"]
        if reg in registered_counts:
            registered_counts[reg] += 1
        if live == "INVALIDATED":
            eff = "invalidated"
        elif live == "UNKNOWN":
            eff = "unknown"
        else:
            eff = reg  # current, stale, or provisional
        counts[eff] += 1
        entries.append(
            {
                "price": r["price"],
                "stages": r.get("stages", []),
                "registered_status": reg,
                "migration": migration.get(r["price"]),
                "live_state": live,
                "effective_status": eff,
                "measured_at": r["measured_at"],
                "valid_at": r["valid_at"],
                "changed": r.get("changed", []),
                "source": r["source"],
                "note": r.get("note"),
            }
        )

    return {
        "schema": prov_doc.get("schema"),
        "profile_release": prov_doc["release"],
        "predictive_account": pricing,
        "profile_commit": prov_doc["release_commit"],
        "rule": prov_doc["rule"],
        "target_ref": ref,
        "target_commit": ref_commit,
        "registered_counts": registered_counts,
        "effective_counts": counts,
        "entries": entries,
    }


def build_missing_coverage(
    current_version: str,
    prov: dict[str, Any],
    oracle: dict[str, Any],
    release_prices: dict[str, Any],
) -> list[dict[str, Any]]:
    """Explicitly surface unpriced, unmeasured, or unnamed-residual gaps (never represented as zero)."""
    gaps: list[dict[str, Any]] = []
    unusable = prov["effective_counts"]["invalidated"] + prov["effective_counts"]["unknown"]
    if prov.get("predictive_account", {}).get("status") == "measured_aggregate":
        gaps.append({
            "id": "large_fallback_unpriced",
            "scope": f"v{current_version} default, Wikidata c02",
            "missing_item": "Large fallback inversion, repeated front work and parallel join cost",
            "status": "unpriced",
            "reason": "The untimed census found 9,899,663 large Segmented rows on c02 and none on x1 or x4. "
                      "A fallback cost per total output byte extrapolates outside calibration.",
            "source": "research/cost-map/demand/census.json",
        })
        gaps.append({
            "id": "marginal_operations_unpriced",
            "scope": f"v{current_version} default i9-10900K",
            "missing_item": "Marginal operation prices",
            "status": "unpriced",
            "reason": "Stage averages cannot isolate bands, LONG visits, contended first touches or scheduling tails.",
            "source": "research/cost-map/release_account.py",
        })
    elif prov["profile_release"] != current_version or unusable > 0:
        gaps.append(
            {
                "id": "current_release_unpriced",
                "scope": f"v{current_version} ({prov['target_commit'][:8]})",
                "missing_item": f"Marginal operation prices for v{current_version}",
                "status": "unpriced",
                "reason": (
                    f"Legacy cost-map register is v{prov['profile_release']} "
                    f"({prov['profile_commit'][:8]}); {prov['effective_counts']['invalidated']} of "
                    f"{len(prov['entries'])} registered prices are INVALIDATED against {prov['target_ref']} "
                    f"and {prov['effective_counts']['unknown']} could not be checked."
                ),
                "source": "research/cost-map/price-provenance.json",
            }
        )
    if oracle["live_state"] != "current":
        gaps.append(
            {
                "id": "oracle_matrix_stale",
                "scope": f"v{current_version} ideal-parts oracle matrix",
                "missing_item": "Current-baseline ideal-parts oracle screen",
                "status": "unmeasured",
                "reason": (
                    f"Latest validated receipt is v0.5.24 ({oracle['baseline_commit'][:8]}); "
                    f"status is '{oracle['live_state']}' ({oracle['live_reason']})."
                ),
                "source": "frontier/model/receipt.json",
            }
        )
    gaps.append(
        {
            "id": "wiring_i9_stage_price",
            "scope": "i9-10900K · historical wiring (0.5.35)",
            "missing_item": "0.5.35 branchless wiring and marginal band cost",
            "status": "unmeasured",
            "reason": "The 0.5.35 estimate and VM band price cannot price a marginal band. The 0.5.42 stage is measured in aggregate.",
            "source": "research/cost-map/results/release-prices.json",
        }
    )
    ft = release_prices.get("first_touch_matched", {})
    res_cpu = ft.get("unnamed_residual", {}).get("cpu_ms")
    gaps.append(
        {
            "id": "first_touch_unnamed_residual",
            "scope": "i9-10900K · historical 0.5.35 fresh output first-touch",
            "missing_item": f"Kernel attribution for {res_cpu} ms-CPU residual & unmeasured arms",
            "status": "unnamed_residual",
            "reason": (
                "Kernel profile blocked by kptr_restrict=1; unmeasured items: "
                + ", ".join(ft.get("not_measured", []))
                + "."
            ),
            "source": "research/cost-map/results/release-prices.json",
        }
    )
    gaps.append(
        {
            "id": "lazy_kernel_l3_request_rate",
            "scope": "i9-10900K · 8–10 lazy workers (0.5.1) & probe loaders",
            "missing_item": "Hardware llc_ref/s and L3 stall exposure per kernel",
            "status": "unmeasured",
            "reason": (
                "model-calibration proved no single L3 latency curve fits both Open walk (<=23% exposed) "
                "and lazy kernel (>=52–72% exposed) without measured per-kernel L3 request rate and stall exposure."
            ),
            "source": "research/explorations/model-calibration/README.md",
        }
    )
    gaps.append(
        {
            "id": "stream_6w_per_thread_prices",
            "scope": "i9-10900K · BzReader::parallel(10) at 6 workers (0.5.35)",
            "missing_item": "Per-stage counter prices at 6 streaming workers",
            "status": "unmeasured",
            "reason": "0.5.35 recalibrated worker count (8 → 6), but stage counters were measured at 8 workers on v0.5.33.",
            "source": "research/cost-map/README.md",
        }
    )
    return gaps


def build_historical_snapshots(
    current_version: str,
    ref_commit: str,
    prov: dict[str, Any],
    oracle: dict[str, Any],
) -> list[dict[str, Any]]:
    """Navigable inventory of historical model & calibration snapshots."""
    # An entry whose pin git cannot resolve (a shallow clone) is unknown, never current.
    if prov["effective_counts"]["invalidated"] > 0:
        head_status = "unpriced"
    elif prov["effective_counts"]["unknown"] > 0:
        head_status = "unknown"
    else:
        head_status = "current"
    ref_date = _git(ROOT, "show", "-s", "--format=%cs", ref_commit)[1] or "unknown"
    return [
        {
            "id": "head_current",
            "label": f"v{current_version} (HEAD)",
            "date": ref_date,
            "commit": ref_commit[:8],
            "status": head_status,
            "scope": f"Legacy price register against v{current_version}",
            "summary": (
                f"{prov['effective_counts']['invalidated']}/{len(prov['entries'])} registered prices invalidated, "
                f"{prov['effective_counts']['unknown']} unverifiable; "
                f"oracle receipt {oracle['live_state']}. Rebuilding documentation does not recalibrate prices."
            ),
            "artifacts": ["Cargo.toml", "research/cost-map/price-provenance.json", "frontier/model/receipt.json"],
        },
        {
            "id": "count_cal_20261229",
            "label": "29 Dec · Count calibration",
            "date": "2026-12-29",
            "commit": "count-cal",
            "status": "archived",
            "scope": "233 Open blocks (disjoint w00–05 → w06–11 holdout)",
            "summary": "Found 341 missed long visits; corrected counts, kept published prices (held-out RMSE shift +3.2 ns at 1W, −1.0 ns at 10W).",
            "artifacts": [
                "docs/journal/2026-12-29-count-calibration/README.md",
                "docs/journal/2026-12-29-count-calibration/results.txt",
            ],
        },
        {
            "id": "cost_map_0535",
            "label": "v0.5.35 · Cost-map profile",
            "date": "2026-12-23",
            "commit": prov["profile_commit"][:8],
            "status": "invalidated_on_head" if head_status == "unpriced" else head_status,
            "scope": "i9-10900K · Wikidata ×4 · default build",
            "summary": (
                f"Registered profile: {prov['registered_counts']['current']} current, "
                f"{prov['registered_counts']['stale']} stale, {prov['registered_counts']['provisional']} provisional "
                "(adds 0.5.35 call-only anchor, par_fused stages, 8.685 ns 1T long-visit, first-touch parts)."
            ),
            "artifacts": [
                "research/cost-map/results/release-prices.json",
                "research/cost-map/price-provenance.json",
            ],
        },
        {
            "id": "stage_counters_0533",
            "label": "v0.5.33 · i9 stage counters",
            "date": "2026-12-19",
            "commit": "3271d52f",
            "status": "archived",
            "scope": "i9-10900K · Wikidata ×4 · 1T, 10T direct, 10T stream",
            "summary": "Physical PMU top-down slots & station accounting (8 workers 73.0% timed stages, 39.85 ms residual, scanner-bound at 147.4 ms).",
            "artifacts": [
                "research/cost-map/results/i9-stage-counters.json",
                "research/cost-map/results/i9-prices.json",
                "research/cost-map/results/i9-floors.json",
            ],
        },
        {
            "id": "core_projector_20261219",
            "label": "19 Dec · Core + combine projector",
            "date": "2026-12-19",
            "commit": "9b10511",
            "status": "archived",
            "scope": "Block 85 walk combine + 1T stage calibration + Emerald Rapids OOS",
            "summary": "Block 85 Skylake combine: core 282.9 us, mem 254.0 us, miss penalty 99.1 us, serial 381.9 us; OOS host-matched emeraldrapids missed 2/2.",
            "artifacts": [
                "research/explorations/core-projector/combine/walk-block85.txt",
                "research/explorations/core-projector/calibration/i9-1t-default.txt",
                "research/explorations/core-projector/oos/SCORE.md",
            ],
        },
        {
            "id": "distillate_20261218",
            "label": "18 Dec · Distillate & step 5",
            "date": "2026-12-18",
            "commit": "ef1670ce",
            "status": "archived",
            "scope": "233 Open blocks (9a5bb2f5) + 5 matched i9 historical cells",
            "summary": "Byte-exact 233/233 walk distillate; frozen step-5 CPU-ratio MAE 14.876 pp vs R4 30.854 pp (−52%); m1 confirmed LRU spill 0.98–1.25x.",
            "artifacts": [
                "research/distillate/results/step5-comparison.tsv",
                "research/distillate/results/prediction-vm-walk.tsv",
                "research/distillate/results/i9-score.txt",
            ],
        },
        {
            "id": "oracle_0524",
            "label": "v0.5.24 · Ideal-parts oracle",
            "date": "2026-12-08",
            "commit": oracle["baseline_commit"][:8],
            "status": oracle["live_state"],
            "scope": "i9-10900K · Wikidata ×4 · 10T unpinned (8 lazy workers, 12 rounds)",
            "summary": "Paired oracle screen (S, C, M, R, D): direct room on S/C/M/D, complementary interaction C×S (I=−0.266) and M×S (I=−0.079). Opportunity only.",
            "artifacts": [
                "frontier/model/receipt.json",
                "frontier/model/2026-12-08-wikidata-x4-10T-unpinned-i9-scmrd.jsonl",
            ],
        },
    ]


def build_source_lineage() -> list[dict[str, str]]:
    """Explicitly document which versioned file and command feeds each rendered field."""
    return [
        {
            "section": "Latest measured release",
            "field": "Counted work, stage times and prices, held-out predictions, method check, by release and route",
            "source_path": "research/cost-map/calibrations/v*/{ledger,calibration,validation}.json",
            "command": "just recalibrate-ledger TAG; just bench-recalibrate-model-i9 …; just recalibrate-publish BUNDLE EVIDENCE",
        },
        {
            "section": "A · Forecast accuracy (5-cell CPU & wall ratios)",
            "field": "Old R4 vs Distillate projector MAE (30.854 → 14.876 pp), 95% CIs, 0.5.1 sign errors",
            "source_path": "research/distillate/results/step5-comparison.tsv",
            "command": "python3 research/distillate/step5.py (predictions frozen at ef1670ce)",
        },
        {
            "section": "A · Chronological model revisions",
            "field": "R4 v1, frozen projector, post-hoc L3/DRAM/prefetch variants, model-calibration variants",
            "source_path": "research/distillate/results/step5-posthoc-i9-summary.tsv; research/explorations/model-calibration/results/score.tsv",
            "command": "python3 research/distillate/i9/posthoc.py; python3 research/explorations/model-calibration/score.py",
        },
        {
            "section": "A · Disjoint held-out count calibration",
            "field": "341 missed long visits, 3,094 EVAC store records, disjoint w00–05 → w06–11 RMSE (us)",
            "source_path": "docs/journal/2026-12-29-count-calibration/results.txt",
            "command": "python3 docs/journal/2026-12-29-count-calibration/calibration.py",
        },
        {
            "section": "A · Retrospective cost-map & OOS core projector",
            "field": "18 cost-map validation cases; frozen Emerald Rapids OOS Huffman & MTF scores",
            "source_path": "research/cost-map/results/retrospective-validation.json; research/explorations/core-projector/oos/SCORE.md",
            "command": "python3 research/cost-map/plan.py validate; python3 research/explorations/core-projector/oos/score.py",
        },
        {
            "section": "A · Ideal-parts oracle contrasts",
            "field": "v0.5.24 paired oracle log-wall savings (S, C, M, R, D) and C×S / M×S interactions",
            "source_path": "frontier/model/receipt.json; frontier/model/2026-12-08-wikidata-x4-10T-unpinned-i9-scmrd.jsonl",
            "command": "frontier/tools/model_pressure.py (contrasts, opportunities, snapshot)",
        },
        {
            "section": "B · Static projection (VM 233-block settled walk)",
            "field": "Core issue floor 272.7 us, memory replay 266.5 us, span 26.5 us, measured min 354.6 us, MAE 78.9 us",
            "source_path": "research/distillate/results/prediction-vm-walk.tsv; research/distillate/results/walktime-vm.tsv",
            "command": "research/projectors (latency + compute) on 233 Open-block distillates (9a5bb2f5)",
        },
        {
            "section": "B · Combined core/memory projector (block 85)",
            "field": "Skylake core 282.9 us, mem 254.0 us, miss penalty 99.1 us, overlap 282.9 us, serial 381.9 us (+ stages & Emerald Rapids)",
            "source_path": "research/explorations/core-projector/combine/walk-block85.txt",
            "command": "bash research/explorations/core-projector/combine/walk-block85.sh",
        },
        {
            "section": "B · Footprint, Cachegrind validation & i9 spill check",
            "field": "233/233 byte-exact coverage, 1,382 KiB footprint, D1 +0.014% / LL −0.41%, i9 m1 spill 0.98–1.25x",
            "source_path": "research/distillate/checks.tsv; footprint-233.tsv; footprint-block85.tsv; validation-block85.tsv; i9-score.txt",
            "command": "research/projectors (footprint, cache) & research/distillate/i9/score.py",
        },
        {
            "section": "B · Stage core bottlenecks & static assembly hazards",
            "field": "1T stage cyc/B calibration, loop bottleneck mechanisms, partial store-forwarding & loop spills",
            "source_path": "research/explorations/core-projector/calibration/i9-1t-default.txt; audit-47b4dd2d91.md",
            "command": "python3 research/explorations/core-projector/calibration/calibrate.py; python3 research/projectors/tools/hot_loop_audit.py",
        },
        {
            "section": "C · Hardware top-down CPU slots (v0.5.33 i9)",
            "field": "Retiring / Front-end / Back-end / Bad-speculation % per stage (10T stream, 10T direct, 1T)",
            "source_path": "research/cost-map/results/i9-stage-counters.json",
            "command": "just bench-stage-counters-i9 (bundle stage-counters-i9/run-20261219T092751Z.tar.gz)",
        },
        {
            "section": "C · Station accounting (v0.5.33 i9 10T stream)",
            "field": "8 workers: 107.89 ms timed stages (73.0%) + 39.85 ms other_overhead residual; scanner 147.37 ms binding",
            "source_path": "research/cost-map/results/i9-prices.json",
            "command": "python3 research/cost-map/calibrate_i9.py",
        },
        {
            "section": "D · Provenance, invalidation & missing coverage",
            "field": "17 registered prices checked against REF; oracle receipt fingerprint check; unmeasured gaps",
            "source_path": "research/cost-map/price-provenance.json; research/cost-map/results/release-prices.json; frontier/model/receipt.json",
            "command": "python3 research/cost-map/plan.py provenance --ref HEAD",
        },
    ]


def build_readout(root: Path = ROOT, ref: str = "HEAD") -> dict[str, Any]:
    """Assemble the complete perf-model-readout/v1 JSON object from versioned artifacts."""
    rc, ref_commit = _git(root, "rev-parse", "--verify", f"{ref}^{{commit}}")
    if rc != 0 or not ref_commit:
        ref_commit = "unknown"
    current_version = parse_current_version(root)
    rc, manifest = _git(root, "show", f"{ref}:Cargo.toml")
    if rc == 0:
        current_version = tomllib.loads(manifest)["package"]["version"]
    calibrations = sorted(p.relative_to(root).as_posix() for p in (root / "research/cost-map/calibrations").glob("v*/*.json"))
    inputs_digest = compute_inputs_digest(root, [*SOURCE_INPUT_PATHS, *calibrations], ref_commit)

    cpu_eval, wall_eval = parse_step5(root)
    chronology = parse_chronological_five_cell_models(root, cpu_eval)
    vm_walk_proj, vm_walk_eval = parse_vm_walk(root)
    i9_score = parse_i9_score(root)
    block85_combine = parse_walk_block85_combine(root)
    core_details = parse_core_calibration_and_hazards(root)
    machine_obs = parse_machine_observations(root)
    resource_counts = parse_resource_counts(root, i9_score)
    count_cal_eval = parse_count_calibration_eval(root)
    oracle = parse_oracle_receipt(root, ref)
    prov = evaluate_price_provenance(root, ref, ref_commit)
    release_prices = json.loads((root / "research/cost-map/results/release-prices.json").read_text(encoding="utf-8"))
    floors_doc = json.loads((root / "research/cost-map/results/i9-floors.json").read_text(encoding="utf-8"))
    retro_cases = json.loads(
        (root / "research/cost-map/results/retrospective-validation.json").read_text(encoding="utf-8")
    )

    # Build i9 m3 walk absolute-time evaluation (separate scope from VM walk!)
    m3_default = [r for r in i9_score["m3_walk"] if r["build"] == "default"]
    i9_walk_eval = {
        "id": "i9_settled_walk_absolute_us",
        "title": "Frozen i9 settled-walk absolute time (233 Open blocks, 1W and 10W)",
        "scope_id": "i9_settled_walk_233",
        "metric_kind": "absolute_time",
        "unit": "us",
        "validation_class": "frozen_prediction",
        "source": "research/distillate/results/i9-score.txt (Measurement 3)",
        "summary": {
            "blocks": 233,
            "w1_measured_us": m3_default[0]["measured_mean_us"],
            "w1_predicted_us": m3_default[0]["predicted_mean_us"],
            "w1_gap_us": m3_default[0]["mae_mean_gap_us"],
            "w10_measured_us": m3_default[1]["measured_mean_us"],
            "w10_predicted_us": m3_default[1]["predicted_mean_us"],
            "w10_gap_us": m3_default[1]["mae_mean_gap_us"],
            "w10_over_w1_measured": round(m3_default[1]["measured_mean_us"] / m3_default[0]["measured_mean_us"], 3),
            "w10_over_w1_predicted": round(m3_default[1]["predicted_mean_us"] / m3_default[0]["predicted_mean_us"], 3),
        },
        "cells": m3_default,
    }

    retro_eval = {
        "id": "cost_map_retrospective_validation",
        "title": "Cost-map retrospective validation (18 historical candidates & controls)",
        "scope_id": "i9_v0533_cost_map_retrospective",
        "metric_kind": "ratio_change",
        "unit": "pp",
        "validation_class": "retrospective_replay",
        "source": "research/cost-map/results/retrospective-validation.json",
        "summary": {
            "total_cases": len(retro_cases),
            "recombined_regime_note": "Recombined already-measured loops stayed within ~0.01–1.3 pp; novel unmeasured operations were often 30–150%+ optimistic (calibration-record-2026-12-20.md).",
            "fitted_note": "The two stack + split-flatq overlap cases are the points alpha = 0.1641 was fitted to, so their match is not validation; the worker-kernel-stack case was not in the fit.",
        },
        "cells": [
            {
                **c,
                "ratio_of": RETRO_RATIO_OF.get(
                    c["id"],
                    "wall" if c["actual_wall_ratio"] is not None or c["pred_stage_ratio"] is None else "stage",
                ),
                "validation_class": "calibration_fit" if c["id"] in RETRO_FITTED else "retrospective_replay",
            }
            for c in retro_cases
        ],
    }

    scopes = {
        "i9_step5_release_scaling": {
            "id": "i9_step5_release_scaling",
            "label": "i9-10900K · Historical releases 0.5.1 & 0.5.10 (5 matched cells)",
            "machine": "Intel Core i9-10900K (10C/20T, Comet Lake, 20 MiB L3)",
            "corpus": "Wikidata ×1 (431 blocks, 209.7 MB output, SHA-256 82f65ace)",
            "route": "BzReader::parallel (0.5.10 Open 6–7W; 0.5.1 lazy Cells 10W)",
            "workers": "6–7 Open / 10 lazy",
            "threads": "8, 10, 20",
            "build": "default (cargo --release)",
            "placement": "unpinned (release-scaling runs)",
            "timing_boundary": "whole-process CPU and wall ratio vs predecessor release",
            "decoder_version": "0.5.0→0.5.1; 0.5.9→0.5.10",
            "decoder_commit": "ef1670ce (step-5 prediction freeze)",
            "trace_identity": "Lackey whole-worker traces on 10 Open blocks (81–99)",
            "measurement_identity": "docs/journal/2026-12-17-performance-model-proposal/releases.tsv",
        },
        "vm_settled_walk_233": {
            "id": "vm_settled_walk_233",
            "label": "VM Xeon · Settled walk · warm · 1T · 233 Open blocks",
            "machine": "4-vCPU Intel Xeon VM (48 KiB L1d, 2 MiB L2, 260 MiB L3, 3.5 GHz)",
            "corpus": "Wikidata ×1 Open blocks (233/431 blocks, mean m=114,024)",
            "route": "Arena::try_walk_settle (Open out-tail paged tour + fused 8 KiB settle)",
            "workers": 1,
            "threads": 1,
            "build": "default (cargo --release)",
            "placement": "single worker, warm inputs",
            "timing_boundary": "try_walk_settle per block, minimum of 25 decodes",
            "decoder_version": "master@9a5bb2f5",
            "decoder_commit": "9a5bb2f5",
            "trace_identity": "byte-exact dstl 1 walk logs (233/233 Open blocks)",
            "measurement_identity": "research/distillate/results/walktime-vm.tsv",
        },
        "i9_settled_walk_233": {
            "id": "i9_settled_walk_233",
            "label": "i9-10900K · Settled walk · warm · 1W & 10W · 233 Open blocks",
            "machine": "Intel Core i9-10900K (10C/20T, Comet Lake)",
            "corpus": "Wikidata ×1 Open blocks (233 blocks)",
            "route": "Arena::try_walk_settle (1 worker and 10 workers)",
            "workers": "1 and 10",
            "threads": "1 and 10",
            "build": "default and jcc32",
            "placement": "unpinned, warm",
            "timing_boundary": "try_walk_settle per block, minimum of 25 reps",
            "decoder_version": "master@9a5bb2f5",
            "decoder_commit": "9a5bb2f5",
            "trace_identity": "predictions frozen at 05c92d65",
            "measurement_identity": "distillate-i9/run-20261218T105848Z.tar.gz (m3)",
        },
        "block85_combined_projector": {
            "id": "block85_combined_projector",
            "label": "Block 85 (median Open block) · Combined core + memory projector",
            "machine": "Modelled Skylake (dispatch 4) & Emerald Rapids (dispatch 6) @ 3.5 GHz",
            "corpus": "Wikidata block 85 (n=900,000, m=101,980, 697,648 access records)",
            "route": "Open settled walk (all, chase, spell, settle, evac)",
            "workers": 1,
            "threads": 1,
            "build": "default (llvm-mca + Callgrind branch profile)",
            "placement": "single-core static projection (post-hoc)",
            "timing_boundary": "static core + memory replay projection (not observed wall)",
            "decoder_version": "master@9a5bb2f5",
            "decoder_commit": "9a5bb2f5",
            "trace_identity": "block85.dstl (697,648 records)",
            "measurement_identity": "walk-block85.txt (observed VM block 85 kept separate: min 310.6 / p25 381.0 / med 405.3 us)",
        },
        "i9_v0533_10t_stream_stage_counters": {
            "id": "i9_v0533_10t_stream_stage_counters",
            "label": "v0.5.33 · i9-10900K · Wikidata ×4 · 10T streaming (8 workers)",
            "machine": "Intel Core i9-10900K (10C/20T, Comet Lake, sysfs_skl SMT-corrected)",
            "corpus": "Wikidata ×4 (1,724 blocks, 838,800,784 B output)",
            "route": "BzReader::parallel streaming (1 scanner, 8 workers, 1 feeder, 1 reader)",
            "workers": 8,
            "threads": 10,
            "build": "default (jcc32 also archived)",
            "placement": "unpinned (10T on 10C/20T)",
            "timing_boundary": "PMU top-down slots & per-stage wall timers (7 PMU reps / 18 timing reps)",
            "decoder_version": "v0.5.33",
            "decoder_commit": "3271d52f660922c0d5d08856b407fa67e069f665",
            "trace_identity": "PR #3718 bench-stage-counters-i9",
            "measurement_identity": "stage-counters-i9/run-20261219T092751Z.tar.gz",
        },
        "i9_v0533_10t_direct_stage_counters": {
            "id": "i9_v0533_10t_direct_stage_counters",
            "label": "v0.5.33 · i9-10900K · Wikidata ×4 · 10T direct",
            "machine": "Intel Core i9-10900K (10C/20T, Comet Lake, sysfs_skl SMT-corrected)",
            "corpus": "Wikidata ×4 (1,724 blocks, 838,800,784 B output)",
            "route": "mibz2::decode_parallel(&data, 10), direct contiguous route",
            "workers": 10,
            "threads": 10,
            "build": "default",
            "timing_boundary": "PMU top-down slots & per-stage timers",
            "decoder_version": "v0.5.33",
            "decoder_commit": "3271d52f660922c0d5d08856b407fa67e069f665",
            "measurement_identity": "stage-counters-i9/run-20261219T092751Z.tar.gz",
        },
        "i9_v0533_1t_stage_counters": {
            "id": "i9_v0533_1t_stage_counters",
            "label": "v0.5.33 · i9-10900K · Wikidata ×4 · 1T stage calibration",
            "machine": "Intel Core i9-10900K (Comet Lake, 5.294 GHz 1T)",
            "corpus": "Wikidata ×4 (838.8 MB) vs VM Callgrind branch profile (×1)",
            "route": "1T unfused decode (examples/decode1)",
            "workers": 1,
            "threads": 1,
            "build": "default",
            "placement": "1 thread",
            "timing_boundary": "cycles/byte (frequency-free) vs core projector covered loops",
            "decoder_version": "v0.5.33",
            "decoder_commit": "3271d52f660922c0d5d08856b407fa67e069f665",
            "trace_identity": "Callgrind --branch-sim=yes on VM",
            "measurement_identity": "stage-counters-i9/run-20261219T092751Z.tar.gz (1t default)",
        },
        "static_asm_audit_47b4dd2d91": {
            "id": "static_asm_audit_47b4dd2d91",
            "label": "Static x86-64 hot-loop hazard audit (master 47b4dd2d91)",
            "machine": "x86-64 static disassembly (no hardware PMU)",
            "corpus": "N/A (static binary analysis of examples/bzcat)",
            "route": "Shipped decoder hot loops (tools/hot_loops.txt)",
            "workers": None,
            "threads": None,
            "build": "release binary at 47b4dd2d91",
            "placement": "static (unweighted by branch profile)",
            "timing_boundary": "instruction/hazard counts only",
            "decoder_version": "master@47b4dd2d91",
            "decoder_commit": "47b4dd2d91",
            "trace_identity": "hot_loop_audit.py",
            "measurement_identity": "research/explorations/core-projector/audit-47b4dd2d91.md",
        },
        "vm_emeraldrapids_oos_core_projector": {
            "id": "vm_emeraldrapids_oos_core_projector",
            "label": "4-vCPU Emerald Rapids VM · Out-of-sample Huffman & MTF sweeps",
            "machine": "4-vCPU Emerald Rapids VM (Raptor Cove cores)",
            "corpus": "Wikidata ×1",
            "route": "Huffman & MTF-front kernel arm sweeps (15 paired rounds)",
            "workers": 1,
            "threads": 1,
            "build": "default",
            "placement": "VM single worker",
            "timing_boundary": "paired kernel medians vs arm A",
            "decoder_version": "sweep branches (frozen 9b10511)",
            "decoder_commit": "9b10511",
            "trace_identity": "PREDICTIONS.txt frozen before any timing was read",
            "measurement_identity": "research/explorations/core-projector/oos/SCORE.md",
        },
        "i9_v0533_cost_map_retrospective": {
            "id": "i9_v0533_cost_map_retrospective",
            "label": "i9-10900K · Cost-map retrospective validation (0.5.33-era prices)",
            "machine": "Intel Core i9-10900K (plus VM kernel checks where noted per row)",
            "corpus": "Wikidata ×4 / ×1 (233 Open blocks) + runs guardrail",
            "route": "1T, 1T fused, 10T stream, 10T par_fused (labelled per row)",
            "workers": "1–10",
            "threads": "1 or 10",
            "build": "default",
            "placement": "per-case scope recorded in row",
            "timing_boundary": "stage or full-decode wall ratio",
            "decoder_version": "0.5.33, and a build before 0.5.34 for par_fused",
            "decoder_commit": "3271d52f / a736fc31",
            "trace_identity": "LeanBwt/Cost.lean per-block counts × i9-prices.json",
            "measurement_identity": "research/cost-map/results/retrospective-validation.json",
        },
        "i9_v0524_ideal_parts_oracle": {
            "id": "i9_v0524_ideal_parts_oracle",
            "label": "v0.5.24 · i9-10900K · Wikidata ×4 · 10T ideal-parts oracle screen",
            "machine": "Intel Core i9-10900K (10C/20T)",
            "corpus": "Wikidata ×4 (SHA-256 0b820d14, 1,724 blocks, 932 Open)",
            "route": "Shipped BzReader::parallel (8 lazy workers / 32 slots, 4-lane walk)",
            "workers": 8,
            "threads": 10,
            "build": "default (v0.5.24 baseline)",
            "placement": "10T requested unpinned",
            "timing_boundary": "12 complete paired rounds, log-wall oracle contrasts (opportunity only)",
            "decoder_version": "v0.5.24",
            "decoder_commit": oracle["baseline_commit"],
            "trace_identity": "ideal-screen/run-20261208T010309Z.tar.gz",
            "measurement_identity": "frontier/model/2026-12-08-wikidata-x4-10T-unpinned-i9-scmrd.jsonl",
        },
        "wikidata_count_calibration_holdout": {
            "id": "wikidata_count_calibration_holdout",
            "label": "Archived i9/VM walk timings · Disjoint window holdout (w00–05 → w06–11)",
            "machine": "i9-10900K (m3 default/jcc32, 1W & 10W) & VM (direct/walk)",
            "corpus": "Wikidata ×1 233 Open blocks split by disjoint source windows (115 strict hold blocks)",
            "route": "Open settled walk linear regression on block work counts",
            "workers": "1 and 10",
            "threads": "1 and 10",
            "build": "default and jcc32",
            "placement": "archived m3 timing observations (no new physical run)",
            "timing_boundary": "per-block RMSE (us) on unseen source windows",
            "decoder_version": "archived m3 pin + 29 Dec count audit",
            "decoder_commit": "05c92d65 (m3 archive)",
            "trace_identity": "probed 1,707,792 vs sealed 1,708,133 vs edited 1,708,051 long visits",
            "measurement_identity": "docs/journal/2026-12-29-count-calibration/results.txt",
        },
    }

    model_revisions = [
        {
            "id": "ideal_parts_oracle_v0524",
            "name": "Ideal-parts oracle matrix (S, C, M, R, D)",
            "date": "2026-12-08",
            "family": "oracle_screen",
            "commit": oracle["baseline_commit"][:8],
            "validation_class": "oracle_characterisation",
            "scope_id": "i9_v0524_ideal_parts_oracle",
            "summary": "Paired warm-oracle contrasts establishing direct and complementary room (C×S, M×S). Not a cost predictor.",
            "source_files": ["frontier/MODEL.md", "frontier/model/receipt.json"],
        },
        {
            "id": "release_model_v1_r4",
            "name": "Release model v1 (R4 scratch spill)",
            "date": "2026-12-17",
            "family": "analytic_release_model",
            "commit": "9a2ff28f",
            "validation_class": "retrospective_replay",
            "scope_id": "i9_step5_release_scaling",
            "summary": "30-cell 6-release model; 28/30 direction calls but 30.854 pp CPU-ratio MAE on 5-cell spill set (STOP).",
            "source_files": ["research/performance-model/REVISIONS.md", "research/performance-model/comparison.tsv"],
        },
        {
            "id": "distillate_projectors_step4_5",
            "name": "CFAR-derived distillate + latency/cache projectors",
            "date": "2026-12-18",
            "family": "trace_projector",
            "commit": "ef1670ce",
            "validation_class": "frozen_prediction",
            "scope_id": "i9_step5_release_scaling",
            "summary": "Byte-exact 233/233 walk distillate; cuts 5-cell CPU MAE 52% (30.854 → 14.876 pp); VM walk MAE 78.9 us.",
            "source_files": [
                "research/distillate/results/step5-comparison.tsv",
                "research/distillate/results/prediction-vm-walk.tsv",
                "research/distillate/results/i9-score.txt",
            ],
        },
        {
            "id": "model_calibration_20261218",
            "name": "Projector calibration (settle + spill F=0.131 + L3 queue)",
            "date": "2026-12-18",
            "family": "trace_projector",
            "commit": "5b741d56",
            "validation_class": "calibration_fit",
            "scope_id": "i9_step5_release_scaling",
            "summary": "NOT CALIBRATED: settlement fixes walk level; spill F=0.131 confirmed; no single L3 axis holds walk and 0.5.1.",
            "source_files": ["research/explorations/model-calibration/results/score.tsv"],
        },
        {
            "id": "core_projector_oos",
            "name": "Core projector, out-of-sample Huffman and MTF rankings",
            "date": "2026-12-19",
            "family": "core_projector",
            "commit": "9b10511",
            "validation_class": "frozen_prediction",
            "scope_id": "vm_emeraldrapids_oos_core_projector",
            "summary": "Rankings frozen at 9b10511 before any timing was read; the host-matched emeraldrapids model missed 2/2.",
            "source_files": ["research/explorations/core-projector/oos/SCORE.md"],
        },
        {
            "id": "block85_combined_projector",
            "name": "Combined core/memory projector (block 85)",
            "date": "2026-12-19",
            "family": "core_projector",
            "commit": None,
            "validation_class": "retrospective_replay",
            "scope_id": "block85_combined_projector",
            "summary": "Post-hoc Skylake combine (core 282.9 / mem 254.0 / miss 99.1 / serial 381.9 us); the walk timings predate it.",
            "source_files": [
                "research/explorations/core-projector/combine/walk-block85.txt",
                "docs/journal/2026-12-19-core-projector.md",
            ],
        },
        {
            "id": "cost_map_0533",
            "name": "Cost map v0.5.33 (stage-counters-i9)",
            "date": "2026-12-19",
            "family": "cost_map",
            "commit": "3271d52f",
            "validation_class": "measured_reference",
            "scope_id": "i9_v0533_10t_stream_stage_counters",
            "summary": "Per-block Lean counts × i9 stage counters; recombined loops within 0.01–1.3 pp, novel ops 30–150%+ optimistic.",
            "source_files": [
                "research/cost-map/results/i9-stage-counters.json",
                "research/cost-map/results/i9-prices.json",
                "research/cost-map/results/retrospective-validation.json",
            ],
        },
        {
            "id": "cost_map_0535",
            "name": "Cost map v0.5.35 release overlay",
            "date": "2026-12-23",
            "family": "cost_map",
            "commit": prov["profile_commit"][:8],
            "validation_class": "calibration_fit",
            "scope_id": "i9_v0533_cost_map_retrospective",
            "summary": "Call-only decode_parallel anchor, par_fused stages, 8.685 ns 1T long-visit, descriptive first-touch parts.",
            "source_files": [
                "research/cost-map/results/release-prices.json",
                "research/cost-map/price-provenance.json",
            ],
        },
        {
            "id": "count_calibration_20261229",
            "name": "Count-calibration disjoint holdout check",
            "date": "2026-12-29",
            "family": "calibration_audit",
            "commit": "count-cal",
            "validation_class": "held_out_evaluation",
            "scope_id": "wikidata_count_calibration_holdout",
            "summary": "Audited 341 missed long visits; disjoint holdout showed ns-scale mixed RMSE shifts, retaining published prices.",
            "source_files": ["docs/journal/2026-12-29-count-calibration/results.txt"],
        },
    ]

    missing_coverage = build_missing_coverage(current_version, prov, oracle, release_prices)
    historical_snapshots = build_historical_snapshots(current_version, ref_commit, prov, oracle)
    releases = build_releases(root, current_version)
    # A release number alone cannot make a different checkout a measured target.
    target = next((r for r in releases["items"] if r["version"] == current_version), None)
    if target and releases["current_measured"]:
        rc, changed = _git(root, "diff", "--name-only", target["commit"], ref, "--",
                           "src", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo", "build.rs")
        applicable = rc == 0 and not changed
        if ref == "HEAD":
            rc, dirty = _git(root, "status", "--porcelain", "--untracked-files=all", "--",
                             "src", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo", "build.rs")
            applicable = applicable and rc == 0 and not dirty
        if current_version == "0.5.42":
            applicable = prov["predictive_account"]["status"] == "measured_aggregate"
        releases["current_measured"] = applicable

    return {
        "schema": SCHEMA_ID,
        "project": {
            "name": "mibz2",
            "repo": REPO_URL,
            "subject": "parallel bzip2 decoder",
            "current_version": current_version,
            "current_ref": ref,
            "current_commit": ref_commit,
            "inputs_digest": inputs_digest,
        },
        "kpis": {
            "forecast_error_i9_cpu_ratio": {
                "label": "FORECAST ERROR · i9",
                "old_mae_pp": cpu_eval["summary"]["mae_pp"]["r4"],
                "new_mae_pp": cpu_eval["summary"]["mae_pp"]["distillate_projector"],
                "reduction_pct": cpu_eval["summary"]["mae_reduction_pct"],
                "sublabel": "CPU-ratio MAE · five matched validation cells",
                "scope_id": "i9_step5_release_scaling",
            },
            "trace_coverage": {
                "label": "TRACE COVERAGE",
                "covered": resource_counts["trace_coverage"]["open_blocks_exact"],
                "total": resource_counts["trace_coverage"]["open_blocks_total"],
                "sublabel": "Open blocks · byte-exact distillate",
                "scope_id": "vm_settled_walk_233",
            },
            "worker_utilisation_i9": {
                "label": "WORKER TIMED SHARE · i9",
                "timed_pct": machine_obs["station_accounting"]["worker_timed_share_pct"],
                "timed_ms": machine_obs["station_accounting"]["worker_timed_stages_ms"],
                "residual_ms": machine_obs["station_accounting"]["worker_other_overhead_residual_ms"],
                "sublabel": "0.5.33 streaming · eight workers (27% accounting residual)",
                "scope_id": "i9_v0533_10t_stream_stage_counters",
            },
        },
        "releases": releases,
        "scopes": scopes,
        "model_revisions": model_revisions,
        "evaluations": [
            cpu_eval,
            wall_eval,
            chronology,
            vm_walk_eval,
            i9_walk_eval,
            count_cal_eval,
            retro_eval,
        ],
        "resource_counts": resource_counts,
        "projections": {
            "vm_settled_walk": vm_walk_proj,
            "block85_combine": {
                **block85_combine,
                "observed_reference": {
                    "scope_id": "vm_settled_walk_233",
                    "note": "Observed VM walk timings for block 85 (kept strictly separate from static core/memory projections).",
                    "min_us": vm_walk_proj["block85"]["measured_min_us"],
                    "p25_us": vm_walk_proj["block85"]["measured_p25_us"],
                    "median_us": vm_walk_proj["block85"]["measured_median_us"],
                },
            },
            "core_projector_details": core_details,
            "i9_l3_latency_curve": i9_score["m2_l3_curve"],
        },
        "machine_observations": machine_obs,
        "provenance": {
            "target_ref": ref,
            "target_version": current_version,
            "target_commit": ref_commit,
            "target_fingerprint": oracle["current_fingerprint"],
            "cost_map_profile_release": prov["profile_release"],
            "predictive_account": prov["predictive_account"],
            "cost_map_profile_commit": prov["profile_commit"],
            "cost_map_rule": prov["rule"],
            "summary_counts": {
                "registered": prov["registered_counts"],
                "effective_on_target": prov["effective_counts"],
                "total_prices": len(prov["entries"]),
                "missing_coverage_count": len(missing_coverage),
            },
            "price_entries": prov["entries"],
            "oracle_receipt": {
                "baseline_commit": oracle["baseline_commit"],
                "baseline_version": "0.5.24",
                "carried": oracle["carried"],
                "live_state": oracle["live_state"],
                "live_reason": oracle["live_reason"],
            },
            "missing_coverage": missing_coverage,
            "historical_snapshots": historical_snapshots,
            "rebuild_notice": (
                f"Documentation rebuilds reflect archived receipts against v{current_version} ({ref_commit[:8]}); "
                "rebuilding the site never recalibrates prices or clears invalidated provenance."
            ),
        },
        "source_lineage": build_source_lineage(),
        "extensions": {
            "oracle_contrasts": oracle,
            "stage_floors_10gbs": {
                "status": "historical_estimate_only",
                "used_by_predictive_account": False,
                "scope_id": "i9_v0533_10t_stream_stage_counters",
                "source": "research/cost-map/results/i9-floors.json",
                "baseline_x4": floors_doc["baseline_x4"],
                "totals": floors_doc["totals"],
                "headroom": floors_doc["headroom"],
            },
        },
    }


RELEASE_STAGES = {
    "magic_scan": "Finding blocks",
    "huffman_scan": "Huffman codes",
    "joined_front": "Huffman codes and ranks in one loop",
    "mtf_rle2": "Move-to-front and zero runs",
    "rank_front": "Move-to-front, zero runs and ranks",
    "pass1": "First pass over the runs",
    "induction": "Induction",
    "wiring": "Wiring the output edges",
    "chase_or_walk": "Following the text",
    "fallback_bwt": "Fallback inversion",
    "spelling": "Spelling the output",
    "rle1": "Expanding byte runs",
    "crc": "Checksum",
    "other_overhead": "Everything else in the decoder",
    "libc": "C library, caller unknown",
    "driver": "Reader consumption in driver",
    "unmapped": "Unmapped samples",
}
RELEASE_ROUTES = {
    "one": "decode, 1 thread",
    "whole": "decode_parallel, 10 threads",
    "stream": "BzReader::parallel, 10 threads",
    "memory": "BzReader::parallel_in_memory, 10 threads",
}
RELEASE_UNITS = {"bytes": "compressed byte", "syms": "symbol", "records": "run record", "strips": "strip", "m": "row", "out": "output byte"}


def _release_routes(plan: dict[str, Any], docs: dict[str, dict[str, Any]]) -> dict[str, Any]:
    """One release by route: its counted work and, where it was measured, its times, prices and held-out check."""
    ledger, cal, val = docs["ledger"], docs.get("calibration"), docs.get("validation")
    routes = {}
    for mode, label in RELEASE_ROUTES.items():
        counted = ledger["modes"][mode]
        out = ledger["input"]["out"]
        got = cal["modes"].get(mode) if cal else None
        names = [s for s in RELEASE_STAGES if s in counted["stages"] or (got and s in got["stages"])]
        rows = []
        for s in names:
            work = counted["stages"].get(s)
            row: dict[str, Any] = {
                "id": s,
                "label": RELEASE_STAGES[s],
                "work_source": "Callgrind x1, simulated caches",
                "instructions_per_byte": [v / out for v in work["instructions"]] if work else None,
                "l1_misses_per_kb": [1000 * v / out for v in work["l1_misses"]] if work else None,
            }
            if got and s in got["stages"]:
                q = got["stages"][s]
                row |= {
                    "cpu_ms": q["cpu_ms"],
                    "cpu_ms_interval": q["cpu_ms_interval"],
                    "kernel_ms": q["kernel_ms"],
                    "share_pct": 100 * q["share"],
                    "ns_per_unit": q["user_ns_per_unit"],
                    "unit": RELEASE_UNITS[q["unit"]],
                    "counters": got["counters"].get(s),
                    "counter_source": "physical perf samples on " + got["file"],
                    "kernel_ns_per_output_byte": q.get("kernel_ns_per_byte"),
                    "work_count": plan["files"][got["file"]].get("counts", {}).get(q["unit"]),
                }
            rows.append(row)
        rows.sort(key=lambda r: -r.get("cpu_ms", (r["instructions_per_byte"] or [0])[-1]))
        routes[mode] = {"label": label, "counts_exact": counted["exact"], "stages": rows}
        if got:
            size = plan["files"][got["file"]]["out"]
            routes[mode] |= {
                "wall_ms": got["wall_ms"],
                "wall_ms_interval": got["wall_ms_interval"],
                "gb_per_s": size / got["wall_ms"] / 1e6,
                "processors": got["parallelism"],
                "output_bytes": size,
                "held_out": [c for c in val["cells"] if c["mode"] == mode],
            }
    return routes


SCHEDULING = "research/explorations/critical-path-model"
SCHEDULING_UNCOVERED = [
    {"cost": "Starting and ending a call", "state": "Fitted to two files as 4 to 6 ms a call. What it is made of is unknown."},
    {"cost": "A block the fast kernel refuses", "state": "Its extra processor time is 0.8 ms on one thread and 3.8 to 9.8 ms at ten, fitted to two files' 30 such blocks. They are rare: none in 9,849 full blocks sampled across a whole dump."},
    {"cost": "Threads slowing each other down", "state": "Taken as a straight line from one thread to ten, which is wrong. The in-memory reader takes 16% to 22% more processor time on ten cores than on five. About 85% of that appears on five cores too when a separate decode runs on the others, and none when they only spin, so the cost is in the shared cache or memory. A test could not separate the two. Two decodes side by side move about five times the memory of two apart, and traffic costs little until memory is nearly full."},
    {"cost": "The calling thread of the in-memory reader", "state": "Everything waits for it. At ten threads a caller that hashes every byte spends 86 of 109 ms hashing, and the model has no price for what a caller does with the bytes."},
    {"cost": "Text from another source", "state": "Processor time carries over between files of one Wikidata dump, to within 1.6% on average at ten threads. A file from another dump missed by up to 8.8% in memory, and other text by far more."},
    {"cost": "Memory shared between a slow block and its neighbours", "state": "Not in the model."},
    {"cost": "Copying and fresh memory in decode_parallel below ten threads", "state": "Not in the model."},
    {"cost": "One requested worker", "state": "Runs an older kernel, whose price is borrowed from an earlier release's run. Predictions were 31% too slow on average."},
]


def build_scheduling(root: Path) -> dict[str, Any] | None:
    """The replayed predictions frozen for a release and, once the i9 run is scored, what it measured beside them.
    Without a score nothing here has a measured time or an error."""
    base = root / SCHEDULING
    if not (base / "frozen.json").is_file():
        return None
    frozen = json.loads((base / "frozen.json").read_text(encoding="utf-8"))
    for name, want in frozen["sources"].items():
        if hashlib.sha256((root / name).read_bytes()).hexdigest() != want:
            raise ValueError(f"{SCHEDULING}: {name} is not what the predictions were frozen from")
    score_file = base / "results/score.json"
    score = json.loads(score_file.read_text(encoding="utf-8")) if score_file.is_file() else None
    key = lambda c: (c["file"], c["contract"], c["threads"])  # noqa: E731
    got = {key(c): c for c in score["cells"]} if score else {}
    routes: dict[str, Any] = {}
    for c in frozen["cells"]:
        if not c["held_out"]:
            continue
        row = {"file": c["file"], "threads": c["threads"], "wall_ms": c["wall_ms"], "interval_90": c["interval_90"],
               "divided_ms": c.get("old_rule_ms"), "borrowed_price": c["threads"] == 1}
        if score:
            m = got[key(c)]
            if m["wall_ms"] != c["wall_ms"]:
                raise ValueError(f"{SCHEDULING}: the score is of another prediction of {key(c)}")
            row |= {k: m[k] for k in ("measured_ms", "measured_interval", "error_pct", "covered")}
        routes.setdefault(c["contract"], {"cells": []})["cells"].append(row)
    for c in frozen["cells"]:
        if c["file"] == "x4" and c["threads"] == 10:
            roles: dict[str, Any] = {}
            for name, ms in c["busy_ms"].items():
                roles.setdefault(name.split(",")[0], {"busy_ms": 0.0, "waits": {}})["busy_ms"] += ms
            for name, ms in c["idle_ms"].items():
                role, why = name.split(": ")
                roles[role]["waits"][why] = ms
            for role, r in roles.items():
                # a thread that has left before the call ends: the replay does not record it as a wait
                r["threads"] = c["workers"] if role == "worker" else 1
                left = r["threads"] * c["replayed_ms"] - r["busy_ms"] - sum(r["waits"].values())
                if left < -0.01:
                    raise ValueError(f"{SCHEDULING}: {role} is busy for longer than the call")
                r["waits"]["finished"] = max(0.0, left)
            routes[c["contract"]]["account"] = {"threads": 10, "file": "x4", "os_threads": c["os_threads"], "wall_ms": c["wall_ms"],
                                                "edge_ms": c["edge_ms"], "roles": roles}
    keep = ("verdict", "limits", "held_out", "held_out_layouts", "held_out_apart", "held_out_one", "held_out_ten", "old_rule_ten", "coverage", "interventions")
    return {"release": frozen["release"].lstrip("v"), "status": "scored" if score else "frozen_prediction", "source": f"{SCHEDULING}/",
            "routes": routes, "uncovered": SCHEDULING_UNCOVERED, "score": {k: score[k] for k in keep} if score else None}


def build_releases(root: Path, current_version: str) -> dict[str, Any]:
    """Every release with a ledger, newest first. `default` is the newest that was measured on the i9 and
    whose sampling was shown to agree with the reference's counters: a ledger alone or a provisional split never is."""
    base = root / "research/cost-map"
    store = base / "calibrations"
    plan_file = base / "recalibration/plan.json"
    items: list[dict[str, Any]] = []
    scheduling = build_scheduling(root)
    folders = [p for p in store.glob("v*.*.*") if (p / "ledger.json").is_file()] if plan_file.is_file() else []
    for folder in sorted(folders, key=lambda p: tuple(map(int, p.name[1:].split("."))), reverse=True):
        docs = {p.stem: json.loads(p.read_text(encoding="utf-8")) for p in folder.glob("*.json")}
        cal, val = docs.get("calibration"), docs.get("validation")
        if (cal is None) != (val is None):
            raise ValueError(f"{folder}: a calibration is published with its validation or not at all")
        if cal:
            run = cal["run"]
            if (run.get("target_commit") != docs["ledger"]["commit"]
                    or run.get("target") != folder.name
                    or "i9-10900K" not in run["machine"]["cpu"]):
                raise ValueError(f"{folder}: measurement belongs to a different build or machine")
            if cal["reference"]["verdict"] != "AGREES" and not cal["provisional"]:
                raise ValueError(f"{folder}: unchecked stage split")
        for doc in docs.values():
            if doc.get("release") != folder.name or doc.get("commit") != docs["ledger"]["commit"]:
                raise ValueError(f"{folder}: inconsistent release identity")
        plan = json.loads(plan_file.read_text(encoding="utf-8"))
        item: dict[str, Any] = {
            "version": folder.name[1:],
            "commit": docs["ledger"]["commit"],
            "status": "not_measured" if cal is None else "provisional" if cal["provisional"] else "measured",
            "source": f"research/cost-map/calibrations/{folder.name}/",
            "routes": _release_routes(plan, docs),
        }
        if cal and val:
            item |= {
                "measured_on": cal["run"]["started"][:10],
                "machine": cal["run"]["machine"]["cpu"],
                "evidence": cal["evidence"],
                "reference": {
                    "release": cal["reference"]["release"].lstrip("v"),
                    "verdict": cal["reference"]["verdict"],
                    "points": cal["reference"]["points"],
                    "modes": cal["reference"]["modes"],
                },
                "held_out": {
                    "validation_class": "held_out_evaluation",
                    "mean_abs_error_pct": val["mean_abs_error_pct"],
                    "bias_pct": sum(c["error_pct"] for c in val["cells"]) / len(val["cells"]),
                    "worst_abs_error_pct": max(abs(c["error_pct"]) for c in val["cells"]),
                    "by_bytes_mean_abs_error_pct": val["by_bytes_mean_abs_error_pct"],
                },
            }
        if scheduling and scheduling["release"] == item["version"]:
            item["scheduling"] = scheduling
        items.append(item)
    measured = [i["version"] for i in items if i["status"] == "measured"]
    return {
        "current_version": current_version,
        "current_measured": current_version in measured,
        "default": measured[0] if measured else None,
        "scheduling_release": next((i["version"] for i in items if "scheduling" in i), None),
        "items": items,
    }


def render_predictive_summary(account: dict[str, Any]) -> list[str]:
    if account["status"] != "measured_aggregate":
        return ["No reviewed predictive account matches this checkout. Older measurements remain historical.", ""]
    replay = account["reported_errors"]
    return [
        f"The {account['release']} planner uses measured stage averages on the default i9 build. "
        f"It underestimated time in {replay['fast']} of {replay['n']} original cells. "
        "The separate c01 and c06 predictions are frozen and unscored.",
        "",
        "Large fallback inversion has no matching calibration example. Stage averages cannot price "
        "a marginal band, LONG copy, page fault or change in cache pressure. The earlier ideal-parts "
        "oracle and 0.5.33 floors are historical.",
        "",
    ]


def render_release_summary(releases: dict[str, Any]) -> list[str]:
    """The newest measured release, for readers without JavaScript."""
    item = next((i for i in releases["items"] if i["version"] == releases["default"]), None)
    if item is None:
        return [
            f"No release has been measured by the per-release calibration yet. v{releases['current_version']} is **not measured**.",
            "",
        ]
    lines = [f"### Latest measured release: v{item['version']}", ""]
    if not releases["current_measured"]:
        lines += [f"v{releases['current_version']}, the current release, is **not measured**.", ""]
    lines += [
        f"Measured {item['measured_on']} on an i9-10900K, Wikidata. The same sampling of v{item['reference']['release']} agreed with the counters read inside that release.",
        "",
        "| Route | Time (ms) | GB/s | Processors busy | Largest stage |",
        "|---|---:|---:|---:|---|",
    ]
    for r in item["routes"].values():
        if "wall_ms" in r:
            top = r["stages"][0]
            lines.append(f"| {r['label']} | {r['wall_ms']:.1f} | {r['gb_per_s']:.2f} | {r['processors']:.2f} | {top['label']} ({top['share_pct']:.0f}%) |")
    h = item["held_out"]
    lines += [
        "",
        f"Two files from another Wikidata dump were predicted before they were timed. The mean absolute error was **{h['mean_abs_error_pct']:.1f}%** and the worst {h['worst_abs_error_pct']:.1f}%. "
        f"Assuming the same speed for every file gives {h['by_bytes_mean_abs_error_pct']:.1f}%. "
        f"Signed bias was {h['bias_pct']:+.1f}% (prediction minus observation). Same machine, day and release.",
        "",
    ]
    sched = item.get("scheduling")
    if sched:
        got = sched["score"]
        lines += [
            "A second model replays how each route shares its blocks among threads, instead of dividing processor time. "
            + ("Its predictions for three more files are frozen and **not yet measured**." if got is None else
               f"On three more files at 2 to 20 threads its bias was {got['held_out']['bias_pct']:+.1f}%, its mean absolute error "
               f"**{got['held_out']['mean_abs_pct']:.1f}%** and its worst {got['held_out']['worst_pct']:.1f}%. At ten threads its mean error was {got['held_out_ten']['mean_abs_pct']:.1f}%, where dividing processor time gave {got['old_rule_ten']['mean_abs_pct']:.1f}%. Verdict under the rule written before the run: {got['verdict']}."),
            "", "Costs it does not price well:", "",
            *(f"- {u['cost']}: {u['state']}" for u in sched["uncovered"]), "",
        ]
    elif releases["scheduling_release"]:
        lines += [
            f"Who works, who waits and the costs the model does not price well were tested at v{releases['scheduling_release']}. "
            f"Those tests have not been repeated at v{item['version']}, so the page shows them with that release.",
            "",
        ]
    return lines


def render_markdown_summary(data: dict[str, Any]) -> str:
    """Render a clean, check_render-safe no-JS fallback Markdown summary from the generated JSON."""
    proj = data["project"]
    prov = data["provenance"]
    evals = {e["id"]: e for e in data["evaluations"]}
    cpu = evals["step5_i9_cpu_ratio"]
    vm_walk = data["projections"]["vm_settled_walk"]
    b85_skl = data["projections"]["block85_combine"]["models"]["skylake"]
    b85_obs = data["projections"]["block85_combine"]["observed_reference"]
    st = data["machine_observations"]["station_accounting"]
    td = data["machine_observations"]["topdown_slots"]["modes"]["10t_stream"]["stages"]
    cc = evals["count_calibration_disjoint_holdout"]
    oracle = data["extensions"]["oracle_contrasts"]

    lines = [
        "## Generated evidence summary (no-JavaScript fallback)",
        "",
        f"Generated deterministically from pinned versioned artifacts against **v{proj['current_version']}** "
        f"(`{proj['current_commit'][:8]}`, inputs digest `{proj['inputs_digest'][:12]}`). "
        f"**Status:** {prov['summary_counts']['effective_on_target']['invalidated']} of "
        f"{prov['summary_counts']['total_prices']} registered cost-map prices (v{prov['cost_map_profile_release']}) "
        f"are invalidated on `{prov['target_ref']}` and "
        f"{prov['summary_counts']['effective_on_target']['unknown']} could not be checked; the v0.5.24 ideal-parts oracle receipt is `{prov['oracle_receipt']['live_state']}`.",
        "",
        *render_release_summary(data["releases"]),
        *render_predictive_summary(prov["predictive_account"]),
        "### A. Forecast accuracy (five matched historical i9 CPU-ratio cells)",
        "",
        f"Archived worked example from `step5-comparison.tsv` (not a claim about v{proj['current_version']}): "
        f"Old R4 MAE is **{cpu['summary']['mae_pp']['r4']:.3f} pp**; the frozen distillate projector MAE is "
        f"**{cpu['summary']['mae_pp']['distillate_projector']:.3f} pp** "
        f"({cpu['summary']['mae_reduction_pct']:.1f}% lower). Neither correctly predicted the CPU-cost increase on 0.5.1 lazy workers. "
        f"{cpu['hindsight_note']}",
        "",
        "| Cell | Workers | Measured (95% CI) | Old R4 | Projector | Direction (Projector) |",
        "|---|---|---:|---:|---:|---|",
    ]
    for c in cpu["cells"]:
        d_txt = "match" if c["direction_ok"]["distillate_projector"] else "wrong sign"
        lines.append(
            f"| {c['label']} | {c['workers']} | {c['measured']:.4f} [{c['ci95'][0]:.4f}, {c['ci95'][1]:.4f}] | "
            f"{c['predictions']['r4']:.4f} | {c['predictions']['distillate_projector']:.4f} | {d_txt} |"
        )

    lines += [
        "",
        "### B. Static computation projections (VM archive and block 85 combine)",
        "",
        f"- **VM settled walk (233 Open blocks, warm, 1T):** core issue floor {vm_walk['core_issue_floor_us']} µs, "
        f"memory replay {vm_walk['memory_replay_us']} µs, dependent span {vm_walk['dependent_span_us']} µs, "
        f"full-overlap estimate {vm_walk['full_overlap_us']} µs, no-overlap bound {vm_walk['no_overlap_upper_us']} µs; "
        f"measured minimum {vm_walk['measured_min_us']} µs (MAE **{vm_walk['mae_vs_min_us']} µs**; phase-aware replay 1.30× → 1.028×). {PHASE_AWARE_NOTE}",
        f"- **Archived block 85 combined projector, retrospective replay (Skylake dispatch 4 @ 3.5 GHz):** "
        f"core {b85_skl['all']['core_us']} µs, memory replay {b85_skl['all']['mem_us']} µs, "
        f"miss penalty {b85_skl['all']['miss_penalty_us']} µs (replay minus all-L1), "
        f"overlap {b85_skl['all']['overlap_us']} µs, core plus miss penalty {b85_skl['all']['serial_us']} µs "
        f"({b85_skl['all']['dominant']}). Separate observed VM block 85 walk: min {b85_obs['min_us']} µs, "
        f"p25 {b85_obs['p25_us']} µs, median {b85_obs['median_us']} µs. "
        f"{data['projections']['block85_combine']['validation_note']}",
        "",
        "### C. Hardware stage slots and station accounting (v0.5.33, i9, Wikidata ×4, 10T streaming)",
        "",
        f"- **Worker station accounting (8 workers):** average timed stages **{st['worker_timed_stages_ms']} ms** "
        f"({st['worker_timed_share_pct']}%) and `other_overhead` accounting residual **{st['worker_other_overhead_residual_ms']} ms** "
        f"(mean worker span {st['worker_mean_span_ms']} ms; scanner service {st['scanner_service_ms']} ms, binding station: {st['binding_station']}). "
        "This residual is an accounting residual attributed to waiting on the scanner, not a directly measured memory stall.",
        "",
        "Stage times are summed over all threads, so a stage can exceed the elapsed time.",
        "",
        "| Stage | Summed time, median (ms) | Retiring % | Front-end % | Back-end % | Bad spec % | IPC |",
        "|---|---:|---:|---:|---:|---:|---:|",
    ]
    for s in td:
        lines.append(
            f"| {s['label']} | {s['wall_ms_med']:.1f} | {s['retiring_pct']:.1f}% | "
            f"{s['fe_bound_pct']:.1f}% | {s['be_bound_pct']:.1f}% | {s['bad_spec_pct']:.1f}% | {s['ipc']:.2f} |"
        )

    lines += [
        "",
        "### D. Held-out count calibration, oracle contrasts and source lineage",
        "",
        f"- **Count calibration (29 Dec, disjoint w00–05 → w06–11, 115 blocks):** "
        f"{cc['summary']['decision']}",
        f"- **Ideal-parts oracle screen (v0.5.24, `{oracle['baseline_commit'][:8]}`, status `{oracle['live_state']}`):** "
        f"{oracle['rounds']} paired rounds; complementary oracle interactions on "
        + ", ".join(f"{p['pair']} (I = {p['interaction_log']:+.3f})" for p in oracle["complementary_pairs"])
        + ". Oracle room is counterfactual opportunity, not a predicted implementation cost.",
        "",
        "| Section | Rendered fields | Versioned source | Producing command |",
        "|---|---|---|---|",
    ]
    for row in data["source_lineage"]:
        lines.append(
            f"| {row['section']} | {row['field']} | `{row['source_path']}` | `{row['command']}` |"
        )
    lines.append("")
    return "\n".join(lines)


def write_outputs(root: Path, ref: str, out_json: Path, out_md: Path | None) -> dict[str, Any]:
    """Build and write the JSON readout and optional no-JS Markdown summary."""
    data = build_readout(root=root, ref=ref)
    out_json.parent.mkdir(parents=True, exist_ok=True)
    out_json.write_text(json.dumps(data, indent=2, sort_keys=False) + "\n", encoding="utf-8")
    if out_md is not None:
        out_md.parent.mkdir(parents=True, exist_ok=True)
        out_md.write_text(render_markdown_summary(data), encoding="utf-8")
    return data


def main(argv: list[str] | None = None) -> int:
    """CLI entry point for generating the performance-model readout assets."""
    parser = argparse.ArgumentParser(description="Export mibz2 performance-model readout JSON and summary Markdown.")
    parser.add_argument("--ref", default="HEAD", help="Git ref against which provenance is evaluated (default: HEAD).")
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT, help="Output JSON path.")
    parser.add_argument("--md", type=Path, default=DEFAULT_MD, help="Output Markdown summary snippet path.")
    parser.add_argument("--no-md", action="store_true", help="Skip writing the Markdown summary snippet.")
    args = parser.parse_args(argv)
    write_outputs(ROOT, args.ref, args.out, None if args.no_md else args.md)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
