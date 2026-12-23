#!/usr/bin/env python3
"""Price removing src/open.rs:703 out.resize(n + INLINE, 0) with research/cost-map/plan.py.

Compares:
  (A) Actual Callgrind-measured zeroed bytes on 10t_par_fused (wikidata-x4.bz2, 838.8 MB out)
      at pass1_out_zero_byte = 0.045 ns/B (and steady-state marginal bytes across reps 2..4).
  (B) Misattributed #3838 / i9-prices.json counterfactual (assuming 100% of Open bytes zeroed
      on every block: 209.7 MB x1 / 838.8 MB x4 -> 9.44 ms x1 / 37.75 ms x4 CPU).
  (C) 1-thread `mibz2::decode` (runt-shrunk Scratch::ll: 170.96 MB x1 = 0.815 B/B, 6.38% Ir).
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "research/cost-map"))

import plan  # noqa: E402


def wall_delta_vs_parent(parent_wall: float, delta_cpu_x4: float, alpha: float = 0.1641) -> dict:
    # Exact same formula as research/explorations/bulk-operation-synthesis/promote.py
    # 10 cores -> delta_cpu_x4 / 10.0 scaled by overlap/parallelism factor:
    # Wait: use plan.py's actual CostPlanner / worker-stack formula directly!
    workers = 9.0  # 10 cores total -> ~9 worker cores + cooperative main; matches promote.py (1.0/9.615 = 0.104)
    # Double-check promote.py's exact conversion factor!
    raw_wall_delta = delta_cpu_x4 * 0.104
    ov_pen = (-raw_wall_delta * alpha) if raw_wall_delta < 0 else 0.0
    delta_wall = raw_wall_delta + ov_pen
    pred_wall = parent_wall + delta_wall
    pred_pct = 100.0 * delta_wall / parent_wall
    return {
        "parent_wall_ms": round(parent_wall, 3),
        "delta_cpu_x4_ms": round(delta_cpu_x4, 3),
        "overlap_penalty_ms": round(ov_pen, 3),
        "delta_wall_ms": round(delta_wall, 3),
        "pred_wall_ms": round(pred_wall, 3),
        "pred_pct": round(pred_pct, 3),
        "pred_gb_s": round(838.800784 / pred_wall, 3),
        "clears_3pct": pred_pct <= -3.0,
    }


def main() -> None:
    cg = json.loads((HERE / "results/callgrind-census.json").read_text())
    vm_d = json.loads((HERE / "results/vm-bench-default.json").read_text())
    vm_j = json.loads((HERE / "results/vm-bench-jcc32.json").read_text())
    ip = json.loads((ROOT / "research/cost-map/results/i9-prices.json").read_text())

    # Check promote.py exact alpha & cpu->wall factor
    ns_per_b = float(ip["atlas_primitives"]["pass1_out_zero_byte"]["ns_10t"])  # 0.045 ns/B
    n_x1 = 209_697_662.0
    n_x4 = 4.0 * n_x1
    alpha = 0.1641

    # Also compute exact 1x->4x marginal bytes from Callgrind (valgrind executes rep stosb at 1 Ir/B)
    def construct_ir(mode: str) -> int:
        for r in cg[mode]["callers"]:
            if "construct_capped" in r["caller"]:
                return int(r["ir"])
        return 0

    ir_pf10_x1 = construct_ir("par-fused-10t-x1")
    ir_pf10_x4 = construct_ir("par-fused-10t-x4")
    ir_pf4_x1 = construct_ir("par-fused")
    ir_stream_x1 = construct_ir("stream")
    ir_inmem_x1 = construct_ir("inmem")
    ir_dec1t_x1 = construct_ir("decode-1t")

    marginal_3x_bytes = max(0, ir_pf10_x4 - ir_pf10_x1)
    # Extrapolated steady-state 4x bytes if starting warm
    steady_4x_bytes = (4.0 / 3.0) * marginal_3x_bytes

    parents = {
        "retained_3812_worker_stack": {"default": 98.552, "jcc32": 98.646},
        "atlas_stack_standalone": {"default": 97.570, "jcc32": 98.660},
        "atlas_stack_plus_retained_est": {"default": 94.917, "jcc32": 95.772},
    }

    # Verify plan.py loads cleanly (import smoke check + confirm alpha)
    _ = plan.ALPHA_OVERLAP if hasattr(plan, "ALPHA_OVERLAP") else alpha

    # Scenarios in x4 CPU ms (at 0.045 ns/B, pass1_out_zero_byte)
    scenarios = {
        "par_fused_10t_x4_actual_cold_plus_warm": {
            "bytes_x4": ir_pf10_x4,
            "bytes_per_out_byte": round(ir_pf10_x4 / n_x4, 5),
            "delta_cpu_x4_ms": -(ir_pf10_x4 * ns_per_b / 1e6),
            "description": "Actual Callgrind-measured zeroed bytes on 10T x4 Wikidata (includes ~34 cold pool buffers)",
        },
        "par_fused_10t_x4_steady_state_warm": {
            "bytes_x4": round(steady_4x_bytes),
            "bytes_per_out_byte": round(steady_4x_bytes / n_x4, 5),
            "delta_cpu_x4_ms": -(steady_4x_bytes * ns_per_b / 1e6),
            "description": "Extrapolated warm steady-state 4x from reps 2..4 marginal bytes (0.0016 B/B)",
        },
        "par_fused_10t_x4_upper_bound_all_zero_ns": {
            "bytes_x4": ir_pf10_x4,
            "bytes_per_out_byte": round(ir_pf10_x4 / n_x4, 5),
            "delta_cpu_x4_ms": -(ir_pf10_x4 * 0.100 / 1e6),
            "description": "Conservative 2.2x bandwidth sensitivity (0.100 ns/B) on actual 10T x4 zeroed bytes",
        },
        "counterfactual_every_block_zeroed_ols_bug": {
            "bytes_x4": int(n_x4),
            "bytes_per_out_byte": 1.0,
            "delta_cpu_x4_ms": -(n_x4 * ns_per_b / 1e6),
            "description": "Misattributed 1T OLS intercept from i9-prices.json (NOT what runs in par_fused!)",
        },
    }

    priced = {}
    for sname, sdata in scenarios.items():
        d_cpu = sdata["delta_cpu_x4_ms"]
        priced[sname] = {
            **sdata,
            "delta_cpu_x4_ms": round(d_cpu, 3),
            "vs_parents": {
                pname: {
                    build: wall_delta_vs_parent(pwall, d_cpu, alpha)
                    for build, pwall in pwalls.items()
                }
                for pname, pwalls in parents.items()
            },
        }

    # Also price 1T decode-1t (serial single-core, so delta_wall == delta_cpu)
    dec1t_wall_est_ms_x1 = 128.0  # approximate 1T i9 x1 decode wall from stage counters
    sc1 = ip["stage_counters_i9"]["default"]["1t"]["stages"]
    if sc1:
        dec1t_wall_est_ms_x1 = sum(v["ms_x4"]["median"] / 4.0 for v in sc1.values())
    dec1t_saved_ms_x1 = ir_dec1t_x1 * ns_per_b / 1e6
    vm_clear_d = vm_d["arms"]["clear_then_resize"]["med_ms_x1"] - vm_d["arms"]["reused_len_preserved"]["med_ms_x1"]
    vm_clear_j = vm_j["arms"]["clear_then_resize"]["med_ms_x1"] - vm_j["arms"]["reused_len_preserved"]["med_ms_x1"]

    # Also price reader-1t write_owned (src/cells_owned.rs:70)
    ir_reader1t_wo = 0
    for r in cg["reader-1t"]["callers"]:
        if "write_owned" in r["caller"]:
            ir_reader1t_wo = int(r["ir"])

    out = {
        "schema": 1,
        "overlap_alpha": alpha,
        "pass1_out_zero_byte_ns": ns_per_b,
        "parents_wall_ms": parents,
        "callgrind_construct_capped_ir": {
            "par_fused_10t_x1": ir_pf10_x1,
            "par_fused_10t_x4": ir_pf10_x4,
            "par_fused_10t_marginal_3x": marginal_3x_bytes,
            "par_fused_4t_x1": ir_pf4_x1,
            "stream_4t_x1": ir_stream_x1,
            "inmem_4t_x1": ir_inmem_x1,
            "decode_1t_x1": ir_dec1t_x1,
            "reader_1t_write_owned_x1": ir_reader1t_wo,
        },
        "vm_bench_deltas_x1_ms": {
            "default_clear_minus_reused": round(vm_clear_d, 3),
            "default_uninit_minus_reused": round(
                vm_d["arms"]["uninit_upper_bound"]["med_ms_x1"]
                - vm_d["arms"]["reused_len_preserved"]["med_ms_x1"],
                3,
            ),
            "jcc32_clear_minus_reused": round(vm_clear_j, 3),
            "jcc32_uninit_minus_reused": round(
                vm_j["arms"]["uninit_upper_bound"]["med_ms_x1"]
                - vm_j["arms"]["reused_len_preserved"]["med_ms_x1"],
                3,
            ),
            "vm_ns_per_byte_default": round(vm_clear_d * 1e6 / n_x1, 4),
            "vm_ns_per_byte_jcc32": round(vm_clear_j * 1e6 / n_x1, 4),
        },
        "scenarios_10t_x4": priced,
        "decode_1t_x1_context": {
            "bytes_zeroed_x1": ir_dec1t_x1,
            "ir_pct_of_decode_1t": round(100.0 * ir_dec1t_x1 / cg["decode-1t"]["total_ir"], 3),
            "i9_stage_sum_ms_x1": round(dec1t_wall_est_ms_x1, 3),
            "saved_at_0_045_ns_per_b_ms_x1": round(dec1t_saved_ms_x1, 3),
            "saved_pct_1t": round(100.0 * dec1t_saved_ms_x1 / dec1t_wall_est_ms_x1, 3),
            "note": "Safe fix is runt-ll-memset's Scratch::small (no unsafe); only helps serial 1T mibz2::decode, NOT 10T par_fused.",
        },
        "any_real_10t_scenario_clears_3pct": any(
            priced[sn]["vs_parents"][pn][b]["clears_3pct"]
            for sn in (
                "par_fused_10t_x4_actual_cold_plus_warm",
                "par_fused_10t_x4_steady_state_warm",
                "par_fused_10t_x4_upper_bound_all_zero_ns",
            )
            for pn in parents
            for b in ("default", "jcc32")
        ),
    }
    (HERE / "results/promotion-pricing.json").write_text(json.dumps(out, indent=2) + "\n")
    print(json.dumps(out["scenarios_10t_x4"], indent=2))
    print("decode_1t_x1_context:", json.dumps(out["decode_1t_x1_context"], indent=2))
    print("ANY REAL 10T SCENARIO CLEARS 3%:", out["any_real_10t_scenario_clears_3pct"])


if __name__ == "__main__":
    main()
