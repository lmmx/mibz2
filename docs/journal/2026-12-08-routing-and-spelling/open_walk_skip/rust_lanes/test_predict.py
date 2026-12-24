#!/usr/bin/env python3
"""Synthetic contract checks only. No measured hardware rows."""

from pathlib import Path
from tempfile import TemporaryDirectory
import csv
import json
import unittest

import predict


class TestForecast(unittest.TestCase):
    def test_holdout(self):
        with TemporaryDirectory() as d:
            path, lock = Path(d) / "input.csv", Path(d) / "frozen.json"

            def put(widths, cycles=9900, stall=2950):
                with path.open("w") as f:
                    w = csv.writer(f)
                    w.writerow(["pair", "scope", "k", *predict.fields])
                    for tag in range(12):
                        for k in widths:
                            c, s = {4: (11000, 4000), 8: (10000, 3000), 16: (cycles, stall)}[k]
                            w.writerow([tag, "walk", k, c, 18000, 12000, 4000, s, 100])

            put((4, 8))
            result = predict.freeze(path)
            self.assertAlmostEqual(result["forecast"]["walk"]["S"], 3000 - 1000 * 54628 / 1085613)
            lock.write_text(json.dumps(result))
            with self.assertRaises(ValueError):
                predict.score(lock, path)
            put((8, 16))
            with self.assertRaises(ValueError):
                predict.freeze(path)
            put((4, 8, 16))
            with self.assertRaises(ValueError):
                predict.freeze(path)
            put((8, 16))
            self.assertEqual(predict.score(lock, path)["walk"]["C"]["status"], "inside tolerance")
            put((8, 16), 10001, 3500)
            for x in ("C", "S"):
                self.assertEqual(predict.score(lock, path)["walk"][x]["status"], "fail")
            self.assertEqual(predict.interval(list(range(1, 13))), (3, 10))


if __name__ == "__main__":
    unittest.main()
