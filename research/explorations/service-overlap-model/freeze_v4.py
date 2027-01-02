#!/usr/bin/env python3
"""Freeze v4 LFCO predictions, blind interventions, VM predictions, and #4271 diagnostic BEFORE evaluation.

Preserves v1 (`PARTIAL`), v2 (`NOT_SUPPORTED`), and v3 (`NOT_SUPPORTED`) untouched.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import random
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import data_loader as dl
import interface_v4 as I4
import models as M_v2
import models_v4 as M4

OUT_PATH = HERE / "frozen_predictions_v4.json"
SEED = 202701024
MC_DRAWS = 16

FALSIFICATION_RULES_V4 = {
    "primary_metric": (
        "Unweighted mean absolute percentage error (MAPE) across the 5 LFCO workload families "
        "AND across the 3 concurrency regimes (C_low, C_mid, C_high_smt)."
    ),
    "supported_condition": (
        "decoupled_v4 achieves lower unweighted LFCO family MAPE AND lower concurrency MAPE than "
        "additive, occupancy_only, AND ws_traffic; beats v2 on H1_text8, H3_diverse_inmem, and H4_history_v0543; "
        "achieves <= 12% LFCO MAPE on F_wikidata_dec and <= 15% overall LFCO family MAPE; "
        "AND passes the #4271/#4289 KNOWN_DIAGNOSTIC (predicted worker-cut wall saving <= 4.0% when caller hashes every byte)."
    ),
    "partial_condition": (
        "decoupled_v4 beats additive and occupancy_only across LFCO families and concurrency regimes AND "
        "improves materially (>10 pp) over v2 on H1/H3/H4, AND passes #4271 diagnostic, while missing "
        "ws_traffic by <= 2% or exceeding 15% unweighted LFCO family MAPE."
    ),
    "not_supported_condition": (
        "Otherwise: if decoupled_v4 fails to beat simpler rivals under LFCO or produces a false-positive "
        "worker-cut wall win on the #4271/#4289 KNOWN_DIAGNOSTIC, emit NOT_SUPPORTED."
    ),
    "counterexample_threshold_pct": 10.0,
    "rival_loss_threshold_pct": 2.0,
    "layout_floor_pct": 3.0,
    "diagnostic_4271_max_false_pos_pct": 4.0,
}


def _ci90(vals: list[float]) -> list[float]:
    s = sorted(vals)
    return [round(s[max(0, int(0.05 * (len(s) - 1)))], 4), round(s[min(len(s) - 1, int(0.95 * (len(s) - 1)))], 4)]


def _pred_entry_v4(
    blocks: list[dict[str, int]],
    contract: str,
    threads: int,
    mp4: M4.MachineParamsV4,
    draws: list[M4.MachineParamsV4] | None = None,
    **kwargs: Any,
) -> dict[str, Any]:
    out: dict[str, Any] = {}
    for mname in M4.MODELS_V4:
        res = M4.predict_model_v4(mname, contract, threads, blocks, mp4, **kwargs)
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
            "copiers": res.copiers,
            "avail_cores": res.avail_cores,
            "open_blocks": res.open_blocks,
            "segmented_blocks": res.segmented_blocks,
            "joined_front": res.joined_front,
            "fresh_process": res.fresh_process,
        }
        if mname == "decoupled_v4":
            d["stall_parts"] = {k: round(v, 4) for k, v in res.stall_parts.items()}
            d["wait_parts"] = {k: round(v, 4) for k, v in res.wait_parts.items()}
            if draws is not None:
                ws_d = [M4.predict_model_v4("decoupled_v4", contract, threads, blocks, dm, **kwargs).wall_ms for dm in draws]
                d["wall_ci90_ms"] = _ci90(ws_d)
        out[mname] = d
    return out


def build_frozen_v4() -> dict[str, Any]:
    training = dl.load_training_i9()
    vm_anchor = dl.load_vm_anchor()
    base_mp, base_fit_info = M_v2._fit_params_from_training(training)
    all_obs = M4.load_fit_observations()

    counts_cache = {
        name: dl.load_block_counts(name)
        for name in (
            "x1", "x4", "c00", "c01", "c02", "c03", "c04", "c05", "c06",
            "text8", "text-x8", "text", "runs", "pattern", "pattern-gen",
            "records", "random", "onebyte",
        )
    }

    full_sc = M4.fit_lfco_scalars_v4(None, None, all_obs, counts_cache, base_mp)
    full_mp4 = M4.MachineParamsV4(base=base_mp, sc=full_sc, name="i9-10900K")
    vm_mp4 = M4.make_vm_params_v4(full_mp4, vm_anchor)

    rng = random.Random(SEED)
    vm_draws = [M4.draw_uncertain_params_v4(vm_mp4, rng) for _ in range(MC_DRAWS)]

    fold_scalars: dict[str, dict[str, Any]] = {}
    fold_mp4: dict[tuple[str, str], M4.MachineParamsV4] = {}
    fold_draws: dict[tuple[str, str], list[M4.MachineParamsV4]] = {}
    for fam in I4.ALL_FAMILIES:
        for conc in I4.ALL_CONCURRENCY_REGIMES:
            sc_fc = M4.fit_lfco_scalars_v4(fam, conc, all_obs, counts_cache, base_mp)
            mp_fc = M4.MachineParamsV4(base=base_mp, sc=sc_fc, name="i9-10900K")
            fold_mp4[(fam, conc)] = mp_fc
            fold_scalars[f"{fam}__{conc}"] = sc_fc.as_dict()
            if conc in ("C_low", "C_mid"):
                fold_draws[(fam, conc)] = [M4.draw_uncertain_params_v4(mp_fc, rng) for _ in range(6)]

    frozen: dict[str, Any] = {
        "schema": 4,
        "prior_versions_preserved": {
            "v1": "frozen_predictions.json (PARTIAL, untouched)",
            "v2": "frozen_predictions_v2.json (NOT_SUPPORTED, untouched)",
            "v3": "frozen_predictions_v3.json (NOT_SUPPORTED, untouched)",
        },
        "measurement_kind_training": "PHYSICAL_I9 (LFCO fold-isolated) + VM_MEASURED(anchor:records.bz2)",
        "release_anchor": "v0.5.43",
        "seed": SEED,
        "mc_draws": MC_DRAWS,
        "code_sha256": {
            fn: dl.sha256_file(HERE / fn)
            for fn in ("data_loader.py", "interface.py", "interface_v4.py", "models.py", "models_v3.py", "models_v4.py", "freeze_v4.py")
        },
        "training_sources_sha256": training["sources"],
        "vm_anchor_sha256": dl.sha256_file(HERE / "results/vm_anchor.json"),
        "base_fit_info": base_fit_info,
        "full_interface_scalars": full_sc.as_dict(),
        "lfco_fold_scalars": fold_scalars,
        "falsification_rules": FALSIFICATION_RULES_V4,
        "predictions": {},
    }

    preds: dict[str, Any] = {}

    # 1. H1_text8 (in-process spans: fresh_process=False)
    h1 = []
    for contract, t in [("one", 1)] + [(c, tt) for c in ("stream", "memory", "whole") for tt in (1, 2, 4, 10, 20)]:
        fam, conc = "F_prose", I4.concurrency_regime(t)
        sk = "none" if contract in ("one", "whole") else "ends"
        dr = fold_draws.get((fam, conc)) if (contract in ("stream", "memory", "whole") and t in (2, 10)) else None
        h1.append({
            "file": "text8", "family": fam, "concurrency": conc, "contract": contract,
            "threads": t, "pinned": False, "fresh_process": False, "sink": sk, "fold": f"{fam}__{conc}",
            "models": _pred_entry_v4(counts_cache["text8"], contract, t, fold_mp4[(fam, conc)], draws=dr, sink=sk, pinned=False, fresh_process=False),
        })
    preds["H1_text8_lfco"] = h1

    # 2. H2_december (in-process spans: fresh_process=False)
    h2_sct = []
    for fn in ("c00", "c01", "c02", "c03", "c04", "c06"):
        fam = "F_wikidata_dec"
        for contract, t in [("one", 1)] + [(c, tt) for c in ("stream", "memory", "whole") for tt in (2, 4, 10, 20)]:
            conc = I4.concurrency_regime(t)
            sk = "none" if contract in ("one", "whole") else "ends"
            h2_sct.append({
                "file": fn, "family": fam, "concurrency": conc, "contract": contract,
                "threads": t, "pinned": False, "fresh_process": False, "sink": sk, "fold": f"{fam}__{conc}",
                "synthetic_block_split": fn in ("c01", "c06"),
                "models": _pred_entry_v4(counts_cache[fn], contract, t, fold_mp4[(fam, conc)], sink=sk, pinned=False, fresh_process=False),
            })
    preds["H2_sct_december_lfco"] = h2_sct

    h2_cpm = []
    for fn in ("c00", "c03", "c04"):
        fam = "F_wikidata_dec"
        for contract in ("stream", "memory", "whole"):
            sk = "none" if contract == "whole" else "ends"
            for t in (1, 2, 4, 10, 20):
                conc = I4.concurrency_regime(t)
                h2_cpm.append({
                    "file": fn, "family": fam, "concurrency": conc, "contract": contract,
                    "threads": t, "pinned": False, "fresh_process": False, "sink": sk, "fold": f"{fam}__{conc}",
                    "models": _pred_entry_v4(counts_cache[fn], contract, t, fold_mp4[(fam, conc)], sink=sk, pinned=False, fresh_process=False),
                })
    preds["H2_cpm_december_lfco"] = h2_cpm

    # 3. H3_diverse_inmem (child.sh full `ab` process span: fresh_process=True!)
    h3 = []
    for corp in ("text", "runs", "pattern", "pattern-gen", "records", "random", "onebyte", "wikidata", "wikidata-x4"):
        fam = I4.CORPUS_FAMILY[corp]
        ckey = "x1" if corp == "wikidata" else ("x4" if corp == "wikidata-x4" else corp)
        for contract in ("inmem_lent", "inmem_read"):
            for t, pinned in ((2, False), (3, False), (3, True), (4, True), (10, False)):
                conc = I4.concurrency_regime(t)
                dr = fold_draws.get((fam, conc)) if (contract == "inmem_lent" and t in (2, 10) and corp in ("text", "pattern-gen", "records")) else None
                h3.append({
                    "corpus": corp, "family": fam, "concurrency": conc, "contract": contract,
                    "threads": t, "pinned": pinned, "fresh_process": True, "sink": "hash", "fold": f"{fam}__{conc}",
                    "models": _pred_entry_v4(counts_cache[ckey], contract, t, fold_mp4[(fam, conc)], draws=dr, sink="hash", pinned=pinned, fresh_process=True),
                })
    preds["H3_diverse_inmem_lfco"] = h3

    # 4. H4_history_v0543 (in-process spans: fresh_process=False; 1..10T pinned, 12..20T unpinned)
    h4 = []
    for contract, sink in [("stream", "hash"), ("whole", "none"), ("inmem_lent", "hash"), ("inmem_read", "hash")]:
        corps = ("wikidata", "wikidata-x4") if contract.startswith("inmem") else ("wikidata",)
        for corp in corps:
            fam = "F_wikidata_dec"
            ckey = "x1" if corp == "wikidata" else "x4"
            for t in (1, 2, 4, 8, 10, 12, 16, 20):
                conc = I4.concurrency_regime(t)
                is_pin = t <= 10
                dr = fold_draws.get((fam, conc)) if (t in (2, 10) and corp == "wikidata") else None
                h4.append({
                    "file": corp, "family": fam, "concurrency": conc, "contract": contract,
                    "threads": t, "pinned": is_pin, "fresh_process": False, "sink": sink, "fold": f"{fam}__{conc}",
                    "models": _pred_entry_v4(counts_cache[ckey], contract, t, fold_mp4[(fam, conc)], draws=dr, sink=sink, pinned=is_pin, fresh_process=False),
                })
    preds["H4_history_v0543_lfco"] = h4

    # 5. Blind interventions (in-process spans: fresh_process=False)
    h5: dict[str, Any] = {}
    cpm_iv_preds = []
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
        row_d = {"id": iv_id, "contract": contract, "threads": t, "file": fn, "deltas_ms": {}}
        for mname in M4.MODELS_V4:
            w0 = M4.predict_model_v4(mname, contract, t, counts_cache[fn], full_mp4, **base_kw).wall_ms
            w1 = M4.predict_model_v4(mname, contract, t, counts_cache[fn], full_mp4, **kw).wall_ms
            row_d["deltas_ms"][mname] = round(w1 - w0, 4)
        cpm_iv_preds.append(row_d)
    h5["cpm_interventions"] = cpm_iv_preds

    wr_preds = {}
    for fn in ("x4", "c05"):
        blks = counts_cache[fn]
        for sink in ("ends", "hash"):
            for lbl, kw in [
                ("base", {}),
                ("both_x4", {"window_scale": 4.0, "unread_scale": 4.0}),
                ("window_x4", {"window_scale": 4.0}),
                ("unread_x4", {"unread_scale": 4.0}),
            ]:
                r_d = M4.predict_model_v4("decoupled_v4", "inmem_lent", 10, blks, full_mp4, sink=sink, **kw)
                r_c = M4.predict_model_v4("ws_traffic", "inmem_lent", 10, blks, full_mp4, sink=sink, **kw)
                r_b = M4.predict_model_v4("occupancy_only", "inmem_lent", 10, blks, full_mp4, sink=sink, **kw)
                wr_preds[f"{fn}_{sink}_{lbl}"] = {
                    "decoupled_v4": r_d.as_dict(),
                    "ws_traffic_wall_ms": round(r_c.wall_ms, 4),
                    "occupancy_only_wall_ms": round(r_b.wall_ms, 4),
                }
    h5["wait_reasons"] = wr_preds

    c04 = counts_cache["c04"]
    full_c04 = [b for b in c04 if b["n"] >= I4.FULL_ROWS]
    mean_ws_c04 = (sum(I4.live_scratch_bytes(I4.classify_block_route(b), b) for b in full_c04) / len(full_c04)) / (1 << 20)
    bs_c04 = M4.BlockSpecV4("open_dense", 0, 0, 0, 0, 0, 0, 0, 0, mean_ws_c04 * (1 << 20), False, False, True, 0.48, 0.16, 0.36, 0.0, 0.0)
    ws5_c04 = 5.0 * (mean_ws_c04 + 0.72)
    cm0_c, *_ = M4._ws_traffic_rates_v4(5.0, ws5_c04, 2.0, None, full_mp4, "memory", bs_c04, False, sink="ends")
    cm0_d, *_ = M4._ws_traffic_rates_v4(5.0, ws5_c04, 2.0, None, full_mp4, "memory", bs_c04, True, sink="ends")
    cot_c04_preds = {}
    for arm, nb in [
        ("alone", None),
        ("decode", M_v2.Neighbour("decode", 5, decode_footprint_mib=10.0, decode_base_gbs=3.0)),
        ("hold 1", M_v2.Neighbour("hold", 5, hold_mib=1.0)),
        ("hold 4", M_v2.Neighbour("hold", 5, hold_mib=4.0)),
        ("hold 8", M_v2.Neighbour("hold", 5, hold_mib=8.0)),
        ("hold 12", M_v2.Neighbour("hold", 5, hold_mib=12.0)),
        ("hold 16", M_v2.Neighbour("hold", 5, hold_mib=16.0)),
        ("move 5", M_v2.Neighbour("move", 5, move_gbs=5.0)),
        ("move 10", M_v2.Neighbour("move", 5, move_gbs=10.0)),
        ("move 20", M_v2.Neighbour("move", 5, move_gbs=20.0)),
        ("move 30", M_v2.Neighbour("move", 5, move_gbs=30.0)),
    ]:
        cm1_c, *_ = M4._ws_traffic_rates_v4(5.0, ws5_c04, 2.0, nb, full_mp4, "memory", bs_c04, False, sink="ends")
        cm1_d, *_, bw1, m1 = M4._ws_traffic_rates_v4(5.0, ws5_c04, 2.0, nb, full_mp4, "memory", bs_c04, True, sink="ends")
        occ_r = 0.0 if (nb is None or nb.kind != "decode") else (M_v2._slowdown_occ(10.0, base_mp) / M_v2._slowdown_occ(5.0, base_mp) - 1.0)
        cot_c04_preds[arm] = {
            "additive": {"rise": 0.0},
            "occupancy_only": {"rise": round(occ_r, 4)},
            "ws_traffic": {"rise": round(cm1_c / cm0_c - 1.0, 4)},
            "decoupled_v4": {"rise": round(cm1_d / cm0_d - 1.0, 4), "bw_gbs": round(bw1, 2), "miss_rate_m_per_s": round(m1, 2)},
        }
    h5["cot_c04"] = cot_c04_preds
    preds["H5_blind_interventions"] = h5

    # 6. KNOWN DIAGNOSTIC (explicitly NOT a blind test!): #4271 / #4289
    x4_b = counts_cache["x4"]
    diag_4271: dict[str, Any] = {
        "role": "KNOWN_DIAGNOSTIC",
        "is_blind_test": False,
        "reference": "PR #4271 / #4289 LOSS on physical i9 (wikidata-x4 10T: -11% CPU, only -1.8% wall; json-x16 +3.2..+8.1% LOSS)",
        "cells": {},
    }
    for sink in ("hash", "ends"):
        for contract in ("inmem_lent", "inmem_read"):
            r0 = M4.predict_model_v4("decoupled_v4", contract, 10, x4_b, full_mp4, sink=sink, pinned=True)
            r1 = M4.predict_model_v4("decoupled_v4", contract, 10, x4_b, full_mp4, sink=sink, pinned=True, worker_scale=0.89)
            r0_u = M4.predict_model_v4("decoupled_v4", contract, 10, x4_b, full_mp4, sink=sink, pinned=False)
            r1_u = M4.predict_model_v4("decoupled_v4", contract, 10, x4_b, full_mp4, sink=sink, pinned=False, worker_scale=0.89)
            diag_4271["cells"][f"x4_{contract}_{sink}_10t_pin"] = {
                "base_wall_ms": round(r0.wall_ms, 3),
                "cut11_wall_ms": round(r1.wall_ms, 3),
                "wall_ratio": round(r1.wall_ms / r0.wall_ms, 4),
                "wall_saving_pct": round(100.0 * (r0.wall_ms - r1.wall_ms) / r0.wall_ms, 2),
                "cpu_ratio": round(r1.total_cpu_ms / r0.total_cpu_ms, 4),
                "base_wait_window_ms": round(r0.wait_parts.get("window_unread_consumer", 0.0), 3),
                "cut11_wait_window_ms": round(r1.wait_parts.get("window_unread_consumer", 0.0), 3),
            }
            diag_4271["cells"][f"x4_{contract}_{sink}_10t_unpin"] = {
                "base_wall_ms": round(r0_u.wall_ms, 3),
                "cut11_wall_ms": round(r1_u.wall_ms, 3),
                "wall_ratio": round(r1_u.wall_ms / r0_u.wall_ms, 4),
                "wall_saving_pct": round(100.0 * (r0_u.wall_ms - r1_u.wall_ms) / r0_u.wall_ms, 2),
                "cpu_ratio": round(r1_u.total_cpu_ms / r0_u.total_cpu_ms, 4),
            }
    preds["KNOWN_DIAGNOSTIC_4271"] = diag_4271

    # 7. Controlled VM intervention predictions
    vm_preds: dict[str, Any] = {"consumer": {}, "first_touch": {}}
    tx8 = counts_cache["text-x8"]
    for contract in ("stream", "inmem_lent", "inmem_read"):
        for sink, cus in (("ends", 0.0), ("hash", 0.0), ("slow_hash", 400.0)):
            eff_sink = "ends" if sink == "ends" else "hash"
            vm_preds["consumer"][f"{contract}_{sink}_2t_pin"] = _pred_entry_v4(
                tx8, contract, 2, vm_mp4, draws=vm_draws if contract == "inmem_lent" else None,
                sink=eff_sink, pinned=True, consume_us=cus,
            )
    vm_preds["first_touch"]["text-x8_whole_vs_stream_ends_2t_pin"] = {
        "whole_2t": _pred_entry_v4(tx8, "whole", 2, vm_mp4, sink="none", pinned=True),
        "stream_ends_2t": _pred_entry_v4(tx8, "stream", 2, vm_mp4, sink="ends", pinned=True),
    }
    preds["VM_interventions_v4"] = vm_preds
    frozen["predictions"] = preds
    return frozen


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--out", type=Path, default=OUT_PATH)
    args = ap.parse_args()
    frozen = build_frozen_v4()
    rendered = json.dumps(frozen, indent=1) + "\n"
    if args.check:
        if not args.out.exists():
            print(f"MISSING: {args.out}", file=sys.stderr)
            sys.exit(1)
        saved = json.loads(args.out.read_text())
        if saved["code_sha256"] != frozen["code_sha256"] or saved != frozen:
            print(f"MISMATCH: {args.out} differs from rebuilt predictions", file=sys.stderr)
            sys.exit(1)
        print(f"OK: {args.out} matches current code and LFCO fold training inputs")
        return
    args.out.write_text(rendered)
    print(f"Wrote {args.out} ({len(rendered):,} bytes, sha256={hashlib.sha256(rendered.encode()).hexdigest()[:16]})")


if __name__ == "__main__":
    main()
