"""Unit tests for the frozen project-rle1-crc-direct-i9 scorer."""
from __future__ import annotations

import json
from pathlib import Path
import tempfile
import unittest

import score


def _make_sample(stem: str, arm: str, api_s: float, wall: float, cpu: float, rss_kb: int) -> dict:
    return {
        "round": 0,
        "position": 0,
        "arm": f"{arm}@child.sh",
        "threads": 10,
        "file": f"corpora/{stem}.bz2",
        "read_s": 0.010,
        "api_s": api_s,
        "verify_s": 0.040,
        "wall": wall,
        "cpu": cpu,
        "rss_kb": rss_kb,
        "hash": score.EXPECTED_HASHES[stem],
        "termination": "success",
    }


def _make_grid(
    n: int = 16,
    overrides: dict[tuple[str, str], tuple[float, float, float, int]] | None = None,
) -> dict[str, list[dict[str, dict]]]:
    overrides = overrides or {}
    out: dict[str, list[dict[str, dict]]] = {}
    for stem in (score.PRIMARY_FILE, *score.GUARD_FILES):
        pairs = []
        for r in range(n):
            jitter = 1.0 + ((r % 4) - 1.5) * 0.002
            pair = {}
            for arm in score.ARMS:
                api_s, wall, cpu, rss = overrides.get(
                    (stem, arm), (0.170, 0.250, 1.500, 900_000)
                )
                pair[arm] = _make_sample(stem, arm, api_s * jitter, wall * jitter, cpu * jitter, rss)
            pairs.append(pair)
        out[stem] = pairs
    return out


class TestProjectScore(unittest.TestCase):
    def test_validate_whole_output_without_last_byte_s(self) -> None:
        s = _make_sample("wikidata-x4", "project", 0.155, 0.240, 1.400, 895_000)
        self.assertNotIn("last_byte_s", s)
        self.assertEqual(score.validate_sample_fields(s), "wikidata-x4")

    def test_rejects_missing_api_or_impossible_timing_or_bad_hash(self) -> None:
        s = _make_sample("text", "stock", 0.050, 0.120, 0.200, 50_000)
        bad_hash = dict(s, hash="0000000000000000")
        with self.assertRaises(ValueError):
            score.validate_sample_fields(bad_hash)
        bad_term = dict(s, termination="error")
        with self.assertRaises(ValueError):
            score.validate_sample_fields(bad_term)
        bad_timing = dict(s, wall=0.080)  # read 0.01 + api 0.05 + verify 0.04 = 0.10 > 0.08
        with self.assertRaises(ValueError):
            score.validate_sample_fields(bad_timing)
        missing_api = dict(s)
        del missing_api["api_s"]
        with self.assertRaises(ValueError):
            score.validate_sample_fields(missing_api)

    def test_advance_over_3491(self) -> None:
        grid = _make_grid(
            overrides={
                ("wikidata-x4", "stock"): (0.171, 0.275, 1.55, 910_000),
                ("wikidata-x4", "prod3491"): (0.160, 0.262, 1.45, 908_000),
                ("wikidata-x4", "carried"): (0.165, 0.268, 1.49, 909_000),
                ("wikidata-x4", "lifetime"): (0.162, 0.265, 1.47, 902_000),
                ("wikidata-x4", "project"): (0.154, 0.256, 1.38, 900_000),
            }
        )
        self.assertEqual(score.decision(grid), "ADVANCE-OVER-3491")

    def test_advance_standalone_compose(self) -> None:
        grid = _make_grid(
            overrides={
                ("wikidata-x4", "stock"): (0.171, 0.275, 1.55, 910_000),
                ("wikidata-x4", "prod3491"): (0.160, 0.262, 1.45, 908_000),
                ("wikidata-x4", "carried"): (0.167, 0.271, 1.51, 909_000),
                ("wikidata-x4", "lifetime"): (0.165, 0.269, 1.49, 904_000),
                ("wikidata-x4", "project"): (0.161, 0.264, 1.44, 902_000),
            }
        )
        self.assertEqual(score.decision(grid), "ADVANCE-STANDALONE-COMPOSE")

    def test_hold_when_small_gain(self) -> None:
        grid = _make_grid(
            overrides={
                ("wikidata-x4", "stock"): (0.171, 0.275, 1.55, 910_000),
                ("wikidata-x4", "project"): (0.169, 0.273, 1.53, 910_000),
            }
        )
        self.assertEqual(score.decision(grid), "HOLD")

    def test_wall_conflict(self) -> None:
        grid = _make_grid(
            overrides={
                ("wikidata-x4", "stock"): (0.171, 0.260, 1.55, 910_000),
                ("wikidata-x4", "prod3491"): (0.160, 0.255, 1.45, 908_000),
                ("wikidata-x4", "project"): (0.154, 0.275, 1.45, 900_000),
            }
        )
        self.assertEqual(score.decision(grid), "WALL-CONFLICT")

    def test_guard_conflict(self) -> None:
        grid = _make_grid(
            overrides={
                ("wikidata-x4", "stock"): (0.171, 0.275, 1.55, 910_000),
                ("wikidata-x4", "prod3491"): (0.160, 0.262, 1.45, 908_000),
                ("wikidata-x4", "project"): (0.154, 0.256, 1.38, 900_000),
                ("random", "stock"): (0.040, 0.095, 0.30, 50_000),
                ("random", "project"): (0.045, 0.100, 0.34, 50_000),
            }
        )
        self.assertEqual(score.decision(grid), "GUARD-CONFLICT")

    def test_memory_conflict(self) -> None:
        grid = _make_grid(
            overrides={
                ("wikidata-x4", "stock"): (0.171, 0.275, 1.55, 900_000),
                ("wikidata-x4", "prod3491"): (0.160, 0.262, 1.45, 900_000),
                ("wikidata-x4", "project"): (0.154, 0.256, 1.38, 960_000),
            }
        )
        self.assertEqual(score.decision(grid), "MEMORY-CONFLICT")

    def test_verify_rejects_batch_overrun(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            bundle = Path(td)
            plan = json.loads(score.REG.read_bytes()) if score.REG.exists() else None
            if plan is None:
                return
            reg = score.coop.registration_digest(plan)
            pin = "a" * 40
            (bundle / "plan.json").write_text(json.dumps(plan))
            (bundle / "identity.json").write_text(
                json.dumps({"pin": pin, "registration": reg})
            )
            (bundle / "roles.json").write_text(json.dumps(plan["roles"]))
            attempt = f"{score.RECIPE}/20261216T000000Z-{pin[:12]}"
            (bundle / "completeness.json").write_text(
                json.dumps(score.coop.completeness(attempt, reg, plan["batches"] - 1, plan["batches"]))
            )
            with self.assertRaises((ValueError, FileNotFoundError)):
                score.verify(bundle, plan, pin)


if __name__ == "__main__":
    unittest.main()
