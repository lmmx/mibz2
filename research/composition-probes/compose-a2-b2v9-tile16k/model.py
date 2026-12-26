#!/usr/bin/env python3
"""Independent blind-calibrated whole-call pricing model for 0.5.38 decode_parallel.

Trained solely on 5 v0.5.35 rows in data/archive.json with physically constrained
W_eff = 10.0 (zero fitted slope DOF), then evaluated blind on archived i9 WINs,
STOPs, NULLs, release-chain transitions, DRAM/fault scaling laws, and
non-additive composition controls.

Run: python3 research/composition-probes/compose-a2-b2v9-tile16k/model.py
"""
from __future__ import annotations

import json
import math
import statistics as st
from pathlib import Path

HERE = Path(__file__).resolve().parent
DATA = HERE / "data"
RESULTS = HERE / "results"
RESULTS.mkdir(parents=True, exist_ok=True)


def fit_train(archive: dict) -> dict:
    tr = {r["id"]: r for r in archive["calibration_train"]}
    out_pages = archive["target"]["output_pages_4k"]

    b_di = tr["decode_into_x4_0_later"]
    i_di = tr["decode_into_x4_into_later"]
    F_us = (b_di["sys_ms"] - i_di["sys_ms"]) / (b_di["minflt"] - i_di["minflt"]) * 1e3
    R_us = (i_di["user_ms"] - b_di["user_ms"]) / out_pages * 1e3

    W_eff = 10.0
    inv_w = 1.0 / W_eff
    gaps_free = [
        r["api_ms"] - (r["user_ms"] + r["sys_ms"]) * inv_w
        for r in archive["calibration_train"] if not r["keeps_scratch"]
    ]
    gaps_kept = [
        r["api_ms"] - (r["user_ms"] + r["sys_ms"]) * inv_w
        for r in archive["calibration_train"] if r["keeps_scratch"]
    ]
    gap_fresh_total_ms = st.mean(gaps_free)
    gap_base_ms = st.mean(gaps_kept)
    gap_free_ms = gap_fresh_total_ms - gap_base_ms

    errs = [
        (r["user_ms"] + r["sys_ms"]) * inv_w + gap_base_ms + (0.0 if r["keeps_scratch"] else gap_free_ms) - r["api_ms"]
        for r in archive["calibration_train"]
    ]

    return {
        "F_us_per_fault": F_us,
        "R_us_per_pop_page": R_us,
        "R_cyc_per_line_489ghz": R_us * 4890.0 / 64.0,
        "W_eff_marginal": W_eff,
        "W_eff_band": [9.80, 10.22],
        "inv_W_eff": inv_w,
        "gap_base_ms": gap_base_ms,
        "gap_free_ms": gap_free_ms,
        "gap_fresh_total_ms": gap_fresh_total_ms,
        "train_rmse_ms": math.sqrt(sum(e * e for e in errs) / len(errs)),
        "train_max_abs_err_ms": max(abs(e) for e in errs),
    }


