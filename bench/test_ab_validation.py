#!/usr/bin/env python3
"""Exercise the compiled harness without starting a benchmark grid."""

import bz2
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

import ab_recipe_ci

AB = Path(sys.argv.pop(1)).resolve()


class Validation(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.work = Path(tmp.name)
        self.rows = self.work / "runs.jsonl"

    def ab(self, *args):
        return subprocess.run([AB, *args], cwd=self.work, capture_output=True, text=True, timeout=5)

    def test_recalibration_supports_eager_and_reader_routes(self):
        arms = "mibz2-occ-6-24,mibz2-oce-6-24,mibz2-inmem,mibz2-mem"
        listed = self.ab("validate", "--arms", arms)
        self.assertEqual(listed.returncode, 0, listed.stderr)
        self.assertEqual(listed.stdout.splitlines(), ["ab validate/1 parallel"] * 4)
        checked = self.ab(
            "validate", "run", self.rows, "--arms", arms, "--threads", "6,10", "absent.bz2"
        )
        self.assertEqual(checked.returncode, 0, checked.stderr)
        self.assertFalse(self.rows.exists())

    def test_recalibration_rejects_bad_arms_before_any_row(self):
        # Put a supported arm first. Invalid plans must fail before the first
        # child or output open, independently of every other subtest.
        for index, name in enumerate(
            (
                "mibz2-oce-0-24",
                "mibz2-oce-6-0",
                "mibz2-oce-6",
                "mibz2-oce-6-24-1",
                "mibz2-dp-pool-from-10",
                "mibz2-dp-stream",
            )
        ):
            for mode in ("run", "validate", "child"):
                with self.subTest(name=name, mode=mode):
                    rows = self.work / f"rejected-{index}-{mode}.jsonl"
                    args = (
                        "run",
                        rows,
                        "--arms",
                        f"mibz2-occ-6-24,{name}",
                        "--threads",
                        "6",
                        "--rounds",
                        "1",
                        "wikidata.bz2",
                    )
                    if mode == "validate":
                        args = ("validate", *args)
                    elif mode == "child":
                        args = ("child", name, "6", "wikidata.bz2")
                    result = self.ab(*args)
                    self.assertEqual(result.returncode, 2, result.stderr)
                    self.assertIn(name, result.stderr)
                    self.assertEqual(result.stdout, "")
                    self.assertFalse(rows.exists())

    def test_validate_accepts_a_plan_without_a_corpus_or_output(self):
        run = self.ab(
            "validate",
            "run",
            str(self.rows),
            "--arms",
            "mibz2-occ-6-24,mibz2-pipe3-small,libbzip2",
            "--threads",
            "6,8",
            "absent.bz2",
        )
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertFalse(self.rows.exists())
        listed = self.ab("validate", "--arms", "mibz2,libbzip2")
        self.assertEqual(
            listed.stdout.splitlines(),
            [
                "ab validate/1 parallel",
                "ab validate/1 serial",
            ],
        )

    def test_invalid_occupancy_and_empty_arm_are_rejected(self):
        for arm in ("mibz2-occ-0-24", "mibz2-occ-6-0", "mibz2-occ-6", "mibz2,"):
            with self.subTest(arm=arm):
                result = self.ab("validate", "--arms", arm)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertEqual(result.stdout, "")

    def test_alternate_build_validates_every_arm_before_any_child(self):
        alternate = self.work / "alternate"
        alternate.write_text(
            "#!/bin/sh\n"
            'case "$1:$3" in\n'
            '  validate:branch-local) echo "ab validate/1 serial" ;;\n'
            '  validate:*) echo "alternate build has no $3" >&2; exit 2 ;;\n'
            "  child:*) touch timed-child; exit 17 ;;\n"
            "esac\n"
        )
        alternate.chmod(0o755)
        yes = self.ab("validate", "--arms", "branch-local@./alternate")
        self.assertEqual(yes.returncode, 0, yes.stderr)
        self.assertEqual(yes.stdout.strip(), "ab validate/1 serial")

        run = self.ab(
            "run",
            str(self.rows),
            "--threads",
            "2",
            "--rounds",
            "1",
            "--arms",
            "branch-local@./alternate,mibz2@./alternate",
            "wikidata.bz2",
        )
        self.assertEqual(run.returncode, 2, run.stderr)
        self.assertIn("alternate build has no mibz2", run.stderr)
        self.assertFalse(self.rows.exists())
        self.assertFalse((self.work / "timed-child").exists())

    def test_an_old_executable_with_a_successful_usage_exit_cannot_validate(self):
        old = self.work / "old"
        old.write_text('#!/bin/sh\necho "usage: ab run ..." >&2\n')
        old.chmod(0o755)
        run = self.ab("validate", "--arms", "mibz2@./old")
        self.assertEqual(run.returncode, 2)
        self.assertIn("did not accept the arm", run.stderr)

    def test_supported_child_keeps_success_and_decoder_failure_as_evidence(self):
        corpus = self.work / "input.bz2"
        payload = b"known contents" * 128
        corpus.write_bytes(bz2.compress(payload))
        good = self.ab("child", "mibz2", "1", corpus)
        self.assertEqual(good.returncode, 0, good.stderr)
        self.assertEqual(json.loads(good.stdout)["out"], len(payload))

        corpus.write_bytes(b"bad input")
        bad = self.ab("child", "mibz2", "1", corpus)
        self.assertEqual(bad.returncode, 0, bad.stderr)
        self.assertTrue(json.loads(bad.stdout)["err"])


class Admission(unittest.TestCase):
    def test_prospective_ab_recipes_cannot_omit_the_validation_entry(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)

            def git(*args):
                return subprocess.check_output(["git", *args], cwd=root, text=True).strip()

            git("init", "-q")
            git("config", "user.name", "Test")
            git("config", "user.email", "test@example.com")
            (root / "Justfile").write_text(
                'bench-direct:\n    "$AB" run runs.jsonl --arms "$arms"\n'
                "bench-other:\n    python3 bench/other.py\n"
            )
            coop = root / "bench" / "cooperative"
            coop.mkdir(parents=True)
            (coop / "bench-coop.json").write_text('{"measure": {"arms": ["mibz2", "pbz2"]}}')
            git("add", ".")
            git("commit", "-qm", "frozen registrations")
            legacy = git("rev-parse", "HEAD")
            (root / "bench" / "ab_recipe_ci.py").touch()
            git("add", ".")
            git("commit", "-qm", "compiled validation")
            pin = git("rev-parse", "HEAD")
            with (root / "Justfile").open("a") as justfile:
                justfile.write('bench-new:\n    "$AB" run rows.jsonl --arms "$arms"\n')
            (coop / "bench-coop.json").write_text(
                '{"measure": {"arms": ["mibz2", "mibz2-dp-stream"]}}'
            )
            git("add", ".")
            git("commit", "-qm", "new and changed A/B plans")
            changed = git("rev-parse", "HEAD")

            def problem(ref, recipe):
                return ab_recipe_ci.refusal(
                    root, ref, recipe, (), lambda: self.fail("no validator declared")
                )

            with mock.patch.object(ab_recipe_ci, "LEGACY_RECIPES", legacy):
                for recipe in ("bench-direct", "bench-coop"):
                    self.assertIsNone(problem(legacy, recipe))
                    self.assertIsNone(problem(pin, recipe))
                for recipe in ("bench-new", "bench-coop"):
                    self.assertIn(f"needs validate-{recipe}", problem(changed, recipe))
                self.assertIsNone(problem(changed, "bench-other"))

    def test_gate_requires_success_at_the_recipe_pin_and_keeps_legacy_pins(self):
        with tempfile.TemporaryDirectory() as tmp:

            def git(*args):
                return subprocess.check_output(["git", *args], cwd=tmp, text=True).strip()

            git("init", "-q")
            git("config", "user.name", "Test")
            git("config", "user.email", "test@example.com")
            git("commit", "-qm", "legacy", "--allow-empty")
            legacy = git("rev-parse", "HEAD")
            Path(tmp, "Justfile").write_text("validate-bench-example:\n    echo dry\n")
            git("add", "Justfile")
            git("commit", "-qm", "dry run")
            pin = git("rev-parse", "HEAD")

            def problem(*checks, ref=pin, args=()):
                return ab_recipe_ci.refusal(
                    tmp, ref, "bench-example", args, lambda: {"check_runs": checks}
                )

            check = {
                "id": 1,
                "name": ab_recipe_ci.CHECK,
                "head_sha": pin,
                "app": {"slug": "github-actions"},
                "status": "completed",
                "conclusion": "success",
            }
            self.assertIsNone(problem(ref=legacy))
            self.assertIsNone(problem(check))
            self.assertIn("must succeed", problem())
            self.assertIn("must succeed", problem(dict(check, head_sha=legacy)))
            self.assertIn("must succeed", problem(dict(check, conclusion="skipped")))
            self.assertIn("must succeed", problem(check, dict(check, id=2, conclusion="failure")))
            self.assertIn("outside the validated", problem(check, args=("other-plan",)))

    def test_signal_checks_the_queue_rows_the_runner_will_take_at_the_signalled_pin(self):
        """A release's rows merge after its tag commit: the tag commit cannot be the ready pin."""
        with tempfile.TemporaryDirectory() as tmp:

            def git(*args):
                return subprocess.check_output(["git", *args], cwd=tmp, text=True).strip()

            git("init", "-q")
            git("config", "user.name", "Test")
            git("config", "user.email", "test@example.com")
            Path(tmp, "Justfile").write_text("validate-bench-example OLD NEW:\n    echo dry\n")
            queue = Path(tmp, "bench", "workstation-queue.txt")
            queue.parent.mkdir()
            queue.write_text("bench-example    master    args=v1,v0    expect=1m\n")
            git("add", "-A")
            git("commit", "-qm", "tag commit, previous release rows")
            tag_commit = git("rev-parse", "HEAD")
            queue.write_text("bench-example    master    args=v2,v1    expect=1m\n")
            git("commit", "-qam", "queue: the next release rows")
            rows_commit = git("rev-parse", "HEAD")

            def check(pin):
                return {
                    "id": 1,
                    "name": ab_recipe_ci.CHECK,
                    "head_sha": pin,
                    "app": {"slug": "github-actions"},
                    "status": "completed",
                    "conclusion": "success",
                }

            def problem(pin):
                return ab_recipe_ci.signal_refusal(
                    tmp, pin, "bench-example", lambda: {"check_runs": [check(pin)]}
                )

            self.assertIn("queue-row merge", problem(tag_commit))
            self.assertIsNone(problem(rows_commit))


if __name__ == "__main__":
    unittest.main()
