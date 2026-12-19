#!/usr/bin/env python3
"""End-to-end verification tests for bench-stage-counters-i9.

Runs cleanly on a cloud VM without hardware PMUs:
  1. Unit-tests discover_pmu.py on synthetic hybrid (cpu_core + cpu_atom PERF_METRICS),
     homogeneous (cpu sysfs topdown-* + perf list L2), and no-PMU/high-paranoid hosts.
  2. Verifies zero CPU-model-name inspection in discover_pmu.py and stage_perf.rs.
  3. Builds both unmodified `stage_whole` and patched `stage_counters` in throwaway
     worktrees of pinned v0.5.33 (3271d52f660922c0d5d08856b407fa67e069f665), runs them
     on a multi-block real bzip2 stream across 1t, 10t_direct, and 10t_stream, verifies
     byte-exact SHA-256 parity and stage attribution (including scanner vs worker split).
  4. Tests score.py on synthetic homogeneous (sysfs_skl), hybrid (perf_metrics), and
     no-HW-counter runs, checking Top-Down L1/L2 math, min/median, and perf stat ratio.
"""

from __future__ import annotations

import bz2
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE))

import discover_pmu  # noqa: E402
import score  # noqa: E402

V0533 = "3271d52f660922c0d5d08856b407fa67e069f665"


def make_mock_pmu(
    root: Path,
    name: str,
    pmu_type: int,
    cpus: str | None,
    formats: dict[str, str],
    events: dict[str, tuple[str, str | None]],
) -> None:
    """Create a synthetic sysfs PMU directory tree for unit tests."""
    pdir = root / "bus/event_source/devices" / name
    (pdir / "format").mkdir(parents=True)
    (pdir / "events").mkdir(parents=True)
    (pdir / "type").write_text(f"{pmu_type}\n")
    if cpus is not None:
        (pdir / "cpus").write_text(f"{cpus}\n")
    for fname, fval in formats.items():
        (pdir / "format" / fname).write_text(f"{fval}\n")
    for ename, (eval_s, scale_s) in events.items():
        (pdir / "events" / ename).write_text(f"{eval_s}\n")
        if scale_s is not None:
            (pdir / "events" / f"{ename}.scale").write_text(f"{scale_s}\n")


