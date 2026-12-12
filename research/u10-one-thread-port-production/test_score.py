#!/usr/bin/env python3
"""Unit tests for the frozen u10-one-thread-port-production C6 scorer and recipe."""

from __future__ import annotations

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
    "text": "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
    "runs": "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
    "records": "research/pooled-division/corpora/records.bz2",
    "random": "research/pooled-division/corpora/random.bz2",
}


def make_samples(
    n: int = 24,
    wall_ratio: dict[str, float] | None = None,
    aa_ratio: dict[str, float] | None = None,
    rss_ratio: dict[str, float] | None = None,
    hash_override: dict[str, str] | None = None,
) -> list[dict]:
    """Build synthetic paired ab sample records across all five registered corpora."""
    wall_ratio = wall_ratio or {
        "wikidata": 0.94,
        "text": 0.99,
        "runs": 1.00,
        "records": 1.00,
        "random": 1.00,
    }
    aa_ratio = aa_ratio or {}
    rss_ratio = rss_ratio or {
        "wikidata": 0.65,
        "text": 1.00,
        "runs": 1.00,
        "records": 1.00,
        "random": 1.00,
    }
    hash_override = hash_override or {}
    rows = []
    for r in range(n):
        jitter = 1.0 + ((r % 3) - 1) * 0.002
        for c, fpath in FILES.items():
            base_wall = 0.33 if c == "wikidata" else 0.04
            base_rss = 10000.0
            h = hash_override.get(c, score.HASHES[c])
            cand_w = base_wall * wall_ratio[c] * jitter
            aa_w = cand_w * aa_ratio.get(c, 1.0) * (1.0 + (0.001 if r % 2 == 0 else -0.001))
            for arm, w, rss in (
                ("mibz2", aa_w, base_rss * rss_ratio[c]),
                (
                    "cand@research/u10-one-thread-port-production/child.sh",
                    cand_w,
                    base_rss * rss_ratio[c],
                ),
                (
                    "base@research/u10-one-thread-port-production/child.sh",
                    base_wall * jitter,
                    base_rss,
                ),
            ):
                rows.append(
                    {
                        "round": r,
                        "arm": arm,
                        "threads": 1,
                        "file": fpath,
                        "wall": w,
                        "cpu": w,
                        "rss_kb": rss,
                        "hash": h,
                        "termination": "success",
                    }
                )
    return rows


class TestScoreAndRecipe(unittest.TestCase):
    """Tests for the cooperative recipe registration and frozen C6 decision rule."""

    def test_committed_recipe_validates(self):
        """Verify the committed JSON passes registration and measure validation."""
        plan_path = ROOT / "bench" / "cooperative" / f"{score.RECIPE}.json"
        plan = json.loads(plan_path.read_text())
        self.assertEqual(experiment_lifecycle.validate_registration(plan), [])
        self.assertEqual(coop_measure.validate_measure(plan), [])
        self.assertEqual(plan["purpose"], "transfer-confirmation")
        self.assertEqual(plan["investigation"], "u10-one-thread-port-production")
        self.assertEqual(plan["batches"] * plan["rounds_per_batch"], score.EXPECTED_ROUNDS)
        self.assertEqual(plan["measure"]["threads"], [1])
        self.assertEqual({score.stem(p) for p in plan["measure"]["files"]}, set(score.ALL_CORPORA))

    def test_pass_verdict(self):
        """PASS when Wikidata upper < 0.98, all guards <= 1.02 lower, and all RSS <= 1.05."""
        res = score.summarise(make_samples())
        self.assertEqual(res["verdict"], "PASS", res)

    def test_stop_wikidata_upper_above_threshold(self):
        """STOP when Wikidata wall upper bound is >= 0.98."""
        res = score.summarise(
            make_samples(
                wall_ratio={
                    "wikidata": 0.985,
                    "text": 0.99,
                    "runs": 1.00,
                    "records": 1.00,
                    "random": 1.00,
                }
            )
        )
        self.assertEqual(res["verdict"], "STOP", res)
        self.assertTrue(any("wikidata" in r for r in res["reasons"]))

    def test_stop_guard_harm(self):
        """STOP when any guard corpus wall lower bound exceeds 1.02."""
        for g in score.GUARDS:
            wr = {"wikidata": 0.94, "text": 1.00, "runs": 1.00, "records": 1.00, "random": 1.00}
            wr[g] = 1.03
            res = score.summarise(make_samples(wall_ratio=wr))
            self.assertEqual(res["verdict"], "STOP", (g, res))
            self.assertTrue(any(g in r for r in res["reasons"]))

    def test_stop_rss_harm(self):
        """STOP when any corpus median peak RSS ratio exceeds 1.05."""
        rr = {"wikidata": 0.65, "text": 1.06, "runs": 1.00, "records": 1.00, "random": 1.00}
        res = score.summarise(make_samples(rss_ratio=rr))
        self.assertEqual(res["verdict"], "STOP", res)
        self.assertTrue(any("RSS" in r for r in res["reasons"]))

    def test_invalid_aa_drift(self):
        """INVALID when the in-pin A/A arm drifts outside the allowed band."""
        res = score.summarise(make_samples(aa_ratio={"wikidata": 1.03}))
        self.assertEqual(res["verdict"], "INVALID", res)
        self.assertTrue(any("A/A" in r for r in res["reasons"]))

    def test_invalid_hash_mismatch(self):
        """INVALID when any sample output hash differs from the registered hash."""
        res = score.summarise(make_samples(hash_override={"records": "0000000000000000"}))
        self.assertEqual(res["verdict"], "INVALID", res)
        self.assertTrue(any("hash" in r for r in res["reasons"]))

    def test_invalid_missing_corpus(self):
        """INVALID when any registered corpus is absent from the samples."""
        samples = [s for s in make_samples() if score.stem(s["file"]) != "random"]
        res = score.summarise(samples)
        self.assertEqual(res["verdict"], "INVALID", res)


if __name__ == "__main__":
    unittest.main()
