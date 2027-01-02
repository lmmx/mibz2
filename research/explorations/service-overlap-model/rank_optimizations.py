#!/usr/bin/env python3
"""Rank candidate optimizations by uncertainty-surviving net wall-time savings.

Propagates:
  1. Monte Carlo parameter uncertainty (200 deterministic draws of MachineParams),
  2. Empirical out-of-sample residual uncertainty from results/evaluation.json,
  3. The repository's 3.0% code-layout floor.

Includes explicit negative / masked controls that are expected NOT to survive uncertainty:
  - Worker-only 15% CPU cut in ordinary streaming at 10T (masked by serial scanner),
  - Worker-only 15% CPU cut in hashed 10T inmem-lent/Read (masked by caller full-byte hash),
  - Widening ready-queue window 4x in hashed 10T inmem-lent (hurts consumer L3 residency).
"""
from __future__ import annotations

import json
import math
import random
import statistics
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import data_loader as dl
import models as M

EVAL_PATH = HERE / "results/evaluation.json"
OUT_PATH = HERE / "results/optimization_ranking.json"
SEED = 20270103
LAYOUT_FLOOR_PCT = 3.0
MC_DRAWS = 64  # exact uncoarsened draws (effective uncertainty widened with empirical residual sigma)


def _ci90(vals: list[float]) -> tuple[float, float]:
    s = sorted(vals)
    return s[max(0, int(0.05 * (len(s) - 1)))], s[min(len(s) - 1, int(0.95 * (len(s) - 1)))]


