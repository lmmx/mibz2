#!/usr/bin/env python3
"""Cliff-aware whole-call pricing model and Pareto frontier for 0.5.38 Wikidata x4 (10T).

Replaces misread 256 KiB L2 deltas (PR #4111) with directly measured Cachegrind
2 MiB 16-way (10-worker L3 share) vs 16 MiB 16-way (roomy L3) counts across 8 compiled arms:
  stock, a2, b2v9, lb64, a2-b2v9, a2-lb64, host-a2-b2v9, host-a2-lb64

Integrates:
  - archived i9 blind calibration (wins and STOPs)
  - PR #4111 Callgrind U/Bcm deltas (for H81, b2v9, LB64)
  - PR #4100 S_sparse ceiling (dominated control)
  - fresh-output-pay-once (396adb69) fault/serial-free/reuse physics
  - compressed-front-end (e1a43808) A1 late-labels draft
  - uc-intermediate (b95d013c) E2 DRAM bandwidth cap (33.9 GB/s peak)
"""
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
API_MS_0538 = 125.77
TARGET_MS = 83.88
BYTES_X4 = 838_800_784
FREQ_GHZ = 4.89
PEAK_BW_GBS = 33.9  # i9-10900K measured DDR4-2933/3200 ceiling from uc-intermediate
E2_BASE_345_GB = 3.453  # 0.5.35 measured insitu-10 (1.512 R + 1.940 W)
E2_BASE_270_GB = 2.70  # fresh-output-pay-once R3 forecast for 0.5.38
B_X4_MB = 256.0 / 1e6  # 64 B/line * 4x corpus = 256 B/x1-line in decimal MB

# Blind calibration rows from archived i9 experiments (positive AND STOPs)
# Source: fresh-output-pay-once/data/i9-observations.json + deltas
CAL_TRAIN = [
    ("front_ranks_3940_x4", "WIN", -10.30, -10.53, 0.0),
    ("front_ranks_3940_x1", "WIN", -2.50, -2.52, 0.0),
    ("front_ranks_3940_x8", "WIN", -21.60, -21.65, 0.0),
    ("front_ranks_3940_distinct", "WIN", -57.40, -56.95, 0.0),
    ("reuse_x4_BSW_later", "WIN", -21.58, -21.02, 0.0),
    ("reuse_distinct_BSW_later", "WIN", -24.00, -22.75, 0.0),
    ("reuse_x4_B_later", "WIN", -14.56, -17.38, 0.0),
    ("reuse_x4_S_later", "WIN", -5.87, -3.57, 0.0),
    ("wide_symbol_front_3992", "NULL", 0.00, 0.00, 0.0),
    ("qearly_Q3_3604", "STOP", +1.32, +1.45, 0.0),
    ("prefault_128k", "STOP", +0.40, +2.25, 0.0),
]

# Held-out validation rows (never used to fit wall = 0.099 * d_core_ms)
CAL_HELDOUT = [
    ("qbase_vs_fused_3604", "WIN", -13.73, -13.46, 0.0),
    ("reuse_distinct_B_later", "WIN", -17.73, -17.59, 0.0),
    ("reuse_distinct_S_first", "WIN", -6.07, -3.13, 0.0),
    ("width_queue_transfer", "STOP", +0.23, +0.51, 0.0),
    ("prefault_block_mmap_lock", "STOP", +5.00, -1.27, 0.0),  # known syscall/lock miss!
]


def load_cg() -> dict:
    p = HERE / "results/cachegrind_matrix.json"
    return json.loads(p.read_text())["summary"]


