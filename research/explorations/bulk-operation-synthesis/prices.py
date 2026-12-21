#!/usr/bin/env python3
"""Calibrated i9-10900K price table for the bulk-operation synthesis DSL.

Rules (docs/journal/2026-12-20-bulk-operation-synthesis.md §8):
- Every primitive and explicit fused primitive is priced from research/cost-map/results/i9-prices.json
  and matched-anchor real-data kernel measurements (vm-bench-{default,jcc32}.json, 233 Open blocks).
- NO percentage discounts for fusion.
- When a composable stream pair (stream_open_X + stream_attach_Y) models a measured single-traversal
  fused primitive, price(stream_open_X) + price(stream_attach_Y) == price(fused_X_and_Y) EXACTLY.
- Derived prices from VM ratios are explicitly tagged "[DERIVED]" alongside raw VM timings and
  anchor ratios; never mislabelled as physical i9 measurements.
"""
from __future__ import annotations

import json
from dataclasses import dataclass
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
RES = HERE / "results"
ROOT = HERE.parents[2]


@dataclass(frozen=True)
class PrimitivePrice:
    name: str
    i9_10t_ms_x1: float
    source: str  # "i9_direct" or "[DERIVED] vm_anchored"
    anchor: str
    anchor_ratio: float
    vm_ms_x1: float
    note: str = ""

    @property
    def i9_10t_ms_x4(self) -> float:
        return 4.0 * self.i9_10t_ms_x1


