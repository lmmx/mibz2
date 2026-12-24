#!/usr/bin/env python3
"""Unit tests for the frozen low-thread worker-only C6 scorer and recipe."""

from __future__ import annotations

import hashlib
import json
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT / "bench"))
sys.path.insert(0, str(ROOT / "frontier" / "tools"))

import coop_measure  # noqa: E402
import experiment_lifecycle  # noqa: E402
import score  # noqa: E402

FILES = {
    "wikidata": "corpora/wikidata.bz2",
    "wikidata-x4": "research/low-thread-worker-only-adopt/wikidata-x4.concat",
    "wikidata-distinct-1200": "research/low-thread-worker-only-adopt/wikidata-distinct-1200.concat",
    "text": "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
    "runs": "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
    "records": "research/pooled-division/corpora/records.bz2",
    "random": "research/pooled-division/corpora/random.bz2",
}
NEUTRAL = dict.fromkeys(FILES, 1.0)
CHILD = "research/low-thread-worker-only-adopt/child.sh"


def ratios(**over: float) -> dict[tuple[str, int], float]:
    """Per-(corpus, threads) ratios: neutral, with `corpus_T=value` overrides (`-` as `_`)."""
    out = {(c, t): v for c, v in NEUTRAL.items() for t in score.THREADS}
    for k, v in over.items():
        c, t = k.rsplit("_", 1)
        out[(c.replace("_", "-"), int(t))] = v
    return out


def make_samples(
    n: int = 24,
    wall: dict[tuple[str, int], float] | None = None,
    aa: dict[tuple[str, int], float] | None = None,
    rss: dict[tuple[str, int], float] | None = None,
    hash_override: dict[str, str] | None = None,
) -> list[dict]:
    """Synthetic paired ab records across every registered (corpus, threads) cell."""
    wall = wall or ratios(wikidata_2=0.89, wikidata_3=0.93)
    aa = aa or {}
    rss = rss or ratios(wikidata_2=0.56, wikidata_3=0.60)
    hash_override = hash_override or {}
    rows = []
    for r in range(n):
        jitter = 1.0 + ((r % 3) - 1) * 0.002
        for c, fpath in FILES.items():
            for t in score.THREADS:
                base_wall = (0.33 if c == "wikidata" else 0.04) / t
                base_rss = 10000.0 * t
                cand_w = base_wall * wall[(c, t)] * jitter
                aa_w = cand_w * aa.get((c, t), 1.0) * (1.0 + (0.001 if r % 2 == 0 else -0.001))
                for arm, w, kb in (
                    ("mibz2", aa_w, base_rss * rss[(c, t)]),
                    (f"cand@{CHILD}", cand_w, base_rss * rss[(c, t)]),
                    (f"base@{CHILD}", base_wall * jitter, base_rss),
                ):
                    rows.append(
                        {
                            "round": r,
                            "arm": arm,
                            "threads": t,
                            "file": fpath,
                            "wall": w,
                            "cpu": w * t,
                            "rss_kb": kb,
                            "hash": hash_override.get(c, score.HASHES[c]),
                            "termination": "success",
                        }
                    )
    return rows


