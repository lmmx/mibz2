#!/usr/bin/env python3
"""Corrected whole-call Pareto frontier & stratified uncertainty evaluator.

Fixes the overlap-discount bug in whole-call-pricing-0538/pareto.py:
  - Overlap factor c in [0.65, 1.00] (central 0.88) applies ONLY to
    overlapping CPU-execution savings (instruction/branch/cache/direct-user
    mechanisms), NEVER to physical kernel-fault, serial-gap, or page-count bills.
  - Adds Monte Carlo uncertainty propagation (seed 20261226, N=4000 draws) over
    IPC, TAGE transfer, DRAM line cost, L3 hit cost, L1->L2 refill delta,
    direct core-ms ranges, and composition overlap c.
  - Models PR #4111 Rust-1.80 runtime-dispatched h06-gated H81/b2v9/LB64,
    PR #4109 A2, a292752b TILE=16K, PR #4097 W1_J3, PR #4100 S_sparse,
    and pool-1.txt / replay-4-a2.txt synergies (early_place_fixed + links_hosted).

Run: python3 research/composition-probes/compose-a2-b2v9-tile16k/pareto.py
"""
from __future__ import annotations

import itertools
import json
import random
from pathlib import Path

HERE = Path(__file__).resolve().parent
DATA = HERE / "data"
RESULTS = HERE / "results"
RESULTS.mkdir(parents=True, exist_ok=True)

CPU_FAMILIES = {"tape_lifecycle", "emit_tile", "strip_constructor", "spelling_crc", "cache_placement", "mtf_front"}


def _eval_single_sample(
    m: dict,
    params: dict,
    ipc: float,
    tage: float,
    c_dram: float,
    c_l3: float,
    c_l1_l2: float,
    u_direct: float,
    u_gap: float,
    u_flt: float,
    ghz: float = 4.89,
    open_blocks: float = 932.0,
) -> tuple[float, float]:
    """Return (cpu_wall_ms, noncpu_wall_ms) for one parameter draw."""
    inv_w = params["inv_W_eff"]
    F_ms = params["F_us_per_fault"] / 1e3
    cyc_per_core_ms = ghz * 1e6

    # Instruction delta (x1 -> x4)
    ir_ms = (4.0 * m["d_ir_x1_m"] * 1e6 / ipc) / cyc_per_core_ms * inv_w

    # Branch mispredict delta (A1 embeds Bcm inside d_direct_user_core_ms_x4)
    bcm_ms = 0.0 if m["id"] == "A1_late_labels" else (4.0 * m["d_bcm_x1_k"] * 1e3 * 17.8 * tage) / cyc_per_core_ms * inv_w

    # Last-level cache miss delta (Callgrind DL)
    dl_ms = (4.0 * m["d_dl_x1_k"] * 1e3 * c_dram) / cyc_per_core_ms * inv_w

    # L1d->L2 refill delta (only for tile16k which has d_dl == 0 and measures pure L1d churn)
    d1_ms = 0.0
    if m["id"] == "tile16k":
        d1_ms = (4.0 * m.get("d_d1mr_x1_k", 0.0) * 1e3 * c_l1_l2) / cyc_per_core_ms * inv_w

    # Replay-measured scratch/output line shifts (only when d_dl == 0 to avoid double-counting)
    scr_lines = open_blocks * m["d_scratch_lines_per_blk_lru"] if m["d_dl_x1_k"] == 0.0 else 0.0
    out_l3_lines = open_blocks * m["d_l3_out_lines_per_blk_lru"]
    rep_ms = (scr_lines * c_dram + out_l3_lines * c_l3) / cyc_per_core_ms * inv_w

    # Direct user core-ms
    du_lo, du_hi = m["d_direct_user_core_ms_x4"]
    du_ms = (du_lo + u_direct * (du_hi - du_lo)) * inv_w

    # Faults (physical kernel bill — NEVER multiplied by CPU overlap factor c)
    flt_ms = m["d_faults_x4"] * F_ms * inv_w * (0.92 + 0.16 * u_flt)

    # Serial gap (physical tail bill — NEVER multiplied by CPU overlap factor c)
    g_lo, g_hi = m["d_gap_ms"]
    gap_ms = g_lo + u_gap * (g_hi - g_lo)

    cpu_ms = ir_ms + bcm_ms + dl_ms + d1_ms + rep_ms + du_ms
    noncpu_ms = flt_ms + gap_ms
    return cpu_ms, noncpu_ms