def build_price_table(build: str = "default") -> dict[str, PrimitivePrice]:
    ip = json.loads((ROOT / "research/cost-map/results/i9-prices.json").read_text())
    rg = json.loads((ROOT / "research/composition-probes/rank-gap-streams/results/rust-1.99.1/prediction.json").read_text())
    atlas_pred = json.loads((ROOT / "research/explorations/atlas-hill-climb-2026-12-20/i9/prediction.json").read_text())
    census = json.loads((RES / "census-233.json").read_text())
    vm = json.loads((RES / f"vm-bench-{build}.json").read_text())["primitives"]

    ap = ip["atlas_primitives"]
    sc10 = ip["stage_counters_i9"][build]["10t_stream"]["stages"]
    sh = ip["v6_in_context"]["vm_induction_shares"]

    strips = float(census["strips"])
    thin_runs = float(census["thin_runs"])
    n_bytes = float(census["n"])
    sample16_n = float(json.loads((RES / f"vm-bench-{build}.json").read_text())["totals_x1"]["sample16_n"])
    scale_16_to_233 = n_bytes / sample16_n

    # Direct i9-10900K anchor costs (1x Wikidata, 10T)
    i9_pass1_loop_x1 = (ap["pass1_thin_run"]["ns_10t"] * thin_runs + ap["pass1_thick_strip"]["ns_10t"] * strips) / 1e6
    i9_pass1_zero_x1 = (ap["pass1_out_zero_byte"]["ns_10t"] * n_bytes) / 1e6
    i9_pass1_total_x1 = sc10["pass1"]["ms_x4"]["median"] / 4.0
    i9_rank_build_x1 = (rg[build]["local_train_ns_per_strip"]["rank"]["build_ns"] * rg[build]["assumed_i9_scale"] * strips) / 1e6
    i9_classic_construct_x1 = (ap["elim_construct_strip"]["ns_10t"] * strips) / 1e6

    # Matched i9/VM ratios (note: bench_primitives pass1_slot8_avx2 does NOT zero out_buf,
    # so it anchors strictly to i9_pass1_loop_x1 = 21.508 ms x1!).
    r_p1 = i9_pass1_loop_x1 / vm["anchor_pass1_slot8_avx2"]["med_ms_x1"]
    r_rank = i9_rank_build_x1 / vm["anchor_rank_nodes"]["med_ms_x1"]
    r_classic = i9_classic_construct_x1 / vm["anchor_classic_3pass"]["med_ms_x1"]
    # General bulk-loop ratio (median of our 3 matched structural anchors)
    r_bulk = sorted([r_p1, r_rank, r_classic])[1]

    # Induction & seal costs (1x Wikidata, 10T)
    ind_total_x1 = sc10["induction"]["ms_x4"]["median"] / 4.0
    ind_elim_x1 = ind_total_x1 * sh["elimination"]
    ind_seal_x1 = ind_total_x1 * sh["elim_seal"]
    i9_elim_and_seal_x1 = ind_elim_x1 + ind_seal_x1
    # atlas-stack D1+D9+D5 deltas (x4 CPU ms -> x1)
    d1d9_delta_x1 = atlas_pred["predictions"]["pf_wk_d1d9_vs_pf_wk"][build]["delta_cpu_x4_ms"] / 4.0
    d5_delta_x1 = atlas_pred["predictions"]["pf_wk_d5_vs_pf_wk"][build]["delta_cpu_x4_ms"] / 4.0
    i9_elim_atlas_x1 = i9_elim_and_seal_x1 + d1d9_delta_x1 + d5_delta_x1

    def der(name: str, vm_key: str, ratio: float, anchor: str, scale: float = 1.0, note: str = "") -> PrimitivePrice:
        vm_ms = vm[vm_key]["med_ms_x1"] * scale
        return PrimitivePrice(name, vm_ms * ratio, "[DERIVED] vm_anchored", anchor, ratio, vm_ms, note)

    tbl: dict[str, PrimitivePrice] = {}

    # --- Direct i9-calibrated baselines ---
    tbl["fused_pass1_shipped"] = PrimitivePrice(
        "fused_pass1_shipped", i9_pass1_loop_x1, "i9_direct", "atlas_primitives.pass1_{thin_run,thick_strip}",
        r_p1, vm["anchor_pass1_slot8_avx2"]["med_ms_x1"],
        f"Excludes out.resize zero-fill ({i9_pass1_zero_x1:.3f} ms x1); measured total pass1={i9_pass1_total_x1:.3f} ms x1",
    )
    tbl["fused_rank_nodes_from_edges"] = PrimitivePrice(
        "fused_rank_nodes_from_edges", i9_rank_build_x1, "i9_direct", "rank-gap-streams.rank.build_ns",
        r_rank, vm["anchor_rank_nodes"]["med_ms_x1"],
        "#3812 single-pass retained-coordinate arena build",
    )
    tbl["build_arena_classic_3pass"] = PrimitivePrice(
        "build_arena_classic_3pass", i9_classic_construct_x1, "i9_direct", "atlas_primitives.elim_construct_strip",
        r_classic, vm["anchor_classic_3pass"]["med_ms_x1"],
        "Classic finish_with + 3-pass arena construction (random image_order gather)",
    )
    tbl["elim_and_seal"] = PrimitivePrice(
        "elim_and_seal", i9_elim_and_seal_x1, "i9_direct", "stage_counters_i9.induction*(elim+seal)",
        1.0, 0.0, "WordIET right-end elimination + band sealing (worker stack)",
    )
    tbl["elim_and_fused_seal_wire"] = PrimitivePrice(
        "elim_and_fused_seal_wire", i9_elim_atlas_x1, "i9_direct", "elim_and_seal + atlas-stack (D1+D9+D5)",
        1.0, 0.0, f"D1+D9={d1d9_delta_x1:.3f} ms x1, D5={d5_delta_x1:.3f} ms x1",
    )
    tbl["materialize"] = PrimitivePrice(
        "materialize", 0.0, "exact_barrier", "none", 1.0, 0.0,
        "Logical materialisation barrier: closes RunStream, zero extra compute",
    )

    # --- Derived unfused bulk primitives (anchored to matched i9 ratios) ---
    tbl["rle_decode"] = der("rle_decode", "prim_rle_decode_16", r_bulk, "bulk_median", scale_16_to_233, "16-block subset scaled by n")
    tbl["rle_encode"] = der("rle_encode", "prim_rle_encode_16", r_bulk, "bulk_median", scale_16_to_233, "16-block subset scaled by n")
    tbl["build_lf_counting_sort"] = der("build_lf_counting_sort", "prim_build_lf_16", r_bulk, "bulk_median", scale_16_to_233, "16-block subset scaled by n")
    # Direct LF trace without WordIET: conservative lower bound using rand_hop_l2_128k * n (each non-retained row traced)
    # Wait: every thick row is visited at least once along LF/psi (n - m = 183.1M hops); even at L2 hit price 3.91 ns/hop -> 716 ms x1!
    n_minus_m = n_bytes - float(census["m"])
    lf_trace_ms_x1 = (n_minus_m * ap["rand_hop_l2_128k"]["ns_10t"]) / 1e6
    tbl["induce_from_lf"] = PrimitivePrice(
        "induce_from_lf", lf_trace_ms_x1, "[DERIVED] cost_map_lower_bound", "atlas_primitives.rand_hop_l2_128k",
        1.0, 0.0, f"Lower bound: (n-m)={n_minus_m:.0f} thick-row LF/psi hops at L2 hit price ({ap['rand_hop_l2_128k']['ns_10t']} ns)",
    )
    tbl["split_primary"] = der("split_primary", "prim_split_primary", r_bulk, "bulk_median")
    tbl["histogram_all"] = der("histogram_all", "prim_hist_256", r_bulk, "bulk_median")
    tbl["exclusive_prefix_thin"] = der("exclusive_prefix_thin", "prim_prefix_sum_256", r_bulk, "bulk_median")
    tbl["exclusive_prefix_thick"] = der("exclusive_prefix_thick", "prim_prefix_sum_256", r_bulk, "bulk_median")
    tbl["exclusive_prefix_all"] = der("exclusive_prefix_all", "prim_prefix_sum_256", r_bulk, "bulk_median")
    tbl["fused_hist_prefix_all"] = der("fused_hist_prefix_all", "prim_prefix_sum_256", r_bulk, "bulk_median", note="Prefix sums over already-computed histograms")
    tbl["fused_hist_prefix_rank"] = der("fused_hist_prefix_rank", "prim_prefix_sum_256", r_bulk, "bulk_median", note="Prefix sums over thin+thick histograms")
    tbl["filter_thin_runs"] = der("filter_thin_runs", "prim_filter_thin_runs", r_bulk, "bulk_median")
    tbl["filter_strips"] = der("filter_strips", "prim_filter_strips", r_bulk, "bulk_median")
    tbl["seg_scan_dom_gaps"] = der("seg_scan_dom_gaps", "prim_seg_scan_dom_gaps", r_rank, "anchor_rank_nodes")
    tbl["counting_sort_strips_rank"] = der("counting_sort_strips_rank", "prim_counting_sort_strips_rank", r_rank, "anchor_rank_nodes")
    tbl["counting_sort_strips_abs"] = der("counting_sort_strips_abs", "prim_counting_sort_strips_rank", r_classic, "anchor_classic_3pass", note="Same strip scatter count; classic anchor")
    tbl["scatter_thin_outq"] = der("scatter_thin_outq", "prim_scatter_outq_only", r_p1, "anchor_pass1_slot8_avx2", note="Scalar OutQ16 isolated pass")
    tbl["scatter_thin_flatq"] = der("scatter_thin_flatq", "prim_scatter_flatq", r_p1, "anchor_pass1_slot8_avx2", note="Scalar FlatQ16 isolated pass")
    # Assemble actual Narrow arena (1.80M 16B nodes + cyclic top/bot links) from DomGaps + ImagePairsRank.
    # NOTE: An earlier draft priced this as prim_seg_scan_img_gaps_rank alone (1.054 ms VM -> 0.453 ms x1),
    # which the bottom-up synthesizer immediately exploited as a loophole (-12.7 ms x4 phantom win)!
    # Honest price = measured anchor_rank_nodes minus prim_counting_sort_strips_rank (the exact node-emit + link-close work).
    arena_emit_vm = max(
        vm["prim_seg_scan_img_gaps_rank"]["med_ms_x1"],
        vm["anchor_rank_nodes"]["med_ms_x1"] - vm["prim_counting_sort_strips_rank"]["med_ms_x1"],
    )
    tbl["build_arena_from_dom_img"] = PrimitivePrice(
        "build_arena_from_dom_img",
        arena_emit_vm * r_rank,
        "[DERIVED] vm_anchored",
        "anchor_rank_nodes - prim_counting_sort_strips_rank",
        r_rank,
        arena_emit_vm,
        "Honest Narrow arena node-emit + 6-link close from DomGaps + ImagePairsRank (fixes gap-scan-only loophole)",
    )

    # --- Derived explicit fused single-traversal primitives (NO % discounts!) ---
    tbl["fused_run_traverse_gap_and_outq"] = der(
        "fused_run_traverse_gap_and_outq", "prim_fused_traverse_gap_and_outq", r_p1, "anchor_pass1_slot8_avx2",
        note="Scalar fused gap profile + OutQ16 (shows why scalar loses vs AVX2)",
    )
    tbl["fused_run_traverse_dom_compact_and_outq"] = der(
        "fused_run_traverse_dom_compact_and_outq", "prim_fused_dom_compact_and_outq_avx2", r_p1, "anchor_pass1_slot8_avx2",
        note="AVX2 thin-run hot loop + inline DomNodes + 8B CompactStrips",
    )
    tbl["fused_close_arena_compact"] = der(
        "fused_close_arena_compact", "prim_close_arena_from_compact", r_rank, "anchor_rank_nodes",
        note="Close arena from pre-emitted DomNodes + 8B CompactStrips (no domain pass)",
    )
    tbl["fused_run_traverse_dom_buckets_and_outq"] = der(
        "fused_run_traverse_dom_buckets_and_outq", "prim_fused_dom_buckets_and_outq_avx2", r_p1, "anchor_pass1_slot8_avx2",
        note="AVX2 thin-run hot loop + inline DomNodes + per-byte FIFO strip buckets",
    )
    tbl["fused_close_arena_buckets"] = der(
        "fused_close_arena_buckets", "prim_close_arena_from_buckets", r_rank, "anchor_rank_nodes",
        note="Close arena from pre-emitted DomNodes + per-byte FIFO buckets (no image scatter)",
    )

    # --- Open-stream combinators (STRICTLY zero-discount decomposition of measured fused prices!) ---
    p_gap = der("stream_open_gap_profile", "prim_fused_traverse_gap_profile", r_p1, "anchor_pass1_slot8_avx2",
                note="Single run traversal accumulating GapProfile; drops thin symbols -> RunStream")
    tbl["stream_open_gap_profile"] = p_gap
    tbl["stream_open_gap_profile_keep_thin"] = PrimitivePrice(
        "stream_open_gap_profile_keep_thin", p_gap.i9_10t_ms_x1, p_gap.source, p_gap.anchor,
        p_gap.anchor_ratio, p_gap.vm_ms_x1,
        "Same single traversal keeping thin order live -> RunStreamWithThinOrder",
    )
    # Exact additive split matching measured fused_run_traverse_gap_and_outq (NO % discount!)
    attach_outq_gap_ms = max(0.0, tbl["fused_run_traverse_gap_and_outq"].i9_10t_ms_x1 - p_gap.i9_10t_ms_x1)
    tbl["stream_attach_outq"] = PrimitivePrice(
        "stream_attach_outq", attach_outq_gap_ms, "[DERIVED] fused_diff",
        "fused_run_traverse_gap_and_outq - stream_open_gap_profile", r_p1,
        vm["prim_fused_traverse_gap_and_outq"]["med_ms_x1"] - vm["prim_fused_traverse_gap_profile"]["med_ms_x1"],
        "Exact measured incremental cost of emitting OutQ16 inside the open run traversal",
    )
    p_gap_thin = der("fused_traverse_gap_and_thin_runs", "prim_fused_traverse_gap_and_thin_runs", r_p1, "anchor_pass1_slot8_avx2")
    attach_tr_ms = max(0.0, p_gap_thin.i9_10t_ms_x1 - p_gap.i9_10t_ms_x1)
    tbl["stream_attach_thin_runs"] = PrimitivePrice(
        "stream_attach_thin_runs", attach_tr_ms, "[DERIVED] fused_diff",
        "fused_traverse_gap_and_thin_runs - stream_open_gap_profile", r_p1,
        vm["prim_fused_traverse_gap_and_thin_runs"]["med_ms_x1"] - vm["prim_fused_traverse_gap_profile"]["med_ms_x1"],
        "Exact measured incremental cost of emitting unexpanded ThinRuns inside the open run traversal",
    )
    # Open dom_nodes stream variants: strictly equal to fused_dom_*_and_outq - attach_outq?
    # Better: keep them honest at the measured incremental cost above stream_attach_outq so
    # (stream_open_dom_compact_keep_thin + stream_attach_outq) == fused_run_traverse_dom_compact_and_outq?
    # Wait: attach_outq is scalar (47.5 ms x1 derived), while dom_compact_and_outq is AVX2 (23.4 ms x1 derived).
    # So price stream_open_dom_* directly as the FULL measured dom_*_and_outq minus a zero-cost
    # capability marker only when paired with AVX2? NO — even cleaner:
    # Price stream_open_dom_compact_keep_thin at its measured AVX2 traversal cost and record the
    # explicit fused_run_traverse_dom_*_and_outq primitive directly, so NO fake negative/zero attach occurs!
    tbl["stream_open_dom_compact_keep_thin"] = PrimitivePrice(
        "stream_open_dom_compact_keep_thin",
        tbl["fused_run_traverse_dom_compact_and_outq"].i9_10t_ms_x1,
        tbl["fused_run_traverse_dom_compact_and_outq"].source,
        tbl["fused_run_traverse_dom_compact_and_outq"].anchor,
        tbl["fused_run_traverse_dom_compact_and_outq"].anchor_ratio,
        tbl["fused_run_traverse_dom_compact_and_outq"].vm_ms_x1,
        "AVX2 traversal keeping thin order live (conservative full traversal price)",
    )
    tbl["stream_open_dom_buckets_keep_thin"] = PrimitivePrice(
        "stream_open_dom_buckets_keep_thin",
        tbl["fused_run_traverse_dom_buckets_and_outq"].i9_10t_ms_x1,
        tbl["fused_run_traverse_dom_buckets_and_outq"].source,
        tbl["fused_run_traverse_dom_buckets_and_outq"].anchor,
        tbl["fused_run_traverse_dom_buckets_and_outq"].anchor_ratio,
        tbl["fused_run_traverse_dom_buckets_and_outq"].vm_ms_x1,
        "AVX2 traversal keeping thin order live (conservative full traversal price)",
    )
    return tbl


