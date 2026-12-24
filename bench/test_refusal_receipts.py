"""A signalled job the workstation sees and will not start is reported on the evidence branch.

The motivating case is the 0.5.31 wrong-pin dispatch: the release's scaling run was signalled at the
tag commit, whose queue still carried the previous release's rows, so the runner refused it
(`ab_recipe_ci.py admit`: its arguments are no row the pin carries) and said so only in a log on
the workstation. These tests replay that on a scratch repository and check that

  - the refusal is published once (repeated polling adds nothing) as refusals/<recipe>/..., with the
    recipe, the proposed pin, the stage, a reason an agent can act on, and the branch head;
  - nothing was consumed: no ran/ marker, no receipts/ attempt, and a corrected dispatch runs;
  - frontier's reading shows the refusal as open, then clears it once the recipe starts;
  - a pin that is not on the default branch (the x4 case) and a killed run found unended at the
    next dispatch are reported as such, apart from failed.

    python3 bench/test_refusal_receipts.py
"""

import importlib.util
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
RECIPE = "bench-release-scaling"
OLD_ROW = "args=v0.5.29,py-0.5.28"
NEW_ROW = "args=v0.5.31,py-0.5.30"
NEW_ARGS = "v0.5.31,py-0.5.30"

FAKE_GH = r"""#!/usr/bin/env python3
import json, re, sys
m = re.search(r"commits/([0-9a-f]{40})/check-runs", " ".join(sys.argv[1:]))
pin = m.group(1) if m else ""
print(json.dumps({"total_count": 1, "check_runs": [{"id": 1, "name": "ab-recipe-validation",
      "head_sha": pin, "status": "completed", "conclusion": "success",
      "app": {"slug": "github-actions"}}]}))
"""
FAKE_JUST = "#!/usr/bin/env bash\nexit ${FAKE_JUST_EXIT:-0}\n"


def git(cwd, *args, env=None, check=True):
    p = subprocess.run(["git", *args], cwd=cwd, env=env, capture_output=True, text=True)
    if check and p.returncode:
        raise AssertionError(f"git {args}: {p.stderr}")
    return p.stdout.strip()