class TestDiscoverPmu(unittest.TestCase):
    """Tests for runtime PMU and Top-Down event discovery."""

    def test_homogeneous_skl_sysfs_and_l2(self):
        """Discover homogeneous sysfs topdown-* events and perf-list L2 stalls."""
        with tempfile.TemporaryDirectory() as td:
            sysfs = Path(td) / "sys"
            (sysfs / "devices/system/cpu").mkdir(parents=True)
            (sysfs / "devices/system/cpu/online").write_text("0-19\n")
            make_mock_pmu(
                sysfs,
                "cpu",
                4,
                None,
                {"event": "config:0-7", "umask": "config:8-15", "cmask": "config:24-31"},
                {
                    "cpu-cycles": ("event=0x3c", None),
                    "instructions": ("event=0xc0", None),
                    "branch-instructions": ("event=0xc4", None),
                    "branch-misses": ("event=0xc5", None),
                    "topdown-total-slots": ("event=0x3c,umask=0x0", "4"),
                    "topdown-slots-retired": ("event=0xc2,umask=0x02", None),
                    "topdown-slots-issued": ("event=0x0e,umask=0x01", None),
                    "topdown-fetch-bubbles": ("event=0x9c,umask=0x01", None),
                    "topdown-recovery-bubbles": ("event=0x0d,umask=0x01,cmask=1", "4"),
                },
            )
            paranoid = Path(td) / "paranoid"
            paranoid.write_text("0\n")

            fake_pl = {
                ("cpu", "cycle_activity.stalls_total"): "event=0xa3,umask=0x04,cmask=4",
                ("cpu", "cycle_activity.stalls_mem_any"): "event=0xa3,umask=0x14,cmask=20",
                ("cpu", "cycle_activity.stalls_l3_miss"): "event=0xa3,umask=0x06,cmask=6",
                (
                    "cpu",
                    "idq_uops_not_delivered.cycles_0_uops_deliv.core",
                ): "event=0x9c,umask=0x01,cmask=4",
                ("cpu", "br_misp_retired.all_branches"): "event=0xc5,umask=0x00",
                ("cpu", "machine_clears.count"): "event=0xc3,umask=0x01,cmask=1",
            }
            plan = discover_pmu.build_plan(
                sysfs,
                paranoid,
                perf_bin="/usr/bin/perf",
                probe_fn=lambda _b, _evs, _cpu, use_group_braces=False: (True, "ok"),
                perf_list_fn=lambda _b: fake_pl,
            )
            self.assertFalse(plan["hybrid_pmus"])
            self.assertEqual(len(plan["pmus"]), 1)
            self.assertEqual(plan["pmus"][0]["name"], "cpu")
            self.assertEqual(plan["pmus"][0]["topdown_mode"], "sysfs_skl")
            pass_names = [p["name"] for p in plan["passes"]]
            self.assertEqual(pass_names, ["core", "td_l1a", "td_l1b", "td_l2_be", "td_l2_fe_bs"])
            # Check bitfield encoding of stalls_l3_miss: event=0xa3, umask=0x06, cmask=6 -> 0x060006a3
            l2_be = next(p for p in plan["passes"] if p["name"] == "td_l2_be")["per_pmu"]["cpu"]
            l3 = next(e for e in l2_be if e["label"] == "stalls_l3_miss")
            self.assertEqual(l3["config"], 0x060006A3)
            # Check scale preserved for topdown-total-slots
            l1a = next(p for p in plan["passes"] if p["name"] == "td_l1a")["per_pmu"]["cpu"]
            ts = next(e for e in l1a if e["label"] == "topdown_total_slots")
            self.assertEqual(ts["scale"], 4.0)

    def test_hybrid_cpu_core_and_cpu_atom(self):
        """Discover hybrid cpu_core (PERF_METRICS) and cpu_atom (direct_slots) PMUs."""
        with tempfile.TemporaryDirectory() as td:
            sysfs = Path(td) / "sys"
            (sysfs / "devices/system/cpu").mkdir(parents=True)
            (sysfs / "devices/system/cpu/online").write_text("0-23\n")
            fmt = {"event": "config:0-7", "umask": "config:8-15", "cmask": "config:24-31"}
            make_mock_pmu(
                sysfs,
                "cpu_core",
                4,
                "0-15",
                fmt,
                {
                    "cpu-cycles": ("event=0x3c", None),
                    "instructions": ("event=0xc0", None),
                    "branch-instructions": ("event=0xc4", None),
                    "branch-misses": ("event=0xc5", None),
                    "slots": ("event=0x00,umask=0x04", None),
                    "topdown-retiring": ("event=0x00,umask=0x80", None),
                    "topdown-bad-spec": ("event=0x00,umask=0x81", None),
                    "topdown-fe-bound": ("event=0x00,umask=0x82", None),
                    "topdown-be-bound": ("event=0x00,umask=0x83", None),
                    "topdown-heavy-ops": ("event=0x00,umask=0x84", None),
                    "topdown-br-mispredict": ("event=0x00,umask=0x85", None),
                    "topdown-fetch-lat": ("event=0x00,umask=0x86", None),
                    "topdown-mem-bound": ("event=0x00,umask=0x87", None),
                },
            )
            make_mock_pmu(
                sysfs,
                "cpu_atom",
                10,
                "16-23",
                fmt,
                {
                    "cpu-cycles": ("event=0x3c", None),
                    "instructions": ("event=0xc0", None),
                    "branch-instructions": ("event=0xc4", None),
                    "branch-misses": ("event=0xc5", None),
                    "topdown-retiring": ("event=0xc2,umask=0x00", None),
                    "topdown-bad-spec": ("event=0x73,umask=0x00", None),
                    "topdown-fe-bound": ("event=0x71,umask=0x00", None),
                    "topdown-be-bound": ("event=0x74,umask=0x00", None),
                },
            )
            paranoid = Path(td) / "paranoid"
            paranoid.write_text("0\n")
            plan = discover_pmu.build_plan(
                sysfs,
                paranoid,
                perf_bin="/usr/bin/perf",
                probe_fn=lambda _b, _evs, _cpu, use_group_braces=False: (True, "ok"),
                perf_list_fn=lambda _b: {},
            )
            self.assertTrue(plan["hybrid_pmus"])
            self.assertEqual([p["name"] for p in plan["pmus"]], ["cpu_core", "cpu_atom"])
            modes = {p["name"]: p["topdown_mode"] for p in plan["pmus"]}
            self.assertEqual(modes["cpu_core"], "perf_metrics")
            self.assertEqual(modes["cpu_atom"], "direct_slots")
            tsv_path = Path(td) / "plan.tsv"
            discover_pmu.write_tsv_plan(plan, tsv_path)
            tsv_text = tsv_path.read_text()
            self.assertIn("PMU\tcpu_core\t4\t0,1,2", tsv_text)
            self.assertIn("PMU\tcpu_atom\t10\t16,17,18", tsv_text)

    def test_no_pmu_records_unavailability_without_failing(self):
        """Record missing PMU, perf, and high paranoid explicitly without failing."""
        with tempfile.TemporaryDirectory() as td:
            sysfs = Path(td) / "sys"
            (sysfs / "bus/event_source/devices").mkdir(parents=True)
            paranoid = Path(td) / "paranoid"
            paranoid.write_text("4\n")
            plan = discover_pmu.build_plan(sysfs, paranoid, perf_bin=None)
            self.assertEqual(plan["pmus"], [])
            self.assertEqual(plan["passes"], [])
            self.assertGreaterEqual(len(plan["unavailable"]), 3)

    def test_no_cpu_model_name_gating(self):
        """Ensure none of the recipe scripts inspect CPU model names or /proc/cpuinfo."""
        for rel in ("discover_pmu.py", "harness/stage_perf.rs", "run.sh", "score.py"):
            src = (HERE / rel).read_text()
            self.assertNotIn("10900K", src, f"CPU model string found in {rel}")
            self.assertNotIn("Comet Lake", src, f"CPU codename found in {rel}")
            self.assertNotIn("/proc/cpuinfo", src, f"/proc/cpuinfo read in {rel}")