def export_all() -> dict[str, Any]:
    out: dict[str, Any] = {
        "schema": 1,
        "notes": {
            "no_percentage_discounts": True,
            "pass1_out_zero_note": (
                "src/open.rs:703 calls out.resize(n + INLINE, 0) on every block. When `out` is cleared "
                "before the call (streaming/decode_block), this zero-fills n+16 bytes (~9.44 ms x1 / 37.75 ms x4 "
                "at atlas_primitives.pass1_out_zero_byte = 0.045 ns/B). Combined with pass1_thin_run*14.39M + "
                "pass1_thick_strip*755k = 21.51 ms x1, total = 30.95 ms x1 vs measured i9 10t_stream pass1 "
                "30.57 ms D / 30.84 ms J (1.2% / 0.3% residual!). Because bench_primitives does not zero `out`, "
                "anchor_pass1_slot8_avx2 anchors strictly to the 21.51 ms x1 loop cost (ratio 0.389x D / 0.393x J)."
            ),
            "anchor_warning": (
                "anchor_seq_read_recs is a scalar u16 sum loop (0.187 ns/B VM vs 0.006 ns/B AVX2 L1/L2 bandwidth), "
                "so it is NOT used as an i9 anchor; only the three matched structural anchors (pass1_slot8_avx2, "
                "rank_nodes, classic_3pass) are used, all within [0.378x, 0.574x]."
            ),
        },
        "builds": {},
    }
    for build in ("default", "jcc32"):
        tbl = build_price_table(build)
        out["builds"][build] = {
            k: {
                "i9_10t_ms_x1": round(v.i9_10t_ms_x1, 4),
                "i9_10t_ms_x4": round(v.i9_10t_ms_x4, 4),
                "source": v.source,
                "anchor": v.anchor,
                "anchor_ratio": round(v.anchor_ratio, 4),
                "vm_ms_x1": round(v.vm_ms_x1, 4),
                "note": v.note,
            }
            for k, v in sorted(tbl.items())
        }
    (RES / "primitive-prices.json").write_text(json.dumps(out, indent=2) + "\n")
    return out


if __name__ == "__main__":
    data = export_all()
    for build in ("default", "jcc32"):
        print(f"=== {build} (i9 10T CPU ms x1 / x4) ===")
        for name, row in data["builds"][build].items():
            print(f"  {name:42s}  x1={row['i9_10t_ms_x1']:8.3f}  x4={row['i9_10t_ms_x4']:9.3f}  [{row['source']}]")
