"""Unit tests for bench/scanner_adaptive_seam_composed.py (C6 composed-seam recipe)."""

from __future__ import annotations

import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

BENCH_DIR = Path(__file__).resolve().parent
if str(BENCH_DIR) not in sys.path:
    sys.path.insert(0, str(BENCH_DIR))

import scanner_adaptive_seam_composed as sc  # noqa: E402

REFS = {
    "wikidata": {"out": 838_800_784, "sha256": "aa" * 32, "hash": "1111"},
    "text": {"out": 51_974_489, "sha256": "bb" * 32, "hash": "2222"},
    "records": {"out": 76_800_000, "sha256": "cc" * 32, "hash": "3333"},
    "random": {"out": 64_000_000, "sha256": "dd" * 32, "hash": "4444"},
    "runs": {"out": 80_001_500, "sha256": "ee" * 32, "hash": "5555"},
    "pattern": {"out": 156_800_000, "sha256": "ff" * 32, "hash": "6666"},
    "onebyte": {"out": 160_000_000, "sha256": "12" * 32, "hash": "7777"},
}

CAND_EXE = "/tmp/cand-ab-seam-composed"


def make_rows(
    *,
    rounds: int = sc.ROUNDS,
    wall_overrides: dict[tuple[str, int], float] | None = None,
    rss_overrides: dict[tuple[str, int], float] | None = None,
    cpr_pair: tuple[float, float] = (1.326, 1.326),
    jitter: float = 0.002,
) -> list[dict]:
    """Generate a full balanced AB/BA synthetic grid for composed-seam scoring tests."""
    wall_overrides = wall_overrides or {}
    rss_overrides = rss_overrides or {}
    default_wall_ratio = {
        ("wikidata", 6): 0.992,
        ("wikidata", 8): 0.955,
        ("wikidata", 9): 0.950,
        ("wikidata", 10): 0.952,
        ("wikidata", 12): 0.954,
    }
    default_rss_ratio = {
        ("wikidata", 6): 0.925,
        ("wikidata", 8): 0.920,
        ("wikidata", 9): 0.918,
        ("wikidata", 10): 0.915,
        ("wikidata", 12): 0.916,
    }

    rows: list[dict] = []
    for corpus, k in sc.CELLS:
        arm_name = sc.arm_for_threads(k)
        w_ratio = wall_overrides.get((corpus, k), default_wall_ratio.get((corpus, k), 0.998))
        r_ratio = rss_overrides.get((corpus, k), default_rss_ratio.get((corpus, k), 0.995))
        base_w = 0.172 if corpus == "wikidata" else 0.14
        base_c = base_w * (1.0 if k == 1 else min(k, 8) * 1.1)
        base_r = 62_400.0 if corpus == "wikidata" else 37_500.0
        ref = REFS[corpus]

        for r in range(rounds):
            delta = jitter * (1.0 if r % 2 == 0 else -1.0)
            b_wall = base_w * (1.0 + 0.001 * ((r % 3) - 1))
            b_cpu = base_c * (1.0 + 0.001 * ((r % 3) - 1))
            b_row = {
                "arm": arm_name,
                "threads": k,
                "round": r,
                "corpus": corpus,
                "wall": b_wall,
                "cpu": b_cpu,
                "rss_kb": base_r,
                "out": ref["out"],
                "hash": ref["hash"],
                "err": "",
                "cycles_per_ref": cpr_pair[0],
            }
            c_row = {
                "arm": f"{arm_name}@{CAND_EXE}",
                "threads": k,
                "round": r,
                "corpus": corpus,
                "wall": b_wall * (w_ratio + delta),
                "cpu": b_cpu * (w_ratio + delta),
                "rss_kb": base_r * r_ratio,
                "out": ref["out"],
                "hash": ref["hash"],
                "err": "",
                "cycles_per_ref": cpr_pair[1],
            }
            if r % 2 == 0:
                rows.extend([b_row, c_row])
            else:
                rows.extend([c_row, b_row])
    return rows


