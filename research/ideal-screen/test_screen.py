#!/usr/bin/env python3
"""Unit and optional end-to-end tests for the paired S/C/M/R/D (and legacy S/M/R/D) screen."""

from __future__ import annotations

import bz2
import hashlib
import json
import math
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

import runner  # noqa: E402
import score  # noqa: E402
import smoke  # noqa: E402

SAMPLE_HASH = "a" * 64
SAMPLE_PLAN_5 = {
    "schema": 1,
    "design": "five-factor-scmrd-paired-screen",
    "label": "test-cell-5f",
    "factors": list(runner.FACTORS_5),
    "screen_arms": list(runner.arms_for_factors(runner.FACTORS_5)),
    "arms": list(runner.arms_for_factors(runner.FACTORS_5)) + [runner.REAL_CONTROL_ARM],
    "include_real_control": True,
    "requested_threads": 10,
    "rounds": 12,
    "settle_s": 0.0,
    "prespin_ms": 0,
    "seed": 42,
    "placement": {"mode": "unpinned", "taskset_cpus": None, "scanner_cpu": None},
    "expected_output_sha256": SAMPLE_HASH,
    "host": {"cpu_model": "Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz"},
    "git": {"head": "b" * 40, "dirty": False, "performance_fingerprint": "c" * 64},
}
SAMPLE_PLAN_4 = {
    **SAMPLE_PLAN_5,
    "design": "four-factor-smrd-paired-screen",
    "label": "test-cell-4f",
    "factors": list(runner.FACTORS_4),
    "screen_arms": list(runner.arms_for_factors(runner.FACTORS_4)),
    "arms": list(runner.arms_for_factors(runner.FACTORS_4)) + [runner.REAL_CONTROL_ARM],
}


def make_synthetic_rows(
    rounds: int = 12,
    *,
    factors: tuple[str, ...] = runner.FACTORS_5,
    wall_fn=None,
    blocks: int = 16,
    c_admitted: int = 10,
    c_refused: int = 2,
    c_walk_lanes: int = 9,
    c_walk_fallback: int = 1,
    c_edge_copy_ns: int = 12_000_000,
    c_construct_ns: int = 600_000_000,
    out_bytes: int = 100000,
    include_real: bool = True,
    scanner_cpu: int | None = None,
    perf_scope: str = "timed-pass",
    legacy_4f_fields: bool = False,
) -> list[dict]:
    """Generate clean synthetic raw_runs rows for unit testing score.evaluate_run."""
    screen_arms = runner.arms_for_factors(factors)
    has_c = "C" in factors
    rows: list[dict] = []
    pos = 0
    for rnd in range(rounds):
        arms = list(screen_arms) + ([runner.REAL_CONTROL_ARM] if include_real else [])
        for order, arm in enumerate(arms):
            if wall_fn is not None:
                wall = wall_fn(rnd, arm)
            else:
                # Base 0.200s; S -10%, C -12%, M -3%, R -4%, D -2%; SxC and SxM supermultiplicative.
                mult = 1.0 + 0.005 * rnd
                if "S" in arm and "C" in arm:
                    w = 0.130 * mult
                elif "S" in arm and "M" in arm:
                    w = 0.155 * mult
                elif "S" in arm:
                    w = 0.180 * mult
                elif "C" in arm:
                    w = 0.176 * mult
                elif "M" in arm:
                    w = 0.194 * mult
                elif "R" in arm:
                    w = 0.192 * mult
                elif "D" in arm:
                    w = 0.196 * mult
                else:
                    w = 0.200 * mult
                wall = w
            base = {
                "arm": arm,
                "round": rnd,
                "order": order,
                "position": pos,
                "requested_threads": 10,
                "threads": 8,
                "window": 32,
                "lazy": True,
                "service": False,
                "pipelined": False,
                "wall": wall,
                "out": out_bytes,
                "hash": SAMPLE_HASH,
                "user_s": wall * 4.0,
                "sys_s": 0.01,
                "maxrss_kib": 120000,
                "termination": "success",
                "perf": {
                    "scope": perf_scope,
                    "events": {
                        "cycles": {"value": 1.0e9, "enabled_pct": 100.0},
                        "ref-cycles": {"value": 7.5e8, "enabled_pct": 100.0},
                    },
                },
            }
            if arm != runner.REAL_CONTROL_ARM:
                base.update(
                    {
                        "blocks": blocks,
                        "real_replay_smr": [
                            [0, blocks] if p in arm else [blocks, 0] for p in ("S", "M", "R")
                        ],
                        "copied_bytes": 0 if "D" in arm else out_bytes,
                        "discarded_bytes": out_bytes if "D" in arm else 0,
                        "scanner_cpu": scanner_cpu,
                        "scanner_pin_ok": True if scanner_cpu is not None else None,
                    }
                )
                if legacy_4f_fields and not has_c:
                    base.update(
                        {
                            "store_distinct_smr": [blocks, blocks, blocks],
                            "store_bytes_smr": [4_000_000, 3_000_000, 10_000_000],
                            "lock_acquires_sm": [0, 0],
                            "frozen_lock_free_sm": ["S" in arm, "M" in arm],
                        }
                    )
                else:
                    c_ideal = "C" in arm
                    base.update(
                        {
                            "c_record": {
                                "admitted": c_admitted,
                                "refused": c_refused,
                                "walk_lanes": c_walk_lanes,
                                "walk_fallback": c_walk_fallback,
                            },
                            "c_timed": {
                                "constructed": 0 if c_ideal else c_admitted + c_refused,
                                "replayed": c_admitted if c_ideal else 0,
                                "refused_replayed": c_refused if c_ideal else 0,
                                "construct_admitted": 0 if c_ideal else c_admitted,
                                "construct_refused": 0 if c_ideal else c_refused,
                                "construct_admitted_ns": 0 if c_ideal else c_construct_ns,
                                "construct_refused_ns": 0 if c_ideal else 5_000_000,
                                "walk_lanes": 0 if c_ideal else c_walk_lanes,
                                "walk_fallback": 0 if c_ideal else c_walk_fallback,
                                "walk_ns": 0 if c_ideal else 300_000_000,
                                "walk_lanes_ns": 0 if c_ideal else 280_000_000,
                                "walk_fallback_ns": 0 if c_ideal else 20_000_000,
                                "replay_lanes": c_walk_lanes if c_ideal else 0,
                                "replay_fallback": c_walk_fallback if c_ideal else 0,
                                "replay_edge_copy_ns": c_edge_copy_ns if c_ideal else 0,
                                "replay_edge_copy_bytes": 16_000_000 if c_ideal else 0,
                                "replay_walk_ns": 324_000_000 if c_ideal else 0,
                            },
                            "store_distinct_scmr": [blocks, c_admitted + 1, blocks, blocks],
                            "store_bytes_scmr": [4_000_000, 12_000_000, 3_000_000, 10_000_000],
                            "lock_acquires_scm": [0, 0, 0],
                            "frozen_lock_free_scm": ["S" in arm, "C" in arm, "M" in arm],
                        }
                    )
            else:
                base["copied_bytes"] = out_bytes
            rows.append(base)
            pos += 1
    return rows