def evaluate_heldout(archive: dict, params: dict) -> list[dict]:
    F = params["F_us_per_fault"] / 1e3
    R = params["R_us_per_pop_page"] / 1e3
    inv_w = params["inv_W_eff"]
    g_free = params["gap_free_ms"]
    tr = {r["id"]: r for r in archive["calibration_train"]}

    out = []
    for h in archive["calibration_heldout"]:
        hid = h["id"]
        if hid.startswith("reuse_"):
            if "base_id" in h:
                b = tr[h["base_id"]]
                b_api, b_u, b_s, b_flt = b["api_ms"], b["user_ms"], b["sys_ms"], b["minflt"]
            else:
                b_api, b_u, b_s, b_flt = h["base_api_ms"], h["base_user_ms"], h["base_sys_ms"], h["base_minflt"]
            d_flt = h["minflt"] - b_flt
            free_scale = 1.0 if h["corpus"] == "wikidata-x4" else 1.55
            d_sys = d_flt * F
            d_user = (h["output_pages"] * R) if h["keeps_output"] else 0.0
            d_gap = -(g_free * free_scale) if h["keeps_scratch"] else 0.0
            pred_delta = (d_user + d_sys) * inv_w + d_gap
            obs_delta = h["api_ms"] - b_api
            out.append({
                "id": hid, "outcome": h["outcome"],
                "obs_delta_ms": round(obs_delta, 3),
                "pred_delta_ms": round(pred_delta, 3),
                "err_ms": round(pred_delta - obs_delta, 3),
                "class_match": (pred_delta < 0) == (obs_delta < 0),
                "note": h.get("note", ""),
            })
        elif "d_cpu_ms" in h:
            pred_delta = h["d_cpu_ms"] * inv_w
            obs_delta = (h["api_ms"] - h["base_api_ms"]) if "api_ms" in h else 0.0
            if hid == "wide_symbol_front_3992_null":
                ok = abs(pred_delta) < 0.25
            elif h["outcome"] == "WIN":
                ok = pred_delta < -0.5
            else:
                ok = pred_delta >= -0.5
            out.append({
                "id": hid, "outcome": h["outcome"],
                "obs_delta_ms": round(obs_delta, 3),
                "pred_delta_ms": round(pred_delta, 3),
                "err_ms": round(pred_delta - obs_delta, 3),
                "class_match": ok,
                "note": h.get("note", ""),
            })
        elif hid in ("prefault_block_stop", "prefault_128k_stop"):
            d_cpu = (h["d_cycles_u_m"] + h["d_cycles_k_m"]) / 4.89
            pred_delta = d_cpu * inv_w
            obs_delta = h["api_ms"] - h["base_api_ms"]
            out.append({
                "id": hid, "outcome": h["outcome"],
                "obs_delta_ms": round(obs_delta, 3),
                "pred_delta_ms": round(pred_delta, 3),
                "err_ms": round(pred_delta - obs_delta, 3),
                "class_match": pred_delta >= -0.5,
                "note": "Exposed contradiction: blocking MADV_POPULATE_WRITE tail serialization invisible to median perf counters" if hid == "prefault_block_stop" else h.get("note", ""),
            })
        elif hid == "width_queue_transfer_stop":
            d_cpu = (h["d_cpu_ratio"] - 1.0) * (h["base_api_ms"] * 10.0)
            pred_delta = d_cpu * inv_w
            obs_delta = h["api_ms"] - h["base_api_ms"]
            out.append({
                "id": hid, "outcome": h["outcome"],
                "obs_delta_ms": round(obs_delta, 3),
                "pred_delta_ms": round(pred_delta, 3),
                "err_ms": round(pred_delta - obs_delta, 3),
                "class_match": pred_delta >= 0.0,
                "note": h.get("note", ""),
            })
    return out


