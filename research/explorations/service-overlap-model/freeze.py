#!/usr/bin/env python3
"""Freeze competing model predictions and falsification criteria BEFORE holdout evaluation.

Usage:
  python3 freeze.py         Fit on Training Set only, write frozen_predictions.json
  python3 freeze.py --check Verify frozen_predictions.json matches current code & training inputs
"""
from __future__ import annotations

import hashlib
import json
import random
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import data_loader as dl
import models as M

MODELS = ("additive", "occupancy_only", "ws_traffic", "overlap_aware")
OUT_PATH = HERE / "frozen_predictions.json"
SEED = 20270102
MC_DRAWS = 24  # exact uncoarsened discrete-event draws on headline cells

# Pre-registered falsification rules (evaluated identically on all 4 models)
FALSIFICATION_RULES = {
    "primary_metric": "mean_abs_pct_error (MAPE) across holdout groups H1-H4, unweighted by repetitions",
    "supported_condition": (
        "overlap_aware achieves lower MAPE than additive, occupancy_only, AND ws_traffic on "
        ">= 3 of 4 core i9 holdout groups (H1_text8, H2_december, H3_diverse_inmem, H4_history_v0543), "
        "AND achieves <= 10% MAPE on H4_history_v0543 concurrency regimes, "
        "AND beats the old critical-path replay on H5 consume+100us direction/magnitude."
    ),
    "partial_condition": (
        "overlap_aware beats additive and occupancy_only overall (lower mean group MAPE) OR "
        "explains H5 interventions while missing H1/H2/H3/H4 by > 2% relative to ws_traffic."
    ),
    "not_supported_condition": (
        "Otherwise: if overlap_aware fails to beat simpler rivals across held-out workload "
        "families and concurrency regimes, emit NOT_SUPPORTED and stop optimization claims."
    ),
    "counterexample_threshold_pct": 10.0,
    "rival_loss_threshold_pct": 2.0,
    "layout_floor_pct": 3.0,
}


def _ci90(vals: list[float]) -> list[float]:
    s = sorted(vals)
    lo = s[max(0, int(0.05 * (len(s) - 1)))]
    hi = s[min(len(s) - 1, int(0.95 * (len(s) - 1)))]
    return [round(lo, 4), round(hi, 4)]


def _pred_entry(
    blocks: list[dict[str, int]],
    contract: str,
    threads: int,
    mp: M.MachineParams,
    draws: list[M.MachineParams] | None = None,
    **kwargs: Any,
) -> dict[str, Any]:
    out: dict[str, Any] = {}
    for mname in MODELS:
        res = M.predict_model(mname, contract, threads, blocks, mp, **kwargs)
        d = {
            "wall_ms": round(res.wall_ms, 4),
            "cpu_ms": round(res.total_cpu_ms, 4),
            "useful_work_ms": round(res.useful_work_ms, 4),
            "hidden_latency_ms": round(res.hidden_latency_ms, 4),
            "exposed_stall_ms": round(res.exposed_stall_ms, 4),
            "queue_wait_ms": round(res.queue_wait_ms, 4),
            "mean_bw_gbs": round(res.mean_bw_gbs, 3),
            "llc_miss_est_millions": round(res.llc_miss_est_millions, 3),
            "engine": res.engine,
            "workers": res.workers,
            "joined_front": res.joined_front,
        }
        if mname == "overlap_aware":
            d["stall_parts"] = {k: round(v, 4) for k, v in res.stall_parts.items()}
            d["wait_parts"] = {k: round(v, 4) for k, v in res.wait_parts.items()}
            if draws is not None:
                ws_d = [M.predict_model("overlap_aware", contract, threads, blocks, dm, **kwargs).wall_ms for dm in draws]
                d["wall_ci90_ms"] = _ci90(ws_d)
        out[mname] = d
    return out


def _serialize_mp(mp: M.MachineParams) -> dict[str, Any]:
    return {
        k: v
        for k, v in mp.__dict__.items()
        if k not in ("cal_modes", "raw_cal_modes")
    }


