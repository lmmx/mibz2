"""Test the cut theorem against every partition on many small inputs."""

import itertools
import random
import unittest
from pathlib import Path

from cuts import MIB, distances, inputs, optimum


def brute(sizes, values, q, budget, cap):
    """Enumerate partitions, testing raw groups and sliding windows directly."""
    n = len(sizes)
    best = None
    for bits in range(1 << (n - 1)):
        cuts = [i + 1 for i in range(n - 1) if (bits >> i) & 1] + [n]
        if best is not None and len(cuts) > len(best):
            continue
        starts = [0] + cuts
        if any(sum(sizes[a:b]) > cap for a, b in itertools.pairwise(starts)):
            continue
        if any(
            sum(values[starts[max(0, t - q)] : starts[t]]) > budget for t in range(1, len(starts))
        ):
            continue
        if best is None or (len(cuts), best) < (len(best), cuts):
            best = cuts
    return best


class Cuts(unittest.TestCase):
    """The greedy answer must minimise groups and be the latest such answer."""

    def test_tiny(self):
        """Cross short sequences and budget limits, including incomplete windows."""
        for n in range(1, 6):
            for v in itertools.product((1, 3), repeat=n):
                sizes = list(reversed(v))
                for q in range(1, 5):
                    for budget in range(1, 3 * n + 1):
                        for cap in (2, 4, 9):
                            self.assertEqual(
                                optimum(sizes, v, q, budget, cap), brute(sizes, v, q, budget, cap)
                            )

    def test_random(self):
        """Check non-proportional raw and program weights."""
        rng = random.Random(121212)
        for _ in range(1000):
            n = rng.randrange(1, 11)
            sizes = [rng.randrange(1, 9) for _ in range(n)]
            values = [rng.randrange(1, 15) for _ in range(n)]
            args = sizes, values, rng.randrange(1, 7), rng.randrange(1, 80), rng.randrange(4, 32)
            self.assertEqual(optimum(*args), brute(*args))

    def test_pinned(self):
        """Verify actual optima, including forced infeasible intervals."""
        sizes, weights = inputs(Path(__file__).with_name("blocks.tsv"))
        for tag, expected in (
            ("program", [1011, 1071, 1143]),
            ("mask", [1067, 1123, None]),
            ("mask+bits", [1108, None, None]),
        ):
            v = weights[tag]
            for mib, groups in zip((20, 19, 18), expected, strict=True):
                result = optimum(sizes, v, 18, mib * MIB)
                if groups is None:
                    self.assertIsNone(result)
                    self.assertGreater(
                        max(sum(v[i : i + 18]) for i in range(len(v) - 17)), mib * MIB
                    )
                else:
                    self.assertEqual(len(result), groups)
                    self.assertLessEqual(max(distances(result, v, 18)), mib * MIB)

    def test_future(self):
        """A large first cut can leave insufficient space for its next neighbour."""
        self.assertEqual(optimum([1] * 4, [1] * 4, 2, 3, 3), [2, 3, 4])


if __name__ == "__main__":
    unittest.main()
