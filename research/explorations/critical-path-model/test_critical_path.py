#!/usr/bin/env python3
"""The replay, the prices and the scorer: no build, no clock."""
import json
import random
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE / "i9")]
import critical_path as measure  # noqa: E402
import predict as P  # noqa: E402
import score  # noqa: E402
from replay import ENGINES, Block, direct, pool, stream, topology  # noqa: E402

MB = 1 << 20


def even(n, scan=0.0, plan=1.0, finish=1.0, consume=0.0, out=MB):
    return [Block(scan, plan, finish, consume, out) for _ in range(n)]


class Replay(unittest.TestCase):
    def test_area_is_whole(self):
        """Every thread's working and waiting time adds to the time it was there"""
        rng = random.Random(1)
        for name, engine in ENGINES.items():
            b = [Block(*(rng.uniform(0, 2) for _ in range(4)), rng.choice((100, MB, 3 * MB))) for _ in range(150)]
            r = engine(b, 5)
            self.assertAlmostEqual(sum(r.busy.values()), sum(x.scan + x.plan + x.finish + (x.consume if name != "direct" else 0) for x in b), places=6)
            self.assertLessEqual(sum(r.busy.values()) + sum(r.idle.values()), r.threads * r.wall + 1e-6)
            self.assertGreaterEqual(r.wall * r.threads, sum(r.busy.values()))

    def test_one_worker_is_the_sum(self):
        self.assertAlmostEqual(direct(even(20), 1).wall, 40)
        self.assertAlmostEqual(stream(even(20), 1).wall, 40)

    def test_workers_share_even_blocks(self):
        self.assertAlmostEqual(direct(even(100), 10).wall, 20)
        self.assertAlmostEqual(pool(even(100), 9).wall, 20)

    def test_the_scanner_binds(self):
        r = stream(even(200, scan=1.0), 6)
        self.assertAlmostEqual(r.wall, 202, delta=1)
        faster = stream(even(200, scan=1.0, plan=0.5), 6)
        self.assertLess(r.wall - faster.wall, 1)  # 100 ms less worker time, and the reader gains half a ms
        self.assertGreater(r.idle["worker", "no block scanned"], 500)

    def test_a_slow_block_holds_up_the_window(self):
        b = even(200)
        b[100] = Block(0, 50, 0, 0, MB)
        r = direct(b, 10)
        self.assertGreater(r.wall, 40 + 50 / 10 + 20)
        self.assertGreater(r.idle["worker", "window"], 200)

    def test_unread_output_stops_the_stream(self):
        r = stream(even(60, scan=0.01, plan=0.1, finish=0.0, consume=5.0, out=4 * MB), 4)
        self.assertGreater(r.idle["worker", "unread output"] + r.idle["scanner", "window"], 0)
        self.assertAlmostEqual(r.wall, 300, delta=1)

    def test_topology(self):
        """What `topo` printed of 0.5.42 on ten two-thread cores (README.md)"""
        want = {"stream": [("stream", n) for n in (1, 2, 4, 6, 8)], "memory": [("stream", 1), ("pool", 2), ("stream", 4), ("pool", 9), ("pool", 9)],
                "whole": [("stream", 1), ("stream", 2), ("stream", 4), ("direct", 10), ("direct", 10)]}
        for c, w in want.items():
            self.assertEqual([topology(c, t) for t in P.THREADS], w)


