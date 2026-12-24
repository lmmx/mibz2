"""bench/run-queue.sh (`just workstation-queue`) and bench/await-submit.sh, its per-entry
waiter, against a scratch origin and stand-ins for just and gh, with a scratch HOME and XDG
directories: an entry runs once per recipe and commit; its marker and the logs go to the
XDG state directory, never the home directory itself; HOLD is respected; a repository that
declares a notice issue gets its Started and Failed notices there; and a repository that keeps
receipts (mibz2) gets started, evidence and ended receipts on its evidence branch and no post
anywhere, even when an older pin's submit.sh tries to post one. Nothing is measured and nothing
suspends.

    python3 bench/test_workstation_queue.py
"""

import json
import os
import shutil
import subprocess
import tempfile
import textwrap
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = "mibz2"
CHANNEL = 145

# just's stand-in: logs its arguments and the attempt it ran under; with FAKE_JUST_LEGACY, acts
# as an older pin's `just submit`: archives a bundle on origin's evidence branch, then posts its
# notice on #145 through $GH, as submit.sh did before receipts; exits FAKE_JUST_RC (default 0)
FAKE_JUST = r"""#!/usr/bin/env python3
import hashlib, json, os, subprocess, sys
with open(os.environ["FAKE_LOG"], "a") as f:
    f.write(json.dumps({"call": "just", "args": sys.argv[1:], "cwd": os.getcwd(),
                        "attempt": os.environ.get("WORKSTATION_ATTEMPT")}) + "\n")
if os.environ.get("FAKE_JUST_LEGACY"):
    run, data = "bench-a/20261202T000000Z", b"a bundle"
    digest = hashlib.sha256(data).hexdigest()
    g = lambda *a, i=None: subprocess.run(["git", *a], input=i, capture_output=True, check=True).stdout.decode().strip()
    blob = g("hash-object", "-w", "--stdin", i=data)
    side = g("hash-object", "-w", "--stdin", i=f"{digest}  20261202T000000Z.tar.gz\n".encode())
    env = {**os.environ, "GIT_INDEX_FILE": os.path.abspath(".git/fake-index")}
    g("fetch", "-q", "origin", "+refs/heads/evidence:refs/remotes/origin/evidence")
    parent = g("rev-parse", "refs/remotes/origin/evidence")
    subprocess.run(["git", "read-tree", parent], env=env, check=True)
    for path, b in ((run + ".tar.gz", blob), (run + ".tar.gz.sha256", side)):
        subprocess.run(["git", "update-index", "--add", "--cacheinfo", f"100644,{b},{path}"], env=env, check=True)
    tree = subprocess.run(["git", "write-tree"], env=env, capture_output=True, check=True).stdout.decode().strip()
    os.remove(env["GIT_INDEX_FILE"])
    commit = g("commit-tree", tree, "-p", parent, "-m", f"evidence: {run}")
    g("push", "-q", "origin", f"{commit}:refs/heads/evidence")
    body = f"FROM: louis via workstation\nTO: coordinator\n\n<!-- evidence: {run} sha256:{digest} -->\n- **Outcome:** VALID PASS\n"
    open("notice.md", "w").write(body)
    gh = os.environ.get("GH", "gh")
    subprocess.run([gh, "api", "--paginate", "repos/lmmx/mibz2/issues/145/comments?per_page=100", "--jq", "x"], check=True)
    subprocess.run([gh, "api", "repos/lmmx/mibz2/issues/145/comments", "-F", "body=@notice.md", "--jq", ".html_url"], check=True)
    os.remove("notice.md")
sys.exit(int(os.environ.get("FAKE_JUST_RC", "0")))
"""

# gh's stand-in: `api <path> -f body=...` logs the post and prints a URL
FAKE_GH = r"""#!/usr/bin/env python3
import json, os, sys
args = sys.argv[1:]
if args[:2] == ["auth", "status"]:
    sys.exit(0)
assert args[0] == "api", args
if "/check-runs?" in args[1]:
    print(os.environ.get("FAKE_CHECK_RUNS", '{"check_runs": []}'))
    sys.exit(0)
body = args[args.index("-f") + 1].split("=", 1)[1]
with open(os.environ["FAKE_LOG"], "a") as f:
    f.write(json.dumps({"call": "gh", "path": args[1], "body": body}) + "\n")
print("https://github.com/example/comment")
"""


