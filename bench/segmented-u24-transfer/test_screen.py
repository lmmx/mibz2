import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location("u24_screen", Path(__file__).with_name("screen.py"))
screen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(screen)


def fixture(ratio=0.98):
    rows = []
    for r in range(12):
        for arm in screen.ARMS:
            rows.append(
                {
                    "corpus": "text",
                    "threads": 8,
                    "round": r,
                    "arm": arm,
                    "wall_ns": 1e8 * (ratio if arm == "u24" else 1),
                    "rss_kib": 10000,
                    "parity": True,
                }
            )
    return rows


class ScreenTests(unittest.TestCase):
    def judge(self, rows):
        return screen.analyse(rows, [("text", 8)], 12)

    def test_gain_has_no_auxiliary_minimum_effect(self):
        self.assertEqual(self.judge(fixture(0.9999))["verdict"], "PROMISING-TRANSFER")

    def test_primary_wall_harm_veto(self):
        self.assertEqual(self.judge(fixture(1.0001))["verdict"], "REGRESSES")

    def test_neutral_is_not_pass(self):
        self.assertEqual(self.judge(fixture(1))["verdict"], "INCONCLUSIVE")

    def test_missing_or_duplicate_round_is_void(self):
        rows = fixture()
        for bad in (rows[:-1], rows + [rows[0]]):
            with self.assertRaises(screen.InvalidRun):
                self.judge(bad)

    def test_parity_nonfinite_and_nonpositive_are_void(self):
        for key, value in (
            ("parity", False),
            ("wall_ns", float("nan")),
            ("wall_ns", 0),
            ("rss_kib", 0),
        ):
            rows = fixture()
            rows[0][key] = value
            with self.assertRaises(screen.InvalidRun):
                self.judge(rows)

    def test_aa_offset_is_void(self):
        rows = fixture()
        for row in rows:
            if row["arm"] == "u32-aa":
                row["wall_ns"] *= 1.06
        with self.assertRaises(screen.InvalidRun):
            self.judge(rows)

    def test_shipped_cost_is_retained_but_separate_from_component_question(self):
        rows = fixture()
        for row in rows:
            if row["arm"] == "ship":
                row["wall_ns"] *= 0.5
        result = self.judge(rows)
        self.assertEqual(result["verdict"], "PROMISING-TRANSFER")
        shipped = next(
            r for r in result["cells"] if r["candidate"] == "u24" and r["base"] == "ship"
        )
        self.assertEqual(shipped["class"], "REGRESSES")

    def test_grid_includes_both_primaries_and_scaling_knee(self):
        for corpus in screen.PRIMARY:
            for threads in (1, 4, 8, 10, 12):
                self.assertIn((corpus, threads), screen.grid())
        self.assertEqual(len(screen.grid()), 20)

    def test_reference_handles_concatenated_streams(self):
        import bz2
        import hashlib
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "mixed.bz2"
            p.write_bytes(bz2.compress(b"abc") + bz2.compress(b"def"))
            self.assertEqual(screen.reference(p), (hashlib.sha256(b"abcdef").hexdigest(), 6))


if __name__ == "__main__":
    unittest.main()
