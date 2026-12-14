"""The frozen scorer on synthetic rows: verdicts, the input-size readout and VOID checks.

    python3 -m unittest research/composition-probes/pool-vs-shipped-decode-parallel/test_recipe.py
"""

import random
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import physical as P  # noqa: E402

CORPUS = {  # corpus: (decoded bytes, blocks, sha256)
    P.WIKIDATA: (P.DECODED_BYTES, 1724, "a" * 64),
    P.WIKIDATA_X1: (P.X1_DECODED_BYTES, 431, "b" * 64),
    "text": (1000, 3, "c" * 64),
    "runs": (1000, 2, "d" * 64),
    "records": (1000, 4, "e" * 64),
}


def prov(rounds=P.ROUNDS):
    return {
        "rounds": rounds,
        "threads": {a: P.ARM_SPEC[a][4] for a in P.ARMS},
        "reference": {c: {"out": o, "sha256": h} for c, (o, _, h) in CORPUS.items()},
        "binaries": {"real-pin": {"sha256": "1"}, "real-shipped": {"sha256": "2"}},
        "imc": {"ok": True},
    }


def path_of(arm):
    child_arm, threads = P.ARM_SPEC[arm][1], P.ARM_SPEC[arm][4]
    if child_arm == "PV":
        return f"decode_pooled({threads} threads: {max(threads - 1, 1)} workers + delivering thread)"
    if child_arm == "DP":
        return f"decode_parallel({threads} threads)"
    return "stream"


def rows(effect=None, rss=None, fallback=None, rounds=P.ROUNDS):
    """Synthetic rows: `effect` maps an arm to its wall factor, `rss` to its timed peak factor;
    `fallback` names a (round, arm) whose pool candidates are not exactly the blocks."""
    rng = random.Random(1)
    out = []
    for r in range(rounds):
        base = 0.15 * (1 + rng.uniform(-0.01, 0.01))
        for pos, a in enumerate(P.ARMS):
            _, child_arm, build, corpus, threads = P.ARM_SPEC[a]
            o, blocks, sha = CORPUS[corpus]
            f = (effect or {}).get(a, 1.0)
            exact = fallback != (r, a)
            child = {
                "termination": "success",
                "build": build,
                "hash": sha,
                "out": o,
                "wall": base * f * (1 + rng.uniform(-0.002, 0.002)),
                "timed_hwm_kib": int(900_000 * (rss or {}).get(a, 1.0)),
                "threads": threads,
                "window": 4 * threads,
                "lazy": False,
                "service": False,
                "pipelined": False,
                "blocks": blocks,
                "candidates": blocks if exact else blocks + 1,
                "candidates_exact": exact,
                "timed_path": path_of(a),
                "copied_bytes": o if child_arm == "R" else 0,
            }
            out.append(
                {
                    "round": r,
                    "position": pos,
                    "arm": a,
                    "temp_c_before": 40.0,
                    "rc": 0,
                    "timed_out": False,
                    "user_s": 1.0 * f,
                    "sys_s": 0.1,
                    "maxrss_kib": 1_000_000,
                    "imc": {
                        e: {"bytes": 2e9, "unit": "", "enabled_pct": 100.0} for e in P.IMC_EVENTS
                    },
                    "clock": {"cycles": 4.9, "ref-cycles": 3.7},
                    "imc_idle": {"seconds": 0.25, "rate_bps": 1e6},
                    "child": child,
                }
            )
    return out


def faster(arms, f):
    return {a: f for a in arms}


POOL = [a for a in P.ARMS if P.ARM_SPEC[a][1] == "PV"]


class Scorer(unittest.TestCase):
    def outcome(self, **kw):
        return P.score(rows(**kw), prov(), smoke=False)

    def test_pool_faster_everywhere_advances_all_sizes(self):
        res = self.outcome(effect=faster(POOL, 0.86))
        self.assertEqual(res["problems"], [])
        self.assertEqual(res["summary"]["verdict"], "ADVANCE")
        self.assertEqual(res["summary"]["size_readout"], "ALL-SIZES")
        self.assertTrue(res["outcome"].startswith("VALID: ADVANCE, ALL-SIZES;"))

    def test_x1_loss_scopes_the_port_not_the_verdict(self):
        eff = faster(POOL, 0.86) | {"PV10-x1": 1.14}
        res = self.outcome(effect=eff)
        self.assertEqual(res["summary"]["verdict"], "ADVANCE")
        self.assertEqual(res["summary"]["size_readout"], "ABOVE-X1")

    def test_primary_loss_stops(self):
        res = self.outcome(effect=faster(POOL, 0.9) | {"PV10": 1.05})
        self.assertEqual(res["summary"]["verdict"], "STOP")

    def test_loss_at_another_thread_count_stops(self):
        res = self.outcome(effect=faster(POOL, 0.9) | {"PV20": 1.05})
        self.assertEqual(res["summary"]["verdict"], "STOP")

    def test_text_loss_stops_and_secondary_within_five_percent_advances(self):
        self.assertEqual(
            self.outcome(effect=faster(POOL, 0.9) | {"PV10-text": 1.03})["summary"]["verdict"],
            "STOP",
        )
        self.assertEqual(
            self.outcome(effect=faster(POOL, 0.9) | {"PV10-runs": 1.04})["summary"]["verdict"],
            "ADVANCE",
        )

    def test_secondary_between_five_and_ten_percent_is_unresolved(self):
        res = self.outcome(effect=faster(POOL, 0.9) | {"PV10-records": 1.07})
        self.assertEqual(res["summary"]["verdict"], "UNRESOLVED")

    def test_tie_is_unresolved(self):
        self.assertEqual(self.outcome()["summary"]["verdict"], "UNRESOLVED")

    def test_rss_growth_is_weighed_not_gated(self):
        res = self.outcome(effect=faster(POOL, 0.98), rss={"PV10": 1.2})
        self.assertEqual(res["summary"]["verdict"], "ADVANCE")
        self.assertFalse(res["summary"]["rss_rule4_by_rule"])
        self.assertIn("rule 4 by rule no: weigh", res["outcome"])

    def test_pool_fallback_on_wikidata_voids(self):
        res = self.outcome(effect=faster(POOL, 0.9), fallback=(3, "PV10-x1"))
        self.assertTrue(res["outcome"].startswith("VOID:"), res["outcome"])
        self.assertIn("pool candidates are not exactly the blocks", res["outcome"])

    def test_pool_fallback_off_wikidata_is_reported_not_void(self):
        res = self.outcome(effect=faster(POOL, 0.9), fallback=(3, "PV10-text"))
        self.assertEqual(res["problems"], [])

    def test_wrong_output_and_missing_row_void(self):
        rs = rows()
        rs[5]["child"]["hash"] = "f" * 64
        self.assertIn("output differs", P.score(rs, prov(), smoke=False)["outcome"])
        self.assertIn("incomplete grid", P.score(rows()[1:], prov(), smoke=False)["outcome"])

    def test_registered_shape(self):
        self.assertEqual(len(P.ARMS), 18)
        self.assertEqual(P.PRIMARY, ("PV10", "DP10"))
        for cand, ctl in (P.PRIMARY, *P.SCALING, *P.SIZE, *P.GUARD_PAIRS):
            self.assertEqual(P.ARM_SPEC[cand][1:], ("PV", *P.ARM_SPEC[ctl][2:]))
            self.assertEqual(P.ARM_SPEC[ctl][1], "DP")


if __name__ == "__main__":
    unittest.main()
