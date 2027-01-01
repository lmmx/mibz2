#!/usr/bin/env python3
"""Every verdict of score.py is reachable, and the instrument refuses a source it does not know."""
import random
import sys
import unittest
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parent)]
import instrument  # noqa: E402
import score  # noqa: E402

PLAN = score.PLAN
score.DRAWS = 100  # the verdicts here are not close


def call(ms, waits, work, recorded=True):
    """ten threads that work, wait and are otherwise `between`"""
    spans = {"decode": [9, work, work]} | {k: [3, v, 0.1] for k, v in waits.items()}
    left = ms - work - sum(waits.values()) - 0.3
    threads = [{"caller": i == 0, "start": 0.2, "end": 0.1, "between": left, "spans": spans} for i in range(10)]
    return {"ms": ms, "hash": "x", "threads": threads if recorded else []}


def rows(grow, gain=None, recording=0.0, rounds=8):
    """the candidate works 8 ms less a thread and waits `grow` ms more, by reason; `gain` is ms a lever saves"""
    rng, out = random.Random(1), []
    for r in range(rounds):
        for b in PLAN["builds"]:
            for v in PLAN["levers"]:
                for f in PLAN["files"]:
                    for s in PLAN["sinks"]:
                        cand, e = b == "candidate", rng.gauss(0, 0.2)
                        ms = 105 + e - ((gain or {}).get(v, 0.0) if cand else 0.0) - (recording if v == "unrecorded" else 0.0)
                        waits = {k: 2 + (g if cand else 0) for k, g in grow.items()}
                        out.append({"round": r, "build": b, "lever": v, "file": f, "sink": s, "calls": [call(ms, waits, 90 - sum(grow.values()) * cand, v != "unrecorded")]})
    return out


class Verdicts(unittest.TestCase):
    def verdict(self, *a, **k):
        return score.score(rows(*a, **k))["verdict"]

    def test_a_named_wait_whose_lever_pays(self):
        self.assertEqual(self.verdict({"wait: window": 8.0, "wait: lock": 1.0}, {"window x2": 6.0}), "NAMED, and its lever gives the time back: wait: window")

    def test_a_named_wait_whose_lever_does_not_pay(self):
        self.assertEqual(self.verdict({"wait: window": 8.0, "wait: lock": 1.0}), "NAMED, but no lever gives the time back: wait: window")

    def test_another_waits_lever_does_not_count(self):
        self.assertIn("no lever", self.verdict({"wait: window": 8.0, "wait: lock": 1.0}, {"cap x4": 6.0}))

    def test_a_wait_without_a_lever_is_not_confirmed(self):
        self.assertIn("no lever", self.verdict({"wait: lock": 8.0, "wait: window": 1.0}, {"window x2": 6.0}))

    def test_no_wait_holds_half(self):
        self.assertEqual(self.verdict({"wait: window": 3.0, "wait: lock": 3.0, "wait: next block": 3.0}), "NO SINGLE WAIT")

    def test_no_more_idling(self):
        self.assertTrue(self.verdict({"wait: window": 0.0}).startswith("NOT REPRODUCED"))

    def test_recording_that_costs_too_much(self):
        self.assertTrue(self.verdict({"wait: window": 8.0}, recording=4.0).startswith("VOID"))

    def test_a_missing_cell_and_a_short_thread_stop_it(self):
        with self.assertRaises(SystemExit):
            score.score(rows({"wait: window": 8.0})[:-1])
        bad = rows({"wait: window": 8.0})
        bad[0]["calls"][0]["threads"][0]["between"] += 1
        with self.assertRaises(SystemExit):
            score.score(bad)

    def test_an_account_adds_to_the_wall(self):
        c = call(105.0, {"wait: window": 5.0}, 90.0)
        self.assertAlmostEqual(sum(score.account(c).values()), 1050.0)


class Instrument(unittest.TestCase):
    def test_it_refuses_another_source(self):
        with self.assertRaises(SystemExit):
            instrument.edited("nothing here", instrument.BOTH)


if __name__ == "__main__":
    unittest.main()
