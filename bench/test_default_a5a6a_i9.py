"""Unit tests for bench/default_a5a6a_i9.py's frozen scoring, quota, env, JSON, and source checks."""

from __future__ import annotations

import json
import math
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

import default_a5a6a_i9 as da  # noqa: E402

CAND = "/tmp/cand-ab"
REFS = {name: {"out": 1000, "sha256": "x", "hash": "h"} for name in ("wikidata", *da.GUARD_CORPORA)}


def rows_for(ratios=None, rss=None, rounds=da.ROUNDS, cells=da.CELLS, jitter=0.003):
    """Synthetic paired rows: candidate wall = base * ratio (default 1.0), small jitter."""
    ratios, rss = ratios or {}, rss or {}
    out = []
    for corpus, k in cells:
        arm_name = da.arm_for_threads(k)
        for r in range(rounds):
            base = 1.0 + jitter * ((r * 7) % 5 - 2)
            cand = base * ratios.get((corpus, k), 1.0) * (1 + jitter * (-1) ** (r // 2) / 4)
            base_kib = 30_000.0 if k == 1 else 60_000.0
            arms = [
                (arm_name, base, base_kib),
                (f"{arm_name}@{CAND}", cand, base_kib * rss.get((corpus, k), 1.0)),
            ]
            if r % 2:
                arms.reverse()
            for arm, wall, kib in arms:
                out.append(
                    {
                        "arm": arm,
                        "corpus": corpus,
                        "threads": k,
                        "round": r,
                        "wall": wall,
                        "rss_kb": kib,
                        "out": 1000,
                        "hash": "h",
                        "err": "",
                    }
                )
    return out


class Score(unittest.TestCase):
    def verdict(self, **kw):
        return da.score(rows_for(**kw), REFS, cand_exe=CAND)

    def test_pass_when_wikidata_1w_and_8w_meet_bars(self):
        s = self.verdict(ratios={("wikidata", 1): 0.93, ("wikidata", 8): 0.94})
        self.assertEqual(s["verdict"], "PASS", s["findings"])
        self.assertIn("wikidata/1", s["primary_gains"])
        self.assertIn("wikidata/8", s["primary_gains"])

    def test_stop_if_wikidata_1w_misses_4pct_floor(self):
        s = self.verdict(ratios={("wikidata", 1): 0.975, ("wikidata", 8): 0.94})
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("wikidata/1" in f for f in s["findings"]))

    def test_stop_if_wikidata_8w_does_not_beat_1(self):
        s = self.verdict(ratios={("wikidata", 1): 0.93, ("wikidata", 8): 1.00})
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("wikidata/8" in f for f in s["findings"]))

    def test_stop_on_primary_loss(self):
        s = self.verdict(ratios={("wikidata", 1): 0.93, ("wikidata", 8): 0.94, ("text", 8): 1.03})
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("rule 2: text/8" in f for f in s["findings"]))

    def test_stop_on_guard_regression_above_1_020_ci_lo(self):
        s = self.verdict(ratios={("wikidata", 1): 0.93, ("wikidata", 8): 0.94, ("runs", 1): 1.03})
        self.assertEqual(s["verdict"], "STOP")
        self.assertTrue(any("guard runs/1" in f for f in s["findings"]))

    def test_calibrated_rss_bounds(self):
        # k=1 within +0.25 MiB (256 KiB) passes even if ratio slightly > 1.005 on small base
        ok_1w = self.verdict(
            ratios={("wikidata", 1): 0.93, ("wikidata", 8): 0.94},
            rss={("pattern", 1): 1.007},  # +210 KiB on 30_000 KiB base <= 256 KiB
        )
        self.assertEqual(ok_1w["verdict"], "PASS", ok_1w["findings"])

        # k=1 exceeding both 1.005x and +256 KiB stops
        bad_1w = self.verdict(
            ratios={("wikidata", 1): 0.93, ("wikidata", 8): 0.94},
            rss={("wikidata", 1): 1.015},  # +450 KiB > 256 KiB
        )
        self.assertEqual(bad_1w["verdict"], "STOP")
        self.assertTrue(any("rule 4: wikidata/1" in f for f in bad_1w["findings"]))

        # k=8 primary allows up to 1.030x; > 1.030x stops
        ok_mt_p = self.verdict(
            ratios={("wikidata", 1): 0.93, ("wikidata", 8): 0.94},
            rss={("wikidata", 8): 1.025},
        )
        self.assertEqual(ok_mt_p["verdict"], "PASS", ok_mt_p["findings"])
        bad_mt_p = self.verdict(
            ratios={("wikidata", 1): 0.93, ("wikidata", 8): 0.94},
            rss={("wikidata", 8): 1.035},
        )
        self.assertEqual(bad_mt_p["verdict"], "STOP")

        # k=8 secondary allows up to 1.050x; > 1.050x stops
        ok_mt_s = self.verdict(
            ratios={("wikidata", 1): 0.93, ("wikidata", 8): 0.94},
            rss={("random", 8): 1.045},
        )
        self.assertEqual(ok_mt_s["verdict"], "PASS", ok_mt_s["findings"])
        bad_mt_s = self.verdict(
            ratios={("wikidata", 1): 0.93, ("wikidata", 8): 0.94},
            rss={("random", 8): 1.055},
        )
        self.assertEqual(bad_mt_s["verdict"], "STOP")

    def test_void_on_incomplete_duplicate_or_mismatch(self):
        rows = rows_for()
        with self.assertRaises(da.InvalidRun):
            da.score(rows[:-1], REFS, cand_exe=CAND)
        with self.assertRaises(da.InvalidRun):
            da.score(rows + rows[:1], REFS, cand_exe=CAND)
        bad = [dict(r) for r in rows]
        bad[5]["hash"] = "other"
        with self.assertRaises(da.InvalidRun):
            da.score(bad, REFS, cand_exe=CAND)


