#!/usr/bin/env python3
"""233-block Wikidata promotion pricing via research/cost-map/plan.py.

Prices every verified correct candidate against BOTH actual parents with overlap (alpha=0.1641):
- Parent 1: #3812 retained-ranks on worker-kernel-stack (98.552 ms D / 98.646 ms J forecast)
- Parent 2: atlas-stack standalone (97.57 ms D / 98.66 ms J forecast) and
            atlas-stack + retained-ranks composed (where D5 fused seal-and-wire applies)

Also reports a conservative matched-VM-ratio sensitivity for the new AVX2 fused candidates so
no cross-anchor ratio difference can masquerade as a 3% win.
"""
from __future__ import annotations

import csv
import json
import sys
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
RES = HERE / "results"
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "research/cost-map"))

import plan  # noqa: E402
import prices  # noqa: E402
import dsl  # noqa: E402


def gbps_x4(wall_ms: float) -> float:
    return (plan.OUT_BYTES_X4 / 1e9) / (wall_ms / 1e3)


def verify_census_reconciles() -> dict[str, Any]:
    """Reconcile results/census-233.tsv to 0 residual against block-costs.tsv."""
    bc_path = ROOT / "research/cost-map/results/block-costs.tsv"
    c_path = RES / "census-233.tsv"
    bc_rows: dict[int, dict[str, int]] = {}
    with bc_path.open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            if r["is_open"] == "1":
                bc_rows[int(r["block"])] = {k: int(float(v)) for k, v in r.items()}
    c_rows: dict[int, dict[str, int]] = {}
    with c_path.open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            c_rows[int(r["block"])] = {k: int(v) for k, v in r.items()}
    assert set(bc_rows.keys()) == set(c_rows.keys()) and len(c_rows) == 233
    fields = [("n", "n"), ("mtf_runs", "cap127_recs"), ("m", "m"), ("strips", "strips"),
              ("init_nodes", "init_nodes"), ("steps", "steps"), ("bot_wins", "bot_wins"),
              ("top_wins", "top_wins"), ("equal", "equal"), ("self_close", "self_close"),
              ("bands", "bands"), ("bands_long", "bands_long")]
    residuals: dict[str, int] = {}
    for bk, ck in fields:
        res = sum(abs(bc_rows[i][bk] - c_rows[i][ck]) for i in bc_rows)
        residuals[bk] = res
        assert res == 0, f"non-zero residual on {bk}: {res}"
    return {"blocks_open": 233, "residuals": residuals}


def price_delta_via_plan(
    planner: plan.CostPlanner,
    parent_wall_ms: float,
    delta_cpu_by_stage_x4_ms: dict[str, float],
) -> dict[str, Any]:
    """Transport exact per-stage x4 CPU deltas through plan.py with overlap enabled."""
    base_res = planner.predict(plan.IdeaSpec(), "10t_par_fused")
    stages = base_res["stages"]
    overrides: dict[str, float] = {}
    for st_name, d_ms in delta_cpu_by_stage_x4_ms.items():
        if abs(d_ms) < 1e-9:
            continue
        st = stages[st_name]
        ns = st["base_ns"] * (1.0 + d_ms / st["base_ms"])
        if ns < 0.0:
            # Clamp only for display if a synthetic loss-control explodes negatively; none of our real arms do
            ns = 0.0
        overrides[st_name] = ns
    pred = planner.predict(plan.IdeaSpec(price_abs_ns=overrides, composition_overlap=True), "10t_par_fused")
    wall_delta = pred["delta"]["wall_ms"]
    new_wall = parent_wall_ms + wall_delta
    pct = (new_wall / parent_wall_ms - 1.0) * 100.0
    return {
        "parent_wall_ms": round(parent_wall_ms, 3),
        "delta_cpu_x4_ms": round(sum(delta_cpu_by_stage_x4_ms.values()), 3),
        "delta_cpu_by_stage_x4_ms": {k: round(v, 3) for k, v in delta_cpu_by_stage_x4_ms.items()},
        "overlap_penalty_ms": round(pred["predicted"]["overlap_penalty_ms"], 3),
        "delta_wall_ms": round(wall_delta, 3),
        "pred_wall_ms": round(new_wall, 3),
        "pred_pct": round(pct, 3),
        "pred_gb_s": round(gbps_x4(new_wall), 3),
        "clears_3pct": pct <= -3.0,
    }