def price_single_regime(m: dict, params: dict, regime: str) -> float:
    if regime == "low_bw":
        c_dram, c_l3, c_l1_l2, tage, ipc = 4.5, 1.5, 6.0, 0.90, 2.95
    elif regime == "high_bw":
        c_dram, c_l3, c_l1_l2, tage, ipc = 20.5, 6.0, 10.0, 0.65, 2.95
    else:
        c_dram, c_l3, c_l1_l2, tage, ipc = 12.5, 3.75, 8.0, 0.75, 2.90
    cpu_ms, noncpu_ms = _eval_single_sample(m, params, ipc, tage, c_dram, c_l3, c_l1_l2, 0.5, 0.5, 0.5)
    return cpu_ms + noncpu_ms


def is_valid_combo(combo: tuple[dict, ...]) -> bool:
    ids = {m["id"] for m in combo}
    for m in combo:
        if any(ex in ids for ex in m.get("excludes", [])):
            return False
        req = m.get("requires_one_of")
        if req and not any(r in ids for r in req):
            return False
    return True


def evaluate_combo_mc(
    combo: tuple[dict, ...],
    base: dict,
    params: dict,
    synergies: list[dict],
    n_mc: int = 1000,
    seed: int = 20261226,
) -> dict:
    ids = {m["id"] for m in combo}
    active_syn = [s for s in synergies if all(p in ids for p in s["pair"])]
    n_cpu = sum(1 for m in combo if m["family"] in CPU_FAMILIES)
    open_blocks = float(base["open_blocks"])
    cyc_per_core_ms = base["ghz_10w"] * 1e6
    inv_w = params["inv_W_eff"]

    # Central deterministic point (consistent midpoints)
    cpu_mid = 0.0
    noncpu_mid = 0.0
    for m in combo:
        cm, nm = _eval_single_sample(m, params, 2.90, 0.75, 12.5, 3.75, 8.0, 0.5, 0.5, 0.5)
        if m["family"] in CPU_FAMILIES:
            cpu_mid += cm
        else:
            # e.g. free_scratch_workers CPU overhead + huge_2m clearing + reuse RFO stay outside overlap discount on savings
            noncpu_mid += cm + nm
    for s in active_syn:
        syn_ms = (open_blocks * s["d_scratch_lines_per_blk_lru"] * 12.5 + open_blocks * s["d_l3_out_lines_per_blk_lru"] * 3.75) / cyc_per_core_ms * inv_w
        cpu_mid += syn_ms
    c_mid = 1.0 if n_cpu <= 1 else 0.88
    d_mid = noncpu_mid + (cpu_mid * c_mid if cpu_mid < 0 else cpu_mid)

    # Stratified Monte Carlo uncertainty (ONLY overlapping CPU savings get scaled by c!)
    rng = random.Random(seed)
    draws = []
    for _ in range(n_mc):
        ipc = rng.uniform(2.6, 3.2)
        tage = rng.uniform(0.50, 1.00)
        c_dram = rng.uniform(3.0, 24.0)
        c_l3 = rng.uniform(1.0, 7.0)
        c_l1_l2 = rng.uniform(4.0, 12.0)
        u_dir = rng.random()
        u_gap = rng.random()
        u_flt = rng.random()
        c_ov = 1.0 if n_cpu <= 1 else rng.uniform(0.65, 1.00)

        cs = 0.0
        ns = 0.0
        for m in combo:
            cm, nm = _eval_single_sample(m, params, ipc, tage, c_dram, c_l3, c_l1_l2, u_dir, u_gap, u_flt)
            if m["family"] in CPU_FAMILIES:
                cs += cm
            else:
                ns += cm + nm
        for s in active_syn:
            cs += (open_blocks * s["d_scratch_lines_per_blk_lru"] * c_dram + open_blocks * s["d_l3_out_lines_per_blk_lru"] * c_l3) / cyc_per_core_ms * inv_w
        draws.append(ns + (cs * c_ov if cs < 0 else cs))
    draws.sort()
    p05 = draws[int(0.05 * (n_mc - 1))]
    p95 = draws[int(0.95 * (n_mc - 1))]

    # DRAM delta (with active synergy corrections)
    dram_delta = sum(0.5 * (m["d_dram_gb_x4"][0] + m["d_dram_gb_x4"][1]) for m in combo)
    dram_delta += sum(s["d_dram_gb_x4"] for s in active_syn)
    bw_peak = 33.9
    e2 = {}
    for sname, base_gb in base["dram_gb_scenarios"].items():
        tot_gb = max(1.18, base_gb + dram_delta)
        e2[sname] = {
            "dram_gb": round(tot_gb, 3),
            "cap_100pct_ms": round(tot_gb / bw_peak * 1e3, 2),
            "cap_85pct_ms": round(tot_gb / (bw_peak * 0.85) * 1e3, 2),
        }

    api_mid = base["api_ms"] + d_mid
    return {
        "ids": sorted(ids),
        "label": " + ".join(m["id"] for m in combo),
        "d_ms_mid": round(d_mid, 2),
        "d_ms_p05": round(p05, 2),
        "d_ms_p95": round(p95, 2),
        "api_ms_mid": round(api_mid, 2),
        "api_ms_p05": round(base["api_ms"] + p05, 2),
        "api_ms_p95": round(base["api_ms"] + p95, 2),
        "gb_s_mid": round(838.800784 / api_mid, 3),
        "dram_delta_gb": round(dram_delta, 3),
        "e2": e2,
        "h06_risk_pct": round(sum(m["h06_risk_pct"] for m in combo), 2),
        "unsafe_added": any(m["unsafe_added"] for m in combo),
        "owner_held": any(m["owner_held"] for m in combo),
        "same_contract": all(m["same_contract"] for m in combo),
        "synergies": [s["pair"] for s in active_syn],
    }


