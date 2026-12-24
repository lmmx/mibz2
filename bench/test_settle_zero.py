"""bench/settle_zero.py's frozen rule on synthetic bundles."""

import json
import random
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import settle_policy  # noqa: E402
import settle_zero as sz  # noqa: E402


def bundle(
    d: Path,
    tweak=lambda fam, s, t, corpus, rnd, row: row,
    identical=True,
    cpu="Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz",
):
    rng = random.Random(7)
    (d / "inputs.json").write_text(
        json.dumps({"ab_sha256": "a", "twin_sha256": "a" if identical else "b"})
    )
    (d / "lscpu.txt").write_text(f"Model name: {cpu}\n")
    for step in sz.plan():
        with open(d / step["file"], "a") as f:
            for k in range(step["rounds"]):
                rnd = step["round_start"] + k
                for corpus in sz.CORPORA:
                    for t in sz.THREADS:
                        for arm in ("mibz2", "mibz2@/x/ab-twin"):
                            base = (1.0 if corpus == "wikidata" else 0.5) / t
                            row = {
                                "round": rnd,
                                "corpus": corpus,
                                "threads": t,
                                "arm": arm,
                                "wall": base * (1 + rng.gauss(0, 0.004)),
                                "termination": "success",
                                "err": "",
                                "hash": corpus,
                                "cycles_per_ref": 1.76 + rng.gauss(0, 0.005),
                                "machine_pre": {"pkg_temp_c": 50.0},
                                "machine_post": {"pkg_temp_c": 60.0},
                                "gate": {
                                    "kind": "window" if step["settle"] == 0 else "sample",
                                    "why": None,
                                },
                            }
                            f.write(
                                json.dumps(tweak(step["family"], step["settle"], t, corpus, k, row))
                                + "\n"
                            )


class SettleZeroRule(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.d = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def test_the_plan_is_abba_with_balanced_round_ids(self):
        p = sz.plan()
        self.assertEqual([s["settle"] for s in p[:4]], [0, 2, 2, 0])
        for s in p:
            self.assertEqual(s["rounds"] % 4, 0)
        self.assertEqual([s["round_start"] for s in p[:4]], [0, 0, 8, 24])

    def test_clean_proposes_settle_zero_everywhere_and_a_valid_policy(self):
        bundle(self.d)
        v = sz.score(self.d)
        self.assertEqual(
            v["outcome"],
            "VALID CLEAN: settle 0 in every cell",
            json.dumps(v["cells"], indent=1)[:3000],
        )
        settle_policy.validate({"families": v["proposed_policy"]["families"]})

    def test_the_position_term_is_reported_not_judged(self):
        # the first run of each round 3% slower, whichever arm ran first (they alternate)
        rows = []
        for rnd in range(8):
            for pos, arm in enumerate(
                ("mibz2", "mibz2@/x/t") if rnd % 2 == 0 else ("mibz2@/x/t", "mibz2")
            ):
                rows.append({"round": rnd, "arm": arm, "wall": 1.03 if pos == 0 else 1.0})
        terms = sz._position_terms(rows)
        self.assertEqual(len(terms), 8)
        self.assertAlmostEqual(sum(terms) / 8, __import__("math").log(1.03))
        self.assertAlmostEqual(sum(sz._pairs(rows)), 0.0)  # balanced: no false difference
        bundle(self.d)
        v = sz.score(self.d)
        self.assertEqual(v["outcome"], "VALID CLEAN: settle 0 in every cell")
        self.assertIn("position0", v["cells"]["pinned/wikidata/1"])
        self.assertIn("Position term", (self.d / "verdict.md").read_text())

    def test_heat_drift_in_one_cell_pauses_only_that_thread_count(self):
        def hot(fam, s, t, corpus, k, row):
            if fam == "pinned" and s == 0 and t == 20 and corpus == "text":
                row["wall"] *= 1 + 0.004 * (k % 24)  # slows through each settle-0 block
            return row

        bundle(self.d, hot)
        v = sz.score(self.d)
        self.assertTrue(v["outcome"].startswith("VALID PARTIAL"), v["outcome"])
        self.assertEqual(
            v["proposed_policy"]["families"]["pinned"], {"settle": 0, "settle_at": {"20": 2}}
        )
        self.assertEqual(
            v["proposed_policy"]["families"]["unpinned"], {"settle": 0, "settle_at": {}}
        )
        settle_policy.validate({"families": v["proposed_policy"]["families"]})

    def test_a_slow_clock_or_a_false_difference_pauses(self):
        def slow(fam, s, t, corpus, k, row):
            if fam == "unpinned" and s == 0 and t == 1:
                row["cycles_per_ref"] = 1.55
            if fam == "unpinned" and s == 0 and t == 4 and "@" in row["arm"]:
                row["wall"] *= 1.02
            return row

        bundle(self.d, slow)
        c = sz.score(self.d)["cells"]
        self.assertIn("R4", " ".join(c["unpinned/wikidata/1"]["fails"]))
        self.assertIn("R1", " ".join(c["unpinned/text/4"]["fails"]))
        self.assertEqual(c["pinned/text/4"]["verdict"], "CLEAN")

    def test_unreadable_clock_pauses_and_invalid_bundles_propose_nothing(self):
        def blind(fam, s, t, corpus, k, row):
            row["cycles_per_ref"] = None
            return row

        bundle(self.d, blind)
        v = sz.score(self.d)
        self.assertEqual(v["outcome"], "VALID NOT CLEAN: settle 2 stays in both families")
        other = self.d / "x"
        other.mkdir()
        bundle(other, identical=False, cpu="AMD EPYC")
        v = sz.score(other)
        self.assertFalse(v["valid"])
        self.assertIsNone(v["proposed_policy"])
        self.assertFalse((other / "proposed-policy.json").exists())


if __name__ == "__main__":
    unittest.main()
