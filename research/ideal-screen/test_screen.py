#!/usr/bin/env python3
"""Unit and optional end-to-end tests for the paired S/M/R/D ideal-parts screen."""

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

SAMPLE_HASH = "a" * 64
SAMPLE_PLAN = {
    "schema": 1,
    "label": "test-cell",
    "factors": ["S", "M", "R", "D"],
    "screen_arms": list(runner.ARMS),
    "arms": list(runner.ARMS) + [runner.REAL_CONTROL_ARM],
    "include_real_control": True,
    "requested_threads": 10,
    "rounds": 8,
    "settle_s": 0.0,
    "prespin_ms": 0,
    "seed": 42,
    "placement": {"mode": "unpinned", "taskset_cpus": None, "scanner_cpu": None},
    "expected_output_sha256": SAMPLE_HASH,
    "host": {"cpu_model": "Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz"},
    "git": {"head": "b" * 40, "dirty": False, "performance_fingerprint": "c" * 64},
}


def make_synthetic_rows(
    rounds: int = 8,
    *,
    wall_fn=None,
    blocks: int = 16,
    out_bytes: int = 100000,
    include_real: bool = True,
    scanner_cpu: int | None = None,
) -> list[dict]:
    """Generate clean synthetic raw_runs rows for unit testing score.evaluate_run."""
    rows: list[dict] = []
    pos = 0
    for rnd in range(rounds):
        arms = list(runner.ARMS) + ([runner.REAL_CONTROL_ARM] if include_real else [])
        for order, arm in enumerate(arms):
            if wall_fn is not None:
                wall = wall_fn(rnd, arm)
            else:
                # Base 0.200s, S saves ~10%, M saves ~3%, R saves ~4%, D saves ~2%, SxM supermult.
                mult = 1.0 + 0.005 * rnd
                if "S" in arm and "M" in arm:
                    w = 0.155 * mult
                elif "S" in arm:
                    w = 0.180 * mult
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
                    "scope": "whole-process",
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
                        "store_distinct_smr": [blocks, blocks, blocks],
                        "store_bytes_smr": [4000000, 3000000, 10000000],
                        "lock_acquires_sm": [0, 0],
                        "frozen_lock_free_sm": ["S" in arm, "M" in arm],
                        "scanner_cpu": scanner_cpu,
                        "scanner_pin_ok": True if scanner_cpu is not None else None,
                    }
                )
            else:
                base["copied_bytes"] = out_bytes
            rows.append(base)
            pos += 1
    return rows