def git(cwd, *args, env=None):
    return subprocess.run(
        ["git", *args], cwd=cwd, env=env, check=True, capture_output=True, text=True
    ).stdout.strip()


class Queue(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.home = self.tmp / "home"
        self.home.mkdir()
        self.state = self.tmp / "xdg-state"
        self.fake = self.tmp / "bin"
        self.fake.mkdir()
        for name, src in (("just", FAKE_JUST), ("gh", FAKE_GH)):
            (self.fake / name).write_text(src)
            (self.fake / name).chmod(0o755)
        self.log = self.tmp / "calls.jsonl"
        self.env = {
            **os.environ,
            "HOME": str(self.home),
            "XDG_STATE_HOME": str(self.state),
            # (an empty config directory: no repository list, so one checkout is served)
            "XDG_CONFIG_HOME": str(self.tmp / "xdg-config"),
            "PATH": f"{self.fake}:{os.environ['PATH']}",
            "FAKE_LOG": str(self.log),
            "GIT_AUTHOR_NAME": "Test",
            "GIT_AUTHOR_EMAIL": "test@example.com",
            "GIT_COMMITTER_NAME": "Test",
            "GIT_COMMITTER_EMAIL": "test@example.com",
        }
        self.env.pop("XDG_CACHE_HOME", None)
        self.env.pop("GH", None)
        self.env.pop("AWAIT_SUBMIT_NOTICES", None)
        self.env.pop("EVIDENCE_REPO", None)
        self.env.pop("EVIDENCE_CHANNEL", None)
        self.env.pop("WORKSTATION_LOCK_FD", None)
        # origin, and the maintainer's (here: the coordinator's) clone that sets it up
        # (named as on GitHub: the state directory is named after the origin repository)
        self.origin = self.tmp / "lmmx" / f"{REPO}.git"
        self.origin.parent.mkdir()
        git(self.tmp, "init", "-q", "--bare", "-b", "master", str(self.origin))
        self.dev = self.tmp / "dev"
        git(self.tmp, "clone", "-q", str(self.origin), str(self.dev), env=self.env)
        (self.dev / "bench").mkdir()
        for f in ("run-queue.sh", "await-submit.sh", "receipt.sh"):
            shutil.copy(HERE / f, self.dev / "bench" / f)
        self.set_queue("bench-a", "bench-b")
        # the workstation's checkout
        self.ws = self.tmp / "workstation"
        git(self.tmp, "clone", "-q", str(self.origin), str(self.ws), env=self.env)

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def commit(self, msg):
        git(self.dev, "add", "-A", env=self.env)
        git(self.dev, "commit", "-q", "--allow-empty", "-m", msg, env=self.env)
        git(self.dev, "push", "-q", "origin", "HEAD:master", env=self.env)
        return git(self.dev, "rev-parse", "HEAD", env=self.env)

    def set_queue(self, *recipes, receipts=False):
        where = "# receipts: evidence" if receipts else f"# channel: {CHANNEL}"
        lines = ["# the queue", f"# repo: lmmx/{REPO}", where]
        lines += ["# recipe  branch  what"]
        lines += [f"{r}  master  {'expect=10m  ' if receipts else ''}measures {r}" for r in recipes]
        (self.dev / "bench" / "workstation-queue.txt").write_text("\n".join(lines) + "\n")
        return self.commit("queue")

    def tag(self, kind, recipe, sha):
        git(self.dev, "tag", "-f", f"{kind}/{recipe}", sha, env=self.env)
        git(self.dev, "push", "-q", "-f", "origin", f"refs/tags/{kind}/{recipe}", env=self.env)

    def run_queue(self, **env):
        r = subprocess.run(
            ["bash", "bench/run-queue.sh", "--no-suspend"],
            cwd=self.ws,
            env={**self.env, **env},
            capture_output=True,
            text=True,
            timeout=120,
        )
        return r

    def calls(self, kind):
        if not self.log.exists():
            return []
        return [c for c in map(json.loads, self.log.read_text().splitlines()) if c["call"] == kind]

    def ran_dir(self):
        return self.state / REPO / "workstation" / "ran"

    def test_ready_pin_needs_ci_before_it_can_be_consumed(self):
        shutil.copy(HERE / "ab_recipe_ci.py", self.dev / "bench" / "ab_recipe_ci.py")
        (self.dev / "Justfile").write_text("validate-bench-a:\n    echo check\n")
        sha = self.commit("recipe requiring compiled validation")
        self.tag("ready", "bench-a", sha)

        check = {
            "id": 1,
            "name": "ab-recipe-validation",
            "head_sha": sha,
            "app": {"slug": "github-actions"},
            "status": "completed",
            "conclusion": "success",
        }
        for checks in ([], [dict(check, head_sha="0" * 40)], [dict(check, conclusion="failure")]):
            with self.subTest(checks=checks):
                r = self.run_queue(FAKE_CHECK_RUNS=json.dumps({"check_runs": checks}))
                self.assertIn("benchmark validation check failed", r.stdout + r.stderr)
                self.assertEqual(self.calls("just"), [])
                self.assertFalse((self.ran_dir() / f"bench-a-{sha}").exists())

        r = self.run_queue(FAKE_CHECK_RUNS=json.dumps({"check_runs": [check]}))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual([c["args"] for c in self.calls("just")], [["submit", "bench-a"]])

    def test_runs_once_per_commit_with_state_in_xdg(self):
        sha = git(self.dev, "rev-parse", "HEAD", env=self.env)
        self.tag("ready", "bench-a", sha)
        r = self.run_queue()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual([c["args"] for c in self.calls("just")], [["submit", "bench-a"]])
        self.assertEqual(Path(self.calls("just")[0]["cwd"]).resolve(), self.ws.resolve())
        # the marker and both logs in the XDG state directory; nothing in HOME at all
        self.assertTrue((self.ran_dir() / f"bench-a-{sha}").is_dir())
        logs = sorted(p.name for p in (self.state / REPO / "workstation" / "logs").iterdir())
        # Unready entries are filtered without starting a waiter.
        self.assertEqual(
            [n.rsplit("-", 1)[0] for n in logs],
            ["await-submit-bench-a", "workstation-queue"],
        )
        self.assertEqual(list(self.home.iterdir()), [])
        # the Started notice, on the channel
        posts = self.calls("gh")
        self.assertEqual(
            [p["path"] for p in posts], [f"repos/lmmx/{REPO}/issues/{CHANNEL}/comments"]
        )
        self.assertIn("**Started:** `just submit bench-a`", posts[0]["body"])
        self.assertIn(sha, posts[0]["body"])
        # again: nothing new runs at the same commit
        r = self.run_queue()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(len(self.calls("just")), 1)
        self.assertNotIn("bench-a: refused", r.stdout)
        # the tag moved to a new commit: that commit runs, once
        sha2 = self.commit("a rerun's registration")
        self.tag("ready", "bench-a", sha2)
        self.run_queue()
        self.assertEqual(len(self.calls("just")), 2)
        self.assertTrue((self.ran_dir() / f"bench-a-{sha2}").is_dir())
        self.assertEqual(list(self.home.iterdir()), [])

    def test_default_state_dir_is_local_state(self):
        sha = git(self.dev, "rev-parse", "HEAD", env=self.env)
        self.tag("ready", "bench-a", sha)
        env = {k: v for k, v in self.env.items() if k != "XDG_STATE_HOME"}
        r = subprocess.run(
            ["bash", "bench/run-queue.sh", "--no-suspend"],
            cwd=self.ws,
            env=env,
            capture_output=True,
            text=True,
            timeout=120,
        )
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        base = self.home / ".local" / "state" / REPO / "workstation"
        self.assertTrue((base / "ran" / f"bench-a-{sha}").is_dir())
        self.assertEqual([p.name for p in self.home.iterdir()], [".local"])
        # a relative XDG_STATE_HOME is ignored, as the spec says
        sha2 = self.commit("next")
        self.tag("ready", "bench-a", sha2)
        r = subprocess.run(
            ["bash", "bench/run-queue.sh", "--no-suspend"],
            cwd=self.ws,
            env={**env, "XDG_STATE_HOME": "relative"},
            capture_output=True,
            text=True,
            timeout=120,
        )
        self.assertTrue((base / "ran" / f"bench-a-{sha2}").is_dir())
        self.assertFalse((self.ws / "relative").exists())

    def test_failed_run_posts_failed(self):
        sha = git(self.dev, "rev-parse", "HEAD", env=self.env)
        self.tag("ready", "bench-a", sha)
        r = self.run_queue(FAKE_JUST_RC="3")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        posts = self.calls("gh")
        self.assertEqual(len(posts), 2, posts)
        self.assertTrue(
            all(p["path"] == f"repos/lmmx/{REPO}/issues/{CHANNEL}/comments" for p in posts)
        )
        self.assertIn("**Started:**", posts[0]["body"])
        self.assertIn("**Failed:** `just submit bench-a`", posts[1]["body"])
        self.assertIn("exited 3", posts[1]["body"])
        # the failure names the waiter's log, in the state directory
        self.assertIn(
            str(self.state / REPO / "workstation" / "logs" / "await-submit-bench-a-"),
            posts[1]["body"],
        )
        # a failed run is still a run at that commit: not retried
        self.assertTrue((self.ran_dir() / f"bench-a-{sha}").is_dir())
        self.run_queue()
        self.assertEqual(len(self.calls("just")), 1)

    def test_hold_is_respected(self):
        sha = git(self.dev, "rev-parse", "HEAD", env=self.env)
        self.tag("ready", "bench-a", sha)
        self.tag("hold", "bench-a", sha)
        r = self.run_queue()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.calls("just"), [])
        self.assertEqual(self.calls("gh"), [])
        self.assertFalse((self.ran_dir() / f"bench-a-{sha}").exists())
        # the waiter on its own reports HOLD
        r = subprocess.run(
            ["bash", "bench/await-submit.sh", "bench-a", "master", "--no-suspend", "--hours", "0"],
            cwd=self.ws,
            env=self.env,
            capture_output=True,
            text=True,
            timeout=120,
        )
        self.assertEqual(r.returncode, 3, r.stdout + r.stderr)
        self.assertEqual(self.calls("just"), [])

    # ---- receipts (mibz2's queue: "# receipts: evidence", no notice issue) ----

    def receipts(self):
        out = subprocess.run(
            ["git", "ls-tree", "-r", "--name-only", "evidence", "receipts/"],
            cwd=self.origin,
            capture_output=True,
            text=True,
        ).stdout.split()
        return {p: json.loads(git(self.origin, "show", f"evidence:{p}")) for p in out}

    def test_receipts_record_start_and_end_and_nothing_is_posted(self):
        sha = self.set_queue("bench-a", "bench-b", receipts=True)
        self.tag("ready", "bench-a", sha)
        r = self.run_queue()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.calls("gh"), [])
        recs = self.receipts()
        [started] = [v for k, v in recs.items() if k.endswith("/started.json")]
        [ended] = [v for k, v in recs.items() if k.endswith("/ended.json")]
        attempt = started["attempt"]
        self.assertRegex(attempt, rf"^bench-a/\d{{8}}T\d{{6}}Z-{sha[:12]}$")
        self.assertEqual(
            (started["pin"], started["branch"], started["expect_seconds"]), (sha, "master", 600)
        )
        self.assertTrue(started["eta"] and started["overdue_at"])
        self.assertIn(str(self.state / REPO / "workstation" / "logs"), started["log"])
        self.assertEqual(
            (ended["attempt"], ended["exit"], ended["outcome"]), (attempt, 0, "passed")
        )
        # `just submit` ran under that attempt, so its submit.sh links the evidence to it
        self.assertEqual(self.calls("just")[0]["attempt"], attempt)

    def test_a_failed_run_ends_with_its_exit_status(self):
        sha = self.set_queue("bench-a", receipts=True)
        self.tag("ready", "bench-a", sha)
        r = self.run_queue(FAKE_JUST_RC="3")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertEqual(self.calls("gh"), [])
        [ended] = [v for k, v in self.receipts().items() if k.endswith("/ended.json")]
        self.assertEqual((ended["exit"], ended["outcome"]), (3, "failed"))

    def test_an_older_pins_notice_is_captured_and_becomes_the_evidence_receipt(self):
        sha = self.set_queue("bench-a", receipts=True)
        self.tag("ready", "bench-a", sha)
        r = self.run_queue(FAKE_JUST_LEGACY="1")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.calls("gh"), [], "the retired issue was posted to")
        recs = self.receipts()
        [ev] = [v for k, v in recs.items() if k.endswith("/evidence.json")]
        side = git(self.origin, "show", "evidence:bench-a/20261202T000000Z.tar.gz.sha256").split()[
            0
        ]
        self.assertEqual(
            (ev["run"], ev["sha256"], ev["head"], ev["linked_from"]),
            ("bench-a/20261202T000000Z", side, sha, "captured-notice"),
        )
        git(
            self.origin,
            "cat-file",
            "-e",
            f"{ev['evidence_commit']}:bench-a/20261202T000000Z.tar.gz",
        )

    def test_receipts_off_publishes_nothing(self):
        sha = self.set_queue("bench-a", receipts=True)
        self.tag("ready", "bench-a", sha)
        r = self.run_queue(AWAIT_SUBMIT_NOTICES="0")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.receipts(), {})
        self.assertEqual(self.calls("gh"), [])