def _stage_split_for_constructor(prog: tuple[str, ...], ptbl: dict[str, prices.PrimitivePrice]) -> tuple[float, float]:
    """Return (pass1_x4_ms, elim_construct_x4_ms) for a constructor program."""
    pass1_ops = {
        "fused_pass1_shipped",
        "fused_run_traverse_dom_compact_and_outq",
        "fused_run_traverse_dom_buckets_and_outq",
        "fused_run_traverse_gap_and_outq",
        "stream_open_gap_profile",
        "stream_open_gap_profile_keep_thin",
        "stream_open_dom_compact_keep_thin",
        "stream_open_dom_buckets_keep_thin",
        "stream_attach_outq",
        "stream_attach_thin_runs",
        "split_primary",
        "histogram_all",
        "filter_strips",
        "filter_thin_runs",
        "scatter_thin_outq",
        "scatter_thin_flatq",
        "rle_decode",
        "rle_encode",
        "build_lf_counting_sort",
    }
    p1 = sum(ptbl[op].i9_10t_ms_x4 for op in prog if op in pass1_ops)
    ec = sum(
        ptbl[op].i9_10t_ms_x4
        for op in prog
        if op not in pass1_ops and op not in ("elim_and_seal", "elim_and_fused_seal_wire", "materialize")
    )
    return p1, ec