class ScreenUnitTests(unittest.TestCase):
    def test_valid_5factor_run_scores_sxc_and_diagnostics(self) -> None:
        rows = make_synthetic_rows(12)
        res = score.evaluate_run(SAMPLE_PLAN_5, rows, require_i9=True)
        self.assertEqual(res["verdict"], "VALID")
        self.assertTrue(res["receipt_eligible"])
        self.assertEqual(res["factors"], ["S", "C", "M", "R", "D"])
        self.assertEqual(res["oracle_checks"], "pass")
        self.assertEqual(res["paired_controls"], "pass")
        self.assertEqual(res["cache_controls"], "pass")
        self.assertIn("S", res["opportunities"]["direct"])
        self.assertIn("C", res["opportunities"]["direct"])
        self.assertIn("CxS", res["opportunities"]["complementary"])
        self.assertIn("MxS", res["opportunities"]["complementary"])
        self.assertAlmostEqual(res["real_default_control"]["none_over_real_geomean"], 1.0, places=6)
        diag = res["construction_diagnostics"]
        self.assertEqual(diag["record"]["admitted"], 10)
        self.assertEqual(diag["record"]["walk_lanes"], 9)
        self.assertAlmostEqual(diag["edge_copy_over_construct_ratio"], 0.02, places=6)
        self.assertAlmostEqual(diag["delta_walk_c_minus_none_ms_per_worker"], 3.0, places=6)
        self.assertAlmostEqual(diag["delta_walk_sc_minus_s_ms_per_worker"], 3.0, places=6)
        self.assertEqual(res["warnings"], [])

    def test_legacy_4factor_backwards_compatibility(self) -> None:
        for legacy_fields in (True, False):
            rows = make_synthetic_rows(12, factors=runner.FACTORS_4, legacy_4f_fields=legacy_fields)
            res = score.evaluate_run(SAMPLE_PLAN_4, rows, require_i9=True)
            self.assertEqual(res["verdict"], "VALID")
            self.assertTrue(res["receipt_eligible"])
            self.assertEqual(res["factors"], ["S", "M", "R", "D"])
            self.assertIn("MxS", res["opportunities"]["complementary"])

    def test_c_vacuous_zero_admitted_voids_run(self) -> None:
        rows = make_synthetic_rows(12, c_admitted=0, c_walk_lanes=0, c_walk_fallback=0)
        res = score.evaluate_run(SAMPLE_PLAN_5, rows)
        self.assertEqual(res["verdict"], "VOID")
        self.assertEqual(res["oracle_checks"], "fail")
        self.assertTrue(any("vacuous C arm" in v for v in res["void_reasons"]))

    def test_c_zero_walk_lanes_voids_i9(self) -> None:
        rows = make_synthetic_rows(12, c_admitted=10, c_walk_lanes=0, c_walk_fallback=10)
        res_vm = score.evaluate_run(SAMPLE_PLAN_5, rows, require_i9=False)
        self.assertEqual(res_vm["verdict"], "VALID")
        res_i9 = score.evaluate_run(SAMPLE_PLAN_5, rows, require_i9=True)
        self.assertEqual(res_i9["verdict"], "VOID")
        self.assertTrue(any("zero four-lane walks" in v for v in res_i9["void_reasons"]))

    def test_c_replay_lanes_routing_mismatch_voids_run(self) -> None:
        rows = make_synthetic_rows(12)
        c_row = next(r for r in rows if r["arm"] == "C")
        c_row["c_timed"]["replay_lanes"] = 0
        c_row["c_timed"]["replay_fallback"] = 10
        res = score.evaluate_run(SAMPLE_PLAN_5, rows)
        self.assertEqual(res["verdict"], "VOID")
        self.assertEqual(res["oracle_checks"], "fail")
        self.assertTrue(any("walk routing mismatch" in v for v in res["void_reasons"]))

    def test_c_real_work_during_replay_voids_run(self) -> None:
        rows = make_synthetic_rows(12)
        sc_row = next(r for r in rows if r["arm"] == "SC")
        sc_row["c_timed"]["constructed"] = 1
        res = score.evaluate_run(SAMPLE_PLAN_5, rows)
        self.assertEqual(res["verdict"], "VOID")
        self.assertEqual(res["oracle_checks"], "fail")
        self.assertTrue(any("part C" in v for v in res["void_reasons"]))

    def test_c_record_drift_across_rows_voids_run(self) -> None:
        rows = make_synthetic_rows(12)
        rows[0]["c_record"]["admitted"] = 9
        rows[0]["c_record"]["walk_lanes"] = 8
        rows[0]["c_timed"]["constructed"] = 11
        rows[0]["c_timed"]["construct_admitted"] = 9
        rows[0]["c_timed"]["walk_lanes"] = 8
        res = score.evaluate_run(SAMPLE_PLAN_5, rows)
        self.assertEqual(res["verdict"], "VOID")
        self.assertTrue(
            any("c_record Open admission/routing drifted" in v for v in res["void_reasons"])
        )

    def test_c_edge_copy_over_5pct_warns_without_void(self) -> None:
        rows = make_synthetic_rows(12, c_edge_copy_ns=42_000_000, c_construct_ns=600_000_000)
        res = score.evaluate_run(SAMPLE_PLAN_5, rows, require_i9=True)
        self.assertEqual(res["verdict"], "VALID")
        self.assertTrue(any("edge-copy handover" in w for w in res["warnings"]))
        self.assertAlmostEqual(
            res["construction_diagnostics"]["edge_copy_over_construct_ratio"], 0.07, places=6
        )

    def test_i9_requires_12_rounds(self) -> None:
        plan8 = {**SAMPLE_PLAN_5, "rounds": 8}
        rows8 = make_synthetic_rows(8)
        res_vm = score.evaluate_run(plan8, rows8, require_i9=False)
        self.assertEqual(res_vm["verdict"], "VALID")
        res_i9 = score.evaluate_run(plan8, rows8, require_i9=True)
        self.assertEqual(res_i9["verdict"], "VOID")
        self.assertFalse(res_i9["receipt_eligible"])

    def test_non_i9_host_blocked_when_require_i9(self) -> None:
        plan = {**SAMPLE_PLAN_5, "host": {"cpu_model": "AMD EPYC 9V74"}}
        rows = make_synthetic_rows(12)
        res_vm = score.evaluate_run(plan, rows, require_i9=False)
        self.assertEqual(res_vm["verdict"], "VALID")
        self.assertFalse(res_vm["receipt_eligible"])
        res_i9 = score.evaluate_run(plan, rows, require_i9=True)
        self.assertEqual(res_i9["verdict"], "VOID")
        self.assertFalse(res_i9["receipt_eligible"])

    def test_dirty_or_unknown_git_state_voids_i9_and_blocks_receipt(self) -> None:
        rows = make_synthetic_rows(12)
        for dirty_val in (True, None):
            plan = {**SAMPLE_PLAN_5, "git": {**SAMPLE_PLAN_5["git"], "dirty": dirty_val}}
            res_non_i9 = score.evaluate_run(plan, rows, require_i9=False)
            self.assertFalse(res_non_i9["receipt_eligible"])
            res_i9 = score.evaluate_run(plan, rows, require_i9=True)
            self.assertEqual(res_i9["verdict"], "VOID")
            self.assertFalse(res_i9["receipt_eligible"])
            self.assertTrue(any("dirty or unverified" in v for v in res_i9["void_reasons"]))

    def test_missing_real_control_not_pass_and_voids_i9(self) -> None:
        plan = {
            **SAMPLE_PLAN_5,
            "include_real_control": False,
            "arms": list(runner.arms_for_factors(runner.FACTORS_5)),
        }
        rows = make_synthetic_rows(12, include_real=False)
        res_vm = score.evaluate_run(plan, rows, require_i9=False)
        self.assertEqual(res_vm["verdict"], "VALID")
        self.assertEqual(res_vm["paired_controls"], "absent")
        self.assertFalse(res_vm["receipt_eligible"])
        res_i9 = score.evaluate_run(plan, rows, require_i9=True)
        self.assertEqual(res_i9["verdict"], "VOID")
        self.assertFalse(res_i9["receipt_eligible"])

    def test_settle_hysteresis_window_rejected(self) -> None:
        with self.assertRaises(ValueError):
            runner.validate_settle(0.2)
        runner.validate_settle(0.0)
        runner.validate_settle(2.0)

    def test_removed_work_violation_voids_run(self) -> None:
        rows = make_synthetic_rows(12)
        s_row = next(r for r in rows if r["arm"] == "S")
        s_row["real_replay_smr"][0] = [1, 15]
        res = score.evaluate_run(SAMPLE_PLAN_5, rows)
        self.assertEqual(res["verdict"], "VOID")
        self.assertEqual(res["oracle_checks"], "fail")
        self.assertTrue(any("removed-work violation" in v for v in res["void_reasons"]))

    def test_non_lock_free_replay_and_missing_fields_void_run(self) -> None:
        rows = make_synthetic_rows(12)
        c_row = next(r for r in rows if r["arm"] == "C")
        c_row["lock_acquires_scm"] = [0, 1, 0]
        res = score.evaluate_run(SAMPLE_PLAN_5, rows)
        self.assertEqual(res["verdict"], "VOID")
        self.assertTrue(
            any("non-lock-free replay" in v and "part C" in v for v in res["void_reasons"])
        )

        rows_missing = make_synthetic_rows(12)
        s_row = next(r for r in rows_missing if r["arm"] == "S")
        del s_row["lock_acquires_scm"]
        res_missing = score.evaluate_run(SAMPLE_PLAN_5, rows_missing)
        self.assertEqual(res_missing["verdict"], "VOID")
        self.assertEqual(res_missing["oracle_checks"], "fail")
        self.assertTrue(
            any("missing/invalid lock_acquires_scm" in v for v in res_missing["void_reasons"])
        )

    def test_plan_drift_between_arms_voids_run(self) -> None:
        rows = make_synthetic_rows(12)
        ctrl = next(r for r in rows if r["arm"] == runner.REAL_CONTROL_ARM)
        ctrl["threads"] = 7
        res = score.evaluate_run(SAMPLE_PLAN_5, rows)
        self.assertEqual(res["verdict"], "VOID")
        self.assertTrue(any("decoder plan drifted" in v for v in res["void_reasons"]))

    def test_broken_scanner_pin_over_10_pct_voids_run(self) -> None:
        plan = {
            **SAMPLE_PLAN_5,
            "placement": {"mode": "scanner-pinned", "taskset_cpus": [1, 2, 3], "scanner_cpu": 0},
        }
        rows = make_synthetic_rows(12, scanner_cpu=0)
        broken = 0
        for r in rows:
            if r["arm"] != runner.REAL_CONTROL_ARM and broken < 25:
                r["scanner_pin_ok"] = False
                broken += 1
        res = score.evaluate_run(plan, rows)
        self.assertEqual(res["verdict"], "VOID")
        self.assertTrue(any("scanner pin broken" in v for v in res["void_reasons"]))

    def test_real_control_drift_and_clock_spread_require_review(self) -> None:
        def drifted_wall(rnd: int, arm: str) -> float:
            if arm == runner.REAL_CONTROL_ARM:
                return 0.180 * (1.0 + 0.005 * rnd)
            return 0.200 * (1.0 + 0.005 * rnd)

        rows = make_synthetic_rows(12, wall_fn=drifted_wall)
        for r in rows:
            if r["arm"] == "S":
                r["perf"]["events"]["cycles"]["value"] = 0.8e9
        res = score.evaluate_run(SAMPLE_PLAN_5, rows)
        self.assertEqual(res["verdict"], "VALID")
        self.assertEqual(res["paired_controls"], "review-required")
        self.assertEqual(res["cache_controls"], "review-required")
        self.assertFalse(res["receipt_eligible"])
        self.assertTrue(any("oracle-store control perturbation" in w for w in res["warnings"]))
        self.assertTrue(any("clock ratio" in w for w in res["warnings"]))

    def test_whole_process_perf_and_multiplexing_require_review(self) -> None:
        rows_whole = make_synthetic_rows(12, perf_scope="whole-process")
        res_whole = score.evaluate_run(SAMPLE_PLAN_5, rows_whole, require_i9=True)
        self.assertEqual(res_whole["verdict"], "VALID")
        self.assertEqual(res_whole["cache_controls"], "review-required")
        self.assertFalse(res_whole["receipt_eligible"])
        self.assertTrue(any("whole-process scope" in w for w in res_whole["warnings"]))

        rows_mux = make_synthetic_rows(12)
        rows_mux[0]["perf"]["events"]["cycles"]["enabled_pct"] = 75.0
        res_mux = score.evaluate_run(SAMPLE_PLAN_5, rows_mux, require_i9=True)
        self.assertEqual(res_mux["verdict"], "VALID")
        self.assertEqual(res_mux["cache_controls"], "review-required")
        self.assertFalse(res_mux["receipt_eligible"])
        self.assertTrue(any("multiplexed" in w for w in res_mux["warnings"]))

    def test_emit_receipt_5factor_validates_against_model_pressure(self) -> None:
        rows = make_synthetic_rows(12)
        res = score.evaluate_run(SAMPLE_PLAN_5, rows, require_i9=True)
        receipt = score.build_receipt_candidate(
            SAMPLE_PLAN_5,
            res,
            rows_path="frontier/model/2026-12-01-s5-wikidata-10t.jsonl",
            evidence=[{"commit": "d" * 40, "path": "ideal-screen/run.tar.gz"}],
        )
        self.assertEqual(receipt["schema"], 1)
        self.assertEqual(receipt["state"], "validated")
        self.assertEqual(receipt["cells"][0]["parts"], ["S", "C", "M", "R", "D"])
        self.assertEqual(receipt["cells"][0]["cache_controls"], "pass")
        with self.assertRaises(ValueError):
            score.build_receipt_candidate(SAMPLE_PLAN_5, res, rows_path="../escape.jsonl")
        bad_res = {**res, "receipt_eligible": False}
        with self.assertRaises(ValueError):
            score.build_receipt_candidate(
                SAMPLE_PLAN_5, bad_res, rows_path="frontier/model/ok.jsonl"
            )

    def test_lscpu_and_placement_parsing(self) -> None:
        sample = (
            "CPU NODE SOCKET CORE L1d:L1i:L2:L3 ONLINE\n"
            "  0    0      0    0 0:0:0:0       yes\n"
            "  1    0      0    1 1:1:1:0       yes\n"
            "  2    0      0    0 0:0:0:0       yes\n"
            "  3    0      0    1 1:1:1:0       yes\n"
        )
        topo = runner.parse_lscpu_e(sample)
        self.assertEqual(topo, [[0, 2], [1, 3]])
        sp = runner.resolve_placement("spread", 2, topo, None)
        self.assertEqual(sp["taskset_cpus"], [0, 1])
        pin = runner.resolve_placement("scanner-pinned", 2, topo, 0)
        self.assertEqual(pin["scanner_cpu"], 0)
        self.assertEqual(pin["taskset_cpus"], [1, 3])
        self.assertEqual(pin["real_control_cpus"], [0, 1, 2, 3])

    def test_parse_perf_csv(self) -> None:
        csv_text = (
            "1234567,,cycles,1000000,100.00,,\n"
            "900000,,ref-cycles,1000000,100.00,,\n"
            "42000,,cpu/event=0xd1,umask=0x20/,1000000,100.00,,\n"
            "nan,,bad-val,1000000,inf,,\n"
        )
        parsed = runner.parse_perf_csv(csv_text)
        self.assertAlmostEqual(parsed["cycles"]["value"], 1234567.0)
        self.assertAlmostEqual(parsed["ref-cycles"]["enabled_pct"], 100.0)
        self.assertAlmostEqual(parsed["cpu/event=0xd1,umask=0x20/"]["value"], 42000.0)
        self.assertAlmostEqual(parsed["cpu/event=0xd1,umask=0x20/"]["enabled_pct"], 100.0)
        self.assertIsNone(parsed["bad-val"]["value"])
        self.assertIsNone(parsed["bad-val"]["enabled_pct"])

    def test_missing_or_invalid_expected_hash_voids_run(self) -> None:
        rows = make_synthetic_rows(12)
        for bad_hash in (None, "", "not-a-sha256"):
            plan = {**SAMPLE_PLAN_5, "expected_output_sha256": bad_hash}
            res = score.evaluate_run(plan, rows, require_i9=False)
            self.assertEqual(res["verdict"], "VOID")
            self.assertFalse(res["receipt_eligible"])
            self.assertTrue(any("expected_output_sha256" in v for v in res["void_reasons"]))

    def test_receipt_eligible_enforces_i9_rounds_and_lanes_without_require_i9(self) -> None:
        plan8 = {**SAMPLE_PLAN_5, "rounds": 8}
        rows8 = make_synthetic_rows(8)
        res8 = score.evaluate_run(plan8, rows8, require_i9=False)
        self.assertEqual(res8["verdict"], "VALID")
        self.assertFalse(res8["receipt_eligible"])
        with self.assertRaises(ValueError):
            score.build_receipt_candidate(plan8, res8, rows_path="frontier/model/r8.jsonl")

        rows_no_lanes = make_synthetic_rows(12, c_admitted=10, c_walk_lanes=0, c_walk_fallback=10)
        res_nl = score.evaluate_run(SAMPLE_PLAN_5, rows_no_lanes, require_i9=False)
        self.assertEqual(res_nl["verdict"], "VALID")
        self.assertFalse(res_nl["receipt_eligible"])

    def test_perf_incomplete_non_clock_mux_scope_and_event_normalization(self) -> None:
        # 1. Partial perf coverage (only 1 row has perf) must NOT pass cache_controls.
        rows_partial = make_synthetic_rows(12)
        for r in rows_partial[1:]:
            r["perf"] = None
        res_partial = score.evaluate_run(SAMPLE_PLAN_5, rows_partial, require_i9=True)
        self.assertEqual(res_partial["verdict"], "VALID")
        self.assertEqual(res_partial["cache_controls"], "review-required")
        self.assertFalse(res_partial["receipt_eligible"])
        self.assertTrue(any("incomplete perf" in w for w in res_partial["warnings"]))

        # 2. Non-clock event multiplexing (LLC-load-misses < 99.9%) must require review.
        rows_llc = make_synthetic_rows(12)
        rows_llc[0]["perf"]["events"]["LLC-load-misses"] = {
            "value": 12345.0,
            "enabled_pct": 50.0,
        }
        res_llc = score.evaluate_run(SAMPLE_PLAN_5, rows_llc, require_i9=True)
        self.assertEqual(res_llc["cache_controls"], "review-required")
        self.assertFalse(res_llc["receipt_eligible"])

        # 3. Missing enabled_pct on a counted event must require review.
        rows_nopct = make_synthetic_rows(12)
        rows_nopct[0]["perf"]["events"]["cycles"]["enabled_pct"] = None
        res_nopct = score.evaluate_run(SAMPLE_PLAN_5, rows_nopct, require_i9=True)
        self.assertEqual(res_nopct["cache_controls"], "review-required")
        self.assertFalse(res_nopct["receipt_eligible"])

        # 4. Missing or unknown perf scope must require review.
        rows_scope = make_synthetic_rows(12)
        rows_scope[0]["perf"]["scope"] = ""
        res_scope = score.evaluate_run(SAMPLE_PLAN_5, rows_scope, require_i9=True)
        self.assertEqual(res_scope["cache_controls"], "review-required")
        self.assertFalse(res_scope["receipt_eligible"])

        # 5. Normalized :u / PMU-prefixed event names must pass cleanly when complete.
        rows_norm = make_synthetic_rows(12)
        for r in rows_norm:
            r["perf"]["events"] = {
                "cpu_core/cycles/u": {"value": 1.0e9, "enabled_pct": 100.0},
                "ref-cycles:u": {"value": 7.5e8, "enabled_pct": 100.0},
                "LLC-load-misses:u": {"value": 1.0e5, "enabled_pct": 100.0},
            }
        res_norm = score.evaluate_run(SAMPLE_PLAN_5, rows_norm, require_i9=True)
        self.assertEqual(res_norm["verdict"], "VALID")
        self.assertEqual(res_norm["cache_controls"], "pass")
        self.assertTrue(res_norm["receipt_eligible"])

    def test_c_walk_ns_missing_edge_copy_per_arm_warning_and_store_distinct(self) -> None:
        # Non-zero walk_ns on C-ideal arm must VOID.
        rows_w = make_synthetic_rows(12)
        c_row = next(r for r in rows_w if r["arm"] == "C")
        c_row["c_timed"]["walk_ns"] = 100
        res_w = score.evaluate_run(SAMPLE_PLAN_5, rows_w)
        self.assertEqual(res_w["verdict"], "VOID")
        self.assertEqual(res_w["oracle_checks"], "fail")

        # Zero replay_edge_copy_bytes with walk_lanes > 0 must VOID.
        rows_b = make_synthetic_rows(12)
        c_row = next(r for r in rows_b if r["arm"] == "C")
        c_row["c_timed"]["replay_edge_copy_bytes"] = 0
        res_b = score.evaluate_run(SAMPLE_PLAN_5, rows_b)
        self.assertEqual(res_b["verdict"], "VOID")
        self.assertTrue(any("missing edge-copy bytes" in v for v in res_b["void_reasons"]))

        # SC exceeding 5% handover ratio while C stays at 2% must emit warning naming SC.
        rows_sc = make_synthetic_rows(12)
        for r in rows_sc:
            if r["arm"] == "SC":
                r["c_timed"]["replay_edge_copy_ns"] = 48_000_000
        res_sc = score.evaluate_run(SAMPLE_PLAN_5, rows_sc, require_i9=True)
        self.assertEqual(res_sc["verdict"], "VALID")
        self.assertTrue(
            any("edge-copy handover" in w and "SC=8.00%" in w for w in res_sc["warnings"])
        )

        # store_distinct_scmr drift must set cache_controls=review-required.
        rows_sd = make_synthetic_rows(12)
        rows_sd[0]["store_distinct_scmr"] = [16, 10, 16, 16]
        res_sd = score.evaluate_run(SAMPLE_PLAN_5, rows_sd, require_i9=True)
        self.assertEqual(res_sd["cache_controls"], "review-required")
        self.assertFalse(res_sd["receipt_eligible"])
        self.assertTrue(any("store_distinct_scmr" in w for w in res_sd["warnings"]))

    def test_real_default_duplicate_invalid_wall_and_copied_bytes_void(self) -> None:
        # Duplicate real-default round must VOID instead of silently overwriting.
        rows_dup = make_synthetic_rows(12)
        dup = dict(next(r for r in rows_dup if r["arm"] == runner.REAL_CONTROL_ARM))
        rows_dup.append(dup)
        res_dup = score.evaluate_run(SAMPLE_PLAN_5, rows_dup)
        self.assertEqual(res_dup["verdict"], "VOID")
        self.assertTrue(any("duplicate real-default" in v for v in res_dup["void_reasons"]))

        # Non-positive wall on real-default must VOID cleanly without raising math domain error.
        rows_zero = make_synthetic_rows(12)
        ctrl = next(r for r in rows_zero if r["arm"] == runner.REAL_CONTROL_ARM)
        ctrl["wall"] = 0.0
        res_zero = score.evaluate_run(SAMPLE_PLAN_5, rows_zero)
        self.assertEqual(res_zero["verdict"], "VOID")
        self.assertTrue(any("invalid timing or round" in v for v in res_zero["void_reasons"]))

        # copied_bytes mismatch on real-default must VOID.
        rows_cp = make_synthetic_rows(12)
        ctrl = next(r for r in rows_cp if r["arm"] == runner.REAL_CONTROL_ARM)
        ctrl["copied_bytes"] = 0
        res_cp = score.evaluate_run(SAMPLE_PLAN_5, rows_cp)
        self.assertEqual(res_cp["verdict"], "VOID")
        self.assertTrue(any("copied_bytes mismatch" in v for v in res_cp["void_reasons"]))

    def test_run_child_wait4_timeout_kills_process_group(self) -> None:
        import os
        import time

        with tempfile.TemporaryDirectory(prefix="ideal-pgkill-") as tmp_s:
            pid_file = Path(tmp_s) / "grandchild.pid"
            script = (
                f"import os, subprocess, sys, time\n"
                f"p = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])\n"
                f"open({str(pid_file)!r}, 'w').write(str(p.pid))\n"
                f"time.sleep(60)\n"
            )
            res = runner.run_child_wait4(
                [sys.executable, "-c", script], env=dict(os.environ), timeout=0.4
            )
            self.assertTrue(res["timed_out"])
            self.assertTrue(pid_file.exists())
            gpid = int(pid_file.read_text(encoding="utf-8").strip())
            # Allow brief kernel reap window; grandchild in the killed process group must be gone.
            alive = True
            for _ in range(20):
                try:
                    os.kill(gpid, 0)
                    time.sleep(0.05)
                except ProcessLookupError:
                    alive = False
                    break
            self.assertFalse(alive, f"grandchild pid {gpid} survived process-group timeout kill")

    def test_cli_score_valid_void_and_emit_receipt(self) -> None:
        with tempfile.TemporaryDirectory(prefix="ideal-score-cli-") as tmp_s:
            d = Path(tmp_s)
            (d / "plan.json").write_text(json.dumps(SAMPLE_PLAN_5), encoding="utf-8")
            rows = make_synthetic_rows(12)
            (d / "raw_runs.jsonl").write_text(
                "\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8"
            )
            out_json = d / "scored.json"
            receipt_json = d / "receipt.json"
            rc = score.main(
                [
                    "--dir",
                    str(d),
                    "--require-i9",
                    "--json",
                    "--out",
                    str(out_json),
                    "--emit-receipt",
                    str(receipt_json),
                    "--rows-path",
                    "frontier/model/test.jsonl",
                ]
            )
            self.assertEqual(rc, 0)
            scored = json.loads(out_json.read_text(encoding="utf-8"))
            self.assertEqual(scored["verdict"], "VALID")
            self.assertTrue(scored["receipt_eligible"])
            receipt = json.loads(receipt_json.read_text(encoding="utf-8"))
            self.assertEqual(receipt["baseline"], "b" * 40)
            self.assertEqual(receipt["cells"][0]["parts"], ["S", "C", "M", "R", "D"])
            rows[0]["hash"] = "0" * 64
            (d / "raw_runs.jsonl").write_text(
                "\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8"
            )
            rc_bad = score.main(["--dir", str(d), "--require-i9"])
            self.assertEqual(rc_bad, 1)


