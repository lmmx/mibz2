#!/usr/bin/env python3
"""Round 2 & Round 3 pricing of all surviving mathematical bridges & mutations in plan.py.

Every forecast names:
  - exact parent baseline (10t_par_fused 110.04 ms / worker-kernel-stack 101.13 ms / A1 94.49 ms)
  - exact 233-block counts from census-233.txt and micro-bench-233.txt
  - constructor + acquisition + consumer + non-lit lookup + COMPOSITION_OVERLAP_ALPHA (0.1641)
  - calibrated i9 L1/L2 miss model (VM timings flag dependency/instruction overhead only)
  - non-Open behavior (198/431 blocks, 8,895 B = 0.00424%, unchanged fallback path)
"""
from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "research" / "cost-map"))

from plan import CostPlanner, IdeaSpec, OUT_BYTES_X4  # noqa: E402

OPEN_M1 = 26_567_581.0
OPEN_NONLIT = 4_894_668.0  # inl_2_16 (3,186,535) + long (1,708,133) = 18.42% of m
BITS17_M_FRAC = 0.7023     # 187/233 blocks, m <= 131,072
BITS18_M_FRAC = 0.2977     # 46/233 blocks, 131,072 < m <= 262,144


def fmt(res: dict, parent_label: str, parent_ms: float) -> str:
    w = res["predicted"]["wall_ms"]
    d_pct = 100.0 * (w / parent_ms - 1.0)
    gb_s = OUT_BYTES_X4 / 1e9 / (w / 1e3)
    ov = res["predicted"]["overlap_penalty_ms"]
    ch_d = res["stages"]["chase_or_walk"]["delta_ms"]
    extra = res["delta"]["cpu_ms"] - ch_d
    return (
        f"{res['idea']:46s} | {w:6.2f} ms ({d_pct:+5.2f}% vs {parent_label}, {gb_s:.2f} GB/s) "
        f"| ov={ov:4.2f} | chΔ={ch_d:+6.2f} | ext={extra:+6.2f}"
    )


