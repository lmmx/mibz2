"""Independent worker enumeration for the fixed-group rotation."""

import itertools
import random
import unittest

from permissions import exposure, optimal, rotated


def costs(groups, workers, flags):
    """Run each worker up to the first forced dependency at every caller cut."""
    charges = []
    for returned in range(len(groups)):
        total = 0
        for worker in range(workers):
            live = 0
            for i in range(worker, len(groups), workers):
                if i < returned:
                    continue
                if live == 2 or (live == 1 and not flags[i - workers]):
                    break
                live += 1
                total += groups[i]
        charges.append(total)
    return charges


def search(g, w, cap):
    """Keep the heaviest and then lexicographically largest feasible vector."""
    good = []
    for p in itertools.product((0, 1), repeat=max(0, len(g) - w)):
        d = costs(g, w, p)
        if d != exposure(g, w, p):
            raise AssertionError((g, w, p, d))
        if max(d) <= cap:
            good.append((sum(p), list(p)))
    return max(good, default=(None, None))[1]


class Permissions(unittest.TestCase):
    """Check both the exposure formula and the suffix-state maximum."""

    def test_small(self):
        """Enumerate all permission choices, including infeasible and short runs."""
        rng = random.Random(9217)
        for _ in range(600):
            n = rng.randrange(1, 11)
            w = rng.randrange(1, 5)
            g = [rng.randrange(1, 11) for _ in range(n)]
            cap = rng.randrange(1, 10 * min(n, 2 * w) + 1)
            self.assertEqual(optimal(g, w, cap), search(g, w, cap))

    def test_tail(self):
        """An optional item can become mandatory in the final incomplete rotation."""
        self.assertIsNone(optimal([1, 1, 8, 8], 2, 10))
        self.assertEqual(optimal([1, 1, 8, 8], 2, 16), [1, 0])

    def test_rotate(self):
        """Leave each worker's pattern intact up to a cyclic shift."""
        flags = [0, 1, 1, 0, 1, 1, 0, 0, 1, 0, 0]
        moved = rotated(flags, 3)
        for j in range(3):
            row = flags[j::3]
            match = moved[j::3]
            i = len(row) // 2
            self.assertEqual(match, (row + row)[i : i + len(row)])


if __name__ == "__main__":
    unittest.main()