class Prices(unittest.TestCase):
    def test_contention_is_the_calibration_where_it_was_taken(self):
        for e, n in P.CALIBRATED_AT.items():
            self.assertEqual(P.contention("chase_or_walk", e, n, 1.0), 1)
            self.assertAlmostEqual(P.contention("chase_or_walk", e, 1, 1.0), P.SOLO["chase_or_walk"])

    def test_the_old_rule_is_the_published_one(self):
        for c in P.VALIDATION["cells"]:
            if c["mode"] in P.CONTRACTS:
                self.assertAlmostEqual(P.old_rule(c["mode"], c["file"]), c["wall_ms"], delta=0.02 * c["wall_ms"] / 100 + 0.01)

    def test_the_fit_returns_the_known_walls(self):
        f = P.fit()
        p, walls = P.central(f), P.known()
        for c in P.CONTRACTS:
            # (the wall jumps where a dearer block changes who runs what, so no price need land on it)
            self.assertAlmostEqual(P.predict(c, 10, "c02", p)["wall_ms"], walls[c, "c02"], delta=0.5)
            mean = sum(P.predict(c, 10, x, p)["wall_ms"] - walls[c, x] for x in ("x4", "c05"))
            self.assertAlmostEqual(mean, 0, places=6)

    def test_refused(self):
        n = lambda f: sum(map(P.is_refused, P.rows(f)))  # noqa: E731
        self.assertEqual([n(f) for f in ("x4", "c05", "c02", "c00", "c03", "c04")], [0, 0, 11, 19, 2, 0])
        # 29% of a full block is more than the 256,000 rows no percentage lifts
        self.assertEqual(sum(P.is_refused(r, 29) for r in P.rows("c00")), 3)

    def test_the_recipe_can_be_called(self):
        """`just` knows only the files the Justfile imports"""
        self.assertIn('import ".just/critical-path-i9.just"', (HERE.parents[2] / "Justfile").read_text().splitlines())

    def test_the_patch_moves_every_copy_of_the_limit(self):
        """`src/open.rs` holds it, `src/joined/dense.rs` repeats it, `src/placed/contiguous.rs` sizes by it"""
        patch = (HERE / "held.patch").read_text().split("diff --git ")
        moved = {d.split()[0].removeprefix("a/") for d in patch if "+" in d and "held().limit" in d}
        self.assertEqual(moved, {"src/open.rs", "src/joined/dense.rs", "src/placed/contiguous.rs"})

    def test_frozen_names_its_code(self):
        frozen = json.loads((HERE / "frozen.json").read_text())
        self.assertEqual(frozen["code"], {x: P.hashlib.sha256((HERE / x).read_bytes()).hexdigest() for x in frozen["code"]})
        self.assertEqual({(c["file"], c["contract"], c["threads"]) for c in frozen["cells"]}, {(f, c, t) for f in ("x4", *P.HELD) for c in P.CONTRACTS for t in P.THREADS})
        for c in frozen["cells"]:
            self.assertTrue(c["interval_90"][0] <= c["wall_ms"] <= c["interval_90"][1], c)


class Account(unittest.TestCase):
    def test_roles_and_states(self):
        at = lambda ms: f"{1 + ms / 1000:.9f}"  # noqa: E731
        lines = [f" cp_driver  10  {at(-5)}: PERF_RECORD_SWITCH IN", f" cp_driver  10  {at(0)}: PERF_RECORD_FORK(10:11):(10:10)", f" cp_driver  10  {at(0)}: PERF_RECORD_FORK(10:12):(10:10)",
                 f" mibz2-scan  12  {at(1)}: PERF_RECORD_SWITCH IN", f" mibz2-0  11  {at(2)}: PERF_RECORD_SWITCH IN", f" cp_driver  10  {at(2)}: PERF_RECORD_SWITCH OUT",
                 f" mibz2-0  11  {at(5)}: PERF_RECORD_SWITCH OUT preempt", f" mibz2-0  11  {at(6)}: PERF_RECORD_SWITCH IN", f" mibz2-scan  12  {at(8)}: PERF_RECORD_SWITCH OUT",
                 f" mibz2-0  11  {at(9)}: PERF_RECORD_SWITCH OUT", f" cp_driver  10  {at(9)}: PERF_RECORD_SWITCH IN", f" cp_driver  10  {at(20)}: PERF_RECORD_SWITCH OUT"]
        got, = measure.account(lines, [(10**9, 10**9 + 10**7)])
        r = got["roles"]
        for who, on, off, able in (("caller", 3, 7, 0), ("worker", 6, 0, 3), ("scanner", 7, 0, 1)):
            self.assertAlmostEqual(r[who].get("on", 0), on, places=5)
            self.assertAlmostEqual(r[who].get("off", 0), off, places=5)
            self.assertAlmostEqual(r[who].get("able", 0), able, places=5)
        self.assertAlmostEqual(got["head"], 2, places=5)
        self.assertAlmostEqual(got["tail"], 1, places=5)


