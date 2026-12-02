"""bench/run-queue.sh serving several repositories from one process: two scratch repositories,
each with a bare origin (a local file remote), its own queue file, ready tags, state directory
and channel, and stand-ins for just and gh. Covered: the repositories take turns, one run each
(round-robin); a ready commit runs once per repository; the machine-wide lock refuses a second
runner (and a lone waiter) and is held while a recipe runs; each repository's entries go through
its own waiter, and an args= column through --args; one repository's trouble (a failed
recipe, a dirty checkout, an unreadable origin) never stops the other; and with no repository
list the current checkout alone is served, as before. Nothing is measured and nothing suspends.

    python3 bench/test_run_queue_multi.py
"""

import fcntl
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
SCRIPTS = ("run-queue.sh", "await-submit.sh", "submit.sh", "bundle.sh")

# just's stand-in: logs its arguments, its checkout and whether the machine lock was free to a
# newcomer (it must not be: the runner holds it); exits 3 in a checkout under FAKE_JUST_FAIL
FAKE_JUST = r"""#!/usr/bin/env python3
import fcntl, json, os, sys
lock = os.path.join(os.environ["XDG_STATE_HOME"], "workstation", "queue.lock")
with open(lock, "a") as f:
    try:
        fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
        free = True
    except OSError:
        free = False
with open(os.environ["FAKE_LOG"], "a") as f:
    f.write(json.dumps({"call": "just", "args": sys.argv[1:], "cwd": os.getcwd(),
                        "lock_free": free}) + "\n")
# a run that writes its outcome, then lingers (a finished measurement stuck in finalisation)
outcome = os.environ.get("FAKE_JUST_OUTCOME")
if outcome:
    d = os.path.join("target", sys.argv[2] if len(sys.argv) > 2 else "x", "run-1")
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "outcome.txt"), "w") as f:
        f.write(outcome + "\n")
import time
time.sleep(float(os.environ.get("FAKE_JUST_SLEEP", "0")))
fail = os.environ.get("FAKE_JUST_FAIL")
sys.exit(3 if fail and os.getcwd().startswith(fail) else 0)
"""

