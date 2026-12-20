#!/usr/bin/env python3
"""Pre-register and score Round 2/3 `plan.py` forecasts for `law-aware-mathematics-2026-12-20`.

Uses `research/cost-map/plan.py` (`COMPOSITION_OVERLAP_ALPHA = 0.1641`) against:
  - Primary parent: PR #3812 retained-rank worker stack (`98.552 ms` D / `98.646 ms` J forecast)
  - 4% climb gate: <= `94.610 ms` D / <= `94.700 ms` J
  - 10% leap gate: <= `88.697 ms` D / <= `88.781 ms` J
  - Reference parents: `10t_par_fused` (`110.04 ms`), `worker-kernel-stack` (`101.13 ms`).
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "research" / "cost-map"))
import plan  # type: ignore

ALPHA = plan.COMPOSITION_OVERLAP_ALPHA
OUT_BYTES_X4 = plan.OUT_BYTES_X4
KAPPA = 0.1040  # default calibrated 10t_par_fused wall / active CPU x4 slope

PARENT_3812_D = 98.552
PARENT_3812_J = 98.646
GATE_4PCT_D = PARENT_3812_D * 0.96
GATE_4PCT_J = PARENT_3812_J * 0.96
GATE_10PCT_D = PARENT_3812_D * 0.90


def project(parent_ms: float, delta_cpu_x4_ms: float, kappa: float = KAPPA) -> dict:
    naive = parent_ms + delta_cpu_x4_ms * kappa
    adj, pen = plan.apply_composition_overlap(parent_ms, naive, ALPHA)
    return {
        "parent_ms": round(parent_ms, 3),
        "delta_cpu_x4_ms": round(delta_cpu_x4_ms, 2),
        "naive_wall_ms": round(naive, 3),
        "overlap_penalty_ms": round(pen, 3),
        "wall_ms": round(adj, 3),
        "delta_pct": round((adj / parent_ms - 1.0) * 100.0, 2),
        "gb_s": round(OUT_BYTES_X4 / (adj * 1e6), 3),
        "pass_4pct": adj <= parent_ms * 0.96,
        "pass_10pct": adj <= parent_ms * 0.90,
    }


def main() -> None:
    prices, _ = plan.load_calibrated()
    # Exact stage active CPU x4 ms from 10t_par_fused model (`big-leaps.md` §1.2)
    stage_cpu_x4 = {
        "huffman_scan": 142.42,
        "mtf_rle2": 122.78,
        "pass1": 122.29,
        "elim_construct": 34.86,
        "elimination": 115.97,
        "elim_seal": 38.22,
        "wiring": 48.09,
        "chase_or_walk": 147.74,
        "spelling": 151.97,
        "settle_l1": 79.69,
    }
    _ = prices

    # Pre-registered Round 2 forecasts (BEFORE timing any micro-kernel)
    # Ratios expressed as fraction of that stage's active CPU x4 ms (negative = saving)
    pre_reg = {
        "A1_B9_u32_2blk": {
            "desc": "2-block L1d-resident B=9 u32 Huffman (24 KiB, +5.1% lookups, 2x bitbuf ILP)",
            "stage": "huffman_scan",
            "expected_ratio": 0.78,   # -22% serial chain cut, +5% lookups + 2-blk build saved
            "delta_cpu_x4_ms": stage_cpu_x4["huffman_scan"] * (0.78 - 1.0),
            "non_open": "Applies identically to all 431 Wikidata blocks and all 5 guardrail corpora",
        },
        "A1_B10_u16_2blk": {
            "desc": "2-block L1d-resident B=10 u16 Huffman (24 KiB, +4.1% lookups, u16 unpack)",
            "stage": "huffman_scan",
            "expected_ratio": 0.80,
            "delta_cpu_x4_ms": stage_cpu_x4["huffman_scan"] * (0.80 - 1.0),
            "non_open": "Applies identically to all 431 Wikidata blocks and all 5 guardrail corpora",
        },
        "A2_ymmmtf_2blk": {
            "desc": "2-block YMM lane-parallel algebraic-mask MTF (98.6% s<=32, 2.0 Port-5 uOps/lit, 1.056x imb)",
            "stage": "mtf_rle2",
            "expected_ratio": 0.76,   # Port-5 halved on Pass 2 (~65% of mtf_rle2), +6% imbalance + masks
            "delta_cpu_x4_ms": stage_cpu_x4["mtf_rle2"] * (0.76 - 1.0),
            "non_open": "Applies to all non-Open blocks with pos256 empty (text, pattern, runs, records)",
        },
        "A3_selfsync_revisit": {
            "desc": "Nov revisit: speculative 2-cursor inside same-table runs >=200 (55.7% syms)",
            "stage": "huffman_scan",
            "expected_ratio": 0.985,  # row 108 0.958-0.989x * 0.557 = ~-1.5%
            "delta_cpu_x4_ms": stage_cpu_x4["huffman_scan"] * (0.985 - 1.0),
            "non_open": "Dominated by A1 (100% coverage, zero self-sync waste)",
        },
        "B1_elim2_z2_symm": {
            "desc": "2-block interleaved Z2-symmetric branch-free eliminate_narrow (cuts 28% BadSpec + hides cmov)",
            "stage": "elimination",
            "expected_ratio": 0.85,
            "delta_cpu_x4_ms": stage_cpu_x4["elimination"] * (0.85 - 1.0),
            "non_open": "Open only (0 speculative cost on non-Open)",
        },
        "B3_pass1_avx2_scan": {
            "desc": "AVX2 16-wide parallel-prefix (N,+) pass1 (64.3% all-thin chunks, preserves B3b order)",
            "stage": "pass1",
            "expected_ratio": 0.88,
            "delta_cpu_x4_ms": stage_cpu_x4["pass1"] * (0.88 - 1.0),
            "non_open": "Open only",
        },
        "C1_spell16_litcomp": {
            "desc": "AVX2 16-wide/8-wide branch-free literal-run compaction (44.9% 8-all-lit, 29.4% 16-all-lit)",
            "stage": "spelling",
            "expected_ratio": 0.88,
            "delta_cpu_x4_ms": stage_cpu_x4["spelling"] * (0.88 - 1.0),
            "non_open": "Open only",
        },
        "C2_cluster96_chase": {
            "desc": "Clustered-anchor LCP 12-lane chase N=96 (-11.6 pp L1m, -1.35 pp L2m = -359K L2m/x1)",
            "stage": "chase_or_walk",
            # -359K L2m/x1 * 4 * 12 ns = -17.2 ms + L1m bonus (-3.08M * 4 * 0.5 ns = -6.2 ms)
            "expected_ratio": 0.86,
            "delta_cpu_x4_ms": -(359_000 * 4 * 12e-6 + 3_080_000 * 4 * 0.5e-6),
            "non_open": "Open only",
        },
    }

    results = {}
    print(f"Parent PR #3812: D={PARENT_3812_D:.3f} ms, J={PARENT_3812_J:.3f} ms | "
          f"4% gate: D<={GATE_4PCT_D:.3f} ms | 10% leap: D<={GATE_10PCT_D:.3f} ms | alpha={ALPHA}")
    print("-" * 105)
    print(f"{'ID':22s} {'dCPUx4':>8s} {'Wall(D)':>9s} {'d%':>7s} {'GB/s':>7s} {'4%?':>5s}  Description")
    print("-" * 105)
    comp_sum = 0.0
    for cid, spec in pre_reg.items():
        p = project(PARENT_3812_D, spec["delta_cpu_x4_ms"])
        results[cid] = {**spec, "forecast_3812_D": p}
        flag = "PASS" if p["pass_4pct"] else "miss"
        print(f"{cid:22s} {spec['delta_cpu_x4_ms']:+8.2f} {p['wall_ms']:9.3f} {p['delta_pct']:+6.2f}% {p['gb_s']:7.3f} {flag:>5s}  {spec['desc'][:50]}")
        if cid not in ("A1_B10_u16_2blk", "A3_selfsync_revisit"):
            comp_sum += spec["delta_cpu_x4_ms"]

    comp_all = project(PARENT_3812_D, comp_sum)
    results["COMP_PRE_REG_ALL"] = {"delta_cpu_x4_ms": round(comp_sum, 2), "forecast_3812_D": comp_all}
    print("-" * 105)
    print(f"{'COMP_PRE_REG_ALL':22s} {comp_sum:+8.2f} {comp_all['wall_ms']:9.3f} {comp_all['delta_pct']:+6.2f}% {comp_all['gb_s']:7.3f} {'LEAP!' if comp_all['pass_10pct'] else 'PASS' if comp_all['pass_4pct'] else 'miss':>5s}  A1_B9+A2+B1+B3+C1+C2")

    out_path = ROOT / "research" / "explorations" / "law-aware-mathematics-2026-12-20" / "results" / "round2-pre-reg-pricing.json"
    out_path.write_text(json.dumps(results, indent=2) + "\n")
    print(f"\nWrote {out_path}")


if __name__ == "__main__":
    main()
