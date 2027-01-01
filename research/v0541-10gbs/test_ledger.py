"""Unit tests for the v0.5.41 executable resource ledger and storage checks."""
import math
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ledger


class TestV0541Ledger(unittest.TestCase):
    def test_reconciliation_within_tolerance(self):
        rep = ledger.compute_summary()
        r = rep["reconciliation"]
        self.assertLess(abs(r["user_err_pct"]), 1.0, r)
        self.assertLess(abs(r["model_sys_core_ms"] - r["anchor_sys_core_ms"]), 0.2, r)
        self.assertGreaterEqual(r["parallel_efficiency_pct"], 93.0)
        self.assertLessEqual(r["parallel_efficiency_pct"], 97.5)

    def test_five_axes_exact_partition(self):
        rep = ledger.compute_summary()
        ax = rep["five_axes_wall_ms"]
        self.assertTrue(math.isclose(ax["sum_wall_ms"], rep["target"]["v0541_wall_ms"], abs_tol=0.05))
        for st in rep["stages"]:
            s = st["compute_share"] + st["mem_stall_share"] + st["first_touch_share"]
            self.assertTrue(math.isclose(s, 1.0, abs_tol=1e-6), st["name"])

    def test_target_gap_and_cliff_sanity(self):
        rep = ledger.compute_summary()
        t = rep["target"]
        self.assertTrue(math.isclose(t["wall_ms"], 83.88, abs_tol=0.02))
        self.assertTrue(math.isclose(t["gap_wall_ms"], 24.17, abs_tol=0.05))
        self.assertGreaterEqual(t["gap_pct"], 22.0)
        self.assertLessEqual(t["gap_pct"], 23.0)
        mp = rep["memory_physics"]
        self.assertGreater(mp["v0541_2m_l3_cliff_write_mb_x4"], 850.0)
        self.assertGreater(mp["v0541_h06_2m_l3_cliff_bytes_per_out_byte"], 2.0)


class TestStorageAndCFAR(unittest.TestCase):
    def test_quantale_and_cfar_phase_transition(self):
        import storage_check as sc

        q_res = sc.verify_quantale_overlays()
        self.assertTrue(q_res["C1_syms_overlay_normal_or_reread"].startswith("ACCEPT"))
        self.assertTrue(q_res["C1_syms_overlay_without_reread"].startswith("REJECT"))
        self.assertTrue(q_res["C2_direct_evac_to_edges_no_retry"].startswith("ACCEPT"))
        self.assertTrue(q_res["C2_evac_to_edges_with_retry"].startswith("REJECT"))

        cfar = sc.run_cfar_projectors()
        base = cfar["v0.5.41_base"]
        c12 = cfar["C1_plus_C2_direct"]
        self.assertGreater(base["unique_footprint_kib"], 2048.0)
        self.assertLess(c12["unique_footprint_kib"], 1600.0)
        self.assertLess(c12["dram_cliff_kib_per_block"], 0.25 * base["dram_cliff_kib_per_block"])


if __name__ == "__main__":
    unittest.main()
