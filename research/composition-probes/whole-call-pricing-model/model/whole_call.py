#!/usr/bin/env python3
"""Common, falsifiable whole-call pricing model for fresh Wikidata x4 decode_parallel on i9-10900K.

Objective: v0.5.38 fresh contiguous decode_parallel(data, 10) on wikidata-x4.bz2
(838,800,784 B, 1,724 blocks: 928 rank_prog, 4 prog, 600 fallback, 192 small):
  125.77 ms wall (6.67 GB/s) -> 83.88 ms wall (10.00 GB/s), gap = -41.89 ms.

Zero external dependencies (Python 3 stdlib only). Reproducible seed.
Usage:
    python3 -B research/composition-probes/whole-call-pricing-model/model/whole_call.py [--out DIR] [--base-dram-gb 3.15]
"""
import argparse
import json
import math
import os
import random
import statistics as st
from typing import Dict, List, Tuple

SEED = 20261226
N_MC = 10000


def load_data(path: str) -> dict:
    with open(path) as f:
        return json.load(f)


def triangular(rng: random.Random, lo: float, mode: float, hi: float) -> float:
    if lo == hi:
        return lo
    return rng.triangular(lo, hi, mode)


def pct(vals: List[float], p: float) -> float:
    s = sorted(vals)
    idx = min(len(s) - 1, max(0, int(round((len(s) - 1) * p))))
    return s[idx]


def fit_scaling(data: dict) -> dict:
    pts = data["calibration"]["scaling_0538_front_ranks"]["points"]
    xs = [p["bytes"] / 209700196.0 for p in pts]
    ys = [p["api_ms"] for p in pts]
    n = len(xs)
    mx, my = sum(xs) / n, sum(ys) / n
    beta = sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / sum((x - mx) ** 2 for x in xs)
    alpha = my - beta * mx
    c_vals = [
        (p["base_cpu_ms"] - p["cpu_ms"]) / (p["base_api_ms"] - p["api_ms"])
        for p in pts
    ]
    return {
        "fixed_call_ms": alpha,
        "marginal_ms_per_x1": beta,
        "marginal_gb_s": 209.700196 / beta,
        "x4_steady_ms": 4.0 * beta,
        "x1_fixed_share": alpha / ys[0],
        "x4_fixed_share": alpha / ys[1],
        "delta_cpu_over_wall": c_vals,
        "c_eff_mean": st.mean(c_vals),
        "r2": 1.0 - sum((y - (alpha + beta * x)) ** 2 for x, y in zip(xs, ys))
              / sum((y - my) ** 2 for y in ys),
    }


def fit_dram_curve(data: dict) -> dict:
    pts = data["calibration"]["dram_congestion_curve"]["points"]
    ghz = data["objective"]["clock_ghz_10t"]
    segs = []
    for a, b in zip(pts[:-1], pts[1:]):
        d_gb = b["dram_gb"] - a["dram_gb"]
        d_dec = b["decode_core_ms"] - a["decode_core_ms"]
        d_walk = b["walk_core_ms"] - a["walk_core_ms"]
        cyc_per_line_dec = (d_dec * ghz * 1e6) / (d_gb * 1e9 / 64.0)
        cyc_per_line_walk = (d_walk * ghz * 1e6) / (d_gb * 1e9 / 64.0)
        segs.append({
            "from": a["arm"], "to": b["arm"],
            "mid_bw_gb_s": 0.5 * (a["bw_gb_s"] + b["bw_gb_s"]),
            "d_gb": d_gb, "d_dec_ms": d_dec, "d_walk_ms": d_walk,
            "cyc_per_line_dec": cyc_per_line_dec,
            "cyc_per_line_walk": cyc_per_line_walk,
        })
    return {
        "segments": segs,
        "low_bw_cyc_per_line": st.mean(s["cyc_per_line_dec"] for s in segs[:2]),
        "mid_bw_cyc_per_line": st.mean(s["cyc_per_line_dec"] for s in segs[2:4]),
        "knee_cyc_per_line": segs[4]["cyc_per_line_dec"],
        "thread_ctr_dram_stall_cyc_per_line": data["calibration"]["dram_congestion_curve"]["thread_counters_delta"]["cyc_per_line_dram_stall"],
        "thread_ctr_total_cyc_per_line": data["calibration"]["dram_congestion_curve"]["thread_counters_delta"]["cyc_per_line_total"],
    }


