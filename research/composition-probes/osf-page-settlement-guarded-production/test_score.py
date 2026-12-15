#!/usr/bin/env python3
"""Synthetic unit tests for score.py decision rules and verification checks."""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import score  # noqa: E402


def make_cell(
    stock_api=0.140,
    settle_ratio=0.970,
    composed_ratio=0.940,
    rss_ratio=1.00,
    n=16,
):
    pairs = []
    for i in range(n):
        jitter = 1.0 + 0.002 * ((i % 3) - 1)
        pair = {}
        for mode in ("lent", "whole"):
            base = stock_api * (1.25 if mode == "whole" else 1.0) * jitter
            for arm, mult in (("stock", 1.0), ("settle", settle_ratio), ("composed", composed_ratio)):
                api = base * mult
                pair[f"{arm}-{mode}"] = {
                    "api_s": api,
                    "wall": api + 0.010,
                    "cpu": api * 8.0,
                    "rss_kb": 100_000 * (rss_ratio if arm != "stock" else 1.0),
                    "read_s": 0.005,
                    "last_byte_s": api + 0.005,
                }
        pairs.append(pair)
    return pairs


def make_grid(
    wiki_settle=0.970,
    wiki_comp=0.940,
    guard_settle=0.995,
    guard_comp=0.990,
    rss_ratio=1.00,
):
    by_cell = {}
    for stem in score.EXPECTED_HASH:
        for t in score.EXPECTED_THREADS:
            if stem == "wikidata":
                by_cell[(stem, t)] = make_cell(
                    settle_ratio=wiki_settle,
                    composed_ratio=wiki_comp,
                    rss_ratio=rss_ratio,
                )
            else:
                by_cell[(stem, t)] = make_cell(
                    stock_api=0.030,
                    settle_ratio=guard_settle,
                    composed_ratio=guard_comp,
                    rss_ratio=rss_ratio,
                )
    return by_cell


class ScoreTests(unittest.TestCase):
    def test_advance_composed(self):
        self.assertEqual(score.decision(make_grid()), "ADVANCE-COMPOSED")

    def test_advance_settle_when_composed_does_not_beat_settle(self):
        grid = make_grid(wiki_settle=0.970, wiki_comp=0.975)
        self.assertEqual(score.decision(grid), "ADVANCE-SETTLE")

    def test_advance_settle_when_composed_fails_guard(self):
        grid = make_grid(wiki_settle=0.970, wiki_comp=0.940, guard_settle=0.995, guard_comp=1.05)
        self.assertEqual(score.decision(grid), "ADVANCE-SETTLE")

    def test_guard_conflict_on_composed_when_settle_null(self):
        grid = make_grid(wiki_settle=0.995, wiki_comp=0.940, guard_comp=1.05)
        self.assertEqual(score.decision(grid), "GUARD-CONFLICT")

    def test_memory_conflict(self):
        grid = make_grid(rss_ratio=1.08)
        self.assertEqual(score.decision(grid), "MEMORY-CONFLICT")

    def test_retire_when_both_null(self):
        grid = make_grid(wiki_settle=1.005, wiki_comp=1.002)
        self.assertEqual(score.decision(grid), "RETIRE")

    def test_unresolved_small_improvement(self):
        grid = make_grid(wiki_settle=0.985, wiki_comp=0.985)
        for i, p in enumerate(grid[("wikidata", 10)]):
            mult = 1.04 if i % 2 == 0 else 1.0 / 1.04
            p["settle-lent"]["api_s"] *= mult
            p["composed-lent"]["api_s"] *= mult
        self.assertEqual(score.decision(grid), "UNRESOLVED")


if __name__ == "__main__":
    unittest.main()
