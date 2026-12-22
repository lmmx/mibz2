#!/usr/bin/env python3
"""The scorer on made-up rows: each class, each guard and each void condition."""

import copy
import random
import unittest

import score

EXPECT = {"f": [10, "aa"], "g": [20, "bb"]}


def rows(scale: dict | None = None, rss: dict | None = None) -> list[dict]:
    """`scale[(cell, arm, "first" | "later")]` multiplies call times; `rss[(cell, arm)]` peak RSS."""
    scale, rss, rng, out = scale or {}, rss or {}, random.Random(1), []
    for build, cells, rounds in (
        ("default", list(score.WANT), 12),
        ("jcc32", [*score.WIKI, *score.ORDERS], 8),
    ):
        for cell in cells:
            laps, files = (2, ["f", "g"]) if cell in score.ORDERS else (6, ["f"])
            for r in range(rounds):
                for arm in score.WANT[cell]:
                    calls = []
                    for lap in range(laps):
                        for i, f in enumerate(files):
                            when = "later" if lap else "first"
                            ms = 100 * scale.get((cell, arm, when), 1.0) * rng.uniform(0.995, 1.005)
                            calls.append(
                                {
                                    "lap": lap, "file": i, "out": EXPECT[f][0], "hash": EXPECT[f][1],
                                    "call_ms": ms, "free_ms": 1.0, "user_ms": 1.0, "sys_ms": 1.0,
                                    "minflt": 5, "epochs": 1, "grows": 0, "copied": 0, "zeroed": 0,
                                    "refused": False, "idle_rss_kib": 9,
                                }
                            )  # fmt: skip
                    out.append(
                        {
                            "round": r, "build": build, "cell": cell, "files": files, "arm": arm,
                            "workers": 10, "forced": None, "last_free_ms": 1.0, "wall_ms": 900.0,
                            "cpu_ms": 9.0, "others_busy": 0.0,
                            "hwm_kib": 1000 * rss.get((cell, arm), 1.0), "calls": calls,
                        }
                    )  # fmt: skip
    return out


def classes(*a, **k) -> dict:
    return {q: c for q, c, _ in score.classify(score.group(rows(*a, **k)))}


def b(x4: float, distinct: float, when: str = "later") -> dict:
    return {(score.X4, "B", when): x4, (score.DISTINCT, "B", when): distinct}


class Rule(unittest.TestCase):
    def test_kept_destination(self):
        for scale, want in (
            (b(0.88, 0.91), "MATERIAL"),
            (b(0.98, 0.91), "SMALL"),
            (b(1.0, 0.91), "NOT ESTABLISHED"),
            (b(1.04, 0.91), "SLOWER"),
            ({}, "NOT ESTABLISHED"),
        ):
            self.assertEqual(classes(scale)["kept destination"], want)

    def test_kept_destination_guards(self):
        good = b(0.88, 0.91)
        self.assertEqual(
            classes(good | b(1.05, 1.0, "first"))["kept destination"], "MATERIAL WITH GUARDS"
        )
        self.assertEqual(
            classes(good | {("text", "B", "later"): 1.05})["kept destination"],
            "MATERIAL WITH GUARDS",
        )
        self.assertEqual(
            classes(good | {("text", "B", "later"): 1.02})["kept destination"], "MATERIAL"
        )
        self.assertEqual(
            classes(good, {(score.X4, "B"): 1.05})["kept destination"], "MATERIAL WITH GUARDS"
        )

    def test_sequence(self):
        s = lambda *v: {(o, score.GROW, "first"): x for o, x in zip(score.ORDERS, v)}  # noqa: E731
        self.assertEqual(classes(s(0.9, 0.9, 0.9))["growing sequence"], "HOLDS")
        self.assertEqual(classes(s(0.9, 1.0, 0.9))["growing sequence"], "NOT ESTABLISHED")
        self.assertEqual(classes(s(1.1, 0.9, 0.9))["growing sequence"], "SLOWER WITH GUARDS")
        self.assertEqual(
            classes(s(0.9, 0.9, 0.9), {("mixed", score.GROW): 1.4})["growing sequence"],
            "HOLDS WITH GUARDS",
        )

    def test_representative(self):
        self.assertEqual(classes()["staged route"], "REPRESENTATIVE")
        self.assertEqual(
            classes({(score.X4, "api", "later"): 1.05})["staged route"], "NOT REPRESENTATIVE"
        )

    def test_only_the_default_build_decides(self):
        r = rows(b(0.88, 0.91))
        for x in r:
            if x["build"] == "jcc32" and x["arm"] == "B":
                for c in x["calls"]:
                    c["call_ms"] *= 2
        got = {q: c for q, c, _ in score.classify(score.group(r))}
        self.assertEqual(got["kept destination"], "MATERIAL")

    def test_void(self):
        good = rows()
        self.assertEqual(score.faults(good, EXPECT, 10), [])

        def broken(f) -> list[str]:
            r = copy.deepcopy(good)
            f(r)
            return score.faults(r, EXPECT, 10)

        def grow_twice(r):
            next(x for x in r if x["arm"] == score.GROW)["calls"][0]["epochs"] = 2

        def refit(r):
            next(x for x in r if x["arm"] == "B")["calls"][1]["epochs"] = 2

        for f in (
            lambda r: r[3]["calls"][0].update(hash="zz"),
            lambda r: r[3]["calls"][0].update(out=11),
            lambda r: r[3].update(workers=4),
            lambda r: r[3].update(forced=10),
            lambda r: r.pop(),
            lambda r: r.append(copy.deepcopy(r[0])),
            grow_twice,
            refit,
        ):
            self.assertTrue(broken(f))


if __name__ == "__main__":
    unittest.main()