# gh's stand-in: `api <path> -f body=...` logs the post and prints a URL
FAKE_GH = r"""#!/usr/bin/env python3
import json, os, sys
args = sys.argv[1:]
if args[:2] == ["auth", "status"]:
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


class Repo:
    """A scratch repository: its bare origin, the coordinator's clone, the workstation's."""

    def __init__(self, tmp, name, channel, env):
        self.name, self.channel, self.env = name, channel, env
        self.origin = tmp / "lmmx" / f"{name}.git"
        self.origin.parent.mkdir(exist_ok=True)
        git(tmp, "init", "-q", "--bare", "-b", "master", str(self.origin))
        self.dev = tmp / f"{name}-dev"
        git(tmp, "clone", "-q", str(self.origin), str(self.dev), env=env)
        (self.dev / "bench").mkdir()
        for f in SCRIPTS:
            shutil.copy(HERE / f, self.dev / "bench" / f)
        self.head = self.set_queue()
        self.ws = tmp / "workstation" / name
        git(tmp, "clone", "-q", str(self.origin), str(self.ws), env=env)
        # a recipe's run directories are untracked output, as target/ is in the real repository
        (self.ws / ".git" / "info" / "exclude").write_text("target/\n")
        git(self.ws, "config", "user.name", "Workstation", env=env)
        git(self.ws, "config", "user.email", "workstation@example.com", env=env)

    def commit(self, msg):
        git(self.dev, "add", "-A", env=self.env)
        git(self.dev, "commit", "-q", "--allow-empty", "-m", msg, env=self.env)
        git(self.dev, "push", "-q", "origin", "HEAD:master", env=self.env)
        return git(self.dev, "rev-parse", "HEAD", env=self.env)

    def set_queue(self, *recipes, extra=""):
        lines = ["# the queue", f"# repo: lmmx/{self.name}", f"# channel: {self.channel}"]
        lines += [f"{r}  master  {extra}{' ' if extra else ''}measures {r}" for r in recipes]
        (self.dev / "bench" / "workstation-queue.txt").write_text("\n".join(lines) + "\n")
        self.head = self.commit("queue")
        return self.head

    def ready(self, *recipes):
        for r in recipes:
            git(self.dev, "tag", "-f", f"ready/{r}", self.head, env=self.env)
            git(self.dev, "push", "-q", "-f", "origin", f"refs/tags/ready/{r}", env=self.env)


class MultiRepo(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.home = self.tmp / "home"
        self.home.mkdir()
        self.state = self.tmp / "xdg-state"
        self.config = self.tmp / "xdg-config"
        fake = self.tmp / "bin"
        fake.mkdir()
        for name, src in (("just", FAKE_JUST), ("gh", FAKE_GH)):
            (fake / name).write_text(src)
            (fake / name).chmod(0o755)
        self.log = self.tmp / "calls.jsonl"
        self.env = {
            **os.environ,
            "HOME": str(self.home),
            "XDG_STATE_HOME": str(self.state),
            "XDG_CONFIG_HOME": str(self.config),
            "PATH": f"{fake}:{os.environ['PATH']}",
            "FAKE_LOG": str(self.log),
            "GIT_AUTHOR_NAME": "Test",
            "GIT_AUTHOR_EMAIL": "test@example.com",
            "GIT_COMMITTER_NAME": "Test",
            "GIT_COMMITTER_EMAIL": "test@example.com",
        }
        for k in (
            "GH",
            "AWAIT_SUBMIT_NOTICES",
            "EVIDENCE_REPO",
            "EVIDENCE_CHANNEL",
            "WORKSTATION_LOCK_FD",
            "FAKE_JUST_FAIL",
            "XDG_CACHE_HOME",
        ):
            self.env.pop(k, None)
        # (the lock's directory exists for the stand-in just even before a runner makes it)
        (self.state / "workstation").mkdir(parents=True)
        self.a = Repo(self.tmp, "alpha", 11, self.env)
        self.b = Repo(self.tmp, "beta", 22, self.env)

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def write_config(self, *paths):
        (self.config / "workstation").mkdir(parents=True, exist_ok=True)
        lines = ["# the workstation's repositories", *map(str, paths), ""]
        (self.config / "workstation" / "repos").write_text("\n".join(lines))

    def run_queue(self, *args, cwd=None, **env):
        return subprocess.run(
            ["bash", str(HERE / "run-queue.sh"), "--no-suspend", *args],
            cwd=cwd or self.tmp,
            env={**self.env, **env},
            capture_output=True,
            text=True,
            timeout=180,
        )

    def calls(self, kind):
        if not self.log.exists():
            return []
        return [c for c in map(json.loads, self.log.read_text().splitlines()) if c["call"] == kind]

    def runs(self):  # (repository, recipe) of each `just submit`, in order
        return [(Path(c["cwd"]).name, c["args"][1]) for c in self.calls("just")]

    def ran(self, repo, recipe):
        return (self.state / repo.name / "workstation" / "ran" / f"{recipe}-{repo.head}").is_dir()

    def test_repositories_take_turns_one_run_each(self):
        self.a.set_queue("a1", "a2", "a3")
        self.a.ready("a1", "a2", "a3")
        self.b.set_queue("b1", "b2")
        self.b.ready("b1", "b2")
        self.write_config(self.a.ws, self.b.ws)
        r = self.run_queue()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(
            self.runs(),
            [("alpha", "a1"), ("beta", "b1"), ("alpha", "a2"), ("beta", "b2"), ("alpha", "a3")],
        )
        # each ran in its own checkout, with the lock held for the run
        self.assertTrue(all(not c["lock_free"] for c in self.calls("just")))
        # each repository's notices went to its own channel
        paths = {p["path"] for p in self.calls("gh")}
        self.assertEqual(
            paths, {"repos/lmmx/alpha/issues/11/comments", "repos/lmmx/beta/issues/22/comments"}
        )
        # the run's log is machine-wide; each entry's log is its repository's
        self.assertEqual(
            [p.name.rsplit("-", 1)[0] for p in (self.state / "workstation" / "logs").iterdir()],
            ["workstation-queue"],
        )
        self.assertEqual(len(list((self.state / "beta" / "workstation" / "logs").iterdir())), 2)
        self.assertEqual(list(self.home.iterdir()), [])

    def test_a_skipped_entry_does_not_spend_a_turn(self):
        self.a.set_queue("a-unready", "a-held", "a1", "a2")
        self.a.ready("a-held", "a1", "a2")
        git(self.a.dev, "tag", "hold/a-held", self.a.head, env=self.env)
        git(self.a.dev, "push", "-q", "origin", "refs/tags/hold/a-held", env=self.env)
        self.b.set_queue("b1", "b2")
        self.b.ready("b1", "b2")
        r = self.run_queue("--repo", str(self.a.ws), "--repo", str(self.b.ws))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(
            self.runs(), [("alpha", "a1"), ("beta", "b1"), ("alpha", "a2"), ("beta", "b2")]
        )
        # unset and held entries still reach their waiter on the first pass, as before
        self.assertIn("[alpha] a-unready: not ready: not run", r.stdout)
        self.assertIn("[alpha] a-held: on hold: not run", r.stdout)

    def test_once_per_ready_commit_per_repository(self):
        # the same recipe name in both: each repository's markers are its own
        self.a.set_queue("bench-x")
        self.a.ready("bench-x")
        self.b.set_queue("bench-x")
        self.b.ready("bench-x")
        self.write_config(self.a.ws, self.b.ws)
        r = self.run_queue()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("alpha", "bench-x"), ("beta", "bench-x")])
        self.assertTrue(self.ran(self.a, "bench-x"))
        self.assertTrue(self.ran(self.b, "bench-x"))
        # again: nothing runs at the same commits, and no waiter even starts (one grouped
        # line per repository, not a refusal per entry)
        waiter_logs = len(list((self.state / "alpha" / "workstation" / "logs").glob("await-*")))
        r = self.run_queue()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(len(self.calls("just")), 2)
        self.assertIn("[alpha] already ran here at their ready pins, skipped: 1", r.stdout)
        self.assertIn("[beta] already ran here at their ready pins, skipped: 1", r.stdout)
        self.assertNotIn("refused", r.stdout)
        self.assertEqual(
            len(list((self.state / "alpha" / "workstation" / "logs").glob("await-*"))), waiter_logs
        )
        # beta's tag moves: only beta runs again
        self.b.set_queue("bench-x")
        self.b.ready("bench-x")
        r = self.run_queue()
        self.assertEqual(self.runs()[2:], [("beta", "bench-x")])

    def test_the_lock_refuses_a_second_runner_and_a_lone_waiter(self):
        self.a.set_queue("a1")
        self.a.ready("a1")
        self.write_config(self.a.ws)
        with open(self.state / "workstation" / "queue.lock", "a") as held:
            fcntl.flock(held, fcntl.LOCK_EX | fcntl.LOCK_NB)
            r = self.run_queue()
            self.assertEqual(r.returncode, 5, r.stdout + r.stderr)
            self.assertIn("REFUSED: another workstation run holds the machine lock", r.stdout)
            # a waiter run on its own (`just submit-when-ready`) refuses too, leaving no marker
            w = subprocess.run(
                ["bash", "bench/await-submit.sh", "a1", "master", "--no-suspend", "--hours", "0"],
                cwd=self.a.ws,
                env=self.env,
                capture_output=True,
                text=True,
                timeout=120,
            )
            self.assertEqual(w.returncode, 5, w.stdout + w.stderr)
            self.assertIn("holds the machine lock", w.stdout)
            self.assertEqual(self.calls("just"), [])
            self.assertFalse(self.ran(self.a, "a1"))
        # released: it runs
        r = self.run_queue()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("alpha", "a1")])

    def test_a_failed_recipe_does_not_stop_the_other_repository(self):
        self.a.set_queue("a1", "a2")
        self.a.ready("a1", "a2")
        self.b.set_queue("b1")
        self.b.ready("b1")
        self.write_config(self.a.ws, self.b.ws)
        r = self.run_queue(FAKE_JUST_FAIL=str(self.a.ws))
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("alpha", "a1"), ("beta", "b1"), ("alpha", "a2")])
        self.assertIn("[alpha] a1: ran: failed", r.stdout)
        self.assertIn("[beta] b1: ran: passed", r.stdout)

    def test_a_dirty_checkout_or_lost_origin_does_not_stop_the_other(self):
        self.a.set_queue("a1")
        self.a.ready("a1")
        self.b.set_queue("b1")
        self.b.ready("b1")
        (self.a.ws / "stray.txt").write_text("uncommitted\n")
        self.write_config(self.a.ws, self.tmp / "no-such-checkout", self.b.ws)
        r = self.run_queue()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("beta", "b1")])
        self.assertIn("alpha: the checkout", r.stdout)
        self.assertIn("not a git checkout; left out", r.stdout)
        # alpha clean again, beta's origin gone: alpha runs
        (self.a.ws / "stray.txt").unlink()
        self.b.origin.rename(self.b.origin.with_suffix(".away"))
        r = self.run_queue()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("beta", "b1"), ("alpha", "a1")])
        self.assertIn("beta: its queue could not be read", r.stdout)

    def test_each_repository_runs_its_own_waiter_and_an_args_column(self):
        # beta's own waiter, on its origin's master, stands in for a sibling's port
        own = (
            "#!/usr/bin/env bash\n"
            'echo "{\\"call\\": \\"waiter\\", \\"args\\": \\"$*\\"}" >> "$FAKE_LOG"\n'
        )
        (self.b.dev / "bench" / "await-submit.sh").write_text(own)
        self.b.set_queue("b1")
        self.b.ready("b1")
        # alpha's entry carries wikidata-pq's args= column
        (self.a.dev / "bench" / "workstation-queue.txt").write_text(
            "# repo: lmmx/alpha\n# channel: 11\na1  master  args=227,x  what it measures\n"
        )
        self.a.head = self.a.commit("queue")
        self.a.ready("a1")
        self.write_config(self.a.ws, self.b.ws)
        r = self.run_queue()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual([c["args"] for c in self.calls("just")], [["submit", "a1", "227", "x"]])
        self.assertEqual(
            [c["args"] for c in self.calls("waiter")], ["b1 master --no-suspend --hours 0"]
        )

    def test_single_repository_mode_is_unchanged(self):
        # no config and no --repo: the current checkout alone, its log in its own state
        self.a.set_queue("a1")
        self.a.ready("a1")
        self.b.set_queue("b1")
        self.b.ready("b1")
        r = self.run_queue(cwd=self.a.ws)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("alpha", "a1")])
        self.assertNotIn("[alpha]", r.stdout)
        self.assertIn("a1: ran: passed", r.stdout)
        logs = sorted(
            p.name.rsplit("-", 1)[0]
            for p in (self.state / "alpha" / "workstation" / "logs").iterdir()
        )
        self.assertEqual(logs, ["await-submit-a1", "workstation-queue"])
        self.assertFalse((self.state / "workstation" / "logs").exists())
        self.assertFalse((self.state / "beta").exists())
        # --repo wins over the config file
        self.write_config(self.a.ws, self.b.ws)
        r = self.run_queue("--repo", str(self.b.ws))
        self.assertEqual(self.runs(), [("alpha", "a1"), ("beta", "b1")])


class FirstPassAndOverrun(MultiRepo):
    """The owner-directed fixtures of workstation-duration-pressure (2 December 2026)."""

    # MultiRepo's own tests are not run twice
    test_repositories_take_turns_one_run_each = None
    test_a_skipped_entry_does_not_spend_a_turn = None
    test_once_per_ready_commit_per_repository = None
    test_the_lock_refuses_a_second_runner_and_a_lone_waiter = None
    test_a_failed_recipe_does_not_stop_the_other_repository = None
    test_a_dirty_checkout_or_lost_origin_does_not_stop_the_other = None
    test_each_repository_runs_its_own_waiter_and_an_args_column = None
    test_single_repository_mode_is_unchanged = None

    def with_incident_tool(self, repo):
        (repo.dev / "frontier" / "tools").mkdir(parents=True, exist_ok=True)
        shutil.copy(
            HERE.parent / "frontier" / "tools" / "swarm.py",
            repo.dev / "frontier" / "tools" / "swarm.py",
        )
        repo.commit("incident tool")

    def incidents(self, repo):
        try:
            body = git(repo.dev, "fetch", "-q", "origin", "swarm/incidents", env=self.env)
        except subprocess.CalledProcessError:
            return {}
        body = git(repo.dev, "show", "FETCH_HEAD:incidents.json", env=self.env)
        return json.loads(body)

    def overrun_env(self, **extra):
        return {
            "WORKSTATION_OVERRUN_FACTOR": "2",
            "AWAIT_SUBMIT_WATCH_POLL": "1",
            "AWAIT_SUBMIT_RETRY_SECS": "0",
            **extra,
        }

    def test_first_pass_skips_attempted_pins_and_runs_new_ones(self):
        self.a.set_queue("a1", "a2")
        self.a.ready("a1")
        r = self.run_queue("--repo", str(self.a.ws))
        self.assertEqual(self.runs(), [("alpha", "a1")])
        # a2 gets its pin later; a1 is unchanged: only a2 runs, a1 starts no waiter
        self.a.ready("a2")
        r = self.run_queue("--repo", str(self.a.ws))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("alpha", "a1"), ("alpha", "a2")])
        self.assertIn("skipped 1 entry whose exact ready pin already ran here", r.stdout)
        self.assertEqual(
            len(list((self.state / "alpha" / "workstation" / "logs").glob("await-submit-a1-*"))), 1
        )
        # the end of each run is recorded beside its start
        mark = self.state / "alpha" / "workstation" / "ran" / f"a1-{self.a.head}"
        self.assertTrue((mark / "started").is_file())
        self.assertIn("exit 0", (mark / "exit").read_text())
        # a newer pin of a1 is genuine new work: it runs
        self.a.set_queue("a1", "a2")
        self.a.ready("a1")
        r = self.run_queue("--repo", str(self.a.ws))
        self.assertEqual(self.runs()[-1], ("alpha", "a1"))

    def test_an_attempt_without_a_recorded_end_is_reported_apart(self):
        self.a.set_queue("a1", "a2")
        self.a.ready("a1", "a2")
        # a1 was attempted here (an old-style marker, or a run that never returned)
        (self.state / "alpha" / "workstation" / "ran" / f"a1-{self.a.head}").mkdir(parents=True)
        r = self.run_queue("--repo", str(self.a.ws))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("alpha", "a2")])
        self.assertIn(f"attempted here with no recorded end (check its evidence; never rerun): a1@{self.a.head[:12]}", r.stdout)

    def test_hours_still_waits_for_an_unset_tag(self):
        # --hours keeps its meaning: an unset entry goes to its waiter, which waits for it
        self.a.set_queue("a1")
        self.write_config(self.a.ws)
        r = self.run_queue("--hours", "0")
        self.assertIn("a1: not ready: not run", r.stdout)
        self.assertEqual(self.runs(), [])

    def test_an_overrun_inscribes_one_incident_and_stops_nothing(self):
        self.with_incident_tool(self.a)
        self.a.set_queue("a1", extra="expect=1s")
        self.a.ready("a1")
        r = self.run_queue("--repo", str(self.a.ws), **self.overrun_env(FAKE_JUST_SLEEP="5"))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("alpha", "a1")])  # the run ran to its end
        logs = list((self.state / "alpha" / "workstation" / "logs").glob("await-submit-a1-*"))
        text = logs[0].read_text()
        self.assertIn("OVERDUE: a1 at", text)
        self.assertIn("OVERDUE incident inscribed", text)
        found = self.incidents(self.a)
        self.assertEqual(len(found), 1, found)
        (name, body), = found.items()
        self.assertIn("kind: workstation-overrun", body)
        self.assertIn(f"`a1` at `{self.a.head}`", body)
        self.assertIn("no outcome written yet: a suspected execution stall", body)
        self.assertIn("2 x its declared upper estimate", body)
        # the start notice carries the estimate; no failure, no overdue notice (it was inscribed)
        bodies = [c["body"] for c in self.calls("gh")]
        self.assertTrue(any("expected at most 1 min (expect=1s)" in b for b in bodies), bodies)
        self.assertFalse(any("Overdue" in b for b in bodies))
        # republishing the same report is a no-op: one report per run and threshold
        local = self.state / "alpha" / "workstation" / "incidents" / name
        again = subprocess.run(
            ["python3", str(self.a.ws / "frontier" / "tools" / "swarm.py"), "incidents", "record", str(local)],
            cwd=self.a.ws, env=self.env, capture_output=True, text=True, timeout=60,
        )
        git(self.a.ws, "checkout", "-q", "master", env=self.env)
        self.assertEqual(again.returncode, 0, again.stdout + again.stderr)
        self.assertEqual(len(self.incidents(self.a)), 1)
        # the machine lock is free once the runner is gone (the watcher kept no descriptor)
        with open(self.state / "workstation" / "queue.lock", "a") as f:
            fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)

    def test_a_finished_measurement_stuck_in_finalisation_is_told_apart(self):
        self.with_incident_tool(self.a)
        self.a.set_queue("a1", extra="expect=1s")
        self.a.ready("a1")
        r = self.run_queue(
            "--repo", str(self.a.ws),
            **self.overrun_env(FAKE_JUST_SLEEP="5", FAKE_JUST_OUTCOME="STOP: rule 2 slower"),
        )
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        (body,) = self.incidents(self.a).values()
        self.assertIn("measurements complete, outcome written in run directory run-1", body)
        self.assertIn("outcome: STOP: rule 2 slower", body)
        self.assertNotIn(str(self.tmp), body)  # no private paths in the public record

    def test_a_run_within_its_estimate_reports_nothing_and_leaves_promptly(self):
        import time
        self.with_incident_tool(self.a)
        self.a.set_queue("a1", extra="expect=10m")
        self.a.ready("a1")
        t = time.monotonic()
        r = self.run_queue("--repo", str(self.a.ws), **self.overrun_env(AWAIT_SUBMIT_WATCH_POLL="30"))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertLess(time.monotonic() - t, 25)  # the watcher held no pipe open
        self.assertEqual(self.incidents(self.a), {})

    def test_no_estimate_or_a_malformed_one_means_no_watcher(self):
        self.a.set_queue("a1", extra="expect=25")  # no unit
        self.a.ready("a1")
        self.a.set_queue("a1", "a2", extra="")
        self.a.ready("a1", "a2")
        (self.a.dev / "bench" / "workstation-queue.txt").write_text(
            "# repo: lmmx/alpha\n# channel: 11\na1  master  expect=25  x\na2  master  x\n"
        )
        self.a.head = self.a.commit("queue")
        self.a.ready("a1", "a2")
        r = self.run_queue("--repo", str(self.a.ws), **self.overrun_env(FAKE_JUST_SLEEP="3"))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        logs = self.state / "alpha" / "workstation" / "logs"
        self.assertIn("expect= is malformed", next(logs.glob("await-submit-a1-*")).read_text())
        self.assertIn("no expect= on the queue line", next(logs.glob("await-submit-a2-*")).read_text())
        self.assertFalse((self.state / "alpha" / "workstation" / "incidents").exists())

    def test_without_the_incident_record_it_falls_back_to_the_channel(self):
        # a repository without frontier/tools/swarm.py (another repository served by the machine)
        self.a.set_queue("a1", extra="args=x expect=1s")
        self.a.ready("a1")
        r = self.run_queue("--repo", str(self.a.ws), **self.overrun_env(FAKE_JUST_SLEEP="5"))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual([c["args"] for c in self.calls("just")], [["submit", "a1", "x"]])
        bodies = [c["body"] for c in self.calls("gh")]
        self.assertEqual(sum("Overdue (incident record unavailable)" in b for b in bodies), 1)
        self.assertEqual(self.incidents(self.a), {})
        kept = list((self.state / "alpha" / "workstation" / "incidents").iterdir())
        self.assertEqual(len(kept), 1)

    def test_an_overrun_without_a_declared_repo_still_reports(self):
        # the incident's identity falls back to the checkout's repository name: a queue with no
        # "# repo:" line must not abort the watcher under set -u (the global $name was shadowed)
        self.with_incident_tool(self.a)
        (self.a.dev / "bench" / "workstation-queue.txt").write_text(
            "# channel: 11\na1  master  expect=1s  x\n"
        )
        self.a.head = self.a.commit("queue")
        self.a.ready("a1")
        # the workstation's checkout carries the same queue (its clone predates this commit)
        git(self.a.ws, "pull", "-q", "--ff-only", env=self.env)
        r = self.run_queue("--repo", str(self.a.ws), **self.overrun_env(FAKE_JUST_SLEEP="5"))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        text = next((self.state / "alpha" / "workstation" / "logs").glob("await-submit-a1-*")).read_text()
        self.assertNotIn("unbound variable", text)
        self.assertIn("OVERDUE incident inscribed", text)
        self.assertEqual(len(self.incidents(self.a)), 1)


if __name__ == "__main__":
    unittest.main()
