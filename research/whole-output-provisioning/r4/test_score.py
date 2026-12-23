#!/usr/bin/env python3
"""The scorer on made-up rows: each class in both directions, and each void condition."""

import copy
import json
import random
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import run
import score

EXPECT = {"f": [10, "aa"], "g": [20, "bb"]}


def rows(scale: dict | None = None, rss: dict | None = None) -> list[dict]:
    """`scale[(cell, arm, "first" | "later")]` multiplies call times, `rss[(cell, arm)]` peak RSS."""
    scale, rss, rng, out = scale or {}, rss or {}, random.Random(1), []
    for build, cells, rounds in (
        ("default", list(score.WANT), None),
        ("jcc32", [*score.WIKI, *score.ORDERS], 6),
    ):
        for cell in cells:
            many = cell in score.ORDERS or cell.startswith("mixed")
            laps, files = (2, ["f", "g"]) if many else (6, ["f"])
            few = cell in score.FEW
            for r in range(rounds or score.ROUNDS[cell]):
                for arm in score.WANT[cell]:
                    if build == "jcc32" and arm == "plain":
                        continue
                    calls = []
                    for lap in range(laps):
                        for i, f in enumerate(files):
                            x = scale.get((cell, arm, "later" if lap else "first"), 1.0)
                            kept = arm in ("into", "plain") and not few and lap + i > 0
                            calls.append({
                                "lap": lap, "file": i, "out": EXPECT[f][0], "hash": EXPECT[f][1],
                                "call_ms": 100 * x * rng.uniform(0.995, 1.005), "free_ms": 1.0,
                                "minflt": 1, "direct": int(arm not in (score.BASE, "api") and not few),
                                "grows": 0, "warm": 10 * kept, "idle_rss_kib": 9,
                            })  # fmt: skip
                    out.append({
                        "round": r, "build": build, "cell": cell, "files": files, "arm": arm,
                        "workers": 4 if few else 10, "route": None, "admitted": 0 if few else 10,
                        "last_free_ms": 1.0, "wall_ms": 900.0, "cpu_ms": 9.0, "others_busy": 0.0,
                        "hwm_kib": 1e6 * rss.get((cell, arm), 1.0), "end_rss_kib": 9, "calls": calls,
                    })  # fmt: skip
    return out


def classes(*a, **k) -> dict:
    return {q: c for q, c, _ in score.classify(score.group(rows(*a, **k)))}


def on(cells, arm: str, x: float, when: str = "later") -> dict:
    return {(c, arm, when): x for c in cells}


class Rule(unittest.TestCase):
    def test_nothing_happens(self):
        self.assertEqual(classes(), {
            "decode_parallel": "UNCHANGED", "later calls": "NOT ESTABLISHED", "first call": "NO COST",
            "files in sequence": "NOT ESTABLISHED", "small outputs": "RESOLVED", "fallbacks": "NO LOSS",
            "peak RSS": "WITHIN 2% OR 8 MiB",
        })  # fmt: skip

    def noisy(self, cell: str, arm: str, by: float, scale: dict | None = None) -> dict:
        data = rows(scale)
        for r in data:
            if (r["cell"], r["arm"]) == (cell, arm):
                for c in r["calls"]:
                    c["call_ms"] *= by if r["round"] % 2 else 1 / by
        return {q: c for q, c, _ in score.classify(score.group(data))}

    def test_t(self):
        for df, tail, want in ((11, 0.025, 2.2010), (11, 0.005, 3.1058), (5, 0.025, 2.5706)):
            self.assertAlmostEqual(score.t_crit(df, tail), want, 3)
        t = (1.0, 0.95, 1 / 0.95)
        self.assertAlmostEqual(score.widen(t, 1, 12)[1], 0.95)
        self.assertLess(score.widen(t, 8, 12)[1], 0.93)

    def test_decode_parallel(self):
        for cell in [*score.WIKI, *score.GUARDS]:
            for when in ("first", "later"):
                self.assertEqual(classes({(cell, "api", when): 1.03})["decode_parallel"], "SLOWER")
        self.assertEqual(classes(on(score.WIKI, "api", 0.9))["decode_parallel"], "UNCHANGED")

    def test_noise(self):
        # a deciding cell that cannot be bounded is not a pass; a guard's noise alone decides nothing
        for arm, q in (("api", "decode_parallel"), ("into", "first call"), ("plain", "fallbacks")):
            self.assertEqual(self.noisy(score.WIKI[0], arm, 1.08)[q], "UNCLEAR")
            good = {"api": "UNCHANGED", "into": "NO COST", "plain": "NO LOSS"}[arm]
            self.assertEqual(self.noisy("random", arm, 1.3)[q], good)
        # but a guard slower beyond its widened interval does
        slow = {("small-32", "api", w): 1.4 for w in ("first", "later")}
        self.assertEqual(self.noisy("small-32", "api", 1.08, slow)["decode_parallel"], "SLOWER")

    def test_later_calls(self):
        for x, want in ((0.9, "MATERIAL"), (0.985, "SMALL"), (1.05, "SLOWER")):
            self.assertEqual(classes(on(score.WIKI, "into", x))["later calls"], want)
        one = on(score.WIKI[:1], "into", 0.8)
        self.assertEqual(classes(one)["later calls"], "NOT ESTABLISHED")
        self.assertEqual(classes(one | on(score.WIKI[1:], "into", 0.985))["later calls"], "SMALL")

    def test_first_call(self):
        for cell in [*score.WIKI, *score.GUARDS, score.FEW[0], score.FEW[2]]:
            self.assertEqual(classes({(cell, "into", "first"): 1.05})["first call"], "SLOWER")
        self.assertEqual(classes(on(score.WIKI[1:], "once", 1.05))["first call"], "SLOWER")

    def test_sequences(self):
        self.assertEqual(
            classes(on(score.ORDERS, "into", 0.9, "first"))["files in sequence"], "HOLDS"
        )
        self.assertEqual(
            classes(on(score.ORDERS[:2], "into", 0.9, "first"))["files in sequence"],
            "NOT ESTABLISHED",
        )
        self.assertEqual(
            classes(on(score.ORDERS[2:], "into", 1.1, "first"))["files in sequence"], "SLOWER"
        )

    def test_small_outputs(self):
        for cell in [*score.GUARDS, "text, 4 threads"]:
            self.assertEqual(
                classes({(cell, "into", "later"): 1.1})["small outputs"], "NOT RESOLVED"
            )
        self.assertEqual(classes(on(score.GUARDS, "bare", 1.2))["small outputs"], "RESOLVED")

    def test_unclear_needs_width(self):
        data = rows()
        for r in data:
            if r["cell"] == "text" and r["arm"] == "into":
                for c in r["calls"]:
                    c["call_ms"] *= 1.15 if r["round"] % 2 else 0.9
        self.assertEqual(
            {q: c for q, c, _ in score.classify(score.group(data))}["small outputs"], "UNCLEAR"
        )

    def test_fallbacks(self):
        for cell in (score.FEW[0], score.FEW[2], *score.WIKI, *score.GUARDS):
            for when in ("first", "later"):
                self.assertEqual(classes({(cell, "plain", when): 1.1})["fallbacks"], "SLOWER")
        for cell in (score.FEW[0], score.FEW[2]):
            self.assertEqual(classes({(cell, "into", "later"): 1.1})["fallbacks"], "SLOWER")
        self.assertEqual(classes({(score.FEW[1], "into", "first"): 1.1})["fallbacks"], "SLOWER")
        for cell in (score.FEW[1], *score.ORDERS):
            self.assertEqual(classes({(cell, "plain", "first"): 1.1})["fallbacks"], "SLOWER")

    def test_memory(self):
        self.assertEqual(classes(rss={("mixed", "into"): 1.05})["peak RSS"], "HIGHER")
        self.assertEqual(classes(rss={("mixed", "into"): 1.015})["peak RSS"], "WITHIN 2% OR 8 MiB")


