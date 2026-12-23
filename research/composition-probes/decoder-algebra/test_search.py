"""Check the saved proof export, closure, scoring and fault handling."""
import csv
from dataclasses import replace
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from calibrate import HERE, MODE, calibrate, plan
from egraph import discover
from search import Ground, Prices, extract
from lane_cost import PROBE, STAGES, paired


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

    def test_b4_traffic(self):
        with (PROBE / "tape.tsv").open() as f:
            self.assertEqual(next(f).split(), ["blocks_with_short_split", "0"])
            t = {row["metric"]: int(row["forward_empty"]) for row in csv.DictReader(f, delimiter="\t")}
        for key in ("steps", "puts", "put_bytes", "final_nodes", "init_nodes", "m", "strips"):
            self.assertEqual(t[key], sum(int(x[key]) for x in self.p.block_rows))
        self.assertEqual(t["unused"], 0)
        self.assertEqual(t["put_bytes"], t["consumed_only"] + t["both"] + t["seal_only"])
        with (PROBE / "pairs.tsv").open() as f:
            rows = {r["metric"]: r for r in csv.DictReader(f, delimiter="\t")}
        for policy, net in (("flat", 0), ("2", -2989426), ("9", 6038198),
                            ("17", 5663316), ("33", 6892268), ("65", 5922706)):
            s = {k: int(v[policy]) for k, v in rows.items()}
            self.assertEqual(s["deferred"] + s["flat_puts"], t["puts"])
            self.assertEqual(s["deferred_bytes"] + s["flat_bytes"], t["put_bytes"])
            self.assertEqual(s["saved"], s["deferred_bytes"] - s["seal_bytes"])
            self.assertEqual(s["saved"], t["put_bytes"] - s["payload"])
            self.assertLessEqual(s["saved"], t["consumed_only"])
            self.assertEqual(s["descriptor_reads"], 8 * (s["pair_reads"] + s["seal_hits"]))
            self.assertEqual(s["descriptor_writes"], 8 * (s["deferred"] + s["seal_copies"]))
            self.assertEqual(s["node_reads"], 0 if policy == "flat" else 4 * t["final_nodes"])
            self.assertEqual(s["node_writes"], 4 * s["seal_hits"])
            self.assertEqual(net, 2 * s["saved"] - s["descriptor_reads"] - s["descriptor_writes"]
                             - s["node_reads"] - s["node_writes"])

    def test_b4_gate_only(self):
        # The price needed if the net delta is confined to induction.
        # No conversion from the audit's logical bytes to nanoseconds.
        prices = Prices(self.p, self.cal)
        st = prices.stage["elimination"]
        budget = (self.result["parent_ms"] - self.result["gate_ms"]) / prices.scale
        probe = plan.IdeaSpec(price_abs_ns={"elimination": st["base_ns"] * (1-budget/st["base_ms"])},
                              composition_overlap=True)
        r = self.p.predict(probe, MODE)
        self.assertAlmostEqual(budget * 1e6 / (4*prices.w["steps"]), 2.55322134)
        self.assertAlmostEqual(self.result["parent_ms"] + r["delta"]["wall_ms"], self.result["gate_ms"])
        self.assertEqual(r["predicted"]["overlap_penalty_ms"], 0)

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
