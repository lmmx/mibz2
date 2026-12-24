"""Hermetic unit and integration tests for bench/coop_kernel_bench.py and bench/kernel_bench/."""

from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "bench"))

import coop_kernel_bench as ckb  # noqa: E402
import cooperative  # noqa: E402
from kernel_bench import counters as kb_counters  # noqa: E402
from kernel_bench import score as kb_score  # noqa: E402

PLAN_PATH = ROOT / "bench" / "cooperative" / "bench-i9-kernel-bench.json"


class TestValidation(unittest.TestCase):
    def test_standing_recipe_is_valid(self):
        plan = json.loads(PLAN_PATH.read_text())
        self.assertEqual(ckb.validate_kernel_bench(plan), [])
        cooperative.validate(plan)

    def test_requires_frozen_question_and_decision_rule(self):
        plan = json.loads(PLAN_PATH.read_text())
        p1 = dict(plan)
        del p1["question"]
        errs = ckb.validate_kernel_bench(p1)
        self.assertTrue(any("question" in e for e in errs))

        p2 = dict(plan)
        p2["decision_rule"] = "short"
        errs2 = ckb.validate_kernel_bench(p2)
        self.assertTrue(any("decision_rule" in e for e in errs2))

    def test_baseline_must_be_in_variants(self):
        plan = json.loads(PLAN_PATH.read_text())
        plan["kernel_bench"]["targets"][0]["variants"] = ["B", "V1", "V6"]
        errs = ckb.validate_kernel_bench(plan)
        self.assertTrue(any("baseline" in e for e in errs))

    def test_rejects_bad_build(self):
        plan = json.loads(PLAN_PATH.read_text())
        plan["kernel_bench"]["builds"] = ["default", "avx512"]
        errs = ckb.validate_kernel_bench(plan)
        self.assertTrue(any("builds" in e for e in errs))


class TestParsers(unittest.TestCase):
    def test_parse_elim_output(self):
        stderr = "exact: 233 blocks, arms A/B/V1/V3/V6 equal (steps 2668970, final lists, words, tape bytes)\n"
        stdout = (
            "arm\tmedian_ms\tmin_ms\tmax_ms\tratio_median_vs_A\tns_per_step\n"
            "A\t59.186\t58.625\t66.077\t1.0000\t22.18\n"
            "V6\t41.660\t41.057\t45.196\t0.7039\t15.61\n"
            "paired V6/A: min 0.6817 median 0.7011 max 0.7517\n"
        )
        parsed = ckb.parse_elim_output(stdout, stderr, 233)
        self.assertEqual(parsed["exact_blocks"], 233)
        self.assertAlmostEqual(parsed["arms"]["V6"]["median_ms"], 41.660)
        self.assertAlmostEqual(parsed["paired"]["V6"]["A"]["median"], 0.7011)

    def test_parse_elim_rejects_wrong_blocks(self):
        with self.assertRaises(ckb.KernelBenchError):
            ckb.parse_elim_output("", "exact: 232 blocks\n", 233)

    def test_parse_spell_output(self):
        stdout = (
            "Track P exactness: ALL 8 arms byte-exact on 233/233 blocks (209691304 bytes)\n"
            "Track T exactness: ALL 7 arms byte-exact on 233/233 blocks (209697662 bytes)\n"
            "\n"
            "=== Track P Paired Medians (15 interleaved rotated rounds, 233 Open Wikidata blocks) ===\n"
            "arm\tmed_ms\tGB_s\tpaired_vs_P0\tmin\tmax\n"
            "P0\t98.45\t2.13\t1.0000\t1.0000\t1.0000\n"
            "P6\t80.10\t2.62\t0.8139\t0.7769\t0.8507\n"
            "\n"
            "=== Track T Paired Medians (15 interleaved rotated rounds, 233 Open Wikidata blocks) ===\n"
            "arm\tmed_ms\tGB_s\tpaired_vs_T0\tmin\tmax\n"
            "T0\t92.61\t2.26\t1.0000\t1.0000\t1.0000\n"
            "T5\t79.16\t2.65\t0.8550\t0.8111\t0.8662\n"
        )
        parsed = ckb.parse_spell_output(stdout, "", 233)
        self.assertEqual(parsed["exact_blocks"], {"P": 233, "T": 233})
        self.assertAlmostEqual(parsed["tracks"]["P"]["P6"]["paired_median"], 0.8139)
        self.assertAlmostEqual(parsed["tracks"]["T"]["T5"]["paired_median"], 0.8550)


