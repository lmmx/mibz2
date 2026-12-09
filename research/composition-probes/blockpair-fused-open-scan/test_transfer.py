"""Fail-closed readback tests, without physical timing or workstation expenditure."""
import copy
import json
from pathlib import Path
import tempfile
import unittest

import transfer as screen


class Readback(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.out = Path(self.tmp.name)
        self.rows = []
        names = {c for c, _ in screen.CELLS}
        screen.save(self.out / "metadata.json", {
            "source": screen.SOURCE, "smoke": False,
            "corpora": {c: {"out": 10, "sha256": "exact"} for c in names},
        })
        def add(c, t, r, arm, aa=False):
            self.rows.append({"corpus": c, "threads": t, "round": r, "arm": arm,
                              "aa": aa, "wall_ns": 98 if arm == "candidate" else 100,
                              "rss_kib": 100, "bytes": 10, "sha256": "exact",
                              "workers": t, "fallback": False, "steal_fraction": 0})
        for c, t in screen.CELLS:
            for r in range(screen.ROUNDS):
                for arm in screen.ARMS:
                    add(c,t,r,arm)
        for c in screen.PRIMARY:
            for r in range(5):
                for arm in ("aa0","aa1"):
                    add(c,8,r,arm,True)

    def score(self, rows=None):
        (self.out / "rows.jsonl").write_text("".join(json.dumps(r)+"\n" for r in (self.rows if rows is None else rows)))
        return screen.readback(self.out)

    def test_primary_loss_veto_and_context(self):
        self.assertEqual(self.score()["verdict"], "TRANSFERS")
        for row in self.rows:
            if row["corpus"] == "text" and row["threads"] == 12 and row["arm"] == "candidate":
                row["wall_ns"] = 101.5
        self.assertEqual(self.score()["verdict"], "REGRESSES")

    def test_missing_duplicate_parity_concurrency_nonfinite(self):
        cases = [self.rows[:-1], self.rows+[self.rows[0]]]
        for field, value in [("bytes",11),("workers",0),("fallback",True),
                             ("wall_ns",float("nan")),("rss_kib",float("inf")),
                             ("steal_fraction",float("nan")),("steal_fraction",0.006)]:
            rows = copy.deepcopy(self.rows)
            rows[1][field] = value
            cases.append(rows)
        for rows in cases:
            with self.subTest(row=rows[1]), self.assertRaises(ValueError):
                self.score(rows)

    def test_aa_drift_void_and_guard_shortfall_preserved(self):
        for row in self.rows:
            if row["corpus"] == "onebyte":
                row["workers"] = 1
        self.assertEqual(self.score()["verdict"], "TRANSFERS")
        for row in self.rows:
            if row["arm"] == "aa1":
                row["wall_ns"] = 104
        with self.assertRaises(ValueError):
            self.score()


if __name__ == "__main__":
    unittest.main()