class TestScoreAndRecipe(unittest.TestCase):
    """The cooperative registration and the frozen C6 decision rule."""

    def test_committed_recipe_validates(self):
        """The committed JSON passes registration and measure validation, and matches the scorer."""
        plan_path = ROOT / "bench" / "cooperative" / f"{score.RECIPE}.json"
        plan = json.loads(plan_path.read_text())
        self.assertEqual(experiment_lifecycle.validate_registration(plan), [])
        self.assertEqual(coop_measure.validate_measure(plan), [])
        self.assertEqual(plan["purpose"], "transfer-confirmation")
        self.assertEqual(plan["investigation"], "low-thread-open-unification")
        self.assertEqual(plan["batches"] * plan["rounds_per_batch"], score.EXPECTED_ROUNDS)
        self.assertEqual(plan["measure"]["threads"], list(score.THREADS))
        self.assertEqual(plan["measure"]["files"].keys(), set(FILES.values()))
        self.assertEqual({score.stem(p) for p in plan["measure"]["files"]}, set(score.ALL_CORPORA))
        self.assertEqual(set(score.HASHES), set(score.ALL_CORPORA))

    def test_launcher_pins_the_plan(self):
        """child.sh's BASE is the plan's baseline, and the descriptors name what it makes."""
        plan = json.loads((ROOT / "bench/cooperative" / f"{score.RECIPE}.json").read_text())
        launcher = dict(
            line.split("=", 1)
            for line in (HERE / "child.sh").read_text().splitlines()
            if line.startswith(("BASE=", "DISTINCT="))
        )
        self.assertEqual(launcher["BASE"], plan["roles"]["baseline"])
        distinct = (HERE / "wikidata-distinct-1200.concat").read_text().split()
        self.assertEqual(distinct, [launcher["DISTINCT"]])
        self.assertEqual((HERE / "wikidata-x4.concat").read_text().split(), [FILES["wikidata"]] * 4)
        for path, want in plan["measure"]["files"].items():
            if path.endswith(".concat"):
                self.assertEqual(hashlib.sha256((ROOT / path).read_bytes()).hexdigest(), want)

    def test_pass_verdict(self):
        """PASS: Wikidata faster, no primary loss, guards and RSS within bounds."""
        res = score.summarise(make_samples())
        self.assertEqual(res["verdict"], "PASS", res)
        self.assertEqual(res["tradeoff"][0], "none")

    def test_pass_one_wikidata_cell_suffices(self):
        """A single Wikidata cell below 0.98 is enough; the other may be neutral."""
        res = score.summarise(make_samples(wall=ratios(wikidata_2=0.90)))
        self.assertEqual(res["verdict"], "PASS", res)

    def test_stop_no_wikidata_gain(self):
        """STOP when no Wikidata cell's upper bound is below 0.98."""
        res = score.summarise(make_samples(wall=ratios(wikidata_2=0.985, wikidata_3=0.99)))
        self.assertEqual(res["verdict"], "STOP", res)
        self.assertTrue(any("Wikidata" in r for r in res["reasons"]))

    def test_stop_wikidata_loss_at_other_cell(self):
        """STOP when Wikidata gains at 2T but loses beyond noise at 3T (never delegated)."""
        res = score.summarise(make_samples(wall=ratios(wikidata_2=0.89, wikidata_3=1.03)))
        self.assertEqual(res["verdict"], "STOP", res)
        self.assertEqual(res["tradeoff"][0], "owner")

    def test_stop_no_loss_input_loses(self):
        """A loss beyond noise on x4 or the distinct blocks stops, whatever x1 gains."""
        for name in score.NO_LOSS:
            for t in score.THREADS:
                cell = {f"{name.replace('-', '_')}_{t}": 1.01}
                res = score.summarise(make_samples(wall=ratios(wikidata_2=0.60, **cell)))
                self.assertEqual(res["verdict"], "STOP", (name, t, res))
                self.assertEqual(res["tradeoff"][0], "owner")
                self.assertTrue(any(f"{name}/{t}" in r for r in res["reasons"]))

    def test_no_loss_input_supplies_no_gain(self):
        """A gain on x4 and the distinct blocks neither passes nor buys a text loss."""
        gains = {f"{n.replace('-', '_')}_{t}": 0.55 for n in score.NO_LOSS for t in score.THREADS}
        res = score.summarise(make_samples(wall=ratios(**gains)))
        self.assertEqual(res["verdict"], "STOP", res)
        self.assertTrue(any("no readable Wikidata cell" in r for r in res["reasons"]))
        res = score.summarise(make_samples(wall=ratios(wikidata_2=0.96, text_2=1.04, **gains)))
        self.assertEqual(res["verdict"], "STOP", res)
        self.assertEqual(res["tradeoff"][0], "owner")

    def test_unreadable_no_loss_input_is_inconclusive(self):
        """An unreadable loss there, or no readable cell at all, never passes."""
        for name in score.NO_LOSS:
            key = name.replace("-", "_")
            wall = ratios(wikidata_2=0.60, **{f"{key}_3": 1.01})
            res = score.summarise(make_samples(wall=wall, aa={(name, 3): 0.96}))
            self.assertEqual(res["verdict"], "INCONCLUSIVE", res)
            res = score.summarise(make_samples(aa={(name, 2): 1.05, (name, 3): 0.95}))
            self.assertEqual(res["verdict"], "INCONCLUSIVE", res)
            self.assertTrue(any(f"{name}: no readable cell" in r for r in res["reasons"]))

    def test_text_loss_inside_envelope_passes(self):
        """A text loss at most 5% with a large Wikidata gain is delegated (§2 rule 2)."""
        res = score.summarise(make_samples(wall=ratios(wikidata_2=0.80, text_3=1.04)))
        self.assertEqual(res["verdict"], "PASS", res)
        self.assertEqual(res["tradeoff"][0], "delegated")

    def test_text_loss_outside_envelope_stops(self):
        """A text loss above 5% is owner-reserved: STOP here."""
        res = score.summarise(make_samples(wall=ratios(wikidata_2=0.80, text_2=1.07)))
        self.assertEqual(res["verdict"], "STOP", res)
        self.assertEqual(res["tradeoff"][0], "owner")

    def test_stop_guard_harm(self):
        """STOP when any secondary cell's wall lower bound exceeds 1.02."""
        for g in score.GUARDS:
            for t in score.THREADS:
                res = score.summarise(make_samples(wall=ratios(wikidata_2=0.89, **{f"{g}_{t}": 1.03})))
                self.assertEqual(res["verdict"], "STOP", (g, t, res))
                self.assertTrue(any(f"{g}/{t}" in r for r in res["reasons"]))

    def test_stop_rss_harm(self):
        """STOP when any cell's median peak RSS ratio exceeds 1.10; 1.08 is accepted."""
        res = score.summarise(make_samples(rss=ratios(wikidata_2=0.56, text_3=1.12)))
        self.assertEqual(res["verdict"], "STOP", res)
        self.assertTrue(any("RSS" in r for r in res["reasons"]))
        res = score.summarise(make_samples(rss=ratios(wikidata_2=0.56, text_3=1.08)))
        self.assertEqual(res["verdict"], "PASS", res)

    def test_aa_excluding_one_inside_band_is_readable(self):
        """A/A interval excluding 1 inside the band stays readable (no longer INVALID)."""
        aa = {(c, t): 1.01 for c in FILES for t in score.THREADS}
        res = score.summarise(make_samples(aa=aa))
        self.assertEqual(res["verdict"], "PASS", res)
        self.assertTrue(all(v["readable"] for v in res["cells"].values()))
        self.assertTrue(all(v["aa_lo"] > 1.0 for v in res["cells"].values()))

    def test_unreadable_cell_supplies_no_gain(self):
        """An A/A interval wholly outside the band makes a cell unreadable, not INVALID.

        The other Wikidata cell's gain still decides; an unreadable-only gain does not.
        """
        res = score.summarise(make_samples(aa={("wikidata", 3): 1.03}))
        self.assertEqual(res["verdict"], "PASS", res)
        self.assertFalse(res["cells"]["wikidata/3"]["readable"])
        res = score.summarise(
            make_samples(wall=ratios(wikidata_2=1.0, wikidata_3=0.90), aa={("wikidata", 3): 1.03})
        )
        self.assertEqual(res["verdict"], "STOP", res)
        self.assertTrue(any("readable Wikidata" in r for r in res["reasons"]))

    def test_runs_band_is_wider(self):
        """`runs` keeps its registered +/-0.03 band: 1.025 is readable there."""
        res = score.summarise(make_samples(aa={("runs", 2): 1.025}))
        self.assertTrue(res["cells"]["runs/2"]["readable"], res)
        self.assertEqual(res["verdict"], "PASS", res)

    def test_unreadable_primary_loss_is_inconclusive(self):
        """A loss in an unreadable primary cell never passes: INCONCLUSIVE."""
        res = score.summarise(
            make_samples(wall=ratios(wikidata_2=0.89, text_3=1.04), aa={("text", 3): 0.96})
        )
        self.assertEqual(res["verdict"], "INCONCLUSIVE", res)
        self.assertTrue(any("text/3" in r for r in res["reasons"]))

    def test_unreadable_guard_loss_is_inconclusive_readable_stops(self):
        """A guard loss beyond 1.02 is STOP when readable, INCONCLUSIVE when not."""
        wall = ratios(wikidata_2=0.89, wikidata_3=0.93, records_2=1.05)
        self.assertEqual(score.summarise(make_samples(wall=wall))["verdict"], "STOP")
        res = score.summarise(make_samples(wall=wall, aa={("records", 2): 1.04}))
        self.assertEqual(res["verdict"], "INCONCLUSIVE", res)

    def test_primary_corpus_without_readable_cell_is_inconclusive(self):
        """Either primary corpus with no readable cell: INCONCLUSIVE, never a pass."""
        res = score.summarise(make_samples(aa={("text", 2): 1.05, ("text", 3): 0.95}))
        self.assertEqual(res["verdict"], "INCONCLUSIVE", res)
        self.assertTrue(any("text: no readable cell" in r for r in res["reasons"]))

    def test_readable_stop_precedes_inconclusive(self):
        """A readable loss decides STOP even beside an unreadable cell."""
        res = score.summarise(
            make_samples(
                wall=ratios(wikidata_2=0.89, wikidata_3=0.93, random_3=1.06),
                aa={("text", 2): 1.05, ("text", 3): 0.95},
            )
        )
        self.assertEqual(res["verdict"], "STOP", res)

    def test_invalid_hash_mismatch(self):
        """INVALID when any sample's output hash differs from the registered hash."""
        res = score.summarise(make_samples(hash_override={"records": "0000000000000000"}))
        self.assertEqual(res["verdict"], "INVALID", res)
        self.assertTrue(any("hash" in r for r in res["reasons"]))

    def test_invalid_missing_cell(self):
        """INVALID when a registered (corpus, threads) cell is absent."""
        samples = [
            s for s in make_samples() if not (score.stem(s["file"]) == "random" and s["threads"] == 3)
        ]
        res = score.summarise(samples)
        self.assertEqual(res["verdict"], "INVALID", res)

    def test_invalid_unexpected_threads(self):
        """INVALID on a thread count outside the registered grid."""
        samples = make_samples()
        samples[0] = dict(samples[0], threads=4)
        res = score.summarise(samples)
        self.assertEqual(res["verdict"], "INVALID", res)


if __name__ == "__main__":
    unittest.main()
