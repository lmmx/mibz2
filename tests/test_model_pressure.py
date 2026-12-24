"""Frozen ideal-parts renewal and four-corner contrast tests."""

import math
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "frontier" / "tools"))
import model_pressure as m


def rows(parts=("a", "b"), values=(100, 98, 97, 60)):
    a, b = parts
    return [
        {
            "round": n,
            "ideal": list(arm),
            "wall": wall * (1 + n / 100),
            "termination": "success",
            "hash": "same",
            "out": 1000,
        }
        for n in range(8)
        for arm, wall in zip(((), (a,), (b,), (a, b)), values)
    ]


class ModelTests(unittest.TestCase):
    def test_complementary_room_is_not_sum_of_local_gains(self):
        r = m.contrasts(rows(), ["a", "b"])
        p = r["pairs"][("a", "b")]
        self.assertAlmostEqual(p["interaction"][0], math.log(100 * 60 / (98 * 97)))
        self.assertAlmostEqual(p["joint"][0], math.log(100 / 60))
        self.assertIn(("a", "b"), m.opportunities(r)[1])

    def test_renaming_factors_and_claims_does_not_change_contrast(self):
        r = m.contrasts(rows(("x", "y")), ["x", "y"])
        self.assertIn(("x", "y"), m.opportunities(r)[1])
        a = m.surface_map("target\tclaims\nX-sub\tnew-claim; other\nY\tother\n")
        self.assertEqual(a, {"new-claim": {"X"}, "other": {"X", "Y"}})

    def test_additive_pair_not_claimed_as_complement(self):
        r = m.contrasts(rows(values=(100, 90, 80, 72)), ["a", "b"])
        self.assertNotIn(("a", "b"), m.opportunities(r)[1])

    def test_incomplete_parity_or_duplicate_fails(self):
        good = rows()
        for bad in (
            good[:-1],
            good + [good[0]],
            [{**r, "hash": "different"} if i == 0 else r for i, r in enumerate(good)],
        ):
            with self.assertRaises(ValueError):
                m.contrasts(bad, ["a", "b"])

    def test_revision_changes_invalidate_and_renew(self):
        pin = "a" * 40
        receipt = {"schema": 1, "state": "validated", "baseline": pin, "fingerprint": "old"}
        self.assertEqual(m.snapshot(receipt, "old", lambda _: "old")[0], "current")
        self.assertEqual(m.snapshot(receipt, "new", lambda _: "old")[0], "stale")
        self.assertEqual(m.snapshot(receipt, "new", lambda _: None)[0], "unknown")
        self.assertEqual(
            m.snapshot({"schema": 1, "state": "historical"}, "new", lambda _: None)[0], "stale"
        )
        receipt.update(baseline="b" * 40, fingerprint="new")
        self.assertEqual(m.snapshot(receipt, "new", lambda _: "new")[0], "current")

    def test_harness_only_change_keeps_model_current(self):
        pin = "a" * 40
        receipt = {"schema": 1, "state": "validated", "baseline": pin, "fingerprint": "old"}
        state, reason = m.snapshot(
            receipt, "new", lambda _: "old", changed=lambda: ["examples/ab.rs"]
        )
        self.assertEqual(state, "current")
        self.assertIn("examples/ab.rs", reason)
        for paths in (
            ["src/x.rs"],
            ["Cargo.lock"],
            ["examples/ab.rs", "src/x.rs"],
            ["python/mibz2/__init__.py"],
            [],
        ):
            self.assertEqual(
                m.snapshot(receipt, "new", lambda _: "old", changed=lambda p=paths: p)[0],
                "stale",
                paths,
            )
        for unavailable in (lambda: None, lambda: 1 / 0):
            self.assertEqual(
                m.snapshot(receipt, "new", lambda _: "old", changed=unavailable)[0], "stale"
            )
        self.assertEqual(m.snapshot(receipt, "new", lambda _: "old")[0], "stale")
        self.assertEqual(
            m.snapshot(receipt, "old", lambda _: "old", changed=lambda: ["src/x.rs"])[0], "current"
        )

    def test_reviewed_carry_holds_one_exact_fingerprint(self):
        pin, to = "a" * 40, "c" * 40
        fps = {pin: "old", to: "mid"}
        carry = {"commit": to, "fingerprint": "mid", "review": "frontier/model/review.md"}
        receipt = {
            "schema": 1,
            "state": "validated",
            "baseline": pin,
            "fingerprint": "old",
            "carried": [carry],
        }
        state, reason = m.snapshot(receipt, "mid", fps.get, changed=lambda: ["src/x.rs"])
        self.assertEqual(state, "current")
        self.assertIn("frontier/model/review.md", reason)
        # A later input change re-stales it.
        self.assertEqual(
            m.snapshot(receipt, "new", fps.get, changed=lambda: ["src/x.rs"])[0], "stale"
        )
        # Malformed or unverifiable carries are ignored, never trusted.
        for bad in (
            {**carry, "commit": "short"},
            {**carry, "review": " "},
            {**carry, "fingerprint": ""},
            "not-a-dict",
            {**carry, "commit": "d" * 40},
        ):
            r = {**receipt, "carried": [bad]}
            self.assertEqual(m.snapshot(r, "mid", fps.get)[0], "stale", bad)
        for shape in (carry, "x", 5, None):
            self.assertEqual(
                m.snapshot({**receipt, "carried": shape}, "mid", fps.get)[0], "stale", shape
            )
        # The carried pin's fingerprint must verify against the record.
        self.assertEqual(m.snapshot(receipt, "mid", {pin: "old", to: "other"}.get)[0], "stale")

    def test_no_current_identity_is_unknown(self):
        self.assertEqual(
            m.snapshot({"schema": 1, "state": "historical"}, None, lambda _: None)[0], "unknown"
        )


if __name__ == "__main__":
    unittest.main()
