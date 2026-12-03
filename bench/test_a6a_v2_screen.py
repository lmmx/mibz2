#!/usr/bin/env python3
"""Regression checks for frozen A6a screen coverage and fail-closed decisions."""

import copy
import unittest
from unittest import mock
import tempfile
import os
import subprocess
from pathlib import Path

import a6a_v2_screen as screen


def fixture():
    rows = []
    refs = {c: {"hash": "0123456789abcdef", "out": 1000} for c in screen.PRIMARY + screen.GUARDS}
    for corpus, threads in screen.cells():
        for r in range(screen.ROUNDS):
            for arm, wall in (("mibz2", 0.9), ("mibz2@base", 1.0)):
                rows.append(
                    {
                        "corpus": corpus,
                        "threads": threads,
                        "round": r,
                        "arm": arm,
                        "wall": wall,
                        "cpu": 1.0,
                        "rss_kb": 1000,
                        "out": 1000,
                        "hash": "0123456789abcdef",
                        "err": "",
                        "others_busy": 0.0,
                        "steal_pct": 0.0,
                        "throttled_ms": 0.0,
                    }
                )
    return rows, refs


class ScreenTest(unittest.TestCase):
    def test_reused_output_is_preserved(self):
        with tempfile.TemporaryDirectory() as temp:
            out = Path(temp) / "attempt"
            out.mkdir()
            (out / "outcome.txt").write_text("original result\n")
            with mock.patch("sys.argv", ["a6a_v2_screen.py", "run", str(out)]):
                with self.assertRaises(FileExistsError):
                    screen.main()
            self.assertEqual((out / "outcome.txt").read_text(), "original result\n")

    def test_recipe_refuses_reuse_before_logger_or_bundle(self):
        recipe = (
            (screen.ROOT / ".just/bench.just")
            .read_text()
            .split("bench-a6a-v2-screen *args:\n", 1)[1]
        )
        body = "\n".join(
            line[4:] if line.startswith("    ") else line for line in recipe.splitlines()
        ).replace("{{args}}", "")
        for existing_directory in (True, False):
            with tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                bindir = root / "bin"
                bindir.mkdir()
                date = bindir / "date"
                date.write_text("#!/bin/sh\nprintf '20261203T010000Z\\n'\n")
                date.chmod(0o755)
                parent = root / "target/a6a-v2-screen"
                parent.mkdir(parents=True)
                console = parent / "console-20261203T010000Z.log"
                console.write_text("original console\n")
                out = parent / "run-20261203T010000Z"
                if existing_directory:
                    out.mkdir()
                    (out / "outcome.txt").write_text("original result\n")
                done = subprocess.run(
                    ["bash", "-c", body],
                    cwd=root,
                    env={**os.environ, "PATH": str(bindir) + ":" + os.environ["PATH"]},
                    capture_output=True,
                    text=True,
                )
                self.assertNotEqual(done.returncode, 0)
                self.assertEqual(console.read_text(), "original console\n")
                self.assertEqual(out.exists(), existing_directory)
                if existing_directory:
                    self.assertEqual((out / "outcome.txt").read_text(), "original result\n")
                self.assertFalse(list(parent.glob("*.tar.gz")))

    def test_complete_physical_transfer(self):
        result = screen.judge(*fixture())
        self.assertEqual(result["verdict"], "TRANSFERS", result)

    def test_primary_harm_vetoes_other_wins(self):
        rows, refs = fixture()
        for row in rows:
            if row["corpus"] == "text" and row["threads"] == 12 and row["arm"] == "mibz2":
                row["wall"] = 1.1
        self.assertEqual(screen.judge(rows, refs)["verdict"], "REGRESSES")

    def test_no_gain_is_inconclusive(self):
        rows, refs = fixture()
        for row in rows:
            row["wall"] = 1.0
        self.assertEqual(screen.judge(rows, refs)["verdict"], "INCONCLUSIVE")

    def test_missing_guard_or_knee_is_void(self):
        rows, refs = fixture()
        for corpus, threads in (("random", 8), ("wikidata", 12)):
            kept = [r for r in rows if (r["corpus"], r["threads"]) != (corpus, threads)]
            self.assertEqual(screen.judge(kept, refs)["verdict"], "VOID")

    def test_same_wrong_output_in_both_arms_is_void(self):
        rows, refs = fixture()
        for row in rows:
            row["hash"] = "wrong-in-both"
        self.assertEqual(screen.judge(rows, refs)["verdict"], "VOID")

    def test_during_decode_contamination_is_void(self):
        for field, value in (("others_busy", 19.0), ("steal_pct", 25.0), ("throttled_ms", 900.0)):
            rows, refs = fixture()
            rows[0][field] = value
            self.assertEqual(screen.judge(rows, refs)["verdict"], "VOID")

    def test_missing_or_nonfinite_machine_fields_are_void(self):
        for field in ("others_busy", "steal_pct", "throttled_ms"):
            rows, refs = fixture()
            del rows[0][field]
            self.assertEqual(screen.judge(rows, refs)["verdict"], "VOID")
            rows[0][field] = float("nan")
            self.assertEqual(screen.judge(rows, refs)["verdict"], "VOID")

    def test_small_primary_harm_still_vetoes(self):
        rows, refs = fixture()
        for row in rows:
            if row["corpus"] == "text" and row["threads"] == 12 and row["arm"] == "mibz2":
                row["wall"] = 1.005
        self.assertEqual(screen.judge(rows, refs)["verdict"], "REGRESSES")

    def test_excess_round_is_void(self):
        rows, refs = fixture()
        rows.append(copy.deepcopy(rows[0]))
        self.assertEqual(screen.judge(rows, refs)["verdict"], "VOID")

    def test_guard_over_ten_percent_blocks_transfer(self):
        rows, refs = fixture()
        for row in rows:
            if row["corpus"] == "random" and row["arm"] == "mibz2":
                row["wall"] = 1.11
        self.assertEqual(screen.judge(rows, refs)["verdict"], "GUARD-HOLD")


if __name__ == "__main__":
    unittest.main()