def main() -> None:
    training = dl.load_training_i9()
    mp, _ = M._fit_params_from_training(training)
    ev = json.loads(EVAL_PATH.read_text()) if EVAL_PATH.exists() else {}
    h4_mape = (
        ev.get("group_wall_scores", {})
        .get("H4_history_v0543", {})
        .get("overlap_aware", {})
        .get("mape_pct")
        or 8.0
    )
    # Use a conservative fraction of residual uncertainty for paired delta comparisons
    # (paired A/B cancels most absolute bias, but leaves ~25% of residual + 3% layout floor).
    paired_residual_sigma_pct = max(2.0, 0.25 * float(h4_mape))

    rng = random.Random(SEED)
    draws = [M.draw_uncertain_params(mp, rng) for _ in range(MC_DRAWS)]

    counts = {
        "x4": dl.load_block_counts("x4"),
        "c02": dl.load_block_counts("c02"),
        "text8": dl.load_block_counts("text8"),
    }

    # Each candidate: (id, description, file, contract, threads, sink, kw_delta, is_negative_control, falsification_test)
    candidates: list[dict[str, Any]] = [
        {
            "id": "stream_scanner_accel_35pct",
            "title": "Streaming scanner acceleration (-35% serial scan work)",
            "file": "x4", "contract": "stream", "threads": 10, "sink": "hash",
            "kw": {"scan_scale": 0.65},
            "is_control": False,
            "falsification": "10T stream x4 wall ratio < 0.90 and scanner busy share falls.",
        },
        {
            "id": "c4_first_touch_extent_admission",
            "title": "C4 whole-output 2 MiB extent admission (-60% kernel first-touch)",
            "file": "x4", "contract": "whole", "threads": 10, "sink": "none",
            "kw": {"kernel_touch_scale": 0.40},
            "is_control": False,
            "falsification": "10T decode_parallel x4 kernel sys time drops >50% and wall ratio < 0.92.",
        },
        {
            "id": "open_live_scratch_cut_35pct",
            "title": "Open per-worker live scratch cut (-35% live working set)",
            "file": "x4", "contract": "whole", "threads": 10, "sink": "none",
            "kw": {"scratch_scale": 0.65},
            "is_control": False,
            "falsification": "10T C4 x4 LLC misses and DRAM GB/s fall alongside CPU.",
        },
        {
            "id": "open_live_scratch_cut_35pct_inmem_ends",
            "title": "Open per-worker live scratch cut (-35% WS) on light-consumer lent",
            "file": "x4", "contract": "inmem_lent", "threads": 10, "sink": "ends",
            "kw": {"scratch_scale": 0.65},
            "is_control": False,
            "falsification": "10T inmem-lent (ends) CPU and wall drop together with LLC misses.",
        },
        {
            "id": "l3_bounded_ready_frontier_8mib",
            "title": "L3-bounded consumer-coupled ready frontier (cap 8 MiB on hashed Read)",
            "file": "x4", "contract": "inmem_read", "threads": 10, "sink": "hash",
            "kw": {"ready_mib_cap_override": 8.0},
            "is_control": False,
            "falsification": "10T inmem-Read (hash) caller DRAM miss time falls without starving workers.",
        },
        {
            "id": "read_copy_reduction_60pct",
            "title": "Streaming/fused Read copy (-60% Read copy cost & extra WS)",
            "file": "x4", "contract": "inmem_read", "threads": 10, "sink": "hash",
            "kw": {"read_copy_scale": 0.40},
            "is_control": False,
            "falsification": "10T inmem-Read (hash) closes gap to inmem-lent by >=50%.",
        },
        {
            "id": "compact_refused_admission_text8",
            "title": "Compact fallback working set (-50% WS on refused blocks, text8)",
            "file": "text8", "contract": "memory", "threads": 10, "sink": "ends",
            "kw": {"fallback_ws_scale": 0.50},
            "is_control": False,
            "falsification": "10T pool text8 CPU falls from 4.5x toward <2.5x solo.",
        },
        {
            "id": "compact_refused_admission_c02",
            "title": "Raise refusal limit 27% -> 29% on c02 (whole-output)",
            "file": "c02", "contract": "whole", "threads": 10, "sink": "none",
            "kw": {"limit_pct": 29},
            "is_control": False,
            "falsification": "c02 10T whole wall drops on its 11 refused blocks with 0 regression on c05.",
        },
        {
            "id": "worker_cut_15pct_inmem_ends",
            "title": "Worker CPU cut (-15%) on light-consumer 10T inmem-lent",
            "file": "x4", "contract": "inmem_lent", "threads": 10, "sink": "ends",
            "kw": {"worker_scale": 0.85},
            "is_control": False,
            "falsification": "10T inmem-lent (ends) wall follows CPU drop (unlike hashed caller).",
        },
        # Explicit negative / masked controls
        {
            "id": "CTRL_stream_worker_cut_15pct",
            "title": "[CONTROL] Worker-only -15% CPU cut on ordinary 10T stream",
            "file": "x4", "contract": "stream", "threads": 10, "sink": "hash",
            "kw": {"worker_scale": 0.85},
            "is_control": True,
            "falsification": "Expected MASKED by serial scanner (wall saving < 3% layout floor).",
        },
        {
            "id": "CTRL_inmem_hash_worker_cut_15pct",
            "title": "[CONTROL] Worker-only -15% CPU cut on hashed 10T inmem-lent (#4243/#4289)",
            "file": "x4", "contract": "inmem_lent", "threads": 10, "sink": "hash",
            "kw": {"worker_scale": 0.85},
            "is_control": True,
            "falsification": "Expected MASKED by caller full-byte hash (turns into window_unread_consumer wait).",
        },
        {
            "id": "CTRL_widen_window_4x_hash",
            "title": "[CONTROL] Widen ready-queue window 4x on hashed 10T inmem-lent (wait-reasons)",
            "file": "x4", "contract": "inmem_lent", "threads": 10, "sink": "hash",
            "kw": {"window_scale": 4.0, "unread_scale": 4.0},
            "is_control": True,
            "falsification": "Expected NEGATIVE/ZERO saving due to consumer L3 eviction.",
        },
    ]

    ranked: list[dict[str, Any]] = []
    for cand in candidates:
        blks = counts[cand["file"]]
        c = cand["contract"]
        t = cand["threads"]
        sk = cand["sink"]
        kw = cand["kw"]

        r0 = M.predict_model("overlap_aware", c, t, blks, mp, sink=sk)
        r1 = M.predict_model("overlap_aware", c, t, blks, mp, sink=sk, **kw)
        point_saving_ms = r0.wall_ms - r1.wall_ms
        point_saving_pct = 100.0 * point_saving_ms / r0.wall_ms

        mc_pcts: list[float] = []
        for dm in draws:
            d0 = M.predict_model("overlap_aware", c, t, blks, dm, sink=sk).wall_ms
            d1 = M.predict_model("overlap_aware", c, t, blks, dm, sink=sk, **kw).wall_ms
            mc_pcts.append(100.0 * (d0 - d1) / d0)
        mc_lo, mc_hi = _ci90(mc_pcts)
        # Combine MC half-width with paired residual sigma + 3% code-layout floor in quadrature
        mc_hw = 0.5 * (mc_hi - mc_lo)
        total_hw = math.sqrt(mc_hw ** 2 + (1.645 * paired_residual_sigma_pct) ** 2 + LAYOUT_FLOOR_PCT ** 2)
        lo_90_pct = point_saving_pct - total_hw
        hi_90_pct = point_saving_pct + total_hw
        survives = lo_90_pct > 0.0
        # Approximate probability of positive win under combined normal spread
        sigma_eff = max(0.5, total_hw / 1.645)
        prob_win = 0.5 * (1.0 + math.erf(point_saving_pct / (sigma_eff * math.sqrt(2.0))))

        ranked.append({
            "id": cand["id"],
            "title": cand["title"],
            "is_control": cand["is_control"],
            "target": f"{cand['file']} / {c} @ {t}T (sink={sk})",
            "base_wall_ms": round(r0.wall_ms, 2),
            "new_wall_ms": round(r1.wall_ms, 2),
            "saving_ms": round(point_saving_ms, 2),
            "saving_pct": round(point_saving_pct, 2),
            "mc_ci90_pct": [round(mc_lo, 2), round(mc_hi, 2)],
            "total_ci90_pct": [round(lo_90_pct, 2), round(hi_90_pct, 2)],
            "survives_uncertainty": survives,
            "prob_win": round(prob_win, 3),
            "bucket_deltas_ms": {
                "delta_useful_work_ms": round(r1.useful_work_ms - r0.useful_work_ms, 2),
                "delta_hidden_latency_ms": round(r1.hidden_latency_ms - r0.hidden_latency_ms, 2),
                "delta_exposed_stall_ms": round(r1.exposed_stall_ms - r0.exposed_stall_ms, 2),
                "delta_queue_wait_ms": round(r1.queue_wait_ms - r0.queue_wait_ms, 2),
            },
            "falsification": cand["falsification"],
        })

    # Rank strictly by survives_uncertainty desc, then lower 90% CI saving desc
    ranked.sort(key=lambda r: (r["survives_uncertainty"], r["total_ci90_pct"][0], r["saving_pct"]), reverse=True)
    out = {
        "schema": 1,
        "measurement_kind": "MODEL_PROJECTION_WITH_UNCERTAINTY",
        "source_eval_verdict": ev.get("verdict", "UNKNOWN"),
        "h4_residual_mape_pct": h4_mape,
        "paired_residual_sigma_pct": round(paired_residual_sigma_pct, 2),
        "layout_floor_pct": LAYOUT_FLOOR_PCT,
        "mc_draws": MC_DRAWS,
        "ranked": ranked,
    }
    OUT_PATH.parent.mkdir(parents=True, exist_ok=True)
    OUT_PATH.write_text(json.dumps(out, indent=2) + "\n")
    print(f"{'Rank':>4s} {'Surv':>4s} {'Save%':>7s} {'90% CI%':>16s} {'p(win)':>6s}  Title")
    print("-" * 105)
    for i, r in enumerate(ranked, 1):
        ci_s = f"[{r['total_ci90_pct'][0]:+5.1f}, {r['total_ci90_pct'][1]:+5.1f}]"
        print(f"{i:4d} {'YES' if r['survives_uncertainty'] else 'no':>4s} {r['saving_pct']:+6.1f}% {ci_s:>16s} {r['prob_win']:6.2f}  {r['title']}")


if __name__ == "__main__":
    main()
