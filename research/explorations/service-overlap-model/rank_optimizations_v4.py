#!/usr/bin/env python3
"""Rank candidate optimizations by uncertainty-surviving exposed wall-time reduction under v4."""
from __future__ import annotations

import json
import math
import random
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import data_loader as dl
import models as M_v2
import models_v4 as M4

EVAL_PATH = HERE / "results/v4_evaluation.json"
OUT_PATH = HERE / "results/v4_optimization_ranking.json"
SEED = 20270105
LAYOUT_FLOOR_PCT = 3.0
MC_DRAWS = 20


def _ci90(vals: list[float]) -> tuple[float, float]:
    s = sorted(vals)
    return s[max(0, int(0.05 * (len(s) - 1)))], s[min(len(s) - 1, int(0.95 * (len(s) - 1)))]


def main() -> None:
    training = dl.load_training_i9()
    base_mp, _ = M_v2._fit_params_from_training(training)
    all_obs = M4.load_fit_observations()
    counts = {
        n: dl.load_block_counts(n)
        for n in ("x1", "x4", "c02", "c05", "text8", "pattern-gen", "pattern", "text", "records", "random", "runs", "onebyte")
    }
    full_sc = M4.fit_lfco_scalars_v4(None, None, all_obs, counts, base_mp)
    mp4 = M4.MachineParamsV4(base=base_mp, sc=full_sc, name="i9-10900K")

    ev = json.loads(EVAL_PATH.read_text()) if EVAL_PATH.exists() else {}
    wiki_mape = ev.get("family_scores", {}).get("F_wikidata_dec", {}).get("decoupled_v4", {}).get("mape_pct", 10.0)
    paired_residual_sigma_pct = max(2.0, 0.25 * float(wiki_mape))

    rng = random.Random(SEED)
    draws = [M4.draw_uncertain_params_v4(mp4, rng) for _ in range(MC_DRAWS)]

    candidates: list[dict[str, Any]] = [
        {
            "id": "c4_whole_first_touch_thp_extent",
            "title": "C4 whole-output 2 MiB THP / extent admission (-55% fresh-page first-touch)",
            "file": "x4", "contract": "whole", "threads": 12, "pinned": False, "sink": "none",
            "kw": {"kernel_touch_scale": 0.45},
            "is_control": False, "open_pr_overlap": "check whole-output-provisioning / #4153",
            "falsification": "12T decode_parallel x4 kernel sys/fault time drops >45% and wall ratio < 0.88.",
        },
        {
            "id": "segmented_l3_admission_pattern_gen",
            "title": "Segmented L3-bounded concurrency cap in inmem pool (pattern-gen 10T->4T)",
            "file": "pattern-gen", "contract": "inmem_lent", "threads": 10, "pinned": False, "sink": "hash",
            "kw": {"threads_override": 4},
            "is_control": False, "open_pr_overlap": "distinct from #4245 (stream) / #4250 (sparse open); check par_fused",
            "falsification": "10T pattern-gen wall drops from 27.95 toward ~21.5 ms and CPU drops >50%.",
        },
        {
            "id": "segmented_l3_admission_text8",
            "title": "Segmented L3-bounded concurrency cap in inmem pool (text8 memory 10T->4T)",
            "file": "text8", "contract": "memory", "threads": 10, "pinned": False, "sink": "ends",
            "kw": {"threads_override": 4},
            "is_control": False, "open_pr_overlap": "distinct from #4245 (stream)",
            "falsification": "10T text8 memory wall drops from 149.4 toward ~104 ms with CPU -55%.",
        },
        {
            "id": "inmem_read_copy_reduction_60pct",
            "title": "Direct-into-caller-buf / fused Read copy (-60% caller copy & extra WS on 10T inmem-Read)",
            "file": "x4", "contract": "inmem_read", "threads": 10, "pinned": True, "sink": "hash",
            "kw": {"read_copy_scale": 0.40},
            "is_control": False, "open_pr_overlap": "none",
            "falsification": "10T inmem-Read x4 closes gap to inmem-lent (122.9 -> ~111 ms).",
        },
        {
            "id": "stream_scanner_accel_35pct",
            "title": "Streaming scanner acceleration (-35% serial scan work)",
            "file": "x4", "contract": "stream", "threads": 10, "pinned": True, "sink": "hash",
            "kw": {"scan_scale": 0.65},
            "is_control": False, "open_pr_overlap": "related to #4233 (stream-critpath)",
            "falsification": "10T stream x4 wall ratio < 0.90 and scanner busy share falls.",
        },
        {
            "id": "worker_cut_15pct_inmem_ends",
            "title": "Worker CPU cut (-15%) on endpoint-touch 10T inmem-lent",
            "file": "x4", "contract": "inmem_lent", "threads": 10, "pinned": True, "sink": "ends",
            "kw": {"worker_scale": 0.85},
            "is_control": False, "open_pr_overlap": "none",
            "falsification": "10T inmem-lent (ends) wall drops alongside CPU.",
        },
        {
            "id": "l3_bounded_ready_frontier_8mib",
            "title": "L3-bounded ready frontier (cap 8 MiB on hashed 10T inmem-Read)",
            "file": "x4", "contract": "inmem_read", "threads": 10, "pinned": True, "sink": "hash",
            "kw": {"ready_mib_cap_override": 8.0},
            "is_control": False, "open_pr_overlap": "related to #4271 (LOSS on json-x16)",
            "falsification": "Caller DRAM miss time falls without starving workers.",
        },
        {
            "id": "CTRL_inmem_hash_worker_cut_11pct_4271",
            "title": "[KNOWN_DIAGNOSTIC #4271/#4289] Worker -11% CPU cut on hashed 10T inmem-lent",
            "file": "x4", "contract": "inmem_lent", "threads": 10, "pinned": True, "sink": "hash",
            "kw": {"worker_scale": 0.89},
            "is_control": True, "open_pr_overlap": "PR #4271 / #4289 LOSS (DO NOT REPEAT)",
            "falsification": "Expected MASKED by caller full-byte hash (~0-2% wall saving vs -11% CPU).",
        },
        {
            "id": "CTRL_stream_worker_cut_15pct",
            "title": "[CONTROL] Worker-only -15% CPU cut on ordinary 10T stream",
            "file": "x4", "contract": "stream", "threads": 10, "pinned": True, "sink": "hash",
            "kw": {"worker_scale": 0.85},
            "is_control": True, "open_pr_overlap": "none",
            "falsification": "Expected MASKED by serial scanner.",
        },
        {
            "id": "CTRL_widen_window_4x_hash",
            "title": "[CONTROL] Widen ready-queue window 4x on hashed 10T inmem-lent",
            "file": "x4", "contract": "inmem_lent", "threads": 10, "pinned": True, "sink": "hash",
            "kw": {"window_scale": 4.0, "unread_scale": 4.0},
            "is_control": True, "open_pr_overlap": "wait-reasons lever",
            "falsification": "Expected NEGATIVE/ZERO due to consumer L3 eviction.",
        },
    ]

    def run_cand(m_p: M4.MachineParamsV4, cand: dict[str, Any]):
        kw = dict(cand["kw"])
        t1 = kw.pop("threads_override", cand["threads"])
        r0 = M4.predict_model_v4("decoupled_v4", cand["contract"], cand["threads"], counts[cand["file"]], m_p,
                                 sink=cand["sink"], pinned=cand["pinned"])
        r1 = M4.predict_model_v4("decoupled_v4", cand["contract"], t1, counts[cand["file"]], m_p,
                                 sink=cand["sink"], pinned=cand["pinned"], **kw)
        return r0, r1

    ranked = []
    for cand in candidates:
        r0, r1 = run_cand(mp4, cand)
        save_ms = r0.wall_ms - r1.wall_ms
        save_pct = 100.0 * save_ms / r0.wall_ms
        mc_pcts = [100.0 * (d0.wall_ms - d1.wall_ms) / d0.wall_ms for dm in draws for d0, d1 in [run_cand(dm, cand)]]
        mc_lo, mc_hi = _ci90(mc_pcts)
        mc_hw = 0.5 * (mc_hi - mc_lo)
        tot_hw = math.sqrt(mc_hw ** 2 + (1.645 * paired_residual_sigma_pct) ** 2 + LAYOUT_FLOOR_PCT ** 2)
        lo_90 = save_pct - tot_hw
        hi_90 = save_pct + tot_hw
        sigma_eff = max(0.5, tot_hw / 1.645)
        p_win = 0.5 * (1.0 + math.erf(save_pct / (sigma_eff * math.sqrt(2.0))))
        ranked.append({
            "id": cand["id"],
            "title": cand["title"],
            "is_control": cand["is_control"],
            "open_pr_overlap": cand["open_pr_overlap"],
            "target": f"{cand['file']} / {cand['contract']} @ {cand['threads']}T (pin={cand['pinned']}, sink={cand['sink']})",
            "base_wall_ms": round(r0.wall_ms, 2),
            "new_wall_ms": round(r1.wall_ms, 2),
            "saving_ms": round(save_ms, 2),
            "saving_pct": round(save_pct, 2),
            "mc_ci90_pct": [round(mc_lo, 2), round(mc_hi, 2)],
            "total_ci90_pct": [round(lo_90, 2), round(hi_90, 2)],
            "survives_uncertainty": lo_90 > 0.0,
            "prob_win": round(p_win, 3),
            "delta_cpu_ms": round(r1.total_cpu_ms - r0.total_cpu_ms, 2),
            "falsification": cand["falsification"],
        })

    ranked.sort(key=lambda r: (not r["is_control"], r["survives_uncertainty"], r["total_ci90_pct"][0], r["saving_pct"]), reverse=True)
    out = {
        "schema": 4,
        "measurement_kind": "MODEL_PROJECTION_WITH_UNCERTAINTY",
        "source_eval_verdict": ev.get("verdict", "UNKNOWN"),
        "wiki_lfco_mape_pct": wiki_mape,
        "paired_residual_sigma_pct": round(paired_residual_sigma_pct, 2),
        "layout_floor_pct": LAYOUT_FLOOR_PCT,
        "mc_draws": MC_DRAWS,
        "ranked": ranked,
    }
    OUT_PATH.write_text(json.dumps(out, indent=2) + "\n")
    print(f"{'Rank':>4s} {'Surv':>4s} {'Save%':>7s} {'90% CI%':>16s} {'p(win)':>6s}  Title")
    print("-" * 110)
    for i, r in enumerate(ranked, 1):
        ci_s = f"[{r['total_ci90_pct'][0]:+5.1f}, {r['total_ci90_pct'][1]:+5.1f}]"
        print(f"{i:4d} {'YES' if r['survives_uncertainty'] else 'no':>4s} {r['saving_pct']:+6.1f}% {ci_s:>16s} {r['prob_win']:6.2f}  {r['title']}")


if __name__ == "__main__":
    main()
