"""Independent discrete-time FIFO check on small instances."""

import itertools
import unittest
from collections import deque

from reserve import Cost, Loan, admit, budget, schedule


def direct(s, d, r, x, y, w, policy):
    """Try one integer instant at a time. Compute occupancy afresh from timestamps."""
    cap = budget(x, y, w)
    issue = read = 0
    taken, end = [], []
    for i in range(len(s)):
        for t in range(issue, 1000):
            old = [j for j in range(i) if taken[j] > t]
            if len(old) >= cap.tags:
                continue
            sym = sum(x[j] for j in old)
            out = 0
            for j in old:
                known = policy in ("advance", "scanned") or (policy == "completed" and end[j] <= t)
                out += y[j] if known else max(y)
            sym += x[i] if policy == "advance" else max(x)
            out += y[i] if policy == "advance" else max(y)
            if sym <= cap.syms and out <= cap.out:
                break
        else:
            raise AssertionError("failed to admit")
        issue = t + s[i]
        start = issue
        while sum(k > start for k in end) >= 2:
            start += 1
        end.append(start + d[i])
        taken.append(max(read, end[-1]))
        read = taken[-1] + r[i]
    return taken


class ReservationTests(unittest.TestCase):
    """Check timing, rebate accounting, grouped admission and capacities."""

    def test_small_clocks(self):
        """Compare complete endpoint vectors with two workers and all 5-job binary grids."""
        for x in itertools.product((1, 3), repeat=5):
            y = [4 if v == 3 else 1 for v in x]
            for d in ([1, 6, 2, 7, 2], [8, 4, 3, 1, 2]):
                s, r = [1, 1, 2, 1, 1], [1, 3, 2, 4, 1]
                for policy in ("advance", "scanned", "completed", "unsplit"):
                    args = s, d, r, x, y, {}, 3, policy
                    lo, _ = schedule(*args, workers=2, fifo=False)
                    hi, _ = schedule(*args, workers=2, fifo=True)
                    self.assertEqual(hi, direct(s, d, r, x, y, 3, policy))
                    self.assertTrue(all(a <= b for a, b in zip(lo, hi, strict=True)))

    def test_rebate(self):
        """A later completion may reduce output before the head is taken."""
        active = deque([Loan(30, Cost(1, 2, 7), 20, 0), Loan(37, Cost(1, 1, 7), 8, 6)])
        self.assertEqual(admit(3, active, Cost(1, 1, 7), Cost(3, 4, 15)), (8, 3))
        self.assertEqual(admit(3, active, Cost(1, 2, 7), Cost(3, 4, 15)), (30, 2))

    def test_group(self):
        """Hold both tags to the second take, even when the first job is long gone."""
        for fifo in (False, True):
            t, k = schedule(
                [1] * 3, [1] * 3, [7, 1, 1], [1] * 3, [1] * 3, {0: 2, 2: 3}, 2, "grouped", fifo=fifo
            )
            self.assertEqual((t, k), ([2, 9, 11], 2))

    def test_too_large(self):
        """A request may not silently raise the budget."""
        with self.assertRaises(ValueError):
            admit(0, deque(), Cost(1, 2, 3), Cost(5, 5, 2))


if __name__ == "__main__":
    unittest.main()
