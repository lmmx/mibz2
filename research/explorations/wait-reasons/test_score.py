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


WINDOW, BYTES = "limit: window, front block unfinished", "limit: unread bytes, front block unread"
NEXT, LOCK, SEARCH = "wait: next block", "wait: lock", "wait: search"


def call(ms, waits, work, lever, file, start=0.2):
    """threads that each work, wait and are otherwise `between`"""
    how, n = PLAN["levers"][lever], PLAN["levers"][lever]["workers"] + 1
    left = ms - work - sum(waits.values()) - start - 0.1
    share = [PLAN["files"][file]["blocks"] // n + (i < PLAN["files"][file]["blocks"] % n) for i in range(n)]
    threads = [{"caller": i == 0, "start": start, "end": 0.1, "between": left, "spans": {"decode": [b, work, work]} | {k: [3, v, 0] for k, v in waits.items()}} for i, b in enumerate(share)]
    return {"ms": ms, "hash": "x", "threads": threads if how["env"].get("WAITS_RECORD") != "0" else []}


def rows(grow, gain=None, both=None, recording=0.0, rounds=8, noise=0.2, start=(0.2, 0.2)):
    """Each candidate thread works less and waits `grow` ms more, by reason (a negative one falls). `gain` is ms a lever saves the candidate, `both` ms it saves each build."""
    rng, out = random.Random(1), []
    for r in range(rounds):
        for b in PLAN["builds"]:
            for v in PLAN["levers"]:
                for f in PLAN["files"]:
                    for s in PLAN["sinks"]:
                        cand = b == "candidate"
                        ms = 105 + rng.gauss(0, noise) - (gain or {}).get(v, 0.0) * cand - (both or {}).get(v, 0.0) - (recording if v == "unrecorded" else 0.0)
                        waits = {k: 12 + g * cand for k, g in grow.items()}
                        work = 105 - 12 * len(grow) - 2 - sum(grow.values()) * cand - (start[cand] - 0.2) - 20 * (v not in ("as shipped", "unrecorded"))
                        out.append({"round": r, "build": b, "lever": v, "file": f, "sink": s, "calls": [call(ms, waits, work, v, f, start[cand])] * PLAN["calls"]})
    return out


PAYS = {"both limits x4": 6.0}
LIMIT = "a limit on running ahead"


class Verdicts(unittest.TestCase):
    def verdict(self, *a, **k):
        return score.score(rows(*a, **k))["verdict"]

    def test_a_named_wait_whose_lever_pays(self):
        self.assertEqual(self.verdict({WINDOW: 8.0, LOCK: 1.0}, PAYS), f"NAMED, and its lever gives the time back: {LIMIT}")

    def test_the_two_limits_are_one_reason(self):
        self.assertEqual(self.verdict({WINDOW: 4.0, BYTES: 4.0, LOCK: 1.0}, PAYS), f"NAMED, and its lever gives the time back: {LIMIT}")

    def test_a_named_wait_whose_lever_does_not_pay(self):
        self.assertEqual(self.verdict({WINDOW: 8.0, LOCK: 1.0}), f"NAMED, but its lever does not give the time back: {LIMIT}")

    def test_a_gain_common_to_both_builds_does_not_count(self):
        self.assertIn("does not give", self.verdict({WINDOW: 8.0, LOCK: 1.0}, both=PAYS))

    def test_raising_one_limit_alone_does_not_count(self):
        self.assertIn("does not give", self.verdict({WINDOW: 8.0, LOCK: 1.0}, {"window x4": 6.0}))

    def test_a_wait_without_a_lever_says_so(self):
        self.assertEqual(self.verdict({NEXT: 8.0, WINDOW: 1.0}, PAYS), "NAMED, with no lever here to test it: the caller's next block")

    def test_a_fall_elsewhere_does_not_make_two_majorities(self):
        self.assertEqual(self.verdict({WINDOW: 9.0, NEXT: 9.0, LOCK: -9.0}, PAYS), "NO SINGLE WAIT")
        self.assertIn(LIMIT, self.verdict({WINDOW: 9.0, NEXT: 6.0, LOCK: -9.0}, PAYS))

    def test_the_search_under_another_name_is_not_growth(self):
        """0.5.42 searches before its workers begin; the candidate's workers begin and wait for it"""
        rs = rows({WINDOW: 4.0}, PAYS, start=(6.2, 0.2))
        for r in rs:
            for c in {id(c): c for c in r["calls"]}.values():
                for t in c["threads"] if r["build"] == "candidate" else []:
                    n, wall, cpu = t["spans"]["decode"]
                    t["spans"][SEARCH] = [1, 6.0, 0]
                    t["spans"]["decode"] = [n, wall - 6.0, cpu - 6.0]
        self.assertIn(f"gives the time back: {LIMIT}", score.score(rs)["verdict"])

    def test_no_wait_holds_half(self):
        self.assertEqual(self.verdict({WINDOW: 3.0, LOCK: 3.0, NEXT: 3.0}), "NO SINGLE WAIT")

    def test_no_more_idling(self):
        self.assertTrue(self.verdict({WINDOW: 0.0}).startswith("NOT REPRODUCED"))

    def test_recording_that_costs_too_much(self):
        self.assertTrue(self.verdict({WINDOW: 8.0}, recording=4.0).startswith("VOID"))

    def test_noise_in_the_recordings_cost_is_said_and_not_void(self):
        self.assertTrue(self.verdict({WINDOW: 8.0}, recording=2.1).endswith("not shown to be within 2%)"))

    def test_what_makes_it_void(self):
        def broken(change):
            rs = rows({WINDOW: 8.0}, rounds=1)
            change(rs)
            with self.assertRaises(SystemExit):
                score.score(rs)

        first = rows({WINDOW: 8.0}, rounds=1)[0]["calls"][0]["threads"]
        self.assertEqual(len(first), 10)
        broken(lambda rs: rs.pop())
        broken(lambda rs: rs.append(rs[0]))
        broken(lambda rs: rs[0]["calls"].pop())
        broken(lambda rs: rs[0]["calls"][0]["threads"].pop())
        broken(lambda rs: rs[0]["calls"][0]["threads"][0].update(between=-3.0, end=rs[0]["calls"][0]["threads"][0]["between"] + 3.1))
        broken(lambda rs: rs[0]["calls"][0]["threads"][0]["spans"]["decode"].__setitem__(0, 1))

    def test_an_account_adds_to_the_wall_and_every_part_has_a_reason(self):
        a = score.account(call(105.0, {WINDOW: 5.0, SEARCH: 1.0}, 90.0, "as shipped", "x4"))
        self.assertAlmostEqual(sum(a.values()), 1050.0)
        self.assertAlmostEqual(sum(score.reasons(a).values()), 150.0)
        with self.assertRaises(ValueError):
            score.reasons({"wait: something new": 1.0})


class Instrument(unittest.TestCase):
    def test_it_refuses_another_source(self):
        with self.assertRaises(SystemExit):
            instrument.edited("nothing here", instrument.BOTH)


if __name__ == "__main__":
    unittest.main()