class GuardsAndSanitization(unittest.TestCase):
    def test_check_no_quota_scalar_and_dict_fail_closed(self):
        da.check_no_quota({"cpu_quota": None})
        da.check_no_quota({"cpu_quota": {"state": "unlimited", "cpus": None}})
        for bad in (
            {},
            {"cpu_quota": 2.0},
            {"cpu_quota": {"state": "limited", "cpus": 2.0}},
            {"cpu_quota": {"state": "unlimited", "cpus": 4.0}},
            {"cpu_quota": {"state": "unknown", "cpus": None}},
            {"cpu_quota": "unlimited"},
        ):
            with self.assertRaises(da.InvalidRun):
                da.check_no_quota(bad)

    def test_check_baseline_env_rejects_rustflags_and_profile_overrides(self):
        da.check_baseline_env({})
        for var in (
            "RUSTFLAGS",
            "CARGO_BUILD_RUSTFLAGS",
            "CARGO_ENCODED_RUSTFLAGS",
            "CARGO_PROFILE_RELEASE_LTO",
            "CARGO_PROFILE_RELEASE_CODEGEN_UNITS",
            "CARGO_PROFILE_RELEASE_OPT_LEVEL",
            "CARGO_PROFILE_RELEASE_DEBUG",
        ):
            with self.assertRaises(da.InvalidRun):
                da.check_baseline_env({var: "1"})

    def test_sanitize_json_strips_non_finite_floats(self):
        sanitized = da._sanitize_json(
            {"a": 1.5, "b": math.nan, "c": [math.inf, -math.inf, {"d": 0.0}]}
        )
        self.assertEqual(sanitized, {"a": 1.5, "b": None, "c": [None, None, {"d": 0.0}]})
        encoded = json.dumps(sanitized, allow_nan=False)
        self.assertIn('"b": null', encoded)

    def test_symbol_regexes_match_rust_v0_demangled_names(self):
        self.assertIsNotNone(
            da.PROCESS_CHUNK_RE.search("mibz2::open::process_chunk_slot8::<true, true>")
        )
        self.assertIsNotNone(
            da.PROCESS_CHUNK_RE.search("mibz2::open::process_chunk_slot8<true, true>")
        )
        self.assertIsNone(
            da.PROCESS_CHUNK_RE.search("mibz2::open::process_chunk_slot8::<false, true>")
        )
        self.assertIsNotNone(da.TAKE_THICK_RE.search("mibz2::open::take_thick"))
        self.assertIsNotNone(
            da.PUSH_SLOW_RE.search("<mibz2::open::outq::OutQMeta<1008, 1024>>::push_slow")
        )
        self.assertIsNotNone(
            da.PUSH_SLOW_RE.search("mibz2::open::outq::OutQMeta<1008, 1024>::push_slow")
        )
        self.assertIsNone(
            da.PUSH_SLOW_RE.search("<mibz2::open::outq::QueuesOf<1008, 1024>>::push_slow")
        )


