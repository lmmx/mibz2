"""PERFORMANCE-POLICY §2 rule 2, workload-weighted: the owner's calibration cases (#3336).

Recorded cells only, no benchmark rerun:
- first-touch: decode_parallel release screen at 87364978 (delta 2026-12-14-release-0-5-26-decode-parallel-fail);
- pinned-4: §3.5 preflight at 87364978 (text 4T) and the 0.5.25 recalibration's Wikidata x4 4T;
- pool: bench-pool-dispatch-i9 at e7810b5b (#3330).
"""

import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import primary_tradeoff as pt  # noqa: E402


def c(corpus, threads, point, lo, hi):
    return {"corpus": corpus, "threads": threads, "point": point, "lo": lo, "hi": hi}


FIRST_TOUCH = [
    c("wikidata", 2, 1.0086, 0.9897, 1.0279),
    c("wikidata", 4, 0.9592, 0.9452, 0.9734),
    c("wikidata", 8, 0.7799, 0.7626, 0.7976),
    c("wikidata", 10, 0.7846, 0.7624, 0.8075),
    c("wikidata", 12, 0.7721, 0.7523, 0.7926),
    c("wikidata", 20, 0.7830, 0.7649, 0.8016),
    c("text", 2, 1.0322, 1.0086, 1.0564),
    c("text", 4, 0.9948, 0.9787, 1.0111),
    c("text", 8, 1.0168, 0.9978, 1.0361),
    c("text", 10, 1.0264, 0.9997, 1.0538),
    c("text", 12, 1.0135, 1.0006, 1.0265),
    c("text", 20, 1.0328, 1.0041, 1.0623),
]
PINNED_4 = [c("wikidata", 4, 0.6707, 0.6604, 0.6812), c("text", 4, 1.0316, 1.0105, 1.0532)]
POOL = [
    c("wikidata", 10, 0.9416, 0.9201, 0.9637),
    c("wikidata", 20, 0.9414, 0.92, 0.963),
    c("text", 10, 1.1583, 1.1383, 1.1788),
    c("text", 20, 1.1384, 1.1149, 1.1625),
]


class OwnerCalibration(unittest.TestCase):
    def test_first_touch_is_delegated(self):
        status, lines = pt.assess(FIRST_TOUCH)
        self.assertEqual(status, "delegated", lines)
        self.assertIn("wikidata 12T 0.7721", lines[1])

    def test_pinned_4_is_delegated(self):
        self.assertEqual(pt.assess(PINNED_4)[0], "delegated")

    def test_pool_is_owner_reserved(self):
        status, lines = pt.assess(POOL)
        self.assertEqual(status, "owner")
        self.assertIn("more than 5% slower", lines[1])
        self.assertIn("under 3x", lines[1])


class Envelope(unittest.TestCase):
    def test_no_primary_loss_is_none(self):
        self.assertEqual(
            pt.assess([c("wikidata", 8, 0.8, 0.79, 0.81), c("text", 8, 1.01, 0.99, 1.03)]),
            ("none", []),
        )

    def test_any_wikidata_loss_is_owner_reserved_even_with_gains(self):
        status, lines = pt.assess(FIRST_TOUCH + [c("wikidata", 1, 1.02, 1.005, 1.035)])
        self.assertEqual(status, "owner")
        self.assertIn("never delegated", lines[0])

    def test_text_cap_and_ratio_and_substantial_gain_each_bind(self):
        over_cap = [c("wikidata", 8, 0.60, 0.59, 0.61), c("text", 8, 1.06, 1.04, 1.08)]
        self.assertEqual(pt.assess(over_cap)[0], "owner")  # a huge gain does not buy >5% text
        # 2026-12-20 small-loss clause: <=1.5% text loss is delegated with any Wikidata gain
        rr_stack = [
            c("wikidata", 1, 0.9787, 0.9694, 0.9880),
            c("text", 1, 1.0127, 1.0018, 1.0237),
        ]
        status, lines = pt.assess(rr_stack)
        self.assertEqual(status, "delegated", lines)
        self.assertIn("2026-12-20 small-loss clause", lines[1])
        # >1.5% text loss still requires a >=5% Wikidata gain beyond noise
        over_small = [c("wikidata", 8, 0.97, 0.96, 0.98), c("text", 8, 1.02, 1.005, 1.035)]
        self.assertEqual(pt.assess(over_small)[0], "owner")
        # <=1.5% text loss without any Wikidata gain beyond noise stays owner-reserved
        no_gain = [c("wikidata", 8, 1.00, 0.99, 1.01), c("text", 8, 1.01, 1.005, 1.015)]
        self.assertEqual(pt.assess(no_gain)[0], "owner")
        ratio = [c("wikidata", 8, 0.90, 0.89, 0.91), c("text", 8, 1.04, 1.02, 1.06)]
        self.assertEqual(pt.assess(ratio)[0], "owner")  # 9% conservative gain < 3 x 4%
        self.assertEqual(
            pt.assess([c("wikidata", 8, 0.86, 0.85, 0.87), c("text", 8, 1.04, 1.02, 1.06)])[0],
            "delegated",
        )  # 13% >= 12%

    def test_noise_is_not_a_loss_and_ratio_uses_worst_text_point(self):
        cells = [
            c("wikidata", 8, 0.85, 0.84, 0.86),
            c("text", 4, 1.045, 0.99, 1.10),
            c("text", 8, 1.02, 1.01, 1.03),
        ]
        status, lines = pt.assess(cells)  # 4T spans parity, but its point sets the worst loss
        self.assertEqual(status, "delegated", lines)
        self.assertIn("worst text loss 4.5%", lines[1])


if __name__ == "__main__":
    unittest.main()
