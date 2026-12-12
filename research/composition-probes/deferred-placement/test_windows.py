"""Small counterexamples for counting dispatch windows."""

import unittest

from windows import account, intersect


class TestWindows(unittest.TestCase):
    """Exercise interval joins before looking at aggregate capacity."""

    def test_intersections(self):
        """Gaps on both sides truncate, split and preserve the next job tag."""
        left = [(0, 40, 1), (50, 70, 2), (75, 100, 3)]
        right = [(4, 8), (29, 50), (60, 80), (94, 96)]
        self.assertEqual(
            list(intersect(left, right)),
            [(4, 8, 1), (29, 40, 1), (60, 70, 2), (75, 80, 3), (94, 96, 3)],
        )

    def test_whole_job(self):
        """Two workers' windows can cover one and the same job only once."""
        spans = [(0, 50000, 0), (10000, 50000, 0)]
        counts = account(spans, [(0, 50000)], [38000], {0}, False)
        self.assertEqual(counts[:7], [2, 1, 38000, 90000, 90000, 88000, 64000])

    def test_halfway(self):
        """Clip from SlotGot on the scan clock and never bridge input waits."""
        spans = [(0, 31000, 0), (31500, 50001, 0), (60000, 70000, 1)]
        counts = account(spans, [(0, 50001), (55000, 70000)], [19000, 8000], {0}, True)
        self.assertEqual(counts[:7], [2, 0, 0, 24500, 22000, 16000, 0])


if __name__ == "__main__":
    unittest.main()
