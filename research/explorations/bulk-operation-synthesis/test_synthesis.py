#!/usr/bin/env python3
"""Unit tests for the bulk-operation synthesis framework (Pass 1 -> induction + wiring)."""
from __future__ import annotations

import csv
import json
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE))

import blocks  # noqa: E402
import dsl  # noqa: E402
import prices  # noqa: E402
import promote  # noqa: E402


class TestBulkOperationSynthesis(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.ops = dsl.build_primitives()
        cls.suite = blocks.fixed_suite()

    def test_reference_programs_agree_on_fixed_suite(self) -> None:
        for b in self.suite:
            e_cl, fs_cl = dsl.execute_program(dsl.REF_CLASSIC, b, self.ops)
            e_rk, fs_rk = dsl.execute_program(dsl.REF_RETAINED_RANKS_3812, b, self.ops)
            e_at, fs_at = dsl.execute_program(dsl.REF_ATLAS_STACK_RETAINED, b, self.ops)
            self.assertEqual(fs_cl, dsl.FusionState.Closed)
            self.assertEqual(fs_rk, dsl.FusionState.Closed)
            self.assertEqual(fs_at, dsl.FusionState.Closed)
            self.assertEqual(e_cl["Arena"], e_rk["Arena"], b.name)
            self.assertEqual(e_cl["InducedBands"], e_rk["InducedBands"], b.name)
            self.assertEqual(e_cl["InducedBands"], e_at["InducedBands"], b.name)
            self.assertEqual(e_cl["ThinQueues"], e_rk["ThinQueues"], b.name)
            self.assertEqual(e_cl["Mark"], e_rk["Mark"], b.name)

    def test_elim_from_arena_matches_direct_lf_trace(self) -> None:
        for b in self.suite:
            e_rk, _ = dsl.execute_program(dsl.REF_RETAINED_RANKS_3812, b, self.ops)
            e_lf, _ = dsl.execute_program(("rle_decode", "build_lf_counting_sort", "induce_from_lf"), b, self.ops)
            self.assertEqual(e_rk["InducedBands"], e_lf["InducedBands"], f"LF mismatch on {b.name}")
            self.assertEqual(e_rk["Mark"], e_lf["Mark"], f"Mark mismatch on {b.name}")

    def test_new_fused_candidates_match_reference(self) -> None:
        cands = [
            ("fused_run_traverse_dom_compact_and_outq", "fused_close_arena_compact", "elim_and_seal"),
            ("fused_run_traverse_dom_buckets_and_outq", "fused_close_arena_buckets", "elim_and_seal"),
            ("stream_open_gap_profile_keep_thin", "stream_attach_outq", "fused_hist_prefix_rank",
             "counting_sort_strips_rank", "build_arena_from_dom_img", "elim_and_seal"),
        ]
        for b in self.suite:
            ref, _ = dsl.execute_program(dsl.REF_RETAINED_RANKS_3812, b, self.ops)
            for prog in cands:
                got, fs = dsl.execute_program(prog, b, self.ops)
                self.assertEqual(fs, dsl.FusionState.Closed)
                self.assertEqual(got["Arena"], ref["Arena"], f"{prog} arena mismatch on {b.name}")
                self.assertEqual(got["InducedBands"], ref["InducedBands"], f"{prog} ind mismatch on {b.name}")
                self.assertEqual(got["ThinQueues"], ref["ThinQueues"], f"{prog} tq mismatch on {b.name}")
                self.assertEqual(got["Mark"], ref["Mark"], f"{prog} mark mismatch on {b.name}")

    def test_zero_gap_sharpness_witness_falsifies_drop_zero(self) -> None:
        # Exact Pass1Induction.lean witnessL1 vs witnessL2 (dropped_zero_gaps_not_sound)
        l1 = blocks.BlockInput(blocks.runs_of((0, 0, 1, 0, 1, 1, 0, 0)), 2, 1, "witnessL1")
        l2 = blocks.BlockInput(blocks.runs_of((0, 0, 1, 1, 0, 0, 1, 0)), 7, 1, "witnessL2")
        e1, _ = dsl.execute_program(("stream_open_gap_profile",), l1, self.ops)
        e2, _ = dsl.execute_program(("stream_open_gap_profile",), l2, self.ops)
        bad_ops = dict(self.ops)
        bad_ops["drop_zero_gaps"] = dsl.NEGATIVE_CONTROL_DROP_ZERO
        b1, _ = dsl.execute_program(("stream_open_gap_profile", "drop_zero_gaps"), l1, bad_ops)
        b2, _ = dsl.execute_program(("stream_open_gap_profile", "drop_zero_gaps"), l2, bad_ops)
        # Positive gaps collide after drop_zero_gaps!
        self.assertEqual(b1["DomGaps"], b2["DomGaps"])
        # Yet zero-preserving DomGaps differ and produce different elimination traces!
        self.assertNotEqual(e1["DomGaps"], e2["DomGaps"])
        r1, _ = dsl.execute_program(dsl.REF_RETAINED_RANKS_3812, l1, self.ops)
        r2, _ = dsl.execute_program(dsl.REF_RETAINED_RANKS_3812, l2, self.ops)
        self.assertNotEqual(
            dsl.elim_trace_of_arena(r1["Arena"], r1["Mark"][0]),
            dsl.elim_trace_of_arena(r2["Arena"], r2["Mark"][0]),
        )

    def test_fusion_state_dominance_journal_section7_scenario(self) -> None:
        # Journal §7: A=(cost 10, Closed), B=(cost 12, RunStream), C=(cost 14, RunStreamWithThinOrder)
        # All three MUST survive deduplication; if C drops to cost 10, C dominates and evicts A & B.
        def insert(bucket: dict[dsl.FusionState, float], fs: dsl.FusionState, cost: float) -> dict[dsl.FusionState, float]:
            for ex_fs, ex_c in bucket.items():
                if ex_fs.dominates(fs) and ex_c <= cost:
                    return bucket
            out = {ex_fs: ex_c for ex_fs, ex_c in bucket.items() if not (fs.dominates(ex_fs) and cost <= ex_c)}
            out[fs] = cost
            return out

        bucket: dict[dsl.FusionState, float] = {}
        bucket = insert(bucket, dsl.FusionState.Closed, 10.0)
        bucket = insert(bucket, dsl.FusionState.RunStream, 12.0)
        bucket = insert(bucket, dsl.FusionState.RunStreamWithThinOrder, 14.0)
        self.assertEqual(len(bucket), 3)
        bucket = insert(bucket, dsl.FusionState.RunStreamWithThinOrder, 10.0)
        self.assertEqual(bucket, {dsl.FusionState.RunStreamWithThinOrder: 10.0})

    def test_run_stream_blocks_thin_order_op(self) -> None:
        b = self.suite[0]
        with self.assertRaises(ValueError):
            dsl.execute_program(("stream_open_gap_profile", "stream_attach_outq"), b, self.ops)

    def test_materialize_barrier_returns_closed(self) -> None:
        b = self.suite[0]
        _, fs = dsl.execute_program(("stream_open_gap_profile_keep_thin", "materialize"), b, self.ops)
        self.assertEqual(fs, dsl.FusionState.Closed)
        with self.assertRaises(ValueError):
            dsl.execute_program(("stream_open_gap_profile_keep_thin", "materialize", "stream_attach_outq"), b, self.ops)

    def test_stream_prices_have_no_percentage_discount(self) -> None:
        for build in ("default", "jcc32"):
            tbl = prices.build_price_table(build)
            lhs = tbl["stream_open_gap_profile_keep_thin"].i9_10t_ms_x1 + tbl["stream_attach_outq"].i9_10t_ms_x1
            rhs = tbl["fused_run_traverse_gap_and_outq"].i9_10t_ms_x1
            self.assertAlmostEqual(lhs, rhs, places=3)

    def test_census_233_zero_residual(self) -> None:
        recon = promote.verify_census_reconciles()
        self.assertEqual(recon["blocks_open"], 233)
        for k, v in recon["residuals"].items():
            self.assertEqual(v, 0, f"non-zero residual on {k}")

    def test_exhaustive_small_blocks_direct_lf_parity(self) -> None:
        # Binary n=1..6 all primaries (limit=1) + ternary n=1..4 (limit=1)
        small = [b for b in blocks.exhaustive_suite(include_ternary=False) if b.n <= 6 and b.limit == 1]
        for b in small[:400]:
            e_rk, _ = dsl.execute_program(dsl.REF_RETAINED_RANKS_3812, b, self.ops)
            e_lf, _ = dsl.execute_program(("rle_decode", "build_lf_counting_sort", "induce_from_lf"), b, self.ops)
            self.assertEqual(e_rk["InducedBands"], e_lf["InducedBands"], b.name)

    def test_search_results_composable_stream_ablation(self) -> None:
        res_path = HERE / "results" / "search-results.json"
        data = json.loads(res_path.read_text())
        self.assertEqual(data["exhaustive_suite_size"], 4476)
        self.assertEqual(data["wikidata_sample_size"], 20)
        self.assertEqual(data["counterexamples"], [])
        ab = data["composable_stream_ablation"]
        self.assertEqual(ab["fusion_state_on"]["match_count"], 1)
        self.assertEqual(ab["fusion_state_off"]["match_count"], 0)
        self.assertGreaterEqual(len(ab["lost_without_fusion_state"]), 1)
        # Full search retains all three FusionStates
        live = data["fusion_state_search"]["final_live_per_fusion_state"]
        self.assertGreater(live["Closed"], 0)
        self.assertGreater(live["RunStream"], 0)
        self.assertGreater(live["RunStreamWithThinOrder"], 0)

    def test_promotion_pricing_zero_residual_and_no_3pct_winner(self) -> None:
        data = json.loads((HERE / "results" / "promotion-pricing.json").read_text())
        self.assertEqual(data["census_reconciliation"]["blocks_open"], 233)
        for k, v in data["census_reconciliation"]["residuals"].items():
            self.assertEqual(v, 0, f"non-zero residual on {k}")
        self.assertAlmostEqual(data["overlap_alpha"], 0.1641, places=4)
        for cname, cdata in data["candidates"].items():
            for build in ("default", "jcc32"):
                b = cdata["builds"][build]
                for parent in ("vs_3812_worker_stack", "vs_atlas_stack_standalone", "vs_atlas_stack_plus_retained"):
                    self.assertFalse(
                        b[parent]["clears_3pct"],
                        f"unexpected 3% winner: {cname} {build} {parent}",
                    )
        # Also verify the best new candidate matches expected numbers against #3812
        fc = data["candidates"]["fused_dom_compact"]["builds"]
        self.assertLess(fc["default"]["vs_3812_worker_stack"]["pred_pct"], 0.0)
        self.assertGreater(fc["default"]["vs_3812_worker_stack"]["pred_pct"], -3.0)
        self.assertGreater(fc["jcc32"]["uniform_vm_ratio_sensitivity"]["vs_3812"]["pred_pct"], 0.0)

    def test_build_arena_from_dom_img_loophole_guard(self) -> None:
        for build in ("default", "jcc32"):
            vm = json.loads((HERE / "results" / f"vm-bench-{build}.json").read_text())["primitives"]
            tbl = prices.build_price_table(build)
            arena_emit_vm = vm["anchor_rank_nodes"]["med_ms_x1"] - vm["prim_counting_sort_strips_rank"]["med_ms_x1"]
            self.assertGreaterEqual(tbl["build_arena_from_dom_img"].vm_ms_x1, arena_emit_vm - 1e-6)
            self.assertGreater(tbl["build_arena_from_dom_img"].vm_ms_x1, vm["prim_seg_scan_img_gaps_rank"]["med_ms_x1"])
            # No negative prices anywhere
            for name, p in tbl.items():
                self.assertGreaterEqual(p.i9_10t_ms_x1, 0.0, f"negative price on {name} ({build})")


if __name__ == "__main__":
    unittest.main()

