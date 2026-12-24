"""Hermetic balanced-boundary, crash, integrity and cumulative-budget fixtures."""

import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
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
        self.addCleanup(shutil.rmtree, HERE.parent / "target" / "plan", True)
        real_run = subprocess.run

        def fail_publication(command, **kwargs):
            if command[0] == "bash" and command[1].endswith("submit.sh"):
                raise subprocess.CalledProcessError(1, command)
            return real_run(command, **kwargs)

        with (
            patch.object(batch.subprocess, "run", side_effect=fail_publication),
            patch.object(batch, "archived_batches", return_value=0),
        ):
            with self.assertRaises(subprocess.CalledProcessError):
                batch.step(self.plan_path, self.state, self.pin, attempt=self.attempt)
        with self.assertRaisesRegex(ValueError, "interrupted"):
            self.step()
        self.assertFalse((self.state.parent / "resumable").exists())

    def test_publication_needs_the_attempt(self):
        with self.assertRaisesRegex(ValueError, "WORKSTATION_ATTEMPT"):
            with patch.dict(os.environ, {}, clear=False):
                os.environ.pop("WORKSTATION_ATTEMPT", None)
                batch.step(self.plan_path, self.state, self.pin)
        self.assertFalse(self.state.exists())

    def test_completeness_record_is_the_shared_one(self):
        lc = batch.lifecycle()
        for i in range(3):
            self.assertEqual(
                batch.completeness("a/b", "c" * 64, i, 3),
                lc.completeness_record("a/b", "c" * 64, i, 3),
            )


def git(cwd, *args, check=True):
    return subprocess.run(
        ["git", *args], cwd=cwd, check=check, capture_output=True, text=True
    ).stdout.strip()