class TestCounters(unittest.TestCase):
    def test_parse_perf_csv_and_skl_topdown(self):
        pdef = {
            "name": "core",
            "per_pmu": {
                "cpu": [
                    {"label": "cycles", "perf_event": "cpu/cpu-cycles/"},
                    {"label": "instructions", "perf_event": "cpu/instructions/"},
                    {"label": "branches", "perf_event": "cpu/branch-instructions/"},
                    {"label": "branch_misses", "perf_event": "cpu/branch-misses/"},
                ]
            },
        }
        spec, mapping = kb_counters._perf_event_spec(pdef)
        self.assertIn("cpu/cpu-cycles/", spec)
        csv_text = (
            "1000000000,,cpu/cpu-cycles/,1000000,100.00,,\n"
            "2500000000,,cpu/instructions/,1000000,100.00,,\n"
            "200000000,,cpu/branch-instructions/,1000000,100.00,,\n"
            "4000000,,cpu/branch-misses/,1000000,100.00,,\n"
        )
        parsed = kb_counters.parse_perf_csv(csv_text, mapping)
        self.assertEqual(parsed["cycles"], 1e9)
        self.assertEqual(parsed["instructions"], 2.5e9)

        # Single active thread with idle SMT sibling (sysfs scale=2.0 -> 2*sa = 4e9 total slots)
        raw = {
            **parsed,
            "td_l1a:topdown_total_slots": 2.0e9,
            "td_l1b:topdown_total_slots": 2.0e9,
            "td_l1a:topdown_slots_retired": 2.0e9,  # 2e9 / 4e9 = 50%
            "td_l1a:topdown_fetch_bubbles": 0.4e9,  # 0.4e9 / 4e9 = 10%
            "td_l1b:topdown_slots_issued": 2.4e9,   # 2.4e9 / 4e9 = 60%
            "td_l1b:topdown_recovery_bubbles": 0.2e9,  # 0.2e9 / 2e9 = 10% -> bs = 60-50+10 = 20%, be = 20%
        }
        m = kb_counters.compute_metrics(raw, inner_rounds=5, topdown_mode="sysfs_skl")
        self.assertAlmostEqual(m["cycles"], 2e8)
        self.assertAlmostEqual(m["instructions"], 5e8)
        self.assertAlmostEqual(m["ipc"], 2.5)
        self.assertAlmostEqual(m["branch_miss_pct"], 2.0)
        td = m["topdown"]
        self.assertAlmostEqual(td["retiring_pct"], 50.0)
        self.assertAlmostEqual(td["bad_spec_pct"], 20.0)
        self.assertAlmostEqual(td["frontend_pct"], 10.0)
        self.assertAlmostEqual(td["backend_pct"], 20.0)


class TestCooperativeEndToEnd(unittest.TestCase):
    def test_step_verify_and_score_with_fixture(self):
        plan = json.loads(PLAN_PATH.read_text())
        with tempfile.TemporaryDirectory() as tmp_s:
            tmp = Path(tmp_s)
            plan_file = tmp / "bench-i9-kernel-bench.json"
            plan_file.write_text(json.dumps(plan, indent=2))
            fixture = tmp / "fake_kb.py"
            fixture.write_text(
                f"""
import importlib.util, sys
sys.path.insert(0, {str(ROOT / "bench")!r})
_spec = importlib.util.spec_from_file_location("_real_ckb", {str(ROOT / "bench" / "coop_kernel_bench.py")!r})
real = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(real)

validate_kernel_bench = real.validate_kernel_bench
verify_grid = real.verify_grid

def prepare_batch(plan):
    return {{}}

def measure_batch(plan, index, remaining):
    kb = plan["kernel_bench"]
    samples = []
    for t in kb["targets"]:
        for b in kb["builds"]:
            for tr in real._target_tracks(t):
                for arm in tr["variants"]:
                    samples.append({{
                        "batch": index,
                        "target": t["id"],
                        "track": tr["id"],
                        "branch": t["branch"],
                        "pin": t["pin"],
                        "build": b,
                        "variant": arm,
                        "baseline": tr["baseline"],
                        "exact_blocks": kb["expected_open_blocks"],
                        "rounds": plan["rounds_per_batch"],
                        "median_ms": 40.0 if arm != tr["baseline"] else 50.0,
                        "paired_vs_baseline": {{"median": 0.8 if arm != tr["baseline"] else 1.0, "min": 0.79, "max": 0.81}},
                        "counters": {{
                            "available": True,
                            "cycles": 100000000.0,
                            "instructions": 250000000.0,
                            "ipc": 2.5,
                            "branch_miss_pct": 1.2,
                            "topdown": {{"mode": "sysfs_skl", "retiring_pct": 50.0, "bad_spec_pct": 15.0, "frontend_pct": 10.0, "backend_pct": 25.0}},
                        }},
                    }})
    return {{"samples": samples, "machine": {{"host": "fake", "kernel": "6.8", "machine": "x86_64", "executables": {{}}, "corpus": kb["corpus"], "pmu": {{"available": True, "passes": ["core", "td_l1a", "td_l1b"]}}}}}}
"""
            )
            pin = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
            old_env = os.environ.get("COOP_KERNEL_BENCH_MODULE")
            os.environ["COOP_KERNEL_BENCH_MODULE"] = str(fixture)
            sys.modules.pop("coop_kernel_bench", None)
            try:
                state = tmp / "state" / "batches"
                rc = cooperative.step(plan_file, state, pin, publish=False)
                self.assertEqual(rc, 0)
                self.assertTrue((state / "complete").is_file())
                md = kb_score.render(plan, [json.loads((state / "batch-0000.json").read_text())])
                self.assertIn("`V6`", md)
                self.assertIn("`P6`", md)
                self.assertIn("`T5`", md)
                self.assertIn("2.500", md)
            finally:
                sys.modules.pop("coop_kernel_bench", None)
                if old_env is None:
                    os.environ.pop("COOP_KERNEL_BENCH_MODULE", None)
                else:
                    os.environ["COOP_KERNEL_BENCH_MODULE"] = old_env


