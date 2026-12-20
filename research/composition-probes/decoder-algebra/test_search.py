"""Check the saved proof export, closure, scoring and fault handling."""
from dataclasses import replace
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from calibrate import HERE, calibrate, plan
from egraph import discover
from search import Ground, Prices, extract
from lane_cost import STAGES, paired


class SearchTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.p = plan.CostPlanner()
        cls.cal = calibrate(cls.p)
        cls.export = (HERE / "equations.txt").read_text()
        cls.g = Ground(cls.export)
        cls.result = extract(cls.g, cls.p, cls.cal)

    def test_complete_and_bidirectional(self):
        self.assertEqual(20, len(self.g.counts))
        for seed in self.g.counts:
            members, stats = discover(self.g, seed)
            self.assertEqual(36, stats["ground_equations"])
            self.assertEqual(members, set(self.g.counts))
            for dst, path in self.g.saturate(seed).items():
                x = seed
                for step in path:
                    x, = [y for law, y in self.g.rules[x] if law == step]
                self.assertEqual(x, dst)

    def test_missing_context_rejected(self):
        missing = Ground("\n".join(self.export.splitlines()[1:]))
        with self.assertRaisesRegex(ValueError, "missing proof"):
            discover(missing, "cap/buffer")

    def test_changing_cost_rejected(self):
        with self.assertRaises(ValueError):
            Ground(self.export.replace(",2668970,", ",0,", 1))

    def test_law_ablation(self):
        self.assertEqual(8, len(self.g.saturate("cap/buffer", {"par_fused"})))
        self.assertEqual(10, len(self.g.saturate("cap/buffer", {"retained", "retainedAtPass1"})))
        self.assertEqual(16, len(self.g.saturate("cap/buffer", {"inline_eq"})))
        self.assertEqual(10, len(self.g.saturate("cap/buffer", {"splitMTF", "splitAfterRank"})))
        self.assertEqual(16, len(self.g.saturate("cap/buffer", {"lane_law"})))

    def test_lane_effect(self):
        p = Prices(self.p, self.cal)
        for d in ("cap", "capRank", "split", "rank"):
            src = self.g.counts[d + "/tile"]
            dst = self.g.counts[d + "/lanes"]
            self.assertEqual(replace(src, codes=0, lane_joins=96 * 233, lane_raw=src.spelled), dst)
            with self.assertRaisesRegex(ValueError, "number of joins"):
                p.cost(replace(dst, lane_joins=1), True)
            with self.assertRaisesRegex(ValueError, "lane staging"):
                p.cost(replace(dst, lane_raw=0), True)
            self.assertEqual({}, p.compare(dst, src, 94.494, lane_ratio=1)["delta_cpu_ms"])
        data = self.result["lane_replay"]
        observed = data["samples"]["wide"]
        self.assertEqual(0, observed["wins"])
        row = next(r for r in self.result["ranked"] if r["term"] == "rank/lanes")
        self.assertEqual(row["from_pin"], ["lane_law"])
        self.assertEqual(row["wall_ms"], observed["mapped"]["wall_ms"])
        self.assertEqual(0, row["overlap_ms"])
        self.assertEqual(set(STAGES), set(row["delta_cpu_ms"]))
        self.assertAlmostEqual(sum(row["delta_cpu_ms"].values()), data["span_proxy_cpu_ms_x4"]
                               * (observed["median_pair_ratio"] - 1))
        self.assertAlmostEqual(102.343131973696, data["frozen_prior_wall_ms"])
        self.assertGreater(data["gate"]["overlap_ms"], 0)
        self.assertAlmostEqual(self.result["gate_ms"], data["gate"]["wall_ms"])
        self.assertAlmostEqual(83.88, data["goal"]["wall_ms"])
        profile = data["profile"]
        self.assertGreater(profile["without_both"]["wall_ms"], self.result["gate_ms"])
        self.assertGreater(profile["without_join"]["wall_ms"], self.result["parent_ms"])
        self.assertGreater(profile["without_both"]["overlap_ms"], 0)
        self.assertLess(data["samples"]["pooled"]["counts"]["scratch"],
                        observed["counts"]["scratch"])

    def test_missing_round_rejected(self):
        with TemporaryDirectory() as d:
            raw = Path(d, "partial.tsv")
            raw.write_text("round\tfirst\tparent_ns\tlanes_ns\n0\tparent\t9\t10\n")
            with self.assertRaisesRegex(ValueError, "round count"):
                paired(raw)

    def test_paid_ranking(self):
        r = self.result
        self.assertEqual(r, json.loads((HERE / "ranking.json").read_text()))
        self.assertEqual(self.cal, json.loads((HERE / "calibration.json").read_text()))
        self.assertEqual("rank/inline", min(r["ranked"], key=lambda x: x["additive_rank"])["term"])
        self.assertEqual("rank/tile", r["ranked"][0]["term"])
        self.assertEqual(r["parent_ms"], r["ranked"][0]["wall_ms"])
        self.assertGreater(r["overlap_replay"]["overlap_ms"], 0)
        self.assertTrue(all(not row["gate"] for row in r["ranked"]))
        for k in ("alternative_capRank", "capRank_jcc32"):
            self.assertGreater(r[k]["wall_ms"], r[k]["gate_ms"])
        self.assertGreater(r["free_nonopen_gate_ms"], r["gate_ms"])

    def test_census_corruption(self):
        p = plan.CostPlanner()
        p.block_rows[0]["m"] += 1
        with self.assertRaises(ValueError):
            calibrate(p)


if __name__ == "__main__":
    unittest.main()
