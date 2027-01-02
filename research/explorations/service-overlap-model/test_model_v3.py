#!/usr/bin/env python3
"""Unit tests for v3 6-component decoupled service-overlap model and LFCO hygiene."""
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
import interface as I
import models as M_v2
import models_v3 as M3


class TestModelV3(unittest.TestCase):
    def test_prior_v1_and_v2_untouched(self) -> None:
        """Ensure v1 (PARTIAL) and v2 (NOT_SUPPORTED) artifacts remain byte-for-byte unchanged from c851ecaf7."""
        p = subprocess.run(
            [
                "git", "diff", "--name-only", "c851ecaf7", "--",
                "research/explorations/service-overlap-model/frozen_predictions.json",
                "research/explorations/service-overlap-model/frozen_predictions_v2.json",
                "research/explorations/service-overlap-model/results/v1_evaluation.json",
                "research/explorations/service-overlap-model/results/v1_counterexamples.json",
                "research/explorations/service-overlap-model/results/v1_report.txt",
                "research/explorations/service-overlap-model/results/v2_evaluation.json",
                "research/explorations/service-overlap-model/results/v2_counterexamples.json",
                "research/explorations/service-overlap-model/results/v2_report.txt",
            ],
            cwd=str(REPO),
            capture_output=True,
            text=True,
            check=True,
        )
        self.assertEqual(p.stdout.strip(), "", f"Prior v1/v2 artifacts modified: {p.stdout}")
        v2_ev = json.loads((HERE / "results/v2_evaluation.json").read_text())
        self.assertEqual(v2_ev["verdict"], "NOT_SUPPORTED")
        v1_ev = json.loads((HERE / "results/v1_evaluation.json").read_text())
        self.assertEqual(v1_ev["verdict"], "PARTIAL")

    def test_exact_open_rs_route_classifier(self) -> None:
        # Open outright: 1/64 <= r/n < 0.10
        self.assertEqual(I.classify_block_route({"n": 900_000, "m": 100_000, "records": 50_000, "strips": 1000}), "open_outright")
        # Open dense: 0.10 <= r/n < 0.21 within Cap::dense
        self.assertEqual(I.classify_block_route({"n": 900_000, "m": 200_000, "records": 150_000, "strips": 2000}), "open_dense")
        # Refused inside 0.10..0.21 when m > 256_000 or m > 0.27*n
        self.assertEqual(I.classify_block_route({"n": 900_000, "m": 300_000, "records": 150_000, "strips": 2000}), "seg_refused")
        # Sparse r/n < 1/64 -> Segmented RunsFallback (pattern / pattern-gen / onebyte)
        self.assertEqual(I.classify_block_route({"n": 900_000, "m": 0, "records": 7_000, "strips": 0}), "seg_runs")
        # High r/n >= 0.21 -> Segmented (text = RunsFallback, records/random = Column)
        self.assertEqual(I.classify_block_route({"n": 900_000, "m": 450_000, "records": 200_000, "strips": 1000}), "seg_runs")
        self.assertEqual(I.classify_block_route({"n": 900_000, "m": 900_000, "records": 890_000, "strips": 1000}), "seg_col")
        # Runt n < 65_536 -> Segmented
        self.assertEqual(I.classify_block_route({"n": 63_000, "m": 18_000, "records": 11_000, "strips": 100}), "seg_runs")

    def test_lfco_isolation_rejects_leakage(self) -> None:
        with self.assertRaises(RuntimeError):
            M3.assert_fold_isolation("F_prose", "C_mid", [{"corpus": "text8", "threads": 2}])
        with self.assertRaises(RuntimeError):
            M3.assert_fold_isolation("F_prose", "C_mid", [{"corpus": "records", "threads": 10}])
        with self.assertRaises(RuntimeError):
            M3.assert_fold_isolation(None, None, [], extra_keys=["pr4271_4289_diagnostic"])
        # Valid non-overlapping record passes
        M3.assert_fold_isolation("F_prose", "C_mid", [{"corpus": "records", "threads": 2}])

    def test_conservation_laws_with_core_sharing(self) -> None:
        tr = dl.load_training_i9()
        base_mp, _ = M_v2._fit_params_from_training(tr)
        mp3 = M3.MachineParamsV3(base=base_mp, sc=I.InterfaceScalars())
        x1 = dl.load_block_counts("x1")[:20]
        rec = dl.load_block_counts("records")
        for m in M3.MODELS_V3:
            for contract, t, pin, blks, sk in [
                ("stream", 1, True, x1, "hash"),
                ("stream", 2, True, x1, "ends"),
                ("whole", 2, True, x1, "none"),
                ("whole", 12, False, x1, "none"),
                ("inmem_lent", 1, True, rec, "hash"),
                ("inmem_lent", 10, True, x1, "hash"),
                ("inmem_read", 10, True, x1, "hash"),
            ]:
                res = M3.predict_model_v3(m, contract, t, blks, mp3, sink=sk, pinned=pin)
                res.check_conservation()
                if pin and m != "additive":
                    self.assertLessEqual(res.total_cpu_ms, res.avail_cores * res.wall_ms + 0.05)

    def test_diagnostic_4271_not_blind_test(self) -> None:
        fp = HERE / "frozen_predictions_v3.json"
        if fp.exists():
            fz = json.loads(fp.read_text())
            d = fz["predictions"]["KNOWN_DIAGNOSTIC_4271"]
            self.assertEqual(d["role"], "KNOWN_DIAGNOSTIC")
            self.assertFalse(d["is_blind_test"])
        dp = HERE / "results/v3_diagnostic_4271.json"
        if dp.exists():
            dd = json.loads(dp.read_text())
            self.assertEqual(dd["role"], "KNOWN_DIAGNOSTIC")
            self.assertFalse(dd["is_blind_test"])

    def test_freeze_v3_reproducible(self) -> None:
        fp = HERE / "frozen_predictions_v3.json"
        if not fp.exists():
            self.skipTest("frozen_predictions_v3.json not yet generated")
        import freeze_v3
        saved = json.loads(fp.read_text())
        rebuilt = freeze_v3.build_frozen_v3()
        self.assertEqual(saved["code_sha256"], rebuilt["code_sha256"])
        self.assertEqual(saved, rebuilt)


if __name__ == "__main__":
    unittest.main()
