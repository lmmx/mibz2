#!/usr/bin/env python3
"""Whole-call Pareto frontier and E2/overlap composition evaluator (0.5.38 objective).

Evaluates all competing controls (A2, H81, b2v9, LB64, S_sparse, lifecycle),
active-campaign mechanisms (links_hosted, A1_late_labels), and valid exact compositions
against the calibrated model (results/calibration.json). Enforces:
  - strict mutual exclusions (e.g., H81 vs b2v9 vs S_sparse)
  - LB64 precondition (requires H81 or b2v9)
  - composition overlap factor c (central 0.88, floor 0.65 from pf_v6b_p6, ceiling 1.00)
  - two DRAM/cache line-cost regimes (3-6 cyc/line low-BW vs 17-24 cyc/line high-BW)
  - TAGE branch-mispredict transfer uncertainty [0.5, 1.0] x 17.8 cyc
  - hard E2 DRAM ceiling under 2.70 / 3.15 / 3.453 GB 0.5.38 baselines
  - strict separation between same-contract non-held vs owner-held / contract-change levers

Run: python3 research/composition-probes/whole-call-pricing-0538/pareto.py
"""
from __future__ import annotations

import itertools
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
DATA = HERE / "data"
RESULTS = HERE / "results"


def price_mechanism(m: dict, params: dict, regime: str, ghz: float = 4.89) -> tuple[float, float, float]:
    """Return (lo_ms, mid_ms, hi_ms) negative = faster, for a single mechanism on x4 10T."""
    inv_w = params["inv_W_eff"]
    F_ms = params["F_us_per_fault"] / 1e3
    open_blocks = 932.0
    # 1 ms core = 4.89M cycles at 10 workers
    cyc_per_core_ms = ghz * 1e6

    # Instruction & branch components (x1 -> x4)
    # IPC range for Comet Lake Open/spelling code: 2.7 (lo saving) .. 3.2 (hi saving)
    # Note: sign flip when d_ir > 0 (more instructions = slower!)
    d_ir_x4 = 4.0 * m["d_ir_x1_m"] * 1e6
    ir_ms_a = (d_ir_x4 / 3.2) / cyc_per_core_ms * inv_w * 10.0 * inv_w  # core-ms * inv_w
    # Simplify cleanly: core_ms = cyc / cyc_per_core_ms, wall_ms = core_ms * inv_w
    ir_a = (d_ir_x4 / 3.2) / cyc_per_core_ms * inv_w
    ir_b = (d_ir_x4 / 2.6) / cyc_per_core_ms * inv_w
    ir_lo, ir_hi = min(ir_a, ir_b), max(ir_a, ir_b)
    ir_mid = 0.5 * (ir_lo + ir_hi)

    # Branch mispredicts (17.8 cyc on Comet Lake, TAGE transfer 0.5..1.0x vs Callgrind)
    d_bcm_x4 = 4.0 * m["d_bcm_x1_k"] * 1e3
    bcm_a = (d_bcm_x4 * 17.8 * 0.50) / cyc_per_core_ms * inv_w
    bcm_b = (d_bcm_x4 * 17.8 * 1.00) / cyc_per_core_ms * inv_w
    bcm_lo, bcm_hi = min(bcm_a, bcm_b), max(bcm_a, bcm_b)
    bcm_mid = 0.5 * (bcm_lo + bcm_hi)

    # Cache-line displacement cost: two regimes (low-BW uc-intermediate vs high-BW fresh-output)
    if regime == "low_bw":
        c_dram_lo, c_dram_mid, c_dram_hi = 3.0, 4.5, 6.0
        c_l3_lo, c_l3_mid, c_l3_hi = 1.0, 1.5, 2.0
    elif regime == "high_bw":
        c_dram_lo, c_dram_mid, c_dram_hi = 17.0, 20.5, 24.0
        c_l3_lo, c_l3_mid, c_l3_hi = 5.0, 6.0, 7.0
    else:  # blended across full uncertainty
        c_dram_lo, c_dram_mid, c_dram_hi = 3.0, 12.5, 24.0
        c_l3_lo, c_l3_mid, c_l3_hi = 1.0, 3.75, 7.0

    # For d_dl_x1_k (Callgrind DL misses from compiled patches)
    d_dl_x4 = 4.0 * m["d_dl_x1_k"] * 1e3
    dl_a = (d_dl_x4 * c_dram_lo) / cyc_per_core_ms * inv_w
    dl_b = (d_dl_x4 * c_dram_hi) / cyc_per_core_ms * inv_w
    dl_lo, dl_hi = min(dl_a, dl_b), max(dl_a, dl_b)
    dl_mid = (d_dl_x4 * c_dram_mid) / cyc_per_core_ms * inv_w

    # For replay-measured scratch/output line shifts (links_hosted, huge_2m)
    # Note: do NOT double count with d_dl_x1_k — replay mechanisms have d_dl_x1_k == 0.
    d_scr_x4 = open_blocks * m["d_scratch_lines_per_blk_lru"] if m["d_dl_x1_k"] == 0.0 else 0.0
    d_out_l3_x4 = open_blocks * m["d_l3_out_lines_per_blk_lru"]
    rep_lo = (d_scr_x4 * c_dram_lo + d_out_l3_x4 * c_l3_lo) / cyc_per_core_ms * inv_w
    rep_hi = (d_scr_x4 * c_dram_hi + d_out_l3_x4 * c_l3_hi) / cyc_per_core_ms * inv_w
    # Handle sign flips cleanly
    vals = [
        (d_scr_x4 * cd + d_out_l3_x4 * cl) / cyc_per_core_ms * inv_w
        for cd in (c_dram_lo, c_dram_hi)
        for cl in (c_l3_lo, c_l3_hi)
    ]
    rep_lo, rep_hi = min(vals), max(vals)
    rep_mid = (d_scr_x4 * c_dram_mid + d_out_l3_x4 * c_l3_mid) / cyc_per_core_ms * inv_w

    # Direct user core-ms (e.g., A2 memset, A1 draft cycles, 2 MiB clearing, RFO)
    du_lo, du_hi = m["d_direct_user_core_ms_x4"]
    du_lo *= inv_w
    du_hi *= inv_w
    du_mid = 0.5 * (du_lo + du_hi)

    # Faults (kernel time at F_us_per_fault)
    flt_mid = m["d_faults_x4"] * F_ms * inv_w
    # Add +-8% fault-price uncertainty
    flt_lo, flt_hi = min(flt_mid * 0.92, flt_mid * 1.08), max(flt_mid * 0.92, flt_mid * 1.08)

    # Serial gap
    g_lo, g_hi = m["d_gap_ms"]
    g_mid = 0.5 * (g_lo + g_hi)

    # A1 already embeds its branch mispredict change inside d_direct_user_core_ms_x4
    if m["id"] == "A1_late_labels":
        bcm_lo = bcm_mid = bcm_hi = 0.0

    # Combine: mid = sum, interval = RSS-like conservative + structural range
    mid = ir_mid + bcm_mid + dl_mid + rep_mid + du_mid + flt_mid + g_mid
    lo = ir_lo + bcm_lo + dl_lo + rep_lo + du_lo + flt_lo + g_lo
    hi = ir_hi + bcm_hi + dl_hi + rep_hi + du_hi + flt_hi + g_hi
    return lo, mid, hi


