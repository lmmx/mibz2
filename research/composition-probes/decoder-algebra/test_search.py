"""Check the saved proof export, closure, scoring and fault handling."""
import json
import unittest

from calibrate import HERE, calibrate, plan
from egraph import discover
from search import Ground, extract


class SearchTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.p = plan.CostPlanner()
        cls.cal = calibrate(cls.p)
        cls.export = (HERE / "equations.txt").read_text()
        cls.g = Ground(cls.export)
        cls.result = extract(cls.g, cls.p, cls.cal)

    def test_complete_and_bidirectional(self):
        self.assertEqual(16, len(self.g.counts))
        for seed in self.g.counts:
            members, stats = discover(self.g, seed)
            self.assertEqual(28, stats["ground_equations"])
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
        self.assertEqual(8, len(self.g.saturate("cap/buffer", {"retained", "retainedAtPass1"})))
        self.assertEqual(12, len(self.g.saturate("cap/buffer", {"inline_eq"})))
        self.assertEqual(8, len(self.g.saturate("cap/buffer", {"splitMTF", "splitAfterRank"})))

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