class Void(unittest.TestCase):
    def check(self, edit, says: str, i9: bool = True):
        data = copy.deepcopy(rows())
        edit(data)
        bad = score.faults(data, EXPECT, i9)
        self.assertTrue(any(says in b for b in bad), bad[:3])

    def pick(self, data, cell, arm):
        return next(r for r in data if (r["cell"], r["arm"]) == (cell, arm))

    def test_sound_rows_pass(self):
        self.assertEqual(score.faults(rows(), EXPECT, True), [])

    def test_judge_end_to_end(self):
        with tempfile.TemporaryDirectory() as t:
            data, want = Path(t, "rows"), Path(t, "want")
            want.write_text(json.dumps(EXPECT))
            for edit, code, says in (
                (lambda d: d, 0, "decode_parallel: UNCHANGED"),
                (lambda d: [r for r in d if r["round"] < 12], 1, "differ from the plan"),
            ):
                data.write_text("\n".join(map(json.dumps, edit(rows()))))
                p = subprocess.run(
                    [sys.executable, "-B", score.__file__, "judge", data, want],
                    capture_output=True,
                    text=True,
                )
                self.assertEqual((p.returncode, says in p.stdout), (code, True), p.stderr)

    def test_each(self):
        p = self.pick
        self.check(lambda d: d.clear(), "no rows")
        self.check(lambda d: p(d, "text", "api")["calls"][0].update(hash="x"), "libbzip2")
        self.check(lambda d: p(d, "text", "into")["calls"][0].update(direct=0), "general route")
        self.check(
            lambda d: p(d, "text, 4 threads", "into")["calls"][0].update(direct=1), "direct route"
        )
        for lap in (0, 2):
            self.check(lambda d: p(d, "text", "once")["calls"][lap].update(grows=1), "grew")
        self.check(lambda d: p(d, "text, 4 threads", "into")["calls"][2].update(grows=1), "grew")
        self.check(lambda d: p(d, "text", "bare")["calls"][2].update(warm=3), "decoders kept")
        self.check(lambda d: p(d, "text", "into")["calls"][2].update(warm=0), "decoders kept")
        self.check(lambda d: p(d, "text", "into").update(route="direct"), "route direct")
        self.check(lambda d: p(d, "text", "into").update(workers=9), "9 threads")
        self.check(lambda d: p(d, "text", "0.5.35").update(admitted=0), "admits 0")
        self.check(lambda d: d.pop(), "incomplete")
        self.check(lambda d: d.append(d[0]), "two rows")


class Plan(unittest.TestCase):
    def test_every_cell_has_the_scorers_arms(self):
        cells = run.plan("i9", Path("c"))
        self.assertEqual({k: v[0] for k, v in cells.items()}, score.WANT)

    def test_each_pair_of_arms_is_balanced(self):
        for arms in {tuple(v) for v in score.WANT.values()}:
            for a in arms:
                for b in arms:
                    if a != b:
                        n = sum(
                            o.index(a) < o.index(b)
                            for o in (run.order(list(arms), r) for r in range(12))
                        )
                        self.assertEqual(n, 6, (a, b))


if __name__ == "__main__":
    unittest.main()
