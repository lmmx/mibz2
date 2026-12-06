"""Hermetic checks of the frozen decision rule (python3 -m unittest discover -s DIR)."""

import math
import random
import unittest
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import score  # noqa: E402

ARMS = ("fs4-ship", "fs4-ship-aa", "fs4-fwd-orig", "fs4-parity", "fs4-parity-floor")


def samples(effects, rounds=24, noise=0.004, seed=1, rss=None):
    """effects: {(corpus, threads): {arm: wall multiplier}}."""
    rng = random.Random(seed)
    out = []
    for (corpus, t), eff in effects.items():
        for r in range(rounds):
            base = 1.0 + 0.2 * rng.random()
            for arm in ARMS:
                m = eff.get(arm, 1.0)
                out.append(
                    {
                        "round": r,
                        "arm": arm,
                        "threads": t,
                        "file": f"x/{corpus}.bz2",
                        "wall": base * m * math.exp(rng.gauss(0, noise)),
                        "rss_kb": 1000 * (rss or {}).get(arm, 1.0),
                    }
                )
    return out


def run(effects, **kw):
    report = score.score_cells(score.cells({}, samples(effects, **kw)))
    return {arm: score.verdict(report, arm) for arm in score.CANDIDATES}


BASE = {
    ("wikidata", 4): {"fs4-fwd-orig": 0.91, "fs4-parity": 0.92, "fs4-parity-floor": 0.92},
    ("wikidata", 8): {"fs4-fwd-orig": 0.94, "fs4-parity": 0.95, "fs4-parity-floor": 0.95},
    ("text", 4): {"fs4-fwd-orig": 1.03},
    ("text", 8): {"fs4-fwd-orig": 1.02},
    ("runs", 8): {},
    ("pattern", 8): {"fs4-fwd-orig": 0.3, "fs4-parity-floor": 0.3},
}


class Rule(unittest.TestCase):
    def test_transfers(self):
        self.assertEqual(run(BASE), {"fs4-parity": "TRANSFERS", "fs4-parity-floor": "TRANSFERS"})

    def test_still_harms(self):
        e = {**BASE, ("text", 8): {"fs4-fwd-orig": 1.02, "fs4-parity": 1.03}}
        self.assertEqual(run(e)["fs4-parity"], "STILL-HARMS")

    def test_insensitive_without_reproduced_harm(self):
        e = {**BASE, ("text", 4): {}, ("text", 8): {}}
        self.assertEqual(run(e)["fs4-parity"], "INSENSITIVE")

    def test_no_gain(self):
        e = {**BASE, ("wikidata", 8): {}}
        self.assertEqual(run(e)["fs4-parity"], "RESCUED-NO-GAIN")

    def test_guard_and_rss_repair(self):
        e = {**BASE, ("runs", 8): {"fs4-parity": 1.08}}
        self.assertEqual(run(e)["fs4-parity"], "NEEDS-REPAIR")
        self.assertEqual(run(BASE, rss={"fs4-parity-floor": 1.2})["fs4-parity-floor"], "NEEDS-REPAIR")

    def test_invalid_aa(self):
        self.assertEqual(run(BASE, noise=0.08)["fs4-parity"], "INVALID")

    def test_unpaired_cell_refused(self):
        s = [x for x in samples(BASE) if not (x["arm"] == "fs4-parity" and x["round"] == 3)]
        with self.assertRaises(ValueError):
            score.cells({}, s)


if __name__ == "__main__":
    unittest.main()
