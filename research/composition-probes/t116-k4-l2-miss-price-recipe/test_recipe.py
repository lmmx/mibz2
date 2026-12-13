"""Hermetic unit tests for the K=4 shipped Open i9 PMU L2-miss price recipe."""

import json
import os
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import Mock, patch

import build
import capture
import physical
import reader
import score

# Verbatim excerpt from origin/evidence:t116-i9-stage3/run-20261211T101532Z.tar.gz
# (commit 5a3fe64280fb, i9-10900K, Linux 6.8.0-57-generic, perf version 6.8.12).
REAL_I9_PERF_LIST_EXCERPT = """
List of pre-defined events (to be used in -e or -M):

  cycles                                             [Hardware event]
  instructions                                       [Hardware event]

  cycle_activity.stalls_l2_miss
       [Execution stalls while L2 cache miss demand load is outstanding]
        default_core/event=0xa3,cmask=0x5,period=0x1e8483,umask=0x5/
  cycle_activity.stalls_l3_miss
       [Execution stalls while L3 cache miss demand load is outstanding]
        default_core/event=0xa3,cmask=0x6,period=0x1e8483,umask=0x6/
  mem_load_retired.l2_miss
       [Retired load instructions missed L2 cache as data sources Supports
        address when precise (Precise event)]
        default_core/event=0xd1,period=0xc365,umask=0x10/
  mem_load_retired.l3_hit
       [Retired load instructions with L3 cache hits as data sources Supports
        address when precise (Precise event)]
        default_core/event=0xd1,period=0xc365,umask=0x4/
  mem_load_retired.l3_miss
       [Retired load instructions missed L3 cache as data sources Supports
        address when precise (Precise event)]
        default_core/event=0xd1,period=0x186a7,umask=0x20/
"""


