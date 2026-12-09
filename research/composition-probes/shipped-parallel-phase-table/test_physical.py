#!/usr/bin/env python3
"""Unit tests for T97 physical.py driver/scorer and physical.sh wrapper."""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as p  # noqa: E402


def make_sample(
    *,
    arm: str,
    mode: str,
    round_idx: int,
    wall_ms: float,
    exp_bytes: int = p.X4_DECODED_BYTES,
    hash64: str = "0123456789abcdef",
    workers: int = 8,
    window: int = 32,
    scan_huff_ms: float = 145.0,
    scan_slot_wait_ms: float = 0.2,
    worker_wait_ms: float = 600.0,
    starve_scan_ms: float = 580.0,
    active_w: float = 3.8,
    run_form_ms: float = 95.0,
    slot_prep_ms: float = 80.0,
    induce_ms: float = 120.0,
    wire_ms: float = 40.0,
    emit_ms: float = 200.0,
    rle1_ms: float = 35.0,
    failed_ms: float = 0.0,
    fallback_ms: float = 0.0,
    reader_wait_ms: float = 125.0,
    reader_consume_ms: float = 25.0,
    enabled_pct: float = 100.0,
    residual_extra_ms: float = 0.0,
) -> dict:
    """Build a synthetic T97 run sample matching the harness JSON schema."""
    inv_inner = slot_prep_ms + induce_ms + wire_ms + emit_ms + failed_ms + fallback_ms
    inv_total = inv_inner + residual_extra_ms
    route_name = (
        "open_outright"
        if arm == "shipped_open"
        else ("lazy_cells" if "lazy" in arm else "eager_cells")
    )
    prof = None
    if mode == "profile":
        prof = {
            "worker_threads_observed": workers,
            "total_blocks": 1724,
            "total_decoded_bytes": exp_bytes,
            "wall_trace_ns": int(wall_ms * 1e6),
            "scan_huffman_ns": int(scan_huff_ms * 1e6),
            "scan_send_ns": int(1.0 * 1e6),
            "scan_wait_slot_ns": int(scan_slot_wait_ms * 1e6),
            "scan_wait_input_ns": int(0.5 * 1e6),
            "scan_cpu_ns": int(scan_huff_ms * 1e6),
            "scan_run_ns": int(scan_huff_ms * 1e6),
            "scan_sched_wait_ns": 0,
            "first_issue_ns": int(2.0 * 1e6),
            "last_issue_ns": int((wall_ms - 1.5) * 1e6),
            "tail_after_last_issue_ns": int(1.5 * 1e6),
            "worker_wait_job_ns": int(worker_wait_ms * 1e6),
            "worker_starve_before_last_issue_ns": int((starve_scan_ms + 5.0) * 1e6),
            "worker_starve_while_scanner_scanning_ns": int(starve_scan_ms * 1e6),
            "worker_starve_while_scanner_waiting_ns": int(5.0 * 1e6),
            "worker_run_formation_ns": int(run_form_ms * 1e6),
            "worker_invert_total_ns": int(inv_total * 1e6),
            "worker_slot_prep_ns": int(slot_prep_ms * 1e6),
            "worker_induction_ns": int(induce_ms * 1e6),
            "worker_wire_ns": int(wire_ms * 1e6),
            "worker_emission_ns": int(emit_ms * 1e6),
            "worker_failed_attempt_ns": int(failed_ms * 1e6),
            "worker_fallback_invert_ns": int(fallback_ms * 1e6),
            "worker_rle1_crc_ns": int(rle1_ms * 1e6),
            "worker_ready_publish_ns": int(2.0 * 1e6),
            "worker_cpu_ns": int((run_form_ms + inv_total + rle1_ms) * 1e6),
            "worker_run_ns": int((run_form_ms + inv_total + rle1_ms) * 1e6),
            "worker_sched_wait_ns": 0,
            "active_workers_mean": active_w,
            "active_workers_hist": [0.05] * (workers + 1),
            "median_issue_to_take_ns": 40_000,
            "median_take_to_ready_ns": 500_000,
            "median_ready_to_read_ns": 50_000,
            "reader_wait_ns": int(reader_wait_ms * 1e6),
            "reader_consume_ns": int(reader_consume_ms * 1e6),
            "matched_blocks": 1724,
            "unmatched_blocks": 0,
            "routes": {
                route_name: {
                    "blocks": 1724,
                    "n_rows": exp_bytes,
                    "decoded_bytes": exp_bytes,
                    "byte_share_pct": 100.0,
                    "slot_prep_ns": int(slot_prep_ms * 1e6),
                    "induction_ns": int(induce_ms * 1e6),
                    "wire_ns": int(wire_ms * 1e6),
                    "emission_ns": int(emit_ms * 1e6),
                    "failed_attempt_ns": int(failed_ms * 1e6),
                    "fallback_invert_ns": int(fallback_ms * 1e6),
                }
            },
        }
    return {
        "arm": arm,
        "standing": "shipped" if arm == p.SHIPPED_ARM else "diagnostic_forced_kernel",
        "mode": mode,
        "round": round_idx,
        "position": 0,
        "profile_mode": mode == "profile",
        "requested_threads": 10,
        "resolved_workers": workers,
        "resolved_window": window,
        "is_service": False,
        "is_pipelined": False,
        "wall_ns": int(wall_ms * 1e6),
        "decoded_bytes": exp_bytes,
        "hash64": hash64,
        "sha256": None,
        "rss_kb": 65536,
        "profile": prof,
        "perf": {
            "cycles": {"value": 3.5e9, "enabled_pct": enabled_pct},
            "instructions": {"value": 7.0e9, "enabled_pct": enabled_pct},
            "ref-cycles": {"value": 2.64e9, "enabled_pct": enabled_pct},
            "branch-misses": {"value": 1.0e7, "enabled_pct": enabled_pct},
            "LLC-load-misses": {"value": 1.5e7, "enabled_pct": enabled_pct},
            "task-clock": {"value": 700.0, "enabled_pct": 100.0},
        },
    }