class TestGenericTarget(unittest.TestCase):
    def test_generic_multi_track_measure_and_verify_grid(self):
        with tempfile.TemporaryDirectory() as tmp_s:
            tmp = Path(tmp_s)
            fake_exe = tmp / "fake_generic.py"
            fake_exe.write_text(
                "#!/usr/bin/env python3\n"
                "import sys\n"
                "arms = sys.argv[3].split(',')\n"
                "base = arms[0]\n"
                "sys.stderr.write('exact: 233 blocks\\n')\n"
                "print('arm\\tmedian_ms\\tmin_ms\\tmax_ms\\tratio_median_vs_base\\tns_per_step')\n"
                "for i, a in enumerate(arms):\n"
                "    ms = 10.0 if i == 0 else 7.5\n"
                "    print(f'{a}\\t{ms:.3f}\\t{ms-0.1:.3f}\\t{ms+0.1:.3f}\\t{ms/10.0:.4f}\\t1.25')\n"
                "for a in arms[1:]:\n"
                "    print(f'paired {a}/{base}: min 0.7400 median 0.7500 max 0.7600')\n"
            )
            fake_exe.chmod(0o755)
            corpus = tmp / "corpora.bz2"
            corpus.write_bytes(b"BZh9")
            plan = {
                "schema": 2,
                "purpose": "mechanism",
                "investigation": "generic-test",
                "investigation_budget_seconds": 600,
                "roles": {"candidate": "a" * 40},
                "question": "Does the generic kernel_bench target run multi-track binaries cleanly?",
                "decision_rule": "Verify exactness on all 233 blocks and check paired medians.",
                "batches": 1,
                "rounds_per_batch": 5,
                "warmups": 1,
                "batch_seconds": 300,
                "budget_seconds": 300,
                "kernel_bench": {
                    "builds": ["default", "jcc32"],
                    "corpus": {"path": "corpora/wikidata.bz2", "sha256": "0" * 64},
                    "expected_open_blocks": 233,
                    "counters": {"enabled": False, "reps": 1, "inner_rounds": 1, "pin_cpu": False},
                    "targets": [
                        {
                            "id": "gen-sample",
                            "branch": "master",
                            "pin": "a" * 40,
                            "crate": "research/fake",
                            "kind": "generic",
                            "tracks": [
                                {"id": "T1", "baseline": "ref1", "variants": ["ref1", "opt1"]},
                                {"id": "T2", "baseline": "ref2", "variants": ["ref2", "opt2"]},
                            ],
                        }
                    ],
                },
            }
            self.assertEqual(ckb.validate_kernel_bench(plan), [])
            manifest = {
                "corpus": str(corpus),
                "dumps": {},
                "targets": {
                    "gen-sample": {
                        "default": {"unmod": str(fake_exe)},
                        "jcc32": {"unmod": str(fake_exe)},
                    }
                },
            }
            old_cwd = Path.cwd()
            try:
                os.chdir(tmp)
                broot = ckb._build_root()
                broot.mkdir(parents=True, exist_ok=True)
                (broot / "manifest.json").write_text(json.dumps(manifest))
                rec = ckb.measure_batch(plan, 0, 60.0)
                rec["index"] = 0
                samples = ckb.verify_grid(plan, [rec])
                self.assertEqual(len(samples), 8)
                opt = [s for s in samples if s["variant"] == "opt1" and s["build"] == "default"][0]
                self.assertAlmostEqual(opt["paired_vs_baseline"]["median"], 0.75)
                md = kb_score.render(plan, [rec])
                self.assertIn("`opt1`", md)
                self.assertIn("`opt2`", md)
            finally:
                os.chdir(old_cwd)


if __name__ == "__main__":
    unittest.main()
