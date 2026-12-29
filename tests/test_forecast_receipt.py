"""Tests for frontier/tools/forecast_receipt.py and experiment_lifecycle integration."""

from __future__ import annotations

import copy
import glob
import hashlib
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "frontier" / "tools"))
sys.path.insert(0, str(ROOT / "bench"))

import ab_recipe_ci  # noqa: E402
import experiment_lifecycle as el  # noqa: E402
import forecast_receipt as fr  # noqa: E402


def _git_show(ref_path: str) -> str | None:
    p = subprocess.run(["git", "show", ref_path], cwd=ROOT, capture_output=True, text=True, check=False)
    return p.stdout if p.returncode == 0 else None


class ArchivedRecipesExtractionTests(unittest.TestCase):
    def test_all_existing_cooperative_plans_stay_valid_without_forecast_receipt(self):
        plans = sorted(glob.glob(str(ROOT / "bench" / "cooperative" / "*.json")))
        self.assertGreater(len(plans), 10)
        for path in plans:
            plan = json.loads(pathlib.Path(path).read_text())
            self.assertNotIn("forecast_receipt", plan)
            self.assertEqual(el.validate_registration(plan), [], msg=f"unexpected errors in {path}")

    def test_extract_and_embed_retained_rank_i9(self):
        plan_path = ROOT / "bench" / "cooperative" / "bench-retained-rank-i9.json"
        plan = json.loads(plan_path.read_text())
        rec = fr.extract_cooperative_plan(
            plan_path,
            frozen_at_utc="2026-12-20T02:00:00Z",
            frozen_commit="55b48ede5fa32f5be0ef3c8730ac4007559ab5cb",
        )
        self.assertEqual(fr.validate_receipt(rec, plan=plan), [])
        self.assertEqual(rec["pins"]["workloads"]["wikidata_x4"].get("repetitions"), 4)
        self.assertEqual(len(rec["primary_cells"]), 2)
        by_id = {c["cell_id"]: c for c in rec["primary_cells"]}
        self.assertAlmostEqual(by_id["rank_vs_base/default"]["forecast"]["value"], 0.962933319, places=6)
        self.assertAlmostEqual(by_id["rank32_vs_base32/jcc32"]["forecast"]["value"], 0.968740236, places=6)
        embedded = copy.deepcopy(plan)
        embedded["forecast_receipt"] = rec
        self.assertEqual(el.validate_registration(embedded), [])

    def test_extract_and_embed_width_queue_i9(self):
        plan_path = ROOT / "bench" / "cooperative" / "bench-width-queue-i9.json"
        plan = json.loads(plan_path.read_text())
        rec = fr.extract_cooperative_plan(
            plan_path,
            frozen_at_utc="2026-12-20T03:30:00Z",
            frozen_commit="ccde956873cd35ac7b220376bbdfebebb3b901b1",
        )
        self.assertEqual(fr.validate_receipt(rec, plan=plan), [])
        by_id = {c["cell_id"]: c for c in rec["primary_cells"]}
        self.assertAlmostEqual(by_id["width_vs_base/default"]["forecast"]["value"], 0.992238225, places=6)
        self.assertAlmostEqual(by_id["width32_vs_base32/jcc32"]["forecast"]["value"], 0.986778099, places=6)
        embedded = copy.deepcopy(plan)
        embedded["forecast_receipt"] = rec
        self.assertEqual(el.validate_registration(embedded), [])

    def test_extract_strip_constructor_with_explicit_planning_scale(self):
        plan_path = ROOT / "bench" / "cooperative" / "bench-strip-constructor-lb64-i9.json"
        plan = json.loads(plan_path.read_text())
        raw_u = {
            "h81_vs_stock/default": (0.9647, "callgrind_weighted_u_ratio"),
            "h81_vs_stock/jcc32": (0.9638, "callgrind_weighted_u_ratio"),
            "b2v9_vs_stock/default": (0.9622, "callgrind_weighted_u_ratio"),
            "b2v9_vs_stock/jcc32": (0.9612, "callgrind_weighted_u_ratio"),
            "lb64_vs_b2v9/default": (0.9834, "callgrind_weighted_u_ratio"),
            "lb64_vs_b2v9/jcc32": (0.9862, "callgrind_weighted_u_ratio"),
            "lb64_vs_stock/default": (0.9462, "callgrind_weighted_u_ratio"),
            "lb64_vs_stock/jcc32": (0.9479, "callgrind_weighted_u_ratio"),
        }
        rec = fr.extract_cooperative_plan(
            plan_path,
            frozen_at_utc="2026-12-26T22:00:00Z",
            frozen_commit="e332590763d5760baada98188a9f3f83b0f0150c",
            raw_model_ratios=raw_u,
        )
        self.assertEqual(fr.validate_receipt(rec, plan=plan), [])
        by_id = {c["cell_id"]: c for c in rec["primary_cells"]}
        self.assertEqual(by_id["h81_vs_stock/default"]["forecast"]["value"], 0.979)
        self.assertEqual(by_id["h81_vs_stock/default"]["forecast"]["model_adjustment"]["kind"], "planning_scale")
        self.assertEqual(by_id["h81_vs_stock/default"]["forecast"]["model_adjustment"]["factor"], 0.6)
        self.assertEqual(by_id["h81_vs_stock/default"]["forecast"]["model_adjustment"]["raw_model_ratio"], 0.9647)

        # Double-shrinking H81 by 0.40x (effective 0.24x -> 0.9915) contradicts declared 0.60 planning scale
        bad = copy.deepcopy(rec)
        for c in bad["primary_cells"]:
            if c["cell_id"] == "h81_vs_stock/default":
                c["forecast"]["value"] = 0.9915
        errs = fr.validate_receipt(bad, plan=plan)
        self.assertTrue(any("model_adjustment" in e for e in errs), errs)

    def test_extract_factorial_v5_and_inmem_lifecycle(self):
        v5_path = ROOT / "bench" / "cooperative" / "bench-factorial-v5-i9.json"
        v5_plan = json.loads(v5_path.read_text())
        v5_rec = fr.extract_cooperative_plan(v5_path, frozen_at_utc="2026-12-21T09:00:00Z", repo_root=ROOT)
        self.assertEqual(fr.validate_receipt(v5_rec, plan=v5_plan), [])
        self.assertEqual(v5_rec["primary_cells"][0]["forecast"]["value"], 0.9450)
        self.assertEqual(v5_rec["primary_cells"][1]["forecast"]["value"], 0.9320)
        self.assertIn("retained-ranks", v5_rec["pins"]["build_profiles"]["default"]["features"])

        inmem_path = ROOT / "bench" / "cooperative" / "bench-inmem-lifecycle-i9.json"
        inmem_plan = json.loads(inmem_path.read_text())
        inmem_rec = fr.extract_cooperative_plan(inmem_path, frozen_at_utc="2026-12-27T21:00:00Z", repo_root=ROOT)
        self.assertEqual(fr.validate_receipt(inmem_rec, plan=inmem_plan), [])
        self.assertEqual(inmem_rec["primary_cells"][0]["observation_contract"]["consumer"], "ends")
        self.assertEqual(inmem_rec["primary_cells"][0]["forecast"]["value"], 0.996)

    def test_extract_retained_rank_stack_and_sstar_confirm_repeat_class(self):
        rrs = fr.extract_timing_predictions_json(
            ROOT / "research" / "retained-rank-stack" / "i9" / "prediction.json",
            recipe="bench-retained-rank-stack-i9",
            candidate_sha="90c711f875f14a39f96aa0f709f6cbe6b8cb3410",
            baseline_sha="6efb039ecb2ed8d5ecc57b51a078aac3f16a36de",
            forecast_pin="90c711f875f14a39f96aa0f709f6cbe6b8cb3410",
            frozen_at_utc="2026-12-20T18:00:00Z",
            op_class="recombined",
            evidence_tier="prior_i9_component",
            repo_root=ROOT,
        )
        self.assertEqual(fr.validate_receipt(rrs), [])
        self.assertEqual(rrs["primary_cells"][0]["forecast"]["value"], 0.9622)
        # Portable repo-relative paths only (m2: never leak host absolute paths into digest)
        self.assertIn("research/retained-rank-stack/i9/prediction.json", rrs["pins"]["sources"])

        conf_raw = fr.extract_timing_predictions_json(
            ROOT / "research" / "composition-probes" / "factorial-stack-composition" / "confirm" / "prediction.json",
            recipe="bench-factorial-sstar-confirm-i9",
            candidate_sha="626b89497a9ddd0ba483cbdf2667c746affa39ec",
            baseline_sha="61f817308192eeee9728fbcdb44233ba8aba21e6",
            forecast_pin="626b89497a9ddd0ba483cbdf2667c746affa39ec",
            frozen_at_utc="2026-12-21T11:30:00Z",
            op_class="repeat_same_arm",
            evidence_tier="prior_i9_same_arm",
            include_pred_ms=True,
            repo_root=ROOT,
        )
        # Real archived discrepancy: confirm/prediction.json jcc32 lists unpaired median 98.73/102.88=0.9597
        # alongside paired geometric mean pred_ratio=0.9542 (0.55 pp mismatch caught automatically).
        raw_errs = fr.validate_receipt(conf_raw)
        self.assertTrue(any("0.959662" in e and "0.954200" in e for e in raw_errs), raw_errs)

        conf = fr.extract_timing_predictions_json(
            ROOT / "research" / "composition-probes" / "factorial-stack-composition" / "confirm" / "prediction.json",
            recipe="bench-factorial-sstar-confirm-i9",
            candidate_sha="626b89497a9ddd0ba483cbdf2667c746affa39ec",
            baseline_sha="61f817308192eeee9728fbcdb44233ba8aba21e6",
            forecast_pin="626b89497a9ddd0ba483cbdf2667c746affa39ec",
            frozen_at_utc="2026-12-21T11:30:00Z",
            op_class="repeat_same_arm",
            evidence_tier="prior_i9_same_arm",
            include_pred_ms=False,
            repo_root=ROOT,
        )
        self.assertEqual(fr.validate_receipt(conf), [])
        self.assertEqual(conf["primary_cells"][0]["forecast"]["op_class"], "repeat_same_arm")
        self.assertEqual(conf["primary_cells"][0]["forecast"]["value"], 0.9592)


