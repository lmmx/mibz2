"""The console-logger restoration that recipes use, and the defect that hung a finished run.

A recipe saves its descriptors (exec 3>&1 4>&2), sends both streams through tee
(exec > >(tee -a console.log) 2>&1; logger=$!), and in its EXIT trap restores them and waits
for tee before bundling. The restoration must be `exec 1>&3 2>&4`. On 1 December 2026
bench-low-thread-open-i9 (frozen at d73352924abc) had `exec 1>&3 4>&2`: stdout was restored
but stderr still pointed at tee's pipe (and fd 4 was made a second copy of it), so tee never
saw end-of-file and `wait "$logger"` blocked after the STOP outcome had been written, until
the owner ended the logger by hand and the bundle archived. Its evidence and verdict stand; the
recipe is frozen on its parked branch and is not edited here.

Covered: a small fake benchmark with the defective line still blocks (bounded by a timeout),
the corrected line closes both pipe writers, finishes and keeps its outcome; and every recipe
and bench script on this checkout that saves 3>&1 4>&2 restores 2>&4, so the defect cannot be
copied into a new recipe unnoticed.

    python3 bench/test_tee_restore.py
"""

import re
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

FAKE_RECIPE = r"""#!/usr/bin/env bash
set -euo pipefail
out=$1
exec 3>&1 4>&2
exec > >(tee -a "$out/console.log") 2>&1
logger=$!
finish() {
  rc=$?
  [[ -s "$out/outcome.txt" ]] || echo "INCOMPLETE (exit $rc)" > "$out/outcome.txt"
  RESTORE
  wait "$logger" || rc=1
  echo archived > "$out/bundled"
  exit "$rc"
}
trap finish EXIT
echo "measuring"
echo "a warning on stderr" >&2
echo "STOP: rule 2 slower beyond noise" > "$out/outcome.txt"
"""


def run(restore, timeout=10):
    with tempfile.TemporaryDirectory() as d:
        script = Path(d) / "recipe.sh"
        script.write_text(FAKE_RECIPE.replace("RESTORE", restore))
        try:
            p = subprocess.run(
                ["bash", str(script), d], capture_output=True, text=True, timeout=timeout
            )
            rc = p.returncode
        except subprocess.TimeoutExpired:
            rc = None
        out = Path(d)
        return (
            rc,
            (out / "outcome.txt").read_text() if (out / "outcome.txt").exists() else "",
            (out / "bundled").exists(),
            (out / "console.log").read_text() if (out / "console.log").exists() else "",
        )


class TeeRestore(unittest.TestCase):
    def test_the_defective_restoration_blocks_after_the_outcome(self):
        rc, outcome, bundled, _ = run("exec 1>&3 4>&2", timeout=5)
        self.assertIsNone(rc, "the old redirection should leave wait blocked on tee")
        self.assertIn("STOP", outcome)  # the measurement finished; only finalisation hung
        self.assertFalse(bundled)

    def test_the_corrected_restoration_closes_both_writers_and_bundles(self):
        rc, outcome, bundled, console = run("exec 1>&3 2>&4")
        self.assertEqual(rc, 0)
        self.assertIn("STOP", outcome)
        self.assertTrue(bundled)
        self.assertIn("measuring", console)
        self.assertIn("a warning on stderr", console)

    def test_no_recipe_restores_stdout_without_stderr(self):
        files = sorted((ROOT / ".just").glob("*.just")) + sorted((ROOT / "bench").rglob("*.sh"))
        bad = []
        for f in files:
            text = f.read_text(errors="replace")
            if not re.search(r"exec 3>&1 4>&2", text):
                continue
            for n, line in enumerate(text.splitlines(), 1):
                if re.search(r"\bexec 1>&3\b", line) and "2>&4" not in line:
                    bad.append(f"{f.relative_to(ROOT)}:{n}: {line.strip()}")
        self.assertEqual(bad, [], "restore stderr with `exec 1>&3 2>&4` before waiting for tee")


if __name__ == "__main__":
    unittest.main()
