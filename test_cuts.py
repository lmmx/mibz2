from itertools import combinations
import unittest

from cuts import circle, score
from ground import film
from verify import cases


class Editing(unittest.TestCase):
    def test_bounded(self):
        for t in cases():
            c = circle(t, t.primary)
            self.assertEqual(c.put(c.lengths), c)
            flat = (len(c.rows) - 1,)
            self.assertEqual(c.put(flat).lengths, flat)
            self.assertEqual(c.put(flat).put(c.lengths), c)
            self.assertEqual(c.put(flat).parts[0].word, b"".join(h.word for h in c.parts))
            for row in c.rows[1:-1]:
                changed = c.change(row, row not in c.stops)
                self.assertEqual(changed.change(row, row in c.stops), c)
                self.assertEqual(changed.parts, tuple(t.entry(h.start, changed.stops)
                                                      for h in changed.parts))

    def test_commutation(self):
        c = circle(film(), 14)
        for x, y in combinations(c.rows[1:-1], 2):
            self.assertEqual(c.change(x, False).change(y, True),
                             c.change(y, True).change(x, False))
        self.assertEqual(c.put([10, 23]).put([9, 24]), c.put([9, 24]))
        self.assertNotEqual(c.put([10, 23]), c.put([9, 24]))

    def test_partial(self):
        c = circle(film("loop"), 11)
        self.assertEqual(c.lengths, (6,))
        for arg in [(0, 6), (18,), (1, 2), (6.0,)]:
            with self.assertRaises(ValueError):
                c.put(arg)
        with self.assertRaises(ValueError):
            c.change(11, False)
        self.assertEqual(score(13)["removed"], 1)
        self.assertEqual(score(14)["removed"], 2)


if __name__ == "__main__":
    unittest.main()