class EndToEnd(unittest.TestCase):
    """The runner, bench/receipt.sh, bench/bundle.sh and bench/submit.sh against a scratch
    origin: partial bundles publish batch receipts only, the final bundle publishes evidence
    that the shared lifecycle reads as complete, resubmission keeps completeness, and lost local
    progress is rebuilt from the archived batches (LIFECYCLE.md sections 4-6)."""

    RECIPE = "bench-coop-fixture"

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.origin = self.tmp / "lmmx" / "mibz2.git"
        self.origin.parent.mkdir()
        git(self.tmp, "init", "-q", "--bare", "-b", "master", str(self.origin))
        self.work = self.tmp / "work"
        git(self.tmp, "clone", "-q", str(self.origin), str(self.work))
        for k, v in (("user.name", "T"), ("user.email", "t@example.com")):
            git(self.work, "config", k, v)
        (self.work / "bench" / "cooperative").mkdir(parents=True)
        (self.work / "bench" / "workstation-queue.txt").write_text(
            f"# repo: lmmx/mibz2\n# receipts: evidence\n{self.RECIPE}  master  coop\n"
        )
        (self.work / ".gitignore").write_text("target/\n")
        self.plan = {
            "purpose": "protocol-demo",
            "order": ["a", "b", "b", "a"],
            "batches": 2,
            "rounds_per_batch": 1,
            "warmups": 1,
            "settle_seconds": 0,
            "budget_seconds": 120,
            "commands": {a: ["python3", "-c", "print('fixture')"] for a in ("a", "b")},
            "stdout_sha256": hashlib.sha256(b"fixture\n").hexdigest(),
        }
        self.commit_plan()
        self.state = self.tmp / "mark" / "batches"
        self.cwd = os.getcwd()
        os.chdir(self.work)
        self.addCleanup(os.chdir, self.cwd)
        self.env = patch.dict(os.environ, {"EVIDENCE_REMOTE": "origin"})
        self.env.start()
        self.addCleanup(self.env.stop)
        for k in ("EVIDENCE_REPO", "EVIDENCE_CHANNEL", "EVIDENCE_RECEIPTS", "WORKSTATION_ATTEMPT"):
            os.environ.pop(k, None)

    def commit_plan(self):
        (self.work / "bench" / "cooperative" / f"{self.RECIPE}.json").write_text(
            json.dumps(self.plan)
        )
        git(self.work, "add", "-A")
        git(self.work, "commit", "-q", "-m", "plan")
        git(self.work, "push", "-q", "origin", "HEAD:master")
        self.pin = git(self.work, "rev-parse", "HEAD")
        self.plan_path = self.work / "bench" / "cooperative" / f"{self.RECIPE}.json"

    def start(self):
        out = subprocess.run(
            ["bash", str(HERE / "receipt.sh"), "start", self.RECIPE, self.pin, "master", "/log"],
            cwd=self.work,
            capture_output=True,
            text=True,
            check=True,
        ).stdout.split()
        return out[-2]

    def step(self, attempt):
        return batch.step(self.plan_path, self.state, self.pin, attempt=attempt)

    def evidence(self):
        git(self.work, "fetch", "-q", "origin", "+refs/heads/evidence:refs/remotes/origin/evidence")
        return git(
            self.work, "ls-tree", "-r", "--name-only", "refs/remotes/origin/evidence"
        ).splitlines()

    def receipt(self, attempt, event):
        return json.loads(
            git(self.work, "show", f"refs/remotes/origin/evidence:receipts/{attempt}/{event}.json")
        )

    def attempts(self):
        sys.path.insert(0, str(HERE.parent / "frontier" / "tools"))
        import workstation_receipts as wr

        self.evidence()
        attempts, err = wr.read(cwd=str(self.work), days=None)
        self.assertIsNone(err)
        return attempts

    def lifecycle_state(self, pin=None):
        lc = batch.lifecycle()
        now = __import__("datetime").datetime.now(__import__("datetime").timezone.utc)
        return lc.evidence_state(self.attempts(), self.RECIPE, pin or self.pin, now)[0]

    def members(self, tarball):
        with tarfile.open(tarball) as tf:
            return sorted(Path(m.name).name for m in tf.getmembers() if m.isfile())

    def resubmit(self, tarball, attempt=None):
        env = {**os.environ}
        env.pop("WORKSTATION_ATTEMPT", None)
        if attempt:
            env["WORKSTATION_ATTEMPT"] = attempt
        return subprocess.run(
            ["bash", str(HERE / "submit.sh"), str(tarball)],
            cwd=self.work,
            env=env,
            capture_output=True,
            text=True,
        )

    def test_partial_then_final_evidence_through_receipts(self):
        attempt = self.start()
        st = self.receipt(attempt, "started")
        self.assertTrue(st["cooperative"])
        self.assertEqual(st["registration"], batch.registration_digest(self.plan))
        self.assertEqual(st["roles"], {"candidate": self.pin})
        self.assertEqual(self.step(attempt), 75)
        stamp = attempt.split("/", 1)[1]
        partial = self.work / "target" / self.RECIPE / f"{stamp}-batch-0000.tar.gz"
        self.assertNotIn("plan.json", self.members(partial))  # only its own batch
        self.assertIn("completeness.json", self.members(partial))
        names = self.evidence()
        self.assertIn(f"{self.RECIPE}/{stamp}-batch-0000.tar.gz", names)
        self.assertNotIn(f"receipts/{attempt}/evidence.json", names)
        b0 = self.receipt(attempt, "batch-0000")
        self.assertEqual((b0["completeness"], b0["index"]), ("partial", 0))
        self.assertGreater(b0["effort_seconds"], 0)
        self.assertGreaterEqual(b0["occupancy_seconds"], 0)
        self.assertEqual(self.lifecycle_state(), "yielded")
        # resubmission (just submit-bundle), with or without the attempt, never makes it final
        for who in (None, attempt):
            r = self.resubmit(partial, who)
            self.assertEqual(r.returncode, 0, r.stderr)
        self.assertNotIn(f"receipts/{attempt}/evidence.json", self.evidence())
        r = self.resubmit(partial, attempt.replace(stamp[:4], "1999"))
        self.assertNotEqual(r.returncode, 0)  # a bundle names its own attempt
        self.assertEqual(self.step(attempt), 0)
        final = self.work / "target" / self.RECIPE / f"{stamp}-batch-0001.tar.gz"
        self.assertTrue(
            {"plan.json", "identity.json", "batch-0000.json", "batch-0001.json"}
            <= set(self.members(final))
        )
        evd = self.receipt(attempt, "evidence")
        self.assertEqual(evd["completeness"], "final")
        self.assertEqual(evd["registration"], batch.registration_digest(self.plan))
        self.assertEqual(evd["roles"], {"candidate": self.pin})
        self.assertEqual(self.receipt(attempt, "batch-0001")["completeness"], "final")
        self.assertEqual(self.lifecycle_state(), "complete")
        r = self.resubmit(
            final
        )  # the final bundle resubmitted keeps its completeness, idempotently
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("already published", r.stdout)

    def test_failed_final_submit_then_submit_bundle_is_ready(self):
        attempt = self.start()
        self.assertEqual(self.step(attempt), 75)
        real = subprocess.run

        def fail_submit(cmd, *args, **kwargs):
            if len(cmd) > 1 and str(cmd[1]).endswith("/submit.sh"):
                raise subprocess.CalledProcessError(1, cmd)
            return real(cmd, *args, **kwargs)

        with patch.object(batch.subprocess, "run", side_effect=fail_submit):
            with self.assertRaises(subprocess.CalledProcessError):
                self.step(attempt)
        subprocess.run(
            [
                "bash",
                str(HERE / "receipt.sh"),
                "end",
                attempt,
                self.RECIPE,
                self.pin,
                "1",
                "2026-12-03T00:00:00Z",
                "/log",
            ],
            cwd=self.work,
            check=True,
            capture_output=True,
        )
        self.assertEqual(self.lifecycle_state(), "recovery-required")
        final = self.work / "target" / self.RECIPE / f"{attempt.split('/')[1]}-batch-0001.tar.gz"
        r = self.resubmit(final)  # just submit-bundle: no WORKSTATION_ATTEMPT, bundle names it
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.lifecycle_state(), "complete")
        self.assertEqual(batch.lifecycle().continuation_observation("complete")[0], "ready")

    def test_persisted_plan_keeps_registered_key_order(self):
        self.plan = {"stdout_sha256": self.plan.pop("stdout_sha256"), **self.plan}
        self.commit_plan()
        attempt = self.start()
        self.assertEqual(self.step(attempt), 75)
        self.assertEqual(list(json.loads((self.state / "plan.json").read_text())), list(self.plan))

    def test_recovery_from_archived_batches_preserves_budget(self):
        self.plan["batches"] = 3
        self.commit_plan()
        attempt = self.start()
        self.assertEqual(self.step(attempt), 75)
        spent = json.loads((self.state / "batch-0000.json").read_text())["effort_seconds"]
        shutil.rmtree(self.state.parent)  # local progress lost
        with self.assertRaisesRegex(ValueError, "never measure again"):
            self.step(attempt)  # archived progress beyond local state: no repeated batch 0
        self.assertFalse((self.state / "batch-0000.json").exists())
        self.assertEqual(batch.recover(self.plan_path, self.state, self.pin, attempt), 1)
        self.assertEqual(
            json.loads((self.state.parent / "resumable").read_text()), {"pin": self.pin, "next": 1}
        )
        rows = batch.records(
            self.state, self.plan, json.loads((self.state / "identity.json").read_text())
        )
        self.assertEqual(rows[0]["effort_seconds"], spent)  # not reset
        self.assertEqual(self.step(attempt), 75)  # resumes at batch 1, never repeats batch 0
        self.assertEqual(self.receipt(attempt, "batch-0001")["index"], 1)
        # a changed registration or a corrupt archive does not re-establish exactly
        other = self.tmp / "other" / "batches"
        changed = dict(self.plan, warmups=2)
        changed_path = self.tmp / f"{self.RECIPE}.json"
        changed_path.write_text(json.dumps(changed))
        with self.assertRaisesRegex(ValueError, "registration"):
            batch.recover(changed_path, other, self.pin, attempt)
        (self.state / "inflight").write_text("{}")
        with self.assertRaisesRegex(ValueError, "interrupted"):
            batch.recover(self.plan_path, self.state, self.pin, attempt)

    def test_recovery_refuses_digest_mismatch(self):
        attempt = self.start()
        self.assertEqual(self.step(attempt), 75)
        rec = self.receipt(attempt, "batch-0000")
        # a forged receipt for another attempt that names this bundle with a wrong digest
        forged_attempt = f"{self.RECIPE}/{attempt.split('/')[1][:16]}-{'f' * 12}"
        started = self.receipt(attempt, "started")
        for event, body in (
            ("started", {**started, "attempt": forged_attempt}),
            ("batch-0000", {**rec, "attempt": forged_attempt, "sha256": "0" * 64}),
        ):
            f = self.tmp / "r.json"
            f.write_text(json.dumps(body))
            subprocess.run(
                ["bash", str(HERE / "receipt.sh"), "publish", forged_attempt, event, str(f)],
                cwd=self.work,
                check=True,
                capture_output=True,
            )
        with self.assertRaisesRegex(ValueError, "digest"):
            batch.recover(self.plan_path, self.tmp / "x" / "batches", self.pin, forged_attempt)

    def test_failed_attempt_is_recovery_not_waiting(self):
        attempt = self.start()
        self.assertEqual(self.step(attempt), 75)
        subprocess.run(
            [
                "bash",
                str(HERE / "receipt.sh"),
                "end",
                attempt,
                self.RECIPE,
                self.pin,
                "1",
                "2026-12-03T00:00:00Z",
                "/log",
            ],
            cwd=self.work,
            check=True,
            capture_output=True,
        )
        self.assertEqual(self.lifecycle_state(), "recovery-required")
        self.assertEqual(
            batch.lifecycle().continuation_observation("recovery-required")[0], "failed"
        )


