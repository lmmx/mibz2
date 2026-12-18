#!/usr/bin/env python3
"""Unit tests for measure_monoid.py paired log-ratio statistics."""
from __future__ import annotations

import math
import unittest

from measure_monoid import paired_ratio


class TestMeasureMonoid(unittest.TestCase):
    def test_exact_constant_ratio(self) -> None:
        xs = [90.0, 180.0, 270.0, 360.0]
        ys = [100.0, 200.0, 300.0, 400.0]
        g, lo, hi, wins = paired_ratio(xs, ys)
        self.assertAlmostEqual(g, 0.9, places=9)
        self.assertAlmostEqual(lo, 0.9, places=9)
        self.assertAlmostEqual(hi, 0.9, places=9)
        self.assertEqual(wins, 4)

    def test_noisy_interval_brackets_mean(self) -> None:
        xs = [88.0, 92.0, 89.0, 91.0, 90.0, 93.0, 87.0, 90.0]
        ys = [100.0] * 8
        g, lo, hi, wins = paired_ratio(xs, ys)
        self.assertLess(lo, g)
        self.assertLess(g, hi)
        self.assertLess(hi, 1.0)
        self.assertEqual(wins, 8)
        self.assertAlmostEqual(g, math.exp(sum(math.log(x / 100.0) for x in xs) / 8.0), places=9)


if __name__ == "__main__":
    unittest.main()
