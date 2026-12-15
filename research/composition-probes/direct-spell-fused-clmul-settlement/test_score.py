"""Unit tests for score.py decision rules and integrity checks."""

import unittest
import score


def make_pairs(api, wall=None, rss=None, n=20):
    wall = wall or api
    rss = rss or {k: 112_000 for k in score.ARMS}
    pairs = []
    for i in range(n):
        jitter = 1.0 + ((i % 5) - 2) * 0.001
        pair = {}
        for arm in score.ARMS:
            a = api[arm] * jitter
            w = wall[arm] * jitter
            pair[arm] = {
                "api_s": a,
                "wall": w + 0.015,
                "read_s": 0.010,
                "last_byte_s": 0.010 + a,
                "cpu": a * 9.0,
                "rss_kb": rss[arm],
            }
        pairs.append(pair)
    return pairs


class ScoreDecisionTests(unittest.TestCase):
    def test_ship_fused(self):
        pairs = make_pairs({"stock": 0.132, "direct": 0.122, "unfused": 0.118, "fused": 0.115})
        self.assertEqual(score.decision(pairs), "SHIP-FUSED")

    def test_ship_unfused_when_fused_regresses_vs_unfused(self):
        pairs = make_pairs({"stock": 0.132, "direct": 0.122, "unfused": 0.116, "fused": 0.121})
        self.assertEqual(score.decision(pairs), "SHIP-UNFUSED")

    def test_ship_direct_when_settlement_loses(self):
        pairs = make_pairs({"stock": 0.132, "direct": 0.124, "unfused": 0.129, "fused": 0.130})
        self.assertEqual(score.decision(pairs), "SHIP-DIRECT")

    def test_wall_conflict(self):
        pairs = make_pairs(
            {"stock": 0.132, "direct": 0.122, "unfused": 0.118, "fused": 0.115},
            wall={"stock": 0.132, "direct": 0.132, "unfused": 0.132, "fused": 0.150},
        )
        self.assertEqual(score.decision(pairs), "WALL-CONFLICT")

    def test_memory_conflict(self):
        pairs = make_pairs(
            {"stock": 0.132, "direct": 0.122, "unfused": 0.118, "fused": 0.115},
            rss={"stock": 112_000, "direct": 112_000, "unfused": 112_000, "fused": 130_000},
        )
        self.assertEqual(score.decision(pairs), "MEMORY-CONFLICT")

    def test_retire(self):
        pairs = make_pairs({"stock": 0.132, "direct": 0.131, "unfused": 0.132, "fused": 0.133})
        self.assertEqual(score.decision(pairs), "RETIRE")


if __name__ == "__main__":
    unittest.main()
