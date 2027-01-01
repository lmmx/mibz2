#!/usr/bin/env python3
"""The fit and the scorer: no build, no clock. Every row here is made, so what the verdict must be is known."""
import random
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE)]
import score  # noqa: E402
import transfer as T  # noqa: E402

KEYS = ("bits", "syms", "records", "n", "m", "strips", "quads", "out")
EVERY = (*T.PLAN["known"], *T.PLAN["held_out"], *T.PLAN["apart"])


def blocks(seed: int) -> dict[str, list[dict]]:
    """Ten files of a few dozen blocks, of differing density, some turned away by the open kernel"""
    rng, got = random.Random(seed), {}
    for f in EVERY:
        dense, bad = rng.uniform(0.8, 1.2), rng.choice((0, 2, 5))
        got[f] = [{"bits": int(5e6 * dense), "syms": int(1.4e5 * dense), "records": int(1e5 * dense), "n": 900000, "m": int((700000 if i < bad else 160000) * dense),
                   "strips": int(2500 * dense), "quads": 80, "out": 900000} for i in range(40)]
    return got


def rows(blocks_, law, wall=lambda f, c, t, cpu: cpu / min(t, 9), noise=0.0) -> list[dict]:
    rng, got = random.Random(5), []
    for r in range(6):
        for contract, threads in T.CELLS:
            for f in (*EVERY, "anchor"):
                name = "x4" if f == "anchor" else f
                x = T.features(contract, threads, blocks_[name])
                cpu = [law(name, threads, x) * (1 + rng.uniform(-noise, noise)) for _ in range(3)]
                got.append({"part": "anchor" if f == "anchor" else "time", "round": r, "file": name, "contract": contract, "threads": threads,
                            "cpu": cpu, "ms": [wall(name, contract, threads, x) for x in cpu]})
    return got


def scored(law, **k) -> dict:
    b = blocks(1)
    got = rows(b, law, **k)
    known = [r for r in got if r["part"] == "time" and r["file"] in T.PLAN["known"]]
    return score.score(got, b, score.predictions(known, b))


def honest(f, t, x):
    return (1 + 0.03 * t) * x["priced_ms"] + 2.5 * x["refused"]


class Features(unittest.TestCase):
    def test_priced_is_the_published_account(self):
        """The calibration files' own counts at the published prices give their published processor time (x4 is four x1)"""
        for contract, threads, copies in (("one", 1, 1), ("stream", 10, 4), ("memory", 10, 4), ("whole", 10, 4)):
            got = T.features(contract, threads, T.P.rows("x1") * copies)["priced_ms"]
            self.assertAlmostEqual(got / T.P.CALIBRATION["modes"][contract]["cpu_ms"], 1, delta=0.01)


class Fit(unittest.TestCase):
    def test_recovers_what_made_the_rows(self):
        xs = [{"priced_ms": p, "refused": r} for p, r in ((100, 0), (210, 4), (330, 1), (90, 6))]
        a, b = T.fit([(x, 1.2 * x["priced_ms"] + 3 * x["refused"]) for x in xs], True)
        self.assertAlmostEqual(a, 1.2)
        self.assertAlmostEqual(b, 3)

    def test_no_refused_block_leaves_one_price(self):
        self.assertEqual(T.fit([({"priced_ms": 100, "refused": 0}, 130)], True), (1.3, 0.0))

    def test_left_out_never_sees_its_file(self):
        xs = {f: {"priced_ms": 100.0 + i, "refused": i} for i, f in enumerate("abcd")}
        cpu = {f: x["priced_ms"] for f, x in xs.items()}
        before = T.left_out(xs, cpu, True)["a"]
        self.assertAlmostEqual(T.left_out(xs, cpu | {"a": 999.0}, True)["a"], before)