def pareto(rows: list[dict], include_dram: bool = False) -> list[dict]:
    front = []
    for r in rows:
        def key(x: dict) -> tuple:
            if include_dram:
                return (x["api_ms_mid"], x["dram_delta_gb"], max(0.0, x["h06_risk_pct"]), int(x["unsafe_added"]))
            return (x["api_ms_mid"], max(0.0, x["h06_risk_pct"]), int(x["unsafe_added"]))
        rk = key(r)
        if not any(all(ok <= rk_i for ok, rk_i in zip(key(o), rk)) and any(ok < rk_i for ok, rk_i in zip(key(o), rk)) for o in rows if o is not r):
            front.append(r)
    return sorted(front, key=lambda x: (x["api_ms_mid"], x["dram_delta_gb"]))


def main() -> None:
    cal = json.loads((RESULTS / "calibration.json").read_text())
    cat = json.loads((DATA / "candidates.json").read_text())
    params = cal["train_params"]
    base = cat["baseline_0538"]
    mechs = cat["mechanisms"]
    syns = cat["synergies"]

    print("=== 1. SINGLE MECHANISMS (x4 10T, 125.77 ms baseline) ===")
    print(f"  {'id':22s} {'low_bw':>8s} {'high_bw':>8s} {'mid [p05, p95]':>22s} {'h06%':>6s} {'B5?':>4s} {'scope':18s}")
    singles = []
    for m in mechs:
        lo_bw = price_single_regime(m, params, "low_bw")
        hi_bw = price_single_regime(m, params, "high_bw")
        ev = evaluate_combo_mc((m,), base, params, syns, n_mc=1000)
        singles.append({"id": m["id"], "low_bw_ms": round(lo_bw, 2), "high_bw_ms": round(hi_bw, 2), **ev})
        scope = "held" if m["owner_held"] else ("diff-api" if not m["same_contract"] else m["status"][:14])
        print(f"  {m['id']:22s} {lo_bw:+8.2f} {hi_bw:+8.2f} {ev['d_ms_mid']:+6.2f} [{ev['d_ms_p05']:+5.2f}, {ev['d_ms_p95']:+5.2f}] {m['h06_risk_pct']:+6.2f} {'YES' if m['unsafe_added'] else 'no':>4s} {scope:18s}")

    # Enumerate valid non-held same-contract compositions (excluding A1_late_labels/free_scratch_workers for shipped-ready subset, AND including them for full frontier)
    non_held = [m for m in mechs if not m["owner_held"] and m["same_contract"]]
    all_rows = []
    for r in range(1, 7):
        for combo in itertools.combinations(non_held, r):
            if is_valid_combo(combo):
                # Focus Monte Carlo budget cleanly on practical sizes; 600 draws per combo is tight & fast
                all_rows.append(evaluate_combo_mc(combo, base, params, syns, n_mc=400))

    # Also evaluate key explicit named compositions with higher MC precision (N=4000)
    by_id = {m["id"]: m for m in mechs}
    named_sets = [
        ("0.5.38 baseline", []),
        ("Control: A2 (#4109)", ["A2"]),
        ("Control: tile16k (a292752b)", ["tile16k"]),
        ("Control: W1_J3 (#4097)", ["W1_J3"]),
        ("Control: S_sparse (#4100)", ["S_sparse"]),
        ("Control: H81 (#4111)", ["H81_4111"]),
        ("Control: b2v9 (#4111)", ["b2v9_4111"]),
        ("Control: H81 + LB64 (#4111)", ["H81_4111", "LB64_4111"]),
        ("Control: b2v9 + LB64 (#4111)", ["b2v9_4111", "LB64_4111"]),
        ("Compose: A2 + H81 (safe)", ["A2", "H81_4111"]),
        ("Compose: A2 + b2v9 (safe)", ["A2", "b2v9_4111"]),
        ("Compose: A2 + H81 + tile16k (safe)", ["A2", "H81_4111", "tile16k"]),
        ("Compose: A2 + b2v9 + tile16k (safe)", ["A2", "b2v9_4111", "tile16k"]),
        ("Compose: A2 + b2v9 + LB64", ["A2", "b2v9_4111", "LB64_4111"]),
        ("Compose: A2 + b2v9 + tile16k + LB64", ["A2", "b2v9_4111", "tile16k", "LB64_4111"]),
        ("Compose: early + links_hosted", ["early_place_fixed", "links_hosted"]),
        ("Compose: A2 + b2v9 + early + links_hosted", ["A2", "b2v9_4111", "early_place_fixed", "links_hosted"]),
        ("MAX safe non-held (no A1)", ["A2", "b2v9_4111", "tile16k", "early_place_fixed", "free_scratch_workers"]),
        ("MAX non-held + A1 (safe)", ["A2", "b2v9_4111", "tile16k", "early_place_fixed", "free_scratch_workers", "A1_late_labels"]),
        ("MAX non-held + A1 + B5", ["A2", "b2v9_4111", "tile16k", "LB64_4111", "early_place_fixed", "links_hosted", "free_scratch_workers", "A1_late_labels"]),
        ("CF: MAX + 2MiB (HELD)", ["A2", "b2v9_4111", "tile16k", "LB64_4111", "early_place_fixed", "links_hosted", "free_scratch_workers", "A1_late_labels", "huge_2m_output_pages"]),
        ("CF: MAX + reuse API", ["A2", "b2v9_4111", "tile16k", "LB64_4111", "early_place_fixed", "links_hosted", "A1_late_labels", "output_reuse_api"]),
    ]
    named = []
    for name, id_list in named_sets:
        if not id_list:
            named.append({"name": name, "api_ms_mid": 125.77, "api_ms_p05": 125.77, "api_ms_p95": 125.77, "gb_s_mid": 6.669, "dram_delta_gb": 0.0, "e2": {"fresh_replay_lru": {"cap_100pct_ms": 79.65}, "stale_0535_measured": {"cap_100pct_ms": 101.86}}, "h06_risk_pct": 0.0, "unsafe_added": False})
        else:
            ev = evaluate_combo_mc(tuple(by_id[i] for i in id_list), base, params, syns, n_mc=4000)
            ev["name"] = name
            named.append(ev)

    print("\n=== 2. NAMED CONTROLS & KEY COMPOSITIONS (N=4000 MC, c=0.88 [0.65,1.00] on CPU only) ===")
    print(f"  {'name':44s} {'api_ms':>7s} {'[p05, p95]':>17s} {'GB/s':>6s} {'dDRAM':>6s} {'E2@3.45':>7s} {'h06%':>6s} {'B5?':>4s}")
    for r in named:
        print(f"  {r['name']:44s} {r['api_ms_mid']:7.2f} [{r['api_ms_p05']:6.2f}, {r['api_ms_p95']:6.2f}] {r['gb_s_mid']:6.3f} {r['dram_delta_gb']:+6.2f} {r['e2']['stale_0535_measured']['cap_100pct_ms']:7.1f} {r['h06_risk_pct']:+6.2f} {'YES' if r['unsafe_added'] else 'no':>4s}")

    # H81 vs b2v9 crossover by regime
    print("\n=== 3. H81 (#4111) vs b2v9 (#4111) REGIME CROSSOVER ===")
    for reg in ("low_bw", "blended", "high_bw"):
        h = price_single_regime(by_id["H81_4111"], params, reg)
        b = price_single_regime(by_id["b2v9_4111"], params, reg)
        print(f"  {reg:8s}: H81={h:+6.2f} ms, b2v9={b:+6.2f} ms, b2v9-H81={b-h:+5.2f} ms -> {'b2v9 wins' if b < h else 'H81 wins'}")

    pf_time = pareto(all_rows, include_dram=False)
    pf_dram = pareto(all_rows, include_dram=True)
    print(f"\n=== 4. PARETO FRONTIER (time, h06, safe): {len(pf_time)} / {len(all_rows)} non-dominated ===")
    for r in pf_time[:15]:
        print(f"  {r['api_ms_mid']:6.2f} [{r['api_ms_p05']:6.2f},{r['api_ms_p95']:6.2f}] dDRAM={r['dram_delta_gb']:+5.2f} h06={r['h06_risk_pct']:+5.2f} B5={'Y' if r['unsafe_added'] else 'N'} | {r['label']}")

    out = {
        "n_valid_combos_evaluated": len(all_rows),
        "singles": singles,
        "named": named,
        "pareto_time_h06_safe": pf_time,
        "pareto_time_dram_h06_safe": pf_dram[:30],
    }
    (RESULTS / "pareto.json").write_text(json.dumps(out, indent=2) + "\n")


if __name__ == "__main__":
    main()