def predict_experiment(exp: dict, params: dict) -> Tuple[float, str]:
    m = exp["mechanism"]
    base = exp["base_wall_ms"]
    W = params["W"]
    F_us = params["F_us"]
    R_us = params["R_us"]
    free_ms = params["serial_free_ms"]
    c_eff = params["c_eff"]
    dram_ms_per_gb = params["dram_ms_per_gb_wall"]

    kind = m["kind"]
    if kind == "reuse":
        d_kern = m["delta_faults"] * F_us / 1e3
        d_user = (m["out_pages"] * R_us / 1e3) if m["keeps_output"] else 0.0
        sf = m.get("serial_free_ms", free_ms)
        d_gap = -sf if m["keeps_scratch"] else 0.0
        extra_hash = m.get("extra_hash_wall_ms", 0.0)
        pred = base + (d_kern + d_user) / W + d_gap + extra_hash
    elif kind == "cpu_delta":
        d_cpu = exp["model_blind_delta_core_ms"]
        d_dram = m.get("delta_dram_gb", 0.0)
        pred = base + d_cpu / c_eff + d_dram * dram_ms_per_gb
    elif kind == "rusage_delta":
        d_cpu = m["delta_sys_ms"] + m["delta_user_ms"]
        pred = base + d_cpu / c_eff
    elif kind == "cache_regress":
        d_cpu = exp["model_blind_delta_core_ms"]
        d_dram = m.get("delta_dram_gb", 0.0)
        pred = base + d_cpu / c_eff + d_dram * dram_ms_per_gb
    else:
        raise ValueError(f"Unknown mechanism kind: {kind}")

    ratio = pred / base
    if ratio <= 0.988:
        cls = "WIN"
    elif ratio >= 1.008:
        cls = "REGRESS"
    else:
        cls = "NULL/STOP"
    return pred, cls


def run_blind_validation(data: dict, params: dict) -> dict:
    rows = []
    sq_errs, abs_errs, signed_errs = [], [], []
    in_ci = cls_ok = 0

    for exp in data["blind_validation_experiments"]:
        pred, p_cls = predict_experiment(exp, params)
        meas = exp["measured_wall_ms"]
        lo, hi = exp["ci95_ms"]
        err = pred - meas
        sq_errs.append(err * err)
        abs_errs.append(abs(err))
        signed_errs.append(err)
        strict_ci = lo <= pred <= hi
        if strict_ci:
            in_ci += 1

        ek = exp["kind"]
        if ek in ("win", "boundary", "win_wiki_stop_guard"):
            gt = "WIN"
        elif ek == "regress":
            gt = "REGRESS"
        else:
            gt = "NULL/STOP"
        ok = (p_cls == gt)
        if ok:
            cls_ok += 1

        rows.append({
            "id": exp["id"],
            "name": exp["name"],
            "kind": ek,
            "base": exp["base_wall_ms"],
            "meas": meas,
            "ci95": [lo, hi],
            "pred": pred,
            "err_ms": err,
            "pct_of_base": err / exp["base_wall_ms"] * 100.0,
            "strict_ci": strict_ci,
            "pred_cls": p_cls,
            "gt_cls": gt,
            "cls_ok": ok,
        })

    return {
        "rows": rows,
        "n": len(rows),
        "rmse_ms": math.sqrt(st.mean(sq_errs)),
        "mae_ms": st.mean(abs_errs),
        "bias_ms": st.mean(signed_errs),
        "strict_ci_hits": in_ci,
        "cls_ok": cls_ok,
        "cls_total": len(rows),
    }


def check_conflicts(ids: List[str], cand_map: Dict[str, dict]) -> List[str]:
    issues = []
    seen = set(ids)
    for cid in ids:
        for cf in cand_map[cid].get("conflicts", []):
            if cf in seen:
                pair = tuple(sorted((cid, cf)))
                msg = f"{pair[0]} <-> {pair[1]}"
                if msg not in issues:
                    issues.append(msg)
    return issues


