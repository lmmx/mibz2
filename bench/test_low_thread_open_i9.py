"""Unit tests for bench/low_thread_open_i9.py's re-frozen 30 Nov C6 scoring and fail-closed guards."""

from __future__ import annotations

import json
import math
from pathlib import Path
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
    cell_jitter: dict[tuple[str, int], float] | None = None,
) -> list[dict]:
    wall_ratios = wall_ratios or {}
    rss_ratios = rss_ratios or {}
    cell_jitter = cell_jitter or {}
    rows: list[dict] = []
    for corpus, k, arm_name in cells:
        w_ratio = wall_ratios.get((corpus, k), 0.920 if corpus == "wikidata" else 0.995)
        r_ratio = rss_ratios.get((corpus, k), 0.550 if corpus == "wikidata" else 0.985)
        cj = cell_jitter.get((corpus, k), jitter)
        for r in range(rounds):
            base_w = 1.0 + cj * ((r * 7) % 5 - 2)
            cand_w = base_w * w_ratio * (1 + cj * (-1) ** (r // 2) / 4)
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
        self.assertEqual(s["listed_secondary_above_1"], [])
        self.assertEqual(s["layout_check_cells"], [])
        self.assertEqual(s["listed_rss_above_102"], [])

    def test_pass_with_noisy_primary_point_above_one_when_ci_crosses_one(self):
        # No per-cell primary point bar: a point slightly > 1.000 whose 95% CI includes 1.000 passes.
        s = lto.score(
            make_rows(
                wall_ratios={("text", 1): 1.004, ("wikidata", 1): 1.002},
                cell_jitter={("text", 1): 0.08, ("wikidata", 1): 0.08},
            ),
            REFS,
            cand_exe=CAND,
        )
        self.assertEqual(s["verdict"], "PASS", s["findings"])

    def test_stop_when_no_wikidata_strict_win(self):
        s = lto.score(
            make_rows(
                wall_ratios={("wikidata", 1): 1.000, ("wikidata", 2): 1.000, ("wikidata", 3): 1.000}
            ),
            REFS,
            cand_exe=CAND,
        )
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 1: no wikidata cell" in f for f in s["findings"]))

    def test_stop_when_primary_text_slower_beyond_noise(self):
        s = lto.score(make_rows(wall_ratios={("text", 1): 1.012}), REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 2: text/1/mibz2" in f for f in s["findings"]))

    def test_pass_secondary_up_to_five_percent_and_lists_points_above_one(self):
        s = lto.score(
            make_rows(wall_ratios={("runs", 1): 1.045, ("pattern", 3): 1.018}),
            REFS,
            cand_exe=CAND,
        )
        self.assertEqual(s["verdict"], "PASS", s["findings"])
        self.assertTrue(any("runs/1/mibz2=" in x for x in s["listed_secondary_above_1"]))
        self.assertTrue(any("pattern/3/mibz2=" in x for x in s["listed_secondary_above_1"]))
        txt = lto.format_summary(s)
        self.assertIn("secondary wall > 1.000:", txt)

    def test_stop_secondary_in_layout_band_flags_layout_check_eligibility(self):
        s = lto.score(make_rows(wall_ratios={("runs", 1): 1.065}), REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertEqual(s["layout_check_cells"], ["runs/1/mibz2"])
        self.assertTrue(any("layout check" in f for f in s["findings"]))
        self.assertIn("layout-check eligible", lto.format_summary(s))

    def test_stop_secondary_above_ten_percent_is_hard_stop(self):
        s = lto.score(make_rows(wall_ratios={("random", 3): 1.120}), REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertEqual(s["layout_check_cells"], [])
        self.assertTrue(any("hard STOP" in f for f in s["findings"]))

    def test_stop_when_wikidata_rss_fails_reduction(self):
        s = lto.score(make_rows(rss_ratios={("wikidata", 2): 0.920}), REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 4: wikidata/2/mibz2" in f for f in s["findings"]))

    def test_pass_other_rss_up_to_110_and_lists_above_102(self):
        s = lto.score(make_rows(rss_ratios={("text", 1): 1.050}), REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "PASS", s["findings"])
        self.assertTrue(any("text/1/mibz2=" in x for x in s["listed_rss_above_102"]))
        self.assertIn("non-wikidata RSS > 1.020:", lto.format_summary(s))

    def test_stop_when_other_rss_exceeds_110(self):
        s = lto.score(make_rows(rss_ratios={("text", 1): 1.110}), REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 4: text/1/mibz2" in f for f in s["findings"]))

    def test_void_guards(self):
        rows = make_rows()
        self.assertEqual(
            lto.score(rows, REFS, cand_exe=CAND, distinct_binaries=False)["verdict"], "VOID"
        )
        self.assertEqual(lto.score(rows, REFS, cand_exe=CAND, quota_ok=False)["verdict"], "VOID")
        self.assertEqual(lto.score(rows, REFS, cand_exe=CAND, source_ok=False)["verdict"], "VOID")
        self.assertEqual(lto.score(rows, REFS, cand_exe=CAND, identity_ok=False)["verdict"], "VOID")
        self.assertEqual(lto.score(rows, REFS, cand_exe=CAND, parity_ok=False)["verdict"], "VOID")
        self.assertEqual(
            lto.score(rows, REFS, cand_exe=CAND, built_from_source=False)["verdict"], "VOID"
        )

    def test_missing_or_mismatched_hashes_raise_invalid_run(self):
        # Removing `hash` from every reference and all 504 timed rows must fail closed (never PASS).
        no_hash_refs = {
            k: {fk: fv for fk, fv in v.items() if fk != "hash"} for k, v in REFS.items()
        }
        no_hash_rows = [{k: v for k, v in r.items() if k != "hash"} for r in make_rows()]
        with self.assertRaises(lto.InvalidRun):
            lto.score(no_hash_rows, no_hash_refs, cand_exe=CAND)

        # Removing `hash` from a single timed row while refs retain `hash` must fail closed.
        one_missing = make_rows()
        one_missing[17].pop("hash")
        with self.assertRaises(lto.InvalidRun):
            lto.score(one_missing, REFS, cand_exe=CAND)

        # Mismatched `hash` on a single timed row must fail closed.
        one_bad = make_rows()
        one_bad[31]["hash"] = "wronghash"
        with self.assertRaises(lto.InvalidRun):
            lto.score(one_bad, REFS, cand_exe=CAND)


def write_valid_archive(out: Path) -> None:
    """Create a complete, valid registered run archive fixture (including 42 parity.jsonl rows)."""
    out.mkdir(parents=True, exist_ok=True)
    lto.save(
        out / "provenance.json",
        {
            "base": lto.BASE,
            "head": "a" * 40,
            "dirty": False,
            "decoder_diff": list(lto.CANDIDATE_FILES),
            "decoder_diff_matches": True,
            "smoke": False,
            "strict_i9": True,
            "built_from_source": True,
            "external_binaries": {"base": False, "cand": False, "windows": False},
            "features": "",
            "rounds": lto.ROUNDS,
            "settle_s": lto.SETTLE_S,
            "prespin_ms": lto.PRESPIN_MS,
            "cells": [list(c) for c in lto.CELLS],
        },
    )
    lto.save(
        out / "binaries.json",
        {
            "features": "",
            "built_from_source": True,
            "external_binaries": {"base": False, "cand": False, "windows": False},
            "base": {"path": "/tmp/base-ab", "sha256": "1" * 64, "source": "built"},
            "cand": {"path": CAND, "sha256": "2" * 64, "source": "built"},
            "windows": {"path": "/tmp/base-windows", "sha256": "3" * 64, "source": "built"},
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
    with (out / "parity.jsonl").open("w", encoding="utf-8") as fh:
        for corpus, k, arm_name in lto.CELLS:
            ref = REFS[corpus]
            for side in ("base", "cand"):
                fh.write(
                    json.dumps(
                        {
                            "side": side,
                            "arm_name": arm_name,
                            "corpus": corpus,
                            "k": k,
                            "out": ref["out"],
                            "sha256": ref["sha256"],
                            "hash": ref["hash"],
                            "err": "",
                        },
                        allow_nan=False,
                    )
                    + "\n"
                )
    with (out / "runs.jsonl").open("w", encoding="utf-8") as fh:
        for row in make_rows():
            fh.write(json.dumps(row, allow_nan=False) + "\n")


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

    def test_score_dir_passes_valid_and_voids_features_and_zero_insns(self):
        with tempfile.TemporaryDirectory() as td:
            out = Path(td) / "run"
            write_valid_archive(out)
            self.assertEqual(lto.score_dir(out)["verdict"], "PASS")

            # Non-empty features -> VOID.
            prov = json.loads((out / "provenance.json").read_text(encoding="utf-8"))
            prov["features"] = "forward-anchor-lanes"
            lto.save(out / "provenance.json", prov)
            self.assertEqual(lto.score_dir(out)["verdict"], "VOID")
            prov["features"] = ""
            lto.save(out / "provenance.json", prov)

            # Zero instructions in identity.json -> VOID.
            ident = json.loads((out / "identity.json").read_text(encoding="utf-8"))
            ident["cand"]["lanes_walk"]["instructions"] = 0
            lto.save(out / "identity.json", ident)
            self.assertEqual(lto.score_dir(out)["verdict"], "VOID")

    def test_score_dir_voids_missing_incomplete_or_mismatched_parity_log(self):
        with tempfile.TemporaryDirectory() as td:
            # Missing parity.jsonl -> VOID.
            out_missing = Path(td) / "missing"
            write_valid_archive(out_missing)
            (out_missing / "parity.jsonl").unlink()
            res = lto.score_dir(out_missing)
            self.assertEqual(res["verdict"], "VOID")
            self.assertIn("parity.jsonl", res["reason"])

            # Incomplete parity.jsonl (41 of 42 rows) -> VOID.
            out_short = Path(td) / "short"
            write_valid_archive(out_short)
            lines = (out_short / "parity.jsonl").read_text(encoding="utf-8").splitlines()
            self.assertEqual(len(lines), 42)
            (out_short / "parity.jsonl").write_text("\n".join(lines[:-1]) + "\n", encoding="utf-8")
            res = lto.score_dir(out_short)
            self.assertEqual(res["verdict"], "VOID")
            self.assertIn("41 of 42", res["reason"])

            # SHA-256 mismatch in parity.jsonl -> VOID.
            out_sha = Path(td) / "bad_sha"
            write_valid_archive(out_sha)
            rows = [json.loads(ln) for ln in lines]
            rows[5]["sha256"] = "0" * 64
            (out_sha / "parity.jsonl").write_text(
                "\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8"
            )
            self.assertEqual(lto.score_dir(out_sha)["verdict"], "VOID")

            # Output length mismatch in parity.jsonl -> VOID.
            out_len = Path(td) / "bad_len"
            write_valid_archive(out_len)
            rows = [json.loads(ln) for ln in lines]
            rows[7]["out"] = 999
            (out_len / "parity.jsonl").write_text(
                "\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8"
            )
            self.assertEqual(lto.score_dir(out_len)["verdict"], "VOID")

            # Missing hashes in refs.json and runs.jsonl -> InvalidRun / CLI exit 1 VOID.
            out_no_hash = Path(td) / "no_hash"
            write_valid_archive(out_no_hash)
            no_hash_refs = {
                k: {fk: fv for fk, fv in v.items() if fk != "hash"} for k, v in REFS.items()
            }
            lto.save(out_no_hash / "refs.json", no_hash_refs)
            no_hash_rows = [{k: v for k, v in r.items() if k != "hash"} for r in make_rows()]
            (out_no_hash / "runs.jsonl").write_text(
                "\n".join(json.dumps(r) for r in no_hash_rows) + "\n", encoding="utf-8"
            )
            with self.assertRaises(lto.InvalidRun):
                lto.score_dir(out_no_hash)
            self.assertEqual(lto.main(["score", str(out_no_hash)]), 1)
            self.assertTrue(
                (out_no_hash / "outcome.txt").read_text(encoding="utf-8").startswith("VOID:")
            )

    def test_external_binaries_rejected_for_registered_run_and_score_dir(self):
        with tempfile.TemporaryDirectory() as td:
            fake_exe = Path(td) / "fake-ab"
            fake_exe.write_text("#!/bin/sh\n", encoding="utf-8")

            # Registered run() rejects --base-ab, --cand-ab, and --windows-exe immediately.
            for kw in (
                {"prebuilt_base": fake_exe},
                {"prebuilt_cand": fake_exe},
                {"prebuilt_windows": fake_exe},
            ):
                out = Path(td) / f"reg-{next(iter(kw))}"
                with self.assertRaises(lto.InvalidRun):
                    lto.run(out, **kw)

            # score_dir() VOIDs archives built with external binaries or missing build provenance.
            out_ext = Path(td) / "ext-archive"
            write_valid_archive(out_ext)
            bins = json.loads((out_ext / "binaries.json").read_text(encoding="utf-8"))
            bins["built_from_source"] = False
            bins["external_binaries"]["cand"] = True
            bins["cand"]["source"] = "external"
            lto.save(out_ext / "binaries.json", bins)
            res = lto.score_dir(out_ext)
            self.assertEqual(res["verdict"], "VOID")
            self.assertIn("external", res["reason"])

            out_legacy = Path(td) / "missing-build-meta"
            write_valid_archive(out_legacy)
            prov = json.loads((out_legacy / "provenance.json").read_text(encoding="utf-8"))
            prov.pop("built_from_source")
            lto.save(out_legacy / "provenance.json", prov)
            self.assertEqual(lto.score_dir(out_legacy)["verdict"], "VOID")

    def test_registration_and_just_recipe_match(self):
        self.assertEqual(lto.DEFAULT_FEATURES, "")
        reg = lto.REGISTRATION.read_text(encoding="utf-8")
        self.assertIn(lto.BASE, reg)
        self.assertIn("--settle 2", reg)
        self.assertIn("1.050", reg)
        self.assertIn("1.100", reg)
        self.assertIn("0.900", reg)
        self.assertIn("1.020", reg)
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