def main() -> None:
    recon = verify_census_reconciles()
    search_doc = json.loads((RES / "search-results.json").read_text())
    step3 = json.loads((ROOT / "research/cost-map/results/step3-candidates.json").read_text())
    atlas_pred = json.loads((ROOT / "research/explorations/atlas-hill-climb-2026-12-20/i9/prediction.json").read_text())

    # Actual parent walls (Wikidata x4, 10T)
    p3812 = {
        "default": float(step3["candidates"]["candidate_b_retained_ranks_on_worker_stack"]["wikidata_x4_10t"]["default"]["pred_ms"]),
        "jcc32": float(step3["candidates"]["candidate_b_retained_ranks_on_worker_stack"]["wikidata_x4_10t"]["jcc32"]["pred_ms"]),
    }
    p_atlas = {
        "default": float(atlas_pred["predictions"]["pf_wk_atlas_vs_pf_wk"]["default"]["wall_ms"]),
        "jcc32": float(atlas_pred["predictions"]["pf_wk_atlas_vs_pf_wk"]["jcc32"]["wall_ms"]),
    }
    # Composed atlas-stack + #3812 retained-ranks estimate (from #3812 + atlas-stack D1+D9+D5+I1b+H2 delta, overlap-adjusted)
    p_atlas_ret = {}
    for b in ("default", "jcc32"):
        wk_ms = float(atlas_pred["parents"]["pf_wk"]["measured_i9_wall_ms"][b])
        atlas_d = p_atlas[b] - wk_ms
        rr_d = float(step3["candidates"]["candidate_b_retained_ranks_on_worker_stack"]["wikidata_x4_10t"][b]["gross_delta_ms"])
        naive = wk_ms + atlas_d + rr_d
        adj, _ = plan.apply_composition_overlap(wk_ms, naive, plan.COMPOSITION_OVERLAP_ALPHA)
        p_atlas_ret[b] = round(adj, 3)

    # Programs to price: all verified distinct constructor families + loss controls
    named_candidates: list[tuple[str, tuple[str, ...], str]] = [
        ("ref_classic", dsl.REF_CLASSIC, "Classic Pass 1 + finish_with + 3-pass arena (baseline)"),
        ("ref_retained_3812", dsl.REF_RETAINED_RANKS_3812, "#3812 retained-ranks on worker-kernel-stack (Parent 1)"),
        (
            "fused_dom_compact",
            ("fused_run_traverse_dom_compact_and_outq", "fused_close_arena_compact", "elim_and_seal"),
            "Single AVX2 Pass 1 emitting DomNodes + 8B CompactStrips + close (deletes strips_raw & domain pass)",
        ),
        (
            "fused_dom_buckets",
            ("fused_run_traverse_dom_buckets_and_outq", "fused_close_arena_buckets", "elim_and_seal"),
            "Single AVX2 Pass 1 emitting DomNodes + per-byte FIFO buckets + close (deletes image scatter)",
        ),
        (
            "fused_gap_and_outq_scalar",
            ("stream_open_gap_profile_keep_thin", "stream_attach_outq", "fused_hist_prefix_rank",
             "counting_sort_strips_rank", "build_arena_from_dom_img", "elim_and_seal"),
            "Single scalar run traversal accumulating GapProfile + OutQ16 (shows scalar regression vs AVX2)",
        ),
        (
            "unfused_pieces_rank",
            ("split_primary", "histogram_all", "filter_strips", "seg_scan_dom_gaps",
             "fused_hist_prefix_rank", "counting_sort_strips_rank", "build_arena_from_dom_img",
             "scatter_thin_outq", "elim_and_seal"),
            "Unfused whole-array pieces pipeline (loss control)",
        ),
    ]

    # Also include any additional unique verified candidate from search-results.json not already listed
    seen_progs = {prog for _, prog, _ in named_candidates}
    for v in search_doc["verified_candidates"]:
        prog = tuple(v["prog"])
        # Normalize elim_and_fused_seal_wire variant separately under atlas-stack comparison
        if prog not in seen_progs and "elim_and_fused_seal_wire" not in prog:
            seen_progs.add(prog)
            named_candidates.append((f"synth_{len(named_candidates)}", prog, v["change_summary"]))

    results: dict[str, Any] = {
        "schema": 1,
        "census_reconciliation": recon,
        "overlap_alpha": plan.COMPOSITION_OVERLAP_ALPHA,
        "parents_wall_ms": {
            "retained_3812_worker_stack": p3812,
            "atlas_stack_standalone": p_atlas,
            "atlas_stack_plus_retained_est": p_atlas_ret,
        },
        "candidates": {},
        "any_clears_3pct": False,
    }

    any_pass = False
    for build in ("default", "jcc32"):
        planner = plan.CostPlanner(build=build)
        ptbl = prices.build_price_table(build)
        vm = json.loads((RES / f"vm-bench-{build}.json").read_text())["primitives"]
        r_p1 = ptbl["fused_pass1_shipped"].anchor_ratio

        ref_p1, ref_ec = _stage_split_for_constructor(dsl.REF_RETAINED_RANKS_3812, ptbl)
        cl_p1, cl_ec = _stage_split_for_constructor(dsl.REF_CLASSIC, ptbl)

        for cname, prog, desc in named_candidates:
            p1, ec = _stage_split_for_constructor(prog, ptbl)
            d_vs_3812 = {"pass1": p1 - ref_p1, "elim_construct": ec - ref_ec}
            d_vs_classic = {"pass1": p1 - cl_p1, "elim_construct": ec - cl_ec}

            vs_3812 = price_delta_via_plan(planner, p3812[build], d_vs_3812)
            # Against atlas-stack standalone (classic arena + D5 fused seal-wire)
            vs_atlas = price_delta_via_plan(planner, p_atlas[build], d_vs_classic)
            # Against atlas-stack + retained-ranks composed (where D5 + retained-ranks apply)
            vs_atlas_ret = price_delta_via_plan(planner, p_atlas_ret[build], d_vs_3812)

            # Check uniform matched-VM-ratio sensitivity for the two new AVX2 fused candidates
            sens_vm = None
            if cname == "fused_dom_compact":
                vm_cand = vm["prim_fused_dom_compact_and_outq_avx2"]["med_ms_x1"] + vm["prim_close_arena_from_compact"]["med_ms_x1"]
                vm_ref = vm["anchor_pass1_slot8_avx2"]["med_ms_x1"] + vm["anchor_rank_nodes"]["med_ms_x1"]
                dp1_vm = (vm["prim_fused_dom_compact_and_outq_avx2"]["med_ms_x1"] - vm["anchor_pass1_slot8_avx2"]["med_ms_x1"]) * r_p1 * 4.0
                dec_vm = (vm["prim_close_arena_from_compact"]["med_ms_x1"] - vm["anchor_rank_nodes"]["med_ms_x1"]) * r_p1 * 4.0
                sens_vm = {
                    "vm_cand_ms_x1": round(vm_cand, 3),
                    "vm_ref_3812_ms_x1": round(vm_ref, 3),
                    "vm_delta_ms_x1": round(vm_cand - vm_ref, 3),
                    "vm_ratio": round(vm_cand / vm_ref, 4),
                    "uniform_anchor_ratio": round(r_p1, 4),
                    "vs_3812": price_delta_via_plan(planner, p3812[build], {"pass1": dp1_vm, "elim_construct": dec_vm}),
                }
            elif cname == "fused_dom_buckets":
                vm_cand = vm["prim_fused_dom_buckets_and_outq_avx2"]["med_ms_x1"] + vm["prim_close_arena_from_buckets"]["med_ms_x1"]
                vm_ref = vm["anchor_pass1_slot8_avx2"]["med_ms_x1"] + vm["anchor_rank_nodes"]["med_ms_x1"]
                dp1_vm = (vm["prim_fused_dom_buckets_and_outq_avx2"]["med_ms_x1"] - vm["anchor_pass1_slot8_avx2"]["med_ms_x1"]) * r_p1 * 4.0
                dec_vm = (vm["prim_close_arena_from_buckets"]["med_ms_x1"] - vm["anchor_rank_nodes"]["med_ms_x1"]) * r_p1 * 4.0
                sens_vm = {
                    "vm_cand_ms_x1": round(vm_cand, 3),
                    "vm_ref_3812_ms_x1": round(vm_ref, 3),
                    "vm_delta_ms_x1": round(vm_cand - vm_ref, 3),
                    "vm_ratio": round(vm_cand / vm_ref, 4),
                    "uniform_anchor_ratio": round(r_p1, 4),
                    "vs_3812": price_delta_via_plan(planner, p3812[build], {"pass1": dp1_vm, "elim_construct": dec_vm}),
                }

            # Gate check against actual new parents (not re-counting already-shipped #3812 vs classic!)
            if cname not in ("ref_classic", "ref_retained_3812"):
                if vs_3812["clears_3pct"] or vs_atlas_ret["clears_3pct"]:
                    any_pass = True

            cdict = results["candidates"].setdefault(cname, {"prog": list(prog), "description": desc, "builds": {}})
            cdict["builds"][build] = {
                "pass1_x4_ms": round(p1, 3),
                "elim_construct_x4_ms": round(ec, 3),
                "vs_3812_worker_stack": vs_3812,
                "vs_atlas_stack_standalone": vs_atlas,
                "vs_atlas_stack_plus_retained": vs_atlas_ret,
                "uniform_vm_ratio_sensitivity": sens_vm,
            }

    results["any_clears_3pct"] = any_pass
    (RES / "promotion-pricing.json").write_text(json.dumps(results, indent=2) + "\n")

    print("=== PROMOTION PRICING SUMMARY (233 Open Wikidata blocks, plan.py alpha=0.1641) ===")
    for cname, info in results["candidates"].items():
        print(f"\n[{cname}] {info['description']}")
        for build in ("default", "jcc32"):
            b = info["builds"][build]
            v38 = b["vs_3812_worker_stack"]
            va = b["vs_atlas_stack_standalone"]
            var = b["vs_atlas_stack_plus_retained"]
            print(f"  {build:7s} vs #3812 ({v38['parent_wall_ms']:.3f} ms): {v38['pred_wall_ms']:7.3f} ms ({v38['pred_pct']:+6.2f}%, cpuΔ={v38['delta_cpu_x4_ms']:+7.2f}, ov={v38['overlap_penalty_ms']:.2f}) [{'PASS' if v38['clears_3pct'] else 'FAIL'}]")
            print(f"  {build:7s} vs atlas ({va['parent_wall_ms']:.3f} ms): {va['pred_wall_ms']:7.3f} ms ({va['pred_pct']:+6.2f}%, cpuΔ={va['delta_cpu_x4_ms']:+7.2f})")
            print(f"  {build:7s} vs a+ret ({var['parent_wall_ms']:.3f} ms): {var['pred_wall_ms']:7.3f} ms ({var['pred_pct']:+6.2f}%, cpuΔ={var['delta_cpu_x4_ms']:+7.2f})")
            if b["uniform_vm_ratio_sensitivity"]:
                s = b["uniform_vm_ratio_sensitivity"]
                sv = s["vs_3812"]
                print(f"    (raw VM 1x: {s['vm_cand_ms_x1']:.3f} vs {s['vm_ref_3812_ms_x1']:.3f} ms [{s['vm_delta_ms_x1']:+.3f} ms, {s['vm_ratio']:.4f}x] -> uniform-ratio vs #3812: {sv['pred_wall_ms']:.3f} ms [{sv['pred_pct']:+.2f}%])")
    print(f"\nANY NEW CANDIDATE CLEARS >= 3%: {any_pass}")


if __name__ == "__main__":
    main()
