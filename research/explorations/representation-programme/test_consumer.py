"""Regression tests for the empirical admission screen."""

import json
from unittest import TestCase
from unittest.mock import patch

import consumer


class Consumer(TestCase):
    """Pin real counts, units and scope."""

    def test_grid(self):
        """All 233 weighted blocks enter once and both books keep their units."""
        v = consumer.evaluate()
        self.assertEqual(v["steps"], 838790648)
        self.assertEqual(v["bytes"], 838800784)
        self.assertEqual(v["arms"]["D"]["probes_per_step"], 1)
        self.assertEqual(v["arms"]["W"]["probes_per_step"], 9)
        for a in v["arms"].values():
            self.assertAlmostEqual(
                a["consumer_wall_ms"], a["consumer_ns_per_byte"] * v["bytes"] / 1e7
            )
            self.assertAlmostEqual(a["decode_wall_ms"], v["fixed_wall_ms"] + a["consumer_wall_ms"])
            self.assertLessEqual(a["no_service_transfer_wall_ms"], a["decode_wall_ms"])
        self.assertEqual(v, json.loads((consumer.HERE / "consumer.json").read_text()))

    def test_service_sensitivity(self):
        """Separate the admission decision from the latency-only test."""
        arms = consumer.evaluate()["arms"]
        for arm, price in arms.items():
            self.assertEqual(price["decision"], "STOP")
            self.assertEqual(price["no_service_transfer_wall_ms"] < 83.88, arm == "M")
            self.assertLessEqual(price["one_service_per_pair_wall_ms"], price["decode_wall_ms"])

    def test_bad_trace(self):
        """Reject missing rows and changes of lane count."""
        read = consumer.read
        for bad in ("missing", "lanes", "pair"):

            def corrupt(path):
                rows = read(path)
                if path.name == "access.tsv":
                    if bad == "missing":
                        rows.pop()
                    elif bad == "lanes":
                        rows[0]["lanes"] = "64"
                    else:
                        rows[0]["pair_l1"] = "1"
                return rows

            with patch.object(consumer, "read", corrupt), self.assertRaises(ValueError):
                consumer.evaluate()
