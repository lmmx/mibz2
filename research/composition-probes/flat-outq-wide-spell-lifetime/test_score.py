"""Synthetic tests for `score.py` covering every disposition and invariant check."""

import unittest
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import score  # noqa: E402


def mk_pair(stock, e_wide, ber_wide, full_wide, wall_scale=1.0, rss_scale=1.0):
    def row(api, wall=None, rss=115_000):
        return {
            "api_s": api,
            "wall": (api + 0.05) * wall_scale if wall is None else wall,
            "cpu": api * 9.0,
            "rss_kb": rss,
        }
    return {
        "stock": row(stock, wall=stock + 0.05, rss=115_000),
        "e_wide": row(e_wide, rss=int(115_000 * rss_scale)),
        "ber_wide": row(ber_wide, rss=int(115_000 * rss_scale)),
        "full_wide": row(full_wide, rss=int(115_000 * rss_scale)),
    }


class TestScoreDecision(unittest.TestCase):
    def test_advance_full_wide(self):
        pairs = [mk_pair(0.138 + 0.0005 * (i % 3), 0.132, 0.128, 0.123) for i in range(20)]
        self.assertEqual(score.decision(pairs), "ADVANCE-FULL-WIDE")

    def test_advance_ber_wide_when_full_does_not_beat_ber(self):
        pairs = [mk_pair(0.138 + 0.0005 * (i % 3), 0.132, 0.126, 0.126) for i in range(20)]
        self.assertEqual(score.decision(pairs), "ADVANCE-BER-WIDE-SAFE")

    def test_advance_ewide_when_settlement_does_not_clear(self):
        pairs = [mk_pair(0.138 + 0.0005 * (i % 3), 0.130, 0.136, 0.137) for i in range(20)]
        self.assertEqual(score.decision(pairs), "ADVANCE-EWIDE-SAFE")

    def test_memory_conflict(self):
        pairs = [mk_pair(0.138, 0.132, 0.128, 0.122, rss_scale=1.08) for _ in range(20)]
        self.assertEqual(score.decision(pairs), "MEMORY-CONFLICT-FULL")

    def test_retire_when_all_ruled_out(self):
        pairs = [mk_pair(0.138 + 0.0002 * (i % 3), 0.139, 0.140, 0.141) for i in range(20)]
        self.assertEqual(score.decision(pairs), "RETIRE-COMPOSITION")

    def test_unresolved(self):
        pairs = [mk_pair(0.138, 0.136, 0.135, 0.134) for _ in range(20)]
        self.assertEqual(score.decision(pairs), "UNRESOLVED")


if __name__ == "__main__":
    unittest.main()
