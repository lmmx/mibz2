"""Cross-check all paid proofs against the full, unfiltered local measurements."""
from dataclasses import replace
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from pair_search import (
    Ground, HERE, HISTORY, REAL, START, WithTape, calibrate, discover, forecast, plan,
    price, rerank, summary, table, tape_prior,
)


class Paid(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.export = (HERE / "pair-equations.txt").read_text()
        cls.g = Ground(cls.export, WithTape)
        cls.cal = calibrate(plan.CostPlanner())
        cls.measurements = price.load()
        cls.info, cls.results = rerank(cls.g, cls.cal, cls.measurements)

    def test_closure_and_proof_replay(self):
        self.assertEqual(self.info, dict(terms=80, enodes=22, classes=13, local_equations=9,
                                         ground_equations=204))
        for seed in (START, REAL, HISTORY):
            self.assertEqual(discover(self.g, seed)[0], set(self.g.counts))
            for dst, proof in self.g.saturate(seed).items():
                at = seed
                for step in proof:
                    at, = [x for rule, x in self.g.rules[at] if rule == step]
                self.assertEqual(at, dst)
        legacy = Ground((HERE / "equations.txt").read_text())
        for term, expected in legacy.counts.items():
            self.assertEqual(self.g.shapes[term], legacy.shapes[term])
            for label, n in vars(expected).items():
                self.assertEqual(n, getattr(self.g.counts[term], label))
                for k in forecast.CUTS:
                    self.assertEqual(n, getattr(self.g.counts[f"{term}/P{k}"], label))
        self.assertEqual(self.g.saturate(REAL)[REAL+"/P33"], ["twoFlat33"])

    def test_require_all_contexts(self):
        fewer = "\n".join(line for line in self.export.splitlines()
                          if not line.startswith("twoFlat33 capRank/tile,"))
        with self.assertRaisesRegex(ValueError, "missing proof"):
            discover(Ground(fewer, WithTape), START)
        with self.assertRaisesRegex(ValueError, "wrong charged census"):
            broken = replace(self.g.counts[REAL+"/P33"], table_writes=0)
            tape_prior(broken, "P33", forecast.estimate("default"))

    def test_costs_and_anchors(self):
        x = self.g.counts[REAL+"/P33"]
        self.assertEqual((x.payload, x.table_reads, x.table_writes, x.node_reads, x.node_writes),
                         (26502834, 1209000, 1289312, 3264408, 155780))
        self.assertEqual(self.g.counts[REAL].payload-x.payload, 6405384)
        for build, rows in self.results.items():
            self.assertEqual(len(rows), 140)
            self.assertFalse(any(r["gate"] for r in rows))
            for r in rows:
                self.assertNotIn(r["arm"], ["N1_hybrid32_dag", "N2_hybrid16_dag"])
                if r["parent"] in (REAL, "cap/tile"):
                    self.assertEqual(r["retries"], 0)
                if r["term"].split("/")[1] != "tile":
                    continue
                measured = self.measurements[build]["arms"][r["arm"]]
                if r["parent"] in (REAL, HISTORY):
                    label = "wall_ms" if r["parent"] == REAL else "historical_flatq_ms"
                    self.assertAlmostEqual(r["wall_ms"], measured[label])
                    self.assertEqual(r["overlap_ms"], 0)
            for r in self.measurements[build]["arms"].values():
                for what in ("wall_ms", "generic_span_ms", "raw_delta_wall_ms", "matched_only_ms"):
                    self.assertGreater(r[what], self.measurements[build]["gate_ms"])

    def test_overlap_on_distinct_stage_savings_only(self):
        for build in self.results:
            p = plan.CostPlanner(build)
            spec = forecast.estimate(build)
            parent, scale = spec["parent_ms"], spec["scale"]
            d = price.span_change(spec, .9)
            self.assertEqual(price.transport(p, d, parent)["overlap_ms"], 0)
            d["wiring"] = -1
            combo = price.transport(p, d, parent)
            self.assertAlmostEqual(combo["overlap_ms"], -sum(d.values())*scale*plan.COMPOSITION_OVERLAP_ALPHA)
            self.assertGreater(combo["overlap_ms"], 0)
            d["wiring"] = 30
            self.assertEqual(price.transport(p, d, parent)["overlap_ms"], 0)

    def test_reject_corrupt_or_incomplete_replays(self):
        data = (price.RESULTS / "default.tsv").read_text().splitlines()
        with TemporaryDirectory() as folder:
            path = Path(folder) / "test.tsv"
            for rows in (data[:-1], data[:1] + data[2:3] + data[1:2] + data[3:],
                         [s.replace("2668970", "2668969") for s in data],
                         [s.replace("P33", "H33") for s in data]):
                path.write_text("\n".join(rows)+"\n")
                with self.assertRaises(ValueError):
                    price.rounds(path)

    def test_saved_results(self):
        self.assertEqual(self.measurements, json.loads((price.RESULTS / "prices.json").read_text()))
        self.assertEqual(list(price.comparisons(price.RESULTS)),
                         (price.RESULTS / "comparisons.tsv").read_text().splitlines())
        self.assertEqual(list(table(self.results)), (HERE / "pair-ranking.tsv").read_text().splitlines())
        self.assertEqual(summary(self.info, self.results), json.loads((HERE / "pair-summary.json").read_text()))


if __name__ == "__main__":
    unittest.main()
