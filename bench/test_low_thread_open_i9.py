"""Unit tests for bench/low_thread_open_i9.py's frozen C6 scoring and fail-closed guards."""

from __future__ import annotations

import json
import math
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import low_thread_open_i9 as lto  # noqa: E402

CAND = "/tmp/cand-ab"
REFS = {name: {"out": 1000, "sha256": "deadbeef", "hash": "h0"} for name in lto.ALL_CORPORA}


def make_rows(
    *,
    wall_ratios: dict[tuple[str, int], float] | None = None,
    rss_ratios: dict[tuple[str, int], float] | None = None,
    rounds: int = lto.ROUNDS,
    cells: tuple[tuple[str, int, str], ...] = lto.CELLS,
    jitter: float = 0.002,
) -> list[dict]:
    wall_ratios = wall_ratios or {}
    rss_ratios = rss_ratios or {}
    rows: list[dict] = []
    for corpus, k, arm_name in cells:
        w_ratio = wall_ratios.get((corpus, k), 0.920 if corpus == "wikidata" else 0.995)
        r_ratio = rss_ratios.get((corpus, k), 0.550 if corpus == "wikidata" else 0.985)
        for r in range(rounds):
            base_w = 1.0 + jitter * ((r * 7) % 5 - 2)
            cand_w = base_w * w_ratio * (1 + jitter * (-1) ** (r // 2) / 4)
            arms = [
                (arm_name, base_w, base_w * k, 100_000.0),
                (f"{arm_name}@{CAND}", cand_w, cand_w * k, 100_000.0 * r_ratio),
            ]
            if r % 2:
                arms.reverse()
            for arm, wall, cpu, kib in arms:
                rows.append(
                    {
                        "arm": arm,
                        "corpus": corpus,
                        "threads": k,
                        "round": r,
                        "wall": wall,
                        "cpu": cpu,
                        "rss_kb": kib,
                        "out": 1000,
                        "hash": "h0",
                        "err": "",
                    }
                )
    return rows


class ScoreTests(unittest.TestCase):
    def test_pass_when_all_frozen_criteria_hold(self):
        s = lto.score(make_rows(), REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "PASS", s["findings"])

    def test_stop_when_primary_text_regresses(self):
        s = lto.score(make_rows(wall_ratios={("text", 1): 1.012}), REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 1: text/1/mibz2" in f for f in s["findings"]))

    def test_stop_when_wikidata_exceeds_parity(self):
        s = lto.score(make_rows(wall_ratios={("wikidata", 1): 1.004}), REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("wikidata/1/mibz2" in f for f in s["findings"]))

    def test_stop_when_secondary_exceeds_two_percent(self):
        s = lto.score(make_rows(wall_ratios={("runs", 1): 1.025}), REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 2: runs/1/mibz2" in f for f in s["findings"]))

    def test_stop_when_wikidata_rss_fails_reduction(self):
        s = lto.score(make_rows(rss_ratios={("wikidata", 2): 0.920}), REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 3: wikidata/2/mibz2" in f for f in s["findings"]))

    def test_stop_when_other_rss_exceeds_bound(self):
        s = lto.score(make_rows(rss_ratios={("text", 1): 1.010}), REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 3: text/1/mibz2" in f for f in s["findings"]))

    def test_void_guards(self):
        rows = make_rows()
        self.assertEqual(
            lto.score(rows, REFS, cand_exe=CAND, distinct_binaries=False)["verdict"], "VOID"
        )
        self.assertEqual(lto.score(rows, REFS, cand_exe=CAND, quota_ok=False)["verdict"], "VOID")
        self.assertEqual(lto.score(rows, REFS, cand_exe=CAND, source_ok=False)["verdict"], "VOID")
        self.assertEqual(lto.score(rows, REFS, cand_exe=CAND, identity_ok=False)["verdict"], "VOID")


class EnvQuotaIdentityAndScoreDirTests(unittest.TestCase):
    def test_check_no_quota_and_baseline_env(self):
        lto.check_no_quota({"cpu_quota": None})
        lto.check_no_quota({"cpu_quota": {"state": "unlimited", "cpus": None}})
        for bad in ({}, {"cpu_quota": {"state": "limited", "cpus": 2}}, {"cpu_quota": 4.0}):
            with self.assertRaises(lto.InvalidRun):
                lto.check_no_quota(bad)
        lto.check_baseline_env({"PATH": "/usr/bin"})
        for key in ("RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS", "CARGO_PROFILE_RELEASE_LTO"):
            with self.assertRaises(lto.InvalidRun):
                lto.check_baseline_env({key: "1"})

    def test_sanitize_json_replaces_nonfinite(self):
        self.assertEqual(
            lto._sanitize_json({"x": math.nan, "y": [math.inf, 1.0]}), {"x": None, "y": [None, 1.0]}
        )

    def test_disassemble_uses_nm_p_and_objdump_without_C_and_fails_closed_on_zero_insns(self):
        seen: list[tuple[str, ...]] = []
        nm_raw = "0000000000001000 t _RINvMs_NtNtCs1_5mibz24open5lanesNtB5_4Walk3runKj4_EB9_\n"
        nm_dem = "0000000000001000 t <mibz2::open::lanes::Walk>::run::<4>\n"

        def fake_empty(*args, **kwargs):
            seen.append(args)
            if args[:2] == ("nm", "-p"):
                return nm_raw
            if args[:2] == ("nm", "-pC"):
                return nm_dem
            if args[0] == "objdump":
                return "\nab: file format elf64-x86-64\n"
            raise AssertionError(args)

        with mock.patch.object(lto, "output", side_effect=fake_empty):
            with self.assertRaises(lto.InvalidRun):
                lto._disassemble_unique(Path("/tmp/cand-ab"), lto.LANES_WALK_SYM, "lanes walk")
        obj = [c for c in seen if c[0] == "objdump"]
        self.assertEqual(len(obj), 1)
        self.assertIn("-d", obj[0])
        self.assertNotIn("-dC", obj[0])

    def test_score_dir_passes_valid_and_voids_smoke_quota_and_zero_insns(self):
        with tempfile.TemporaryDirectory() as td:
            out = Path(td) / "run"
            out.mkdir()
            lto.save(
                out / "provenance.json",
                {
                    "base": lto.BASE,
                    "head": "a" * 40,
                    "dirty": False,
                    "decoder_diff_matches": True,
                    "smoke": False,
                    "strict_i9": True,
                    "rounds": lto.ROUNDS,
                    "settle_s": lto.SETTLE_S,
                    "prespin_ms": lto.PRESPIN_MS,
                    "cells": [list(c) for c in lto.CELLS],
                },
            )
            lto.save(
                out / "binaries.json",
                {
                    "base": {"path": "/tmp/base-ab", "sha256": "1" * 64},
                    "cand": {"path": CAND, "sha256": "2" * 64},
                    "distinct_binaries": True,
                },
            )
            lto.save(out / "refs.json", REFS)
            lto.save(
                out / "identity.json",
                {
                    "identity_ok": True,
                    "base_has_lanes_walk": True,
                    "cand_has_lanes_walk": True,
                    "base": {"lanes_walk": {"instructions": 200}},
                    "cand": {"lanes_walk": {"instructions": 200}},
                },
            )
            lto.save(out / "env-facts.json", {"cpu_quota": {"state": "unlimited", "cpus": None}})
            with (out / "runs.jsonl").open("w", encoding="utf-8") as fh:
                for row in make_rows():
                    fh.write(json.dumps(row, allow_nan=False) + "\n")

            self.assertEqual(lto.score_dir(out)["verdict"], "PASS")

            # Zero instructions in identity.json -> VOID.
            ident = json.loads((out / "identity.json").read_text(encoding="utf-8"))
            ident["cand"]["lanes_walk"]["instructions"] = 0
            lto.save(out / "identity.json", ident)
            self.assertEqual(lto.score_dir(out)["verdict"], "VOID")

    def test_registration_and_just_recipe_match(self):
        reg = lto.REGISTRATION.read_text(encoding="utf-8")
        self.assertIn(lto.BASE, reg)
        self.assertIn("--settle 2", reg)
        self.assertIn("1.005", reg)
        self.assertIn("1.020", reg)
        self.assertIn("0.900", reg)
        just_txt = (lto.ROOT / ".just/low-thread-open-i9.just").read_text(encoding="utf-8")
        self.assertIn("bench-low-thread-open-i9", just_txt)
        self.assertIn("bench/low_thread_open_i9.py", just_txt)
        self.assertIn("bench/bundle.sh", just_txt)
        self.assertIn(
            'import ".just/low-thread-open-i9.just"',
            (lto.ROOT / "Justfile").read_text(encoding="utf-8"),
        )


if __name__ == "__main__":
    unittest.main()