def build_frozen() -> dict[str, Any]:
    training = dl.load_training_i9()
    vm_anchor = dl.load_vm_anchor()
    i9_mp, fit_info = M._fit_params_from_training(training)
    vm_mp = M.make_vm_params(i9_mp, vm_anchor)

    rng = random.Random(SEED)
    i9_draws = [M.draw_uncertain_params(i9_mp, rng) for _ in range(MC_DRAWS)]
    vm_draws = [M.draw_uncertain_params(vm_mp, rng) for _ in range(MC_DRAWS)]

    # Pre-load exact block counts (NOTE: counts are input descriptions, NOT measured times!)
    counts_cache: dict[str, list[dict[str, int]]] = {}
    for name in (
        "x1", "x4", "c00", "c01", "c02", "c03", "c04", "c05", "c06",
        "text8", "text-x8", "text", "runs", "pattern", "pattern-gen",
        "records", "random", "onebyte",
    ):
        counts_cache[name] = dl.load_block_counts(name)

    frozen: dict[str, Any] = {
        "schema": 1,
        "measurement_kind_training": "PHYSICAL_I9 + VM_MEASURED(anchor:records.bz2)",
        "release_anchor": "v0.5.43",
        "seed": SEED,
        "mc_draws": MC_DRAWS,
        "code_sha256": {
            fn: dl.sha256_file(HERE / fn)
            for fn in ("data_loader.py", "models.py", "freeze.py")
        },
        "training_sources_sha256": training["sources"],
        "vm_anchor_sha256": dl.sha256_file(HERE / "results/vm_anchor.json"),
        "fit_info": fit_info,
        "i9_params": _serialize_mp(i9_mp),
        "vm_params": _serialize_mp(vm_mp),
        "falsification_rules": FALSIFICATION_RULES,
        "notes": {
            "c01_c06_counts": "Uniform split of exact aggregate counts from research/cost-map/demand/frozen.json (0 refused blocks).",
            "c07_excluded": "No block counts checked into repository; excluded cleanly.",
            "json_x16_excluded": "No block counts checked into repository; excluded cleanly (noted qualitatively in #4289).",
            "text8_identity": "2x local text-x8.bz2 (128 blocks, 127.00 MB vs SCT plan.json 127,002,912 B).",
        },
        "predictions": {},
    }

    preds: dict[str, Any] = {}

    # H1: text8 held-out workload family (all 128 blocks refused!)
    h1: list[dict[str, Any]] = []
    h1_specs = [("one", 1)] + [(c, t) for c in ("stream", "memory", "whole") for t in (1, 2, 4, 10, 20)]
    for contract, t in h1_specs:
        sk = "none" if contract in ("one", "whole") else "ends"
        use_draws = i9_draws if (contract in ("stream", "memory", "whole") and t in (2, 10)) else None
        h1.append({
            "file": "text8",
            "contract": contract,
            "threads": t,
            "sink": sk,
            "models": _pred_entry(counts_cache["text8"], contract, t, i9_mp, draws=use_draws, sink=sk),
        })
    preds["H1_text8"] = h1

    # H2a: SCT December files (c00, c01, c02, c03, c04, c06; c05 was in training walls for v43 edge only)
    h2_sct: list[dict[str, Any]] = []
    for fn in ("c00", "c01", "c02", "c03", "c04", "c06"):
        for contract, t in [("one", 1)] + [(c, tt) for c in ("stream", "memory", "whole") for tt in (2, 4, 10, 20)]:
            sk = "none" if contract in ("one", "whole") else "ends"
            h2_sct.append({
                "file": fn,
                "contract": contract,
                "threads": t,
                "sink": sk,
                "synthetic_block_split": fn in ("c01", "c06"),
                "models": _pred_entry(counts_cache[fn], contract, t, i9_mp, sink=sk),
            })
    preds["H2_sct_december"] = h2_sct

    # H2b: critical-path-model held-out files c00, c03, c04 (1..20T)
    h2_cpm: list[dict[str, Any]] = []
    for fn in ("c00", "c03", "c04"):
        for contract in ("stream", "memory", "whole"):
            sk = "none" if contract == "whole" else "ends"
            for t in (1, 2, 4, 10, 20):
                use_draws = i9_draws if (t in (2, 10) and fn == "c00") else None
                h2_cpm.append({
                    "file": fn,
                    "contract": contract,
                    "threads": t,
                    "sink": sk,
                    "models": _pred_entry(counts_cache[fn], contract, t, i9_mp, draws=use_draws, sink=sk),
                })
    preds["H2_cpm_december"] = h2_cpm

    # H2c: busy-neighbours c04 & cache-or-traffic c04 (held-out file!)
    c04 = counts_cache["c04"]
    bn_c04_preds: dict[str, Any] = {}
    for arm, (contract, t, nb) in {
        "five": ("memory", 5, None),
        "five beside spinning": ("memory", 5, M.Neighbour("spin", 5)),
        "five beside a decode": ("memory", 5, M.Neighbour("decode", 5, decode_footprint_mib=10.0, decode_base_gbs=3.0)),
        "ten": ("memory", 10, None),
        "four": ("stream", 4, None),
        "four beside a decode": ("stream", 4, M.Neighbour("decode", 5, decode_footprint_mib=10.0, decode_base_gbs=3.0)),
    }.items():
        # Note: force pool=4 (5 threads) for "five*" arms via pinned=False, threads=2? No, use exact cpu_rate ratio below + full sim for 4/10
        if arm.startswith("five"):
            # Direct 5-core WS/traffic rate comparison on c04 Open blocks
            full_c04 = [b for b in c04 if b["n"] >= M.FULL_ROWS]
            mean_ws = (sum(M.open_scratch_bytes(b["m"], b["n"], b["strips"], b["out"]) for b in full_c04) / len(full_c04)) / (1 << 20)
            bs = M.BlockSpec(0, 0, 0, 0, 0, int(mean_ws * (1 << 20)), False, True, 0.48, 0.16, 0.36, 0.0, 0.0, 0.0)
            ws5 = 5.0 * (mean_ws + 0.72)
            cm0_d, *_ = M._compute_ws_traffic_rates(5.0, ws5, 2.0, None, i9_mp, "memory", bs, True)
            cm1_d, *_, bw_d, m_d = M._compute_ws_traffic_rates(5.0, ws5, 2.0, nb, i9_mp, "memory", bs, True)
            cm0_c, *_ = M._compute_ws_traffic_rates(5.0, ws5, 2.0, None, i9_mp, "memory", bs, False)
            cm1_c, *_ = M._compute_ws_traffic_rates(5.0, ws5, 2.0, nb, i9_mp, "memory", bs, False)
            occ_r = 1.0 if (nb is None or nb.kind == "spin") else (M._slowdown_occ(10.0, i9_mp) / M._slowdown_occ(5.0, i9_mp))
            bn_c04_preds[arm] = {
                "additive": {"rise_over_five": 0.0},
                "occupancy_only": {"rise_over_five": round(occ_r - 1.0, 4)},
                "ws_traffic": {"rise_over_five": round(cm1_c / cm0_c - 1.0, 4)},
                "overlap_aware": {"rise_over_five": round(cm1_d / cm0_d - 1.0, 4), "bw_gbs": round(bw_d, 2)},
            }
        else:
            r_base = _pred_entry(c04, contract, t, i9_mp, sink="ends", nb=nb)
            bn_c04_preds[arm] = {m: {"cpu_ms": r_base[m]["cpu_ms"], "wall_ms": r_base[m]["wall_ms"]} for m in MODELS}
    preds["H2_bn_c04"] = bn_c04_preds

    cot_c04_preds: dict[str, Any] = {}
    full_c04 = [b for b in c04 if b["n"] >= M.FULL_ROWS]
    mean_ws_c04 = (sum(M.open_scratch_bytes(b["m"], b["n"], b["strips"], b["out"]) for b in full_c04) / len(full_c04)) / (1 << 20)
    bs_c04 = M.BlockSpec(0, 0, 0, 0, 0, int(mean_ws_c04 * (1 << 20)), False, True, 0.48, 0.16, 0.36, 0.0, 0.0, 0.0)
    ws5_c04 = 5.0 * (mean_ws_c04 + 0.72)
    cm0_c_c04, *_ = M._compute_ws_traffic_rates(5.0, ws5_c04, 2.0, None, i9_mp, "memory", bs_c04, False)
    cm0_d_c04, *_ = M._compute_ws_traffic_rates(5.0, ws5_c04, 2.0, None, i9_mp, "memory", bs_c04, True)
    for arm, nb in [
        ("alone", None),
        ("decode", M.Neighbour("decode", 5, decode_footprint_mib=10.0, decode_base_gbs=3.0)),
        ("hold 1", M.Neighbour("hold", 5, hold_mib=1.0)),
        ("hold 4", M.Neighbour("hold", 5, hold_mib=4.0)),
        ("hold 8", M.Neighbour("hold", 5, hold_mib=8.0)),
        ("hold 12", M.Neighbour("hold", 5, hold_mib=12.0)),
        ("hold 16", M.Neighbour("hold", 5, hold_mib=16.0)),
        ("move 5", M.Neighbour("move", 5, move_gbs=5.0)),
        ("move 10", M.Neighbour("move", 5, move_gbs=10.0)),
        ("move 20", M.Neighbour("move", 5, move_gbs=20.0)),
        ("move 30", M.Neighbour("move", 5, move_gbs=30.0)),
    ]:
        cm1_c, *_ = M._compute_ws_traffic_rates(5.0, ws5_c04, 2.0, nb, i9_mp, "memory", bs_c04, False)
        cm1_d, *_, bw1, m1 = M._compute_ws_traffic_rates(5.0, ws5_c04, 2.0, nb, i9_mp, "memory", bs_c04, True)
        occ_r = 0.0 if (nb is None or nb.kind != "decode") else (M._slowdown_occ(10.0, i9_mp) / M._slowdown_occ(5.0, i9_mp) - 1.0)
        cot_c04_preds[arm] = {
            "additive": {"rise": 0.0},
            "occupancy_only": {"rise": round(occ_r, 4)},
            "ws_traffic": {"rise": round(cm1_c / cm0_c_c04 - 1.0, 4)},
            "overlap_aware": {"rise": round(cm1_d / cm0_d_c04 - 1.0, 4), "bw_gbs": round(bw1, 2), "miss_rate_m_per_s": round(m1, 2)},
        }
    preds["H2_cot_c04"] = cot_c04_preds

    # H3: diverse corpora lent & Read (hash consumer)
    h3: list[dict[str, Any]] = []
    for corp in ("text", "runs", "pattern", "pattern-gen", "records", "random", "onebyte"):
        for contract in ("inmem_lent", "inmem_read"):
            for t, pinned in ((2, False), (3, False), (3, True), (4, True), (10, False)):
                h3.append({
                    "corpus": corp,
                    "contract": contract,
                    "threads": t,
                    "pinned": pinned,
                    "sink": "hash",
                    "models": _pred_entry(counts_cache[corp], contract, t, i9_mp, sink="hash", pinned=pinned),
                })
    preds["H3_diverse_inmem"] = h3

    # H4: 0.5.43 History concurrency sweeps (1, 2, 4, 8, 10 pinned; 12, 16, 20 unpinned per runs.jsonl)
    h4: list[dict[str, Any]] = []
    for contract, sink in [("stream", "hash"), ("whole", "none"), ("inmem_lent", "hash"), ("inmem_read", "hash")]:
        corps = ("wikidata", "wikidata-x4") if contract.startswith("inmem") else ("wikidata",)
        for corp in corps:
            for t in (1, 2, 4, 8, 10, 12, 16, 20):
                is_pin = (t <= 10) and not contract.startswith("inmem")
                h4.append({
                    "file": corp,
                    "contract": contract,
                    "threads": t,
                    "pinned": is_pin,
                    "sink": sink,
                    "models": _pred_entry(counts_cache["x1" if corp == "wikidata" else "x4"], contract, t, i9_mp, sink=sink, pinned=is_pin),
                })
    preds["H4_history_v0543"] = h4

    # H5: causal & consumer-residency interventions
    h5: dict[str, Any] = {}
    cpm_iv_preds: list[dict[str, Any]] = []
    for iv_id, contract, t, fn, kw in [
        ("refuse-29", "stream", 10, "c00", {"limit_pct": 29, "sink": "ends"}),
        ("refuse-29", "memory", 10, "c00", {"limit_pct": 29, "sink": "ends"}),
        ("refuse-29", "whole", 10, "c00", {"limit_pct": 29, "sink": "none"}),
        ("refuse-29", "stream", 10, "c04", {"limit_pct": 29, "sink": "ends"}),
        ("scan+100us", "stream", 2, "c04", {"scan_us": 100.0, "sink": "ends"}),
        ("scan+100us", "stream", 4, "c04", {"scan_us": 100.0, "sink": "ends"}),
        ("scan+100us", "stream", 10, "c04", {"scan_us": 100.0, "sink": "ends"}),
        ("work+200us", "stream", 2, "c04", {"work_us": 200.0, "sink": "ends"}),
        ("work+200us", "stream", 10, "c04", {"work_us": 200.0, "sink": "ends"}),
        ("work+200us", "memory", 2, "c04", {"work_us": 200.0, "sink": "ends"}),
        ("work+200us", "memory", 10, "c04", {"work_us": 200.0, "sink": "ends"}),
        ("work+200us", "whole", 2, "c04", {"work_us": 200.0, "sink": "none"}),
        ("work+200us", "whole", 10, "c04", {"work_us": 200.0, "sink": "none"}),
        ("consume+100us", "stream", 10, "c04", {"consume_us": 100.0, "sink": "ends"}),
        ("consume+100us", "memory", 10, "c04", {"consume_us": 100.0, "sink": "ends"}),
    ]:
        base_kw = {k: v for k, v in kw.items() if k not in ("limit_pct", "scan_us", "work_us", "consume_us")}
        row_d: dict[str, Any] = {"id": iv_id, "contract": contract, "threads": t, "file": fn, "deltas_ms": {}}
        for mname in ("occupancy_only", "ws_traffic", "overlap_aware"):
            w0 = M.predict_model(mname, contract, t, counts_cache[fn], i9_mp, **base_kw).wall_ms
            w1 = M.predict_model(mname, contract, t, counts_cache[fn], i9_mp, **kw).wall_ms
            row_d["deltas_ms"][mname] = round(w1 - w0, 4)
        row_d["deltas_ms"]["additive"] = 0.0
        cpm_iv_preds.append(row_d)
    h5["cpm_interventions"] = cpm_iv_preds

    # wait-reasons predictions (ends vs hash, both limits x4, window x4, unread x4)
    wr_preds: dict[str, Any] = {}
    for fn in ("x4", "c05"):
        blks = counts_cache[fn]
        for sink in ("ends", "hash"):
            for lbl, kw in [
                ("base", {}),
                ("both_x4", {"window_scale": 4.0, "unread_scale": 4.0}),
                ("window_x4", {"window_scale": 4.0}),
                ("unread_x4", {"unread_scale": 4.0}),
            ]:
                r_d = M.predict_model("overlap_aware", "inmem_lent", 10, blks, i9_mp, sink=sink, **kw)
                r_c = M.predict_model("ws_traffic", "inmem_lent", 10, blks, i9_mp, sink=sink, **kw)
                r_b = M.predict_model("occupancy_only", "inmem_lent", 10, blks, i9_mp, sink=sink, **kw)
                wr_preds[f"{fn}_{sink}_{lbl}"] = {
                    "overlap_aware": r_d.as_dict(),
                    "ws_traffic_wall_ms": round(r_c.wall_ms, 4),
                    "occupancy_only_wall_ms": round(r_b.wall_ms, 4),
                }
    h5["wait_reasons"] = wr_preds

    # Retrospective out-of-sample checks (#4258 joined-front PASS; #4243/#4289 10T hashed-caller worker cut masked)
    x4_b = counts_cache["x4"]
    r4258_old = M.predict_model("overlap_aware", "inmem_lent", 2, x4_b, i9_mp, sink="hash", joined_override=False)
    r4258_new = M.predict_model("overlap_aware", "inmem_lent", 2, x4_b, i9_mp, sink="hash", joined_override=True)
    r4243_base = M.predict_model("overlap_aware", "inmem_lent", 10, x4_b, i9_mp, sink="hash")
    r4243_cut = M.predict_model("overlap_aware", "inmem_lent", 10, x4_b, i9_mp, sink="hash", worker_scale=0.89)
    r4243_ends_base = M.predict_model("overlap_aware", "inmem_lent", 10, x4_b, i9_mp, sink="ends")
    r4243_ends_cut = M.predict_model("overlap_aware", "inmem_lent", 10, x4_b, i9_mp, sink="ends", worker_scale=0.89)
    h5["retrospective"] = {
        "pr4258_2t_joined_ratio": round(r4258_new.wall_ms / r4258_old.wall_ms, 4),
        "pr4243_10t_hash_worker_cut_ratio": round(r4243_cut.wall_ms / r4243_base.wall_ms, 4),
        "pr4243_10t_ends_worker_cut_ratio": round(r4243_ends_cut.wall_ms / r4243_ends_base.wall_ms, 4),
    }
    preds["H5_interventions"] = h5

    # H6: Planned controlled VM interventions on 4-core Xeon KVM devbox
    h6: dict[str, Any] = {"neighbours": {}, "consumer": {}, "concurrency": {}}
    tx8 = counts_cache["text-x8"]
    for lbl, nb in [
        ("none", None),
        ("spin", M.Neighbour("spin", 2)),
        ("hold_1", M.Neighbour("hold", 2, hold_mib=1.0)),
        ("hold_8", M.Neighbour("hold", 2, hold_mib=8.0)),
        ("hold_24", M.Neighbour("hold", 2, hold_mib=24.0)),
        ("hold_48", M.Neighbour("hold", 2, hold_mib=48.0)),
        ("move", M.Neighbour("move", 2, move_gbs=18.0)),
        ("decode", M.Neighbour("decode", 2, decode_footprint_mib=9.0, decode_base_gbs=2.0)),
    ]:
        h6["neighbours"][lbl] = _pred_entry(tx8, "inmem_lent", 2, vm_mp, sink="ends", nb=nb)
    for contract in ("stream", "inmem_lent", "inmem_read"):
        for sink, cus in (("ends", 0.0), ("hash", 0.0), ("slow_hash", 400.0)):
            eff_sink = "ends" if sink == "ends" else "hash"
            h6["consumer"][f"{contract}_{sink}"] = _pred_entry(
                tx8, contract, 2, vm_mp, sink=eff_sink, consume_us=cus
            )
    for corp in ("text-x8", "random", "runs", "pattern-gen"):
        cb = counts_cache[corp]
        for contract in ("stream", "whole", "inmem_lent", "inmem_read"):
            sk = "none" if contract == "whole" else "ends"
            for t in (1, 2, 3, 4):
                h6["concurrency"][f"{corp}_{contract}_{t}t"] = _pred_entry(
                    cb, contract, t, vm_mp, draws=vm_draws if (corp == "text-x8" and t in (2, 4)) else None, sink=sk
                )
    preds["H6_vm_interventions"] = h6

    frozen["predictions"] = preds
    return frozen


def main() -> None:
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--out", type=Path, default=OUT_PATH)
    ap.add_argument("--file", type=Path, default=None)
    args = ap.parse_args()
    target = args.file or args.out
    frozen = build_frozen()
    rendered = json.dumps(frozen, indent=1) + "\n"
    if args.check:
        if not target.exists():
            raise SystemExit(f"Missing {target}")
        if target.read_text() != rendered:
            raise SystemExit(f"{target.name} DOES NOT MATCH current code and training inputs")
        print(f"{target.name}: OK (exact deterministic match)")
        return
    target.write_text(rendered)
    print(f"Wrote {target} ({len(rendered)} bytes, sha256={dl.sha256_file(target)[:16]}...)")
    print("Fit info:", json.dumps(frozen["fit_info"], indent=2))
    print("Retrospective checks:", json.dumps(frozen["predictions"]["H5_interventions"]["retrospective"], indent=2))


if __name__ == "__main__":
    main()