def main() -> None:
    planner = CostPlanner(build="default")
    base_res = planner.predict(IdeaSpec(name="BASE: 10t_par_fused"), mode="10t_par_fused")
    base_wall = base_res["baseline"]["wall_ms"]

    # Reference stack (worker-kernel-stack, #3772: 101.13 ms measured, 102.47 ms plan.py)
    stk_kwargs = dict(
        impls={"elimination": "V6_in_ctx", "elim_construct": "V6b", "spelling": "P6"},
        price_deltas={"wiring": "0.65x", "chase_or_walk": "0.80x"},
    )
    stk_res = planner.predict(IdeaSpec(name="REF: worker-kernel-stack", **stk_kwargs), mode="10t_par_fused")
    stk_wall = stk_res["predicted"]["wall_ms"]

    print(f"BASE 10t_par_fused (plan.py): {base_wall:.2f} ms (measured #3762: 109.08 ms) | 3% gate <= {base_wall * 0.97:.2f} ms")
    print(f"REF  worker-kernel-stack:     {stk_wall:.2f} ms (measured #3772: 101.13 ms) | 3% gate <= {stk_wall * 0.97:.2f} ms (vs 101.13: <= {101.13 * 0.97:.2f} ms)")
    print(f"  chase_or_walk base (x4): {base_res['stages']['chase_or_walk']['base_ms']:.2f} ms CPU x4 (L1=87.05%, L2=32.04%)")
    print()

    # Check exact L1/L2 deltas for key cache regimes
    print("=== ROUND 2: BRIDGE A & BRIDGE I (CALIBRATED i9 MODEL, PARENT = 10t_par_fused 110.04 ms) ===")
    r2_specs = [
        IdeaSpec(name="Bridge A-2.50B (FREE unpack ceiling)", chase_l1_miss_override=0.8139, chase_l2_miss_override=0.1171),
        IdeaSpec(name="Bridge A-2.25B (FREE unpack ceiling)", chase_l1_miss_override=0.7983, chase_l2_miss_override=0.0928),
        IdeaSpec(name="Bridge A-2.00B (FREE unpack ceiling)", chase_l1_miss_override=0.7794, chase_l2_miss_override=0.0719),
        IdeaSpec(name="Bridge A-2.25B (paid: L1 bitmap+pack)", chase_l1_miss_override=0.7983, chase_l2_miss_override=0.0928,
                 extra_ops_x1={"rand_hop_l1_32k": OPEN_M1 * 0.30}, extra_ms_x1=OPEN_M1 * (0.60 + 0.40) / 1e6),
        IdeaSpec(name="Bridge A-2.00B (micro: base+u16 ONLY)", chase_l1_miss_override=0.7794, chase_l2_miss_override=0.0719,
                 extra_ms_x1=30.07 / 4.0),  # measured +30.07 ms scaled x4 even without nl/F!
        IdeaSpec(name="Bridge A-2.00B (micro: disj d+b+nl+cf)", chase_l1_miss_override=0.7794, chase_l2_miss_override=0.0719,
                 extra_ms_x1=271.93 / 4.0),
        # Bridge I: 3B backward LF_m = (is_nonlit<<23)|(b1<<15)|off15 + C_kept[b1] (1 KiB L1d)
        # Note: 3B L2=18.76%, L1=83.82%. Paid adds:
        #   - measured slice-cast unpack + c_kept[b1] delta: +16.67 ms scaled x4 (WAIT: also separate non-lit + wiring + reverse!)
        #   - non-literal side lookup: 4.89M rows * 0.35 ns (L1d/L2 sparse code fetch) = +6.85 ms x4
        #   - backward emission / reversal buffer write: ~0.08 ns/B? Conservative +0.20 ns/row = +21.25 ms x4
        #   - wiring 3B unaligned write vs 4B aligned: +0.15 ns/row = +15.94 ms x4
        IdeaSpec(name="Bridge I: 3B LF_m (FREE ceiling)", chase_l1_miss_override=0.8382, chase_l2_miss_override=0.1876),
        IdeaSpec(name="Bridge I: 3B LF_m (paid: unpack+nonlit)", chase_l1_miss_override=0.8382, chase_l2_miss_override=0.1876,
                 extra_ms_x1=(16.67 + 6.85) / 4.0),
        IdeaSpec(name="Bridge I: 3B LF_m (full: +wire+rev)", chase_l1_miss_override=0.8382, chase_l2_miss_override=0.1876,
                 extra_ms_x1=(16.67 + 6.85 + 15.94 + 21.25) / 4.0),
        # 3B forward Psi_m (slice-cast, single load, ZERO c_kept lookup; note still missing 8-bit F byte!)
        IdeaSpec(name="Bridge A-3B fwd Psi_m (FREE, NO F!)", chase_l1_miss_override=0.8382, chase_l2_miss_override=0.1876),
        IdeaSpec(name="Bridge A-3B fwd Psi_m (+nonlit+chunkF)", chase_l1_miss_override=0.8382, chase_l2_miss_override=0.1876,
                 extra_ms_x1=(0.0 + 6.85 + OPEN_M1 * 0.25 / 1e6 * 4.0 + 15.94) / 4.0),
    ]
    for s in r2_specs:
        r = planner.predict(s, mode="10t_par_fused")
        print(fmt(r, "par_fused", base_wall))
    print()

    print("=== ROUND 3: MUTATIONS M1-M4 (CALIBRATED i9 MODEL, NON-OPEN 0.00424% UNCHANGED) ===")
    # M1: Fused 16B ChunkHeader (coalesce base + nl_bits + exc_off + chunk_f into 1 cache line)
    # Note: measured 2-load cache sim gave L1_miss = 131.27% (K=6) / 153.31% (K=5);
    # plan.py L1/L2 overrides use actual misses/m directly.
    m_specs = [
        # M1 K=6 FREE cache ceiling (only 2-load L1/L2 sim, ZERO branch/unpack/nonlit/wiring!)
        IdeaSpec(name="M1 K=6 hdr16 (FREE cache ceiling)", chase_l1_miss_override=1.3127, chase_l2_miss_override=0.1108),
        # M1 K=6 paid (calibrated cache + nonlit side lookup + exc wiring; note micro-bench was +169.44 ms x4!)
        IdeaSpec(name="M1 K=6 hdr16 (paid: micro + nonlit)", chase_l1_miss_override=1.3127, chase_l2_miss_override=0.1108,
                 extra_ms_x1=(169.44 + 6.85) / 4.0),
        # M1 K=5 FREE cache ceiling
        IdeaSpec(name="M1 K=5 hdr16 (FREE cache ceiling)", chase_l1_miss_override=1.5331, chase_l2_miss_override=0.1656),
        # M1 K=5 paid (micro + nonlit)
        IdeaSpec(name="M1 K=5 hdr16 (paid: micro + nonlit)", chase_l1_miss_override=1.5331, chase_l2_miss_override=0.1656,
                 extra_ms_x1=(124.42 + 6.85) / 4.0),
        # M2: Intrinsic per-block 17-bit (187/233 blks, 70.23% m) vs 18-bit (46/233 blks, 29.77% m) routing
        # Even at FREE unpack, weighted L2 between 2.125B (17b) and 2.25B (18b):
        # L2(17b) ~= 0.0823, L2(18b) = 0.0928 -> weighted 0.0854 (vs uniform 18b 0.0928 = -0.0074 L2!)
        IdeaSpec(name="M2 17b/18b routed (FREE unpack ceiling)",
                 chase_l1_miss_override=BITS17_M_FRAC * 0.789 + BITS18_M_FRAC * 0.7983,
                 chase_l2_miss_override=BITS17_M_FRAC * 0.0823 + BITS18_M_FRAC * 0.0928),
        IdeaSpec(name="M2 17b/18b routed (paid: +0.50ns/row)",
                 chase_l1_miss_override=BITS17_M_FRAC * 0.789 + BITS18_M_FRAC * 0.7983,
                 chase_l2_miss_override=BITS17_M_FRAC * 0.0823 + BITS18_M_FRAC * 0.0928,
                 extra_ms_x1=OPEN_M1 * 0.50 / 1e6),
        # M3: Split aligned 1B b1 + 2B ((nl<<15)|off15) backward LF_m
        # Free cache ceiling (calibrated i9 L1=167.26%, L2=32.81% — WORSE than 4B!)
        IdeaSpec(name="M3 split 1B+2B LF_m (FREE i9 cache)", chase_l1_miss_override=1.6726, chase_l2_miss_override=0.3281),
        IdeaSpec(name="M3 split 1B+2B LF_m (+nonlit+rev)", chase_l1_miss_override=1.6726, chase_l2_miss_override=0.3281,
                 extra_ms_x1=(6.85 + 21.25) / 4.0),
    ]
    for s in m_specs:
        r = planner.predict(s, mode="10t_par_fused")
        print(fmt(r, "par_fused", base_wall))
    print()

    print("=== ROUND 3: COMPOSITIONS VS worker-kernel-stack (plan.py 102.47 ms / i9 101.13 ms) ===")
    stk_specs = [
        IdeaSpec(name="Stack + Bridge I 3B (FREE ceiling)", **stk_kwargs,
                 chase_l1_miss_override=0.8382, chase_l2_miss_override=0.1876),
        IdeaSpec(name="Stack + Bridge I 3B (paid+nonlit)", **stk_kwargs,
                 chase_l1_miss_override=0.8382, chase_l2_miss_override=0.1876,
                 extra_ms_x1=(16.67 + 6.85) / 4.0),
        IdeaSpec(name="Stack + Bridge A-2.00B (FREE ceiling)", **stk_kwargs,
                 chase_l1_miss_override=0.7794, chase_l2_miss_override=0.0719),
        IdeaSpec(name="Stack + Bridge A-2.00B (+base ONLY)", **stk_kwargs,
                 chase_l1_miss_override=0.7794, chase_l2_miss_override=0.0719,
                 extra_ms_x1=30.07 / 4.0),
        IdeaSpec(name="Stack + M1 K=6 hdr16 (FREE cache)", **stk_kwargs,
                 chase_l1_miss_override=1.3127, chase_l2_miss_override=0.1108),
        IdeaSpec(name="Stack + M2 17b/18b (FREE ceiling)", **stk_kwargs,
                 chase_l1_miss_override=BITS17_M_FRAC * 0.789 + BITS18_M_FRAC * 0.7983,
                 chase_l2_miss_override=BITS17_M_FRAC * 0.0823 + BITS18_M_FRAC * 0.0928),
        IdeaSpec(name="Stack + M2 17b/18b (paid +0.50ns/r)", **stk_kwargs,
                 chase_l1_miss_override=BITS17_M_FRAC * 0.789 + BITS18_M_FRAC * 0.7983,
                 chase_l2_miss_override=BITS17_M_FRAC * 0.0823 + BITS18_M_FRAC * 0.0928,
                 extra_ms_x1=OPEN_M1 * 0.50 / 1e6),
    ]
    for s in stk_specs:
        r = planner.predict(s, mode="10t_par_fused")
        print(fmt(r, "stack", stk_wall))


if __name__ == "__main__":
    main()
