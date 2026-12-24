#!/usr/bin/env python3
"""Tests for the before/after `git status` identity guard in `bench/await-submit.sh`
and `bench/run-queue.sh`."""

from __future__ import annotations

import os
import shutil
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent


def git(cwd: Path, *args: str) -> str:
    return subprocess.check_output(["git", *args], cwd=cwd, text=True).strip()


def make_exec(path: Path, body: str) -> None:
    path.write_text(body, encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IXUSR)


class DirtyCheckoutGuardTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="dirty-guard-"))
        self.origin = self.tmp / "origin.git"
        self.dev = self.tmp / "dev"
        self.ws = self.tmp / "ws"
        self.state = self.tmp / "state"
        self.bin = self.tmp / "bin"
        self.bin.mkdir()
        self.state.mkdir()

        subprocess.check_call(
            ["git", "init", "--bare", "-b", "master", str(self.origin)], stdout=subprocess.DEVNULL
        )
        subprocess.check_call(
            ["git", "clone", str(self.origin), str(self.dev)], stderr=subprocess.DEVNULL
        )
        git(self.dev, "config", "user.name", "Test")
        git(self.dev, "config", "user.email", "test@example.com")

        (self.dev / "bench").mkdir()
        (self.dev / "research").mkdir()
        (self.dev / "research" / "Cargo.lock").write_text("version = 4\n", encoding="utf-8")
        for f in ("run-queue.sh", "await-submit.sh", "receipt.sh"):
            shutil.copy2(HERE / f, self.dev / "bench" / f)
        (self.dev / "bench" / "workstation-queue.txt").write_text(
            "# repo: example/mibz2\n"
            "# receipts: none\n"
            "bench-clean master expect=1m clean recipe\n"
            "bench-mod master expect=1m modifies tracked lockfile\n"
            "bench-untracked master expect=1m creates untracked file\n",
            encoding="utf-8",
        )
        git(self.dev, "add", ".")
        git(self.dev, "commit", "-m", "init")
        git(self.dev, "push", "-u", "origin", "master")
        self.pin = git(self.dev, "rev-parse", "HEAD")
        for r in ("bench-clean", "bench-mod", "bench-untracked"):
            git(self.dev, "tag", f"ready/{r}", self.pin)
        git(self.dev, "push", "origin", "--tags")

        subprocess.check_call(
            ["git", "clone", str(self.origin), str(self.ws)], stderr=subprocess.DEVNULL
        )
        git(self.ws, "remote", "set-head", "origin", "master")

        make_exec(
            self.bin / "just",
            """#!/usr/bin/env bash
set -euo pipefail
recipe="${2:-}"
case "$recipe" in
  bench-clean) exit 0 ;;
  bench-mod) printf 'version = 4\\n# rewritten\\n' > research/Cargo.lock; exit 0 ;;
  bench-untracked) printf 'stray\\n' > research/stray.txt; exit 0 ;;
  *) echo "unexpected just args: $*" >&2; exit 2 ;;
esac
""",
        )

    def tearDown(self) -> None:
        shutil.rmtree(self.tmp, ignore_errors=True)

    def run_waiter(self, recipe: str) -> subprocess.CompletedProcess[str]:
        env = os.environ.copy()
        env["PATH"] = f"{self.bin}:{env['PATH']}"
        env["XDG_STATE_HOME"] = str(self.state)
        env["XDG_CONFIG_HOME"] = str(self.tmp / "cfg")
        return subprocess.run(
            [
                "bash",
                str(self.ws / "bench" / "await-submit.sh"),
                recipe,
                "master",
                "--no-suspend",
                "--hours",
                "0",
            ],
            cwd=self.ws,
            env=env,
            text=True,
            capture_output=True,
        )

    def test_clean_recipe_passes_status_guard(self) -> None:
        res = self.run_waiter("bench-clean")
        self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
        self.assertIn("RUN DONE: just submit bench-clean exited 0", res.stdout + res.stderr)
        self.assertEqual(git(self.ws, "status", "--porcelain"), "")

    def test_tracked_modification_fails_status_guard(self) -> None:
        res = self.run_waiter("bench-mod")
        self.assertEqual(res.returncode, 1, res.stdout + res.stderr)
        combined = res.stdout + res.stderr
        self.assertIn("DIRTY: recipe bench-mod changed git status", combined)
        self.assertIn("research/Cargo.lock", combined)
        self.assertIn("RUN FAILED: recipe bench-mod changed git status", combined)

    def test_untracked_file_fails_status_guard(self) -> None:
        res = self.run_waiter("bench-untracked")
        self.assertEqual(res.returncode, 1, res.stdout + res.stderr)
        combined = res.stdout + res.stderr
        self.assertIn("DIRTY: recipe bench-untracked changed git status", combined)
        self.assertIn("research/stray.txt", combined)
        self.assertIn("RUN FAILED: recipe bench-untracked changed git status", combined)

    def test_run_queue_refuses_further_runs_after_dirty_recipe(self) -> None:
        (self.dev / "bench" / "workstation-queue.txt").write_text(
            "# repo: example/mibz2\n"
            "# receipts: none\n"
            "bench-mod master expect=1m modifies tracked lockfile\n"
            "bench-clean master expect=1m should not run after dirty\n",
            encoding="utf-8",
        )
        git(self.dev, "add", "bench/workstation-queue.txt")
        git(self.dev, "commit", "-m", "reorder queue")
        git(self.dev, "push", "origin", "master")
        pin = git(self.dev, "rev-parse", "HEAD")
        for r in ("bench-mod", "bench-clean"):
            git(self.dev, "tag", "-f", f"ready/{r}", pin)
        git(self.dev, "push", "-f", "origin", "--tags")

        env = os.environ.copy()
        env["PATH"] = f"{self.bin}:{env['PATH']}"
        env["XDG_STATE_HOME"] = str(self.state)
        env["XDG_CONFIG_HOME"] = str(self.tmp / "cfg")
        res = subprocess.run(
            ["bash", str(self.ws / "bench" / "run-queue.sh"), "--no-suspend"],
            cwd=self.ws,
            env=env,
            text=True,
            capture_output=True,
        )
        combined = res.stdout + res.stderr
        self.assertEqual(res.returncode, 1, combined)
        self.assertIn("DIRTY: recipe bench-mod changed git status", combined)
        self.assertIn("refusing further runs in this checkout", combined)
        self.assertNotIn("RUN DONE: just submit bench-clean", combined)


if __name__ == "__main__":
    unittest.main()