def make_round_row(
    rnd,
    *,
    wall=1980.0,
    cycles=12_000_000_000,
    instructions=None,
    stalls_l2=3_600_000_000,
    l2_miss=100_000_000,
    stalls_l3=180_000_000,
    l3_hit=95_000_000,
    l3_miss=5_000_000,
    walk_samples=15_000,
    unresolved_frac=0.001,
    overhead=1.01,
    stat_scale=1.0,
    include_l3_sampled=True,
):
    if instructions is None:
        instructions = score.PASSES * score.CALLGRIND_IR_PER_PASS
    walk_vals = {
        "cycles": cycles,
        "instructions": instructions,
        "stalls_l2": stalls_l2,
        "l2_miss": l2_miss,
        "stalls_l3": stalls_l3,
        "l3_miss": l3_miss,
    }
    # Whole-process totals are larger than walk (~3x on Ir, ~1.5x on stalls/misses).
    proc_mult = {
        "cycles": 2.4,
        "instructions": 3.5,
        "stalls_l2": 1.6,
        "l2_miss": 1.5,
        "stalls_l3": 1.5,
        "l3_hit": 1.5,
        "l3_miss": 1.5,
    }
    stat_primary = {
        k: int(walk_vals[k] * proc_mult[k] * stat_scale) for k in capture.CORE_EVENTS
    }
    stat_l3 = {
        "cycles": stat_primary["cycles"],
        "instructions": stat_primary["instructions"],
        "stalls_l3": int(stalls_l3 * proc_mult["stalls_l3"]),
        "l3_hit": int(l3_hit * proc_mult["l3_hit"]),
        "l3_miss": int(l3_miss * proc_mult["l3_miss"]),
    }
    sampled = {}
    keys = capture.RECORD_EVENTS if include_l3_sampled else capture.CORE_EVENTS
    for key in keys:
        w = walk_vals[key]
        u = int(w * unresolved_frac)
        all_sum = int(w * proc_mult[key])
        outside = max(0, all_sum - w - u)
        flat_w = int(w * 0.93)
        sampled[key] = {
            "event": f"{capture.event_arg(key)}:uD",
            "period": max(1, w // walk_samples),
            "samples": {
                "all": int(walk_samples * proc_mult[key]),
                "walk": walk_samples,
                "outside": max(0, int(walk_samples * (proc_mult[key] - 1.0))),
                "unresolved": max(0, int(walk_samples * unresolved_frac)),
                "flat": int(walk_samples * 0.93),
            },
            "period_sums": {
                "all": w + u + outside,
                "walk": w,
                "outside": outside,
                "unresolved": u,
                "flat": flat_w,
            },
            "profiled_wall": wall * overhead,
        }
    return {
        "round": rnd,
        "jobs": list(physical.OBSERVATIONS),
        "wall": wall,
        "process_wall": wall + 55.0,
        "groups": {
            "primary": {"counts": stat_primary, "profiled_wall": wall * 1.002},
            "l3_diag": {"counts": stat_l3, "profiled_wall": wall * 1.002},
        },
        "sampled": sampled,
        "errors": {},
    }


class TestK4L2MissPriceRecipe(unittest.TestCase):
    def test_omits_l1d_pend_miss_and_matches_real_i9_default_core_perf_list(self):
        for key, (_, _, name) in capture.EVENTS.items():
            self.assertNotIn("l1d_pend_miss", name)
            self.assertNotIn("pending", key)
            self.assertNotIn("uops_issued", name)
        # Must accept verbatim perf 6.8.12 default_core/ output from the i9-10900K.
        capture.check_event_list(REAL_I9_PERF_LIST_EXCERPT)
        # Must still accept older cpu/ output format.
        capture.check_event_list(REAL_I9_PERF_LIST_EXCERPT.replace("default_core/", "cpu/"))
        # Must reject wrong umask/cmask.
        with self.assertRaisesRegex(ValueError, "stalls_l2"):
            capture.check_event_list(
                REAL_I9_PERF_LIST_EXCERPT.replace("cmask=0x5", "cmask=0x4")
            )
        # Must NOT bleed into the next event's encoding if an event lacks its own term line.
        missing_encoding = REAL_I9_PERF_LIST_EXCERPT.replace(
            "        default_core/event=0xa3,cmask=0x5,period=0x1e8483,umask=0x5/\n", ""
        )
        with self.assertRaisesRegex(ValueError, "no encoding for cycle_activity.stalls_l2_miss"):
            capture.check_event_list(missing_encoding)

    def test_schedule_is_deterministic_and_complete(self):
        s1 = list(physical.schedule())
        s2 = list(physical.schedule())
        self.assertEqual(s1, s2)
        self.assertEqual(len(s1), score.ROUNDS)
        for rnd, jobs in s1:
            self.assertEqual(len(jobs), len(physical.OBSERVATIONS))
            self.assertEqual(set(jobs), set(physical.OBSERVATIONS))
            self.assertIn("wall", jobs)
            self.assertIn("stat_primary", jobs)
            self.assertIn("stat_l3", jobs)

    def test_driver_wall_checks_exact_8pass_bytes_and_fold(self):
        good = "blocks 431 bytes 1677601568 fold b2b40049a4a3d69e ms 1978.4\n"
        self.assertEqual(physical.driver_wall(good), 1978.4)
        for bad in [
            good.replace("431", "430"),
            good.replace("1677601568", "838800784"),
            good.replace("b2b40049a4a3d69e", "f352bf7c8f541e6b"),
            good.replace("1978.4", "0.0"),
        ]:
            with self.assertRaises(ValueError):
                physical.driver_wall(bad)

    def test_screen_pins_match_repo_driver_sources(self):
        arm = build.SCREEN["arm"]
        driver = build.JOURNAL / "endpoint_tie_replace/tie_driver.rs"
        verifier = (
            build.ROOT
            / "research/permutation-constructor-probes/endpoint-packed-tie/endpoint_direct_tie.rs"
        )
        self.assertEqual(build.sha(driver), arm["driver_sha256"])
        self.assertEqual(build.sha(verifier), arm["verify_driver_sha256"])
        self.assertEqual(len(build.SCREEN["inputs"]), 12)
        self.assertEqual(build.SCREEN["passes"], 8)

    def test_perf_data_contract_checks_encoding_flags_and_loss(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "perf.data"

            def make(types, kind=4, cfg=0x50005A3, period=100_000, flags=4 | 32):
                data = bytearray(256 + 8 * len(types))
                data[:8] = b"PERFILE2"
                struct.pack_into("<5Q", data, 16, 128, 128, 128, 256, len(types) * 8)
                struct.pack_into("<II5Q", data, 128, kind, 112, cfg, period, 1, 0, flags)
                for i, ev in enumerate(types):
                    struct.pack_into("<IHH", data, 256 + i * 8, ev, 0, 8)
                path.write_bytes(data)

            make([9, 9])
            meta = capture.inspect_record(path, "stalls_l2", 100_000)
            self.assertEqual(meta["sample_records"], 2)
            # Reject LOST, THROTTLE, UNTHROTTLE, LOST_SAMPLES.
            for bad_rec in (2, 5, 6, 13):
                make([bad_rec, 9])
                with self.assertRaises(ValueError):
                    capture.inspect_record(path, "stalls_l2", 100_000)
            # Reject wrong period, freq bit, missing pinned, missing exclude_kernel, exclude_user.
            for kwargs in [
                {"period": 99_999},
                {"flags": 4 | 32 | (1 << 10)},
                {"flags": 32},
                {"flags": 4},
                {"flags": 4 | 16 | 32},
                {"cfg": 0x10D1},
            ]:
                make([9], **kwargs)
                with self.assertRaises(ValueError):
                    capture.inspect_record(path, "stalls_l2", 100_000)

    def test_parse_stats_requires_full_group_and_100pct_scheduling(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "stat.csv"
            keys = capture.STAT_GROUPS["primary"]
            good = [f"1200000;;{capture.event_arg(k)}:uD;1980000000;100.00;;" for k in keys]
            p.write_text("\n".join(good) + "\n")
            parsed = capture.parse_stats(p, keys)
            self.assertEqual(set(parsed), set(keys))
            # Also accepts default_core/<arg>/uD normalization.
            prefixed = [
                f"1200000;;default_core/{capture.event_arg(k)}/uD;1980000000;100.00;;"
                for k in keys
            ]
            p.write_text("\n".join(prefixed) + "\n")
            self.assertEqual(set(capture.parse_stats(p, keys)), set(keys))
            for bad in [
                good[:-1],
                good + good[:1],
                [s.replace("100.00", "99.50") for s in good],
                [s.replace("1200000", "<not counted>") for s in good],
            ]:
                p.write_text("\n".join(bad) + "\n")
                with self.assertRaises(ValueError):
                    capture.parse_stats(p, keys)

    def test_reader_normalizes_event_modifiers_and_checks_cpu(self):
        self.assertEqual(reader.normalize_event_base("r50005a3:uD"), "r50005a3")
        self.assertEqual(reader.normalize_event_base("r10d1:DuP"), "r10d1")
        self.assertEqual(reader.normalize_event_base("default_core/cycles/uD"), "cycles")
        with patch.dict(os.environ, {"T116_CPU": "2", "T116_EVENT_BASE": "r50005a3"}):
            with patch.object(reader.perf_scope, "process_event") as mock_proc:
                ev = {"sample": {"cpu": 2}, "ev_name": "r50005a3:DuP"}
                reader.process_event(ev)
                mock_proc.assert_called_once_with(ev)
            with self.assertRaisesRegex(ValueError, "wrong CPU"):
                reader.process_event({"sample": {"cpu": 3}, "ev_name": "r50005a3:uD"})
            with self.assertRaisesRegex(ValueError, "wrong event"):
                reader.process_event({"sample": {"cpu": 2}, "ev_name": "r10d1:uD"})

    def test_price_math_attribution_bounds_and_decision_bands(self):
        # Analytical check: S=3.6e9, M=1e8 => S/M=36; I=8*843205123=6745640984, C-S=8.4e9 =>
        # nonstall_ipc = 0.803052498... => a = 28.90989... (CLOSE-T120, CLOSE-T124).
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            # Use alternating small jitter so half-separation drift check does not trigger.
            rows = [
                make_round_row(
                    i,
                    wall=1980.0 + (0.5 if i % 2 == 0 else -0.5),
                    stalls_l2=3_600_000_000 + (10_000_000 if i % 2 == 0 else -10_000_000),
                )
                for i in range(score.ROUNDS)
            ]
            score.write_json(out / "rounds.json", rows)
            res = score.reduce_runs(out)
            self.assertTrue(res["qualification"]["qualified"])
            self.assertEqual(res["qualification"]["k4_f0"]["status"], "pass")
            self.assertTrue(res["qualification"]["k4_f0"]["within_5pct"])
            expected_a = (3_600_000_000 / 100_000_000) * (
                (8 * 843_205_123) / (12_000_000_000 - 3_600_000_000)
            )
            self.assertAlmostEqual(res["inclusive_pooled"]["a"], expected_a, places=6)
            attr_lo, attr_hi = res["inclusive_attribution_bounds"]["interval"]
            self.assertLess(attr_lo, res["inclusive_pooled"]["a"])
            self.assertGreater(attr_hi, res["inclusive_pooled"]["a"])
            self.assertEqual(res["decisions"]["t120"], "CLOSE-T120")
            self.assertEqual(res["decisions"]["t124"], "CLOSE-T124")
            self.assertIn("CLOSE-T120", (out / "outcome.txt").read_text())

            # Test PORT-T120-IP band (~115 Ir/miss): S/M = 60, nonstall_ipc = 1.93 => a ~ 115.6.
            # C = 9.5e9, S = 6.0e9 => C - S = 3.5e9, I = 6.7456e9 => IPC = 1.9273; M = 1e8 => a = 115.64.
            rows_ip = [
                make_round_row(
                    i,
                    wall=1980.0 + (0.5 if i % 2 == 0 else -0.5),
                    cycles=9_500_000_000,
                    stalls_l2=6_000_000_000 + (5_000_000 if i % 2 == 0 else -5_000_000),
                    l2_miss=100_000_000,
                )
                for i in range(score.ROUNDS)
            ]
            score.write_json(out / "rounds.json", rows_ip)
            res_ip = score.reduce_runs(out)
            self.assertEqual(res_ip["decisions"]["t120"], "PORT-T120-IP")
            self.assertEqual(res_ip["decisions"]["t124"], "CLOSE-T124")

            # Test PORT-T120-BOTH + T124-VIABLE band (~260 Ir/miss):
            # C = 9.5e9, S = 7.0e9 => C - S = 2.5e9, I = 6.7456e9 => IPC = 2.698; M = 7.2e7 => a = 262.3.
            rows_hi = [
                make_round_row(
                    i,
                    wall=1980.0 + (0.5 if i % 2 == 0 else -0.5),
                    cycles=9_500_000_000,
                    stalls_l2=7_000_000_000 + (5_000_000 if i % 2 == 0 else -5_000_000),
                    l2_miss=72_000_000,
                )
                for i in range(score.ROUNDS)
            ]
            score.write_json(out / "rounds.json", rows_hi)
            res_hi = score.reduce_runs(out)
            self.assertEqual(res_hi["decisions"]["t120"], "PORT-T120-BOTH")
            self.assertEqual(res_hi["decisions"]["t124"], "T124-VIABLE")

    def test_qualification_gates_withhold_while_preserving_diagnostics(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)

            # 1. Missing diagnostic L3 sampled events must NOT withhold primary a.
            rows = [
                make_round_row(
                    i,
                    wall=1980.0 + (0.5 if i % 2 == 0 else -0.5),
                    stalls_l2=3_600_000_000 + (10_000_000 if i % 2 == 0 else -10_000_000),
                    include_l3_sampled=False,
                )
                for i in range(score.ROUNDS)
            ]
            score.write_json(out / "rounds.json", rows)
            res = score.reduce_runs(out)
            self.assertTrue(res["qualification"]["qualified"])
            self.assertEqual(res["decisions"]["t120"], "CLOSE-T120")
            self.assertIn("unavailable", res["l3_diagnostics"]["inclusive_sampled"]["stalls_l3_over_stalls_l2"])

            # 2. Unresolved ancestry > 0.5% withholds verdict, keeps flat/total diagnostics.
            rows_u = [make_round_row(i, unresolved_frac=0.02) for i in range(score.ROUNDS)]
            score.write_json(out / "rounds.json", rows_u)
            res_u = score.reduce_runs(out)
            self.assertFalse(res_u["qualification"]["qualified"])
            self.assertEqual(res_u["decisions"]["t120"], "WITHHELD")
            self.assertIn("a", res_u["flat_diagnostic"])
            self.assertIn("a", res_u["total_stat_diagnostic"])

            # 3. Profiled wall overhead > 5% withholds.
            rows_oh = [make_round_row(i, overhead=1.08) for i in range(score.ROUNDS)]
            score.write_json(out / "rounds.json", rows_oh)
            res_oh = score.reduce_runs(out)
            self.assertFalse(res_oh["qualification"]["qualified"])
            self.assertEqual(res_oh["decisions"]["t120"], "WITHHELD")

            # 4. perf-record vs perf-stat process disagreement > 5% withholds.
            rows_sc = [make_round_row(i, stat_scale=1.12) for i in range(score.ROUNDS)]
            score.write_json(out / "rounds.json", rows_sc)
            res_sc = score.reduce_runs(out)
            self.assertFalse(res_sc["qualification"]["qualified"])
            self.assertEqual(res_sc["decisions"]["t120"], "WITHHELD")

            # 5. K4-F0 mismatch > 15% withholds.
            rows_f0 = [
                make_round_row(i, instructions=int(score.PASSES * score.CALLGRIND_IR_PER_PASS * 0.70))
                for i in range(score.ROUNDS)
            ]
            score.write_json(out / "rounds.json", rows_f0)
            res_f0 = score.reduce_runs(out)
            self.assertEqual(res_f0["qualification"]["k4_f0"]["status"], "fail")
            self.assertEqual(res_f0["decisions"]["t120"], "WITHHELD")

            # 6. Complete first-half / second-half drift separation on wall withholds.
            rows_drift = [
                make_round_row(i, wall=1970.0 + i * 2.0) for i in range(score.ROUNDS)
            ]
            score.write_json(out / "rounds.json", rows_drift)
            res_drift = score.reduce_runs(out)
            self.assertTrue(res_drift["wall"]["drift_half_separation_wall"])
            self.assertEqual(res_drift["decisions"]["t120"], "WITHHELD")

    def test_physical_main_hermetic_end_to_end(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            out = root / "target/t116-k4-l2-miss-price/run-test"
            out.mkdir(parents=True)
            (out / "commit.txt").write_text("a" * 40 + "\n")
            regime = {
                "frequency_khz": "5297000",
                "governor": "powersave",
                "no_turbo": "0",
                "siblings": "2,12",
                "temp_c": 44.0,
            }
            score.write_json(out / "host.json", {"regime": regime})

            base_row = make_round_row(0)

            def fake_stat(cmd, group_name, path, deadline):
                log = "blocks 431 bytes 1677601568 fold b2b40049a4a3d69e ms 1982.0\n"
                return dict(base_row["groups"][group_name]["counts"]), log

            def fake_record(cmd, key, period, cpu, scratch, out_dir, label, deadline, retain=False):
                (Path(out_dir) / (label + ".log")).write_text(
                    "blocks 431 bytes 1677601568 fold b2b40049a4a3d69e ms 1995.0\n"
                )
                return dict(base_row["sampled"][key])

            call_idx = {"n": 0}

            def fake_output(*args, **kwargs):
                if args[:2] == ("perf", "list") and "--details" in args:
                    return REAL_I9_PERF_LIST_EXCERPT
                if args[:2] == ("perf", "list"):
                    return "verbose"
                if args[:2] == ("perf", "version"):
                    return "perf version 6.8.12"
                call_idx["n"] += 1
                w = 1980.0 + (0.4 if call_idx["n"] % 2 == 0 else -0.4)
                return f"blocks 431 bytes 1677601568 fold b2b40049a4a3d69e ms {w:.1f}\n"

            (root / "windows/wikidata-20261019").mkdir(parents=True)
            (root / "windows/wikidata-20261019/w00.bin").touch()

            with (
                patch.object(physical, "ROOT", root),
                patch.object(physical, "target", return_value=2),
                patch.object(physical, "facts", return_value=regime),
                patch.object(physical, "prepare_k4", return_value=[Path("/fake/tie_driver"), "8"]),
                patch.object(physical, "source_files", return_value=[]),
                patch.object(physical.shutil, "disk_usage", return_value=Mock(free=20 * 1024**3)),
                patch.object(physical, "output", side_effect=fake_output),
                patch.object(physical, "stat", side_effect=fake_stat),
                patch.object(physical, "record", side_effect=fake_record),
            ):
                physical.main(out)

            result = json.loads((out / "score.json").read_text())
            self.assertTrue(result["qualification"]["qualified"])
            self.assertEqual(result["decisions"]["t120"], "CLOSE-T120")
            self.assertTrue((out / "rounds.csv").exists())
            self.assertTrue((out / "calibration.json").exists())
            self.assertEqual(json.loads((out / "disabled-events.json").read_text()), {})
            # Offline re-scoring must reproduce score.json and outcome.txt byte-for-byte.
            score_before = (out / "score.json").read_bytes()
            outcome_before = (out / "outcome.txt").read_bytes()
            score.reduce_runs(out)
            self.assertEqual((out / "score.json").read_bytes(), score_before)
            self.assertEqual((out / "outcome.txt").read_bytes(), outcome_before)

    def test_reducer_handles_invalid_flat_partial_rounds_and_zero_walk_without_crash_or_corruption(
        self,
    ):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)

            # Counterexample A (review 6302274433): diagnostic-only flat l2_miss=0 in round 11
            # must NOT crash a 100%-qualified inclusive run or block score/csv/outcome emission.
            rows_a = [
                make_round_row(
                    i,
                    wall=1980.0 + (0.5 if i % 2 == 0 else -0.5),
                    stalls_l2=3_600_000_000 + (10_000_000 if i % 2 == 0 else -10_000_000),
                )
                for i in range(score.ROUNDS)
            ]
            rows_a[11]["sampled"]["l2_miss"]["period_sums"]["flat"] = 0
            score.write_json(out / "rounds.json", rows_a)
            res_a = score.reduce_runs(out)
            self.assertTrue(res_a["qualification"]["qualified"])
            self.assertEqual(res_a["decisions"]["t120"], "CLOSE-T120")
            self.assertEqual(res_a["decisions"]["t124"], "CLOSE-T124")
            self.assertIn("a", res_a["inclusive"])
            self.assertIn("unavailable", res_a["flat_diagnostic"])
            self.assertTrue(
                res_a["flat_diagnostic"]["unavailable"].startswith("invalid flat price inputs:")
            )
            self.assertTrue((out / "score.json").exists())
            self.assertTrue((out / "rounds.csv").exists())
            self.assertIn("CLOSE-T120", (out / "outcome.txt").read_text())

            # Counterexample B (review 6302274433): event disabled after round 1 must NOT
            # mix 2-round stalls_l2 sums with 12-round sums in inclusive_pooled or attr_bounds.
            rows_b = [make_round_row(i) for i in range(score.ROUNDS)]
            for i in range(2, score.ROUNDS):
                del rows_b[i]["sampled"]["stalls_l2"]
            score.write_json(out / "rounds.json", rows_b)
            res_b = score.reduce_runs(out)
            self.assertFalse(res_b["qualification"]["qualified"])
            self.assertEqual(res_b["decisions"]["t120"], "WITHHELD")
            self.assertIn("unavailable", res_b["inclusive"])
            self.assertIn("unavailable", res_b["inclusive_pooled"])
            self.assertNotIn("a", res_b["inclusive_pooled"])
            self.assertIn("unavailable", res_b["inclusive_attribution_bounds"])
            self.assertNotIn("interval", res_b["inclusive_attribution_bounds"])

            # Counterexample C (review 6302274433): round-11 zero walk stalls_l2 must NOT
            # crash reduce_runs(); it must withhold cleanly while preserving diagnostics.
            rows_c = [make_round_row(i) for i in range(score.ROUNDS)]
            rows_c[11]["sampled"]["stalls_l2"]["samples"]["walk"] = 0
            rows_c[11]["sampled"]["stalls_l2"]["period_sums"]["walk"] = 0
            score.write_json(out / "rounds.json", rows_c)
            res_c = score.reduce_runs(out)
            self.assertFalse(res_c["qualification"]["qualified"])
            self.assertEqual(res_c["decisions"]["t120"], "WITHHELD")
            self.assertIn("unavailable", res_c["inclusive"])
            self.assertTrue(
                res_c["inclusive"]["unavailable"].startswith("invalid inclusive price inputs:")
            )
            self.assertIn("a", res_c["total_stat_diagnostic"])
            self.assertIn("WITHHELD", (out / "outcome.txt").read_text())

    def test_positive_domain_guards_reject_nonpositive_instructions(self):
        counts = {
            "cycles": 12_000_000_000,
            "instructions": 0,
            "stalls_l2": 3_600_000_000,
            "l2_miss": 100_000_000,
        }
        with self.assertRaisesRegex(ValueError, "invalid price inputs"):
            score.compute_price(counts)
        bounds = score.attribution_sensitivity_bounds(
            counts,
            {"cycles": 10, "instructions": 10, "stalls_l2": 10, "l2_miss": 10},
        )
        self.assertIn("unavailable", bounds)

    def test_l3_diag_calibration_failure_does_not_disable_primary(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            out = root / "target/t116-k4-l2-miss-price/run-l3-fail"
            out.mkdir(parents=True)
            (out / "commit.txt").write_text("a" * 40 + "\n")
            regime = {
                "frequency_khz": "5297000",
                "governor": "powersave",
                "no_turbo": "0",
                "siblings": "2,12",
                "temp_c": 44.0,
            }
            score.write_json(out / "host.json", {"regime": regime})
            base_row = make_round_row(0)

            def fake_stat(cmd, group_name, path, deadline):
                if group_name == "l3_diag":
                    raise ValueError("l3_diag unavailable in calibration")
                log = "blocks 431 bytes 1677601568 fold b2b40049a4a3d69e ms 1982.0\n"
                return dict(base_row["groups"][group_name]["counts"]), log

            def fake_record(cmd, key, period, cpu, scratch, out_dir, label, deadline, retain=False):
                self.assertIn(key, capture.CORE_EVENTS)
                (Path(out_dir) / (label + ".log")).write_text(
                    "blocks 431 bytes 1677601568 fold b2b40049a4a3d69e ms 1995.0\n"
                )
                return dict(base_row["sampled"][key])

            call_idx = {"n": 0}

            def fake_output(*args, **kwargs):
                if args[:2] == ("perf", "list") and "--details" in args:
                    return REAL_I9_PERF_LIST_EXCERPT
                if args[:2] == ("perf", "list"):
                    return "verbose"
                if args[:2] == ("perf", "version"):
                    return "perf version 6.8.12"
                call_idx["n"] += 1
                w = 1980.0 + (0.4 if call_idx["n"] % 2 == 0 else -0.4)
                return f"blocks 431 bytes 1677601568 fold b2b40049a4a3d69e ms {w:.1f}\n"

            (root / "windows/wikidata-20261019").mkdir(parents=True)
            (root / "windows/wikidata-20261019/w00.bin").touch()

            with (
                patch.object(physical, "ROOT", root),
                patch.object(physical, "target", return_value=2),
                patch.object(physical, "facts", return_value=regime),
                patch.object(physical, "prepare_k4", return_value=[Path("/fake/tie_driver"), "8"]),
                patch.object(physical, "source_files", return_value=[]),
                patch.object(physical.shutil, "disk_usage", return_value=Mock(free=20 * 1024**3)),
                patch.object(physical, "output", side_effect=fake_output),
                patch.object(physical, "stat", side_effect=fake_stat),
                patch.object(physical, "record", side_effect=fake_record),
            ):
                physical.main(out)

            result = json.loads((out / "score.json").read_text())
            self.assertTrue(result["qualification"]["qualified"])
            self.assertEqual(result["decisions"]["t120"], "CLOSE-T120")
            disabled = json.loads((out / "disabled-events.json").read_text())
            self.assertEqual(set(disabled), {"stat_l3", "stalls_l3", "l3_miss"})
            self.assertIn(
                "unavailable",
                result["l3_diagnostics"]["inclusive_sampled"]["stalls_l3_over_stalls_l2"],
            )


if __name__ == "__main__":
    unittest.main()