class ScoringTests(unittest.TestCase):
    def test_adopt_when_all_clauses_pass(self):
        # Full production BOOT_SAMPLES = 10_000 exercised end-to-end here.
        rows = make_rows()
        res = sc.score(rows, REFS, cand_exe=CAND_EXE)
        self.assertEqual(res["verdict"], "ADOPT")
        self.assertTrue(all(res["clauses"].values()))
        self.assertEqual(len(res["cells"]), len(sc.CELLS))
        w10 = res["cells"]["wikidata/10"]
        self.assertEqual(w10["arm_name"], "mibz2")
        self.assertLess(w10["wall_s"]["t_ci95"][1], 1.000)
        self.assertIsNotNone(w10["wall_s"]["position_stratified"]["combined_ratio"])
        self.assertAlmostEqual(w10["cycles_per_ref"]["ratio"], 1.0, places=4)
        txt = sc.format_summary(res)
        self.assertTrue(txt.startswith("ADOPT:"))
        self.assertIn("wikidata/10", txt)
        self.assertIn("wikidata/12", txt)

    def test_do_not_adopt_when_either_judged_count_not_faster(self):
        with mock.patch.object(sc, "BOOT_SAMPLES", 200):
            for k in (10, 12):
                with self.subTest(k=k):
                    rows = make_rows(wall_overrides={("wikidata", k): 1.000})
                    res = sc.score(rows, REFS, cand_exe=CAND_EXE)
                    self.assertEqual(res["verdict"], "DO NOT ADOPT")
                    self.assertFalse(res["clauses"][f"wikidata_{k}_faster"])

    def test_do_not_adopt_when_supporting_count_slower(self):
        with mock.patch.object(sc, "BOOT_SAMPLES", 200):
            for k in (6, 8, 9):
                with self.subTest(k=k):
                    rows = make_rows(wall_overrides={("wikidata", k): 1.010})
                    res = sc.score(rows, REFS, cand_exe=CAND_EXE)
                    self.assertEqual(res["verdict"], "DO NOT ADOPT")
                    self.assertFalse(res["clauses"]["supporting_not_slower"])

    def test_do_not_adopt_on_guard_regression_or_rss_limit(self):
        with mock.patch.object(sc, "BOOT_SAMPLES", 200):
            res_g = sc.score(
                make_rows(wall_overrides={("text", 8): 1.025}), REFS, cand_exe=CAND_EXE
            )
            self.assertEqual(res_g["verdict"], "DO NOT ADOPT")
            self.assertFalse(res_g["clauses"]["guards_no_regression"])

            res_wr = sc.score(
                make_rows(rss_overrides={("wikidata", 10): 1.035}), REFS, cand_exe=CAND_EXE
            )
            self.assertEqual(res_wr["verdict"], "DO NOT ADOPT")
            self.assertFalse(res_wr["clauses"]["wikidata_rss_ok"])

            res_gr = sc.score(
                make_rows(rss_overrides={("random", 8): 1.055}), REFS, cand_exe=CAND_EXE
            )
            self.assertEqual(res_gr["verdict"], "DO NOT ADOPT")
            self.assertFalse(res_gr["clauses"]["guards_rss_ok"])

    def test_void_conditions_and_nan_telemetry_sanitization(self):
        base = make_rows()
        self.assertEqual(sc.score(base, REFS, cand_exe=CAND_EXE, host_ok=False)["verdict"], "VOID")
        self.assertEqual(
            sc.score(base, REFS, cand_exe=CAND_EXE, distinct_binaries=False)["verdict"], "VOID"
        )
        self.assertEqual(sc.score(base[:-1], REFS, cand_exe=CAND_EXE)["verdict"], "VOID")
        bad_cpu = [dict(r) for r in base]
        bad_cpu[0]["cpu"] = float("nan")
        self.assertEqual(sc.score(bad_cpu, REFS, cand_exe=CAND_EXE)["verdict"], "VOID")
        sanitized = sc._sanitize_json({"pre_busy": float("nan"), "wall": 0.2})
        self.assertIsNone(sanitized["pre_busy"])
        json.dumps(sanitized, allow_nan=False)