def receipts_module():
    spec = importlib.util.spec_from_file_location(
        "ws_receipts", HERE.parent / "frontier" / "tools" / "workstation_receipts.py"
    )
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class Scratch(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.env = {
            **os.environ,
            "HOME": str(self.tmp / "home"),
            "XDG_STATE_HOME": str(self.tmp / "state"),
            "GIT_AUTHOR_NAME": "t",
            "GIT_AUTHOR_EMAIL": "t@example.invalid",
            "GIT_COMMITTER_NAME": "t",
            "GIT_COMMITTER_EMAIL": "t@example.invalid",
            "RECEIPT_RETRY_SECS": "0",
        }
        (self.tmp / "home").mkdir()
        fake = self.tmp / "bin"
        fake.mkdir()
        for name, body in (("gh", FAKE_GH), ("just", FAKE_JUST)):
            (fake / name).write_text(body)
            (fake / name).chmod(0o755)
        self.env["PATH"] = f"{fake}:{self.env['PATH']}"
        self.env["GH"] = str(fake / "gh")
        self.origin = self.tmp / "lmmx" / "scratch.git"
        self.origin.parent.mkdir()
        git(self.tmp, "init", "-q", "--bare", "-b", "master", str(self.origin))
        self.dev = self.tmp / "dev"
        git(self.tmp, "clone", "-q", str(self.origin), str(self.dev), env=self.env)
        (self.dev / "bench").mkdir()
        (self.dev / ".just").mkdir()
        for f in ("receipt.sh", "await-submit.sh", "ab_recipe_ci.py"):
            shutil.copy(HERE / f, self.dev / "bench" / f)
        (self.dev / ".just" / "bench.just").write_text(f"validate-{RECIPE} NEW OLD:\n    echo ok\n")
        self.tag_commit = self.queue(OLD_ROW)  # the previous release's rows
        git(self.dev, "tag", f"ready/{RECIPE}", self.tag_commit, env=self.env)
        git(self.dev, "push", "-q", "origin", f"ready/{RECIPE}", env=self.env)
        self.ws = self.tmp / "ws"
        git(self.tmp, "clone", "-q", str(self.origin), str(self.ws), env=self.env)

    def queue(self, row):
        text = (
            "# repo: lmmx/scratch\n# receipts: evidence\n"
            f"{RECIPE}    master    {row}    expect=5m    measures it\n"
        )
        (self.dev / "bench" / "workstation-queue.txt").write_text(text)
        git(self.dev, "add", "-A", env=self.env)
        git(self.dev, "commit", "-q", "-m", "queue", env=self.env)
        git(self.dev, "push", "-q", "origin", "HEAD:master", env=self.env)
        return git(self.dev, "rev-parse", "HEAD", env=self.env)

    def signal(self, commit):
        git(self.dev, "tag", "-f", f"ready/{RECIPE}", commit, env=self.env)
        git(self.dev, "push", "-q", "-f", "origin", f"ready/{RECIPE}", env=self.env)

    def dispatch(self, pin, args=NEW_ARGS, **extra):
        """The queue runner's call for one entry (run-queue.sh run_one)."""
        env = {
            **self.env,
            "WORKSTATION_QUEUE_ARGS": args,
            "WORKSTATION_EXPECTED_PIN": pin,
            "AWAIT_SUBMIT_COPY": "1",
            **extra,
        }
        git(self.ws, "fetch", "-q", "origin", env=self.env)
        git(self.ws, "checkout", "-q", "--detach", "origin/master", env=self.env)
        done = subprocess.run(
            [
                "bash",
                str(self.ws / "bench" / "await-submit.sh"),
                RECIPE,
                "master",
                "--no-suspend",
                "--hours",
                "0",
                "--args",
                args,
            ],
            cwd=self.ws,
            env=env,
            capture_output=True,
            text=True,
            timeout=180,
            stdin=subprocess.DEVNULL,
        )
        return done

    def evidence(self):
        git(
            self.ws,
            "fetch",
            "-q",
            "origin",
            "+refs/heads/evidence:refs/remotes/origin/evidence",
            env=self.env,
            check=False,
        )

    def tree(self, prefix):
        self.evidence()
        return git(
            self.ws,
            "ls-tree",
            "-r",
            "--name-only",
            "origin/evidence",
            prefix,
            env=self.env,
            check=False,
        ).splitlines()

    def commits(self):
        self.evidence()
        out = git(self.ws, "rev-list", "--count", "origin/evidence", env=self.env, check=False)
        return int(out or 0)

    def refusals(self):
        self.evidence()
        mod = receipts_module()
        found, error = mod.read_refusals(cwd=str(self.ws))
        self.assertIsNone(error)
        return mod, found

    def ran_markers(self):
        base = self.tmp / "state" / "scratch" / "workstation" / "ran"
        return sorted(p.name for p in base.glob("*")) if base.exists() else []


class WrongPin(Scratch):
    def test_the_031_wrong_pin_is_diagnosable_from_the_evidence_branch_alone(self):
        new_rows = self.queue(NEW_ROW)  # the row merge commit, after the tag commit
        done = self.dispatch(self.tag_commit)
        self.assertEqual(done.returncode, 5, done.stdout + done.stderr)
        mod, found = self.refusals()
        self.assertEqual(len(found), 1)
        r = found[0]
        self.assertEqual(
            (r["recipe"], r["pin"], r["stage"]), (RECIPE, self.tag_commit, "admission")
        )
        # the cause: the proposed pin carries other arguments than the queue row it was asked for
        self.assertIn(NEW_ARGS, r["reason"])
        self.assertIn("no validated queue row carries", r["reason"])
        self.assertIn(self.tag_commit[:12], r["reason"])
        # and the correction: a commit on the default branch that carries the row
        self.assertEqual(r["branch_head"], new_rows)
        self.assertEqual(r["args"], NEW_ARGS)
        # nothing was consumed
        self.assertEqual(self.ran_markers(), [])
        self.assertEqual(self.tree("receipts/"), [])
        # frontier reports it open
        pairs = mod.unresolved_refusals(found, [], {})
        self.assertEqual(len(pairs), 1)
        text = "\n".join(mod.refusal_lines(pairs))
        self.assertIn("refused: " + RECIPE, text)
        self.assertIn("admission", text)
        self.assertIn("open", text)
        # the brief carries it too
        self.assertIn("refused: " + RECIPE, "\n".join(mod.brief_lines([], None, pairs)))

        # polling the same refusal again publishes nothing
        before = self.commits()
        self.assertEqual(self.dispatch(self.tag_commit).returncode, 5)
        self.assertEqual(self.commits(), before)
        self.assertEqual(len(self.tree("refusals/")), 1)

        # the corrected dispatch is still possible, and clears the refusal when it starts
        self.signal(new_rows)
        ok = self.dispatch(new_rows)
        self.assertEqual(ok.returncode, 0, ok.stdout + ok.stderr)
        self.assertTrue(any(p.endswith("/started.json") for p in self.tree("receipts/")))
        mod, found = self.refusals()
        self.assertEqual(len(found), 1)  # history stays
        rows = mod.classify(mod.read(cwd=str(self.ws))[0])
        self.assertEqual(mod.unresolved_refusals(found, rows, {}), [])

    def test_a_new_pin_for_the_same_refusal_is_superseded_while_it_waits(self):
        self.queue(NEW_ROW)
        self.assertEqual(self.dispatch(self.tag_commit).returncode, 5)
        mod, found = self.refusals()
        pairs = mod.unresolved_refusals(found, [], {RECIPE: "f" * 40})
        self.assertIn("superseded", pairs[0][1])


class PinNotOnBranch(Scratch):
    def test_a_ready_pin_outside_the_default_branch_names_the_branch_head(self):
        row = self.queue(NEW_ROW)
        git(self.dev, "checkout", "-q", "-b", "side", env=self.env)
        git(self.dev, "commit", "-q", "--allow-empty", "-m", "unmerged", env=self.env)
        git(self.dev, "push", "-q", "origin", "side", env=self.env)
        side = git(self.dev, "rev-parse", "HEAD", env=self.env)
        self.signal(side)
        done = self.dispatch(side)
        self.assertEqual(done.returncode, 5)
        _, found = self.refusals()
        self.assertEqual(found[0]["stage"], "pin-not-on-branch")
        self.assertEqual(found[0]["branch_head"], row)
        self.assertIn("not on master", found[0]["reason"])
        self.assertEqual(self.ran_markers(), [])


class Interruption(Scratch):
    def test_a_killed_attempt_is_found_unended_at_the_next_dispatch(self):
        row = self.queue(NEW_ROW)
        self.signal(row)
        # an attempt whose runner died: a started receipt and a marker, never an end
        shutil.rmtree(self.ws, ignore_errors=True)
        git(self.tmp, "clone", "-q", str(self.origin), str(self.ws), env=self.env)
        old_pin = self.tag_commit
        out = subprocess.run(
            [
                "bash",
                str(self.ws / "bench" / "receipt.sh"),
                "start",
                RECIPE,
                old_pin,
                "master",
                "log",
            ],
            cwd=self.ws,
            env=self.env,
            capture_output=True,
            text=True,
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        attempt, started = out.stdout.split()[-2:]
        mark = self.tmp / "state" / "scratch" / "workstation" / "ran" / f"{RECIPE}-{old_pin}"
        mark.mkdir(parents=True)
        (mark / "receipt").write_text(f"{attempt} {started}\n")
        ok = self.dispatch(row)
        self.assertEqual(ok.returncode, 0, ok.stdout + ok.stderr)
        self.evidence()
        ended = json.loads(
            git(self.ws, "show", f"origin/evidence:receipts/{attempt}/ended.json", env=self.env)
        )
        self.assertEqual(ended["outcome"], "interrupted")
        mod = receipts_module()
        rows = {r["attempt"]: r for r in mod.classify(mod.read(cwd=str(self.ws))[0])}
        self.assertEqual(rows[attempt]["state"], "interrupted")
        # reported once only
        before = self.commits()
        self.dispatch(row)
        self.assertEqual(
            len(
                [
                    p
                    for p in self.tree("receipts/")
                    if p.endswith(f"{attempt.split('/')[1]}/ended.json")
                ]
            ),
            1,
        )
        self.assertGreaterEqual(self.commits(), before)

    def test_a_signal_ended_run_is_interrupted_not_failed(self):
        row = self.queue(NEW_ROW)
        self.signal(row)
        ok = self.dispatch(row, FAKE_JUST_EXIT="143")
        self.assertEqual(ok.returncode, 1)
        mod = receipts_module()
        self.evidence()
        rows = mod.classify(mod.read(cwd=str(self.ws))[0])
        self.assertEqual(rows[0]["state"], "interrupted")


if __name__ == "__main__":
    unittest.main()
