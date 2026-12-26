"""Check occupancy interval arithmetic against all tiny page placements."""

from collections import defaultdict
from itertools import product
import unittest

from account import PAGE, Mark, Region, bound_status, destination, order_status, ranges, vanished


def intervals(bits):
    """All disjoint runs of ones in address order."""
    high = [0, *bits, 0]
    boundaries = [i for i, (a, b) in enumerate(zip(high, high[1:])) if a != b]
    return list(zip(boundaries[::2], boundaries[1::2], strict=True))


def sample(maps, ptr=0, size=0):
    """Empty counters suffice when testing the map math."""
    return Mark(ptr, size, size, 0, 0, 0, 0, tuple(maps))


def exhaustive(n):
    """Group placements by exactly what smaps reports, then attain both extrema."""
    simulations = ranges_checked = 0
    for cuts in product((0, 1), repeat=n - 1):
        offsets = [0, *(i + 1 for i, c in enumerate(cuts) if c), n]
        images = defaultdict(list)
        for pages in product((0, 1, 2), repeat=n):
            maps = tuple(
                Region(a, b, sum(v > 0 for v in pages[a:b]), pages[a:b].count(2))
                for a, b in zip(offsets, offsets[1:])
            )
            images[maps].append(pages)
        for keep in product((0, 1), repeat=n):
            visible = intervals(keep)
            after = sample([Region(a, b, 0, 0) for a, b in visible])
            for image, alternatives in images.items():
                lost = [i for i, present in enumerate(keep) if not present]
                rss = [sum(seq[i] > 0 for i in lost) for seq in alternatives]
                dirty = [sum(seq[i] == 2 for i in lost) for seq in alternatives]
                want = len(lost), min(rss), max(rss), min(dirty), max(dirty)
                assert vanished(sample(image), after) == want
                assert ranges(image, intervals([1 - i for i in keep])) == want
                simulations += len(alternatives)
                ranges_checked += 2
    return simulations, ranges_checked


class TestBounds(unittest.TestCase):
    """Tight envelopes, gaps, overlap rejection and threshold endpoints."""

    def test_all(self):
        """Include every split of the first image and every mask of the second."""
        cases, tests = exhaustive(5)
        self.assertEqual(cases, 124416)
        self.assertGreater(tests, 100000)
        print("placements", cases, "envelopes", tests)

    def test_holes(self):
        """An address hole already present cannot release anything twice."""
        a = sample([Region(1, 3, 2, 2), Region(5, 7, 1, 0), Region(12, 20, 4, 2)])
        b = sample([Region(2, 10, 0, 0), Region(11, 18, 1, 0)])
        self.assertEqual(vanished(a, b), (3, 1, 3, 1, 3))
        self.assertEqual(vanished(a, a), (0, 0, 0, 0, 0))
        self.assertEqual(vanished(a, sample([])), (12, 7, 7, 4, 4))
        with self.assertRaises(AssertionError):
            ranges(a.maps, [(2, 10), (8, 18)])

    def test_disjoint_destination(self):
        """A destination covering unmapped space is not admissible."""
        a = sample([Region(0, PAGE, PAGE, 0), Region(PAGE * 2, PAGE * 4, 0, 0)], 48, PAGE * 3)
        with self.assertRaises(AssertionError):
            destination(a, PAGE * 3)

    def test_edges(self):
        """The endpoints only contribute to the outer bound when partially covered."""
        a = sample([Region(0, 4 * PAGE, 4 * PAGE, 4 * PAGE)], 16, PAGE * 3)
        inner, outer = destination(a, PAGE * 3)
        self.assertEqual(inner, (PAGE * 2,) * 5)
        self.assertEqual(outer, (PAGE * 4,) * 5)
        b = sample(a.maps, 0, PAGE * 3)
        self.assertEqual(destination(b, PAGE * 3), ((PAGE * 3,) * 5,) * 2)

    def test_decision(self):
        """Do not turn uncertainty into either a hit or a negative observation."""
        self.assertEqual(bound_status(10, 20, 10, True), "met")
        self.assertEqual(bound_status(10, 20, 20, False), "met")
        self.assertEqual(bound_status(10, 20, 15, False), "unknown")
        self.assertEqual(bound_status(10, 20, 21, True), "miss")
        self.assertEqual(order_status((0, 12, 18), (0, 2, 11)), "met")
        self.assertEqual(order_status((0, 12, 18), (0, 2, 12)), "unknown")
        self.assertEqual(order_status((0, 2, 11), (0, 11, 18)), "miss")


if __name__ == "__main__":
    unittest.main()