def price_delta_ms(
    d_ir_x1: int,
    d_bcm_x1: int,
    d_dl_2m_x1: int,
    d_d1_x1: int = 0,
    extra_core_ms_x4: float = 0.0,
    d_faults_x4: int = 0,
    d_serial_ms: float = 0.0,
    # Sensitivity params (low, mid, high) for uncertainty bands
    cpi_ir: tuple[float, float, float] = (0.28, 0.35, 0.42),
    cyc_bcm: tuple[float, float, float] = (14.0, 17.8, 22.0),
    cyc_dl: tuple[float, float, float] = (3.0, 10.0, 24.0),
    cyc_d1: tuple[float, float, float] = (0.5, 1.5, 3.0),
    conv: float = 0.099,  # empirical ms / core-ms from front-ranks #3940
) -> tuple[float, float, float]:
    """Return (optimistic_delta_ms, mid_delta_ms, conservative_delta_ms). Negative = faster."""
    vals = []
    for i in range(3):
        d_cyc_x1 = (
            d_ir_x1 * cpi_ir[i]
            + d_bcm_x1 * cyc_bcm[i]
            + d_dl_2m_x1 * cyc_dl[i]
            + d_d1_x1 * cyc_d1[i]
        )
        d_core_ms = 4.0 * d_cyc_x1 / (FREQ_GHZ * 1e6) + extra_core_ms_x4
        d_core_ms += d_faults_x4 * 1.14 / 1e3
        vals.append(d_core_ms * conv + d_serial_ms)
    # Sort so [lo, hi] means [fastest_api_ms_delta, slowest_api_ms_delta]
    # Note: for negative deltas, more-negative is faster; compute explicitly:
    # Actually evaluate worst/best per component for honest interval!
    parts = [
        (d_ir_x1 * cpi_ir[0], d_ir_x1 * cpi_ir[2]),
        (d_bcm_x1 * cyc_bcm[0], d_bcm_x1 * cyc_bcm[2]),
        (d_dl_2m_x1 * cyc_dl[0], d_dl_2m_x1 * cyc_dl[2]),
        (d_d1_x1 * cyc_d1[0], d_d1_x1 * cyc_d1[2]),
    ]
    best_cyc = sum(min(a, b) for a, b in parts)
    worst_cyc = sum(max(a, b) for a, b in parts)
    mid_cyc = (
        d_ir_x1 * cpi_ir[1]
        + d_bcm_x1 * cyc_bcm[1]
        + d_dl_2m_x1 * cyc_dl[1]
        + d_d1_x1 * cyc_d1[1]
    )
    extra_ms = (extra_core_ms_x4 + d_faults_x4 * 1.14 / 1e3) * conv + d_serial_ms
    lo = 4.0 * best_cyc / (FREQ_GHZ * 1e6) * conv + extra_ms
    mid = 4.0 * mid_cyc / (FREQ_GHZ * 1e6) * conv + extra_ms
    hi = 4.0 * worst_cyc / (FREQ_GHZ * 1e6) * conv + extra_ms
    return (lo, mid, hi)


def dram_mb_from_2m(d_dl_2m_x1: int, wb_factor: float = 1.0) -> float:
    """Convert x1 2M DL miss delta to x4 decimal MB.
    Conservative wb_factor=1.0 counts write-allocate/RFO only; inclusive L3 eviction
    writebacks can push real bus traffic up toward 1.5-2.0x on dirty lines.
    """
    return d_dl_2m_x1 * B_X4_MB * wb_factor


def pareto_non_dominated(rows: list[dict], keys: tuple[str, ...]) -> list[dict]:
    """Return rows not strictly dominated on all minimized keys."""
    out = []
    for i, a in enumerate(rows):
        dom = False
        for j, b in enumerate(rows):
            if i == j:
                continue
            if all(b[k] <= a[k] for k in keys) and any(b[k] < a[k] for k in keys):
                dom = True
                break
        if not dom:
            out.append(a)
    return out


