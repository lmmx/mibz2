#!/usr/bin/env python3
"""Unit tests for service-overlap-model invariants, isolation, reproducibility, and labeling."""
from __future__ import annotations

import json
import subprocess
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import data_loader as dl
import evaluate as ev
import models as M


class TestServiceOverlapModel(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.training = dl.load_training_i9()
        cls.mp, _ = M._fit_params_from_training(cls.training)
        cls.x1 = dl.load_block_counts("x1")
        cls.c02 = dl.load_block_counts("c02")
        cls.text = dl.load_block_counts("text")

    def test_train_holdout_isolation_guard(self) -> None:
        with self.assertRaises(RuntimeError):
            dl.assert_training_only("c02")
        with self.assertRaises(RuntimeError):
            dl.assert_training_only("text8")
        with self.assertRaises(RuntimeError):
            dl.assert_training_only("H4_history_v0543")
        # Allowed keys succeed
        dl.assert_training_only("v0543_cal_one_x1")
        dl.assert_training_only("cot_x4")

    def test_four_bucket_conservation_laws(self) -> None:
        for mname in ("additive", "occupancy_only", "ws_traffic", "overlap_aware"):
            for contract, t, sink in [
                ("one", 1, "none"),
                ("stream", 10, "hash"),
                ("inmem_lent", 2, "hash"),
                ("inmem_lent", 10, "ends"),
                ("inmem_read", 10, "hash"),
                ("whole", 10, "none"),
            ]:
                res = M.predict_model(mname, contract, t, self.c02, self.mp, sink=sink)
                res.check_conservation(tol=1e-4)
                self.assertGreater(res.wall_ms, 0.0)
                self.assertGreaterEqual(res.hidden_latency_ms, 0.0)

    def test_standby_spin_neighbour_adds_zero_load(self) -> None:
        r_none = M.predict_model("overlap_aware", "inmem_lent", 4, self.x1, self.mp, sink="ends", nb=None)
        r_spin = M.predict_model("overlap_aware", "inmem_lent", 4, self.x1, self.mp, sink="ends", nb=M.Neighbour("spin", 5))
        r_dec = M.predict_model("overlap_aware", "inmem_lent", 4, self.x1, self.mp, sink="ends", nb=M.Neighbour("decode", 5, decode_footprint_mib=10.0, decode_base_gbs=2.5))
        self.assertAlmostEqual(r_none.total_cpu_ms, r_spin.total_cpu_ms, places=6)
        self.assertGreater(r_dec.total_cpu_ms, r_none.total_cpu_ms * 1.05)

    def test_subsample_blocks_invariants(self) -> None:
        # Full uncoarsened blocks are ALWAYS used in freeze.py / evaluate.py / rank_optimizations.py.
        # Verify subsample_blocks returns identity when small and exact count scaling when large.
        same, scale_same = M.subsample_blocks(self.text, 120)
        self.assertEqual(len(same), len(self.text))
        self.assertEqual(scale_same, 1.0)
        sub, scale = M.subsample_blocks(self.c02, 120)
        self.assertLess(len(sub), len(self.c02))
        self.assertAlmostEqual(len(sub) * scale, float(len(self.c02)), places=6)

    def test_falsification_scorer_returns_not_supported_when_degraded(self) -> None:
        degraded = {
            g: {
                "additive": {"mape_pct": 8.0},
                "occupancy_only": {"mape_pct": 7.0},
                "ws_traffic": {"mape_pct": 6.0},
                "overlap_aware": {"mape_pct": 22.0},
            }
            for g in ("H1_text8", "H2_december", "H3_diverse_inmem", "H4_history_v0543")
        }
        self.assertEqual(ev.decide_verdict(degraded, {"consume_100us_memory_improved": False}), "NOT_SUPPORTED")

    def test_freeze_check_reproducible(self) -> None:
        import freeze as F
        v2 = HERE / "frozen_predictions_v2.json"
        if not v2.exists():
            self.skipTest("frozen_predictions_v2.json not yet generated")
        self.assertTrue((HERE / "frozen_predictions.json").exists(), "v1 frozen artifact must be preserved")
        saved = json.loads(v2.read_text())
        for fn, expected_sha in saved["code_sha256"].items():
            self.assertEqual(dl.sha256_file(HERE / fn), expected_sha, f"{fn} changed after freeze")
        rebuilt = F.build_frozen()
        # Compare parsed JSON structurally (avoids PYTHONHASHSEED dict-key-order flake from frozenset)
        self.assertEqual(saved, rebuilt)

    def test_pinned_dispatch_matches_0543_source(self) -> None:
        self.assertEqual(M.topology_v0543("whole", 10, pinned=True), ("stream", 6, False))
        self.assertEqual(M.topology_v0543("whole", 12, pinned=False), ("direct", 10, True))
        self.assertEqual(M.topology_v0543("stream", 4, pinned=True), ("stream", 3, False))
        self.assertEqual(M.topology_v0543("inmem_lent", 3, pinned=True), ("pool", 2, True))
        self.assertEqual(M.topology_v0543("inmem_lent", 2, pinned=False), ("pool", 2, True))

    def test_simulator_artifact_labeled_honestly(self) -> None:
        cg = HERE / "results/cachegrind_simulator.json"
        if not cg.exists():
            self.skipTest("cachegrind_simulator.json not yet generated")
        data = json.loads(cg.read_text())
        self.assertEqual(data["measurement_kind"], "SIMULATOR_CACHEGRIND")
        self.assertIn("single-core LRU", data["disclaimer"])


if __name__ == "__main__":
    unittest.main()