def is_valid_combo(combo: tuple[dict, ...]) -> bool:
    ids = {m["id"] for m in combo}
    for m in combo:
        for ex in m.get("excludes", []):
            if ex in ids:
                return False
        req = m.get("requires_one_of")
        if req and not any(r in ids for r in req):
            return False
    return True


def evaluate_combo(combo: tuple[dict, ...], base: dict, params: dict, regime: str = "blended") -> dict:
    # Separate CPU-delta mechanisms from pure gap/fault mechanisms when applying overlap discount c
    singles = [price_mechanism(m, params, regime) for m in combo]
    # Count distinct non-gap CPU mechanisms
    n_cpu = sum(1 for m in combo if m["family"] not in ("page_size", "scratch_pages", "api_contract", "lifecycle_free"))
    # Composition factor c: 1.0 for 1 mechanism, 0.88 central for >=2, band [0.65, 1.00]
    c_mid = 1.0 if n_cpu <= 1 else 0.88
    c_pess = 1.0 if n_cpu <= 1 else 0.65
    c_opt = 1.0

    # Compute raw sum
    lo_raw = sum(s[0] for s in singles)
    mid_raw = sum(s[1] for s in singles)
    hi_raw = sum(s[2] for s in singles)

    # Apply overlap discount to negative (saving) CPU sums, never shrinking positive costs
    # Keep fault/page/gap terms at 1.0 (additive physical resource bills).
    cpu_mid = 0.0
    noncpu_mid = 0.0
    for m, (slo, smid, shi) in zip(combo, singles):
        if m["family"] in ("page_size", "scratch_pages", "api_contract", "lifecycle_free"):
            noncpu_mid += smid
        else:
            cpu_mid += smid

    d_mid = noncpu_mid + (cpu_mid * c_mid if cpu_mid < 0 else cpu_mid)
    # Conservative [lo, hi] spans both per-mechanism uncertainty and overlap [0.65, 1.00]
    d_lo_opt = lo_raw * c_opt if lo_raw < 0 else lo_raw
    d_hi_pess = hi_raw * c_pess if hi_raw < 0 else hi_raw
    d_lo = min(d_lo_opt, lo_raw, d_mid)
    d_hi = max(d_hi_pess, hi_raw, d_mid)

    # Special interaction: A2 + links_hosted (fresh-output replay-4-a2.txt!)
    ids = {m["id"] for m in combo}
    dram_gb_delta_mid = sum(0.5 * (m["d_dram_gb_x4"][0] + m["d_dram_gb_x4"][1]) for m in combo)
    if "A2" in ids and "links_hosted" in ids:
        # replay-4-a2.txt: A2 host-edges saves 3,995 scratch lines/blk vs 2,701 in pool-1 (extra -1,294 lines!)
        # Give modest extra DRAM credit (-0.10 GB) without double counting CPU.
        dram_gb_delta_mid -= 0.10

    api_mid = base["api_ms"] + d_mid
    api_lo = base["api_ms"] + d_lo
    api_hi = base["api_ms"] + d_hi

    # Check E2 caps under all 3 DRAM baselines
    bw_peak = 33.9
    e2 = {}
    for sname, base_gb in base["dram_gb_scenarios"].items():
        tot_gb = max(1.18, base_gb + dram_gb_delta_mid)  # floor = fresh output + compressed input
        e2[sname] = {
            "dram_gb": round(tot_gb, 3),
            "b_per_b": round(tot_gb * 1e9 / 838_800_784.0, 3),
            "cap_100pct_ms": round(tot_gb / bw_peak * 1e3, 2),
            "cap_85pct_ms": round(tot_gb / (bw_peak * 0.85) * 1e3, 2),
        }

    h06_risk = sum(m["h06_risk_pct"] for m in combo)
    unsafe = any(m["unsafe_added"] for m in combo)
    owner_held = any(m["owner_held"] for m in combo)
    same_contract = all(m["same_contract"] for m in combo)
    rss_mid = sum(0.5 * (m["d_rss_mib"][0] + m["d_rss_mib"][1]) for m in combo)

    return {
        "ids": sorted(ids),
        "label": " + ".join(m["id"] for m in combo),
        "d_ms_mid": round(d_mid, 2),
        "d_ms_lo": round(d_lo, 2),
        "d_ms_hi": round(d_hi, 2),
        "api_ms_mid": round(api_mid, 2),
        "api_ms_lo": round(api_lo, 2),
        "api_ms_hi": round(api_hi, 2),
        "gb_s_mid": round(838.800784 / api_mid, 3),
        "dram_delta_gb": round(dram_gb_delta_mid, 3),
        "e2": e2,
        "h06_risk_pct": round(h06_risk, 2),
        "rss_delta_mib": round(rss_mid, 1),
        "unsafe_added": unsafe,
        "owner_held": owner_held,
        "same_contract": same_contract,
        "n_mechs": len(combo),
    }


