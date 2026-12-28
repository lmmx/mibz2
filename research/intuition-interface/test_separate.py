from itertools import permutations
import unittest

from separate import CHANNELS, QUESTIONS, START, minimum, teach


class Separation(unittest.TestCase):
    def test_lost_information(self):
        pair = (("mini", 14), ("mini", 13))
        self.assertIn("address from word", teach(pair, "future:9").unresolved)
        self.assertNotIn("address from word", teach(pair, "future:10").unresolved)
        self.assertIn("address from word", teach(QUESTIONS, "future:8").unresolved)
        self.assertIsNone(minimum("length")["shortest"])
        self.assertIsNone(minimum("word")["shortest"])

    def test_intersection_laws(self):
        trio = (("mini", 1), ("mini", 2), ("loop", 11))
        for c in CHANNELS:
            a = teach(trio, c)
            self.assertEqual(a, teach(trio * 2, c))
            for order in permutations(trio):
                self.assertEqual(a, teach(order, c))
                state = START
                for q in order:
                    updated = state.observe(q, c)
                    self.assertLessEqual(set(updated.unresolved), set(state.unresolved))
                    state = updated
        self.assertEqual(minimum("entry")["lessons"], [trio])
        self.assertEqual(minimum("future:9")["lessons"], [trio])

    def test_nonlocal_evidence(self):
        for q in QUESTIONS:
            self.assertIn("address from word", teach([q], "entry").unresolved)
        self.assertIn("different retained row", teach(QUESTIONS[:-1], "entry").unresolved)
        self.assertNotIn("different retained row", teach(QUESTIONS, "entry").unresolved)


if __name__ == "__main__":
    unittest.main()