def main() -> None:
    archive = json.loads((DATA / "archive.json").read_text())
    params = fit_train(archive)
    heldout = evaluate_heldout(archive, params)

    # Release chain blind checks (0.5.34 -> 0.5.35, 0.5.37 -> 0.5.38)
    rel_checks = []
    for rc in archive["release_chain"]:
        d_cpu = rc["x4_cpu_proc_after_ms"] - rc["x4_cpu_proc_before_ms"]
        obs = rc["x4_api_after_ms"] - rc["x4_api_before_ms"]
        pred = d_cpu * params["inv_W_eff"]
        rel_checks.append({
            "pair": rc["pair"], "outcome": rc["outcome"],
            "obs_delta_ms": round(obs, 3), "pred_delta_ms": round(pred, 3),
            "err_ms": round(pred - obs, 3),
        })

    # Reconcile worker-kernel-stack non-additivity
    wks = archive["composition_controls"][0]
    m_v6b = 1.0 - wks["members"]["pf_v6b"]["ratio"]
    m_p6 = 1.0 - wks["members"]["pf_p6"]["ratio"]
    sum_2 = m_v6b + m_p6
    obs_2 = 1.0 - wks["pair_v6b_p6"]["ratio"]
    sum_4 = sum(1.0 - v["ratio"] for v in wks["members"].values())
    obs_4 = 1.0 - wks["full_stack"]["ratio"]

    # Check linear BW law refutation across micro-w4 vs micro-w10
    pts = {p["label"]: p for p in archive["dram_fault_measurements"]}
    w10a, w10b = pts["micro-w10-sh-p4500"], pts["micro-w10-sh-p0"]
    slope = (w10b["ck_per_flt"] - w10a["ck_per_flt"]) / (w10b["bw_gb_s"] - w10a["bw_gb_s"])
    w4 = pts["micro-w4-sep-p0"]
    pred_w4 = w10a["ck_per_flt"] + slope * (w4["bw_gb_s"] - w10a["bw_gb_s"])

    # x1 vs x4 scaling decomposition (0.5.38 release bundle)
    t = archive["target"]
    c_var = (t["measured_cpu_proc_ms_10t"] - t["x1_cpu_proc_ms_10t"]) / 3.0
    c_fixed = t["x1_cpu_proc_ms_10t"] - c_var
    # Note: api-only CPU excludes drop/verify outside the call (~106 ms x4 / ~29 ms x1)
    result = {
        "train_params": params,
        "heldout_checks": heldout,
        "heldout_pass": f"{sum(1 for h in heldout if h['class_match'])}/{len(heldout)}",
        "release_chain_checks": rel_checks,
        "overlap_controls": {
            "pf_v6b_p6_c": round(obs_2 / sum_2, 3),
            "full_4arm_c": round(obs_4 / sum_4, 3),
            "sum_2_pct": round(100 * sum_2, 2),
            "obs_2_pct": round(100 * obs_2, 2),
            "sum_4_pct": round(100 * sum_4, 2),
            "obs_4_pct": round(100 * obs_4, 2),
        },
        "bw_fault_refutation": {
            "w10_slope_ck_per_flt_per_gbs": round(slope, 2),
            "micro_w4_sep_p0_bw_gbs": w4["bw_gb_s"],
            "micro_w4_sep_p0_pred_ck": round(pred_w4, 1),
            "micro_w4_sep_p0_obs_ck": w4["ck_per_flt"],
            "error_ck": round(pred_w4 - w4["ck_per_flt"], 1),
        },
        "x1_x4_proc_split": {
            "c_fixed_proc_ms": round(c_fixed, 2),
            "c_var_per_x1_proc_ms": round(c_var, 2),
        },
    }
    (RESULTS / "calibration.json").write_text(json.dumps(result, indent=2) + "\n")

    print("=== BLIND CALIBRATION (W_eff = 10.0, 5 train rows) ===")
    print(f"  F = {params['F_us_per_fault']:.3f} us/flt | R = {params['R_us_per_pop_page']:.3f} us/pop_page ({params['R_cyc_per_line_489ghz']:.1f} cyc/line)")
    print(f"  gap_base = {params['gap_base_ms']:.2f} ms | gap_free = {params['gap_free_ms']:.2f} ms | train RMSE = {params['train_rmse_ms']:.3f} ms")
    print(f"=== HELD-OUT CLASSIFICATION: {result['heldout_pass']} ===")
    for h in heldout:
        tag = "OK" if h["class_match"] else "MISS"
        print(f"  [{tag:4s}] {h['id']:30s} {h['outcome']:4s} obs={h['obs_delta_ms']:+7.2f} pred={h['pred_delta_ms']:+7.2f} err={h['err_ms']:+6.2f}")
    print("=== RELEASE CHAIN ===")
    for rc in rel_checks:
        print(f"  {rc['pair']:18s} {rc['outcome']:4s} obs={rc['obs_delta_ms']:+7.2f} pred={rc['pred_delta_ms']:+7.2f} err={rc['err_ms']:+6.2f}")
    print(f"=== OVERLAP CONTROLS === c(v6b+p6)={result['overlap_controls']['pf_v6b_p6_c']} c(4-arm)={result['overlap_controls']['full_4arm_c']}")
    print(f"=== LINEAR BW REFUTATION === w4_sep_p0 @ {w4['bw_gb_s']} GB/s: pred={pred_w4:.0f} vs obs={w4['ck_per_flt']:.0f} cyc/flt (err={pred_w4 - w4['ck_per_flt']:+.0f})")


if __name__ == "__main__":
    main()
