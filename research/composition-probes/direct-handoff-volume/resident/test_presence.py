#!/usr/bin/env python3
"""Check partial pages, exact edges and rejection of inconsistent pagemap records."""

from itertools import product
import unittest

from account import PAGE, Region
from presence import Extent, partition, shrink
from test_ranges import sample


def vma(start, stop, rss=0, swap=0):
    """Map page numbers to byte units in the smaps reader."""
    return Region(start * PAGE, stop * PAGE, rss * PAGE, 0, swap=swap * PAGE)


class Presence(unittest.TestCase):
    """Independent reference enumerates every intersected page, including boundaries."""

    def test_edges(self):
        """Each possible cut and placement over a four-page span, full and partial."""
        checks = 0
        for statuses in product((0, 1, 2), repeat=4):
            region = vma(0, 4, statuses.count(2), statuses.count(1))
            for addr in (0, 1, 16, PAGE - 1):
                endpoints = [
                    p * PAGE + delta
                    for p in range(5)
                    for delta in (-1, 0, 1)
                    if addr < p * PAGE + delta <= 4 * PAGE
                ]
                for payload_stop, cap in product(endpoints, repeat=2):
                    if cap < payload_stop:
                        continue
                    m = sample([region], addr, cap - addr)
                    covered = [s for i, s in enumerate(statuses) if i * PAGE < cap]
                    used = [s for i, s in enumerate(covered) if i * PAGE < payload_stop]
                    rest = covered[len(used) :]
                    expected = Extent(
                        len(used), len(rest), used.count(2), rest.count(2), covered.count(1)
                    )
                    self.assertEqual(partition(m, payload_stop - addr, bytes(covered)), expected)
                    checks += 1
        self.assertGreater(checks, 10000)
        print("edge checks", checks)

    def test_mixed(self):
        """An adjacent VMA can occupy pages outside the requested range."""
        maps = [vma(0, 2, 2), vma(2, 5, 1, 1)]
        m = sample(maps, PAGE + 16, 3 * PAGE - 32)
        self.assertEqual(partition(m, PAGE, bytes([2, 1, 0])), Extent(2, 1, 1, 0, 1))
        with self.assertRaises(AssertionError):
            partition(m, PAGE, bytes([1, 2, 0]))

    def test_mismatch(self):
        """Reject overlaps, holes, short reads, double flags and excess occupancy."""
        for maps, flags in [
            ([vma(0, 1, 0), vma(1, 3, 1)], [2, 0, 0]),
            ([vma(0, 1), vma(2, 3)], [0, 0, 0]),
            ([vma(0, 2), vma(1, 3)], [0, 0, 0]),
            ([vma(0, 3)], [0, 0]),
            ([vma(0, 3)], [0, 0, 0, 0]),
            ([vma(0, 3, 1, 1)], [3, 0, 0]),
            ([vma(0, 3, 2, 1)], [1, 0, 0]),
            ([vma(0, 4, 1, 1)], [0, 0, 0]),
        ]:
            with self.assertRaises(AssertionError):
                partition(sample(maps, 0, 3 * PAGE), PAGE, bytes(flags))

    def test_shrink(self):
        """Separate losses inside the tail from unrelated mapping changes."""
        before = sample([vma(0, 7, 3)], 16, 5 * PAGE)
        used = 2 * PAGE
        part = partition(before, used, bytes([2, 2, 2, 0, 0, 0]))
        self.assertEqual(part, Extent(3, 3, 3, 0, 0))
        for regions, expected in [
            ([vma(0, 3, 3)], (4, 3, 1)),
            ([vma(0, 3, 3), vma(4, 7)], (1, 1, 0)),
            ([vma(0, 7, 3)], (0, 0, 0)),
        ]:
            self.assertEqual(shrink(before, sample(regions, 16, used), part), expected)
        self.assertEqual(
            shrink(before, before, partition(before, before.size, bytes([2, 2, 2, 0, 0, 0]))),
            (0, 0, 0),
        )


if __name__ == "__main__":
    assert __debug__
    unittest.main()
