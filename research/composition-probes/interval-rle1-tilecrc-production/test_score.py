"""Synthetic unit tests for `score.py` decision rules and failure modes."""
from __future__ import annotations

import unittest
import score as sc


def make_pairs(
    n: int = 16,
    *,
    ew_lent: float = 0.93,
    w_lent: float = 0.96,
    e_lent: float = 0.98,
    ew_whole: float = 0.96,
    ew_rss: float = 1.00,
    guard_ew: float = 1.00,
) -> dict[str, list[dict[str, dict]]]:
    def sample(api: float, wall_extra: float = 0.01, rss: float = 100_000.0) -> dict:
        return {
            "api_s": api,
            "wall": api + wall_extra,
            "cpu": api * 8.0,
            "rss_kb": rss,
        }

    wiki = []
    for i in range(n):
        j = 1.0 + 0.002 * ((i % 4) - 1.5)
        wiki.append(
            {
                "stock_lent": sample(0.140 * j, 0.008, 100_000.0),
                "w_lent": sample(0.140 * j * w_lent, 0.008, 100_000.0),
                "e_lent": sample(0.140 * j * e_lent, 0.008, 100_000.0),
                "ew_lent": sample(0.140 * j * ew_lent, 0.008, 100_000.0 * ew_rss),
                "stock_whole": sample(0.175 * j, 0.012, 950_000.0),
                "ew_whole": sample(0.175 * j * ew_whole, 0.012, 950_000.0),
            }
        )
    out = {"wikidata": wiki}
    for g in sc.GUARDS:
        rows = []
        for i in range(n):
            j = 1.0 + 0.002 * ((i % 4) - 1.5)
            rows.append(
                {
                    "stock_lent": sample(0.020 * j, 0.002, 20_000.0),
                    "w_lent": sample(0.020 * j, 0.002, 20_000.0),
                    "e_lent": sample(0.020 * j, 0.002, 20_000.0),
                    "ew_lent": sample(0.020 * j * guard_ew, 0.002, 20_000.0),
                    "stock_whole": sample(0.022 * j, 0.002, 22_000.0),
                    "ew_whole": sample(0.022 * j * guard_ew, 0.002, 22_000.0),
                }
            )
        out[g] = rows
    return out


class ScoreDecisionTests(unittest.TestCase):
    def test_develop_ew_clear_win(self) -> None:
        self.assertEqual(sc.decision(make_pairs()), "DEVELOP-EW")

    def test_guard_conflict(self) -> None:
        self.assertEqual(sc.decision(make_pairs(guard_ew=1.08)), "GUARD-CONFLICT")

    def test_memory_conflict(self) -> None:
        self.assertEqual(sc.decision(make_pairs(ew_rss=1.08)), "MEMORY-CONFLICT")

    def test_whole_conflict(self) -> None:
        self.assertEqual(sc.decision(make_pairs(ew_whole=1.05)), "WALL-OR-WHOLE-CONFLICT")

    def test_develop_w_only_fallback(self) -> None:
        self.assertEqual(sc.decision(make_pairs(ew_lent=0.99, w_lent=0.95)), "DEVELOP-W-ONLY")

    def test_retire_when_both_null(self) -> None:
        self.assertEqual(sc.decision(make_pairs(ew_lent=1.005, w_lent=1.005)), "RETIRE")


if __name__ == "__main__":
    unittest.main()
