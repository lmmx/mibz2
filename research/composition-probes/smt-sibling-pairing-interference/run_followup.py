#!/usr/bin/env python3
"""Controlled follow-up ablations isolating:
  1. True pairing benefit (T2 vs T1) with zero window confound across c_xfer and F
  2. Tiny-block inline confound check: T3 (immediate done credit, effectively doubling Open window)
     vs T1/T2 at W=74 (matched Open-block capacity) vs T1/T2 at W=40
  3. Kernel page-fault contention sweep (mmap_lock / buddy allocator scaling with active F)
     anchored to fresh v0.5.38 i9 counters (sys_ms = 255.6 ms = 21.0% of total core-ms)
  4. Unbounded assigned_q (next - front < W) vs bounded total in-flight (next - done < W)
  5. Exact clean falsification frontier for T1 & T2 (no inline_tiny window confound!)
     plus net extra-compute vs wall-speedup decomposition.
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import sim_smt_pairing as s


def main() -> None:
    csv_text = subprocess.check_output(
        ["git", "show", f"{s.BASE_REF_COMMIT}:{s.BASE_CSV_PATH}"], text=True
    )
    raw_blocks = s.load_clean_blocks(csv_text)
    fixed_ms = s.I9_V0538_MAGIC_SCAN_WALL_MS + s.I9_V0538_TEARDOWN_WALL_MS
    blks_b = s.scale_blocks(raw_blocks, 740.0, 453.0)
    blks_a = s.scale_blocks(raw_blocks, 700.0, 493.0)
    blks_c = s.scale_blocks(raw_blocks, 800.0, 393.0)
    blks_d = s.scale_blocks(raw_blocks, 5000.0, 1214.0)

    base_b = s.simulate(blks_b, s.SimParams(topology="base_homo", p_workers=10, f_workers=0, window=40, fixed_wall_ms=fixed_ms))
    base_b_74 = s.simulate(blks_b, s.SimParams(topology="base_homo", p_workers=10, f_workers=0, window=74, fixed_wall_ms=fixed_ms))

    out = {"base_b_w40": base_b, "base_b_w74": base_b_74}

    print("=== A. Deconfounding T3 inline_tiny vs Matched Open-Block Window (W=40 vs W=74) ===")
    deconf = []
    for f_n in [4, 6, 8, 10]:
        r1_40 = s.simulate(blks_b, s.SimParams(topology="T1_role_pinned", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fixed_ms))
        r2_40 = s.simulate(blks_b, s.SimParams(topology="T2_sibling_paired", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fixed_ms))
        r1_74 = s.simulate(blks_b, s.SimParams(topology="T1_role_pinned", p_workers=10, f_workers=f_n, window=74, fixed_wall_ms=fixed_ms))
        r2_74 = s.simulate(blks_b, s.SimParams(topology="T2_sibling_paired", p_workers=10, f_workers=f_n, window=74, fixed_wall_ms=fixed_ms))
        r3_40 = s.simulate(blks_b, s.SimParams(topology="T3_sibling_inline_tiny", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fixed_ms))
        r4_40 = s.simulate(blks_b, s.SimParams(topology="T4_role_inline_tiny", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fixed_ms))
        row = {
            "F": f_n,
            "T1_W40": r1_40["wall_ms"], "T2_W40": r2_40["wall_ms"],
            "T1_W74": r1_74["wall_ms"], "T2_W74": r2_74["wall_ms"],
            "T3_W40": r3_40["wall_ms"], "T4_W40": r4_40["wall_ms"],
            "T2_W40_live_mib": r2_40["peak_pending_mib"],
            "T2_W74_live_mib": r2_74["peak_pending_mib"],
            "T3_W40_live_mib": r3_40["peak_pending_mib"],
            "T2_minus_T1_W40": r2_40["wall_ms"] - r1_40["wall_ms"],
            "T2_minus_T1_W74": r2_74["wall_ms"] - r1_74["wall_ms"],
            "T3_minus_T2_W74": r3_40["wall_ms"] - r2_74["wall_ms"],
            "T3_minus_T4_W40": r3_40["wall_ms"] - r4_40["wall_ms"],
        }
        deconf.append(row)
        print(
            f"  F={f_n:2d}: T1@40={r1_40['wall_ms']:6.2f} T2@40={r2_40['wall_ms']:6.2f} ({row['T2_minus_T1_W40']:+5.2f}) | "
            f"T1@74={r1_74['wall_ms']:6.2f} T2@74={r2_74['wall_ms']:6.2f} ({row['T2_minus_T1_W74']:+5.2f}, live={r2_74['peak_pending_mib']:5.2f}MiB) | "
            f"T3@40={r3_40['wall_ms']:6.2f} T4@40={r4_40['wall_ms']:6.2f} (pair={row['T3_minus_T4_W40']:+5.2f}, vsT2@74={row['T3_minus_T2_W74']:+5.2f}, live={r3_40['peak_pending_mib']:5.2f}MiB)"
        )
    out["deconfound"] = deconf

    print("\n=== B. Window-Bound Residency Comparison: next-front < W (unbounded assigned_q) vs next-done < W ===")
    wb = []
    for f_n in [4, 6, 8, 10]:
        for bnd in [False, True]:
            r = s.simulate(blks_b, s.SimParams(topology="T2_sibling_paired", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fixed_ms, bound_assigned=bnd))
            wb.append({"F": f_n, "bound_assigned": bnd, "wall_ms": r["wall_ms"], "peak_blk": r["peak_pending_blocks"], "live_mib": r["peak_pending_mib"], "precap_mib": r["peak_pre_cap_mib"], "cross_pct": r["open_cross_core_pct"]})
            print(f"  F={f_n:2d} bound_assigned={str(bnd):5s}: wall={r['wall_ms']:6.2f}ms peak_blk={r['peak_pending_blocks']:3d} live={r['peak_pending_mib']:5.2f}MiB precap={r['peak_pre_cap_mib']:6.2f}MiB cross={r['open_cross_core_pct']:4.1f}%")
    out["window_bound"] = wb

    print("\n=== C. Pure Sibling Pairing (T2 vs T1, zero inline confound) across c_xfer (F=6, 10, W=40) ===")
    px = []
    for f_n in [6, 10]:
        for cx in [0.0, 20.0, 45.0, 90.0, 150.0]:
            r1 = s.simulate(blks_b, s.SimParams(topology="T1_role_pinned", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fixed_ms, c_xfer_us_per_343k=cx))
            r2 = s.simulate(blks_b, s.SimParams(topology="T2_sibling_paired", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fixed_ms, c_xfer_us_per_343k=cx))
            px.append({"F": f_n, "c_xfer_us": cx, "T1": r1["wall_ms"], "T2": r2["wall_ms"], "T2_minus_T1": r2["wall_ms"] - r1["wall_ms"], "T1_cross": r1["open_cross_core_pct"], "T2_cross": r2["open_cross_core_pct"]})
            print(f"  F={f_n:2d} c_xfer={cx:5.1f}us: T1={r1['wall_ms']:6.2f} ({r1['open_cross_core_pct']:4.1f}%) | T2={r2['wall_ms']:6.2f} ({r2['open_cross_core_pct']:4.1f}%) | T2-T1={r2['wall_ms']-r1['wall_ms']:+5.2f} ms")
    out["pairing_xfer"] = px

    print("\n=== D. Kernel Page-Fault Contention Sweep (finish_sys_frac=0.56 from fresh v0.5.38 sys=255.6/453ms) ===")
    fc = []
    for k_fc in [0.0, 0.03, 0.06, 0.12]:
        base_fc = s.simulate(blks_b, s.SimParams(topology="base_homo", p_workers=10, f_workers=0, window=40, fixed_wall_ms=fixed_ms, fault_contention_per_f=k_fc, finish_sys_frac=0.56))
        for f_n in [4, 6, 10]:
            r2 = s.simulate(blks_b, s.SimParams(topology="T2_sibling_paired", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fixed_ms, fault_contention_per_f=k_fc, finish_sys_frac=0.56))
            fc.append({"fault_k": k_fc, "F": f_n, "base": base_fc["wall_ms"], "T2": r2["wall_ms"], "ratio": r2["wall_ms"] / base_fc["wall_ms"], "extra_core_ms": r2["extra_compute_ms"]})
            print(f"  fault_k={k_fc:.2f} F={f_n:2d}: base={base_fc['wall_ms']:6.2f} T2={r2['wall_ms']:6.2f} ({r2['wall_ms']/base_fc['wall_ms']:.3f}x, extra={r2['extra_compute_ms']:+6.1f}ms)")
    out["fault_contention"] = fc

    print("\n=== E. Clean Falsification Frontier for T2_sibling_paired (no inline window confound!) ===")
    ff = []
    for rname, blks, fx in [("x4_A", blks_a, fixed_ms), ("x4_B", blks_b, fixed_ms), ("x4_C", blks_c, fixed_ms), ("distinct", blks_d, 10.0)]:
        bw = s.simulate(blks, s.SimParams(topology="base_homo", p_workers=10, f_workers=0, window=40, fixed_wall_ms=fx))["wall_ms"]
        for f_n in [4, 6, 10]:
            def solve(target_wall: float) -> float:
                lo, hi = 1.00, 3.00
                for _ in range(28):
                    mid = 0.5 * (lo + hi)
                    w = s.simulate(blks, s.SimParams(topology="T2_sibling_paired", p_workers=10, f_workers=f_n, window=40, fixed_wall_ms=fx, alpha_pf=mid, beta_fp=mid))["wall_ms"]
                    if w < target_wall:
                        lo = mid
                    else:
                        hi = mid
                return 0.5 * (lo + hi)
            abe = solve(bw)
            a5 = solve(0.95 * bw)
            ff.append({"regime": rname, "F": f_n, "base": bw, "a_be": abe, "E_be": 2.0/abe, "a_5p": a5, "E_5p": 2.0/a5})
            print(f"  {rname:8s} F={f_n:2d}: break-even a*={abe:.3f} (E_pair>={2.0/abe:.3f}) | -5% gain a*={a5:.3f} (E_pair>={2.0/a5:.3f})")
    out["falsification_T2"] = ff

    # Save
    out_path = HERE / "results" / "followup-ablations.json"
    out_path.write_text(json.dumps(out, indent=2))
    print(f"\nWrote {out_path}")


if __name__ == "__main__":
    main()