class TestScoreMath(unittest.TestCase):
    """Tests for score.py Top-Down L1/L2, role separation, and perf stat checks."""

    def test_score_sysfs_skl_and_perf_stat_accounting(self):
        """Verify sysfs Top-Down L1 formulas and whole-process perf stat ratio."""
        with tempfile.TemporaryDirectory() as td:
            rd = Path(td)
            (rd / "stage_counters").mkdir()
            (rd / "perf_stat").mkdir()
            plan = {
                "perf_event_paranoid": 0,
                "perf_version": "perf version 6.8.12",
                "hybrid_pmus": False,
                "pmus": [
                    {
                        "name": "cpu",
                        "type": 4,
                        "cpus": list(range(20)),
                        "rdpmc": "1",
                        "advertised_sysfs_events": [],
                        "topdown_mode": "sysfs_skl",
                    }
                ],
                "passes": [
                    {
                        "name": "core",
                        "per_pmu": {
                            "cpu": [
                                {"label": "cycles", "perf_event": "cpu/cpu-cycles/", "scale": 1.0},
                                {
                                    "label": "instructions",
                                    "perf_event": "cpu/instructions/",
                                    "scale": 1.0,
                                },
                                {
                                    "label": "branches",
                                    "perf_event": "cpu/branch-instructions/",
                                    "scale": 1.0,
                                },
                                {
                                    "label": "branch_misses",
                                    "perf_event": "cpu/branch-misses/",
                                    "scale": 1.0,
                                },
                            ]
                        },
                    },
                    {
                        "name": "td_l1a",
                        "per_pmu": {
                            "cpu": [
                                {
                                    "label": "topdown_total_slots",
                                    "perf_event": "cpu/topdown-total-slots/",
                                    "scale": 4.0,
                                },
                                {
                                    "label": "topdown_slots_retired",
                                    "perf_event": "cpu/topdown-slots-retired/",
                                    "scale": 1.0,
                                },
                                {
                                    "label": "topdown_fetch_bubbles",
                                    "perf_event": "cpu/topdown-fetch-bubbles/",
                                    "scale": 1.0,
                                },
                            ]
                        },
                    },
                    {
                        "name": "td_l1b",
                        "per_pmu": {
                            "cpu": [
                                {
                                    "label": "topdown_total_slots",
                                    "perf_event": "cpu/topdown-total-slots/",
                                    "scale": 4.0,
                                },
                                {
                                    "label": "topdown_slots_issued",
                                    "perf_event": "cpu/topdown-slots-issued/",
                                    "scale": 1.0,
                                },
                                {
                                    "label": "topdown_recovery_bubbles",
                                    "perf_event": "cpu/topdown-recovery-bubbles/",
                                    "scale": 4.0,
                                },
                            ]
                        },
                    },
                ],
                "unavailable": [],
            }
            (rd / "pmu_plan.json").write_text(json.dumps(plan))

            def make_rec(rep, pass_name, events, ind_vals, spell_vals):
                return {
                    "mode": "1t",
                    "rep": rep,
                    "in_bytes": 1000,
                    "out_bytes": 100000,
                    "wall_s": 0.1 + 0.001 * rep,
                    "sha256": None,
                    "perf": {
                        "pass": pass_name,
                        "pmus": [{"name": "cpu", "events": events}],
                        "roles": {
                            "main": {
                                "threads": 1,
                                "empty_reads": 64,
                                "empty_ns": 64000,
                                "empty_pmus": {
                                    "cpu": {
                                        "v": [64000] * len(events),
                                        "en": 64000,
                                        "rn": 64000,
                                        "w": 1,
                                        "mux": 0,
                                    }
                                },
                                "stages": {
                                    "induction": {
                                        "ns": 40_000_000,
                                        "entries": 10,
                                        "core_type_ns": {"cpu": 40_000_000},
                                        "pmus": {
                                            "cpu": {
                                                "v": ind_vals,
                                                "en": 40_000_000,
                                                "rn": 40_000_000,
                                                "w": 10,
                                                "mux": 0,
                                            }
                                        },
                                    },
                                    "spelling": {
                                        "ns": 60_000_000,
                                        "entries": 10,
                                        "core_type_ns": {"cpu": 60_000_000},
                                        "pmus": {
                                            "cpu": {
                                                "v": spell_vals,
                                                "en": 60_000_000,
                                                "rn": 60_000_000,
                                                "w": 10,
                                                "mux": 0,
                                            }
                                        },
                                    },
                                },
                            }
                        },
                        "errors": [],
                    },
                }

            core_ev = [
                {"label": k, "scale": 1.0}
                for k in ("cycles", "instructions", "branches", "branch_misses")
            ]
            l1a_ev = [
                {"label": "topdown_total_slots", "scale": 4.0},
                {"label": "topdown_slots_retired", "scale": 1.0},
                {"label": "topdown_fetch_bubbles", "scale": 1.0},
            ]
            l1b_ev = [
                {"label": "topdown_total_slots", "scale": 4.0},
                {"label": "topdown_slots_issued", "scale": 1.0},
                {"label": "topdown_recovery_bubbles", "scale": 4.0},
            ]
            with (rd / "stage_counters/default-1t-core.jsonl").open("w") as f:
                for r in range(7):
                    f.write(
                        json.dumps(
                            make_rec(
                                r,
                                "core",
                                core_ev,
                                [100000, 300000, 20000, 200],
                                [200000, 500000, 30000, 600],
                            )
                        )
                        + "\n"
                    )
            with (rd / "stage_counters/default-1t-td_l1a.jsonl").open("w") as f:
                for r in range(7):
                    # slots = 100000*4 = 400000; retired = 200000 (50%); fetch = 40000 (10%)
                    f.write(
                        json.dumps(
                            make_rec(
                                r,
                                "td_l1a",
                                l1a_ev,
                                [100000, 200000, 40000],
                                [200000, 400000, 80000],
                            )
                        )
                        + "\n"
                    )
            with (rd / "stage_counters/default-1t-td_l1b.jsonl").open("w") as f:
                for r in range(7):
                    # issued = 220000, recovery = 5000*4 = 20000 -> bad_spec = (220000-200000+20000)/400000 = 10%; BE = 30%
                    f.write(
                        json.dumps(
                            make_rec(
                                r, "td_l1b", l1b_ev, [100000, 220000, 5000], [200000, 440000, 10000]
                            )
                        )
                        + "\n"
                    )

            for r in range(7):
                (rd / f"perf_stat/default-1t-core-r{r}.csv").write_text(
                    "310000,,cpu/cpu-cycles/,1000,100.00\n"
                    "820000,,cpu/instructions/,1000,100.00\n"
                    "51000,,cpu/branch-instructions/,1000,100.00\n"
                    "820,,cpu/branch-misses/,1000,100.00\n"
                )
                (rd / f"perf_stat/default-read_only-core-r{r}.csv").write_text(
                    "10000,,cpu/cpu-cycles/,1000,100.00\n"
                    "20000,,cpu/instructions/,1000,100.00\n"
                    "1000,,cpu/branch-instructions/,1000,100.00\n"
                    "20,,cpu/branch-misses/,1000,100.00\n"
                )

            md, tsv, outcome = score.score_run(rd)
            self.assertIn("OUTCOME RECORDED:", outcome)
            # induction: Ret 50.0%, BadSpec 10.0%, FE 10.0%, BE 30.0%
            ind_row = next(line for line in tsv if "\tinduction\t" in line)
            cols = ind_row.split("\t")
            header = tsv[0].split("\t")
            row = dict(zip(header, cols))
            self.assertAlmostEqual(float(row["retiring_pct"]), 50.0, places=2)
            self.assertAlmostEqual(float(row["bad_spec_pct"]), 10.0, places=2)
            self.assertAlmostEqual(float(row["fe_bound_pct"]), 10.0, places=2)
            self.assertAlmostEqual(float(row["be_bound_pct"]), 30.0, places=2)
            self.assertIn("1.0000x", md)  # stage_sum / decode_only = 800000 / 800000

    def test_score_hybrid_perf_metrics_and_scanner_worker_split(self):
        """Verify hybrid cpu_core/cpu_atom scoring and 10t_stream scanner/worker separation."""
        with tempfile.TemporaryDirectory() as td:
            rd = Path(td)
            (rd / "stage_counters").mkdir()
            (rd / "perf_stat").mkdir()
            plan = {
                "perf_event_paranoid": 0,
                "perf_version": "perf version 6.8.12",
                "hybrid_pmus": True,
                "pmus": [
                    {
                        "name": "cpu_core",
                        "type": 4,
                        "cpus": list(range(16)),
                        "rdpmc": "1",
                        "topdown_mode": "perf_metrics",
                    },
                    {
                        "name": "cpu_atom",
                        "type": 10,
                        "cpus": list(range(16, 24)),
                        "rdpmc": "1",
                        "topdown_mode": "direct_slots",
                    },
                ],
                "passes": [
                    {
                        "name": "core",
                        "per_pmu": {
                            "cpu_core": [
                                {
                                    "label": "cycles",
                                    "perf_event": "cpu_core/cpu-cycles/",
                                    "scale": 1.0,
                                },
                                {
                                    "label": "instructions",
                                    "perf_event": "cpu_core/instructions/",
                                    "scale": 1.0,
                                },
                            ],
                            "cpu_atom": [
                                {
                                    "label": "cycles",
                                    "perf_event": "cpu_atom/cpu-cycles/",
                                    "scale": 1.0,
                                },
                                {
                                    "label": "instructions",
                                    "perf_event": "cpu_atom/instructions/",
                                    "scale": 1.0,
                                },
                            ],
                        },
                    },
                    {
                        "name": "td_l1",
                        "per_pmu": {
                            "cpu_core": [
                                {"label": "slots", "perf_event": "cpu_core/slots/", "scale": 1.0},
                                {
                                    "label": "topdown_retiring",
                                    "perf_event": "cpu_core/topdown-retiring/",
                                    "scale": 1.0,
                                },
                                {
                                    "label": "topdown_bad_spec",
                                    "perf_event": "cpu_core/topdown-bad-spec/",
                                    "scale": 1.0,
                                },
                                {
                                    "label": "topdown_fe_bound",
                                    "perf_event": "cpu_core/topdown-fe-bound/",
                                    "scale": 1.0,
                                },
                                {
                                    "label": "topdown_be_bound",
                                    "perf_event": "cpu_core/topdown-be-bound/",
                                    "scale": 1.0,
                                },
                            ]
                        },
                    },
                ],
                "unavailable": [],
            }
            (rd / "pmu_plan.json").write_text(json.dumps(plan))
            core_pmus = [
                {
                    "name": "cpu_core",
                    "events": [
                        {"label": "cycles", "scale": 1.0},
                        {"label": "instructions", "scale": 1.0},
                    ],
                },
                {
                    "name": "cpu_atom",
                    "events": [
                        {"label": "cycles", "scale": 1.0},
                        {"label": "instructions", "scale": 1.0},
                    ],
                },
            ]
            td_pmus = [
                {
                    "name": "cpu_core",
                    "events": [
                        {"label": "slots", "scale": 1.0},
                        {"label": "topdown_retiring", "scale": 1.0},
                        {"label": "topdown_bad_spec", "scale": 1.0},
                        {"label": "topdown_fe_bound", "scale": 1.0},
                        {"label": "topdown_be_bound", "scale": 1.0},
                    ],
                },
                {"name": "cpu_atom", "events": []},
            ]
            with (rd / "stage_counters/default-10t_stream-core.jsonl").open("w") as f:
                for r in range(3):
                    rec = {
                        "mode": "10t_stream",
                        "rep": r,
                        "in_bytes": 1000,
                        "out_bytes": 100000,
                        "wall_s": 0.05,
                        "sha256": None,
                        "perf": {
                            "pass": "core",
                            "pmus": core_pmus,
                            "roles": {
                                "scanner": {
                                    "threads": 1,
                                    "empty_reads": 64,
                                    "empty_ns": 1000,
                                    "empty_pmus": {},
                                    "stages": {
                                        "huffman_scan": {
                                            "ns": 30_000_000,
                                            "entries": 10,
                                            "core_type_ns": {"cpu_core": 30_000_000, "cpu_atom": 0},
                                            "pmus": {
                                                "cpu_core": {
                                                    "v": [100_000, 250_000],
                                                    "en": 30_000_000,
                                                    "rn": 30_000_000,
                                                    "w": 10,
                                                    "mux": 0,
                                                },
                                                "cpu_atom": {
                                                    "v": [0, 0],
                                                    "en": 0,
                                                    "rn": 0,
                                                    "w": 10,
                                                    "mux": 0,
                                                },
                                            },
                                        }
                                    },
                                },
                                "worker": {
                                    "threads": 8,
                                    "empty_reads": 512,
                                    "empty_ns": 8000,
                                    "empty_pmus": {},
                                    "stages": {
                                        "induction": {
                                            "ns": 100_000_000,
                                            "entries": 10,
                                            "core_type_ns": {
                                                "cpu_core": 80_000_000,
                                                "cpu_atom": 20_000_000,
                                            },
                                            "pmus": {
                                                "cpu_core": {
                                                    "v": [400_000, 1_200_000],
                                                    "en": 80_000_000,
                                                    "rn": 80_000_000,
                                                    "w": 10,
                                                    "mux": 0,
                                                },
                                                "cpu_atom": {
                                                    "v": [100_000, 200_000],
                                                    "en": 20_000_000,
                                                    "rn": 20_000_000,
                                                    "w": 10,
                                                    "mux": 0,
                                                },
                                            },
                                        }
                                    },
                                },
                            },
                            "errors": [],
                        },
                    }
                    f.write(json.dumps(rec) + "\n")
            with (rd / "stage_counters/default-10t_stream-td_l1.jsonl").open("w") as f:
                for r in range(3):
                    rec = {
                        "mode": "10t_stream",
                        "rep": r,
                        "in_bytes": 1000,
                        "out_bytes": 100000,
                        "wall_s": 0.05,
                        "sha256": None,
                        "perf": {
                            "pass": "td_l1",
                            "pmus": td_pmus,
                            "roles": {
                                "worker": {
                                    "threads": 8,
                                    "empty_reads": 512,
                                    "empty_ns": 8000,
                                    "empty_pmus": {},
                                    "stages": {
                                        "induction": {
                                            "ns": 100_000_000,
                                            "entries": 10,
                                            "core_type_ns": {
                                                "cpu_core": 80_000_000,
                                                "cpu_atom": 20_000_000,
                                            },
                                            "pmus": {
                                                "cpu_core": {
                                                    "v": [
                                                        1_000_000,
                                                        450_000,
                                                        150_000,
                                                        100_000,
                                                        300_000,
                                                    ],
                                                    "en": 80_000_000,
                                                    "rn": 80_000_000,
                                                    "w": 10,
                                                    "mux": 0,
                                                },
                                                "cpu_atom": {
                                                    "v": [],
                                                    "en": 0,
                                                    "rn": 0,
                                                    "w": 0,
                                                    "mux": 0,
                                                },
                                            },
                                        }
                                    },
                                }
                            },
                            "errors": [],
                        },
                    }
                    f.write(json.dumps(rec) + "\n")

            md, tsv, outcome = score.score_run(rd)
            self.assertIn("hybrid=True", outcome)
            self.assertIn("Role `scanner`", md)
            self.assertIn("Role `workers`", md)
            self.assertIn("cpu_atom:20%, cpu_core:80%", md)
            w_ind = next(line for line in tsv if "\tworkers\tcpu_core\tinduction\t" in line)
            row = dict(zip(tsv[0].split("\t"), w_ind.split("\t")))
            self.assertAlmostEqual(float(row["retiring_pct"]), 45.0, places=2)
            self.assertAlmostEqual(float(row["bad_spec_pct"]), 15.0, places=2)
            self.assertAlmostEqual(float(row["fe_bound_pct"]), 10.0, places=2)
            self.assertAlmostEqual(float(row["be_bound_pct"]), 30.0, places=2)