def _verify_fifo_handshake(cmd: list[str], tmp: Path) -> None:
    r"""Simulate Linux perf stat --control=fifo:ctl,ack with NUL-terminated ack\n\0 replies."""
    import os
    import subprocess
    import threading

    ctl = tmp / "ctl.fifo"
    ack = tmp / "ack.fifo"
    os.mkfifo(ctl)
    os.mkfifo(ack)
    seen: list[str] = []
    err: list[BaseException] = []

    def responder() -> None:
        try:
            with (
                os.fdopen(os.open(ctl, os.O_RDWR), "rb", buffering=0) as ctl_f,
                os.fdopen(os.open(ack, os.O_RDWR), "wb", buffering=0) as ack_f,
            ):
                for _ in range(2):
                    buf = bytearray()
                    while not buf.endswith(b"\n"):
                        ch = ctl_f.read(1)
                        if not ch:
                            break
                        buf.extend(ch)
                    seen.append(buf.decode("utf-8").strip())
                    ack_f.write(b"ack\n\x00")
        except BaseException as exc:  # pragma: no cover
            err.append(exc)

    t = threading.Thread(target=responder, daemon=True)
    t.start()
    try:
        full_cmd = cmd + ["--perf-ctl-fifo", str(ctl), "--perf-ack-fifo", str(ack)]
        proc = subprocess.run(full_cmd, capture_output=True, text=True, timeout=60, check=False)
        t.join(timeout=5)
        assert not err, f"FIFO responder failed: {err[0]}"
        assert proc.returncode == 0, f"binary failed under FIFO control: {proc.stderr}"
        assert seen == ["enable", "disable"], f"unexpected FIFO commands: {seen}"
        row = json.loads(proc.stdout.strip().splitlines()[-1])
        assert row["termination"] == "success"
    finally:
        ctl.unlink(missing_ok=True)
        ack.unlink(missing_ok=True)