class ScoreDir(unittest.TestCase):
    VALID_IDENT = {
        "base_has_slot8": False,
        "hygiene_ok": True,
        "cand": {
            "process_chunk_slot8": {
                "symbol": "mibz2::open::process_chunk_slot8::<true, true>",
                "instructions": 122,
                "vzeroupper": 0,
                "ymm": 0,
            },
            "take_thick": {
                "symbol": "mibz2::open::take_thick",
                "instructions": 260,
                "vzeroupper": 0,
                "ymm": 0,
            },
            "push_slow": {
                "symbol": "<mibz2::open::outq::OutQMeta<1008, 1024>>::push_slow",
                "instructions": 365,
                "vzeroupper": 0,
                "ymm": 0,
            },
        },
    }

    def _make_archive(self, tmp: Path, **overrides):
        prov = {
            "base": da.BASE,
            "head": "1" * 40,
            "decoder_diff": sorted(da.CANDIDATE_FILES),
            "smoke": False,
            "strict_i9": True,
            "rounds": da.ROUNDS,
            "settle_s": da.SETTLE_S,
            "prespin_ms": da.PRESPIN_MS,
            "wikidata_counts": list(da.WIKIDATA_COUNTS),
            "guard_corpora": list(da.GUARD_CORPORA),
            "guard_counts": list(da.GUARD_COUNTS),
        }
        prov.update(overrides.get("prov", {}))
        da.save(tmp / "provenance.json", prov)
        da.save(tmp / "refs.json", REFS)
        da.save(
            tmp / "binaries.json",
            overrides.get(
                "bins",
                {"distinct_binaries": True, "cand": {"path": CAND}, "base": {"path": "/tmp/base"}},
            ),
        )
        da.save(
            tmp / "identity.json",
            overrides.get("ident", self.VALID_IDENT),
        )
        da.save(
            tmp / "env-facts.json",
            overrides.get("facts", {"cpu_quota": {"state": "unlimited", "cpus": None}}),
        )
        rows = rows_for(ratios={("wikidata", 1): 0.93, ("wikidata", 8): 0.94})
        (tmp / "runs.jsonl").write_text(
            "\n".join(json.dumps(r, allow_nan=False) for r in rows) + "\n", encoding="utf-8"
        )

    def test_score_dir_passes_valid_archive(self):
        with tempfile.TemporaryDirectory() as td:
            p = Path(td)
            self._make_archive(p)
            res = da.score_dir(p)
            self.assertEqual(res["verdict"], "PASS", res.get("findings"))
            self.assertEqual(da.main(["score", str(p)]), 0)

    def test_score_dir_voids_smoke_quota_identity_and_identical_binaries(self):
        with tempfile.TemporaryDirectory() as td:
            p = Path(td)
            self._make_archive(p, prov={"smoke": True})
            self.assertEqual(da.score_dir(p)["verdict"], "VOID")
            self.assertEqual(da.main(["score", str(p)]), 1)

            self._make_archive(p, facts={"cpu_quota": {"state": "limited", "cpus": 2.0}})
            self.assertEqual(da.score_dir(p)["verdict"], "VOID")

            self._make_archive(p, bins={"distinct_binaries": False, "cand": {"path": CAND}})
            self.assertEqual(da.score_dir(p)["verdict"], "VOID")

            self._make_archive(p, prov={"settle_s": "0"})
            self.assertEqual(da.score_dir(p)["verdict"], "VOID")

            empty_ident = {
                **self.VALID_IDENT,
                "cand": {
                    **self.VALID_IDENT["cand"],
                    "take_thick": {
                        "symbol": "mibz2::open::take_thick",
                        "instructions": 0,
                        "vzeroupper": 0,
                        "ymm": 0,
                    },
                },
            }
            self._make_archive(p, ident=empty_ident)
            self.assertEqual(da.score_dir(p)["verdict"], "VOID")


