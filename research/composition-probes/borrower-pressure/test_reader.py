"""Exercise the archival rule with manufactured rounds."""

import unittest

from reader import WITHHELD, decision, residuals


class ReaderTest(unittest.TestCase):
    """Guard the decision boundary and the sign of the prediction error."""

    def setUp(self):
        """Give each round a different intercept and one injection beyond P."""
        self.data = {
            name: [{"X_m": j + k, "Y_ms": 3 * j + 2 * k} for j in range(12)]
            for name, k in zip(("B", "P", *WITHHELD), (0, 4, 3, 5), strict=True)
        }

    def test_held_out(self):
        """Subtract a common cost from both held-out arms."""
        for arm in WITHHELD:
            for row in self.data[arm]:
                row["Y_ms"] -= 5
        errors = residuals(self.data)
        self.assertEqual(errors, {a: [-5] * 12 for a in WITHHELD})
        self.assertEqual(decision(errors), "negative")

    def test_both_required(self):
        """One estimate cannot carry the pair."""
        a, b = WITHHELD
        yes = [5] * 10 + [0, 0]
        self.assertEqual(decision({a: yes, b: yes}), "positive")
        for other in ([-6] * 12, [5] * 9 + [0] * 3, [4.99] * 12):
            self.assertEqual(decision({a: yes, b: other}), "unresolved")

    def test_one_bad_round_withholds_both(self):
        """Withhold instead of discarding a failed denominator."""
        for step in (0, -1):
            self.data["P"][3]["X_m"] = 3 + step
            self.assertEqual(decision(residuals(self.data)), "withheld")


if __name__ == "__main__":
    unittest.main()