class RetireSignal(unittest.TestCase):
    """Run the workflow's deletion shell only against isolated scratch remotes."""

    setUp = Queue.setUp
    tearDown = Queue.tearDown
    commit = Queue.commit
    set_queue = Queue.set_queue
    tag = Queue.tag

    def retire(self, pair, *, reject=False, move_to=None):
        # The readback classifier itself is tested in test_frontier; this stand-in injects
        # refusal or a competing ready-pin update at the last moment before the CAS delete.
        tools = self.dev / "frontier/tools"
        tools.mkdir(parents=True, exist_ok=True)
        (tools / "frontier.py").write_text(
            "import subprocess, sys\n"
            + (
                f"subprocess.run(['git', 'push', '-f', 'origin', '{move_to}:refs/tags/ready/bench-a'], check=True)\n"
                if move_to
                else ""
            )
            + ("" if reject else "[print('allowed ' + p) for p in sys.argv[3:]]\n")
            + f"sys.exit({1 if reject else 0})\n"
        )
        workflow = (HERE.parent / ".github/workflows/run-signal.yml").read_text()
        section = workflow.split("      - name: Retire exact read-back ready tags\n", 1)[1]
        script = textwrap.dedent(
            section.split("        run: |\n", 1)[1].split("\n  reconcile:", 1)[0]
        )
        return subprocess.run(
            ["bash", "-c", script],
            cwd=self.dev,
            env={**self.env, "PAIRS": pair},
            capture_output=True,
            text=True,
            timeout=30,
        )

    def ready_pin(self):
        line = git(self.dev, "ls-remote", "origin", "refs/tags/ready/bench-a", env=self.env)
        return line.split()[0] if line else None

    def test_bare_recorded_pin_retires_and_commit_stays_on_branch(self):
        pin = self.set_queue()
        self.tag("ready", "bench-a", pin)
        r = self.retire(f"bench-a@{pin}")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIsNone(self.ready_pin())
        git(self.origin, "cat-file", "-e", pin + "^{commit}", env=self.env)

    def test_queued_held_unread_and_malformed_inputs_do_not_retire(self):
        pin = self.set_queue("bench-a")
        self.tag("ready", "bench-a", pin)
        r = self.retire(f"bench-a@{pin}")
        self.assertNotEqual(r.returncode, 0)
        self.assertEqual(self.ready_pin(), pin)
        self.set_queue()
        self.tag("hold", "bench-a", pin)
        self.assertNotEqual(self.retire(f"bench-a@{pin}").returncode, 0)
        git(self.dev, "push", "origin", ":refs/tags/hold/bench-a", env=self.env)
        self.assertNotEqual(self.retire(f"bench-a@{pin}", reject=True).returncode, 0)
        self.assertNotEqual(self.retire("bench-a@short").returncode, 0)
        self.assertEqual(self.ready_pin(), pin)

    def test_newer_pin_survives_update_after_precondition_read(self):
        pin = self.set_queue()
        self.tag("ready", "bench-a", pin)
        newer = self.commit("new work")
        r = self.retire(f"bench-a@{pin}", move_to=newer)
        self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.ready_pin(), newer)


if __name__ == "__main__":
    unittest.main()
