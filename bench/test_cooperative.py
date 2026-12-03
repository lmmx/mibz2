"""Hermetic balanced-boundary, crash, integrity and cumulative-budget fixtures."""

import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("cooperative", HERE / "cooperative.py")
assert spec and spec.loader
batch = importlib.util.module_from_spec(spec)
spec.loader.exec_module(batch)


class Cooperative(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.state = Path(self.tmp.name) / "attempt" / "batches"
        self.plan_path = Path(self.tmp.name) / "plan.json"
        self.plan = json.loads((HERE / "cooperative/bench-cooperative-demo.json").read_text())
        self.plan["batches"] = 2
        self.plan["rounds_per_batch"] = 1
        self.plan["settle_seconds"] = 0
        self.plan["commands"] = {a: ["python3", "-c", "print('fixture')"] for a in ("a", "b")}
        self.plan["stdout_sha256"] = hashlib.sha256(b"fixture\n").hexdigest()
        self.pin = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
        self.write_plan()

    attempt = "plan/20261203T170000Z-000000000000"

    def write_plan(self):
        self.plan_path.write_text(json.dumps(self.plan))

    def step(self):
        return batch.step(self.plan_path, self.state, self.pin, publish=False)

    def identity(self):
        return json.loads((self.state / "identity.json").read_text())

    def test_balanced_resume_complete_grid_and_no_duplicate(self):
        self.assertEqual(self.step(), 75)
        with self.assertRaisesRegex(ValueError, "incomplete grid"):
            batch.verify(self.state, self.plan, self.identity())
        first = (self.state / "batch-0000.json").read_bytes()
        self.assertEqual(self.step(), 0)
        self.assertEqual((self.state / "batch-0000.json").read_bytes(), first)
        self.assertEqual(len(batch.verify(self.state, self.plan, self.identity())), 2)
        with self.assertRaisesRegex(ValueError, "already complete"):
            self.step()

    def test_corrupt_missing_and_duplicate_records(self):
        self.step()
        path = self.state / "batch-0000.json"
        raw = path.read_bytes()
        path.write_bytes(raw + b" ")
        with self.assertRaisesRegex(ValueError, "corrupt"):
            self.step()
        path.write_bytes(raw)
        path.rename(self.state / "batch-0001.json")
        with self.assertRaisesRegex(ValueError, "missing/duplicate"):
            self.step()

    def test_registration_pin_and_regime_changes_refused(self):
        self.step()
        self.plan["batches"] += 1
        self.write_plan()
        with self.assertRaisesRegex(ValueError, "changed registration"):
            self.step()
        with self.assertRaisesRegex(ValueError, "source pin"):
            batch.step(self.plan_path, self.state, "f" * 40, publish=False)

    def test_failed_measurement_never_retried(self):
        self.plan["commands"]["a"] = ["python3", "-c", "raise SystemExit(1)"]
        self.write_plan()
        with self.assertRaises(subprocess.CalledProcessError):
            self.step()
        with self.assertRaisesRegex(ValueError, "interrupted"):
            self.step()
        self.assertFalse((self.state.parent / "resumable").exists())

    def test_cumulative_budget_not_reset_on_resume(self):
        self.step()
        row = json.loads((self.state / "batch-0000.json").read_text())
        row["effort_seconds"] = self.plan["budget_seconds"]
        path = self.state / "batch-0000.json"
        path.write_text(json.dumps(row))
        (self.state / "batch-0000.sha256").write_text(batch.digest(path.read_bytes()))
        with self.assertRaisesRegex(ValueError, "budget exhausted"):
            self.step()
        self.assertTrue((self.state / "inflight").exists())

    def test_unbalanced_registration_rejected_before_measurement(self):
        self.plan["order"] = ["a", "b"]
        self.write_plan()
        with self.assertRaisesRegex(ValueError, "balanced"):
            self.step()
        self.assertFalse(self.state.exists())

    def test_publication_failure_retains_attempt(self):
        real_run = subprocess.run

        def fail_publication(command, **kwargs):
            if command[0] == "bash" and command[1].endswith("submit.sh"):
                raise subprocess.CalledProcessError(1, command)
            return real_run(command, **kwargs)

        with patch.object(batch.subprocess, "run", side_effect=fail_publication):
            with self.assertRaises(subprocess.CalledProcessError):
                batch.step(self.plan_path, self.state, self.pin, attempt=self.attempt)
        with self.assertRaisesRegex(ValueError, "interrupted"):
            self.step()
        self.assertFalse((self.state.parent / "resumable").exists())
        shutil.rmtree(HERE.parent / "target" / "plan", ignore_errors=True)

    def test_publication_needs_the_attempt(self):
        with self.assertRaisesRegex(ValueError, "WORKSTATION_ATTEMPT"):
            with patch.dict(os.environ, {}, clear=False):
                os.environ.pop("WORKSTATION_ATTEMPT", None)
                batch.step(self.plan_path, self.state, self.pin)
        self.assertFalse(self.state.exists())

    def test_completeness_record_is_the_shared_one(self):
        lc = batch.lifecycle()
        for i in range(3):
            self.assertEqual(batch.completeness("a/b", "c" * 64, i, 3), lc.completeness_record("a/b", "c" * 64, i, 3))


if __name__ == "__main__":
    unittest.main()