def run_live_e2e(screen_bin: Path, real_bin: Path) -> None:
    """Run an 8-round 5-factor (17-arm) paired screen end-to-end plus FIFO perf handshake tests."""
    open_stream = smoke.keyed_records(64)
    dense_stream = bytes(range(256)) * 600
    output = open_stream + dense_stream + open_stream
    digest = hashlib.sha256(output).hexdigest()
    with tempfile.TemporaryDirectory(prefix="ideal-screen-e2e-") as tmp_s:
        tmp = Path(tmp_s)
        corpus = tmp / "multi.bz2"
        corpus.write_bytes(
            bz2.compress(open_stream, 9)
            + bz2.compress(dense_stream, 1)
            + bz2.compress(open_stream, 9)
        )
        _verify_fifo_handshake([str(screen_bin), str(corpus), "8", "SC", digest], tmp)
        _verify_fifo_handshake([str(real_bin), str(corpus), "8", digest], tmp)

        plan = runner.build_plan(
            corpus=corpus,
            expected_sha256=digest,
            threads=8,
            rounds=8,
            placement="unpinned",
            settle=0.0,
            prespin_ms=0,
            seed=20261201,
            include_real_control=True,
            factors=runner.FACTORS_5,
            label="synthetic-e2e-5f-8T-unpinned",
        )
        out_dir = tmp / "run"
        summary = runner.run_plan(
            plan,
            screen_bin=screen_bin,
            real_bin=real_bin,
            out_dir=out_dir,
            use_perf=False,
            timeout=60.0,
            prewarm_s=0.0,
        )
        assert summary["failed"] == 0, f"live e2e had failures: {summary}"
        assert summary["total"] == 17 * 8
        raw_rows = [
            json.loads(ln)
            for ln in (out_dir / "raw_runs.jsonl").read_text(encoding="utf-8").splitlines()
            if ln.strip()
        ]
        res = score.evaluate_run(plan, raw_rows, require_i9=False)
        assert res["verdict"] == "VALID", f"live e2e VOID: {res['void_reasons']}"
        assert not res["receipt_eligible"], "non-i9 synthetic run must not be receipt_eligible"
        assert res["oracle_checks"] == "pass"
        assert res["paired_controls"] in ("pass", "review-required"), res["paired_controls"]
        assert res["cache_controls"] == "unmeasured"
        c_diag = res["construction_diagnostics"]
        assert c_diag["record"]["admitted"] > 0 and c_diag["record"]["walk_lanes"] > 0
        assert c_diag["c_replay_edge_copy_bytes_median"] > 0
        norm_rows = [
            json.loads(ln)
            for ln in (out_dir / "normalized_rows.jsonl").read_text(encoding="utf-8").splitlines()
            if ln.strip()
        ]
        assert len(norm_rows) == 16 * 8
        rep = score.mp.contrasts(norm_rows, ["S", "C", "M", "R", "D"], min_rounds=8)
        assert rep["rounds"] == 8
        ctrl = res["real_default_control"]
        assert math.isfinite(ctrl["none_over_real_geomean"])
        print(score.format_report(res))


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "--live":
        run_live_e2e(Path(sys.argv[2]), Path(sys.argv[3]))
    else:
        unittest.main()
