"""Parity and frozen verdict regression tests."""

# ruff: noqa: D101, D102
import bz2
import json
from pathlib import Path
import subprocess
import tempfile
import unittest

import screen


class ScreenTests(unittest.TestCase):
    def rows(self):
        return [
            {
                "corpus": "wikidata",
                "threads": 8,
                "round": r,
                "arm": a,
                "wall": 1 if a == "base" else 0.99,
                "rss_kib": 100,
                "workers": 8,
                "bytes": 1000,
                "repeats": 1,
            }
            for r in range(9)
            for a in screen.ARMS
        ]

    def test_real_small_gain_transfers(self):
        self.assertEqual(screen.analyse(self.rows(), (("wikidata", 8),))["verdict"], "TRANSFERS")

    def test_missing_duplicate_and_plan_mismatch_void(self):
        for rows in (self.rows()[:-1], self.rows() + self.rows()[:1]):
            with self.assertRaises(ValueError):
                screen.analyse(rows, (("wikidata", 8),))
        rows = self.rows()
        rows[1]["workers"] = 7
        with self.assertRaises(ValueError):
            screen.analyse(rows, (("wikidata", 8),))

    def test_primary_harm_vetoes_gain(self):
        cells = {
            "wikidata/8": {"wall": [0.9, 0.89, 0.91], "rss_ratio": 1},
            "text/4": {"wall": [1.01, 1.001, 1.02], "rss_ratio": 1},
        }
        self.assertEqual(screen.classify(cells), "REGRESSES")

    def test_guard_and_memory_repair(self):
        cells = {
            "wikidata/8": {"wall": [0.9, 0.89, 0.91], "rss_ratio": 1},
            "records/8": {"wall": [1.051, 0.99, 1.1], "rss_ratio": 1},
        }
        self.assertEqual(screen.classify(cells), "NEEDS-REPAIR")
        del cells["records/8"]
        cells["wikidata/8"]["rss_ratio"] = 1.11
        self.assertEqual(screen.classify(cells), "NEEDS-REPAIR")

    def test_neutral_is_not_pass(self):
        self.assertEqual(
            screen.classify({"wikidata/8": {"wall": [1, 0.99, 1.01], "rss_ratio": 1}}),
            "INCONCLUSIVE",
        )

    def test_immutable_smoke_readback_never_promotes(self):
        self.assertEqual(screen.score(screen.HERE / "smoke")["verdict"], "SMOKE-NOT-EVIDENCE")

    def test_driver_bytes_multistream_and_rejects_malformed(self):
        driver = screen.HERE / "target/release/forward-slot4-i9-transfer"
        if not driver.exists():
            self.skipTest("build local driver first")
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "input.bz2"
            want = b"the quick brown fox jumps over a lazy dog\n" * 25000
            data = bz2.compress(want) + bz2.compress(b"tail" * 10000)
            want += b"tail" * 10000
            path.write_bytes(data)
            for threads in (1, 4):
                for arm in screen.ARMS:
                    result = subprocess.run(
                        [str(driver), arm, str(path), str(threads), "1", "verify"],
                        capture_output=True,
                        timeout=30,
                    )
                    self.assertEqual(result.returncode, 0, result.stderr)
                    self.assertEqual(result.stdout, want)
                    row = json.loads(
                        subprocess.check_output(
                            [str(driver), arm, str(path), str(threads), "2", "time"], timeout=30
                        )
                    )
                    self.assertEqual(row["bytes"], len(want))
            for malformed in (b"BZh0bad", data[:-8], b"not bzip2"):
                path.write_bytes(malformed)
                errors = []
                for arm in screen.ARMS:
                    p = subprocess.run(
                        [str(driver), arm, str(path), "1", "1", "time"],
                        capture_output=True,
                        timeout=30,
                    )
                    self.assertNotEqual(p.returncode, 0)
                    errors.append(p.stderr)
                self.assertEqual(errors[0], errors[1])


if __name__ == "__main__":
    unittest.main()
