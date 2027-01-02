#!/usr/bin/env python3
"""Unit tests for v4 6-component decoupled service-overlap model and append-only preservation."""
from __future__ import annotations

import json
import subprocess
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(HERE))

import data_loader as dl
import interface_v4 as I4
import models as M_v2
import models_v4 as M4


class TestModelV4(unittest.TestCase):
    def test_prior_v1_v2_v3_untouched(self) -> None:
        p = subprocess.run(
            [
                "git", "diff", "--name-only", "24232322e", "--",
                "research/explorations/service-overlap-model/frozen_predictions.json",
                "research/explorations/service-overlap-model/frozen_predictions_v2.json",
                "research/explorations/service-overlap-model/frozen_predictions_v3.json",
                "research/explorations/service-overlap-model/results/v1_evaluation.json",
                "research/explorations/service-overlap-model/results/v2_evaluation.json",
                "research/explorations/service-overlap-model/results/v3_evaluation.json",
            ],
            cwd=str(REPO), capture_output=True, text=True, check=True,
        )
        self.assertEqual(p.stdout.strip(), "", f"Prior v1/v2/v3 artifacts modified: {p.stdout}")
        self.assertEqual(json.loads((HERE / "results/v1_evaluation.json").read_text())["verdict"], "PARTIAL")
        self.assertEqual(json.loads((HERE / "results/v2_evaluation.json").read_text())["verdict"], "NOT_SUPPORTED")
        self.assertEqual(json.loads((HERE / "results/v3_evaluation.json").read_text())["verdict"], "NOT_SUPPORTED")

    def test_no_handover_hash_double_count(self) -> None:
        sc = I4.InterfaceScalarsV4(handover_pool_ns_per_b=0.060, c_hash_l3_ms_per_gb=96.0, c_read_copy_ms_per_gb=21.0)
        h_e, hash_e, copy_e = I4.caller_demand_ms_v4("inmem_lent", "ends", 1_000_000_000, sc)
        self.assertAlmostEqual(h_e, 60.0, places=3)
        self.assertAlmostEqual(hash_e, 0.0, places=3)
        self.assertAlmostEqual(copy_e, 0.0, places=3)
        h_h, hash_h, copy_h = I4.caller_demand_ms_v4("inmem_lent", "hash", 1_000_000_000, sc)
        self.assertAlmostEqual(h_h, 0.0, places=3)
        self.assertAlmostEqual(hash_h, 96.0, places=3)
        self.assertAlmostEqual(copy_h, 0.0, places=3)
        h_r, hash_r, copy_r = I4.caller_demand_ms_v4("inmem_read", "hash", 1_000_000_000, sc)
        self.assertAlmostEqual(h_r, 0.0, places=3)
        self.assertAlmostEqual(hash_r, 96.0, places=3)
        self.assertAlmostEqual(copy_r, 21.0, places=3)

    def test_runs_fallback_vs_column_separated(self) -> None:
        sc = I4.InterfaceScalarsV4(c_runs_n_ns=1.05, c_runs_rec_ns=4.80, c_col_n_ns=11.20)
        pg = {"n": 900_000, "records": 7_092, "out": 900_000, "quads": 0}
        rc = {"n": 900_000, "records": 897_000, "out": 900_000, "quads": 0}
        self.assertLess(I4.segmented_solo_ms_v4("seg_runs", pg, sc), 1.5)
        self.assertGreater(I4.segmented_solo_ms_v4("seg_col", rc, sc), 9.5)

    def test_conservation_laws_v4(self) -> None:
        tr = dl.load_training_i9()
        base_mp, _ = M_v2._fit_params_from_training(tr)
        mp4 = M4.MachineParamsV4(base=base_mp, sc=I4.InterfaceScalarsV4())
        x1 = dl.load_block_counts("x1")[:20]
        rec = dl.load_block_counts("records")
        for m in M4.MODELS_V4:
            for contract, t, pin, fp, blks, sk in [
                ("stream", 1, True, False, x1, "hash"),
                ("whole", 2, True, False, x1, "none"),
                ("whole", 12, False, False, x1, "none"),
                ("inmem_lent", 2, False, True, rec, "hash"),
                ("inmem_read", 10, True, False, x1, "hash"),
            ]:
                res = M4.predict_model_v4(m, contract, t, blks, mp4, sink=sk, pinned=pin, fresh_process=fp)
                res.check_conservation()

    def test_freeze_v4_reproducible(self) -> None:
        fp = HERE / "frozen_predictions_v4.json"
        if not fp.exists():
            self.skipTest("frozen_predictions_v4.json not yet generated")
        import freeze_v4
        saved = json.loads(fp.read_text())
        rebuilt = freeze_v4.build_frozen_v4()
        self.assertEqual(saved["code_sha256"], rebuilt["code_sha256"])
        self.assertEqual(saved, rebuilt)


if __name__ == "__main__":
    unittest.main()
