"""Unit tests for score.py decision logic across primary and guard corpora."""

import unittest

import score


def make_pairs(api_ratios, wall_ratios=None, rss_ratios=None, n=16):
    wall_ratios = wall_ratios or api_ratios
    rss_ratios = rss_ratios or {a: 1.0 for a in score.ARMS}
    out = []
    for i in range(n):
        jitter = 1.0 + ((i % 4) - 1.5) * 0.002
        row = {}
        for arm in score.ARMS:
            row[arm] = {
                "api_s": 0.172 * api_ratios[arm] * jitter,
                "wall": 0.250 * wall_ratios[arm] * jitter,
                "cpu": 1.600 * api_ratios[arm] * jitter,
                "rss_kb": 1_000_000 * rss_ratios[arm],
            }
        out.append(row)
    return out


def make_grid(primary_api, primary_wall=None, primary_rss=None, guard_overrides=None):
    neutral = {"stock": 1.0, "direct": 1.0, "unfused": 1.0, "fused": 1.0}
    grid = {
        score.PRIMARY_FILE: make_pairs(primary_api, primary_wall, primary_rss),
    }
    for g in score.GUARD_FILES:
        ov = (guard_overrides or {}).get(g, {})
        grid[g] = make_pairs(
            ov.get("api", neutral),
            ov.get("wall", ov.get("api", neutral)),
            ov.get("rss", neutral),
        )
    return grid


class ScoreDecisionTest(unittest.TestCase):
    def test_ship_fused(self):
        grid = make_grid({"stock": 1.0, "direct": 0.96, "unfused": 0.94, "fused": 0.92})
        self.assertEqual(score.decision(grid), "SHIP-FUSED")

    def test_ship_unfused_when_fused_regresses(self):
        grid = make_grid({"stock": 1.0, "direct": 0.96, "unfused": 0.93, "fused": 0.96})
        self.assertEqual(score.decision(grid), "SHIP-UNFUSED")

    def test_ship_direct_when_settlement_loses(self):
        grid = make_grid({"stock": 1.0, "direct": 0.95, "unfused": 0.99, "fused": 1.01})
        self.assertEqual(score.decision(grid), "SHIP-DIRECT")

    def test_fallback_to_direct_if_fused_violates_guard(self):
        grid = make_grid(
            {"stock": 1.0, "direct": 0.95, "unfused": 0.94, "fused": 0.92},
            guard_overrides={
                "random": {
                    "api": {"stock": 1.0, "direct": 1.00, "unfused": 1.08, "fused": 1.09}
                }
            },
        )
        self.assertEqual(score.decision(grid), "SHIP-DIRECT")

    def test_guard_conflict_when_all_improving_arms_regress_guard(self):
        grid = make_grid(
            {"stock": 1.0, "direct": 0.95, "unfused": 0.94, "fused": 0.92},
            guard_overrides={
                "text": {
                    "api": {"stock": 1.0, "direct": 1.07, "unfused": 1.08, "fused": 1.08}
                }
            },
        )
        self.assertEqual(score.decision(grid), "GUARD-CONFLICT")

    def test_wall_conflict(self):
        grid = make_grid(
            {"stock": 1.0, "direct": 0.99, "unfused": 0.98, "fused": 0.92},
            primary_wall={"stock": 1.0, "direct": 1.01, "unfused": 1.02, "fused": 1.03},
        )
        self.assertEqual(score.decision(grid), "WALL-CONFLICT")

    def test_memory_conflict(self):
        grid = make_grid(
            {"stock": 1.0, "direct": 0.99, "unfused": 0.98, "fused": 0.92},
            primary_rss={"stock": 1.0, "direct": 1.00, "unfused": 1.02, "fused": 1.15},
        )
        self.assertEqual(score.decision(grid), "MEMORY-CONFLICT")

    def test_retire(self):
        grid = make_grid({"stock": 1.0, "direct": 1.00, "unfused": 1.01, "fused": 1.00})
        self.assertEqual(score.decision(grid), "RETIRE")


if __name__ == "__main__":
    unittest.main()