class Schema2(unittest.TestCase):
    """Schema 2 registration, the measure hook (fixture module) and batch_seconds overrun."""

    FIXTURE = """
def measure_batch(plan, index, remaining_seconds):
    rounds = plan["rounds_per_batch"]
    samples = [{"round": index * rounds + r, "position": p, "arm": arm, "threads": 1, "file": "f",
                "wall": 1.0, "cpu": 1.0, "rss_kb": 1, "hash": "h"}
               for r in range(rounds) for p, arm in enumerate(["a", "b", "b", "a"])]
    return {"samples": samples, "machine": {"governor": "performance"}}

def verify_grid(plan, batches):
    rounds = [s["round"] for b in batches for s in b["samples"]]
    want = [r for r in range(plan["batches"] * plan["rounds_per_batch"]) for _ in range(4)]
    if rounds != want:
        raise ValueError("incomplete global grid")
"""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        fixture = self.tmp / "coop_measure_fixture.py"
        fixture.write_text(self.FIXTURE)
        sys.modules.pop("coop_measure", None)
        self.addCleanup(sys.modules.pop, "coop_measure", None)
        self.env = patch.dict(os.environ, {"COOP_MEASURE_MODULE": str(fixture)})
        self.env.start()
        self.addCleanup(self.env.stop)
        self.pin = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
        self.state = self.tmp / "attempt" / "batches"
        self.plan = {
            "schema": 2,
            "investigation": "decoder-composition--coop-fixture",
            "purpose": "comparative-development",
            "batches": 2,
            "rounds_per_batch": 2,
            "warmups": 1,
            "batch_seconds": 300,
            "budget_seconds": 600,
            "roles": {"candidate": "a" * 40, "baseline": "b" * 40},
            "measure": {"arms": ["a", "b"]},
        }
        self.plan_path = self.tmp / "bench-coop-measure.json"
        self.plan_path.write_text(json.dumps(self.plan))

    def test_measure_plan_through_the_hook(self):
        self.assertEqual(batch.step(self.plan_path, self.state, self.pin, publish=False), 75)
        self.assertEqual(batch.step(self.plan_path, self.state, self.pin, publish=False), 0)
        identity = json.loads((self.state / "identity.json").read_text())
        rows = batch.verify(self.state, self.plan, identity)
        self.assertEqual(rows[1]["samples"][0]["round"], 2)  # global round ids
        self.assertEqual(rows[0]["machine"], {"governor": "performance"})
        self.assertEqual(batch.roles(self.plan, self.pin), self.plan["roles"])

    def test_failed_prepare_leaves_the_batch_resumable_at_batch_0_and_later(self):
        fixture = Path(os.environ["COOP_MEASURE_MODULE"])
        flag = self.tmp / "broken"
        fixture.write_text(
            self.FIXTURE
            + f"""
class MeasureError(Exception):
    pass

def prepare_batch(plan):
    if __import__("os").path.exists({str(flag)!r}):
        raise MeasureError("prepare failed (101): broken")
"""
        )
        sys.modules.pop("coop_measure", None)
        for index in (0, 1):
            flag.touch()
            with self.assertRaisesRegex(Exception, "prepare failed"):
                batch.step(self.plan_path, self.state, self.pin, publish=False)
            self.assertFalse((self.state / "inflight").exists())
            self.assertFalse((self.state / f"batch-{index:04d}.json").exists())
            self.assertEqual(
                json.loads((self.state.parent / "resumable").read_text()),
                {"pin": self.pin, "next": index},
            )
            flag.unlink()
            self.assertEqual(
                batch.step(self.plan_path, self.state, self.pin, publish=False),
                75 if index == 0 else 0,
            )

    def test_registration_refused_before_measurement(self):
        for bad in (
            {"purpose": "adoption-qualification"},
            {"batch_seconds": 3600},
            {"investigation": "a--b--c"},
            {"roles": {"baseline": "b" * 40}},
            {"commands": {"a": ["x"], "b": ["x"]}},
        ):
            self.plan_path.write_text(json.dumps({**self.plan, **bad}))
            with self.assertRaises(ValueError):
                batch.step(self.plan_path, self.state, self.pin, publish=False)
            self.assertFalse(self.state.exists())

    def test_overrun_batch_archived_and_attempt_ends(self):
        self.plan.update(batches=100, batch_seconds=0.01, budget_seconds=1)
        self.plan_path.write_text(json.dumps(self.plan))
        real = batch.measure

        def slow(*a, **k):
            import time

            time.sleep(0.05)
            return real(*a, **k)

        with patch.object(batch, "measure", side_effect=slow):
            self.assertEqual(
                batch.step(self.plan_path, self.state, self.pin, publish=False), batch.OVERRAN
            )
        row = json.loads((self.state / "batch-0000.json").read_text())
        self.assertTrue(row["overran"])
        self.assertFalse((self.state.parent / "resumable").exists())
        with self.assertRaisesRegex(ValueError, "overran"):
            batch.step(self.plan_path, self.state, self.pin, publish=False)
        # with no queue probe (a run outside the queue runner) the allowance applies
        self.assertEqual(row["allowance"]["others_waiting"], "unknown")

    def _overrunning(self, probe_exit, probe_out=""):
        """Every batch runs past batch_seconds; the queue's waiting probe answers as given."""
        # past batch_seconds (0.07 s of 0.05) while within the cumulative budget (two of 0.2 s):
        # the budget is a separate bound, which this rule does not relax
        self.plan.update(batch_seconds=0.05, budget_seconds=0.2)
        self.plan_path.write_text(json.dumps(self.plan))
        probe = self.tmp / "probe.sh"
        answer = self.tmp / "probe.out"
        answer.write_text(probe_out)
        probe.write_text(f"#!/bin/bash\ncat {answer}\nexit {probe_exit}\n")
        probe.chmod(0o755)
        real = batch.measure

        def slow(*a, **k):
            import time

            time.sleep(0.07)
            return real(*a, **k)

        return patch.object(batch, "measure", side_effect=slow), patch.dict(
            os.environ, {batch.WAITING_PROBE: f"bash {probe}"}
        )

    def test_overrun_with_nothing_waiting_counts_as_complete(self):
        slow, env = self._overrunning(1)
        with slow, env:
            self.assertEqual(batch.step(self.plan_path, self.state, self.pin, publish=False), 75)
            self.assertEqual(batch.step(self.plan_path, self.state, self.pin, publish=False), 0)
        identity = json.loads((self.state / "identity.json").read_text())
        rows = batch.verify(self.state, self.plan, identity)  # complete: no partial-only refusal
        for row in rows:
            self.assertNotIn("overran", row)
            self.assertEqual(row["allowance"]["others_waiting"], "none")
            self.assertGreater(
                row["allowance"]["effort_seconds"], row["allowance"]["batch_seconds"]
            )
        self.assertTrue((self.state / "complete").exists())

    def test_overrun_while_another_recipe_waits_is_partial(self):
        slow, env = self._overrunning(0, "alpha bench-other " + "c" * 40 + "\n")
        with slow, env:
            self.assertEqual(
                batch.step(self.plan_path, self.state, self.pin, publish=False), batch.OVERRAN
            )
        row = json.loads((self.state / "batch-0000.json").read_text())
        self.assertTrue(row["overran"])
        self.assertEqual(row["allowance"]["others_waiting"], "waiting")
        self.assertEqual(row["allowance"]["entries"], ["alpha bench-other " + "c" * 40])
        self.assertFalse((self.state.parent / "resumable").exists())

    def test_overrun_with_an_unreadable_queue_is_partial(self):
        for code, out in ((2, ""), (1, "unexpected\n"), (0, "")):
            shutil.rmtree(self.tmp / "attempt", ignore_errors=True)
            slow, env = self._overrunning(code, out)
            with slow, env:
                self.assertEqual(
                    batch.step(self.plan_path, self.state, self.pin, publish=False), batch.OVERRAN
                )
            row = json.loads((self.state / "batch-0000.json").read_text())
            self.assertEqual(row["allowance"]["others_waiting"], "unknown")

    def test_within_allowance_the_queue_is_not_asked(self):
        probe = self.tmp / "asked"
        with patch.dict(os.environ, {batch.WAITING_PROBE: f"touch {probe}"}):
            self.assertEqual(batch.step(self.plan_path, self.state, self.pin, publish=False), 75)
        self.assertFalse(probe.exists())
        row = json.loads((self.state / "batch-0000.json").read_text())
        self.assertNotIn("allowance", row)


if __name__ == "__main__":
    unittest.main()