class Verdict(unittest.TestCase):
    def test_transfers_when_it_does(self):
        s = scored(honest, noise=0.01)
        self.assertEqual(s["verdict"], "TRANSFERS", s["failed"])

    def test_fails_on_one_known_file(self):
        s = scored(lambda f, t, x: honest(f, t, x) * (1.2 if f == "c03" and t == 10 else 1))
        self.assertEqual({x.split()[1] for x in s["failed"]}, {"10"})

    def test_fails_on_one_held_out_file(self):
        s = scored(lambda f, t, x: honest(f, t, x) * (1.08 if f == "c07" else 1))
        self.assertEqual(len(s["failed"]), len(T.CELLS) - len(T.APART))

    def test_one_worker_contracts_are_never_in_the_verdict(self):
        b = blocks(1)
        bad = lambda r: 1.3 if (r["contract"], r["threads"]) in T.APART and r["file"] == "x4" else 1  # noqa: E731
        got = [r | {"cpu": [bad(r) * x for x in r["cpu"]]} for r in rows(b, honest)]
        s = score.score(got, b, score.predictions([r for r in got if r["part"] == "time" and r["file"] in T.PLAN["known"]], b))
        self.assertEqual((s["verdict"], s["failed"]), ("TRANSFERS", []))
        self.assertEqual({(c["contract"], c["threads"]) for c in s["cells"] if c["outcome"] != "TRANSFERS"}, T.APART)

    def test_text_is_never_in_the_verdict(self):
        s = scored(lambda f, t, x: honest(f, t, x) * (3 if f == "text8" else 1))
        self.assertEqual(s["verdict"], "TRANSFERS")
        self.assertLess(s["cells"][0]["files"]["text8"]["error_pct"], -60)

    def test_drift_is_shown(self):
        b = blocks(1)
        got = rows(b, honest)
        for r in got:
            if r["part"] == "anchor":
                r["cpu"] = [1.05 * x for x in r["cpu"]]
        s = score.score(got, b, score.predictions([r for r in got if r["part"] == "time" and r["file"] in T.PLAN["known"]], b))
        self.assertAlmostEqual(s["cells"][0]["anchor_drift_pct"], 5)
        self.assertEqual((s["verdict"], len(s["undecided"])), ("UNDECIDED", len(T.CELLS) - len(T.APART)))

    def drifted(self, held: float, drift: float) -> dict:
        b = blocks(1)
        got = rows(b, lambda f, t, x: honest(f, t, x) * (held if f in T.PLAN["held_out"] else 1))
        for r in got:
            if r["part"] == "anchor":
                r["cpu"] = [drift * x for x in r["cpu"]]
        return score.score(got, b, score.predictions([r for r in got if r["part"] == "time" and r["file"] in T.PLAN["known"]], b))

    def test_drift_excuses_no_more_than_itself(self):
        self.assertEqual(self.drifted(1.2, 1.021)["verdict"], "DOES NOT TRANSFER")
        self.assertEqual(self.drifted(1.04, 1.04)["verdict"], "UNDECIDED")

    def test_drift_does_not_excuse_the_known_files(self):
        b = blocks(1)
        got = rows(b, lambda f, t, x: honest(f, t, x) * (1.2 if f == "c03" else 1))
        for r in got:
            if r["part"] == "anchor":
                r["cpu"] = [1.05 * x for x in r["cpu"]]
        s = score.score(got, b, score.predictions([r for r in got if r["part"] == "time" and r["file"] in T.PLAN["known"]], b))
        self.assertEqual(s["verdict"], "DOES NOT TRANSFER")

    def test_a_held_out_file_cannot_be_fitted(self):
        b = blocks(1)
        with self.assertRaises(ValueError):
            score.predictions(rows(b, honest), b)


class Divided(unittest.TestCase):
    def rounds(self, cpu, ms):
        return {r: {"cpu": [cpu * (1 + 0.002 * r)], "ms": [ms * (1 + 0.002 * r)]} for r in range(6)}

    def test_says_which_and_which_way(self):
        for cpu, ms, which in ((750, 75, "more processor time"), (500, 50, "less processor time"), (600, 75, "fewer processors busy"), (600, 50, "more processors busy"),
                               (605, 60.5, "within 3%"), (720, 63, "opposed"), (540, 75, "opposed")):
            self.assertEqual(score.divided(600, 60, self.rounds(cpu, ms))["which"], which)

    def test_the_two_multiply_to_the_whole(self):
        o = score.divided(600, 60, self.rounds(700, 80))
        self.assertAlmostEqual((1 + o["cpu_pct"] / 100) * (1 + o["busy_pct"] / 100), 1 + o["wall_pct"] / 100)


class Order(unittest.TestCase):
    def setUp(self):
        self.b = blocks(1)
        got = rows(self.b, honest)
        self.known = [r | {"t": i} for i, r in enumerate(r for r in got if r["part"] == "time" and r["file"] in T.PLAN["known"])]
        self.later = [r | {"t": 10**9 + i} for i, r in enumerate(r for r in got if r["part"] != "time" or r["file"] not in T.PLAN["known"])]
        self.frozen = score.predictions(self.known, self.b) | {"written_at_monotonic_ns": 10**8}

    def test_passes_as_run(self):
        score.verify(self.known + self.later, self.b, self.frozen)

    def test_written_late_is_void(self):
        with self.assertRaises(SystemExit):
            score.verify(self.known + self.later, self.b, self.frozen | {"written_at_monotonic_ns": 2 * 10**9})

    def test_changed_is_void(self):
        self.frozen["cells"]["whole 10"]["path"]["c01"] += 1
        with self.assertRaises(SystemExit):
            score.verify(self.known + self.later, self.b, self.frozen)


if __name__ == "__main__":
    unittest.main()
