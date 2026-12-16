#!/usr/bin/env python3
"""Synthetic unit tests for score.py decision rules and verification checks."""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import score  # noqa: E402


def make_cell(
    stock_api=0.172,
    settle_ratio=0.970,
    selfdesc_ratio=0.960,
    composed_ratio=0.935,
    lent_comp_ratio=0.945,
    rss_ratio=1.00,
    n=16,
):
    pairs = []
    for i in range(n):
        jitter = 1.0 + 0.002 * ((i % 3) - 1)
        pair = {}
        whole_base = stock_api * jitter
        for arm, mult in (
            ("stock", 1.0),
            ("settle", settle_ratio),
            ("selfdesc", selfdesc_ratio),
            ("composed", composed_ratio),
        ):
            api = whole_base * mult
            pair[f"{arm}-whole"] = {
                "api_s": api,
                "wall": api + 0.015,
                "cpu": api * 8.0,
                "rss_kb": 860_000 * (rss_ratio if arm != "stock" else 1.0),
                "read_s": 0.005,
                "last_byte_s": api + 0.010,
            }
        lent_base = stock_api * 0.80 * jitter
        for arm, mult in (("stock", 1.0), ("composed", lent_comp_ratio)):
            api = lent_base * mult
            pair[f"{arm}-lent"] = {
                "api_s": api,
                "wall": api + 0.005,
                "cpu": api * 8.0,
                "rss_kb": 95_000 * (rss_ratio if arm != "stock" else 1.0),
                "read_s": 0.003,
                "last_byte_s": api + 0.002,
            }
        pairs.append(pair)
    return pairs


def make_grid(
    wiki_settle=0.970,
    wiki_selfdesc=0.960,
    wiki_comp=0.935,
    wiki_lent_comp=0.945,
    guard_settle=0.995,
    guard_selfdesc=0.995,
    guard_comp=0.990,
    guard_lent_comp=0.990,
    rss_ratio=1.00,
):
    by_cell = {}
    for stem in score.EXPECTED_HASH:
        for t in score.EXPECTED_THREADS:
            if stem == "wikidata":
                by_cell[(stem, t)] = make_cell(
                    settle_ratio=wiki_settle,
                    selfdesc_ratio=wiki_selfdesc,
                    composed_ratio=wiki_comp,
                    lent_comp_ratio=wiki_lent_comp,
                    rss_ratio=rss_ratio,
                )
            else:
                by_cell[(stem, t)] = make_cell(
                    stock_api=0.030,
                    settle_ratio=guard_settle,
                    selfdesc_ratio=guard_selfdesc,
                    composed_ratio=guard_comp,
                    lent_comp_ratio=guard_lent_comp,
                    rss_ratio=rss_ratio,
                )
    return by_cell


class ScoreTests(unittest.TestCase):
    def test_advance_composed(self):
        self.assertEqual(score.decision(make_grid()), "ADVANCE-COMPOSED")

    def test_advance_selfdesc_when_settlement_adds_no_incremental_gain(self):
        grid = make_grid(wiki_settle=0.995, wiki_selfdesc=0.955, wiki_comp=0.958)
        self.assertEqual(score.decision(grid), "ADVANCE-SELFDESC")

    def test_advance_settle_when_selfdesc_and_composed_fail_guard(self):
        grid = make_grid(
            wiki_settle=0.970,
            wiki_selfdesc=0.960,
            wiki_comp=0.935,
            guard_settle=0.995,
            guard_selfdesc=1.06,
            guard_comp=1.05,
        )
        self.assertEqual(score.decision(grid), "ADVANCE-SETTLE")

    def test_advance_selfdesc_when_composed_lent_regresses(self):
        grid = make_grid(wiki_lent_comp=1.05)
        self.assertEqual(score.decision(grid), "ADVANCE-SELFDESC")

    def test_guard_conflict_when_only_composed_wins_and_fails_guard(self):
        grid = make_grid(
            wiki_settle=0.995,
            wiki_selfdesc=0.985,
            wiki_comp=0.940,
            guard_comp=1.05,
        )
        self.assertEqual(score.decision(grid), "GUARD-CONFLICT")

    def test_memory_conflict(self):
        grid = make_grid(rss_ratio=1.08)
        self.assertEqual(score.decision(grid), "MEMORY-CONFLICT")

    def test_retire_when_all_null(self):
        grid = make_grid(wiki_settle=1.005, wiki_selfdesc=1.002, wiki_comp=1.003)
        self.assertEqual(score.decision(grid), "RETIRE")

    def test_unresolved_noisy_small_improvement(self):
        grid = make_grid(wiki_settle=0.985, wiki_selfdesc=0.985, wiki_comp=0.985)
        for i, p in enumerate(grid[("wikidata", 10)]):
            mult = 1.04 if i % 2 == 0 else 1.0 / 1.04
            p["settle-whole"]["api_s"] *= mult
            p["selfdesc-whole"]["api_s"] *= mult
            p["composed-whole"]["api_s"] *= mult
        self.assertEqual(score.decision(grid), "UNRESOLVED")


if __name__ == "__main__":
    unittest.main()
