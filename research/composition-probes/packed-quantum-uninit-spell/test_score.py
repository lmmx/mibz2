"""Unit tests for `score.py` decision boundaries and validation."""

import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import score  # noqa: E402


def make_pairs(scales, *, rss_scales=None, wall_scales=None, n=20):
    rss_scales = rss_scales or {}
    wall_scales = wall_scales or {}
    pairs = []
    for i in range(n):
        jitter = 1.0 + 0.001 * ((i % 3) - 1)
        row = {}
        for arm in score.ARMS:
            api = 0.138 * scales.get(arm, 1.0) * jitter
            wall = 0.165 * wall_scales.get(arm, scales.get(arm, 1.0)) * jitter
            row[arm] = {
                "api_s": api,
                "wall": wall,
                "cpu": 1.1 * scales.get(arm, 1.0) * jitter,
                "rss_kb": 60000 * rss_scales.get(arm, 1.0),
            }
        pairs.append(row)
    return pairs


class ScoreTests(unittest.TestCase):
    def test_develop_pq_composed(self):
        p = make_pairs({"stock": 1.0, "u_only": 0.985, "w_u_s_o": 0.960, "p_u_s_o": 0.935})
        self.assertEqual(score.decision(p), "DEVELOP-PQ-COMPOSED")

    def test_develop_composed_when_tied_with_wide(self):
        p = make_pairs({"stock": 1.0, "u_only": 0.985, "w_u_s_o": 0.945, "p_u_s_o": 0.945})
        self.assertEqual(score.decision(p), "DEVELOP-COMPOSED")

    def test_develop_wide_composed(self):
        p = make_pairs({"stock": 1.0, "u_only": 0.990, "w_u_s_o": 0.960, "p_u_s_o": 0.995})
        self.assertEqual(score.decision(p), "DEVELOP-WIDE-COMPOSED")

    def test_uninit_only(self):
        p = make_pairs({"stock": 1.0, "u_only": 0.970, "w_u_s_o": 0.990, "p_u_s_o": 0.990})
        self.assertEqual(score.decision(p), "UNINIT-ONLY")

    def test_retire_composition(self):
        p = make_pairs({"stock": 1.0, "u_only": 0.995, "w_u_s_o": 1.005, "p_u_s_o": 1.005})
        self.assertEqual(score.decision(p), "RETIRE-COMPOSITION")

    def test_memory_conflict(self):
        p = make_pairs(
            {"stock": 1.0, "u_only": 0.985, "w_u_s_o": 0.960, "p_u_s_o": 0.935},
            rss_scales={"p_u_s_o": 1.08},
        )
        self.assertEqual(score.decision(p), "MEMORY-CONFLICT")

    def test_wall_conflict(self):
        p = make_pairs(
            {"stock": 1.0, "u_only": 0.985, "w_u_s_o": 0.960, "p_u_s_o": 0.935},
            wall_scales={"p_u_s_o": 1.03},
        )
        self.assertEqual(score.decision(p), "WALL-CONFLICT")


if __name__ == "__main__":
    unittest.main()