def pareto_front(rows: list[dict]) -> list[dict]:
    """Non-dominated frontier minimizing (api_ms_mid, max(0, h06_risk_pct), int(unsafe_added))."""
    front = []
    for r in rows:
        dominated = False
        for o in rows:
            if o is r:
                continue
            r_obj = (r["api_ms_mid"], max(0.0, r["h06_risk_pct"]), int(r["unsafe_added"]))
            o_obj = (o["api_ms_mid"], max(0.0, o["h06_risk_pct"]), int(o["unsafe_added"]))
            if all(ov <= rv for ov, rv in zip(o_obj, r_obj)) and any(ov < rv for ov, rv in zip(o_obj, r_obj)):
                dominated = True
                break
        if not dominated:
            front.append(r)
    return sorted(front, key=lambda x: x["api_ms_mid"])


def pareto_front_with_dram(rows: list[dict]) -> list[dict]:
    """Non-dominated frontier minimizing (api_ms_mid, dram_delta_gb, max(0, h06_risk_pct), int(unsafe_added))."""
    front = []
    for r in rows:
        dominated = False
        for o in rows:
            if o is r:
                continue
            r_obj = (r["api_ms_mid"], r["dram_delta_gb"], max(0.0, r["h06_risk_pct"]), int(r["unsafe_added"]))
            o_obj = (o["api_ms_mid"], o["dram_delta_gb"], max(0.0, o["h06_risk_pct"]), int(o["unsafe_added"]))
            if all(ov <= rv for ov, rv in zip(o_obj, r_obj)) and any(ov < rv for ov, rv in zip(o_obj, r_obj)):
                dominated = True
                break
        if not dominated:
            front.append(r)
    return sorted(front, key=lambda x: (x["api_ms_mid"], x["dram_delta_gb"]))


