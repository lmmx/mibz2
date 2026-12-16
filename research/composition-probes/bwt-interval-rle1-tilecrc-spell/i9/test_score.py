"""Unit tests for i9/score.py decision gates and guard-veto logic."""
import unittest

import score


def _make_sample(api_s, wall, cpu, rss_kb):
    return {
        "api_s": api_s,
        "read_s": 0.01,
        "verify_s": 0.01,
        "last_byte_s": 0.01 + api_s,
        "wall": wall,
        "cpu": cpu,
        "rss_kb": rss_kb,
    }


def _make_grid(qbase_mul=1.0, qearly_mul=1.0, guard_mul=None):
    guard_mul = guard_mul or {}
    by_file = {}
    for stem in (score.PRIMARY_FILE, *score.GUARD_FILES):
        pairs = []
        for r in range(16):
            jitter = 1.0 + ((r % 4) - 1.5) * 0.002
            gm = guard_mul.get(stem, {})
            qb = gm.get("qbase", qbase_mul if stem == score.PRIMARY_FILE else 1.0)
            qe = gm.get("qearly", qearly_mul if stem == score.PRIMARY_FILE else 1.0)
            pairs.append(
                {
                    "stock": _make_sample(0.170 * jitter, 0.210 * jitter, 1.20 * jitter, 900_000),
                    "qbase": _make_sample(0.170 * qb * jitter, 0.210 * qb * jitter, 1.20 * qb * jitter, 895_000),
                    "qearly": _make_sample(0.170 * qe * jitter, 0.210 * qe * jitter, 1.20 * qe * jitter, 894_000),
                }
            )
        by_file[stem] = pairs
    return by_file


class ScoreTests(unittest.TestCase):
    def test_advance_qearly_when_faster_than_stock_and_qbase(self):
        grid = _make_grid(qbase_mul=0.97, qearly_mul=0.94)
        self.assertEqual(score.decision(grid), "ADVANCE-QEARLY")

    def test_advance_qbase_when_qearly_fails_guard(self):
        grid = _make_grid(qbase_mul=0.96, qearly_mul=0.94, guard_mul={"text-x8": {"qearly": 1.08}})
        self.assertEqual(score.decision(grid), "ADVANCE-QBASE")

    def test_hold_when_neither_beats_2pct_threshold(self):
        grid = _make_grid(qbase_mul=0.99, qearly_mul=0.985)
        self.assertEqual(score.decision(grid), "HOLD")

    def test_hold_when_both_regress_guard(self):
        grid = _make_grid(
            qbase_mul=0.95,
            qearly_mul=0.93,
            guard_mul={"random": {"qbase": 1.09, "qearly": 1.09}},
        )
        self.assertEqual(score.decision(grid), "HOLD")


if __name__ == "__main__":
    unittest.main()