class IsolationAndWiringTests(unittest.TestCase):
    def test_check_baseline_env_rejects_rustflags_and_profile_overrides(self):
        sc.check_baseline_env({})
        for var in (*sc.RUSTFLAGS_ENV_VARS, *sc.PROFILE_ENV_VARS):
            with self.subTest(var=var), self.assertRaises(sc.InvalidRun):
                sc.check_baseline_env({var: "1"})

    def test_quota_is_void(self):
        sc.check_no_quota({"cpu_quota": None})
        sc.check_no_quota(
            {
                "facts": "ab env --facts/1",
                "cpu_quota": {
                    "state": "unlimited",
                    "cpus": None,
                    "hierarchy": "v2",
                    "levels": ["/sys/fs/cgroup"],
                    "why": None,
                },
            }
        )
        for bad in (
            {},
            {"cpu_quota": 8.0},
            {"cpu_quota": "unlimited"},
            {"cpu_quota": {"state": "limited", "cpus": 4.0}},
            {"cpu_quota": {"state": "unknown", "cpus": None}},
            {"cpu_quota": {"state": "unlimited", "cpus": 8.0}},
        ):
            with self.subTest(bad=bad), self.assertRaises(sc.InvalidRun):
                sc.check_no_quota(bad)

    def test_build_arms_rejects_identical_prebuilt_binaries(self):
        with tempfile.TemporaryDirectory() as td:
            out = Path(td) / "out"
            out.mkdir()
            tmp = Path(td) / "tmp"
            tmp.mkdir()
            b = Path(td) / "ab"
            b.write_bytes(b"same-binary")
            w = Path(td) / "windows"
            w.write_bytes(b"win-bin")
            with self.assertRaises(sc.InvalidRun):
                sc.build_arms(out, tmp, prebuilt_base=b, prebuilt_cand=b, prebuilt_windows=w)

    def _write_run_dir(
        self,
        out: Path,
        prov: dict,
        *,
        env_facts: dict | None = None,
        write_env_facts: bool = True,
    ) -> None:
        rows = make_rows(rounds=int(prov["rounds"]))
        (out / "provenance.json").write_text(json.dumps(prov))
        (out / "binaries.json").write_text(
            json.dumps(
                {
                    "base": {"path": "/tmp/base-ab", "sha256": "11" * 32},
                    "cand": {"path": CAND_EXE, "sha256": "22" * 32},
                    "distinct_binaries": True,
                }
            )
        )
        (out / "inputs.json").write_text(json.dumps(REFS))
        (out / "runs.jsonl").write_text("\n".join(json.dumps(r) for r in rows) + "\n")
        if write_env_facts:
            facts = (
                env_facts
                if env_facts is not None
                else {
                    "facts": "ab env --facts/1",
                    "cpu_quota": {
                        "state": "unlimited",
                        "cpus": None,
                        "hierarchy": "v2",
                        "levels": ["/sys/fs/cgroup"],
                        "why": None,
                    },
                }
            )
            (out / "env-facts.json").write_text(json.dumps(facts))

    def registered_prov(self, **changes) -> dict:
        return {
            "strict_i9": True,
            "features": sc.DEFAULT_FEATURES,
            "rounds": sc.ROUNDS,
            "settle_s": sc.SETTLE_S,
            "prespin_ms": sc.PRESPIN_MS,
            "wikidata_counts": list(sc.WIKIDATA_COUNTS),
            "guard_corpora": list(sc.GUARD_CORPORA),
            "guard_counts": list(sc.GUARD_COUNTS),
            **changes,
        }

    def test_score_dir_roundtrip_and_unregistered_void(self):
        with mock.patch.object(sc, "BOOT_SAMPLES", 200):
            with tempfile.TemporaryDirectory() as td:
                out = Path(td)
                self._write_run_dir(out, self.registered_prov())
                res = sc.score_dir(out)
                self.assertEqual(res["verdict"], "ADOPT")

            for changes in ({"strict_i9": False}, {"rounds": 4}, {"settle_s": "0"}):
                with self.subTest(changes=changes), tempfile.TemporaryDirectory() as td:
                    out = Path(td)
                    self._write_run_dir(out, self.registered_prov(**changes))
                    res = sc.score_dir(out)
                    self.assertEqual(res["verdict"], "VOID")
                    self.assertIn("not the registered run", res["reason"])

            with tempfile.TemporaryDirectory() as td:
                out = Path(td)
                self._write_run_dir(
                    out,
                    self.registered_prov(),
                    env_facts={"cpu_quota": {"state": "limited", "cpus": 8.0}},
                )
                res = sc.score_dir(out)
                self.assertEqual(res["verdict"], "VOID")
                self.assertIn("quota", res["reason"])

    def test_strict_run_refuses_overrides(self):
        with tempfile.TemporaryDirectory() as td, self.assertRaises(sc.InvalidRun) as ctx:
            sc.run_adoption(Path(td), rounds=8)
        self.assertIn("--rounds", str(ctx.exception))

    def test_just_recipe_registration_and_defaults(self):
        self.assertEqual(sc.SETTLE_S, "2")
        self.assertEqual(sc.ROUNDS, 16)
        self.assertEqual(sc.PRESPIN_MS, 100)
        self.assertEqual(sc.WIKIDATA_COUNTS, (6, 8, 9, 10, 12))
        self.assertEqual(sc.JUDGED_COUNTS, (10, 12))
        self.assertTrue(sc.REGISTRATION.exists())
        just_file = (sc.ROOT / ".just/scanner-adaptive-seam-composed.just").read_text(
            encoding="utf-8"
        )
        self.assertIn("bench-scanner-adaptive-seam-composed", just_file)
        self.assertIn("bench/bundle.sh", just_file)
        self.assertIn("python3 bench/scanner_adaptive_seam_composed.py run", just_file)
        root_just = (sc.ROOT / "Justfile").read_text(encoding="utf-8")
        self.assertIn('import ".just/scanner-adaptive-seam-composed.just"', root_just)


if __name__ == "__main__":
    unittest.main()
