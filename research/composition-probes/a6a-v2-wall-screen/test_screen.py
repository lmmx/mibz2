"""Failure-oriented evidence fixtures for the A6a physical screen."""

# ruff: noqa: D101,D102,D103
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location("a6a_screen", Path(__file__).with_name("screen.py"))
s = importlib.util.module_from_spec(spec)
spec.loader.exec_module(s)


def grid():
    refs = {name: {"out": 100, "hash": "abcd"} for name, _ in s.CELLS}
    rows = []
    for name, k in s.CELLS:
        for r in range(s.ROUNDS):
            pair = []
            for arm in ("base", "cand"):
                pair.append(
                    {
                        "corpus": name,
                        "threads": k,
                        "round": r,
                        "arm": arm,
                        "out": 100,
                        "hash": "abcd",
                        "wall": 0.9 if arm == "cand" else 1.0,
                        "cpu": 1.0,
                        "rss_kb": 100.0,
                        "steal_pct": 0.0,
                        "others_busy": 0.0,
                        "throttled_ms": 0.0,
                    }
                )
            rows.extend(pair if r % 4 in (0, 3) else reversed(pair))
    return rows, refs


class EvidenceTests(unittest.TestCase):
    def test_complete_gain(self):
        self.assertEqual(s.score(*grid())["verdict"], "PROMISING")

    def test_small_primary_harm_veto(self):
        rows, refs = grid()
        for row in rows:
            if (row["corpus"], row["threads"], row["arm"]) == ("text", 12, "cand"):
                row["wall"] = 1.005
        self.assertEqual(s.score(rows, refs)["verdict"], "REGRESSES")

    def test_missing_primary_cannot_pass(self):
        rows, refs = grid()
        rows = [r for r in rows if (r["corpus"], r["threads"]) != ("text", 12)]
        self.assertEqual(s.score(rows, refs)["verdict"], "VOID")

    def test_parity_contamination_and_duplicates(self):
        for field, value in (
            ("hash", "bad"),
            ("wall", float("nan")),
            ("steal_pct", 0.1),
            ("others_busy", 2.0),
            ("throttled_ms", 1.0),
        ):
            with self.subTest(field=field):
                rows, refs = grid()
                rows[-1][field] = value
                self.assertEqual(s.score(rows, refs)["verdict"], "VOID")
        rows, refs = grid()
        self.assertEqual(s.score(rows + [rows[0]], refs)["verdict"], "VOID")

    def test_wrong_order_cannot_pass(self):
        rows, refs = grid()
        rows[0], rows[1] = rows[1], rows[0]
        self.assertEqual(s.score(rows, refs)["verdict"], "VOID")

    def test_neutral_and_guard_cost_retained(self):
        rows, refs = grid()
        for row in rows:
            row["wall"] = 1.0
            if row["arm"] == "cand" and row["corpus"] == "pattern":
                row["wall"] = 1.2
        result = s.score(rows, refs)
        self.assertEqual(result["verdict"], "INCONCLUSIVE")
        self.assertEqual(len(result["secondary_costs"]), 2)


if __name__ == "__main__":
    unittest.main()
