"""Unit tests for bench/scanner_post_a3_i9.py's frozen C6 scoring, quota, source, and identity guards."""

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

import scanner_post_a3_i9 as pa3  # noqa: E402

CAND = "/tmp/cand-ab"
REFS = {
    name: {"out": 1000, "sha256": "deadbeef", "hash": "h0"}
    for name in ("wikidata", *pa3.GUARD_CORPORA)
}


def make_rows(
    *,
    wall_ratios: dict[tuple[str, int, str], float] | None = None,
    rss_ratios: dict[tuple[str, int, str], float] | None = None,
    scan_ratios: dict[tuple[str, int, str], float] | None = None,
    rounds: int = pa3.ROUNDS,
    cells: tuple[tuple[str, int, str], ...] = pa3.CELLS,
    jitter: float = 0.002,
) -> list[dict]:
    wall_ratios = wall_ratios or {}
    rss_ratios = rss_ratios or {}
    scan_ratios = scan_ratios or {}
    rows: list[dict] = []
    for corpus, k, arm_name in cells:
        default_wall = 0.960 if (corpus == "wikidata" and k in (8, 10)) else 0.995
        default_scan = 0.900 if corpus in pa3.SCAN_WIN_GUARDS else 0.930
        w_ratio = wall_ratios.get((corpus, k, arm_name), default_wall)
        r_ratio = rss_ratios.get((corpus, k, arm_name), 1.000)
        s_ratio = scan_ratios.get((corpus, k, arm_name), default_scan)
        for r in range(rounds):
            base_w = 1.0 + jitter * ((r * 7) % 5 - 2)
            cand_w = base_w * w_ratio * (1 + jitter * (-1) ** (r // 2) / 4)
            base_scan = 0.300 + 0.002 * (r % 3)
            cand_scan = base_scan * s_ratio
            t_base = f"mibz2-0=0.50 mibz2-scan={base_scan:.4f} main=0.01" if k > 1 else "main=1.00"
            t_cand = f"mibz2-0=0.48 mibz2-scan={cand_scan:.4f} main=0.01" if k > 1 else "main=0.98"
            arms = [
                (arm_name, base_w, base_w * k, 100_000.0, t_base),
                (f"{arm_name}@{CAND}", cand_w, cand_w * k, 100_000.0 * r_ratio, t_cand),
            ]
            if r % 2:
                arms.reverse()
            for arm, wall, cpu, kib, tcpu in arms:
                rows.append(
                    {
                        "arm": arm,
                        "corpus": corpus,
                        "threads": k,
                        "round": r,
                        "wall": wall,
                        "cpu": cpu,
                        "rss_kb": kib,
                        "thread_cpu": tcpu,
                        "out": 1000,
                        "hash": "h0",
                        "err": "",
                    }
                )
    return rows


class ScoreTests(unittest.TestCase):
    def test_pass_when_all_frozen_criteria_hold(self):
        s = pa3.score(make_rows(), REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "PASS", s["findings"])

    def test_pass_when_either_8t_or_10t_hits_wall_threshold(self):
        rows = make_rows(
            wall_ratios={("wikidata", 8, "mibz2"): 0.985, ("wikidata", 10, "mibz2"): 0.965}
        )
        s = pa3.score(rows, REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "PASS", s["findings"])

    def test_stop_when_neither_8t_nor_10t_hits_wall_threshold(self):
        rows = make_rows(
            wall_ratios={("wikidata", 8, "mibz2"): 0.980, ("wikidata", 10, "mibz2"): 0.980}
        )
        s = pa3.score(rows, REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 1: neither wikidata 8T" in f for f in s["findings"]))

    def test_stop_when_wikidata_scan_cpu_exceeds_0965(self):
        rows = make_rows(scan_ratios={("wikidata", 8, "mibz2"): 0.970})
        s = pa3.score(rows, REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("wikidata/8 mibz2-scan CPU" in f for f in s["findings"]))

    def test_stop_when_records_or_random_scan_cpu_exceeds_0920(self):
        rows = make_rows(scan_ratios={("records", 8, "mibz2"): 0.935})
        s = pa3.score(rows, REFS, cand_exe=CAND)
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("records/8/mibz2 mibz2-scan CPU" in f for f in s["findings"]))

    def test_stop_when_rss_or_guard_wall_exceeds_1010(self):
        s1 = pa3.score(make_rows(rss_ratios={("wikidata", 8, "mibz2"): 1.015}), REFS, cand_exe=CAND)
        self.assertEqual(s1["verdict"], "STOP")
        self.assertTrue(any("rule 2: wikidata/8/mibz2" in f for f in s1["findings"]))

        s2 = pa3.score(make_rows(wall_ratios={("text", 1, "mibz2"): 1.015}), REFS, cand_exe=CAND)
        self.assertEqual(s2["verdict"], "STOP")
        self.assertTrue(any("rule 3: text/1/mibz2" in f for f in s2["findings"]))

    def test_void_guards(self):
        rows = make_rows()
        for kw in (
            {"distinct_binaries": False},
            {"host_ok": False},
            {"quota_ok": False},
            {"source_ok": False},
            {"identity_ok": False},
        ):
            self.assertEqual(pa3.score(rows, REFS, cand_exe=CAND, **kw)["verdict"], "VOID")
        with self.assertRaises(pa3.InvalidRun):
            pa3.score(rows[:-1], REFS, cand_exe=CAND)


class IdentityAndEnvTests(unittest.TestCase):
    def test_identity_fails_closed_on_zero_instructions_or_vzeroupper(self):
        good = {
            "base": {
                "decode_runs": {"instructions": 4000, "vzeroupper": 0, "shlx": 48, "shrx": 12}
            },
            "cand": {
                "decode_runs": {"instructions": 2282, "vzeroupper": 0, "shlx": 30, "shrx": 30},
                "build_table": {"instructions": 1955, "vzeroupper": 28, "vpaddd": 12},
            },
        }
        self.assertTrue(pa3._identity_info_ok(good))

        # 0 instructions in decode or build -> VOID (fail-closed)
        zero_cand = json.loads(json.dumps(good))
        zero_cand["cand"]["decode_runs"]["instructions"] = 0
        self.assertFalse(pa3._identity_info_ok(zero_cand))

        zero_build = json.loads(json.dumps(good))
        zero_build["cand"]["build_table"]["instructions"] = 0
        self.assertFalse(pa3._identity_info_ok(zero_build))

        # Any vzeroupper in decode -> fail-closed
        vzu = json.loads(json.dumps(good))
        vzu["cand"]["decode_runs"]["vzeroupper"] = 1
        self.assertFalse(pa3._identity_info_ok(vzu))

        # 0 vpaddd in AVX2 table builder -> fail-closed
        no_vpaddd = json.loads(json.dumps(good))
        no_vpaddd["cand"]["build_table"]["vpaddd"] = 0
        self.assertFalse(pa3._identity_info_ok(no_vpaddd))

    def test_disassemble_unique_rejects_empty_output(self):
        with (
            mock.patch.object(
                pa3,
                "_nm_symbol_pairs",
                return_value=[
                    ("_RNv...decode_runs_compact_bmi2", "mibz2::block::decode_runs_compact_bmi2")
                ],
            ),
            mock.patch.object(pa3, "output", return_value="file format elf64-x86-64\n"),
        ):
            with self.assertRaises(pa3.InvalidRun):
                pa3._disassemble_unique(Path("/tmp/fake"), pa3.DECODE_BMI2_SYM, "decode")

    def test_check_no_quota_scalar_and_dict_shapes(self):
        pa3.check_no_quota({"cpu_quota": None})
        pa3.check_no_quota({"cpu_quota": {"state": "unlimited", "cpus": None}})
        for bad in (
            {},
            {"cpu_quota": 2.0},
            {"cpu_quota": {"state": "limited", "cpus": 2.0}},
            {"cpu_quota": {"state": "unlimited", "cpus": 2.0}},
        ):
            with self.assertRaises(pa3.InvalidRun):
                pa3.check_no_quota(bad)

    def test_check_baseline_env_rejects_rustflags(self):
        pa3.check_baseline_env({"PATH": "/usr/bin"})
        for key in ("RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS", "CARGO_PROFILE_RELEASE_LTO"):
            with self.assertRaises(pa3.InvalidRun):
                pa3.check_baseline_env({key: "-C target-cpu=native"})

    def test_sanitize_json_and_score_dir_void_on_smoke(self):
        self.assertEqual(
            pa3._sanitize_json({"x": math.nan, "y": [math.inf]}), {"x": None, "y": [None]}
        )
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            rows = make_rows()
            pa3.save(
                out / "provenance.json",
                {
                    "base": pa3.BASE,
                    "dirty": False,
                    "decoder_diff_matches": True,
                    "smoke": True,
                    "strict_i9": False,
                    "rounds": pa3.ROUNDS,
                    "settle_s": pa3.SETTLE_S,
                    "prespin_ms": pa3.PRESPIN_MS,
                    "cells": [list(c) for c in pa3.CELLS],
                },
            )
            pa3.save(out / "binaries.json", {"cand": {"path": CAND}, "distinct_binaries": True})
            pa3.save(out / "refs.json", REFS)
            pa3.save(out / "env-facts.json", {"cpu_quota": None})
            pa3.save(
                out / "identity.json",
                {
                    "identity_ok": True,
                    "base": {
                        "decode_runs": {
                            "instructions": 4000,
                            "vzeroupper": 0,
                            "shlx": 48,
                            "shrx": 12,
                        }
                    },
                    "cand": {
                        "decode_runs": {
                            "instructions": 2282,
                            "vzeroupper": 0,
                            "shlx": 30,
                            "shrx": 30,
                        },
                        "build_table": {"instructions": 1955, "vzeroupper": 28, "vpaddd": 12},
                    },
                },
            )
            (out / "runs.jsonl").write_text(
                "\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8"
            )
            res = pa3.score_dir(out)
            self.assertEqual(res["verdict"], "VOID")
            self.assertIn("host is not unrestricted i9-10900K", res["reason"])

            # Flip to registered i9 provenance -> PASS; zero out instructions -> VOID.
            prov = json.loads((out / "provenance.json").read_text(encoding="utf-8"))
            prov["smoke"] = False
            prov["strict_i9"] = True
            pa3.save(out / "provenance.json", prov)
            self.assertEqual(pa3.score_dir(out)["verdict"], "PASS")

            ident = json.loads((out / "identity.json").read_text(encoding="utf-8"))
            ident["cand"]["decode_runs"]["instructions"] = 0
            pa3.save(out / "identity.json", ident)
            self.assertEqual(pa3.score_dir(out)["verdict"], "VOID")


class SourceCheckTests(unittest.TestCase):
    def test_check_source_accepts_owned_paths_only(self):
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)

            def git(*args: str) -> str:
                return subprocess.run(
                    ["git", "-c", "user.name=t", "-c", "user.email=t@t", *args],
                    cwd=tmp,
                    check=True,
                    capture_output=True,
                    text=True,
                ).stdout.strip()

            git("init", "-q")
            (tmp / "src").mkdir()
            for rel in ("src/block.rs", "src/huff.rs", "src/other.rs"):
                (tmp / rel).write_text("base\n", encoding="utf-8")
            git("add", "-A")
            git("commit", "-qm", "base")
            base = git("rev-parse", "HEAD")

            (tmp / "src/block.rs").write_text("cand\n", encoding="utf-8")
            (tmp / "src/huff.rs").write_text("cand\n", encoding="utf-8")
            git("add", "-A")
            git("commit", "-qm", "cand")
            info = pa3.check_source(tmp, base)
            self.assertTrue(info["decoder_diff_matches"])
            self.assertEqual(info["decoder_diff"], ["src/block.rs", "src/huff.rs"])

            (tmp / "src/other.rs").write_text("bad\n", encoding="utf-8")
            git("add", "-A")
            git("commit", "-qm", "bad")
            with self.assertRaises(pa3.InvalidRun):
                pa3.check_source(tmp, base)


if __name__ == "__main__":
    unittest.main()