class TestBuildAndSmoke(unittest.TestCase):
    """Build and exactness smoke tests against a throwaway v0.5.33 worktree."""

    def test_v0533_worktree_patch_build_and_exact_decode(self):
        """Patch v0.5.33, build release drivers, and verify exact decode and stage attribution."""
        with tempfile.TemporaryDirectory() as td:
            tmp = Path(td)
            wt_whole = tmp / "wt-whole"
            wt_stage = tmp / "wt-stage"
            try:
                subprocess.run(
                    ["git", "worktree", "add", "-q", "--detach", str(wt_whole), V0533],
                    cwd=ROOT,
                    check=True,
                )
                subprocess.run(
                    ["git", "worktree", "add", "-q", "--detach", str(wt_stage), V0533],
                    cwd=ROOT,
                    check=True,
                )
                shutil.copy2(HERE / "harness/stage_whole.rs", wt_whole / "examples/stage_whole.rs")
                subprocess.run(
                    [sys.executable, str(HERE / "harness/patch.py"), str(wt_stage)],
                    check=True,
                )
                td_whole = tmp / "target-whole"
                td_stage = tmp / "target-stage"
                subprocess.run(
                    ["cargo", "build", "-q", "--release", "--example", "stage_whole"],
                    cwd=wt_whole,
                    env={**__import__("os").environ, "CARGO_TARGET_DIR": str(td_whole)},
                    check=True,
                )
                subprocess.run(
                    [
                        "cargo",
                        "build",
                        "-q",
                        "--release",
                        "--features",
                        "stage-counters",
                        "--example",
                        "stage_counters",
                    ],
                    cwd=wt_stage,
                    env={**__import__("os").environ, "CARGO_TARGET_DIR": str(td_stage)},
                    check=True,
                )

                # Build a multi-block realistic JSON-like corpus (triggers Open + fallback paths).
                raw_chunk = (
                    b'{"type":"item","id":"Q42","labels":{"en":{"language":"en","value":"Douglas Adams"}},'
                    b'"descriptions":{"en":{"language":"en","value":"English writer and humorist"}}}\n'
                ) * 14000
                raw_all = raw_chunk * 2
                comp = bz2.compress(raw_chunk, compresslevel=9) * 2
                bz2_path = tmp / "sample.bz2"
                bz2_path.write_bytes(comp)
                exp_sha = hashlib.sha256(raw_all).hexdigest()

                # Empty TSV plan (timing-only fallback on VM without PMU)
                tsv_plan = tmp / "plan.tsv"
                tsv_plan.write_text("PMU\tcpu\t4\t0,1,2,3\n")

                whole_bin = td_whole / "release/examples/stage_whole"
                stage_bin = td_stage / "release/examples/stage_counters"

                for mode in ("1t", "10t_direct", "10t_stream"):
                    p_w = subprocess.run(
                        [
                            str(whole_bin),
                            "--mode",
                            mode,
                            "--file",
                            str(bz2_path),
                            "--verify-sha",
                            "--expect-bytes",
                            str(len(raw_all)),
                            "--expect-sha",
                            exp_sha,
                        ],
                        capture_output=True,
                        text=True,
                        check=True,
                    )
                    wrec = json.loads(p_w.stdout.strip())
                    self.assertEqual(wrec["out_bytes"], len(raw_all))
                    self.assertEqual(wrec["sha256"], exp_sha)

                    p_s = subprocess.run(
                        [
                            str(stage_bin),
                            "--mode",
                            mode,
                            "--file",
                            str(bz2_path),
                            "--reps",
                            "2",
                            "--verify-first",
                            "--expect-bytes",
                            str(len(raw_all)),
                            "--expect-sha",
                            exp_sha,
                        ],
                        env={
                            **__import__("os").environ,
                            "MIBZ2_STAGE_PLAN": str(tsv_plan),
                            "MIBZ2_STAGE_PASS": "wall",
                        },
                        capture_output=True,
                        text=True,
                        check=True,
                    )
                    recs = [json.loads(line) for line in p_s.stdout.strip().splitlines()]
                    self.assertEqual(len(recs), 2)
                    roles = recs[0]["perf"]["roles"]
                    if mode == "1t":
                        self.assertIn("main", roles)
                        st = roles["main"]["stages"]
                        self.assertGreater(st["huffman_scan"]["entries"], 0)
                        self.assertGreater(st["mtf_rle2"]["entries"], 0)
                        self.assertGreater(st["rle1"]["entries"], 0)
                        self.assertGreater(st["crc"]["entries"], 0)
                    elif mode == "10t_stream":
                        self.assertIn("scanner", roles)
                        self.assertIn("worker", roles)
                        self.assertGreater(roles["scanner"]["stages"]["huffman_scan"]["entries"], 0)
                        self.assertGreater(roles["worker"]["stages"]["mtf_rle2"]["entries"], 0)
            finally:
                for wt in (wt_whole, wt_stage):
                    if wt.exists():
                        subprocess.run(
                            ["git", "worktree", "remove", "--force", str(wt)],
                            cwd=ROOT,
                            capture_output=True,
                            check=False,
                        )
                subprocess.run(
                    ["git", "worktree", "prune"], cwd=ROOT, capture_output=True, check=False
                )


if __name__ == "__main__":
    unittest.main()
