#!/usr/bin/env python3
"""The exploratory lane through the real waiter (bench/await-submit.sh) and queue runner
(bench/run-queue.sh): admission by bench/exploratory.py instead of the production checks, a
checkout reset to the pin before and after, and no change for a recipe in the production lane.

Hermetic: a scratch origin, a stub `just`, no receipts (`# receipts: none`), no network.

    python3 bench/test_exploratory_lane.py
"""

from __future__ import annotations

import os
import shutil
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
RECIPE = "bench-probe"
PLAIN = "bench-plain"
JUSTFILE = f"{RECIPE}:\n    echo run\n\nvalidate-{RECIPE}:\n    echo v\n\n{PLAIN}:\n    echo run\n"


def git(cwd: Path, *args: str) -> str:
    return subprocess.check_output(
        ["git", *args], cwd=cwd, text=True, stderr=subprocess.DEVNULL
    ).strip()


def make_exec(path: Path, body: str) -> None:
    path.write_text(body, encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IXUSR)


class Lane(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = Path(tempfile.mkdtemp(prefix="exploratory-lane-"))
        self.origin, self.dev, self.ws = self.tmp / "origin.git", self.tmp / "dev", self.tmp / "ws"
        self.state, self.bin, self.log = self.tmp / "state", self.tmp / "bin", self.tmp / "just.log"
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
        (self.dev / "src").mkdir()
        (self.dev / "src" / "lib.rs").write_text("pub fn f() {}\n")
        (self.dev / "Cargo.toml").write_text("[package]\n")
        (self.dev / "bench").mkdir()
        for f in ("run-queue.sh", "await-submit.sh", "receipt.sh", "exploratory.py"):
            shutil.copy2(HERE / f, self.dev / "bench" / f)
        (self.dev / "Justfile").write_text(JUSTFILE)
        (self.dev / ".gitignore").write_text("corpora/\njunk/\ntarget/\n")
        self.queue(pin="-")
        git(self.dev, "add", ".")
        git(self.dev, "commit", "-m", "init")
        git(self.dev, "push", "-u", "origin", "master")
        self.master = git(self.dev, "rev-parse", "HEAD")

        make_exec(
            self.bin / "just",
            """#!/usr/bin/env bash
# a stub `just submit RECIPE`: records the tree the recipe was given, and may leave files behind
{
  echo "args: $*"
  echo "head: $(git rev-parse HEAD)"
  echo "status: [$(git status --porcelain | tr '\\n' ';')]"
  echo "stray-present: $([[ -e stray.txt ]] && echo yes || echo no)"
  echo "corpora-present: $([[ -e corpora/wikidata.bz2 ]] && echo yes || echo no)"
} >> "$STUB_LOG"
[[ "${2:-}" == bench-probe || "${2:-}" == bench-plain ]] || exit 2
[[ " ${STUB_LEAVE:-bench-probe} " == *" $2 "* ]] && printf 'left behind\\n' > new-output.txt
exit "${STUB_EXIT:-0}"
""",
        )

    def tearDown(self) -> None:
        shutil.rmtree(self.tmp, ignore_errors=True)

    # ---- fixtures

    receipts = "none"

    def queue(self, pin: str, lane: str = "lane=exploratory", branch: str = "exp/probe") -> None:
        cols = f"expect=1m pin={pin} claim=probe-queue {lane}".strip()
        (self.dev / "bench" / "workstation-queue.txt").write_text(
            f"# repo: example/mibz2\n# receipts: {self.receipts}\n"
            f"{RECIPE} {branch} {cols} an exploratory probe\n"
            f"{PLAIN} master expect=1m a production recipe\n",
            encoding="utf-8",
        )

    def candidate(self, **files: str) -> str:
        """Push exp/probe with these files (`__` is a path separator); return its head."""
        git(self.dev, "checkout", "-q", "-B", "exp/probe", self.master)
        for path, text in files.items():
            target = self.dev / path.replace("__", "/")
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text)
        (self.dev / "bench" / "probe.py").write_text("print('probe')\n")
        git(self.dev, "add", "-A")
        git(self.dev, "commit", "-qm", "candidate")
        pin = git(self.dev, "rev-parse", "HEAD")
        git(self.dev, "push", "-qf", "origin", "exp/probe")
        git(self.dev, "checkout", "-q", "master")
        return pin

    def publish_queue(self, pin: str, **kw: str) -> None:
        """The queue row lands on master (a queue-only commit), as it does in production."""
        self.queue(pin, **kw)
        git(self.dev, "add", "bench/workstation-queue.txt")
        git(self.dev, "commit", "-qm", "queue row")
        git(self.dev, "push", "-q", "origin", "master")

    def signal(self, pin: str, *, attested: bool = True, recipe: str = RECIPE) -> None:
        git(self.dev, "push", "-qf", "origin", f"{pin}:refs/tags/ready/{recipe}")
        if attested:
            git(self.dev, "push", "-qf", "origin", f"{pin}:refs/tags/exploratory-ok/{recipe}/{pin}")

    def checkout(self) -> None:
        subprocess.check_call(
            ["git", "clone", str(self.origin), str(self.ws)], stderr=subprocess.DEVNULL
        )
        git(self.ws, "remote", "set-head", "origin", "master")

    def dirty(self) -> None:
        """What the previous run, or the maintainer, left in the workstation's checkout."""
        (self.ws / "stray.txt").write_text("stray\n")
        (self.ws / "Cargo.toml").write_text("[package]\nedited = true\n")
        (self.ws / "junk").mkdir()
        (self.ws / "junk" / "out.dat").write_text("ignored build output\n")
        (self.ws / "corpora").mkdir()
        (self.ws / "corpora" / "wikidata.bz2").write_text("corpus\n")

    def env(self, **extra: str) -> dict[str, str]:
        env = os.environ.copy()
        env.update(
            PATH=f"{self.bin}:{env['PATH']}",
            XDG_STATE_HOME=str(self.state),
            XDG_CONFIG_HOME=str(self.tmp / "cfg"),
            STUB_LOG=str(self.log),
            GIT_AUTHOR_NAME="t",
            GIT_AUTHOR_EMAIL="t@example.invalid",
            GIT_COMMITTER_NAME="t",
            GIT_COMMITTER_EMAIL="t@example.invalid",
        )
        env.update(extra)
        return env

    def waiter(self, recipe: str, branch: str, **env: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [
                "bash",
                str(self.ws / "bench" / "await-submit.sh"),
                recipe,
                branch,
                "--no-suspend",
                "--hours",
                "0",
            ],
            cwd=self.ws,
            env=self.env(**env),
            text=True,
            capture_output=True,
        )

    def runner(self, **env: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            ["bash", str(self.ws / "bench" / "run-queue.sh"), "--no-suspend"],
            cwd=self.ws,
            env=self.env(**env),
            text=True,
            capture_output=True,
        )

    def ran(self) -> str:
        return self.log.read_text() if self.log.exists() else ""

    def prepared(self, dirty: bool = True, **files: str) -> str:
        pin = self.candidate(**files)
        self.publish_queue(pin)
        self.checkout()
        if dirty:
            self.dirty()
        self.signal(pin)
        return pin

    # ---- the lane

    def test_a_dirty_checkout_is_reset_to_the_pin_and_the_run_goes_ahead(self) -> None:
        pin = self.prepared()
        res = self.waiter(RECIPE, "exp/probe")
        out = res.stdout + res.stderr
        self.assertEqual(res.returncode, 0, out)
        self.assertIn("lane: exploratory", out)
        ran = self.ran()
        self.assertIn(f"args: submit {RECIPE}", ran)
        self.assertIn(f"head: {pin}", ran)  # the recipe saw the pin, not what was there
        self.assertIn("status: []", ran)  # ... as a clean checkout
        self.assertIn("stray-present: no", ran)
        self.assertIn("corpora-present: yes", ran)  # data inputs are not cleaned

    def test_what_the_run_leaves_behind_is_discarded_and_is_not_a_failure(self) -> None:
        pin = self.prepared()
        res = self.waiter(RECIPE, "exp/probe")
        out = res.stdout + res.stderr
        self.assertEqual(res.returncode, 0, out)  # production's guard would fail this run
        self.assertNotIn("DIRTY:", out)
        self.assertIn("the exploratory reset discards it", out)
        self.assertFalse((self.ws / "new-output.txt").exists())
        self.assertEqual(git(self.ws, "status", "--porcelain"), "")
        self.assertEqual(git(self.ws, "rev-parse", "HEAD"), pin)
        self.assertTrue((self.ws / "corpora" / "wikidata.bz2").exists())
        self.assertFalse((self.ws / "junk").exists())

    def test_a_failed_exploratory_run_leaves_a_clean_checkout_too(self) -> None:
        pin = self.prepared()
        res = self.waiter(RECIPE, "exp/probe", STUB_EXIT="3")
        self.assertEqual(res.returncode, 1, res.stdout + res.stderr)
        self.assertEqual(git(self.ws, "status", "--porcelain"), "")
        self.assertEqual(git(self.ws, "rev-parse", "HEAD"), pin)

    def test_a_diff_touching_src_or_cargo_is_refused_and_consumes_nothing(self) -> None:
        for name, files in {
            "src": {"src__lib.rs": "changed\n"},
            "cargo": {"Cargo.toml": "[package]\nx=1\n"},
        }.items():
            with self.subTest(name):
                shutil.rmtree(self.ws, ignore_errors=True)
                self.log.unlink(missing_ok=True)
                self.prepared(**files)
                head = git(self.ws, "rev-parse", "HEAD")
                res = self.waiter(RECIPE, "exp/probe")
                out = res.stdout + res.stderr
                self.assertEqual(res.returncode, 5, out)
                self.assertIn("exploratory admission failed", out)
                self.assertIn("production lane", out)
                self.assertEqual(self.ran(), "")
                self.assertTrue(
                    (self.ws / "stray.txt").exists(), "a refusal must not touch the checkout"
                )
                self.assertEqual(git(self.ws, "rev-parse", "HEAD"), head)

    def test_without_the_fast_checks_tag_nothing_runs(self) -> None:
        pin = self.candidate()
        self.publish_queue(pin)
        self.checkout()
        self.dirty()
        self.signal(pin, attested=False)
        res = self.waiter(RECIPE, "exp/probe")
        self.assertEqual(res.returncode, 5, res.stdout + res.stderr)
        self.assertIn("the fast check has not passed", res.stdout + res.stderr)
        self.assertEqual(self.ran(), "")
        self.assertTrue((self.ws / "stray.txt").exists())

    def test_the_tag_must_name_the_pin_itself(self) -> None:
        pin = self.candidate()
        self.publish_queue(pin)
        self.checkout()
        self.signal(pin, attested=False)
        git(
            self.dev,
            "push",
            "-qf",
            "origin",
            f"{self.master}:refs/tags/exploratory-ok/{RECIPE}/{pin}",
        )
        res = self.waiter(RECIPE, "exp/probe")
        self.assertEqual(res.returncode, 5, res.stdout + res.stderr)
        self.assertEqual(self.ran(), "")

    def test_a_pin_off_its_branch_is_still_refused(self) -> None:
        pin = self.candidate()
        self.publish_queue(pin)
        git(self.dev, "checkout", "-q", "-b", "elsewhere", self.master)
        (self.dev / "bench" / "elsewhere.py").write_text("print('not on the branch')\n")
        git(self.dev, "add", "-A")
        git(self.dev, "commit", "-qm", "a commit the row's branch does not carry")
        off = git(self.dev, "rev-parse", "HEAD")
        git(self.dev, "push", "-q", "origin", "elsewhere")
        git(self.dev, "checkout", "-q", "master")
        self.checkout()
        self.signal(off)
        res = self.waiter(RECIPE, "exp/probe")
        self.assertEqual(res.returncode, 5, res.stdout + res.stderr)
        self.assertEqual(self.ran(), "")

    def test_a_hold_still_stops_it(self) -> None:
        pin = self.prepared()
        git(self.dev, "push", "-q", "origin", f"{pin}:refs/tags/hold/{RECIPE}")
        res = self.waiter(RECIPE, "exp/probe")
        self.assertEqual(res.returncode, 3, res.stdout + res.stderr)
        self.assertEqual(self.ran(), "")

    def test_a_default_branch_that_cannot_judge_lane_rows_refuses_them(self) -> None:
        pin = self.candidate()
        self.publish_queue(pin)
        git(self.dev, "rm", "-q", "bench/exploratory.py")
        git(self.dev, "commit", "-qm", "an older runner")
        git(self.dev, "push", "-q", "origin", "master")
        self.checkout()
        self.signal(pin)
        res = self.waiter(RECIPE, "exp/probe")
        self.assertEqual(res.returncode, 5, res.stdout + res.stderr)
        self.assertIn("no bench/exploratory.py", res.stdout + res.stderr)
        self.assertEqual(self.ran(), "")

    def test_mixed_lanes_for_one_recipe_are_refused(self) -> None:
        pin = self.candidate()
        self.publish_queue(pin)
        with (self.dev / "bench" / "workstation-queue.txt").open("a") as q:
            q.write(f"{RECIPE} exp/probe expect=1m plain row of the same recipe\n")
        git(self.dev, "commit", "-qam", "second row")
        git(self.dev, "push", "-q", "origin", "master")
        self.checkout()
        self.signal(pin)
        res = self.waiter(RECIPE, "exp/probe")
        self.assertEqual(res.returncode, 5, res.stdout + res.stderr)
        self.assertIn("more than one lane", res.stdout + res.stderr)

    # ---- every record carries the label

    def evidence_files(self) -> dict[str, str]:
        git(self.ws, "fetch", "-q", "origin", "+refs/heads/evidence:refs/remotes/origin/evidence")
        names = git(self.ws, "ls-tree", "-r", "--name-only", "origin/evidence").split()
        return {n: git(self.ws, "show", f"origin/evidence:{n}") for n in names}

    def test_the_started_and_ended_receipts_are_labelled(self) -> None:
        import json

        self.receipts = "evidence"
        self.prepared()
        res = self.waiter(RECIPE, "exp/probe")
        self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
        got = {
            n.rsplit("/", 1)[1]: json.loads(t)
            for n, t in self.evidence_files().items()
            if n.startswith("receipts/")
        }
        self.assertEqual(sorted(got), ["ended.json", "started.json"])
        self.assertEqual({r["lane"] for r in got.values()}, {"exploratory"})

    def test_a_refusal_receipt_is_labelled_too(self) -> None:
        import json

        self.receipts = "evidence"
        self.prepared(**{"src__lib.rs": "changed\n"})
        res = self.waiter(RECIPE, "exp/probe")
        self.assertEqual(res.returncode, 5, res.stdout + res.stderr)
        refusals = [
            json.loads(t) for n, t in self.evidence_files().items() if n.startswith("refusals/")
        ]
        self.assertEqual(len(refusals), 1, refusals)
        self.assertEqual((refusals[0]["lane"], refusals[0]["stage"]), ("exploratory", "admission"))

    def test_a_production_runs_receipts_carry_no_lane(self) -> None:
        import json

        self.receipts = "evidence"
        self.publish_queue("-")
        self.checkout()
        git(self.dev, "push", "-qf", "origin", f"{self.master}:refs/tags/ready/{PLAIN}")
        res = self.waiter(PLAIN, "master", STUB_LEAVE="")
        self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
        got = [json.loads(t) for n, t in self.evidence_files().items() if n.startswith("receipts/")]
        self.assertEqual(len(got), 2)
        self.assertFalse([r for r in got if "lane" in r])

    # ---- the production lane is as it was

    def test_a_production_recipe_still_refuses_a_dirty_checkout(self) -> None:
        pin = self.prepared()
        git(self.dev, "push", "-qf", "origin", f"{self.master}:refs/tags/ready/{PLAIN}")
        res = self.waiter(PLAIN, "master")
        self.assertEqual(res.returncode, 5, res.stdout + res.stderr)
        self.assertIn("uncommitted changes", res.stdout + res.stderr)
        self.assertEqual(self.ran(), "")
        self.assertTrue((self.ws / "stray.txt").exists())
        del pin

    def test_the_environment_cannot_choose_the_lane(self) -> None:
        self.prepared()
        git(self.dev, "push", "-qf", "origin", f"{self.master}:refs/tags/ready/{PLAIN}")
        res = self.waiter(PLAIN, "master", WORKSTATION_LANE="exploratory", LANE="exploratory")
        self.assertEqual(res.returncode, 5, res.stdout + res.stderr)
        self.assertIn("uncommitted changes", res.stdout + res.stderr)

    def test_a_production_run_that_dirties_the_checkout_still_fails(self) -> None:
        self.checkout()  # (the init queue's exploratory row has no pin: it is simply not ready)
        git(self.dev, "push", "-qf", "origin", f"{self.master}:refs/tags/ready/{PLAIN}")
        res = self.waiter(PLAIN, "master", STUB_LEAVE=PLAIN)
        self.assertEqual(res.returncode, 1, res.stdout + res.stderr)
        self.assertIn("DIRTY: recipe bench-plain changed git status", res.stdout + res.stderr)

    # ---- the queue runner

    def test_the_runner_labels_the_entry_and_a_later_production_entry_still_runs(self) -> None:
        # (a runner still refuses a dirty checkout at its start, as before: its guard protects the
        # maintainer's own changes. What the exploratory run leaves behind is reset by its waiter.)
        pin = self.prepared(dirty=False)
        git(self.dev, "push", "-qf", "origin", f"{self.master}:refs/tags/ready/{PLAIN}")
        res = self.runner()
        out = res.stdout + res.stderr
        self.assertEqual(res.returncode, 0, out)
        self.assertIn(f"{RECIPE} (exp/probe) [exploratory lane]", out)
        self.assertIn(f"{RECIPE} [exploratory]: ran: passed", out)
        self.assertNotIn("refusing further runs", out)
        self.assertNotIn("DIRTY", out)
        ran = self.ran()
        self.assertIn(f"args: submit {RECIPE}", ran)
        self.assertIn(f"args: submit {PLAIN}", ran)
        self.assertEqual(git(self.ws, "status", "--porcelain"), "")
        del pin

    def test_the_runner_still_stops_after_a_production_run_that_dirties_the_checkout(self) -> None:
        self.checkout()
        git(self.dev, "push", "-qf", "origin", f"{self.master}:refs/tags/ready/{PLAIN}")
        res = self.runner(STUB_LEAVE=PLAIN)
        self.assertIn("DIRTY: recipe bench-plain changed git status", res.stdout + res.stderr)


if __name__ == "__main__":
    unittest.main()
