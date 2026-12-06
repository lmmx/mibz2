"""Prospective screen validity, resource budget and byte-contract regressions."""

# ruff: noqa: D101, D102
import bz2
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import physical


class PhysicalTests(unittest.TestCase):
    def rows(self):
        return [
            dict(
                corpus=c,
                threads=t,
                round=r,
                arm=a,
                wall=0.9 if a == "bounded" else 1.0,
                rss_kib=100,
                process_cpu_s=0.5,
                bytes=1000,
                repeats=1,
                workers=0 if t == 1 else t - 2,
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

    def test_primary_harm_cannot_hide_behind_other_gain(self):
        rows = self.rows()
        for r in rows:
            if r["arm"] == "bounded" and r["corpus"] == "text":
                r["wall"] = 1.02
        self.assertEqual(self.score(rows)["verdict"], "REGRESSES")

    def test_incomplete_duplicate_nonfinite_and_plan_fail_closed(self):
        for bad in (self.rows()[:-1], self.rows() + self.rows()[:1]):
            with self.assertRaises(ValueError):
                self.score(bad)
        for key, value in (
            ("wall", float("nan")),
            ("rss_kib", float("inf")),
            ("workers", 8),
            ("process_cpu_s", float("nan")),
            ("repeats", 2),
        ):
            rows = self.rows()
            rows[1][key] = value
            with self.assertRaises(ValueError):
                self.score(rows)

    def test_bounded_worker_count_includes_small_stream_bypass(self):
        for count in (0, 2, 3):
            rows = self.rows()
            for row in rows:
                if row["arm"] == "bounded" and row["threads"] == 4:
                    row["workers"] = count
            self.score(rows)
        rows = self.rows()
        for row in rows:
            if row["arm"] == "bounded" and row["threads"] == 4:
                row["workers"] = 4
        with self.assertRaisesRegex(ValueError, "worker plan"):
            self.score(rows)

    def test_warmup_and_timed_calls_share_remaining_deadline(self):
        with (
            patch.object(physical.time, "monotonic", return_value=17),
            patch.object(physical, "call", return_value={}) as call,
        ):
            physical.call_budgeted("driver", "orig-a", "input", 4, 1, 20)
            self.assertEqual(call.call_args.args[-1], 3)
            call.reset_mock()
            with self.assertRaisesRegex(ValueError, "deadline exhausted"):
                physical.call_budgeted("driver", "bounded", "input", 4, 9, 16)
            call.assert_not_called()

    def test_aa_invalidates_whole_attempt(self):
        rows = self.rows()
        for r in rows:
            if r["arm"] == "orig-b":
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

    def test_source_pins_validate_from_a_real_depth_one_clone(self):
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory) / "source"
            source.mkdir()

            def git(*args, cwd=source):
                return subprocess.check_output(
                    ["git", *args], cwd=cwd, text=True, stderr=subprocess.DEVNULL
                ).strip()

            git("init", "-q")
            git("config", "user.name", "Louis Maddox")
            git("config", "user.email", "louismmx@gmail.com")
            (source / "src").mkdir()
            (source / "src/lib.rs").write_text("// fixture\n")
            git("add", ".")
            git("commit", "-qm", "fixture")
            pins = {"src": git("rev-parse", "HEAD:src")}
            (source / "physical-source-pins.json").write_text(json.dumps(pins))
            git("add", ".")
            git("commit", "-qm", "pins")
            clone = Path(directory) / "clone"
            git("clone", "--depth", "1", source.as_uri(), str(clone))
            self.assertEqual(git("rev-list", "--count", "HEAD", cwd=clone), "1")
            with patch.object(physical, "ROOT", clone), patch.object(physical, "HERE", clone):
                self.assertEqual(physical.validate_sources(), pins)

    def test_native_multistream_bytes_budget_and_invalid_streams(self):
        driver = physical.ROOT / "target/zero-handover-physical-build/release/physical"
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
                    if arm in ("orig-a", "orig-b"):
                        self.assertEqual(row["workers"], 0 if t == 1 else t - 2)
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
