#!/usr/bin/env python3
"""Every verdict of score.py is reachable, and what has to be VOID is."""
import random
import sys
import unittest
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parent)]
import score  # noqa: E402

PLAN = score.PLAN
score.DRAWS = 200


def rows(ten=0.20, decode=0.0, spin=0.0, unpinned=0.0, noise=0.003, per_file=None, rounds=8):
    """processor time over the five-core pool's, by arm"""
    rng, out = random.Random(3), []
    for r in range(rounds):
        for f in PLAN["files"]:
            up = {"five": 0.0, "five beside spinning": spin, "five beside a decode": (per_file or {}).get(f, decode), "ten": ten, "ten, unpinned": (1 + ten) * (1 + unpinned) - 1, "four": 0.05, "four beside a decode": 0.1}
            for a, how in PLAN["arms"].items():
                cpu = [800 * (1 + up[a]) * (1 + rng.gauss(0, noise))] * PLAN["calls"][str(how["threads"])]
                out.append({"round": r, "arm": a, "file": f, "route": how["route"], "ms": [x / 5 for x in cpu], "cpu": cpu, "beside_alive": True,
                            "beside_busy": PLAN["beside_busy"].get(how["beside"], 0.0), "beside_route": PLAN["beside_route"] if how["beside"] == "decode" else None})
    return out


class Verdicts(unittest.TestCase):
    def verdict(self, **k):
        return score.score(rows(**k))["verdict"]

    def test_neighbours(self):
        self.assertEqual(self.verdict(decode=0.19), "NEIGHBOURS")

    def test_the_path(self):
        self.assertEqual(self.verdict(decode=0.02), "THE PATH")

    def test_half_and_half(self):
        self.assertEqual(self.verdict(decode=0.10), "BOTH, OR NOT TOLD APART")

    def test_noise_cannot_decide(self):
        self.assertEqual(self.verdict(decode=0.13, noise=0.02), "BOTH, OR NOT TOLD APART")

    def test_spinning_neighbours_alone_do_not_decide_it(self):
        self.assertEqual(self.verdict(decode=0.02, spin=0.19), "THE PATH")

    def test_no_rise(self):
        self.assertEqual(self.verdict(ten=0.03, decode=0.03), "NOT REPRODUCED")

    def test_the_files_disagree(self):
        self.assertTrue(self.verdict(per_file={"x4": 0.19, "c04": 0.01}).startswith("THE FILES DISAGREE"))

    def test_pinning_that_changes_the_work(self):
        self.assertTrue(self.verdict(decode=0.19, unpinned=-0.05).startswith("VOID"))

    def test_what_is_void(self):
        def broken(change):
            rs = rows(rounds=1)
            change(rs, next(r for r in rs if r["arm"] == "five beside a decode"))
            with self.assertRaises(SystemExit):
                score.score(rs)

        broken(lambda rs, r: rs.pop())
        broken(lambda rs, r: rs.append(rs[0]))
        broken(lambda rs, r: rs[0]["cpu"].pop())
        broken(lambda rs, r: r.update(beside_alive=False))
        broken(lambda rs, r: r.update(beside_busy=4.0))
        broken(lambda rs, r: r.update(route="stream"))
        broken(lambda rs, r: r.update(beside_route="stream"))


if __name__ == "__main__":
    unittest.main()
