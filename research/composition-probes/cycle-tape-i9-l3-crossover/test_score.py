"""Hermetic checks of the frozen scorer on synthetic paired samples."""

import random
import unittest

import score

ARMS = [score.BASE, score.AA] + score.CANDIDATES


def make(factor, rounds=16, threads=(1, 4, 8, 10), rss=None, jitter=0.002, seed=1):
    rng = random.Random(seed)
    out = []
    for f, h in (("corpora/wikidata.bz2", "w"), ("x/text.bz2", "t")):
        for t in threads:
            for r in range(rounds):
                base = 0.1 * (1 + rng.uniform(-0.05, 0.05))
                for arm in ARMS:
                    k = factor(arm, f, t) if arm in score.CANDIDATES else 1.0
                    out.append({"round": r, "arm": arm, "threads": t, "file": f, "hash": h,
                                "wall": base * k * (1 + rng.uniform(-jitter, jitter)),
                                "cpu": base, "rss_kb": 1000 * ((rss or {}).get(arm, 1.0))})
    return out


class Score(unittest.TestCase):
    def test_transfers_and_crossover(self):
        def factor(arm, f, t):
            if "text" in f:
                return 1.0
            if arm == "cte-e2v2w0":
                return 0.95
            if arm == "cte-e2v2w1":
                return 0.95 if t <= 4 else 1.03
            return 1.0
        _, v = score.score(make(factor))
        self.assertEqual(v["cte-e2v2w0"], "TRANSFERS")
        self.assertTrue(v["cte-e2v2w1"].startswith("L3-CROSSOVER (WIN through 4T, not at 8T)"))
        self.assertEqual(v["cte-e1w0"], "STOP")

    def test_rss_and_guard_veto(self):
        def factor(arm, f, t):
            return 1.03 if "text" in f and arm == "cte-e2v2w0" else 0.95
        _, v = score.score(make(factor, rss={"cte-e2v2w1": 1.10}))
        self.assertTrue(v["cte-e2v2w0"].startswith("TRANSFERS-VETOED [text HARM"))
        self.assertTrue(v["cte-e2v2w1"].startswith("TRANSFERS-VETOED [peak RSS"))
        self.assertEqual(v["cte-e1w0"], "TRANSFERS")

    def test_parity_and_aa(self):
        s = make(lambda a, f, t: 1.0)
        s[5]["hash"] = "other"
        with self.assertRaises(ValueError):
            score.score(s)
        bad = make(lambda a, f, t: 1.0)
        for x in bad:
            if x["arm"] == score.AA and x["threads"] == 8 and "wiki" in x["file"]:
                x["wall"] *= 1.05
        _, v = score.score(bad)
        self.assertTrue(all(s.startswith("VOID (invalid A/A on the primary at [8]T)") for s in v.values()))


if __name__ == "__main__":
    unittest.main()
