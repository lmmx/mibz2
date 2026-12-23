"""Unit tests for traversal-order fusion rule, automated codegen, and full-work price audit."""
from __future__ import annotations

from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "dsl"))
sys.path.insert(0, str(ROOT / "synth"))

from catalogue_spec import FusionState, PrimitiveSpec, Provenance, TraversalSpec, build_catalogue  # noqa: E402
from fusion import (  # noqa: E402
    HandFusedPrimitiveError,
    UnmeasuredFusionError,
    admit_winner,
    can_fuse,
    make_fusion_proposal,
    propose_fusions,
    verify_no_hand_fused,
)
from fusion_codegen import compile_and_verify_fusion, emit_i9_recipe  # noqa: E402
from price_audit import (  # noqa: E402
    AuditedPrice,
    PriceLoopholeError,
    audit_price_table,
    check_known_3838_loophole_rejected,
    classify_winner,
)


class TestFusionRule(unittest.TestCase):
    def test_base_catalogue_has_zero_hand_fused_primitives(self):
        cat = build_catalogue()
        verify_no_hand_fused(cat)
        self.assertGreaterEqual(len(cat), 40)

    def test_rejects_hand_fused_primitive(self):
        bad = PrimitiveSpec(
            id="fused_pass1_and_gap",
            name="forbidden",
            stages=("pass-1",),
            inputs=(),
            outputs=(),
            unit="run",
            traversal=TraversalSpec("runs", "forward", "run", False),
            fusion_in=(FusionState.CLOSED,),
            fusion_out=FusionState.CLOSED,
            provenance=Provenance("test", "test", "MIT", "2026"),
        )
        with self.assertRaises(HandFusedPrimitiveError):
            verify_no_hand_fused([bad])

    def test_traversal_rule_allows_same_order_blocks_barrier_and_mismatch(self):
        cat = {p.id: p for p in build_catalogue()}
        # Same sequence (bytes, forward, byte, non-barrier) -> legal
        self.assertTrue(can_fuse(cat["avx2_rle1_quartet_scan"], cat["avx2_pclmul_crc32_barrett"]))
        # Barrier (random gather) -> illegal
        self.assertFalse(can_fuse(cat["avx2_gather_step_k8_vpgather"], cat["avx2_rle1_quartet_scan"]))
        # Different sequence (runs vs bytes) -> illegal
        self.assertFalse(can_fuse(cat["pass1_classify_thick_runs"], cat["avx2_pclmul_crc32_barrett"]))

    def test_unmeasured_fusion_cannot_enter_winner(self):
        cat = {p.id: p for p in build_catalogue()}
        prop = make_fusion_proposal((cat["avx2_rle1_quartet_scan"], cat["avx2_pclmul_crc32_barrett"]))
        self.assertFalse(prop.is_measured)
        with self.assertRaises(UnmeasuredFusionError):
            admit_winner([prop.id], {prop.id: prop})

        measured = make_fusion_proposal(
            (cat["avx2_rle1_quartet_scan"], cat["avx2_pclmul_crc32_barrett"]),
            measured_prices={
                prop.id: {
                    "ns_per_unit_default": 0.25,
                    "ns_per_unit_jcc32": 0.26,
                    "evidence_sha256": "a" * 64,
                }
            },
        )
        self.assertTrue(measured.is_measured)
        admit_winner([measured.id], {measured.id: measured})

    def test_propose_fusions_enumerates_catalogue(self):
        cat = build_catalogue()
        props = propose_fusions(cat, max_arity=2)
        self.assertGreater(len(props), 50)
        for p in props:
            self.assertFalse(p.is_measured)

    def test_codegen_compiles_and_verifies_default_and_jcc32(self):
        cat = {p.id: p for p in build_catalogue()}
        prop = make_fusion_proposal((cat["avx2_rle1_quartet_scan"], cat["avx2_vpsadbw_byte_hist_reduce"]))
        with tempfile.TemporaryDirectory() as tmp:
            res = compile_and_verify_fusion(prop, Path(tmp), builds=("default", "jcc32"))
            self.assertIn("exact: 233 blocks", res["builds"]["default"]["stderr"])
            self.assertIn("paired fused/unfused:", res["builds"]["default"]["stdout"])
            self.assertIn("exact: 233 blocks", res["builds"]["jcc32"]["stderr"])
        recipe = emit_i9_recipe(prop, "research/tmp", "0" * 40, "master", "1" * 64)
        self.assertEqual(recipe["kernel_bench"]["targets"][0]["kind"], "generic")


class TestPriceAudit(unittest.TestCase):
    def test_3838_loophole_is_caught(self):
        self.assertTrue(check_known_3838_loophole_rejected())
        with self.assertRaises(PriceLoopholeError):
            audit_price_table(
                {
                    "bad": AuditedPrice(
                        id="bad",
                        ns_per_unit_default=0.001,
                        ns_per_unit_jcc32=0.001,
                        reads_per_unit=1,
                        writes_per_unit=2,
                        source="i9_direct",
                    )
                }
            )

    def test_work_classification(self):
        w_del = classify_winner(2, 2, 1, 1, 1, 0)
        self.assertEqual(w_del["classification"], "deletes_work")
        w_rel = classify_winner(2, 2, 0, 2, 2, 0)
        self.assertEqual(w_rel["classification"], "microarch_only")
        w_mov = classify_winner(2, 2, 0, 2, 3, 0)
        self.assertEqual(w_mov["classification"], "relocates_writes")


if __name__ == "__main__":
    unittest.main()
