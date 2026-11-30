"""Hermetic atlas controls; no repository or external calls."""
import copy
import importlib.util
import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("atlas", ROOT / "frontier/tools/permutation_atlas.py")
a = importlib.util.module_from_spec(spec)
spec.loader.exec_module(a)
FP = "1" * 64
PIN = "a" * 40
SOURCE = dict(commit=PIN, path="docs/test.md")


class AtlasTests(unittest.TestCase):
    def setUp(self):
        self.catalog = json.loads((ROOT / a.CATALOG).read_text())
        self.target = self.catalog["targets"][0]
        self.price = dict(id="p1", cell="warm-one", baseline=PIN, fingerprint=FP,
                          source=SOURCE, reviewed=True, control_constructor_ms=100,
                          control_consumer_ms=80, consumer_ms=30, required_saving_ms=10)
        self.record = dict(id="r1", price="p1", source=SOURCE, implementation=PIN,
                           constructor_ms=135, consumer_ms=30, kind="online", exact=True,
                           reviewed=True, guards=True, peak_bytes=4096, persistent_bytes=2048)

    def run_atlas(self, current=FP, read=lambda *_: True):
        return a.evaluate(self.catalog, current, lambda _: FP, read)[0]

    def test_seed_is_historical(self):
        r = self.run_atlas()
        self.assertEqual(r["state"], "historical")
        self.assertAlmostEqual(r["historical_extra_budget_ms"], 40.11)
        self.assertEqual(r["cells"], [])

    def test_empty_ledger_does_not_suppress_discovery(self):
        rows = a.evaluate(self.catalog, FP, lambda _: FP, lambda *_: True)
        text = "\n".join(a.lines(rows, self.catalog["families"]))
        self.assertIn("Independent discovery/first-baseline research may still be takeable", text)
        self.assertIn("permutation-product-discovery", text)
        self.assertIn("Unpriced receipts", text)
        self.assertNotIn("budget-crossing", text)
        self.assertNotIn("Dormant constructor search", text)

    def test_crossing_uses_actual_consumer_and_required_margin(self):
        self.target["prices"] = [self.price]
        self.target["records"] = [self.record]
        r = self.run_atlas()["cells"][0]
        self.assertEqual(r["constructor_budget_ms"], 140)
        self.assertEqual(r["state"], "budget-crossing")
        self.record["consumer_ms"] = 40
        self.assertEqual(self.run_atlas()["cells"][0]["state"], "not-yet-economic")

    def test_not_economic_preserves_best(self):
        self.target["prices"] = [self.price]
        self.record["constructor_ms"] = 150
        self.target["records"] = [self.record, dict(self.record, id="r2", constructor_ms=160)]
        r = self.run_atlas()["cells"][0]
        self.assertEqual(r["state"], "not-yet-economic")
        self.assertEqual(r["best"]["id"], "r1")

    def test_stale_unknown_no_crossing(self):
        self.target["prices"] = [self.price]
        self.target["records"] = [self.record]
        for fp, state in [("2"*64, "stale"), (None, "unknown")]:
            r = self.run_atlas(fp)
            self.assertEqual(r["state"], state)
            self.assertEqual(r["cells"], [])

    def test_offline_and_guard_failure_not_online_records(self):
        self.target["prices"] = [self.price]
        self.target["records"] = [dict(self.record, kind="offline"),
                                  dict(self.record, id="r2", guards=False)]
        self.assertIsNone(self.run_atlas()["cells"][0]["best"])

    def test_untrusted_source_price_duplicate_cell(self):
        with self.assertRaises(ValueError):
            self.run_atlas(read=lambda *_: False)
        self.target["prices"] = [self.price, dict(self.price, id="p2")]
        with self.assertRaises(ValueError):
            self.run_atlas()

    def test_lever_stops_attraction_after_attempt(self):
        l = dict(id="upstream", source=SOURCE, state="untried", note="new band primitive")
        self.target["levers"] = [l]
        self.assertEqual(len(self.run_atlas()["novel_levers"]), 1)
        l["state"] = "attempted"
        self.assertEqual(self.run_atlas()["novel_levers"], [])

    def test_reject_bad_measurements(self):
        self.target["prices"] = [dict(self.price, consumer_ms=float("nan"))]
        with self.assertRaises(ValueError):
            self.run_atlas()


if __name__ == "__main__":
    unittest.main()