def eval_composition(
    name: str,
    ids: List[str],
    cand_map: Dict[str, dict],
    seed_offset: int,
    base_wall: float = 125.77,
    base_dram_gb: float = 3.15,
    base_ws_kib: float = 1476.4 + 878.9,
) -> dict:
    conflicts = check_conflicts(ids, cand_map)
    if conflicts:
        raise ValueError(f"Composition {name} has conflicts: {conflicts}")

    # Dedicated RNG per composition so adding/removing a row never shifts other rows' MC samples
    rng = random.Random(SEED + seed_offset)
    walls, drams, wss = [], [], []
    n_unsafe = sum(cand_map[i]["unsafe_new"] for i in ids)
    has_h06_risk = any("HIGH" in cand_map[i]["h06_risk"] for i in ids)
    has_owner_held = any(cand_map[i]["slot"] == "owner-held" for i in ids)
    has_external = any(cand_map[i]["id"] in ("A1-front",) for i in ids)
    has_contested = any(cand_map[i]["id"] in ("C2-clflushopt", "hosted-links") for i in ids)

    for _ in range(N_MC):
        c_comp = 1.0 if len(ids) <= 1 else triangular(rng, 0.71, 0.88, 1.02)
        c_eff = triangular(rng, 9.9, 10.15, 10.5)
        dram_price_ms_per_gb = triangular(rng, 0.5, 2.0, 4.5)

        raw_cpu = raw_dram = raw_ws = 0.0
        for cid in ids:
            c = cand_map[cid]
            raw_cpu += triangular(rng, *c["delta_core_ms"])
            raw_dram += triangular(rng, *c["delta_dram_gb"])
            raw_ws += c["delta_ws_kib"]

        adj_cpu = raw_cpu * c_comp if raw_cpu < 0 else raw_cpu
        new_ws = max(400.0, base_ws_kib + raw_ws)
        new_dram = max(1.106, base_dram_gb + raw_dram)
        wall = base_wall + adj_cpu / c_eff + raw_dram * dram_price_ms_per_gb
        walls.append(wall)
        drams.append(new_dram)
        wss.append(new_ws)

    p10, p50, p90 = pct(walls, 0.10), pct(walls, 0.50), pct(walls, 0.90)
    dp10, dp50, dp90 = pct(drams, 0.10), pct(drams, 0.50), pct(drams, 0.90)
    e2_cap_p50 = 102.0 * (dp50 / 3.457)
    ws_p50 = pct(wss, 0.50)
    return {
        "name": name,
        "ids": ids,
        "wall_p10": p10,
        "wall_p50": p50,
        "wall_p90": p90,
        "gain_p50": base_wall - p50,
        "dram_p10": dp10,
        "dram_p50": dp50,
        "dram_p90": dp90,
        "b_per_b_p50": dp50 / 0.838800784,
        "e2_cap_p50": e2_cap_p50,
        "ws_kib_p50": ws_p50,
        "unsafe_new": n_unsafe,
        "h06_risk": has_h06_risk,
        "owner_held": has_owner_held,
        "external": has_external,
        "contested": has_contested,
        "gap_left_p50": max(p50, e2_cap_p50) - 83.88,
    }


def pareto_2d(pool: List[dict]) -> List[dict]:
    front = []
    for r in pool:
        dom = any(
            (o is not r)
            and o["wall_p50"] <= r["wall_p50"]
            and o["dram_p50"] <= r["dram_p50"]
            and (o["wall_p50"] < r["wall_p50"] or o["dram_p50"] < r["dram_p50"])
            for o in pool
        )
        if not dom:
            front.append(r)
    return sorted(front, key=lambda x: x["wall_p50"])


