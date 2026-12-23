#!/usr/bin/env python3
"""Untimed check of the real one-core wrapper and its unchanged driver.

Only git/just stand-ins run. This checks the frozen contrast, execution ordering,
failure propagation and driver identity; it does not build or time a decoder.
"""

import hashlib
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
CANDIDATE = "d33787e138426cb441db6975f54b2eccca02e89a"
BASELINE = "b65b2aa54488f072cf005b8fe62461c32e6ef083"
# Original 2026-11-10 pin (#366; #361 closed 2026-11-18):
#   6167171b7889706226340adc0beba89bfbf5e933af944d7f68e49d97bc7bfa07
# Updated in #2925 after auditing the exact diff against master: only tag fetching
# (adding py-*), selector delegation (`bench/release_scaling.py select`), resolved
# commit logging (`release commits:`), and arm label normalization changed; the
# build, held-spinner, paired timing, summary, record and bundle steps are identical.
#
# Updated for the release-comparison harness generations (the 0.5.29 History runs): the
# diff against the pin above is exactly the driver selection. `bench/legacy_ab.py plan`
# runs before the comparison; it keeps the newer `ab` driving `mibz2,mibz2@$OLDAB` (the
# arms of this contrast, both commits being before `ab validate/1`) after an untimed probe
# run, and the held-spinner test reads the driving `ab`. The build, paired timing,
# summary, record and bundle steps and the lbzip2 arm are identical.
#
# Updated for bench 3.10.0 (release-settle-and-chain, #3631): the diff against the pin above
# is exactly the settle, read from bench/settle_policy.json (pinned family) and passed only
# to a driving `ab` with the windowed busy gate; an older driver gets no argument and keeps
# its own 2 s. While the policy says 2 the run is unchanged. Everything else is identical.
DRIVER_SHA256 = "c39f3d1006e79b3536785c6e345eb323b83d18c83a9cbbd5ef469b1e4f8db2a2"


def recipe(name):
    lines = (ROOT / ".just" / "bench.just").read_text().splitlines()
    start = next(
        i
        for i, line in enumerate(lines)
        if line.startswith(name + ":") or line.startswith(name + " ")
    )
    end = start + 1
    while end < len(lines) and (lines[end].startswith("    ") or not lines[end]):
        end += 1
    return "\n".join(lines[start:end]).rstrip() + "\n"


class OnecoreRecipe(unittest.TestCase):
    def test_real_just_dry_run(self):
        just = shutil.which("just")
        if just is None:
            if os.environ.get("ONECORE_REQUIRE_JUST") == "1":
                self.fail("just is required for the CI recipe dry run")
            self.skipTest("just unavailable locally; required in CI")
        result = subprocess.run(
            [
                just,
                "--justfile",
                str(ROOT / ".just" / "bench.just"),
                "--dry-run",
                "bench-onecore-inline-i9",
            ],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=True,
        )
        commands = [
            shlex.split(line)
            for line in (result.stdout + result.stderr).splitlines()
            if line.strip()
        ]
        self.assertEqual(
            commands,
            [
                ["git", "fetch", "-q", "origin", "perf/onecore-walk-inline"],
                ["just", "bench-release-scaling", CANDIDATE, BASELINE, "10", "1"],
            ],
        )

    def test_driver_is_frozen(self):
        driver = recipe("bench-release-scaling")
        self.assertEqual(hashlib.sha256(driver.encode()).hexdigest(), DRIVER_SHA256)
        self.assertIn('legacy_ab.py plan "$NEWAB" "$OLDAB" mibz2', driver)
        self.assertIn('--arms "$ARMS,lbzip2"', driver)
        self.assertIn('--threads "$threads" --rounds {{ROUNDS}} --spread "${hold[@]}"', driver)
        self.assertIn('summary "$W/runs.jsonl" --ref mibz2', driver)
        self.assertIn('bash bench/bundle.sh "$O"', driver)

    def test_selector_preserves_explicit_commits(self):
        result = subprocess.run(
            [
                "python3",
                str(ROOT / "bench" / "release_scaling.py"),
                "select",
                "--new",
                CANDIDATE,
                "--old",
                BASELINE,
            ],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=True,
        )
        self.assertEqual(result.stdout, f"{CANDIDATE}\t{BASELINE}\t{CANDIDATE}\t{BASELINE}\n")

    def drive(self, fetch_exit=0):
        body = (
            "\n".join(
                line[4:]
                for line in recipe("bench-onecore-inline-i9").splitlines()
                if line.startswith("    ")
            )
            + "\n"
        )
        with tempfile.TemporaryDirectory(prefix="onecore-wrapper-") as temp:
            tmp = Path(temp)
            script = tmp / "recipe.sh"
            script.write_text("set -eu\n" + body)
            stub = (
                "#!/usr/bin/env python3\n"
                "import json,os,sys\n"
                'with open(os.environ["CAPTURE"], "a") as f:\n'
                '    f.write(json.dumps([os.path.basename(sys.argv[0])] + sys.argv[1:]) + "\\n")\n'
                'sys.exit(int(os.environ["FETCH_EXIT"]) if os.path.basename(sys.argv[0]) == "git" else 0)\n'
            )
            for name in ("git", "just"):
                (tmp / name).write_text(stub)
                (tmp / name).chmod(0o755)
            env = dict(
                os.environ,
                PATH=str(tmp) + os.pathsep + os.environ["PATH"],
                CAPTURE=str(tmp / "calls"),
                FETCH_EXIT=str(fetch_exit),
            )
            subprocess.run(["bash", "-n", str(script)], check=True)
            result = subprocess.run(["bash", str(script)], env=env, check=False)
            calls = [json.loads(line) for line in (tmp / "calls").read_text().splitlines()]
            return result.returncode, calls

    def test_exact_contrast_and_grid(self):
        code, calls = self.drive()
        self.assertEqual(code, 0)
        self.assertEqual(
            calls,
            [
                ["git", "fetch", "-q", "origin", "perf/onecore-walk-inline"],
                ["just", "bench-release-scaling", CANDIDATE, BASELINE, "10", "1"],
            ],
        )

    def test_failed_fetch_never_starts_measurement(self):
        code, calls = self.drive(fetch_exit=17)
        self.assertEqual(code, 17)
        self.assertEqual(calls, [["git", "fetch", "-q", "origin", "perf/onecore-walk-inline"]])


if __name__ == "__main__":
    unittest.main()