class ScreenUnitTests(unittest.TestCase):
    def test_valid_run_scores_contrasts_and_receipt_eligibility(self) -> None:
        rows = make_synthetic_rows(8)
        res = score.evaluate_run(SAMPLE_PLAN, rows, require_i9=True)
        self.assertEqual(res["verdict"], "VALID")
        self.assertTrue(res["receipt_eligible"])
        self.assertEqual(res["oracle_checks"], "pass")
        self.assertEqual(res["paired_controls"], "pass")
        self.assertIn("S", res["opportunities"]["direct"])
        self.assertIn("MxS", res["opportunities"]["complementary"])
        self.assertAlmostEqual(
            res["real_default_control"]["none_over_real_geomean"], 1.0, places=6
        )

    def test_non_i9_host_blocked_when_require_i9(self) -> None:
        plan = {**SAMPLE_PLAN, "host": {"cpu_model": "AMD EPYC 9V74"}}
        rows = make_synthetic_rows(8)
        res_vm = score.evaluate_run(plan, rows, require_i9=False)
        self.assertEqual(res_vm["verdict"], "VALID")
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
        rows = make_synthetic_rows(8)
        s_row = next(r for r in rows if r["arm"] == "S")
        s_row["real_replay_smr"][0] = [1, 15]
        res = score.evaluate_run(SAMPLE_PLAN, rows)
        self.assertEqual(res["verdict"], "VOID")
        self.assertEqual(res["oracle_checks"], "fail")
        self.assertTrue(any("removed-work violation" in v for v in res["void_reasons"]))

    def test_non_lock_free_replay_voids_run(self) -> None:
        rows = make_synthetic_rows(8)
        m_row = next(r for r in rows if r["arm"] == "M")
        m_row["lock_acquires_sm"] = [0, 2]
        res = score.evaluate_run(SAMPLE_PLAN, rows)
        self.assertEqual(res["verdict"], "VOID")
        self.assertTrue(any("non-lock-free replay" in v for v in res["void_reasons"]))

    def test_plan_drift_between_arms_voids_run(self) -> None:
        rows = make_synthetic_rows(8)
        ctrl = next(r for r in rows if r["arm"] == runner.REAL_CONTROL_ARM)
        ctrl["threads"] = 7
        res = score.evaluate_run(SAMPLE_PLAN, rows)
        self.assertEqual(res["verdict"], "VOID")
        self.assertTrue(any("decoder plan drifted" in v for v in res["void_reasons"]))

    def test_broken_scanner_pin_over_10_pct_voids_run(self) -> None:
        plan = {
            **SAMPLE_PLAN,
            "placement": {"mode": "scanner-pinned", "taskset_cpus": [1, 2, 3], "scanner_cpu": 0},
        }
        rows = make_synthetic_rows(8, scanner_cpu=0)
        # Break pin on 12 of 88 screen rows (>10%)
        broken = 0
        for r in rows:
            if r["arm"] != runner.REAL_CONTROL_ARM and broken < 12:
                r["scanner_pin_ok"] = False
                broken += 1
        res = score.evaluate_run(plan, rows)
        self.assertEqual(res["verdict"], "VOID")
        self.assertTrue(any("scanner pin broken" in v for v in res["void_reasons"]))

    def test_real_control_drift_and_clock_spread_warn(self) -> None:
        def drifted_wall(rnd: int, arm: str) -> float:
            if arm == runner.REAL_CONTROL_ARM:
                return 0.180 * (1.0 + 0.005 * rnd)
            return 0.200 * (1.0 + 0.005 * rnd)

        rows = make_synthetic_rows(8, wall_fn=drifted_wall)
        for r in rows:
            if r["arm"] == "S":
                r["perf"]["events"]["cycles"]["value"] = 0.8e9
        res = score.evaluate_run(SAMPLE_PLAN, rows)
        self.assertEqual(res["verdict"], "VALID")
        self.assertTrue(any("oracle-store control perturbation" in w for w in res["warnings"]))
        self.assertTrue(any("clock ratio" in w for w in res["warnings"]))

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

    def test_parse_perf_csv(self) -> None:
        csv_text = "1234567,,cycles,1000000,100.00,,\n900000,,ref-cycles,1000000,100.00,,\n"
        parsed = runner.parse_perf_csv(csv_text)
        self.assertAlmostEqual(parsed["cycles"]["value"], 1234567.0)
        self.assertAlmostEqual(parsed["ref-cycles"]["enabled_pct"], 100.0)

    def test_cli_score_valid_and_void_exit_codes(self) -> None:
        with tempfile.TemporaryDirectory(prefix="ideal-score-cli-") as tmp_s:
            d = Path(tmp_s)
            (d / "plan.json").write_text(json.dumps(SAMPLE_PLAN), encoding="utf-8")
            rows = make_synthetic_rows(8)
            (d / "raw_runs.jsonl").write_text(
                "\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8"
            )
            out_json = d / "scored.json"
            rc = score.main(["--dir", str(d), "--require-i9", "--json", "--out", str(out_json)])
            self.assertEqual(rc, 0)
            scored = json.loads(out_json.read_text(encoding="utf-8"))
            self.assertEqual(scored["verdict"], "VALID")
            self.assertTrue(scored["receipt_eligible"])
            # Corrupt one hash -> VOID (rc == 1)
            rows[0]["hash"] = "0" * 64
            (d / "raw_runs.jsonl").write_text(
                "\n".join(json.dumps(r) for r in rows) + "\n", encoding="utf-8"
            )
            rc_bad = score.main(["--dir", str(d), "--require-i9"])
            self.assertEqual(rc_bad, 1)


def run_live_e2e(screen_bin: Path, real_bin: Path) -> None:
    """Run an 8-round paired screen end-to-end on real binaries and score via model_pressure."""
    first = b'{"id":"Q23","label":"alpha","P31":3,"lang":"en"}\n' * 10000
    second = bytes(range(256)) * 600
    output = first + second
    digest = hashlib.sha256(output).hexdigest()
    with tempfile.TemporaryDirectory(prefix="ideal-screen-e2e-") as tmp_s:
        tmp = Path(tmp_s)
        corpus = tmp / "multi.bz2"
        corpus.write_bytes(bz2.compress(first, 1) + bz2.compress(second, 1))
        plan = runner.build_plan(
            corpus=corpus,
            expected_sha256=digest,
            threads=4,
            rounds=8,
            placement="unpinned",
            settle=0.0,
            prespin_ms=0,
            seed=20261130,
            include_real_control=True,
            label="synthetic-e2e-4T-unpinned",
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
        assert summary["total"] == 12 * 8
        raw_rows = [
            json.loads(ln)
            for ln in (out_dir / "raw_runs.jsonl").read_text(encoding="utf-8").splitlines()
            if ln.strip()
        ]
        res = score.evaluate_run(plan, raw_rows, require_i9=False)
        assert res["verdict"] == "VALID", f"live e2e VOID: {res['void_reasons']}"
        assert not res["receipt_eligible"], "non-i9 synthetic run must not be receipt_eligible"
        assert res["oracle_checks"] == "pass"
        assert res["paired_controls"] == "pass"
        # Also verify normalized_rows.jsonl feeds model_pressure.contrasts directly
        norm_rows = [
            json.loads(ln)
            for ln in (out_dir / "normalized_rows.jsonl").read_text(encoding="utf-8").splitlines()
            if ln.strip()
        ]
        assert len(norm_rows) == 11 * 8
        rep = score.mp.contrasts(norm_rows, ["S", "M", "R", "D"], min_rounds=8)
        assert rep["rounds"] == 8
        ctrl = res["real_default_control"]
        assert math.isfinite(ctrl["none_over_real_geomean"])
        print(score.format_report(res))


if __name__ == "__main__":
    if len(sys.argv) == 4 and sys.argv[1] == "--live":
        run_live_e2e(Path(sys.argv[2]), Path(sys.argv[3]))
    else:
        unittest.main()