def print_stage_gap(data: dict, target_name: str, wall_p50: float, has_a1: bool, has_b2v9: bool, has_held_2m: bool):
    # Reconciled 0.5.38 call-only budget (total = 125.77 ms wall, ~1220 core-ms + ~3.8 ms gap)
    non_algo = {
        "fresh_output_faults_4k": 23.4 if not has_held_2m else 11.5,
        "fresh_copy_user": 4.4 if not has_held_2m else 6.5,
        "scratch_faults_and_free": 3.0,  # after A2 ~2.5-3.0
        "crc_rle1_byte_prop": 7.9,
        "magic_scan": 2.4,
        "pool_serial_gap": 2.8,
    }
    non_algo_sum = sum(non_algo.values())
    algo_budget = 83.88 - non_algo_sum
    algo_now = wall_p50 - non_algo_sum
    cut_needed = wall_p50 - 83.88
    print(f"  [{target_name}] wall={wall_p50:.1f} ms | non-algo floor={non_algo_sum:.1f} ms "
          f"| algo now={algo_now:.1f} ms | algo budget@83.88={algo_budget:.1f} ms "
          f"| extra cut needed={cut_needed:.1f} ms ({cut_needed/algo_now*100:.1f}% of remaining algo)")
    if not has_a1:
        print("      remaining algo approx: Huffman 14.0 + Front 16.5 + UC-pool 47.0 + misc (~0-4)")
    else:
        print("      remaining algo approx: Huffman 14.0 + A1-Front 9.5 + UC-pool 47.0 + misc")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", default=os.path.join(os.path.dirname(__file__), "data.json"))
    ap.add_argument("--out", default=os.path.join(os.path.dirname(__file__), "..", "results"))
    ap.add_argument("--base-dram-gb", type=float, default=3.15)
    args = ap.parse_args()

    data = load_data(args.data)
    os.makedirs(args.out, exist_ok=True)

    scaling = fit_scaling(data)
    dram_fit = fit_dram_curve(data)

    print("=== 1. x1 / x4 / x8 SCALING DECOMPOSITION (post-front-ranks, 0.5.38-equiv) ===")
    print(f"  Fixed per-call overhead alpha   = {scaling['fixed_call_ms']:.2f} ms "
          f"({scaling['x1_fixed_share']*100:.1f}% of x1, {scaling['x4_fixed_share']*100:.1f}% of x4)")
    print(f"  Marginal rate beta              = {scaling['marginal_ms_per_x1']:.2f} ms/x1 "
          f"({scaling['marginal_gb_s']:.2f} GB/s; x4 steady = {scaling['x4_steady_ms']:.1f} ms)")
    print(f"  Effective deltaCPU/deltaWall    = {scaling['c_eff_mean']:.2f}x "
          f"(range {[round(x,2) for x in scaling['delta_cpu_over_wall']]})")
    print(f"  Linear fit R^2                  = {scaling['r2']:.6f}")

    print("\n=== 2. DRAM CONGESTION REGIMES (pool-concurrency-sweep + pool-thread-counters) ===")
    for s in dram_fit["segments"]:
        print(f"  {s['from']:11s} -> {s['to']:11s} | midBW {s['mid_bw_gb_s']:5.1f} GB/s | "
              f"dDRAM {s['d_gb']:+.3f} GB | dDec {s['d_dec_ms']:+5.1f} c-ms | "
              f"dec {s['cyc_per_line_dec']:5.1f} cyc/line | walk {s['cyc_per_line_walk']:5.1f} cyc/line")
    print(f"  Summary: low BW = {dram_fit['low_bw_cyc_per_line']:.1f}, "
          f"mid BW = {dram_fit['mid_bw_cyc_per_line']:.1f}, "
          f"PK8->PK9 knee = {dram_fit['knee_cyc_per_line']:.1f}, "
          f"thread-ctrs stall/total = {dram_fit['thread_ctr_dram_stall_cyc_per_line']:.1f} / "
          f"{dram_fit['thread_ctr_total_cyc_per_line']:.1f} cyc/line")

    cal_params = {
        "W": 10.0,
        "F_us": data["calibration"]["page_fault_model"]["F_us_rusage"],
        "R_us": data["calibration"]["page_fault_model"]["R_us_populated_overwrite"],
        "serial_free_ms": data["calibration"]["page_fault_model"]["serial_free_ms_x4"],
        "c_eff": scaling["c_eff_mean"],
        "dram_ms_per_gb_wall": 2.0,
    }
    val = run_blind_validation(data, cal_params)
    print(f"\n=== 3. BLIND VALIDATION (n={val['n']} independently archived i9 experiments) ===")
    print(f"{'id':12s} {'kind':19s} {'base':>7s} {'meas':>7s} {'pred':>7s} {'err':>7s} {'%base':>6s} {'CI':>3s} {'cls':>10s}")
    for r in val["rows"]:
        print(f"{r['id']:12s} {r['kind']:19s} {r['base']:7.2f} {r['meas']:7.2f} {r['pred']:7.2f} "
              f"{r['err_ms']:+7.2f} {r['pct_of_base']:+5.2f}% {'Y' if r['strict_ci'] else 'N':>3s} "
              f"{r['pred_cls']:>9s}{'*' if r['cls_ok'] else '!'}")
    print(f"  RMSE = {val['rmse_ms']:.2f} ms | MAE = {val['mae_ms']:.2f} ms | "
          f"bias = {val['bias_ms']:+.2f} ms | strict CI = {val['strict_ci_hits']}/{val['n']} | "
          f"class accuracy = {val['cls_ok']}/{val['cls_total']}")

    # Explicit output-reuse interaction check
    by_id = {r["id"]: r for r in val["rows"]}
    b_sav = by_id["or-B"]["base"] - by_id["or-B"]["meas"]
    s_sav = by_id["or-S"]["base"] - by_id["or-S"]["meas"]
    bsw_sav = by_id["or-BSW"]["base"] - by_id["or-BSW"]["meas"]
    print(f"\n  [Contradiction check: output-reuse B + S vs BSW]")
    print(f"    B saved {b_sav:.2f} ms (pred {by_id['or-B']['base']-by_id['or-B']['pred']:.2f}), "
          f"S saved {s_sav:.2f} ms (pred {by_id['or-S']['base']-by_id['or-S']['pred']:.2f}), "
          f"sum={b_sav+s_sav:.2f} ms vs BSW={bsw_sav:.2f} ms (pred {by_id['or-BSW']['base']-by_id['or-BSW']['pred']:.2f})")
    print("    -> BSW is EXACT (+0.24 ms), while B alone loses ~3.1 ms and S alone gains ~2.3 ms (non-additive page-fault/RFO/free coupling).")

    cand_map = {c["id"]: c for c in data["candidates"]}
    configs = [
        ("base (0.5.38)", []),
        # Single competing controls
        ("A2 (#4104)", ["A2"]),
        ("H81 (past #4027)", ["H81"]),
        ("b2v9 (#4106)", ["b2v9"]),
        ("H81 + LB64 (#4105)", ["H81", "LB64"]),
        ("b2v9 + LB64 (unbuilt)", ["b2v9", "LB64"]),
        ("C1-mpw (early handoff)", ["C1-mpw"]),
        ("C1-l3 (sync cleanup)", ["C1-l3"]),
        ("S1a (sticky)", ["S1a"]),
        ("S1b (owner-affine)", ["S1b"]),
        ("S2 (persistent scope)", ["S2"]),
        ("FlatQ (#3778)", ["FlatQ"]),
        ("C3-tier2 (deferred)", ["C3-tier2"]),
        ("C3-tile8 (8K CRC)", ["C3-tile8"]),
        ("C2-clflushopt (contested)", ["C2-clflushopt"]),
        ("hosted-links (L-G)", ["hosted-links"]),
        ("A1-front (Q-H ext)", ["A1-front"]),
        # Non-additive safe compositions (0 new unsafe, no H06 regression, no contested C2)
        ("b2v9 + A2", ["b2v9", "A2"]),
        ("b2v9 + A2 + C1-mpw", ["b2v9", "A2", "C1-mpw"]),
        ("b2v9 + A2 + S1a + S2", ["b2v9", "A2", "S1a", "S2"]),
        ("b2v9 + A2 + C1-mpw + FlatQ", ["b2v9", "A2", "C1-mpw", "FlatQ"]),
        ("b2v9 + A2 + C1-mpw + FlatQ + C3-tile8", ["b2v9", "A2", "C1-mpw", "FlatQ", "C3-tile8"]),
        # Risk-bearing compositions (LB64 / C2 / hosted-links)
        ("b2v9 + LB64 + A2 + C1-mpw", ["b2v9", "LB64", "A2", "C1-mpw"]),
        ("b2v9 + LB64 + A2 + C1-mpw + FlatQ", ["b2v9", "LB64", "A2", "C1-mpw", "FlatQ"]),
        ("b2v9 + A2 + C1-mpw + FlatQ + hosted", ["b2v9", "A2", "C1-mpw", "FlatQ", "hosted-links"]),
        ("b2v9 + A2 + C1-mpw + FlatQ + C2", ["b2v9", "A2", "C1-mpw", "FlatQ", "C2-clflushopt"]),
        # With external A1 front (replaces FlatQ!)
        ("A1 + b2v9 + A2 + C1-mpw", ["A1-front", "b2v9", "A2", "C1-mpw"]),
        ("A1 + b2v9 + A2 + C1-mpw + C3-tile8", ["A1-front", "b2v9", "A2", "C1-mpw", "C3-tile8"]),
        ("A1 + b2v9 + A2 + C1-mpw + C2", ["A1-front", "b2v9", "A2", "C1-mpw", "C2-clflushopt"]),
        ("A1 + b2v9 + LB64 + A2 + C1-mpw + C2", ["A1-front", "b2v9", "LB64", "A2", "C1-mpw", "C2-clflushopt"]),
        # Owner-held reference bound (DO NOT REOPEN)
        ("[HELD] 2M-pages alone", ["OWNER-2m-pages"]),
        ("[HELD] 2M-pages + A1 + b2v9 + A2 + C1-mpw", ["OWNER-2m-pages", "A1-front", "b2v9", "A2", "C1-mpw"]),
    ]

    results = [
        eval_composition(name, ids, cand_map, idx * 17, base_dram_gb=args.base_dram_gb)
        for idx, (name, ids) in enumerate(configs)
    ]

    safe_pool = [r for r in results if not r["owner_held"] and not r["external"] and not r["contested"] and not r["h06_risk"] and r["unsafe_new"] == 0]
    risk_pool = [r for r in results if not r["owner_held"] and not r["external"]]
    full_pool = [r for r in results if not r["owner_held"]]

    f_safe = pareto_2d(safe_pool)
    f_risk = pareto_2d(risk_pool)
    f_full = pareto_2d(full_pool)

    print(f"\n=== 4. COMPETING CONTROLS & COMPOSITIONS (N={N_MC}, base_dram={args.base_dram_gb:.2f} GB, c=0.88[0.71,1.02]) ===")
    print(f"{'composition':40s} {'p50':>6s} {'[p10,p90]':>13s} {'DRAM':>6s} {'B/B':>5s} {'E2cap':>5s} {'WS_K':>5s} {'gap':>6s} {'U':>2s} {'flags'}")
    for r in results:
        flags = []
        if r["owner_held"]: flags.append("HELD")
        if r["external"]: flags.append("EXT-A1")
        if r["contested"]: flags.append("CONTESTED")
        if r["h06_risk"]: flags.append("H06!")
        if r in f_safe: flags.append("P-SAFE")
        elif r in f_full: flags.append("P-FULL")
        print(f"{r['name']:40s} {r['wall_p50']:6.2f} [{r['wall_p10']:5.1f},{r['wall_p90']:5.1f}] "
              f"{r['dram_p50']:5.2f}G {r['b_per_b_p50']:4.2f}  {r['e2_cap_p50']:5.1f} {r['ws_kib_p50']:5.0f} "
              f"{r['gap_left_p50']:+6.1f} {r['unsafe_new']:2d} {','.join(flags)}")

    print("\n=== 5. THREE-TIER PARETO FRONTIERS (minimizing wall_p50 & dram_p50) ===")
    for label, front in [
        ("Tier 1: Self-contained SAFE (0 new unsafe, no H06 regression, no contested C2, no EXT-A1)", f_safe),
        ("Tier 2: Risk-bearing (adds LB64 / C2 / hosted-links, no EXT-A1)", f_risk),
        ("Tier 3: Full non-HELD (includes EXT-A1 from quirky-hopper)", f_full),
    ]:
        print(f"  -- {label} --")
        for r in front:
            print(f"     {r['name']:40s} | {r['wall_p50']:5.1f} ms [{r['wall_p10']:5.1f},{r['wall_p90']:5.1f}] | "
                  f"DRAM {r['dram_p50']:.2f} GB ({r['b_per_b_p50']:.2f} B/B) | WS {r['ws_kib_p50']:.0f} KiB | gap {r['gap_left_p50']:+.1f} ms")

    print("\n=== 6. BASE-DRAM SENSITIVITY (2.70 L-G replay vs 3.15 A2 pred vs 3.45 0.5.35 measured) ===")
    for bd in (2.70, 3.15, 3.45):
        r_safe = eval_composition("safe", ["b2v9", "A2", "C1-mpw", "FlatQ"], cand_map, 999, base_dram_gb=bd)
        r_full = eval_composition("full", ["A1-front", "b2v9", "A2", "C1-mpw", "C2-clflushopt"], cand_map, 1001, base_dram_gb=bd)
        print(f"  base_dram={bd:.2f} GB -> safe_stack={r_safe['dram_p50']:.2f} GB ({r_safe['b_per_b_p50']:.2f} B/B, E2={r_safe['e2_cap_p50']:.1f} ms) "
              f"| full_stack={r_full['dram_p50']:.2f} GB ({r_full['b_per_b_p50']:.2f} B/B, E2={r_full['e2_cap_p50']:.1f} ms)")

    print("\n=== 7. C2 (clflushopt) BREAKEVEN ANALYSIS (13.11M flushed lines on x4) ===")
    flushed_lines = 838800784 / 64.0
    ghz = data["objective"]["clock_ghz_10t"]
    for scratch_saved_mb in (561.0, 678.0, 745.0):
        saved_lines = scratch_saved_mb * 1e6 / 64.0
        for cyc_per_miss in (3.0, 11.5, 17.8, 27.8):
            gross_wall = (saved_lines * cyc_per_miss) / (ghz * 1e6) / 10.0
            be_cyc_per_flush = (saved_lines * cyc_per_miss) / flushed_lines
            print(f"  saved {scratch_saved_mb:5.0f} MB @ {cyc_per_miss:4.1f} cyc/miss -> gross {gross_wall:5.2f} ms wall | "
                  f"breakeven flush cost = {be_cyc_per_flush:4.2f} cyc/line")

    print("\n=== 8. WHERE THE REMAINING GAP TO 83.88 ms MUST COME FROM ===")
    print_stage_gap(data, "b2v9+A2+C1-mpw+FlatQ (safe)", [r for r in results if r["name"]=="b2v9 + A2 + C1-mpw + FlatQ"][0]["wall_p50"], False, True, False)
    print_stage_gap(data, "A1+b2v9+A2+C1-mpw+C2 (full)", [r for r in results if r["name"]=="A1 + b2v9 + A2 + C1-mpw + C2"][0]["wall_p50"], True, True, False)
    print_stage_gap(data, "[HELD] 2M+A1+b2v9+A2+C1-mpw", [r for r in results if r["name"]=="[HELD] 2M-pages + A1 + b2v9 + A2 + C1-mpw"][0]["wall_p50"], True, True, True)

    summary_out = {
        "base_dram_gb": args.base_dram_gb,
        "scaling": scaling,
        "dram_fit": dram_fit,
        "validation": {k: v for k, v in val.items() if k != "rows"},
        "validation_rows": val["rows"],
        "compositions": results,
        "pareto_safe": [r["name"] for r in f_safe],
        "pareto_risk": [r["name"] for r in f_risk],
        "pareto_full": [r["name"] for r in f_full],
    }
    with open(os.path.join(args.out, "summary.json"), "w") as f:
        json.dump(summary_out, f, indent=2)

    with open(os.path.join(args.out, "pareto.tsv"), "w") as f:
        f.write("name\twall_p10\twall_p50\twall_p90\tgain_p50\tdram_p50\tb_per_b\te2_cap\tws_kib\tgap_left\tunsafe_new\tflags\n")
        for r in results:
            flags = []
            if r["owner_held"]: flags.append("HELD")
            if r["external"]: flags.append("EXT-A1")
            if r["contested"]: flags.append("CONTESTED")
            if r["h06_risk"]: flags.append("H06!")
            if r in f_safe: flags.append("P-SAFE")
            elif r in f_full: flags.append("P-FULL")
            f.write(f"{r['name']}\t{r['wall_p10']:.2f}\t{r['wall_p50']:.2f}\t{r['wall_p90']:.2f}\t"
                    f"{r['gain_p50']:.2f}\t{r['dram_p50']:.3f}\t{r['b_per_b_p50']:.3f}\t"
                    f"{r['e2_cap_p50']:.2f}\t{r['ws_kib_p50']:.0f}\t{r['gap_left_p50']:.2f}\t"
                    f"{r['unsafe_new']}\t{','.join(flags)}\n")


if __name__ == "__main__":
    main()
