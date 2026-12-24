"""Hermetic fixtures for bench/coop_measure.py (bench/cooperative/LIFECYCLE.md section 7).

A fake `ab` (FAKE_AB below, written to a temporary directory) speaks the subcommands
coop_measure uses: `run` (with --round-start), `env --facts`, `settle`, `telemetry-check`.
Its order is written out independently of coop_measure's mirror, so the grid checks are not
tautological. `make_fake_ab(directory)` is importable for bench/test_cooperative.py's hook
fixture. When a built examples/ab exists, the real harness proves that consecutive
--round-start runs reproduce one long run's order.
"""

import copy
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
spec = importlib.util.spec_from_file_location("coop_measure", HERE / "coop_measure.py")
assert spec and spec.loader
cm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cm)

FAKE_AB = r"""#!/usr/bin/env python3
import hashlib, json, os, sys
from pathlib import Path
a = sys.argv[1:]
if a[0] == "env":
    print(json.dumps({"cpus": os.environ.get("FAKE_AB_CPUS", "0-3"), "governor": "performance"}))
    sys.exit(0)
if a[0] == "settle":
    print(json.dumps({"settled": os.environ.get("FAKE_AB_UNSETTLED") is None}))
    sys.exit(0)
if a[0] == "telemetry-check":
    sys.exit(1 if os.environ.get("FAKE_AB_TELEMETRY_FAIL") else 0)
assert a[0] == "run"
out = a[1]
opt = {"--rounds": "5", "--round-start": "0"}
files, flags, i = [], [], 2
while i < len(a):
    if a[i] in ("--arms", "--threads", "--rounds", "--round-start", "--settle", "--max-busy", "--cap"):
        opt[a[i]] = a[i + 1]; i += 2
    elif a[i].startswith("--"):
        flags.append(a[i]); i += 1
    else:
        files.append(a[i]); i += 1
arms = opt["--arms"].split(",")
threads = [int(t) for t in opt["--threads"].split(",")]
start, n = int(opt["--round-start"]), int(opt["--rounds"])
caps = dict((c.split("=")[0], int(c.split("=")[1])) for c in opt.get("--cap", "").split(",") if c)
single = {"libbzip2", "libbz2-rs", "bz2ngrs", "bz2ngrs-oneshot", "mibz2-oneshot", "bz2ng"}
bad_round = os.environ.get("FAKE_AB_BAD_HASH_ROUND")
skip = os.environ.get("FAKE_AB_SKIP")
with open(out, "a") as f:
    for r in range(start, start + n):
        k = len(arms)
        rot = [arms[(j + r % k) % k] for j in range(k)]
        if (r // k) % 2:
            rot = rot[::-1]
        for path in files:
            for t in threads:
                for arm in rot:
                    if arm.split("@")[0] in single and t != min(threads):
                        continue
                    if arm in caps and r >= caps[arm]:
                        continue
                    if skip == f"{r}:{arm}":
                        continue
                    # each file decodes to its own output, as real corpora do
                    h = "bad" if bad_round == str(r) else hashlib.sha256(path.encode()).hexdigest()[:16]
                    f.write(json.dumps({"round": r, "corpus": Path(path).stem, "threads": t,
                        "arm": arm, "termination": "success", "wall": 0.5 + t / 100,
                        "cpu": 1.0, "rss_kb": 2048, "out": 100, "hash": h, "err": ""}) + "\n")
"""


def make_fake_ab(directory):
    path = Path(directory) / "fake-ab"
    path.write_text(FAKE_AB)
    path.chmod(path.stat().st_mode | stat.S_IXUSR)
    return path


