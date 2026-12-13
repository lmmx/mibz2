"""Compare the linear recurrence to all interval cuts."""

import itertools
import random
import unittest

from cuts import schedule


class TestCuts(unittest.TestCase):
    def test_intervals(self):
        rng = random.Random(1212)
        for n, w, k in itertools.product(range(1, 25), (1, 2, 5, 8, 32), (1, 2, 8)):
            s, d, r = [[rng.randrange(25) for _ in range(n)] for _ in range(3)]
            lo, hi = schedule(s, d, r, w, k)
            issued, taken = [], []
            for i in range(n):
                a = max(issued[-1] if i else 0, taken[i - w] if i >= w else 0) + s[i]
                issued.append(a)
                demand = max(issued[j] + sum(d[j : i + 1]) / k for j in range(i + 1))
                t = max(demand, a + d[i], taken[-1] + r[i - 1] if i else 0)
                taken.append(t)
                self.assertEqual(lo[i], t + r[i])
                if w <= k:
                    self.assertEqual(hi[i], lo[i])

    def test_slot_returns_before_read(self):
        self.assertEqual(schedule([1, 1], [3, 3], [7, 0], 1), ([11, 11], [11, 11]))


if __name__ == "__main__":
    unittest.main()
