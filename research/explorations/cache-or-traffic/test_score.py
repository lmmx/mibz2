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


def rows(by_miss=0.0, by_traffic=0.0, other=0.0, noise=0.003, ring=0.0, holder=0.3, pollutes=0.0, decode_miss=6.0, decode_traffic=18.0, refetch=0.0, sees=0.9, per_file=None, rounds=8):
    """A machine where a million added misses cost `by_miss`, and a GB/s of others' traffic `by_traffic`, of the time alone. The decode adds `decode_miss`
    million misses and `decode_traffic` GB/s, and `other`, which neither explains. Holders fetch back `refetch` GB/s a MiB while the decode
    runs, and not before. The measured decode's own added misses are traffic too, and cost nothing as such."""
    rng, out = random.Random(5), []
    for r in range(rounds):
        out.append({"round": r, "arm": "cover", "probe": {"ms": 200, "reads": 6.4e9, "writes": 0, "l3_hit": 0, "l3_miss": 0, "beside_miss": sees * 1e8}})
        for f in PLAN["files"]:
            m, t = (per_file or {}).get(f, (by_miss, by_traffic))
            for a, how in PLAN["arms"].items():
                hold, move = (how["dose"] if how["kind"] == k else 0 for k in ("hold", "move"))
                miss = {"decode": decode_miss}.get(how["kind"], hold * 0.5 + move * pollutes)
                extra = {"decode": decode_traffic}.get(how["kind"], move + (holder if hold else 0))
                back = refetch * hold
                extra += back
                up = m * miss + t * extra + (other if how["kind"] == "decode" else ring if hold else 0)
                cpu = 800 * (1 + up) * (1 + rng.gauss(0, noise))
                ms = cpu / 5
                call = {"ms": ms, "cpu": cpu, "route": PLAN["route"], "hash": "x", "reads": (8 + extra + miss * 0.4) * ms * 7e5, "writes": (8 + extra + miss * 0.4) * ms * 3e5, "l3_hit": 1, "l3_miss": (4 + miss) * 1e6,
                        "beside_miss": sees * (back if hold else extra) * ms * 1e6 / 64}
                out.append({"round": r, "arm": a, "file": f, "probe": {"ms": 200, "reads": (0.2 + extra - back) * 200 * 7e5, "writes": (0.2 + extra - back) * 200 * 3e5, "l3_hit": 0, "l3_miss": 0, "beside_miss": 0}, "calls": [dict(call) for _ in range(PLAN["calls"])],
                            "beside_alive": how["kind"] is not None, "beside_busy": 4.9 if how["kind"] else 0.0, "beside_route": PLAN["route"] if how["kind"] == "decode" else None})
    return out


class Verdicts(unittest.TestCase):
    def verdict(self, **kw):
        s = score.score(rows(**kw))
        score.report(s)
        return s["verdict"]

    def test_cache(self):
        self.assertEqual(self.verdict(by_miss=0.025), "CACHE SPACE")

    def test_traffic(self):
        self.assertEqual(self.verdict(by_traffic=0.008), "TRAFFIC")

    def test_either_when_their_costs_do_not_add(self):
        made = rows(by_miss=0.025)
        for r in made:
            if r["arm"].startswith("move"):
                for c in r["calls"]:
                    c["cpu"] *= 1 + 0.15 * min(1, PLAN["arms"][r["arm"]]["dose"] / 18)
        self.assertEqual(score.score(made)["verdict"], "EITHER IS ENOUGH")

    def test_neither(self):
        self.assertEqual(self.verdict(other=0.15), "NEITHER ALONE")

    def test_halves_are_not_told_apart(self):
        self.assertEqual(self.verdict(by_miss=0.0125, by_traffic=0.0042), "NOT TOLD APART")

    def test_not_reproduced(self):
        self.assertEqual(self.verdict(by_miss=0.005), "NOT REPRODUCED")

    def test_noise_cannot_decide(self):
        self.assertIn(self.verdict(by_miss=0.018, by_traffic=0.002, noise=0.03).split("(")[0].strip(), ("NOT TOLD APART", "THE FILES DISAGREE", "NOT SEPARATED: cache"))

    def test_a_holder_that_moves_memory_is_not_separated(self):
        self.assertEqual(self.verdict(by_miss=0.025, holder=5), "NOT SEPARATED: cache")

    def test_a_holder_that_costs_without_space_is_not_separated(self):
        self.assertEqual(self.verdict(by_miss=0.02, ring=0.08), "NOT SEPARATED: cache")

    def test_a_holder_that_fetches_its_cache_back_is_not_separated(self):
        # (only traffic costs anything here, and the holders become traffic once the decode competes with them)
        self.assertEqual(self.verdict(by_traffic=0.008, refetch=1.5), "NOT SEPARATED: cache")

    def test_the_refetch_is_found_when_the_count_sees_half_of_it(self):
        self.assertEqual(self.verdict(by_traffic=0.008, refetch=1.5, sees=0.55), "NOT SEPARATED: cache")

    def test_a_leak_under_the_limit_is_not_credited(self):
        self.assertEqual(self.verdict(by_miss=0.0125, ring=0.025, other=0.04), "NOT TOLD APART")
        self.assertNotIn("TRAFFIC", self.verdict(by_miss=0.0125, by_traffic=0.0047, pollutes=0.09))
        self.assertEqual(self.verdict(by_miss=0.025, refetch=0.1), "CACHE SPACE")

    def test_a_mover_that_takes_cache_is_not_separated(self):
        self.assertEqual(self.verdict(by_miss=0.025, pollutes=0.3), "NOT SEPARATED: traffic")

    def test_doses_that_fall_short_are_not_separated(self):
        self.assertEqual(self.verdict(by_miss=0.02, decode_miss=9), "NOT SEPARATED: cache")
        self.assertEqual(self.verdict(by_miss=0.025, decode_traffic=40), "NOT SEPARATED: traffic")

    def test_files_that_disagree_say_so(self):
        self.assertIn("THE FILES DISAGREE", self.verdict(per_file={"x4": (0.025, 0), "c04": (0, 0.008)}))

    def test_void(self):
        def broken(change):
            made = rows(by_miss=0.025)
            change(made, next(r for r in made if r["arm"] == "decode"))
            with self.assertRaisesRegex(SystemExit, "VOID"):
                score.score(made)
        broken(lambda rs, r: r.update(beside_alive=False))
        broken(lambda rs, r: r.update(beside_busy=3.0))
        broken(lambda rs, r: r.update(beside_route="stream"))
        broken(lambda rs, r: r["calls"][0].update(route="stream"))
        broken(lambda rs, r: r["calls"][1].update(l3_miss=None))
        broken(lambda rs, r: r["probe"].update(reads=None))
        broken(lambda rs, r: r["calls"].pop())
        broken(lambda rs, r: rs.remove(r))
        broken(lambda rs, r: rs.append(r))
        broken(lambda rs, r: rs.remove(next(x for x in rs if x["arm"] == "cover")))
        broken(lambda rs, r: [x["probe"].update(beside_miss=1e7) for x in rs if x["arm"] == "cover"])


if __name__ == "__main__":
    unittest.main()