def write_synthetic_run(
    out_dir: Path,
    *,
    smoke: bool = False,
    rounds: int = 4,
    cpu_model: str = "Intel(R) Core(TM) i9-10900K CPU @ 3.70GHz",
    sample_overrides: dict | None = None,
) -> None:
    """Write a complete synthetic manifest.json and samples.jsonl fixture."""
    manifest = {
        "recipe": p.RECIPE,
        "git_head": "0" * 40,
        "smoke": smoke,
        "workload": "wikidata_x1" if smoke else "wikidata_x4",
        "corpus_single_sha256": p.CORPUS_SHA256,
        "expected_decoded_bytes": p.X4_DECODED_BYTES,
        "expected_hash64": "0123456789abcdef",
        "expected_sha256": "a" * 64,
        "requested_threads": 10,
        "rounds": rounds,
        "host": {
            "hostname": "i9-workstation",
            "kernel": "6.11",
            "cpu_model": cpu_model,
            "cpus_online": 20,
            "cpus_allowed": list(range(20)),
        },
    }
    (out_dir / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
    overrides = sample_overrides or {}
    lines = []
    for r in range(rounds):
        for arm in p.ARMS:
            for mode in ("uninst", "profile"):
                base_wall = (
                    158.0
                    if arm == "shipped_open"
                    else (
                        500.0
                        if arm == "diag_lazy_base"
                        else (
                            440.0
                            if arm == "diag_lazy_2946"
                            else (
                                480.0
                                if arm == "diag_lazy_2953"
                                else (
                                    420.0
                                    if arm == "diag_eager_base"
                                    else (400.0 if arm == "diag_eager_2946" else 390.0)
                                )
                            )
                        )
                    )
                )
                kw = dict(arm=arm, mode=mode, round_idx=r, wall_ms=base_wall)
                kw.update(overrides.get("*", {}))
                kw.update(overrides.get((arm, mode), {}))
                kw.update(overrides.get(arm, {}))
                lines.append(json.dumps(make_sample(**kw)))
    (out_dir / "samples.jsonl").write_text("\n".join(lines) + "\n", encoding="utf-8")


class TestPhysical(unittest.TestCase):
    """Tests for T97 scheduling, perf CSV parsing, scoring rules, and shell wrapper."""

    def test_schedule_rotation_and_reversal(self) -> None:
        """Verify arm rotation, odd-round reversal, and paired mode alternation."""
        r0 = p.schedule_round(0)
        r1 = p.schedule_round(1)
        self.assertEqual(len(r0), 2 * len(p.ARMS))
        self.assertEqual(len(set(r0)), 2 * len(p.ARMS))
        self.assertEqual(r0[0][1], "uninst")
        self.assertEqual(r0[1][1], "profile")
        self.assertEqual(r1[0][1], "profile")
        self.assertEqual(r1[1][1], "uninst")
        arms0 = [a for a, m in r0 if m == "uninst"]
        arms1 = [a for a, m in r1 if m == "uninst"]
        self.assertNotEqual(arms0, arms1)
        self.assertEqual(set(arms0), set(p.ARMS))
        self.assertEqual(set(arms1), set(p.ARMS))

    def test_parse_perf_csv(self) -> None:
        """Verify perf stat -x, parsing for supported and unsupported events."""
        with tempfile.TemporaryDirectory() as td:
            csv = Path(td) / "perf.csv"
            csv.write_text(
                "3500000000,,cycles:u,1000000,100.00,,\n"
                "<not supported>,,LLC-load-misses,0,0.00,,\n"
                "700.5,msec,task-clock,700500000,100.00,4.5,CPUs utilized\n",
                encoding="utf-8",
            )
            parsed = p.parse_perf_csv(csv)
            self.assertAlmostEqual(parsed["cycles"]["value"], 3.5e9)
            self.assertAlmostEqual(parsed["cycles"]["enabled_pct"], 100.0)
            self.assertIsNone(parsed["LLC-load-misses"]["value"])
            self.assertAlmostEqual(parsed["task-clock"]["value"], 700.5)

    def test_score_scanner_bound_and_diagnostic_verdicts(self) -> None:
        """Verify SCANNER-BOUND classification, diagnostic labels, and report artifacts."""
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            write_synthetic_run(out)
            summary = p.score_experiment(out)
            self.assertEqual(summary["status"], "VALID")
            self.assertEqual(summary["limiting_stage"], "SCANNER-BOUND")
            self.assertEqual(summary["largest_worker_phase"], "worker_emission")
            self.assertEqual(
                summary["diagnostic_comparisons"]["diag_lazy_2946"]["verdict"], "FASTER"
            )
            self.assertEqual(
                summary["diagnostic_comparisons"]["diag_lazy_2946"]["standing"],
                "DIAGNOSTIC (forced-kernel; not shipped)",
            )
            self.assertTrue((out / "phase_table.tsv").is_file())
            self.assertTrue((out / "routes.tsv").is_file())
            self.assertTrue((out / "report.md").is_file())
            self.assertTrue((out / "outcome.txt").is_file())

    def test_score_worker_bound(self) -> None:
        """Verify WORKER-BOUND classification when scanner stalls on slots and workers saturate."""
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            write_synthetic_run(
                out,
                sample_overrides={
                    "shipped_open": {
                        "scan_huff_ms": 110.0,
                        "scan_slot_wait_ms": 40.0,
                        "worker_wait_ms": 10.0,
                        "starve_scan_ms": 5.0,
                        "active_w": 7.6,
                        "reader_wait_ms": 130.0,
                        "reader_consume_ms": 20.0,
                    }
                },
            )
            summary = p.score_experiment(out)
            self.assertEqual(summary["status"], "VALID")
            self.assertEqual(summary["limiting_stage"], "WORKER-BOUND")

    def test_score_invalidates_multiplexed_and_residual_and_parity(self) -> None:
        """Verify INVALID verdicts on multiplexing, high invert residual, or parity mismatch."""
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            write_synthetic_run(out, sample_overrides={"*": {"enabled_pct": 80.0}})
            summary = p.score_experiment(out)
            self.assertEqual(summary["status"], "INVALID")
            self.assertTrue(any("multiplexed" in e for e in summary["validity_errors"]))

        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            write_synthetic_run(out, sample_overrides={"shipped_open": {"residual_extra_ms": 50.0}})
            summary = p.score_experiment(out)
            self.assertEqual(summary["status"], "INVALID")
            self.assertTrue(
                any("unattributed invert residual" in e for e in summary["validity_errors"])
            )

        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            write_synthetic_run(
                out,
                sample_overrides={("diag_eager_2953", "uninst"): {"hash64": "deadbeefdeadbeef"}},
            )
            summary = p.score_experiment(out)
            self.assertEqual(summary["status"], "INVALID")
            self.assertTrue(any("parity mismatch" in e for e in summary["validity_errors"]))

    def test_score_warns_on_high_overhead(self) -> None:
        """Verify OVERHEAD-WARN triggers when profiled shipped_open exceeds 1.05x uninst."""
        with tempfile.TemporaryDirectory() as td:
            out = Path(td)
            write_synthetic_run(
                out,
                sample_overrides={("shipped_open", "profile"): {"wall_ms": 175.0}},
            )
            summary = p.score_experiment(out)
            self.assertEqual(summary["status"], "VALID")
            self.assertTrue(any("OVERHEAD-WARN" in w for w in summary["warnings"]))

    def test_physical_sh_syntax_and_logger_guard(self) -> None:
        """Verify physical.sh shell syntax, console-logger restoration, and bundle.sh call."""
        sh = HERE / "physical.sh"
        subprocess.run(["bash", "-n", str(sh)], check=True)
        txt = sh.read_text(encoding="utf-8")
        self.assertIn("exec 1>&3 2>&4", txt)
        self.assertIn('wait "$logger"', txt)
        self.assertIn('bash bench/bundle.sh "$dir"', txt)


if __name__ == "__main__":
    unittest.main()
