"""Hermetic checks of the frozen scorer on synthetic paired samples."""

import random
import unittest

import score

ARMS = [score.BASE, score.AA] + score.CANDIDATES
E1, E2 = score.CANDIDATES
THREADS = (4, 5, 6, 7, 8, 9, 10)


def make(factor, rounds=24, rss=None, jitter=0.002, seed=1, files=(("corpora/wikidata.bz2", "w"),)):
    rng = random.Random(seed)
    out = []
    for f, h in files:
        for t in THREADS:
            for r in range(rounds):
                base = 0.1 * (1 + rng.uniform(-0.05, 0.05))
                for arm in ARMS:
                    k = factor(arm, f, t) if arm in score.CANDIDATES else 1.0
                    out.append({"round": r, "arm": arm, "threads": t, "file": f, "hash": h,
                                "wall": base * k * (1 + rng.uniform(-jitter, jitter)),
                                "cpu": base, "rss_kb": 1000 * ((rss or {}).get(arm, 1.0))})
    return out


class Score(unittest.TestCase):
    def test_transfers_crossover_stop(self):
        _, v = score.score(make(lambda a, f, t: 0.95 if a == E2 else 1.0))
        self.assertEqual(v[E2], "TRANSFERS")
        self.assertEqual(v[E1], "STOP")
        _, v = score.score(make(lambda a, f, t: (0.95 if t <= 6 else 1.03) if a == E2 else 0.95))
        self.assertTrue(v[E2].startswith("L3-CROSSOVER (WIN through 6T, not at 7T)"))
        self.assertEqual(v[E1], "TRANSFERS")

    def test_rss_veto(self):
        _, v = score.score(make(lambda a, f, t: 0.95, rss={E2: 1.10}))
        self.assertTrue(v[E2].startswith("TRANSFERS-VETOED [peak RSS > 1.05 at [8, 9, 10]"))
        self.assertEqual(v[E1], "TRANSFERS")

    def test_aa_false_void_rate_under_null(self):
        voids = 0
        for seed in range(200):
            _, v = score.score(make(lambda a, f, t: 1.0, jitter=0.03, seed=seed))
            voids += v[E1].startswith("VOID")
        self.assertLess(voids / 200, 0.12)

    def test_operating_point(self):
        good = {"env": {"cores": 10, "cpus_allowed": list(range(20)), "cpu_quota": {"state": "unlimited"}}}
        self.assertTrue(score.operating_point(good))
        self.assertFalse(score.operating_point({"env": {"cores": 4, "cpus_allowed": [0, 1, 2, 3], "cpu_quota": {"state": "unlimited"}}}))

    def test_parity_and_aa(self):
        s = make(lambda a, f, t: 1.0)
        s[5]["hash"] = "other"
        with self.assertRaises(ValueError):
            score.score(s)
        bad = make(lambda a, f, t: 1.0)
        for x in bad:
            if x["arm"] == score.AA and x["threads"] == 8:
                x["wall"] *= 1.05
        _, v = score.score(bad)
        self.assertTrue(all(s.startswith("VOID (invalid A/A on the primary at [8]T)") for s in v.values()))


if __name__ == "__main__":
    unittest.main()
