#!/usr/bin/env python3
"""Unit tests for the hardened frozen C6 i9 recipe `bench/mtf_fold_i9.py`."""

from __future__ import annotations

import json
import math
from pathlib import Path
import sys
import tempfile
import unittest

BENCH_DIR = Path(__file__).resolve().parent
if str(BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(BENCH_DIR))

import mtf_fold_i9 as mf  # noqa: E402

CAND_EXE = "/tmp/cand-ab"
REFS = {
    c: {"out": 1000 + i, "hash": f"h{i:016x}", "sha256": f"{i:064x}"}
    for i, c in enumerate(("wikidata", *mf.GUARD_CORPORA))
}


def make_rows(
    *,
    overrides: dict[tuple[str, int], tuple[float, float]] | None = None,
    rounds: int = mf.ROUNDS,
    wikidata_counts: tuple[int, ...] = mf.WIKIDATA_COUNTS,
    guard_corpora: tuple[str, ...] = mf.GUARD_CORPORA,
    guard_counts: tuple[int, ...] = mf.GUARD_COUNTS,
) -> list[dict]:
    overrides = overrides or {}
    cells = tuple(("wikidata", k) for k in wikidata_counts) + tuple(
        (g, k) for g in guard_corpora for k in guard_counts
    )
    rows: list[dict] = []
    for corpus, k in cells:
        w_ratio, r_ratio = overrides.get(
            (corpus, k),
            (0.92, 0.995) if (corpus == "wikidata" and k == 1) else (0.995, 1.000),
        )
        arm_prefix = mf.arm_for_threads(k)
        ref = REFS[corpus]
        for r in range(rounds):
            jitter = 1.0 + 0.001 * ((r % 3) - 1)
            base_row = {
                "corpus": corpus,
                "threads": k,
                "round": r,
                "arm": arm_prefix,
                "wall": 1.0 * jitter,
                "rss_kb": 40_000.0,
                "out": ref["out"],
                "hash": ref["hash"],
                "err": "",
                "cycles_per_ref": 1.0,
            }
            cand_row = {
                "corpus": corpus,
                "threads": k,
                "round": r,
                "arm": f"{arm_prefix}@{CAND_EXE}",
                "wall": 1.0 * jitter * w_ratio,
                "rss_kb": 40_000.0 * r_ratio,
                "out": ref["out"],
                "hash": ref["hash"],
                "err": "",
                "cycles_per_ref": 1.0,
            }
            rows.extend([base_row, cand_row] if r % 2 == 0 else [cand_row, base_row])
    return rows


class DecisionRuleTests(unittest.TestCase):
    def test_adopt_passes_all_clauses(self) -> None:
        res = mf.score(make_rows(), REFS, cand_exe=CAND_EXE)
        self.assertEqual(res["verdict"], "ADOPT")
        self.assertTrue(all(res["clauses"].values()))
        self.assertEqual(len(res["cells"]), len(mf.CELLS))

    def test_wikidata_1_insufficient_gain_does_not_adopt(self) -> None:
        res = mf.score(
            make_rows(overrides={("wikidata", 1): (0.980, 1.000)}),
            REFS,
            cand_exe=CAND_EXE,
        )
        self.assertEqual(res["verdict"], "DO NOT ADOPT")
        self.assertFalse(res["clauses"]["wikidata_1_hi_le_0.965"])

    def test_primary_regression_does_not_adopt(self) -> None:
        res = mf.score(
            make_rows(overrides={("text", 1): (1.015, 1.000)}),
            REFS,
            cand_exe=CAND_EXE,
        )
        self.assertEqual(res["verdict"], "DO NOT ADOPT")
        self.assertFalse(res["clauses"]["primary_no_regression"])

    def test_guard_regression_does_not_adopt(self) -> None:
        res = mf.score(
            make_rows(overrides={("runs", 8): (1.025, 1.000)}),
            REFS,
            cand_exe=CAND_EXE,
        )
        self.assertEqual(res["verdict"], "DO NOT ADOPT")
        self.assertFalse(res["clauses"]["guards_no_regression"])

    def test_rss_bounds_enforced(self) -> None:
        res_w = mf.score(
            make_rows(overrides={("wikidata", 8): (0.980, 1.030)}),
            REFS,
            cand_exe=CAND_EXE,
        )
        self.assertEqual(res_w["verdict"], "DO NOT ADOPT")
        self.assertFalse(res_w["clauses"]["wikidata_rss_ok"])

        res_g = mf.score(
            make_rows(overrides={("pattern", 1): (1.000, 1.040)}),
            REFS,
            cand_exe=CAND_EXE,
        )
        self.assertEqual(res_g["verdict"], "DO NOT ADOPT")
        self.assertFalse(res_g["clauses"]["guards_rss_ok"])

    def test_void_conditions(self) -> None:
        base = make_rows()
        self.assertEqual(mf.score(base, REFS, cand_exe=CAND_EXE, host_ok=False)["verdict"], "VOID")
        self.assertEqual(
            mf.score(base, REFS, cand_exe=CAND_EXE, distinct_binaries=False)["verdict"], "VOID"
        )
        self.assertEqual(mf.score(base[:-1], REFS, cand_exe=CAND_EXE)["verdict"], "VOID")
        self.assertEqual(
            mf.score([*base, dict(base[0])], REFS, cand_exe=CAND_EXE)["verdict"], "VOID"
        )
        bad_hash = [dict(r) for r in base]
        bad_hash[0]["hash"] = "deadbeef"
        self.assertEqual(mf.score(bad_hash, REFS, cand_exe=CAND_EXE)["verdict"], "VOID")
        bad_err = [dict(r) for r in base]
        bad_err[0]["err"] = "crc mismatch"
        self.assertEqual(mf.score(bad_err, REFS, cand_exe=CAND_EXE)["verdict"], "VOID")