class CpuVsWallUnitMistakeAndHardeningTests(unittest.TestCase):
    def setUp(self):
        self.atlas = fr.extract_atlas_prediction(
            ROOT / "research" / "explorations" / "atlas-hill-climb-2026-12-20" / "i9" / "prediction.json",
            candidate_sha="61f817308192eeee9728fbcdb44233ba8aba21e6",
            baseline_sha="a736fc3105f045d0b902542cc90d775846b7c2d4",
            forecast_pin="561bcddf319890fee68233320693b4cee6bdb560",
            frozen_at_utc="2026-12-20T22:30:00Z",
            repo_root=ROOT,
        )

    def test_atlas_extraction_preserves_true_wall_ratios_and_portable_paths(self):
        self.assertEqual(fr.validate_receipt(self.atlas), [])
        self.assertIn("research/explorations/atlas-hill-climb-2026-12-20/i9/prediction.json", self.atlas["pins"]["sources"])
        by_id = {c["cell_id"]: c for c in self.atlas["primary_cells"]}
        h2_d = by_id["pf_wk_h2_vs_pf_wk/default"]["forecast"]
        h2_j = by_id["pf_wk_h2_vs_pf_wk/jcc32"]["forecast"]
        self.assertAlmostEqual(h2_d["value"], 0.994067, places=5)
        self.assertAlmostEqual(h2_j["value"], 0.994027, places=5)
        self.assertEqual(h2_d["auxiliary_cpu"]["delta_cpu_ms"], -5.72)
        self.assertEqual(h2_d["auxiliary_cpu"]["unit"], "aggregate_cpu_ms")
        self.assertAlmostEqual(by_id["pf_wk_i1b_vs_pf_wk/default"]["forecast"]["value"], 0.984871, places=5)
        self.assertAlmostEqual(by_id["pf_wk_d5_vs_pf_wk/default"]["forecast"]["value"], 0.996539, places=5)
        self.assertAlmostEqual(by_id["pf_wk_atlas_vs_pf_wk/default"]["forecast"]["value"], 0.964798, places=5)

    def test_catches_h2_cpu_as_wall_unit_mistake_even_without_forecast_wall_ms(self):
        corrupted = copy.deepcopy(self.atlas)
        for c in corrupted["primary_cells"]:
            if c["cell_id"] == "pf_wk_h2_vs_pf_wk/default":
                fc = c["forecast"]
                fc["value"] = 0.943517
                fc.pop("forecast_wall_ms")
                fc.pop("delta_wall_ms")
                fc.pop("delta_pct")
        errs = fr.validate_receipt(corrupted)
        self.assertTrue(any("CPU_AS_WALL_UNIT_MISMATCH" in e for e in errs), errs)

    def test_catches_copy_pasted_cpu_ms_into_delta_wall_ms(self):
        corrupted = copy.deepcopy(self.atlas)
        for c in corrupted["primary_cells"]:
            if c["cell_id"] == "pf_wk_h2_vs_pf_wk/default":
                fc = c["forecast"]
                fc["delta_wall_ms"] = -5.72
                fc["forecast_wall_ms"] = 95.41
                fc["delta_pct"] = -5.66
                fc["value"] = 0.943439
        errs = fr.validate_receipt(corrupted)
        self.assertTrue(any("CPU_AS_WALL_UNIT_MISMATCH" in e for e in errs), errs)

    def test_rejects_cpu_metric_unit_bool_schema_bad_timestamps_and_unsafe_paths(self):
        bad_schema = copy.deepcopy(self.atlas)
        bad_schema["schema"] = True
        self.assertTrue(any("schema:" in e for e in fr.validate_receipt(bad_schema)))

        bad_ts = copy.deepcopy(self.atlas)
        bad_ts["chronology"]["frozen_at_utc"] = "2026-12-2T1:2:3Z"
        self.assertTrue(any("frozen_at_utc" in e for e in fr.validate_receipt(bad_ts)))

        bad_path = copy.deepcopy(self.atlas)
        bad_path["pins"]["workloads"]["wikidata_x4"]["path"] = "../etc/passwd"
        self.assertTrue(any("safe relative path" in e for e in fr.validate_receipt(bad_path)))

        bad_mid = copy.deepcopy(self.atlas)
        bad_mid["primary_cells"][0]["forecast"]["value_type"] = "range_mid"
        self.assertTrue(any("requires range_lo and range_hi" in e for e in fr.validate_receipt(bad_mid)))

        bad_none = copy.deepcopy(self.atlas)
        bad_none["primary_cells"][0]["forecast"]["model_adjustment"]["raw_model_unit"] = "stray"
        self.assertTrue(any("raw_model_unit" in e for e in fr.validate_receipt(bad_none)))

    def test_malformed_inputs_never_crash_validate_against_plan(self):
        # Regression test for review finding M1
        plan_path = ROOT / "bench" / "cooperative" / "bench-retained-rank-i9.json"
        plan = json.loads(plan_path.read_text())
        rec = fr.extract_cooperative_plan(plan_path, frozen_at_utc="2026-12-20T02:00:00Z")

        r1 = copy.deepcopy(rec)
        r1["pins"] = "bad"
        self.assertTrue(fr.validate_receipt(r1, plan=plan))

        r2 = copy.deepcopy(rec)
        r2["pins"]["workloads"] = ["bad"]
        self.assertTrue(fr.validate_receipt(r2, plan=plan))

        p_bad = copy.deepcopy(plan)
        p_bad["measure"]["threads"] = None
        self.assertIsInstance(fr.validate_receipt(rec, plan=p_bad), list)

    def test_rejects_unpinned_dummy_workload_bypass_and_compiler_drift(self):
        # Regression test for review finding M2
        plan_path = ROOT / "bench" / "cooperative" / "bench-retained-rank-i9.json"
        plan = json.loads(plan_path.read_text())
        rec = fr.extract_cooperative_plan(plan_path, frozen_at_utc="2026-12-20T02:00:00Z")

        # Dummy-workload bypass: keep wikidata_x4 valid, add unpinned bogus workload
        bypass = copy.deepcopy(rec)
        bypass["pins"]["workloads"]["bogus"] = {"path": "corpora/unpinned.bz2", "sha256": "1" * 64}
        bypass["primary_cells"][0]["observation_contract"]["workload"] = "bogus"
        errs = fr.validate_receipt(bypass, plan=plan)
        self.assertTrue(any("not pinned in plan.measure.files" in e for e in errs), errs)

        # Compiler drift caught against plan
        comp_drift = copy.deepcopy(rec)
        comp_drift["pins"]["compiler"] = "rustc 1.80.0"
        errs2 = fr.validate_receipt(comp_drift, plan=plan)
        self.assertTrue(any("pins.compiler" in e for e in errs2), errs2)

    def test_podman_archive_and_ab_validation_inputs_cover_forecast_receipt(self):
        # Regression test for review finding C1
        spec = json.loads((ROOT / "bench" / "ab-validation-inputs.json").read_text())
        self.assertIn("frontier/tools/forecast_receipt.py", spec["shared"])
        entry = {"paths": [], "builds": False}
        uncovered = ab_recipe_ci.uncovered_reads(
            {"frontier/tools/experiment_lifecycle.py", "frontier/tools/forecast_receipt.py"},
            False,
            spec,
            entry,
        )
        self.assertEqual(uncovered, [])
        await_sh = (ROOT / "bench" / "await-submit.sh").read_text()
        self.assertIn("frontier/tools/forecast_receipt.py", await_sh)


