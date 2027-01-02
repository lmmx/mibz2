#!/usr/bin/env python3
"""Unit tests for docs/scripts/performance_model.py and perf-model-readout/v1.

Run directly (`python3 docs/scripts/test_performance_model.py`) or via pytest.
"""

from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))

import check_site  # noqa: E402
import performance_model as pm  # noqa: E402


class TestPerformanceModelReadout(unittest.TestCase):
    """Tests for performance_model.py readout accuracy, units, provenance, and schema."""

    @classmethod
    def setUpClass(cls) -> None:
        """Build the readout once against HEAD and load the portable schema."""
        cls.data = pm.build_readout(root=ROOT, ref="HEAD")
        cls.schema = json.loads(
            (ROOT / "docs/site/assets/data/performance-model-schema.json").read_text(encoding="utf-8")
        )
        cls.evals = {e["id"]: e for e in cls.data["evaluations"]}

    def test_five_cell_mae_and_direction_errors(self) -> None:
        """Verify five-cell CPU-ratio MAE (30.854 vs 14.876 pp), CIs, and 0.5.1 sign misses."""
        cpu = self.evals["step5_i9_cpu_ratio"]
        self.assertEqual(cpu["metric_kind"], "ratio_change")
        self.assertEqual(cpu["unit"], "pp")
        self.assertEqual(cpu["summary"]["n_cells"], 5)
        self.assertAlmostEqual(cpu["summary"]["mae_pp"]["r4"], 30.854, places=3)
        self.assertAlmostEqual(cpu["summary"]["mae_pp"]["distillate_projector"], 14.876, places=3)
        self.assertAlmostEqual(cpu["summary"]["mae_reduction_pct"], 51.79, places=2)
        # Direction errors on 0.5.1 lazy workers must be exposed, not hidden in averages
        self.assertEqual(cpu["summary"]["direction_errors"]["distillate_projector"], ["0.5.1 · 10T", "0.5.1 · 20T"])
        self.assertEqual(cpu["summary"]["direction_errors"]["r4"], ["0.5.1 · 10T", "0.5.1 · 20T"])
        # Measured 95% intervals must be preserved on every cell
        for cell in cpu["cells"]:
            self.assertEqual(len(cell["ci95"]), 2)
            self.assertLessEqual(cell["ci95"][0], cell["measured"])
            self.assertGreaterEqual(cell["ci95"][1], cell["measured"])

    def test_a_release_is_the_default_only_when_measured_and_checked(self) -> None:
        """A ledger alone and a provisional split never become the default, whatever their version."""
        count = {k: [2, 4] for k in ("instructions", "l1_misses")}
        ledger = {"commit": "c" * 40, "input": {"out": 2}, "modes": {m: {"exact": False, "stages": {"crc": count}} for m in pm.RELEASE_ROUTES}}
        stage = {"cpu_ms": 5.0, "cpu_ms_interval": [4.0, 6.0], "kernel_ms": 1.0, "share": 1.0, "user_ns_per_unit": 0.1, "unit": "out"}
        mode = {"file": "x1", "wall_ms": 5.0, "wall_ms_interval": [4.0, 6.0], "parallelism": 1.0, "stages": {"crc": stage}, "counters": {}}
        run = {"started": "2027-01-01T00:00:00Z", "machine": {"cpu": "i9-10900K"}}
        ref = {"release": "v0.5.33", "verdict": "AGREES", "points": 2.0, "modes": {}}
        cal = {"modes": {"one": mode}, "run": run, "reference": ref, "evidence": "e", "provisional": False}
        val = {"mean_abs_error_pct": 1.0, "by_bytes_mean_abs_error_pct": 9.0, "cells": [{"mode": "one", "error_pct": 0.5}, {"mode": "whole", "error_pct": -1.5}]}
        with tempfile.TemporaryDirectory() as t:
            store = Path(t) / "research/cost-map/calibrations"
            (Path(t) / "research/cost-map/recalibration").mkdir(parents=True)
            (Path(t) / "research/cost-map/recalibration/plan.json").write_text(json.dumps({"files": {"x1": {"out": 2}}}))

            def put(tag: str, **docs: dict) -> None:
                (store / tag).mkdir(parents=True)
                for name, doc in docs.items():
                    document = {"commit": ledger["commit"], "release": tag, **doc}
                    if name == "calibration":
                        document["run"] = {"target": tag, "target_commit": ledger["commit"], **doc["run"]}
                    (store / tag / f"{name}.json").write_text(json.dumps(document))

            put("v0.5.9", ledger=ledger)
            got = pm.build_releases(Path(t), "0.5.9")
            self.assertIsNone(got["default"])
            self.assertNotIn("wall_ms", got["items"][0]["routes"]["one"])
            self.assertIn("not measured", "\n".join(pm.render_release_summary(got)))
            put("v0.5.10", ledger=ledger, calibration=cal, validation=val)
            put("v0.5.11", ledger=ledger, calibration=cal | {"provisional": True}, validation=val)
            put("v0.5.12", ledger=ledger)
            got = pm.build_releases(Path(t), "0.5.12")
            self.assertEqual([i["version"] for i in got["items"]], ["0.5.12", "0.5.11", "0.5.10", "0.5.9"])
            self.assertEqual([i["status"] for i in got["items"]], ["not_measured", "provisional", "measured", "not_measured"])
            self.assertEqual((got["default"], got["current_measured"]), ("0.5.10", False))
            one = got["items"][2]["routes"]["one"]
            self.assertEqual((one["held_out"], one["stages"][0]["instructions_per_byte"]), ([{"mode": "one", "error_pct": 0.5}], [1.0, 2.0]))
            self.assertEqual(got["items"][2]["held_out"]["worst_abs_error_pct"], 1.5)
            self.assertNotIn("wall_ms", got["items"][2]["routes"]["whole"])
            self.assertIn("0.5.12, the current release, is **not measured**", "\n".join(pm.render_release_summary(got)))
            wrong = cal | {"run": run | {"machine": {"cpu": "VM"}}}
            put("v0.5.13", ledger=ledger, calibration=wrong, validation=val)
            with self.assertRaisesRegex(ValueError, "different build or machine"):
                pm.build_releases(Path(t), "0.5.13")
            (store / "v0.5.13/validation.json").unlink()
            with self.assertRaises(ValueError):
                pm.build_releases(Path(t), "0.5.13")

    def test_replayed_predictions_carry_no_measurement_until_scored(self) -> None:
        folder = ROOT / pm.SCHEDULING
        with tempfile.TemporaryDirectory() as t:
            root = Path(t)
            frozen = json.loads((folder / "frozen.json").read_text())
            for name in (*frozen["sources"], f"{pm.SCHEDULING}/frozen.json"):
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_bytes((ROOT / name).read_bytes())
            got = pm.build_scheduling(root)
            cells = [c for r in got["routes"].values() for c in r["cells"]]
            self.assertEqual((got["status"], got["score"], len(cells)), ("frozen_prediction", None, 45))
            self.assertFalse(any("measured_ms" in c or "error_pct" in c for c in cells))
            for r in got["routes"].values():  # every thread's time is work or a named wait
                a = r["account"]
                used = sum(x["busy_ms"] + sum(x["waits"].values()) for x in a["roles"].values())
                whole = next(c["replayed_ms"] for c in frozen["cells"] if c["file"] == "x4" and c["threads"] == 10 and c["wall_ms"] == a["wall_ms"])
                self.assertAlmostEqual(used, a["os_threads"] * whole, delta=0.05)
            # another prediction's score, and a changed source, are refused
            score = root / pm.SCHEDULING / "results/score.json"
            score.parent.mkdir()
            score.write_text(json.dumps({"cells": [c | {"wall_ms": 1.0} for c in frozen["cells"]]}))
            with self.assertRaisesRegex(ValueError, "another prediction"):
                pm.build_scheduling(root)
            score.unlink()
            (root / next(iter(frozen["sources"]))).write_text("{}")
            with self.assertRaisesRegex(ValueError, "not what the predictions were frozen from"):
                pm.build_scheduling(root)

    def test_a_newer_release_points_to_the_one_the_scheduling_tests_measured(self) -> None:
        releases = self.data["releases"]
        held = [i["version"] for i in releases["items"] if "scheduling" in i]
        self.assertEqual(held, [releases["scheduling_release"]])
        text = "\n".join(pm.render_release_summary(releases))
        if releases["default"] not in held:  # named as that release's, and not repeated as this one's
            self.assertIn(f"were tested at v{held[0]}", text)
            self.assertNotIn("Costs it does not price well:", text)

    def test_units_and_scope_separation(self) -> None:
        """Verify CPU/wall ratios stay separate, time units stay distinct from pp, and scopes exist."""
        # CPU ratios and wall ratios are never averaged into one evaluation
        self.assertIn("step5_i9_cpu_ratio", self.evals)
        self.assertIn("step5_i9_wall_ratio", self.evals)
        self.assertEqual(self.evals["step5_i9_cpu_ratio"]["unit"], "pp")
        self.assertEqual(self.evals["step5_i9_wall_ratio"]["unit"], "pp")
        self.assertNotAlmostEqual(
            self.evals["step5_i9_cpu_ratio"]["summary"]["mae_pp"]["distillate_projector"],
            self.evals["step5_i9_wall_ratio"]["summary"]["mae_pp"]["distillate_projector"],
            places=2,
        )

        # Absolute-time evaluations carry time units (us), never pp
        vm_eval = self.evals["vm_settled_walk_absolute_us"]
        i9_eval = self.evals["i9_settled_walk_absolute_us"]
        cc_eval = self.evals["count_calibration_disjoint_holdout"]
        for ev in (vm_eval, i9_eval, cc_eval):
            self.assertEqual(ev["metric_kind"], "absolute_time")
            self.assertEqual(ev["unit"], "us")
        # VM and i9 walks have distinct scope_ids
        self.assertNotEqual(vm_eval["scope_id"], i9_eval["scope_id"])
        self.assertAlmostEqual(vm_eval["summary"]["mae_us"], 78.911, places=2)

        # Every evaluation and model revision references a declared scope
        scopes = self.data["scopes"]
        for ev in self.data["evaluations"]:
            self.assertIn(ev["scope_id"], scopes)
        for rev in self.data["model_revisions"]:
            self.assertIn(rev["scope_id"], scopes)
            self.assertIn(
                rev["validation_class"],
                self.schema["properties"]["model_revisions"]["items"]["properties"]["validation_class"]["enum"],
            )

    def test_block85_combined_projector_and_observed_separation(self) -> None:
        """Verify block 85 combined projector numbers and separation from observed VM timings."""
        b85 = self.data["projections"]["block85_combine"]
        skl = b85["models"]["skylake"]["all"]
        self.assertAlmostEqual(skl["core_us"], 282.9, places=1)
        self.assertAlmostEqual(skl["mem_us"], 254.0, places=1)
        self.assertAlmostEqual(skl["miss_penalty_us"], 99.1, places=1)
        self.assertAlmostEqual(skl["overlap_us"], 282.9, places=1)
        self.assertAlmostEqual(skl["serial_us"], 381.9, places=1)
        # Observed VM timings for block 85 live in observed_reference, separate from projections
        obs = b85["observed_reference"]
        self.assertEqual(obs["scope_id"], "vm_settled_walk_233")
        self.assertAlmostEqual(obs["min_us"], 310.6, places=1)
        self.assertAlmostEqual(obs["p25_us"], 381.0, places=1)
        self.assertAlmostEqual(obs["median_us"], 405.3, places=1)

    def test_block85_is_retrospective_and_oos_rankings_stay_frozen(self) -> None:
        """The walk timings predate the block 85 combine; only the out-of-sample rankings were frozen."""
        revs = {r["id"]: r for r in self.data["model_revisions"]}
        self.assertEqual(revs["block85_combined_projector"]["validation_class"], "retrospective_replay")
        self.assertEqual(revs["core_projector_oos"]["validation_class"], "frozen_prediction")
        self.assertEqual(revs["core_projector_oos"]["scope_id"], "vm_emeraldrapids_oos_core_projector")
        proj = self.data["projections"]
        self.assertEqual(proj["block85_combine"]["validation_class"], "retrospective_replay")
        self.assertEqual(proj["core_projector_details"]["oos_ranking"]["validation_class"], "frozen_prediction")
        md = pm.render_markdown_summary(self.data)
        self.assertIn("block 85 combined projector, retrospective replay", md)
        self.assertIn(pm.STEP5_HINDSIGHT, md)

    def test_post_hoc_fitted_and_narrower_figures_are_labelled(self) -> None:
        """Figures written after, fitted to, or narrower than what they sit beside say so."""
        walk = self.data["projections"]["vm_settled_walk"]
        self.assertEqual(walk["phase_aware_validation_class"], "post_hoc_variant")
        self.assertIn(pm.PHASE_AWARE_NOTE, pm.render_markdown_summary(self.data))
        cells = {c["id"]: c for c in self.evals["cost_map_retrospective_validation"]["cells"]}
        for ids in (pm.RETRO_FITTED, pm.RETRO_RATIO_OF):
            self.assertLessEqual(set(ids), set(cells))
        fitted = {i for i, c in cells.items() if c["validation_class"] == "calibration_fit"}
        self.assertEqual(fitted, pm.RETRO_FITTED)
        self.assertNotEqual(cells["v6b_in_context"]["ratio_of"], "wall")
        self.assertEqual(cells["zorich_mech"]["ratio_of"], "stage")
        for mode in self.data["machine_observations"]["topdown_slots"]["modes"].values():
            self.assertIn(mode["scope_id"], self.data["scopes"])

    def test_rendered_readout_url_is_checked_under_the_base_path(self) -> None:
        """check_site.py fails a rendered data-src that does not reach the readout under /mibz2/."""
        config = {"project": {"site_url": "https://lmmx.github.io/mibz2/"}}
        with tempfile.TemporaryDirectory() as tmp:
            page = Path(tmp) / "benchmarks/performance-model/index.html"
            page.parent.mkdir(parents=True)
            (Path(tmp) / "assets").mkdir()
            (Path(tmp) / "assets/performance-model.json").write_text("{}", encoding="utf-8")
            for src, wanted in (("../../assets/", 0), ("../../../assets/", 1), ("../assets/", 1)):
                page.write_text(f'<div data-src="{src}performance-model.json"></div>', encoding="utf-8")
                problems: list[str] = []
                check_site.check_links(config, Path(tmp), problems)
                self.assertEqual(len(problems), wanted, (src, problems))

    def test_unknown_prices_are_never_shown_as_current(self) -> None:
        """A price git cannot check (a shallow clone) leaves the head snapshot unknown and the gap listed."""
        prov = pm.evaluate_price_provenance(ROOT, "0" * 40, "unknown")
        oracle = self.data["extensions"]["oracle_contrasts"]
        snaps = {s["id"]: s for s in pm.build_historical_snapshots("0.5.35", "unknown", prov, oracle)}
        self.assertEqual(snaps["head_current"]["status"], "unknown")
        self.assertEqual(snaps["cost_map_0535"]["status"], "unknown")
        gaps = pm.build_missing_coverage("0.5.35", prov, oracle, {})
        self.assertIn("current_release_unpriced", {g["id"] for g in gaps})

    def test_station_accounting_residual_and_pmu_slots_distinct(self) -> None:
        """Verify worker station accounting residual stays distinct from PMU top-down slot percentages."""
        mo = self.data["machine_observations"]
        st = mo["station_accounting"]
        self.assertEqual(st["workers_count"], 8)
        self.assertAlmostEqual(st["worker_timed_stages_ms"], 107.89, places=2)
        self.assertAlmostEqual(st["worker_other_overhead_residual_ms"], 39.85, places=2)
        self.assertAlmostEqual(st["worker_timed_share_pct"], 73.0, places=1)
        self.assertEqual(st["binding_station"], "Scanner")
        self.assertTrue(st["residual_is_accounting_only"])
        self.assertIn("accounting residual", st["explanation"].lower())

        td = mo["topdown_slots"]["modes"]["10t_stream"]
        self.assertEqual(td["unit"], "pmu_slot_pct")
        by_stage = {s["stage"]: s for s in td["stages"]}
        self.assertAlmostEqual(by_stage["chase_or_walk"]["be_bound_pct"], 56.2, places=1)
        self.assertAlmostEqual(by_stage["huffman_scan"]["be_bound_pct"], 36.0, places=1)

    def test_provenance_invalidation_and_historical_ref_distinction(self) -> None:
        """Verify live provenance distinguishes current, stale, provisional, invalidated, and unknown."""
        prov = self.data["provenance"]
        self.assertEqual(prov["cost_map_profile_release"], "0.5.35")
        self.assertEqual(prov["summary_counts"]["total_prices"], 17)
        # Registered statuses preserve current / stale / provisional
        reg = prov["summary_counts"]["registered"]
        self.assertEqual(reg["current"], 6)
        self.assertEqual(reg["stale"], 5)
        self.assertEqual(reg["provisional"], 6)
        # Against HEAD, registered prices are invalidated (not silently current)
        eff = prov["summary_counts"]["effective_on_target"]
        self.assertEqual(eff["current"], 0)
        self.assertGreater(eff["invalidated"] + eff["unknown"], 0)
        # Oracle receipt is stale against current performance inputs
        self.assertEqual(prov["oracle_receipt"]["live_state"], "stale")

        # Evaluating provenance against 0.5.35 itself distinguishes current / stale / provisional
        p_0535 = pm.evaluate_price_provenance(ROOT, "de62367f42d7912b58bc93cbffe32e556aa2a11a", "de62367f42d7912b58bc93cbffe32e556aa2a11a")
        self.assertEqual(p_0535["predictive_account"]["status"], "unavailable")
        if p_0535["effective_counts"]["unknown"] == 0:
            self.assertGreater(p_0535["effective_counts"]["current"], 0)
            self.assertGreater(p_0535["effective_counts"]["provisional"], 0)
            self.assertGreater(p_0535["effective_counts"]["invalidated"], 0)

        # Evaluating provenance against a nonexistent ref reports UNKNOWN (never current)
        p_missing = pm.evaluate_price_provenance(ROOT, "0000000000000000000000000000000000000000", "unknown")
        self.assertEqual(p_missing["predictive_account"]["status"], "unavailable")
        self.assertEqual(p_missing["effective_counts"]["unknown"], 17)
        self.assertEqual(p_missing["effective_counts"]["current"], 0)

    def test_missing_coverage_exposed_never_zeroed(self) -> None:
        """Verify missing and unmeasured coverage items are exposed explicitly rather than zeroed."""
        gaps = self.data["provenance"]["missing_coverage"]
        gap_ids = {g["id"] for g in gaps}
        account = self.data["provenance"]["predictive_account"]
        if account["status"] == "measured_aggregate":
            self.assertIn("large_fallback_unpriced", gap_ids)
            self.assertIn("marginal_operations_unpriced", gap_ids)
            self.assertEqual(account["reported_errors"]["fast"], 8)
            self.assertTrue(all(not e["migration"]["legacy_price_used"] for e in self.data["provenance"]["price_entries"]))
        else:
            self.assertEqual(account["status"], "unavailable")
            self.assertIn("current_release_unpriced", gap_ids)
            self.assertNotIn("frozen_unscored", account)
            # the audit stays with the release it was made at
            self.assertEqual({e["migration"]["release"] for e in self.data["provenance"]["price_entries"]}, {"v0.5.42"})
        self.assertFalse(self.data["extensions"]["stage_floors_10gbs"]["used_by_predictive_account"])
        self.assertIn("oracle_matrix_stale", gap_ids)
        self.assertIn("wiring_i9_stage_price", gap_ids)
        self.assertIn("first_touch_unnamed_residual", gap_ids)
        self.assertIn("lazy_kernel_l3_request_rate", gap_ids)
        for g in gaps:
            self.assertIn(g["status"], ("missing", "unpriced", "unmeasured", "unnamed_residual"))
            self.assertTrue(g["reason"].strip())

    def test_deterministic_regeneration(self) -> None:
        """Verify regenerating from identical pinned inputs emits byte-identical JSON and Markdown."""
        with tempfile.TemporaryDirectory() as tmp:
            t = Path(tmp)
            j1, m1 = t / "a.json", t / "a.md"
            j2, m2 = t / "b.json", t / "b.md"
            pm.write_outputs(ROOT, "HEAD", j1, m1)
            pm.write_outputs(ROOT, "HEAD", j2, m2)
            self.assertEqual(j1.read_bytes(), j2.read_bytes())
            self.assertEqual(m1.read_bytes(), m2.read_bytes())

    def test_portable_schema_and_mibz2_only_page(self) -> None:
        """The readout has the schema's required keys, and the page publishes no other project's section."""
        self.assertEqual(self.data["schema"], "perf-model-readout/v1")
        for req_key in self.schema["required"]:
            self.assertIn(req_key, self.data)
        for req_proj in self.schema["properties"]["project"]["required"]:
            self.assertIn(req_proj, self.data["project"])
        self.assertEqual(self.data["project"]["name"], "mibz2")
        published = [json.dumps(self.data), json.dumps(self.schema), pm.render_markdown_summary(self.data)]
        for rel in ("benchmarks/performance-model.md", "assets/javascripts/perf-model.js"):
            published.append((ROOT / "docs/site" / rel).read_text(encoding="utf-8"))
        for text in published:
            self.assertNotIn("upigz", text.lower())

    def test_oracle_contrasts_and_count_calibration_holdout(self) -> None:
        """Verify ideal-parts oracle contrasts and 29 Dec disjoint count-calibration holdout numbers."""
        oracle = self.data["extensions"]["oracle_contrasts"]
        self.assertEqual(oracle["rounds"], 12)
        pair_names = {p["pair"] for p in oracle["complementary_pairs"]}
        self.assertEqual(pair_names, {"C×S", "M×S"})
        self.assertIn("opportunity", oracle["distinction_note"].lower())

        cc = self.evals["count_calibration_disjoint_holdout"]
        self.assertEqual(cc["validation_class"], "held_out_evaluation")
        by_model = {c["model"]: c for c in cc["cells"]}
        self.assertAlmostEqual(by_model["default-w1-min"]["rmse_old_us"], 8.83607, places=4)
        self.assertAlmostEqual(by_model["default-w10-min"]["rmse_old_us"], 13.376555, places=4)
        audit = self.data["resource_counts"]["count_calibration_audit"]
        self.assertEqual(audit["long_visits"]["missed_by_old_probe"], 341)
        self.assertEqual(audit["evac_store_records"]["lost_if_merged"], 3094)


if __name__ == "__main__":
    unittest.main()