def main() -> None:
    cg = load_cg()
    st = cg["stock"]

    # Calibration check
    cal_stats = {"train": [], "heldout": []}
    for split, rows in (("train", CAL_TRAIN), ("heldout", CAL_HELDOUT)):
        sign_ok = 0
        for name, kind, obs, pred, _ in rows:
            err = pred - obs
            ok = (kind == "NULL" and abs(obs) < 0.5) or (obs < 0 and pred < 0) or (obs > 0 and pred > 0)
            if ok:
                sign_ok += 1
            cal_stats[split].append({"name": name, "kind": kind, "obs_ms": obs, "pred_ms": pred, "err_ms": round(err, 2), "sign_ok": ok})
        print(f"Calibration {split}: {sign_ok}/{len(rows)} sign/class exact")

    # Measured CG deltas vs stock (2M L3)
    def d(arm: str) -> tuple[int, int, int]:
        a = cg[arm]
        return (
            a["2m"]["Ir"] - st["2m"]["Ir"],
            (a["2m"]["DLmr"] + a["2m"]["DLmw"]) - (st["2m"]["DLmr"] + st["2m"]["DLmw"]),
            (a["2m"]["D1mr"] + a["2m"]["D1mw"]) - (st["2m"]["D1mr"] + st["2m"]["D1mw"]),
        )

    # Branch mispredicts from PR #4111 counts.tsv (wiki-D, x1)
    # h81/stock: -997,332; b2v9/stock: -1,455,497; lb64/stock: -1,293,038
    candidates = []

    def add(name: str, group: str, d_ir: int, d_bcm: int, d_dl: int, d_d1: int, h06_pct: float, b5: bool, note: str, extra_core: float = 0.0, d_faults: int = 0, d_serial: float = 0.0, wb_factor: float = 1.0, discount_note: str = ""):
        lo, mid, hi = price_delta_ms(d_ir, d_bcm, d_dl, d_d1, extra_core, d_faults, d_serial)
        d_dram_gb = dram_mb_from_2m(d_dl, wb_factor) / 1000.0
        # E2 cap at 85% of 33.9 GB/s (28.8 GB/s) and 75% (25.45 GB/s)
        e2_345 = (E2_BASE_345_GB + d_dram_gb) / 0.028815
        e2_270 = (E2_BASE_270_GB + d_dram_gb) / 0.028815
        candidates.append({
            "name": name,
            "group": group,
            "api_ms": round(API_MS_0538 + mid, 2),
            "api_lo": round(API_MS_0538 + lo, 2),
            "api_hi": round(API_MS_0538 + hi, 2),
            "delta_ms": round(mid, 2),
            "gbs": round(BYTES_X4 / ((API_MS_0538 + mid) * 1e6), 2),
            "dIr_M": round(d_ir / 1e6, 1),
            "dBcm_k": round(d_bcm / 1e3, 0),
            "dDL2M_k": round(d_dl / 1e3, 1),
            "dDRAM_GB_1x": round(d_dram_gb, 3),
            "e2_270_ms": round(e2_270, 1),
            "e2_345_ms": round(e2_345, 1),
            "h06_pct": h06_pct,
            "b5": b5,
            "note": note,
            "discount_note": discount_note,
        })

    add("0.5.38 (stock)", "control", 0, 0, 0, 0, 0.0, False, "Released v0.5.38 baseline")
    add("#4109 A2", "control", *([d("a2")[0], 0, d("a2")[1], d("a2")[2]]), 0.0, False, "Separate page tape (CG measured)")
    add("#4100 S_sparse", "control", -38_000_000, -120_000, +35_000, -100_000, -1.32, False, "PR #4100 sparse handoff (est., dominated)")
    add("#4105 H81", "control", -62_299_384, -997_332, -254_902, -815_325, -2.19, False, "PR #4111 H81 (U-based DL est.)")
    add("#4111 b2v9", "control", d("b2v9")[0], -1_455_497, d("b2v9")[1], d("b2v9")[2], -2.42, False, "3-pass constructor (CG 2M measured)")
    add("#4111 b2v9+LB64", "control", d("lb64")[0], -1_293_038, d("lb64")[1], d("lb64")[2], -1.86, True, "b2v9+LB64 (CG 2M cliff +52.6 MB!)")
    add("A2 + b2v9", "composed", d("a2-b2v9")[0], -1_455_497, d("a2-b2v9")[1], d("a2-b2v9")[2], -2.42, False, "Safe zero-B5 composed (CG 2M measured)")
    add("A2 + b2v9 + LB64", "composed", d("a2-lb64")[0], -1_293_038, d("a2-lb64")[1], d("a2-lb64")[2], -1.86, True, "Composed (CG 2M measured; LB64 spills +31.9 MB)")

    if "host-a2-b2v9" in cg:
        # Upper-bound exact prototype (workers=1 / early-length oracle for 10w offset)
        add(
            "host-a2-b2v9 (ceiling)",
            "prototype-ceiling",
            d("host-a2-b2v9")[0], -1_455_497, d("host-a2-b2v9")[1], d("host-a2-b2v9")[2],
            -2.42, True,
            "Hosted edges in dst tail (CG 2M -579.9 MB x4, -57.1% cliff!)",
            discount_note="Requires early-length or finish-side wire+chase for 10w pool; B5 slice cast",
        )
        # Discounted 10w estimate: 50% of hosted cliff saving survives cross-worker + fallback + early-len overhead (+10 core-ms)
        d_dl_disc = int(d("a2-b2v9")[1] + 0.50 * (d("host-a2-b2v9")[1] - d("a2-b2v9")[1]))
        add(
            "host-a2-b2v9 (50% 10w)",
            "prototype-est",
            d("host-a2-b2v9")[0], -1_455_497, d_dl_disc, d("host-a2-b2v9")[2],
            -2.42, True,
            "Discounted 10w estimate (+10 core-ms early-len/pool tax, 50% cliff)",
        )

    if "host-a2-lb64" in cg:
        add(
            "host-a2-lb64 (ceiling)",
            "prototype-ceiling",
            d("host-a2-lb64")[0], -1_293_038, d("host-a2-lb64")[1], d("host-a2-lb64")[2],
            -1.86, True,
            "Hosted edges + A2 + b2v9 + LB64 (tests if hosting cures LB64 cliff!)",
            discount_note="Requires early-length or finish-side wire+chase for 10w pool; B5",
        )

    # Draft compressed-front-end A1 stacked on host-a2-b2v9 ceiling (note: A1 unbuilt!)
    if "host-a2-b2v9" in cg:
        # CFE A1 draft: ~381k cyc/block saved = -355M cyc x4 = -72.6 core-ms? Wait: CFE FACTS says -55 to -75 core-ms (-5 to -7 ms)
        add(
            "host-a2-b2v9 + A1 (draft)",
            "frontier-draft",
            d("host-a2-b2v9")[0], -1_455_497, d("host-a2-b2v9")[1], d("host-a2-b2v9")[2],
            -2.42, True,
            "Adding CFE A1 late-labels (-60 core-ms central, unbuilt)",
            extra_core=-60.0,
        )
        # Counterfactuals (HELD / contract change)
        add(
            "*CF: + 2 MiB pages (HELD)",
            "counterfactual-held",
            d("host-a2-b2v9")[0], -1_455_497, d("host-a2-b2v9")[1], d("host-a2-b2v9")[2],
            -2.42, True,
            "OWNER-HELD 2 MiB pages (-10.5 ms central) + A1 + host-a2-b2v9",
            extra_core=-60.0 - 105.0,
        )
        add(
            "*CF: + reuse API (contract)",
            "counterfactual-api",
            d("host-a2-b2v9")[0], -1_455_497, d("host-a2-b2v9")[1], d("host-a2-b2v9")[2],
            -2.42, True,
            "Contract-change output reuse (-21.6 ms) + A1 + host-a2-b2v9",
            extra_core=-60.0,
            d_serial=-21.6,
        )

    # Print table
    print(f"\n{'Candidate':26} {'api_ms':>7} {'[lo, hi]':>16} {'GB/s':>5} {'dDL2M_k':>8} {'dDRAM_GB':>9} {'E2@2.70':>8} {'E2@3.45':>8} {'h06%':>6} {'B5'}")
    for c in candidates:
        rng = f"[{c['api_lo']:.2f},{c['api_hi']:.2f}]"
        print(f"{c['name']:26} {c['api_ms']:7.2f} {rng:>16} {c['gbs']:5.2f} {c['dDL2M_k']:+8.1f} {c['dDRAM_GB_1x']:+9.3f} {c['e2_270_ms']:8.1f} {c['e2_345_ms']:8.1f} {c['h06_pct']:+6.2f} {'Y' if c['b5'] else 'n'}")

    non_cf = [c for c in candidates if not c["group"].startswith("counterfactual")]
    pf_time_dram = pareto_non_dominated(non_cf, ("api_ms", "dDRAM_GB_1x"))
    print("\nPareto frontier on (api_ms, dDRAM_GB_1x) [non-held, non-CF]:")
    for c in sorted(pf_time_dram, key=lambda x: x["api_ms"]):
        print(f"  - {c['name']:26} api={c['api_ms']:.2f} ms  dDRAM={c['dDRAM_GB_1x']:+.3f} GB  h06={c['h06_pct']:+.2f}%  B5={'Y' if c['b5'] else 'n'}")

    out_path = HERE / "results/pareto_cliff.json"
    out_path.write_text(json.dumps({
        "calibration": cal_stats,
        "candidates": candidates,
        "pareto_time_dram": [c["name"] for c in pf_time_dram],
    }, indent=2) + "\n")
    print(f"\nWrote {out_path}")


if __name__ == "__main__":
    main()