class HardeningAndWiringTests(unittest.TestCase):
    def test_baseline_env_rejects_rustflags_and_profile_release(self) -> None:
        mf.check_baseline_env({})
        mf.check_baseline_env({"RUSTFLAGS": "  ", "PATH": "/usr/bin"})
        for var in (
            "RUSTFLAGS",
            "CARGO_BUILD_RUSTFLAGS",
            "CARGO_ENCODED_RUSTFLAGS",
            "CARGO_PROFILE_RELEASE_LTO",
            "CARGO_PROFILE_RELEASE_CODEGEN_UNITS",
            "CARGO_PROFILE_RELEASE_OPT_LEVEL",
            "CARGO_PROFILE_RELEASE_DEBUG",
        ):
            with self.subTest(var=var), self.assertRaises(mf.InvalidRun):
                mf.check_baseline_env({var: "1"})

    def test_check_no_quota_supports_scalar_and_dict(self) -> None:
        mf.check_no_quota({"cpu_quota": None})
        mf.check_no_quota({"cpu_quota": {"state": "unlimited", "cpus": None, "raw": "max 100000"}})
        for bad in (
            {},
            {"cpu_quota": 2.0},
            {"cpu_quota": {"state": "limited", "cpus": 2.0}},
            {"cpu_quota": {"state": "unknown", "cpus": None}},
        ):
            with self.subTest(bad=bad), self.assertRaises(mf.InvalidRun):
                mf.check_no_quota(bad)

    def test_sanitize_json_converts_non_finite_floats(self) -> None:
        raw = {
            "ok": 1.25,
            "nan": math.nan,
            "inf": math.inf,
            "nested": [math.nan, -math.inf, {"v": 0.5}],
        }
        cleaned = mf._sanitize_json(raw)
        self.assertEqual(
            cleaned, {"ok": 1.25, "nan": None, "inf": None, "nested": [None, None, {"v": 0.5}]}
        )
        encoded = json.dumps(cleaned, allow_nan=False)
        self.assertEqual(json.loads(encoded), cleaned)

    def test_distinct_binaries_guard(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            out = root / "out"
            tmp = root / "tmp"
            out.mkdir()
            tmp.mkdir()
            b1 = root / "bin1"
            b2 = root / "bin2"
            b1.write_bytes(b"binary-one")
            b2.write_bytes(b"binary-two")
            bins, meta = mf.build_arms(out, tmp, prebuilt_base=b1, prebuilt_cand=b2)
            self.assertTrue(meta["distinct_binaries"])
            self.assertEqual(bins["base_ab"], b1.resolve())
            with self.assertRaises(mf.InvalidRun):
                mf.build_arms(out, tmp, prebuilt_base=b1, prebuilt_cand=b1)

    def test_smoke_and_overridden_score_dir_are_void(self) -> None:
        for changes in (
            {"smoke": True},
            {"strict_i9": False},
            {"rounds": 8},
            {"settle_s": "0.2"},
            {"prespin_ms": 0},
            {"cand_features": "mtf-fold,forward-anchor-lanes"},
        ):
            with self.subTest(changes=changes), tempfile.TemporaryDirectory() as td:
                out = Path(td)
                prov = {
                    "head": "deadbeef",
                    "smoke": False,
                    "strict_i9": True,
                    "rounds": mf.ROUNDS,
                    "settle_s": mf.SETTLE_S,
                    "prespin_ms": mf.PRESPIN_MS,
                    "base_features": mf.BASE_FEATURES,
                    "cand_features": mf.CAND_FEATURES,
                    "wikidata_counts": list(mf.WIKIDATA_COUNTS),
                    "guard_corpora": list(mf.GUARD_CORPORA),
                    "guard_counts": list(mf.GUARD_COUNTS),
                    **changes,
                }
                rows = make_rows(rounds=int(prov["rounds"]))
                mf.save(out / "provenance.json", prov)
                mf.save(
                    out / "binaries.json",
                    {
                        "base": {"path": "/tmp/base-ab", "sha256": "a" * 64},
                        "cand": {"path": CAND_EXE, "sha256": "b" * 64},
                        "distinct_binaries": True,
                    },
                )
                mf.save(out / "inputs.json", REFS)
                (out / "runs.jsonl").write_text(
                    "\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8"
                )
                res = mf.score_dir(out)
                self.assertEqual(res["verdict"], "VOID")
                self.assertIn("not the registered run", res["reason"])
                self.assertTrue(
                    (out / "outcome.txt").read_text(encoding="utf-8").startswith("VOID:")
                )

    def test_apply_registered_guard_marks_smoke_void_with_smoke_ok(self) -> None:
        base_summary = mf.score(make_rows(), REFS, cand_exe=CAND_EXE)
        guarded = mf._apply_registered_guard(base_summary, registered=False, smoke=True)
        self.assertEqual(guarded["verdict"], "VOID")
        self.assertTrue(guarded["smoke_ok"])
        self.assertEqual(guarded["diagnostic_verdict"], "ADOPT")

    def test_just_recipe_and_registration_wired(self) -> None:
        just_recipe = (mf.ROOT / ".just/mtf-fold-i9.just").read_text(encoding="utf-8")
        self.assertIn("bench-mtf-fold-i9", just_recipe)
        self.assertIn("bench/mtf_fold_i9.py", just_recipe)
        self.assertIn("bench/bundle.sh", just_recipe)
        justfile = (mf.ROOT / "Justfile").read_text(encoding="utf-8")
        self.assertIn('import ".just/mtf-fold-i9.just"', justfile)
        self.assertTrue(mf.REGISTRATION.exists())


if __name__ == "__main__":
    unittest.main()
