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
                wall=0.9 if a in ("long16", "packed32") else 1.0,
                rss_kib=100,
                bytes=1000,
                repeats=1,
                workers=0 if t == 1 else t - (3 if a == "ship" else 2),
                requested_workers=0 if t == 1 else t - (3 if a == "ship" else 2),
                total_threads=1 if t == 1 else t,
            )
            for c, t in (("wikidata", 1), ("text", 4))
            for r in range(9)
            for a in physical.ARMS
        ]

    def score(self, rows):
        return physical.analyse(rows, (("wikidata", 1), ("text", 4)))

    def test_matched_and_shipped_gain_required(self):
        self.assertEqual(self.score(self.rows())["verdicts"]["long16"], "TRANSFERS")
        rows = self.rows()
        for r in rows:
            if r["arm"] == "ship":
                r["wall"] = 0.8
        self.assertEqual(self.score(rows)["verdicts"]["long16"], "REGRESSES")

    def test_candidate_verdicts_are_independent_and_all_controls_count(self):
        rows = self.rows()
        for row in rows:
            if row["arm"] == "dense":
                row["wall"] = 0.95
            if row["arm"] == "packed32":
                row["wall"] = 0.98
        result = self.score(rows)
        self.assertEqual(result["verdicts"]["long16"], "TRANSFERS")
        self.assertEqual(result["verdicts"]["packed32"], "REGRESSES")
        self.assertEqual(len(result["comparisons"]), 7)

    def test_primary_harm_cannot_hide_behind_other_gain(self):
        rows = self.rows()
        for r in rows:
            if r["arm"] == "long16" and r["corpus"] == "text":
                r["wall"] = 1.02
        self.assertEqual(self.score(rows)["verdicts"]["long16"], "REGRESSES")

    def test_incomplete_duplicate_nonfinite_and_plan_fail_closed(self):
        for bad in (self.rows()[:-1], self.rows() + self.rows()[:1]):
            with self.assertRaises(ValueError):
                self.score(bad)
        for key, value in (
            ("wall", float("nan")),
            ("rss_kib", float("inf")),
            ("workers", 8),
            ("total_threads", 9),
            ("requested_workers", 4),
            ("repeats", 2),
        ):
            rows = self.rows()
            rows[1][key] = value
            with self.assertRaises(ValueError):
                self.score(rows)

    def test_aa_invalidates_whole_attempt(self):
        rows = self.rows()
        for r in rows:
            if r["arm"] == "packed-b":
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

    def test_readback_requires_registered_host_pins_parity_and_full_grid(self):
        with tempfile.TemporaryDirectory() as name:
            out = Path(name)

            def save(name, value):
                (out / name).write_text(json.dumps(value))

            refs = {c: {"sha256": "f" * 64, "out": 1000} for c, _ in physical.CELLS}
            save("inputs.json", refs)
            provenance = {
                "smoke": False,
                "cells": physical.CELLS,
                "rounds": physical.ROUNDS,
                "source_pins": json.loads(
                    (physical.HERE / "physical-source-pins.json").read_text()
                ),
                "registration_sha256": physical.sha256_file(physical.HERE / "PHYSICAL.md"),
            }
            save("provenance.json", provenance)
            save(
                "host.json",
                dict(require_i9=True, n_cores=10, n_cpus=20, cpus_allowed=list(range(20))),
            )
            save("env-facts.json", {"cpu_quota": {"state": "unlimited", "cpus": None}})
            (out / "lscpu.txt").write_text("Intel Core i9-10900K")
            (out / "toolchain.txt").write_text("release: 1.99.1\n")
            (out / "outcome.txt").write_text("candidate outcomes\n")
            parity = [
                dict(corpus=c, threads=t, arm=a, **refs[c])
                for c, t in physical.CELLS
                for a in physical.ARMS
            ]
            save("parity.json", parity)
            rows = [
                dict(
                    corpus=c,
                    threads=t,
                    round=r,
                    arm=a,
                    wall=0.9 if a in ("long16", "packed32") else 1.0,
                    rss_kib=100,
                    bytes=1000,
                    repeats=1,
                    workers=0 if t == 1 else t - (3 if a == "ship" else 2),
                    requested_workers=0 if t == 1 else t - (3 if a == "ship" else 2),
                    total_threads=1 if t == 1 else t,
                )
                for c, t in physical.CELLS
                for r in range(physical.ROUNDS)
                for a in physical.ARMS
            ]
            (out / "rows.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows))
            self.assertEqual(physical.score(out)["verdicts"]["packed32"], "TRANSFERS")
            for name, bad in (
                ("parity.json", parity[:-1]),
                ("env-facts.json", {}),
                (
                    "host.json",
                    dict(require_i9=False, n_cores=10, n_cpus=20, cpus_allowed=list(range(20))),
                ),
                ("provenance.json", {**provenance, "source_pins": {}}),
            ):
                original = (out / name).read_text()
                save(name, bad)
                with self.assertRaises(ValueError):
                    physical.score(out)
                (out / name).write_text(original)
            (out / "outcome.txt").write_text("VOID: preserve the original finding\n")
            with self.assertRaisesRegex(ValueError, "recorded VOID"):
                physical.score(out)

    def test_native_multistream_bytes_budget_and_invalid_streams(self):
        driver = physical.HERE / "target/release/packed32-long-physical-screen"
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
                        row["requested_workers"], 0 if t == 1 else t - (3 if arm == "ship" else 2)
                    )
                    if arm != "ship":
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