class PreMeasurementChronologyTests(unittest.TestCase):
    def test_chronology_binding_against_real_origin_evidence_started_json(self):
        raw_started = _git_show(
            "origin/evidence:receipts/bench-strip-constructor-lb64-i9/20261226T225926Z-e332590763d5/started.json"
        )
        if raw_started is None:
            self.skipTest("origin/evidence not fetched")
        started = json.loads(raw_started)
        plan_path = ROOT / "bench" / "cooperative" / "bench-strip-constructor-lb64-i9.json"
        plan = json.loads(plan_path.read_text())
        rec = fr.extract_cooperative_plan(
            plan_path,
            frozen_at_utc="2026-12-26T22:00:00Z",
            frozen_commit=started["pin"],
        )
        # Historical plan without embedded forecast_receipt reports unbound_plan_only (never fake 'pass' — C2!)
        res = fr.check_chronology(rec, started, plan=plan, cwd=ROOT)
        self.assertTrue(res["ok"], res)
        self.assertEqual(res["checks"]["timestamp_order"], "pass")
        self.assertEqual(res["checks"]["registration_digest"], "unbound_plan_only")

        # Fabricated post-hoc receipt against historical plan is REJECTED (C2!)
        fake_rec = {
            "recipe": "bench-strip-constructor-lb64-i9",
            "chronology": {"frozen_at_utc": "2020-01-01T00:00:00Z"},
            "primary_cells": [{"forecast": {"value": 0.50}}],
        }
        fake_res = fr.check_chronology(fake_rec, started, plan=plan)
        self.assertFalse(fake_res["ok"])
        self.assertEqual(fake_res["checks"]["registration_digest"], "fail")

        # Embedded forecast_receipt achieves cryptographic registration_digest == 'pass'
        embedded_plan = copy.deepcopy(plan)
        embedded_plan["forecast_receipt"] = rec
        embedded_started = dict(started)
        embedded_started["registration"] = hashlib.sha256(json.dumps(embedded_plan, sort_keys=True).encode()).hexdigest()
        emb_res = fr.check_chronology(rec, embedded_started, plan=embedded_plan)
        self.assertTrue(emb_res["ok"], emb_res)
        self.assertEqual(emb_res["checks"]["registration_digest"], "pass")

        # Mutated receipt vs embedded plan FAILS cryptographic binding
        mutated_rec = copy.deepcopy(rec)
        mutated_rec["primary_cells"][0]["forecast"]["value"] = 0.50
        mut_res = fr.check_chronology(mutated_rec, embedded_started, plan=embedded_plan)
        self.assertFalse(mut_res["ok"])
        self.assertEqual(mut_res["checks"]["registration_digest"], "fail")

        # Non-dict receipt fails cleanly without AttributeError
        self.assertFalse(fr.check_chronology(None, started)["ok"])

    def test_chronology_git_ancestry_and_nonexistent_sha_in_full_repo(self):
        with tempfile.TemporaryDirectory() as td:
            def g(*args, env=None):
                subprocess.run(["git", *args], cwd=td, env=env, check=True, capture_output=True, text=True)

            base_env = {
                "PATH": "/usr/bin:/bin:/usr/local/bin",
                "GIT_AUTHOR_NAME": "Louis Maddox",
                "GIT_AUTHOR_EMAIL": "louismmx@gmail.com",
                "GIT_COMMITTER_NAME": "Louis Maddox",
                "GIT_COMMITTER_EMAIL": "louismmx@gmail.com",
            }
            g("init", "-q")
            (pathlib.Path(td) / "f.txt").write_text("v1\n")
            g("add", "f.txt")
            g("commit", "-q", "-m", "freeze forecast", env={**base_env, "GIT_AUTHOR_DATE": "2026-12-28T10:00:00Z", "GIT_COMMITTER_DATE": "2026-12-28T10:00:00Z"})
            sha1 = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=td, text=True).strip()

            (pathlib.Path(td) / "f.txt").write_text("v2\n")
            g("add", "f.txt")
            g("commit", "-q", "-m", "measured pin", env={**base_env, "GIT_AUTHOR_DATE": "2026-12-28T10:15:00Z", "GIT_COMMITTER_DATE": "2026-12-28T10:15:00Z"})
            sha2 = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=td, text=True).strip()

            (pathlib.Path(td) / "f.txt").write_text("v3\n")
            g("add", "f.txt")
            g("commit", "-q", "-m", "post-measurement edit", env={**base_env, "GIT_AUTHOR_DATE": "2026-12-28T12:00:00Z", "GIT_COMMITTER_DATE": "2026-12-28T12:00:00Z"})
            sha3 = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=td, text=True).strip()

            started = {"recipe": "bench-demo-i9", "started_at": "2026-12-28T11:00:00Z", "pin": sha2}
            rec_ok = {"recipe": "bench-demo-i9", "chronology": {"frozen_at_utc": "2026-12-28T10:05:00Z", "frozen_commit": sha1}}
            ok_res = fr.check_chronology(rec_ok, started, cwd=td)
            self.assertTrue(ok_res["ok"], ok_res)
            self.assertEqual(ok_res["checks"]["git_ancestry"], "pass")
            self.assertEqual(ok_res["checks"]["git_commit_time"], "pass")

            # Post-measurement commit sha3 fails ancestry and committer time
            rec_post = {"recipe": "bench-demo-i9", "chronology": {"frozen_at_utc": "2026-12-28T10:05:00Z", "frozen_commit": sha3}}
            post_res = fr.check_chronology(rec_post, started, cwd=td)
            self.assertFalse(post_res["ok"])
            self.assertEqual(post_res["checks"]["git_ancestry"], "fail")
            self.assertEqual(post_res["checks"]["git_commit_time"], "fail")

            # Fabricated nonexistent SHA in a FULL (non-shallow) repo FAILS closed (C2!)
            rec_bogus = {"recipe": "bench-demo-i9", "chronology": {"frozen_at_utc": "2026-12-28T10:05:00Z", "frozen_commit": "deadbeef" * 5}}
            bogus_res = fr.check_chronology(rec_bogus, started, cwd=td)
            self.assertFalse(bogus_res["ok"])
            self.assertEqual(bogus_res["checks"]["git_ancestry"], "fail")


class CLITests(unittest.TestCase):
    def test_extract_validate_and_chronology_cli(self):
        plan_path = ROOT / "bench" / "cooperative" / "bench-retained-rank-i9.json"
        with tempfile.TemporaryDirectory() as td:
            out_rec = pathlib.Path(td) / "receipt.json"
            self.assertEqual(
                fr._cli(["extract", str(plan_path), "--frozen-at", "2026-12-20T02:00:00Z", "--out", str(out_rec)]),
                0,
            )
            self.assertEqual(fr._cli(["validate", str(out_rec), "--plan", str(plan_path)]), 0)
            started_p = pathlib.Path(td) / "started.json"
            started_p.write_text(
                json.dumps(
                    {
                        "recipe": "bench-retained-rank-i9",
                        "started_at": "2026-12-20T02:46:03Z",
                        "pin": "2f939084a13dd0a2a54f767e7465065bff2cfdbf",
                    }
                )
            )
            self.assertEqual(
                fr._cli(["chronology", str(out_rec), "--started", str(started_p), "--plan", str(plan_path)]),
                0,
            )


if __name__ == "__main__":
    unittest.main()