class Source(unittest.TestCase):
    def repo(self):
        tmp = Path(tempfile.mkdtemp())

        def git(*a):
            return subprocess.run(
                ["git", "-c", "user.name=t", "-c", "user.email=t@t", *a],
                cwd=tmp,
                check=True,
                capture_output=True,
                text=True,
            ).stdout.strip()

        git("init", "-q")
        (tmp / "src/open").mkdir(parents=True)
        for f in (*da.CANDIDATE_FILES, "src/lib.rs", "Cargo.toml"):
            (tmp / f).write_text("a\n")
        git("add", "-A")
        git("commit", "-qm", "base")
        return tmp, git, git("rev-parse", "HEAD")

    def test_accepts_exact_candidate_files_and_shallow_clone(self):
        src, git, base = self.repo()
        for f in da.CANDIDATE_FILES:
            (src / f).write_text("b\n")
        git("add", "-A")
        git("commit", "-qm", "cand")
        self.assertEqual(da.check_source(src, base)["decoder_diff"], sorted(da.CANDIDATE_FILES))

        git("config", "uploadpack.allowAnySHA1InWant", "true")
        dst = Path(tempfile.mkdtemp()) / "clone"
        subprocess.run(
            ["git", "clone", "-q", "--depth", "1", f"file://{src}", str(dst)],
            check=True,
            capture_output=True,
        )
        info = da.check_source(dst, base)
        self.assertTrue(info["shallow"])
        self.assertIsNone(info["ancestry_checked"])
        self.assertEqual(info["decoder_diff"], sorted(da.CANDIDATE_FILES))

    def test_refuses_dirty_or_extra_decoder_changes(self):
        tmp, git, base = self.repo()
        for f in (*da.CANDIDATE_FILES, "src/lib.rs"):
            (tmp / f).write_text("b\n")
        git("add", "-A")
        git("commit", "-qm", "extra")
        with self.assertRaises(da.InvalidRun):
            da.check_source(tmp, base)

        (tmp / "src/lib.rs").write_text("dirty\n")
        with self.assertRaises(da.InvalidRun):
            da.check_source(tmp, base)


class Registration(unittest.TestCase):
    def test_constants_match_registration(self):
        text = da.REGISTRATION.read_text(encoding="utf-8")
        self.assertIn(da.BASE, text)
        self.assertIn("16 paired rounds", text)
        self.assertIn("0.960", text)
        self.assertIn("1.020", text)
        self.assertIn("1.005", text)
        self.assertIn("1.030", text)
        self.assertIn("1.050", text)
        self.assertEqual(da.ROUNDS, 16)
        self.assertEqual(da.SETTLE_S, "2")
        self.assertEqual(len(da.CELLS), 16)


if __name__ == "__main__":
    unittest.main()
