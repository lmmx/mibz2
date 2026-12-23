"""Check replay against incomplete rounds, a route escape and a changed binary."""
import csv
import tempfile
import unittest
from pathlib import Path

import screen


class CheckScreen(unittest.TestCase):
    def test_validate(self):
        rows = []
        for route, r, arm in screen.grid():
            _, w, n, fold, _ = screen.GRID[route]
            row = ["time", route, r, arm, arm, w, n, fold, 10, 20, 17, 300, 200, 14, 3, 0, 1, 2]
            rows.append(row)
        self.assertEqual(len(rows), 55)
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "replay.tsv"

            def put(content):
                with p.open("w") as f:
                    writer = csv.writer(f, delimiter="\t")
                    writer.writerow(screen.FIELDS)
                    writer.writerows(content)

            put(rows)
            self.assertEqual(len(screen.read(p)["service"]), 8)
            put(rows[:-1])
            with self.assertRaises(ValueError):
                screen.read(p)
            for field, value in ((4, "other"), (5, 0), (7, "bad"), (9, 1), (10, "nan")):
                altered = rows[0].copy()
                altered[field] = value
                put([altered, *rows[1:]])
                with self.assertRaises(AssertionError):
                    screen.read(p)


if __name__ == "__main__":
    unittest.main()