def main() -> None:
    cal = json.loads((RESULTS / "calibration.json").read_text())
    cat = json.loads((DATA / "candidates.json").read_text())
    params = cal["train_params"]
    base = cat["baseline_0538"]
    mechs = cat["mechanisms"]

    print("=== 1. SINGLE MECHANISMS: AUTHOR FORECAST vs CALIBRATED WHOLE-CALL MODEL (x4 10T, 125.77 ms) ===")
    print(f"  {'id':22s} {'auth':>7s} {'low_bw':>8s} {'high_bw':>8s} {'blended [lo, hi]':>22s} {'h06%':>6s} {'safe':>5s} {'scope':16s}")
    single_table = []
    for m in mechs:
        lo_l, mid_l, hi_l = price_mechanism(m, params, "low_bw")
        lo_h, mid_h, hi_h = price_mechanism(m, params, "high_bw")
        lo_b, mid_b, hi_b = price_mechanism(m, params, "blended")
        scope = "contract-chg" if not m["same_contract"] else ("owner-held" if m["owner_held"] else "same-contract")
        safe = "B5!" if m["unsafe_added"] else "safe"
        print(f"  {m['id']:22s} {m['author_forecast_ms']:+7.2f} {mid_l:+8.2f} {mid_h:+8.2f} "
              f"{mid_b:+6.2f} [{lo_b:+6.2f}, {hi_b:+6.2f}] {m['h06_risk_pct']:+6.2f} {safe:>5s} {scope:16s}")
        single_table.append({
            "id": m["id"],
            "author_ms": m["author_forecast_ms"],
            "low_bw_ms": round(mid_l, 2),
            "high_bw_ms": round(mid_h, 2),
            "blended_ms": round(mid_b, 2),
            "blended_range_ms": [round(lo_b, 2), round(hi_b, 2)],
            "h06_risk_pct": m["h06_risk_pct"],
            "unsafe_added": m["unsafe_added"],
            "scope": scope,
        })

    # Enumerate all non-empty valid combinations of non-held, same-contract mechanisms
    open_mechs = [m for m in mechs if not m["owner_held"] and m["same_contract"]]
    all_open_combos = []
    for k in range(1, len(open_mechs) + 1):
        for combo in itertools.combinations(open_mechs, k):
            if is_valid_combo(combo):
                all_open_combos.append(evaluate_combo(combo, base, params, "blended"))

    # Add baseline row
    base_row = {
        "ids": [],
        "label": "0.5.38 baseline",
        "d_ms_mid": 0.0,
        "d_ms_lo": 0.0,
        "d_ms_hi": 0.0,
        "api_ms_mid": base["api_ms"],
        "api_ms_lo": base["api_ms"],
        "api_ms_hi": base["api_ms"],
        "gb_s_mid": round(838.800784 / base["api_ms"], 3),
        "dram_delta_gb": 0.0,
        "e2": {s: {"dram_gb": g, "b_per_b": round(g * 1e9 / 838_800_784.0, 3),
                   "cap_100pct_ms": round(g / 33.9 * 1e3, 2), "cap_85pct_ms": round(g / (33.9 * 0.85) * 1e3, 2)}
               for s, g in base["dram_gb_scenarios"].items()},
        "h06_risk_pct": 0.0,
        "rss_delta_mib": 0.0,
        "unsafe_added": False,
        "owner_held": False,
        "same_contract": True,
        "n_mechs": 0,
    }
    all_open_combos.append(base_row)
    front_open = pareto_front(all_open_combos)
    front_dram = pareto_front_with_dram(all_open_combos)

    # Also evaluate key named competing controls & counterfactual stacks
    by_id = {m["id"]: m for m in mechs}
    named_specs = [
        ("Control: #4104 A2", ["A2"]),
        ("Control: #4105 H81", ["H81"]),
        ("Control: #4106 b2v9", ["b2v9"]),
        ("Control: #4105 H81+LB64", ["H81", "LB64"]),
        ("Control: #4100 S_sparse", ["S_sparse"]),
        ("New: b2v9+LB64 (unbuilt)", ["b2v9", "LB64"]),
        ("New: A2+b2v9 (safe, no h06 risk)", ["A2", "b2v9"]),
        ("New: A2+b2v9+LB64", ["A2", "b2v9", "LB64"]),
        ("New: A2+b2v9+links_hosted", ["A2", "b2v9", "links_hosted"]),
        ("Stack: all non-held safe (no A1)", ["A2", "b2v9", "lifecycle_T", "free_scratch_workers"]),
        ("Stack: all non-held w/ A1 (no B5)", ["A2", "b2v9", "A1_late_labels", "lifecycle_T", "free_scratch_workers"]),
        ("Stack: MAX non-held (w/ B5+A1)", ["A2", "b2v9", "LB64", "links_hosted", "A1_late_labels", "lifecycle_T", "free_scratch_workers"]),
        ("Counterfactual: MAX + 2MiB (HELD)", ["A2", "b2v9", "LB64", "links_hosted", "A1_late_labels", "lifecycle_T", "free_scratch_workers", "huge_2m_output_pages"]),
        ("Counterfactual: MAX + reuse API", ["A2", "b2v9", "LB64", "A1_late_labels", "lifecycle_T", "output_reuse_api"]),
    ]
    named_rows = []
    for title, id_list in named_specs:
        combo = tuple(by_id[i] for i in id_list)
        r = evaluate_combo(combo, base, params, "blended")
        r["title"] = title
        named_rows.append(r)

    print("\n=== 2. COMPETING CONTROLS, NEW COMPOSITIONS & COUNTERFACTUALS (overlap c=0.88, band [0.65, 1.00]) ===")
    print(f"  {'composition':36s} {'api_ms':>7s} {'[lo, hi]':>17s} {'GB/s':>5s} {'dDRAM':>6s} {'E2_2.70':>7s} {'E2_3.45':>7s} {'h06%':>6s} {'B5?':>4s}")
    for r in named_rows:
        print(f"  {r['title']:36s} {r['api_ms_mid']:7.2f} [{r['api_ms_lo']:6.2f}, {r['api_ms_hi']:6.2f}] "
              f"{r['gb_s_mid']:5.2f} {r['dram_delta_gb']:+6.2f} "
              f"{r['e2']['fresh_replay_lru']['cap_100pct_ms']:7.1f} {r['e2']['stale_0535_measured']['cap_100pct_ms']:7.1f} "
              f"{r['h06_risk_pct']:+6.2f} {'YES' if r['unsafe_added'] else 'no':>4s}")

    print(f"\n=== 3a. NON-DOMINATED PARETO FRONT (api_ms, h06, unsafe) — {len(front_open)}/{len(all_open_combos)} ===")
    for r in front_open[:15]:
        print(f"  api={r['api_ms_mid']:6.2f} ms ({r['gb_s_mid']:5.2f} GB/s)  [{r['api_ms_lo']:6.2f}, {r['api_ms_hi']:6.2f}]  "
              f"dDRAM={r['dram_delta_gb']:+5.2f}GB  h06={r['h06_risk_pct']:+5.2f}%  B5={'Y' if r['unsafe_added'] else 'N'}  {r['label']}")

    print(f"\n=== 3b. NON-DOMINATED PARETO FRONT (api_ms, dDRAM, h06, unsafe) — {len(front_dram)}/{len(all_open_combos)} ===")
    for r in front_dram[:15]:
        print(f"  api={r['api_ms_mid']:6.2f} ms ({r['gb_s_mid']:5.2f} GB/s)  [{r['api_ms_lo']:6.2f}, {r['api_ms_hi']:6.2f}]  "
              f"dDRAM={r['dram_delta_gb']:+5.2f}GB  h06={r['h06_risk_pct']:+5.2f}%  B5={'Y' if r['unsafe_added'] else 'N'}  {r['label']}")

    print("\n=== 4. E2 BANDWIDTH CAP SENSITIVITY (0.5.38 DRAM BASELINE UNCERTAINTY) ===")
    for sname, gb in base["dram_gb_scenarios"].items():
        b_per_b = gb * 1e9 / 838_800_784.0
        c100 = gb / 33.9 * 1e3
        c85 = gb / (33.9 * 0.85) * 1e3
        print(f"  {sname:24s}: {gb:.3f} GB ({b_per_b:.3f} B/B) -> E2@100%={c100:.1f} ms ({838.8/c100:.2f} GB/s), E2@85%={c85:.1f} ms ({838.8/c85:.2f} GB/s)")

    # Gap decomposition
    max_non_held = next(r for r in named_rows if r["title"].startswith("Stack: MAX non-held"))
    max_held_2m = next(r for r in named_rows if r["title"].startswith("Counterfactual: MAX + 2MiB"))
    max_reuse = next(r for r in named_rows if r["title"].startswith("Counterfactual: MAX + reuse"))
    print("\n=== 5. GAP TO 83.88 ms (41.89 ms NEEDED FROM 125.77 ms) ===")
    print(f"  Best non-held same-contract stack: {max_non_held['api_ms_mid']:.2f} ms [{max_non_held['api_ms_lo']:.2f}, {max_non_held['api_ms_hi']:.2f}] "
          f"-> leaves {max_non_held['api_ms_mid'] - 83.88:.2f} ms gap ({(max_non_held['api_ms_mid'] - 83.88)*10:.0f} core-ms)!")
    print(f"  + owner-held 2 MiB output pages:   {max_held_2m['api_ms_mid']:.2f} ms [{max_held_2m['api_ms_lo']:.2f}, {max_held_2m['api_ms_hi']:.2f}] "
          f"-> leaves {max_held_2m['api_ms_mid'] - 83.88:.2f} ms gap!")
    print(f"  + contract-change reuse API:       {max_reuse['api_ms_mid']:.2f} ms [{max_reuse['api_ms_lo']:.2f}, {max_reuse['api_ms_hi']:.2f}] "
          f"-> leaves {max_reuse['api_ms_mid'] - 83.88:.2f} ms gap!")

    out = {
        "single_mechanisms": single_table,
        "named_comparisons": named_rows,
        "pareto_frontier_non_held": front_open,
        "pareto_frontier_with_dram": front_dram,
        "gap_summary_ms": {
            "baseline_0538": base["api_ms"],
            "goal_10gbs": base["goal_ms"],
            "total_gap": round(base["api_ms"] - base["goal_ms"], 2),
            "max_non_held_api_ms": max_non_held["api_ms_mid"],
            "remaining_after_max_non_held_ms": round(max_non_held["api_ms_mid"] - base["goal_ms"], 2),
            "max_with_2mib_held_api_ms": max_held_2m["api_ms_mid"],
            "remaining_after_2mib_held_ms": round(max_held_2m["api_ms_mid"] - base["goal_ms"], 2),
            "max_with_reuse_api_ms": max_reuse["api_ms_mid"],
            "remaining_after_reuse_api_ms": round(max_reuse["api_ms_mid"] - base["goal_ms"], 2),
        },
    }
    (RESULTS / "pareto.json").write_text(json.dumps(out, indent=2) + "\n")
    print(f"\nWrote {RESULTS / 'pareto.json'}")


if __name__ == "__main__":
    main()
