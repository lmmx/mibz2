#!/usr/bin/env python3
"""Exercise the compiled harness without starting a benchmark grid."""

import bz2
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

AB = Path(sys.argv.pop(1)).resolve()


class Validation(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.work = Path(tmp.name)
        self.rows = self.work / "runs.jsonl"

    def ab(self, *args):
        return subprocess.run(
            [AB, *args], cwd=self.work, capture_output=True, text=True, timeout=5
        )

    def test_recalibration_rejects_missing_oce_and_dp_before_any_row(self):
        # The failed 0.5.29 recipe used these names with a build that lacked
        # the eager occupancy and dispatch routes. A valid arm comes first.
        for name in ("mibz2-oce-6-24", "mibz2-dp-pool-from-10", "mibz2-dp-stream"):
            with self.subTest(name=name):
                arms = f"mibz2-occ-6-24,{name}"
                call = ("run", str(self.rows), "--arms", arms, "--threads", "6",
                        "--rounds", "1", "wikidata.bz2")
                for args in (call, ("validate", *call), ("child", name, "6", "wikidata.bz2")):
                    result = self.ab(*args)
                    self.assertEqual(result.returncode, 2, result.stderr)
                    self.assertIn(name, result.stderr)
                    self.assertEqual(result.stdout, "")
                    self.assertFalse(self.rows.exists())

    def test_validate_accepts_a_plan_without_a_corpus_or_output(self):
        run = self.ab("validate", "run", str(self.rows), "--arms",
                      "mibz2-occ-6-24,mibz2-pipe3-small,libbzip2",
                      "--threads", "6,8", "absent.bz2")
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertFalse(self.rows.exists())
        listed = self.ab("validate", "--arms", "mibz2,libbzip2")
        self.assertEqual(listed.stdout.splitlines(), [
            "ab validate/1 parallel", "ab validate/1 serial",
        ])

    def test_invalid_occupancy_and_empty_arm_are_rejected(self):
        for arm in ("mibz2-occ-0-24", "mibz2-occ-6-0", "mibz2-occ-6", "mibz2,"):
            with self.subTest(arm=arm):
                result = self.ab("validate", "--arms", arm)
                self.assertEqual(result.returncode, 2, result.stderr)
                self.assertEqual(result.stdout, "")

    def test_alternate_build_validates_every_arm_before_any_child(self):
        alternate = self.work / "alternate"
        alternate.write_text(
            '#!/bin/sh\n'
            'case "$1:$3" in\n'
            '  validate:branch-local) echo "ab validate/1 serial" ;;\n'
            '  validate:*) echo "alternate build has no $3" >&2; exit 2 ;;\n'
            '  child:*) touch timed-child; exit 17 ;;\n'
            'esac\n'
        )
        alternate.chmod(0o755)
        yes = self.ab("validate", "--arms", "branch-local@./alternate")
        self.assertEqual(yes.returncode, 0, yes.stderr)
        self.assertEqual(yes.stdout.strip(), "ab validate/1 serial")

        run = self.ab("run", str(self.rows), "--threads", "2", "--rounds", "1",
                      "--arms", "branch-local@./alternate,mibz2@./alternate", "wikidata.bz2")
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


if __name__ == "__main__":
    unittest.main()