class Fixture(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        d = Path(self.tmp.name)
        self.ab = make_fake_ab(d)
        corpus = d / "wiki.xml.bz2"
        corpus.write_bytes(b"corpus")
        small = d / "small.bz2"
        small.write_bytes(b"small")
        self.files = {
            str(corpus): hashlib.sha256(b"corpus").hexdigest(),
            str(small): hashlib.sha256(b"small").hexdigest(),
        }
        self.plan = {
            "schema": 2,
            "purpose": "comparative-development",
            "investigation": "coop-scientific-execution",
            "batches": 3,
            "rounds_per_batch": 2,
            "warmups": 1,
            "batch_seconds": 600,
            "budget_seconds": 1800,
            "roles": {"candidate": "a" * 40, "baseline": "b" * 40},
            "measure": {
                "ab": str(self.ab),
                "arms": ["mibz2-workers", "mibz2-auto", "libbzip2"],
                "threads": [4, 8],
                "files": self.files,
                "args": ["--settle", "0", "--unpinned"],
                "telemetry": True,
                "settle": {"seconds": 5, "require": True},
                "regime": {"equal": ["env.cpus", "env.governor"]},
            },
        }
        for k in (
            "FAKE_AB_CPUS",
            "FAKE_AB_UNSETTLED",
            "FAKE_AB_TELEMETRY_FAIL",
            "FAKE_AB_BAD_HASH_ROUND",
            "FAKE_AB_SKIP",
        ):
            os.environ.pop(k, None)

    def batches(self, plan=None):
        plan = plan or self.plan
        out = []
        for i in range(plan["batches"]):
            rec = cm.measure_batch(plan, i, 600, workdir=Path(self.tmp.name) / f"b{i}")
            rec.update(index=i, effort_seconds=10.0)
            out.append(rec)
        return out


class Spans(unittest.TestCase):
    def test_spans_carried_when_present_and_absent_otherwise(self):
        cell = (3, "corpora/x.bz2", 4, "mibz2-whole", 1)
        rec = {
            "wall": 1.0,
            "cpu": 2.0,
            "rss_kb": 10,
            "hash": "h",
            "read_s": 0.1,
            "api_s": 0.7,
            "verify_s": 0.2,
        }
        s = cm.sample_of(rec, cell)
        self.assertEqual((s["read_s"], s["api_s"], s["verify_s"]), (0.1, 0.7, 0.2))
        self.assertNotIn("last_byte_s", s)
        plain = cm.sample_of({"wall": 1.0, "cpu": 2.0, "rss_kb": 10, "hash": "h"}, cell)
        self.assertFalse(any(k in plain for k in cm.SPANS))
        self.assertEqual((plain["wall"], plain["arm"], plain["round"]), (1.0, "mibz2-whole", 3))


class Order(unittest.TestCase):
    def test_arm_order_is_abs(self):
        # the examples/ab.rs test's property: every arm in every position equally over 2n
        for n in range(1, 9):
            counts = [[0] * n for _ in range(n)]
            for r in range(2 * n):
                for pos, arm in enumerate(cm.arm_order(r, n)):
                    counts[arm][pos] += 1
            self.assertTrue(all(c == 2 for row in counts for c in row))
        self.assertEqual(cm.arm_order(0, 2), [0, 1])
        self.assertEqual(cm.arm_order(1, 2), [1, 0])
        self.assertEqual(cm.arm_order(2, 2), [1, 0])  # reversed second cycle
        self.assertEqual(cm.arm_order(3, 2), [0, 1])


class Measure(Fixture):
    def test_complete_grid_across_resumed_batches(self):
        recs = self.batches()
        samples = cm.verify_grid(self.plan, recs)
        rounds = sorted({s["round"] for s in samples})
        self.assertEqual(rounds, list(range(6)))  # global ids, never restarted at 0
        # libbzip2 only at the fewest threads; the others at each
        per_round = len([s for s in samples if s["round"] == 0])
        self.assertEqual(per_round, 2 * (2 * 2 + 1))
        self.assertEqual(recs[0]["warmups"], 2 * 5)  # one discarded round per batch
        self.assertIn("--round-start", recs[2]["argv"])
        self.assertEqual(recs[2]["argv"][recs[2]["argv"].index("--round-start") + 1], "4")
        self.assertTrue(recs[0]["machine"]["telemetry_check"])

    def test_resumed_batches_equal_one_long_run(self):
        long = copy.deepcopy(self.plan)
        long.update(batches=1, rounds_per_batch=6)
        one = [
            (s["round"], s["file"], s["threads"], s["arm"], s["position"])
            for s in cm.verify_grid(long, self.batches(long))
        ]
        split = [
            (s["round"], s["file"], s["threads"], s["arm"], s["position"])
            for s in cm.verify_grid(self.plan, self.batches())
        ]
        self.assertEqual(one, split)

    def test_missing_duplicated_reordered_and_foreign_cells_rejected(self):
        recs = self.batches()
        cases = {
            "missing": lambda s: s.pop(3),
            "duplicated": lambda s: s.insert(1, dict(s[0])),
            "reordered": lambda s: s.insert(0, s.pop(1)),
            "restarted round ids": lambda s: [x.update(round=x["round"] - 2) for x in s],
        }
        for name, change in cases.items():
            bad = copy.deepcopy(recs)
            change(bad[1]["samples"])
            with self.assertRaisesRegex(cm.MeasureError, "grid departs", msg=name):
                cm.verify_grid(self.plan, bad)
        with self.assertRaisesRegex(cm.MeasureError, "incomplete grid"):
            cm.verify_grid(self.plan, recs[:2])
        swapped = copy.deepcopy(recs)
        swapped[0], swapped[1] = swapped[1], swapped[0]
        with self.assertRaises(cm.MeasureError):
            cm.verify_grid(self.plan, swapped)

    def test_distinct_files_keep_distinct_hashes(self):
        # one hash per file, never one across the whole grid: a multi-file plan (the
        # pooled-division i9 plan registers five corpora) must verify when every run of a file
        # agrees, and must still fail when a single run of one file departs
        samples = cm.verify_grid(self.plan, self.batches())
        per_file = {}
        for s in samples:
            per_file.setdefault(s["file"], set()).add(s["hash"])
        self.assertEqual(len(per_file), 2)
        self.assertTrue(all(len(h) == 1 for h in per_file.values()))
        self.assertEqual(len({h for hs in per_file.values() for h in hs}), 2)
        bad = self.batches()
        victim = next(s for s in bad[1]["samples"] if s["file"].endswith("small.bz2"))
        other = next(s for s in bad[1]["samples"] if s["file"].endswith("wiki.xml.bz2"))
        victim["hash"] = other["hash"]
        with self.assertRaisesRegex(cm.MeasureError, "hashes differ: 2 distinct on .*small.bz2"):
            cm.verify_grid(self.plan, bad)

    def test_mixed_hash_failed_run_and_budget_rejected(self):
        recs = self.batches()
        bad = copy.deepcopy(recs)
        bad[2]["samples"][0]["hash"] = "ffff"
        with self.assertRaisesRegex(cm.MeasureError, "hashes differ"):
            cm.verify_grid(self.plan, bad)
        bad = copy.deepcopy(recs)
        bad[1]["samples"][0]["termination"] = "signal 9"
        with self.assertRaisesRegex(cm.MeasureError, "failed"):
            cm.verify_grid(self.plan, bad)
        bad = copy.deepcopy(recs)
        bad[1]["samples"][0]["wall"] = float("nan")
        with self.assertRaisesRegex(cm.MeasureError, "invalid wall"):
            cm.verify_grid(self.plan, bad)
        bad = copy.deepcopy(recs)
        bad[2]["effort_seconds"] = self.plan["budget_seconds"]
        with self.assertRaisesRegex(cm.MeasureError, "budget exceeded"):
            cm.verify_grid(self.plan, bad)

    def test_incomparable_regime_rejected(self):
        recs = self.batches()
        os.environ["FAKE_AB_CPUS"] = "0-1"
        try:
            recs[2] = cm.measure_batch(self.plan, 2, 600, workdir=Path(self.tmp.name) / "x")
        finally:
            os.environ.pop("FAKE_AB_CPUS")
        recs[2]["index"] = 2
        with self.assertRaisesRegex(cm.MeasureError, "regime env.cpus"):
            cm.verify_grid(self.plan, recs)
        bad = copy.deepcopy(self.batches())
        bad[1]["machine"]["executables"][str(self.ab)] = "0" * 64
        with self.assertRaisesRegex(cm.MeasureError, "regime executables"):
            cm.verify_grid(self.plan, bad)

    def test_changed_corpus_or_pinned_build_refused_before_running(self):
        path = next(iter(self.files))
        Path(path).write_bytes(b"other corpus")
        with self.assertRaisesRegex(cm.MeasureError, "changed corpus"):
            cm.measure_batch(self.plan, 0, 600)
        Path(path).write_bytes(b"corpus")
        self.plan["measure"]["builds"] = {str(self.ab): "0" * 64}
        with self.assertRaisesRegex(cm.MeasureError, "changed build"):
            cm.measure_batch(self.plan, 0, 600)

    def test_required_telemetry_settle_and_budget_refuse(self):
        os.environ["FAKE_AB_TELEMETRY_FAIL"] = "1"
        with self.assertRaisesRegex(cm.MeasureError, "required telemetry"):
            cm.measure_batch(self.plan, 0, 600)
        del os.environ["FAKE_AB_TELEMETRY_FAIL"]
        os.environ["FAKE_AB_UNSETTLED"] = "1"
        with self.assertRaisesRegex(cm.MeasureError, "did not settle"):
            cm.measure_batch(self.plan, 0, 600)
        del os.environ["FAKE_AB_UNSETTLED"]
        with self.assertRaisesRegex(cm.MeasureError, "budget exhausted"):
            cm.measure_batch(self.plan, 0, 0)
        with self.assertRaisesRegex(cm.MeasureError, "outside"):
            cm.measure_batch(self.plan, 3, 600)

    def test_harness_departure_from_registered_order_refused(self):
        os.environ["FAKE_AB_SKIP"] = "2:mibz2-auto"
        try:
            with self.assertRaisesRegex(cm.MeasureError, "registers"):
                cm.measure_batch(self.plan, 1, 600, workdir=Path(self.tmp.name) / "s")
        finally:
            del os.environ["FAKE_AB_SKIP"]

    def test_cap_reads_global_rounds(self):
        self.plan["measure"]["args"] = ["--settle", "0", "--cap", "mibz2-auto=3"]
        samples = cm.verify_grid(self.plan, self.batches())
        auto = sorted({s["round"] for s in samples if s["arm"] == "mibz2-auto"})
        self.assertEqual(auto, [0, 1, 2])

    def test_plan_validation(self):
        self.assertEqual(cm.validate_measure(self.plan), [])
        cases = [
            ("arms", ["mibz2"], "two distinct"),
            ("threads", [], "threads"),
            ("files", {"a/x.bz2": "short"}, "pinned by sha256"),
            ("files", {"a/x.bz2": "0" * 64, "b/x.bz2": "1" * 64}, "stems"),
            ("args", ["--rounds", "9"], "not a registrable"),
            ("args", ["--settle"], "needs a value"),
            ("settle", {"seconds": 0}, "measure.settle"),
        ]
        for key, value, msg in cases:
            plan = copy.deepcopy(self.plan)
            plan["measure"][key] = value
            self.assertTrue(any(msg in e for e in cm.validate_measure(plan)), (key, value))
        self.assertEqual(cm.validate_measure({}), ["measure must be an object"])


class PreparedPlan(unittest.TestCase):
    """The prepared representative plan (not queued) is admissible as registered."""

    def test_prepared_plan_registers(self):
        sys.path.insert(0, str(ROOT / "frontier" / "tools"))
        try:
            import experiment_lifecycle as lc
        finally:
            sys.path.pop(0)
        for path in sorted((HERE / "cooperative" / "plans").glob("*.json")):
            plan = json.loads(path.read_text())
            self.assertEqual(lc.validate_registration(plan), [], path.name)
            self.assertEqual(cm.validate_measure(plan), [], path.name)
            cells = cm.expected_cells(plan, cm.batch_rounds(plan, 1))
            self.assertEqual(cells[0][0], plan["rounds_per_batch"])  # global ids


class Prepare(unittest.TestCase):
    """A harness under target/ is built at the dispatched pin before every batch, never taken
    from whatever an earlier recipe left there."""

    def plan(self, **measure):
        m = {"arms": ["mibz2", "workers"], "threads": [4], "files": {"c.bz2": "0" * 64}}
        m.update(measure)
        return {"measure": m}

    def test_unpinned_target_build_needs_a_registered_prepare(self):
        errs = cm.validate_measure(self.plan())
        self.assertTrue(any("measure.prepare: required" in e for e in errs), errs)
        self.assertEqual(cm.validate_measure(self.plan(prepare=cm.PREPARE + ["--locked"])), [])
        pinned = self.plan(builds={"target/release/examples/ab": "1" * 64})
        self.assertEqual(cm.validate_measure(pinned), [])  # a pinned build is never rebuilt
        self.assertEqual(cm.validate_measure(self.plan(ab="/opt/ab")), [])

    def test_only_the_registrable_build_runs(self):
        for bad in (
            ["cargo", "build"],
            cm.PREPARE + ["--target-dir", "/tmp"],
            ["sh", "-c", "true"],
            cm.PREPARE + ["--features"],
        ):
            self.assertTrue(cm.validate_measure(self.plan(prepare=bad)), bad)
            with self.assertRaises(cm.MeasureError):
                cm.prepare_batch(self.plan(prepare=bad))

    def test_failed_build_raises_before_measurement(self):
        with tempfile.TemporaryDirectory() as d:
            fake = Path(d) / "cargo"
            fake.write_text("#!/bin/sh\necho broken >&2\nexit 101\n")
            fake.chmod(0o755)
            path = os.environ["PATH"]
            os.environ["PATH"] = f"{d}:{path}"
            try:
                with self.assertRaisesRegex(cm.MeasureError, "prepare failed"):
                    cm.prepare_batch(self.plan(prepare=cm.PREPARE))
            finally:
                os.environ["PATH"] = path

    def fake_cargo(self, d, executable):
        """A cargo that records its arguments and environment and reports `executable`."""
        record = Path(d) / "artifact.json"
        record.write_text(
            json.dumps(
                {
                    "reason": "compiler-artifact",
                    "target": {"name": "ab"},
                    "executable": str(executable),
                }
            )
        )
        fake = Path(d) / "cargo"
        fake.write_text(
            "#!/bin/sh\n"
            f'printf "%s\\n" "$@" > {d}/args\n'
            f"env > {d}/env\n"
            "echo '   Compiling ab' >&2\n"
            f"cat {record}; echo\n"
        )
        fake.chmod(0o755)
        return fake

    def run_prepare(self, d, executable, **env):
        path = os.environ["PATH"]
        saved = {k: os.environ.get(k) for k in env}
        os.environ["PATH"] = f"{d}:{path}"
        os.environ.update(env)
        self.fake_cargo(d, executable)
        try:
            cm.prepare_batch(self.plan(prepare=cm.PREPARE))
        finally:
            os.environ["PATH"] = path
            for k, v in saved.items():
                if v is None:
                    os.environ.pop(k, None)
                else:
                    os.environ[k] = v

    def test_redirected_target_dir_is_forced_back_to_the_measured_path(self):
        with tempfile.TemporaryDirectory() as d:
            want = Path(cm.AB).resolve()
            self.run_prepare(
                d, want, CARGO_TARGET_DIR=f"{d}/elsewhere", CARGO_BUILD_TARGET_DIR=f"{d}/elsewhere"
            )
            args = (Path(d) / "args").read_text().split()
            self.assertEqual(args[-3:], ["--target-dir", "target", "--message-format=json"])
            env = (Path(d) / "env").read_text()
            self.assertNotIn("CARGO_TARGET_DIR=", env)
            self.assertNotIn("CARGO_BUILD_TARGET_DIR=", env)

    def test_an_artifact_other_than_the_measured_harness_is_refused(self):
        # e.g. a user config's build.target-dir that --target-dir somehow did not override
        with tempfile.TemporaryDirectory() as d:
            with self.assertRaisesRegex(cm.MeasureError, "not the measured"):
                self.run_prepare(d, f"{d}/elsewhere/release/examples/ab")

    def test_features_must_be_a_feature_list(self):
        for bad in ("-x", "--target-dir=/tmp", "a b", ""):
            self.assertFalse(cm._prepare_ok(cm.PREPARE + ["--features", bad]), bad)
        self.assertTrue(cm._prepare_ok(cm.PREPARE + ["--locked", "--features", "a,b/c"]))


AB_BIN = ROOT / "target" / "release" / "examples" / "ab"


@unittest.skipUnless(AB_BIN.exists() and sys.platform == "linux", "no built examples/ab")
class RealHarness(unittest.TestCase):
    """The real examples/ab.rs: batches at --round-start reproduce one long run's order."""

    def test_round_start_continues_one_long_run(self):
        with tempfile.TemporaryDirectory() as d:
            d = Path(d)
            corpus = d / "c.bz2"
            import bz2

            corpus.write_bytes(bz2.compress(b"mibz2 round-start fixture\n" * 2000))

            def order(path):
                return [
                    (r["round"], r["threads"], r["arm"], r["hash"])
                    for r in map(json.loads, path.read_text().splitlines())
                ]

            base = [str(AB_BIN), "run"]
            common = [
                "--arms",
                "mibz2,libbzip2,mibz2-workers",
                "--threads",
                "1,2",
                "--settle",
                "0",
                "--max-busy",
                "1000",
                str(corpus),
            ]
            long = d / "long.jsonl"
            subprocess.run(
                base + [str(long), "--rounds", "6"] + common, check=True, capture_output=True
            )
            split = d / "split.jsonl"
            for start in (0, 2, 4):
                subprocess.run(
                    base + [str(split), "--rounds", "2", "--round-start", str(start)] + common,
                    check=True,
                    capture_output=True,
                )
            self.assertEqual(order(long), order(split))
            self.assertEqual(len({h for *_, h in order(long)}), 1)
            # the Python mirror names exactly the harness's cells
            plan = {
                "rounds_per_batch": 6,
                "measure": {
                    "arms": ["mibz2", "libbzip2", "mibz2-workers"],
                    "threads": [1, 2],
                    "files": {str(corpus): ""},
                    "args": [],
                },
            }
            want = [(r, t, arm) for r, _, t, arm, _ in cm.expected_cells(plan, range(6))]
            self.assertEqual([(r, t, arm) for r, t, arm, _ in order(long)], want)


if __name__ == "__main__":
    unittest.main()
