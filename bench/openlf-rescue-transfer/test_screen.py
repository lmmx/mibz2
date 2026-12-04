"""Prospective screen validity, resource budget and byte-contract regressions."""

# ruff: noqa: D101, D102
import bz2
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import screen as physical


class PhysicalTests(unittest.TestCase):
    def rows(self):
        return [
            dict(
                corpus=c,
                threads=t,
                round=r,
                arm=a,
                wall=0.9 if a == "rescue" else 1.0,
                rss_kib=100,
                bytes=1000,
                repeats=1,
                workers=0 if t == 1 else t - (3 if a == "ship" else 1),
                requested_workers=0 if t == 1 else t - (3 if a == "ship" else 1),
                total_threads=t,
            )
            for c, t in (("wikidata", 1), ("text", 4))
            for r in range(9)
            for a in physical.ARMS
        ]

    def score(self, rows):
        return physical.analyse(rows, (("wikidata", 1), ("text", 4)))

    def test_matched_and_shipped_gain_required(self):
        self.assertEqual(self.score(self.rows())["verdict"], "TRANSFERS")
        rows = self.rows()
        for r in rows:
            if r["arm"] == "ship":
                r["wall"] = 0.8
        self.assertEqual(self.score(rows)["verdict"], "REGRESSES")

    def test_dense_control_gain_required(self):
        rows = self.rows()
        for row in rows:
            if row["arm"] == "dense":
                row["wall"] = 0.8
        self.assertEqual(self.score(rows)["verdict"], "REGRESSES")

    def test_secondary_cost_and_rss_are_retained(self):
        rows = self.rows()
        for row in rows:
            if row["corpus"] == "text":
                row["corpus"] = "runs"
            if row["arm"] == "rescue" and row["corpus"] == "runs":
                row["wall"] = 1.06
                row["rss_kib"] = 120
        result = physical.analyse(rows, (("wikidata", 1), ("runs", 4)))
        self.assertEqual(result["verdict"], "TRANSFERS")
        self.assertIn("runs/4", result["costs_requiring_assessment"]["shipped"])

    def test_primary_harm_cannot_hide_behind_other_gain(self):
        rows = self.rows()
        for r in rows:
            if r["arm"] == "rescue" and r["corpus"] == "text":
                r["wall"] = 1.02
        self.assertEqual(self.score(rows)["verdict"], "REGRESSES")

    def test_incomplete_duplicate_nonfinite_and_plan_fail_closed(self):
        for bad in (self.rows()[:-1], self.rows() + self.rows()[:1]):
            with self.assertRaises(ValueError):
                self.score(bad)
        for key, value in (
            ("wall", float("nan")),
            ("wall", True),
            ("rss_kib", float("inf")),
            ("workers", 8),
            ("requested_workers", 8),
            ("total_threads", 8),
            ("repeats", 2),
        ):
            rows = self.rows()
            rows[1][key] = value
            with self.assertRaises(ValueError):
                self.score(rows)

    def test_aa_invalidates_whole_attempt(self):
        rows = self.rows()
        for r in rows:
            if r["arm"] == "v4-b":
                r["wall"] = 1.031
        with self.assertRaisesRegex(ValueError, "A/A"):
            self.score(rows)

    def test_explicit_unlimited_quota_not_missing_telemetry(self):
        physical.validate_quota({"cpu_quota": {"state": "unlimited", "cpus": None}})
        for facts in (
            {},
            {"cpu_quota": None},
            {"cpu_quota": {"state": "unknown"}},
            {"cpu_quota": {"state": "limited", "cpus": 2}},
        ):
            with self.assertRaises(ValueError):
                physical.validate_quota(facts)

    def test_frozen_source_pins_do_not_need_parent_history(self):
        pins = json.loads((physical.HERE / "physical-source-pins.json").read_text())
        seen = []

        def output(args, **kwargs):
            seen.append(args)
            self.assertEqual(args[:2], ["git", "rev-parse"])
            self.assertTrue(args[2].startswith("HEAD:"))
            return pins[args[2][5:]] + "\n"

        with patch.object(physical.subprocess, "check_output", side_effect=output):
            self.assertEqual(physical.validate_sources(), pins)
        self.assertEqual(len(seen), len(pins))
        with patch.object(physical.subprocess, "check_output", return_value="0" * 40):
            with self.assertRaisesRegex(ValueError, "source changed"):
                physical.validate_sources()

    def test_incomplete_outcome_cannot_be_rescored_as_a_pass(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d)
            for outcome in ("INCOMPLETE (exit 124)", "VOID: parity failure"):
                (path / "outcome.txt").write_text(outcome)
                with self.assertRaisesRegex(ValueError, "incomplete"):
                    physical.score(path)

    def test_native_multistream_bytes_budget_and_invalid_streams(self):
        driver = physical.HERE / "target/release/openlf-rescue-physical"
        if not driver.exists():
            self.skipTest("build the physical adapter first")
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "sample.bz2"
            one = b"the quick brown fox\n" * 40000
            two = bytes(range(256)) * 2000
            compressed = bz2.compress(one) + bz2.compress(two)
            path.write_bytes(compressed)
            for t in (1, 4, 8, 10, 12):
                for arm in physical.ARMS:
                    cmd = [str(driver), arm, str(path), str(t), "1"]
                    got = subprocess.check_output(cmd + ["verify"], timeout=30)
                    self.assertEqual(got, one + two)
                    row = json.loads(subprocess.check_output(cmd + ["time"], timeout=30))
                    self.assertEqual(row["bytes"], len(one + two))
                    self.assertLessEqual(row["total_threads"], t)
                    self.assertEqual(
                        row["requested_workers"], 0 if t == 1 else t - (3 if arm == "ship" else 1)
                    )
                    if arm != "ship":
                        self.assertEqual(row["workers"], 0 if t == 1 else t - 1)
            for data in (b"", b"BZh0bad", compressed[:-8], compressed + b"garbage"):
                path.write_bytes(data)
                for arm in physical.ARMS:
                    for t in (1, 4):
                        p = subprocess.run(
                            [str(driver), arm, str(path), str(t), "1", "time"],
                            capture_output=True,
                            timeout=30,
                        )
                        self.assertNotEqual(p.returncode, 0)


if __name__ == "__main__":
    unittest.main()