def run(frozen, by, change, other=None, noise=0.0):
    """Rows of a run whose every wall is `by` times the prediction and every change `change` times, or what `other`
    gives for its place in the list, with `noise` ms of spread from round to round"""
    moved = lambda i, c, r: (other or {}).get(i, change * c["delta_ms"]) + noise * (r - 3.5) / 2.3  # noqa: E731
    rows = [{"part": "walls", "round": r, **{k: c[k] for k in ("file", "contract", "threads")}, "ms": [by * c["wall_ms"]] * 3} for r in range(3) for c in frozen["cells"]]
    rows += [{"part": "interventions", "round": r, **{k: c[k] for k in ("id", "contract", "threads", "file")}, "base": [100.0] * 3, "changed": [100 + moved(i, c, r)] * 3} for r in range(8) for i, c in enumerate(frozen["interventions"])]
    return rows + [{"part": "copies", "round": r, "copies": c["copies"], "processes": [{"stat": {"user_time": str(c["user_ratio"]), "cycles:u": "1", "instructions:u": "1"}}]} for r in range(3) for c in frozen["copies"]]


class Scoring(unittest.TestCase):
    def setUp(self):
        self.frozen = json.loads((HERE / "frozen.json").read_text())

    def test_verdicts(self):
        for by, change, want in ((1.0, 1.0, "PASS"), (1.02, 1.0, "PASS"), (1.06, 1.0, "PARTIAL"), (1.0, 0.0, "PARTIAL"), (0.7, 1.0, "FAIL")):
            s = score.score(run(self.frozen, by, change), self.frozen)
            self.assertEqual(s["verdict"], want, (by, change))
            self.assertTrue(score.report(s).startswith(f"v0.5.42: {want}"))

    def test_one_change_that_does_nothing_is_no_pass(self):
        """Nor added work that costs its even share where the prediction is that it costs nothing"""
        seen = 0
        for i, c in enumerate(self.frozen["interventions"]):
            if min(map(abs, c["interval_90"])) > score.FLOOR:
                wrong = 0.0
            elif c["added_ms"]:
                wrong = c["added_ms"] / 8
            else:
                continue
            seen += 1
            for noise in (0.0, 0.5, 1.5):
                s = score.score(run(self.frozen, 1.0, 1.0, {i: wrong}, noise), self.frozen)
                self.assertEqual((s["verdict"], [x["agrees"] for x in s["interventions"]].count(False)), ("PARTIAL", 1), (c, noise))
        self.assertEqual(seen, 13)
        self.assertEqual(score.score(run(self.frozen, 1.0, 1.0, noise=1.5), self.frozen)["verdict"], "PASS")

    def test_layouts_are_counted_once(self):
        s = score.score(run(self.frozen, 1.0, 1.0), self.frozen)
        self.assertEqual((s["held_out"]["cells"], s["held_out_layouts"]["cells"]), (36, 21))
        self.assertEqual({k: v["cells"] for k, v in s["held_out_apart"].items()}, {"c00": 12, "c03 and c04": 24})

    def test_errors_carry_their_sign(self):
        self.assertEqual(score.errors([(90, 100), (95, 100)])["too_fast"], 2)
        self.assertAlmostEqual(score.errors([(90, 100), (110, 100)])["bias_pct"], 0)


if __name__ == "__main__":
    unittest.main()
