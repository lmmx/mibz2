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

from test_cooperative import Cooperative as Cooperative

HERE = Path(__file__).resolve().parent
SCRIPTS = ("run-queue.sh", "await-submit.sh", "submit.sh", "bundle.sh")

# just's stand-in: logs its arguments, its checkout and whether the machine lock was free to a
# newcomer (it must not be: the runner holds it); exits 3 in a checkout under FAKE_JUST_FAIL
FAKE_JUST = r"""#!/usr/bin/env python3
import fcntl, json, os, sys, subprocess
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
hook = os.environ.get("FAKE_AFTER_RUN")
if hook:
    subprocess.run(["bash", hook, sys.argv[2]], check=True)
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

    def commit(self, msg):
        git(self.dev, "add", "-A", env=self.env)
        git(self.dev, "commit", "-q", "--allow-empty", "-m", msg, env=self.env)
        git(self.dev, "push", "-q", "origin", "HEAD:master", env=self.env)
        return git(self.dev, "rev-parse", "HEAD", env=self.env)

    def set_queue(self, *recipes):
        lines = ["# the queue", f"# repo: lmmx/{self.name}", f"# channel: {self.channel}"]
        lines += [f"{r}  master  measures {r}" for r in recipes]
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

    def test_refresh_after_execution_removes_stale_work(self):
        self.a.set_queue("first", "removed", "last")
        self.a.ready("first", "removed", "last")
        hook = self.tmp / "change.sh"
        hook.write_text(
            f"if [[ $1 == first ]]; then\ncd {self.a.dev}\n"
            "sed -i '/^removed /d' bench/workstation-queue.txt\n"
            "git add . && git commit -qm removal && git push -q origin HEAD:master\nfi\n"
        )
        r = self.run_queue("--repo", str(self.a.ws), FAKE_AFTER_RUN=str(hook))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("alpha", "first"), ("alpha", "last")])

    def test_idle_poll_default_override_and_finite_wait(self):
        clock = self.tmp / "clock"
        clock.write_text("0")
        fake = self.tmp / "bin"
        real_date = shutil.which("date")
        (fake / "date").write_text(
            f'#!/bin/bash\nif [[ $1 == +%s ]]; then cat {clock}; else exec {real_date} "$@"; fi\n'
        )
        (fake / "sleep").write_text(
            f'#!/bin/bash\necho "$1" >> {self.tmp}/sleeps\necho $(( $(cat {clock}) + $1 )) > {clock}\n'
        )
        for name in ("date", "sleep"):
            (fake / name).chmod(0o755)
        for override, expected in ((None, [60, 12]), (30, [30, 30, 12])):
            clock.write_text("0")
            sleeps = self.tmp / "sleeps"
            sleeps.unlink(missing_ok=True)
            extra = {} if override is None else {"RUN_QUEUE_POLL": str(override)}
            r = self.run_queue("--repo", str(self.a.ws), "--wait", "0.02", **extra)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            self.assertEqual(list(map(int, sleeps.read_text().split())), expected)

    def fake_clock(self, hook=""):
        """date +%s and sleep stand-ins: sleeping advances a clock file and runs `hook` (bash)"""
        clock = self.tmp / "clock"
        clock.write_text("0")
        fake = self.tmp / "bin"
        real_date = shutil.which("date")
        (fake / "date").write_text(
            f'#!/bin/bash\nif [[ $1 == +%s ]]; then cat {clock}; else exec {real_date} "$@"; fi\n'
        )
        (fake / "sleep").write_text(
            f"#!/bin/bash\necho $(( $(cat {clock}) + $1 )) > {clock}\n"
            f"n=$(( $(cat {self.tmp}/naps 2>/dev/null || echo 0) + 1 )); echo $n > {self.tmp}/naps\n"
            + hook
        )
        for name in ("date", "sleep"):
            (fake / name).chmod(0o755)

    def publish_receipts(self, repo, attempts):
        """An evidence branch on repo's origin holding `attempts`: (recipe, pin, events), each
        event "started", ("ended", exit) or "evidence"."""
        work = self.tmp / f"{repo.name}-evidence"
        git(self.tmp, "init", "-q", "-b", "evidence", str(work))
        for n, (recipe, pin, events) in enumerate(attempts):
            attempt = f"{recipe}/20261206T1{n:05d}Z-{pin[:12]}"
            d = work / "receipts" / attempt
            d.mkdir(parents=True)
            for ev in events:
                name, extra = (ev, {}) if isinstance(ev, str) else (ev[0], {"exit": ev[1]})
                body = {"attempt": attempt, "event": name, "schema": 1, **extra}
                if name == "started":
                    body.update(recipe=recipe, pin=pin)
                (d / f"{name}.json").write_text(json.dumps(body, indent=1) + "\n")
        git(work, "add", "-A", env=self.env)
        git(work, "commit", "-qm", "receipts", env=self.env)
        git(work, "push", "-q", str(repo.origin), "evidence", env=self.env)

    def test_receipts_distinguish_completed_failed_missing_and_unended(self):
        names = ("done", "bad", "lost", "stuck", "fresh", "held", "unset")
        self.a.set_queue(*names)
        self.a.ready(*names[:-1])
        git(self.a.dev, "tag", "hold/held", env=self.env)
        git(self.a.dev, "push", "-q", "origin", "refs/tags/hold/held", env=self.env)
        h = self.a.head
        self.publish_receipts(
            self.a,
            [
                ("done", h, ["started", ("ended", 0), "evidence"]),
                ("bad", h, ["started", ("ended", 1), "evidence"]),
                ("lost", h, ["started", ("ended", 0)]),
                ("stuck", h, ["started"]),
            ],
        )
        r = self.run_queue("--repo", str(self.a.ws))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("alpha", "fresh")])
        out = r.stdout
        self.assertIn(
            "state: 1 runnable, 1 unended, 1 missing evidence, 1 failed, 1 completed, 1 held, 1 not ready",
            out,
        )
        self.assertIn(
            f"unended (started with no end receipt: inspect the run and its publication; never retried): stuck@{h[:12]}",
            out,
        )
        self.assertIn(
            f"missing evidence (ended 0 with no evidence receipt: recover the publication; never retried): lost@{h[:12]}",
            out,
        )
        self.assertIn(
            f"failed (ended non-zero (exact-pin outcome in its receipts); never retried): bad@{h[:12]}",
            out,
        )
        # the run moves fresh to ran here (its waiter publishes no receipts in this queue)
        self.assertIn(f"fresh: runnable@{h[:12]} -> ran-here@{h[:12]}", out)
        self.assertIn(
            "queue state: 1 unended, 1 missing evidence, 1 failed, 1 completed, 1 ran here", out
        )
        # nothing done is named one line per entry: done appears in no line of its own
        self.assertNotIn("done@", out)

    def test_an_idle_wait_logs_changes_and_a_heartbeat_not_every_check(self):
        self.a.set_queue("old", "later")
        self.a.ready("old")
        self.assertEqual(self.run_queue("--repo", str(self.a.ws)).returncode, 0)
        self.fake_clock(
            f"if [[ $n == 4 ]]; then cd {self.a.dev} && git tag hold/later && git push -q origin --tags; fi\n"
        )
        # 10 checks a minute apart, a heartbeat every 3 minutes of no change
        r = self.run_queue(
            "--repo", str(self.a.ws), "--wait", str(10 / 60), RUN_QUEUE_HEARTBEAT="180"
        )
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        out = r.stdout
        self.assertEqual(int((self.tmp / "naps").read_text()), 10)
        self.assertEqual(self.runs(), [("alpha", "old")])
        # the summary once at the start, then only the change at check 4 and its new summary
        self.assertEqual(
            out.count("] state: 1 ran here without a remote receipt, 1 not ready"), 1, out
        )
        self.assertEqual(out.count("later: not-ready -> held"), 1, out)
        self.assertEqual(out.count("] state: 1 ran here without a remote receipt, 1 held"), 1, out)
        # heartbeats 3 minutes after the start (check 3) and after the change (checks 7, 10)
        beats = [line for line in out.splitlines() if "no change since" in line]
        self.assertEqual(
            [b.split("no change since ")[1][:8] for b in beats],
            ["00:00:00", "00:04:00", "00:04:00"],
            out,
        )
        self.assertEqual(out.count("]   state: "), 3, out)  # each heartbeat's one summary
        self.assertEqual(len(out.splitlines()), 17, out)  # not one line per entry per check

    def test_an_unreadable_origin_is_logged_when_it_fails_and_when_it_recovers(self):
        self.a.set_queue("a1")
        away = self.a.origin.with_suffix(".away")
        self.fake_clock(
            f"if [[ $n == 1 ]]; then mv {self.a.origin} {away}; fi\n"
            f"if [[ $n == 4 ]]; then mv {away} {self.a.origin}; fi\n"
        )
        r = self.run_queue(
            "--repo", str(self.a.ws), "--wait", str(6 / 60), RUN_QUEUE_HEARTBEAT="120"
        )
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        out = r.stdout
        self.assertEqual(out.count("could not fetch master; left out of this pass"), 1, out)
        self.assertEqual(out.count("origin read again, after 3 failed checks"), 1, out)
        self.assertIn("origin unreadable since", out)  # the heartbeat names it while it lasts
        self.assertNotIn("left out of this pass\n", out.split("origin read again", 1)[1])

    def test_selected_pin_movement_refused_by_waiter(self):
        self.a.set_queue("a1")
        self.a.ready("a1")
        r = subprocess.run(
            ["bash", str(HERE / "await-submit.sh"), "a1", "master", "--no-suspend", "--hours", "0"],
            cwd=self.a.ws,
            env={**self.env, "WORKSTATION_EXPECTED_PIN": "f" * 40},
            capture_output=True,
            text=True,
            timeout=20,
        )
        self.assertEqual(r.returncode, 5, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [])

    def test_new_work_and_hold_observed_at_next_boundary(self):
        self.a.set_queue("first", "held", "last")
        self.a.ready("first", "held", "last")
        hook = self.tmp / "arrive.sh"
        hook.write_text(
            f"if [[ $1 == first ]]; then\ncd {self.a.dev}\n"
            "sed -i '/^last /i new master new measurement' bench/workstation-queue.txt\n"
            "git add . && git commit -qm arrival && git push -q origin HEAD:master\n"
            "git tag ready/new && git tag hold/held && git push -q origin --tags\nfi\n"
        )
        r = self.run_queue("--repo", str(self.a.ws), FAKE_AFTER_RUN=str(hook))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("alpha", "first"), ("alpha", "new"), ("alpha", "last")])

    def test_cooperative_demo_yields_and_resumes_with_bounded_short_allowance(self):
        for name in ("cooperative.py", "cooperative_probe.py", "receipt.sh"):
            shutil.copy(HERE / name, self.a.dev / "bench" / name)
        plans = self.a.dev / "bench" / "cooperative"
        plans.mkdir()
        shutil.copy(HERE / "cooperative/bench-cooperative-demo.json", plans)
        (self.a.dev / ".gitignore").write_text("target/\n")
        (self.a.dev / "bench/workstation-queue.txt").write_text(
            "# repo: lmmx/alpha\n# receipts: evidence\n"
            "bench-cooperative-demo master balanced demo\n"
            "short1 master short\nshort2 master short\n"
        )
        self.a.head = self.a.commit("registered balanced demo")
        self.a.ready("bench-cooperative-demo", "short1", "short2")
        r = self.run_queue("--repo", str(self.a.ws))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        dispatches = [
            line.split("] == ", 1)[1].split()[1]
            for line in r.stdout.splitlines()
            if "] == " in line
        ]
        self.assertEqual(
            dispatches,
            [
                "bench-cooperative-demo",
                "short1",
                "bench-cooperative-demo",
                "short2",
                "bench-cooperative-demo",
            ],
        )
        state = (
            self.state
            / "alpha/workstation/ran"
            / f"bench-cooperative-demo-{self.a.head}"
            / "batches"
        )
        self.assertTrue((state / "complete").exists(), r.stdout + r.stderr)
        # a yielded batch reads as pending, and the finished attempt as completed
        self.assertIn(f"bench-cooperative-demo: runnable@{self.a.head[:12]} -> pending@", r.stdout)
        self.assertIn(f"bench-cooperative-demo: pending@{self.a.head[:12]} -> completed@", r.stdout)
        self.assertEqual(len(list(state.glob("batch-*.json"))), 3)
        before = list(state.glob("batch-*.json"))
        again = self.run_queue("--repo", str(self.a.ws))
        self.assertEqual(again.returncode, 0, again.stdout + again.stderr)
        self.assertEqual(list(state.glob("batch-*.json")), before)
        evidence_paths = git(self.a.origin, "ls-tree", "-r", "--name-only", "evidence").splitlines()
        demo_receipts = [
            name for name in evidence_paths if name.startswith("receipts/bench-cooperative-demo/")
        ]
        self.assertEqual(len([name for name in demo_receipts if name.endswith("started.json")]), 1)
        self.assertEqual(len([name for name in demo_receipts if name.endswith("evidence.json")]), 1)
        self.assertEqual(len([name for name in demo_receipts if name.endswith("ended.json")]), 1)
        self.assertEqual(len([name for name in evidence_paths if name.endswith(".tar.gz")]), 3)
        # Loss of local markers is not permission to repeat a remote attempted pin.
        shutil.rmtree(state.parent)
        recovered = self.run_queue("--repo", str(self.a.ws))
        self.assertNotIn("] == ", recovered.stdout)
        # the stand-in short recipes end 0 without a bundle: their receipts say so
        self.assertIn("state: 2 missing evidence, 1 completed", recovered.stdout)
        self.assertIn("recover the publication; never retried): short1@", recovered.stdout)

    def test_pending_long_jobs_progress_under_new_short_arrivals(self):
        waiter = r"""#!/bin/bash
recipe=$1
mark="$XDG_STATE_HOME/alpha/workstation/ran/$recipe-$WORKSTATION_EXPECTED_PIN"
mkdir -p "$mark"
echo "$recipe" >> "$BATCH_LOG"
if [[ $recipe == long-* ]]; then
  n=$(cat "$mark/count" 2>/dev/null || echo 0)
  n=$((n+1)); echo "$n" > "$mark/count"
  if ((n<3)); then touch "$mark/resumable"; exit 75; fi
  rm -f "$mark/resumable"
else
  n=${recipe#short}; n=$((n+1))
  if ((n<=6)); then
    cd "$QUEUE_DEV" || exit 1
    sed -i "1i short$n master new arrival" bench/workstation-queue.txt
    git add . && git commit -qm arrival && git push -q origin HEAD:master
    git tag "ready/short$n" && git push -q origin "ready/short$n"
  fi
fi
exit 0
"""
        (self.a.dev / "bench/await-submit.sh").write_text(waiter)
        self.a.set_queue("long-a", "long-b", "short0")
        self.a.ready("long-a", "long-b", "short0")
        log = self.tmp / "batch-turns"
        result = self.run_queue(
            "--repo", str(self.a.ws), BATCH_LOG=str(log), QUEUE_DEV=str(self.a.dev)
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        turns = log.read_text().splitlines()
        self.assertEqual(
            turns[:9],
            # admission versus advancement: A1 B1 A2 C1 B2 D1 A3 E1 B3
            [
                "long-a",
                "long-b",
                "long-a",
                "short0",
                "long-b",
                "short1",
                "long-a",
                "short2",
                "long-b",
            ],
        )
        self.assertEqual(turns.count("long-a"), 3)
        self.assertEqual(turns.count("long-b"), 3)
        self.assertLess(
            max(i for i, name in enumerate(turns) if name == "long-b"), turns.index("short6")
        )

    # A waiter stand-in for the cooperative lifecycle: coop-* recipes yield (exit 75, resumable
    # marker) until their COOP_BATCHES-th turn; FAKE_HOOK runs after every turn with the recipe
    # and its turn number, to publish arrivals or holds mid-run.
    COOP_WAITER = r"""#!/bin/bash
recipe=$1
mark="$XDG_STATE_HOME/alpha/workstation/ran/$recipe-$WORKSTATION_EXPECTED_PIN"
mkdir -p "$mark"
echo "$recipe" >> "$BATCH_LOG"
n=$(cat "$mark/count" 2>/dev/null || echo 0); n=$((n+1)); echo "$n" > "$mark/count"
[[ -f $mark/receipt ]] || echo "$recipe/20261203T170000Z-${WORKSTATION_EXPECTED_PIN:0:12} 2026-12-03T17:00:00Z" > "$mark/receipt"
[[ -n ${FAKE_HOOK:-} ]] && (cd "$QUEUE_DEV" && bash "$FAKE_HOOK" "$recipe" "$n")
if [[ $recipe == coop-* ]] && ((n < ${COOP_BATCHES:-3})); then touch "$mark/resumable"; exit 75; fi
rm -f "$mark/resumable"
exit 0
"""

    def coop_queue(self, lines, ready, receipts=False):
        (self.a.dev / "bench/await-submit.sh").write_text(self.COOP_WAITER)
        meta = "# repo: lmmx/alpha\n" + ("# receipts: evidence\n" if receipts else "")
        (self.a.dev / "bench/workstation-queue.txt").write_text(meta + "\n".join(lines) + "\n")
        if receipts:
            shutil.copy(HERE / "receipt.sh", self.a.dev / "bench" / "receipt.sh")
        self.a.head = self.a.commit("queue")
        self.a.ready(*ready)

    def coop_run(self, hook="", **env):
        log = self.tmp / "turns"
        log.unlink(missing_ok=True)
        hook_file = self.tmp / "hook.sh"
        hook_file.write_text(hook)
        r = self.run_queue(
            "--repo",
            str(self.a.ws),
            BATCH_LOG=str(log),
            QUEUE_DEV=str(self.a.dev),
            FAKE_HOOK=str(hook_file) if hook else "",
            **env,
        )
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        return (log.read_text().splitlines() if log.exists() else []), r.stdout

    ARRIVE = r"""recipe=$1 n=$2
arrive() {
  sed -i "\$a $1 master cooperative arrival" bench/workstation-queue.txt
  git add . && git commit -qm "arrival $1" && git push -q origin HEAD:master
  git tag "ready/$1" && git push -q origin "ready/$1"
}
"""

    def test_fresh_cooperative_arrivals_cannot_starve_pending_work(self):
        # Fifth-assessment counterexample: each fresh arrival yields. Previously every yield
        # restored the fresh allowance (A1 F1 F2 F3 F4 ...); now A advances every other turn.
        hook = (
            self.ARRIVE
            + r"""
if ((n == 1)); then
  case $recipe in
    coop-a) arrive coop-f1 ;;
    coop-f[1-3]) arrive "coop-f$(( ${recipe#coop-f} + 1 ))" ;;
  esac
fi
"""
        )
        self.coop_queue(["coop-a master long cooperative"], ["coop-a"])
        turns, _ = self.coop_run(hook)
        self.assertEqual(
            turns[:7], ["coop-a", "coop-f1", "coop-a", "coop-f2", "coop-f1", "coop-f3", "coop-a"]
        )
        for name in ("coop-a", "coop-f1", "coop-f2", "coop-f3", "coop-f4"):
            self.assertEqual(turns.count(name), 3, turns)
        # between two fresh admissions while work is pending there is always an advancement
        firsts = [i for i, t in enumerate(turns) if turns[:i].count(t) == 0]
        for x, y in zip(firsts[1:], firsts[2:]):
            self.assertGreater(y - x, 1, turns)

    def test_short_estimate_preferred_at_boundary_with_passover_bound(self):
        lines = [
            "coop-a master long cooperative",
            "unknown1 master no estimate",
            "long1 master expect=60m long atomic",
            "short1 master expect=2m short",
        ]
        ready = ["coop-a", "unknown1", "long1", "short1"]
        self.coop_queue(lines, ready)
        turns, _ = self.coop_run()
        self.assertEqual(turns, ["coop-a", "short1", "coop-a", "long1", "coop-a", "unknown1"])
        # a lower bound on pass-overs: the unknown (long) estimate goes first once passed over
        for d in ("alpha",):
            shutil.rmtree(self.state / d / "workstation" / "ran")
        self.a.head = self.a.commit("again")
        self.a.ready(*ready)
        turns, _ = self.coop_run(RUN_QUEUE_MAX_PASSOVER="1")
        self.assertEqual(turns, ["coop-a", "short1", "coop-a", "unknown1", "coop-a", "long1"])

    def test_legacy_order_without_pending_cooperative_work(self):
        self.coop_queue(
            ["long1 master expect=60m a", "short1 master expect=1m b"], ["long1", "short1"]
        )
        turns, _ = self.coop_run()
        self.assertEqual(turns, ["long1", "short1"])

    def test_restart_reconstructs_pending_attempts_oldest_first(self):
        self.coop_queue(
            ["fresh-x master fresh", "coop-b master cooperative", "coop-a master cooperative"],
            ["fresh-x", "coop-b", "coop-a"],
        )
        ran = self.state / "alpha/workstation/ran"
        for i, name in enumerate(("coop-a", "coop-b")):  # a yielded before b, then the runner died
            mark = ran / f"{name}-{self.a.head}"
            mark.mkdir(parents=True)
            (mark / "count").write_text("1")
            (mark / "resumable").touch()
            os.utime(mark / "resumable", (1_000_000 + i, 1_000_000 + i))
        turns, out = self.coop_run()
        self.assertIn("resuming pending cooperative attempt coop-a", out)
        self.assertEqual(turns, ["coop-a", "fresh-x", "coop-b", "coop-a", "coop-b"])

    def test_hold_between_batches_suspends_once_and_resumes_same_pin(self):
        hook = r"""recipe=$1
if [[ $recipe == short1 ]]; then git tag hold/coop-a && git push -q origin hold/coop-a; fi
"""
        self.coop_queue(
            ["coop-a master cooperative", "short1 master short"],
            ["coop-a", "short1"],
            receipts=True,
        )
        turns, out = self.coop_run(hook)
        self.assertEqual(turns, ["coop-a", "short1"])
        self.assertIn("suspended between batches (held)", out)
        attempt = f"coop-a/20261203T170000Z-{self.a.head[:12]}"
        rec = json.loads(git(self.a.origin, "show", f"evidence:receipts/{attempt}/suspended.json"))
        self.assertEqual((rec["reason"], rec["pin"]), ("held", self.a.head))
        turns, out = self.coop_run()  # still held: no dispatch, no second receipt
        self.assertEqual(turns, [])
        self.assertNotIn("suspended between batches", out)
        git(self.a.dev, "push", "-q", "origin", ":refs/tags/hold/coop-a", env=self.env)
        git(self.a.dev, "tag", "-d", "hold/coop-a", env=self.env)
        turns, out = self.coop_run()  # lifted: the same attempt resumes at the same pin
        self.assertEqual(turns, ["coop-a", "coop-a"])
        self.assertIn("resuming pending cooperative attempt coop-a", out)

    def test_moved_ready_pin_suspends_pending_attempt(self):
        hook = r"""recipe=$1
if [[ $recipe == short1 ]]; then
  git commit -q --allow-empty -m newer && git push -q origin HEAD:master
  git tag -f ready/coop-a && git push -q -f origin ready/coop-a
fi
"""
        self.coop_queue(
            ["coop-a master cooperative", "short1 master short"],
            ["coop-a", "short1"],
            receipts=True,
        )
        turns, out = self.coop_run(hook)
        self.assertIn("suspended between batches (moved)", out)
        # the new pin is a new experiment: a fresh attempt, never the old one's batches
        self.assertEqual(turns, ["coop-a", "short1", "coop-a", "coop-a", "coop-a"])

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
        # again: nothing runs at the same commits
        r = self.run_queue()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(len(self.calls("just")), 2)
        self.assertNotIn("bench-x: refused", r.stdout)
        self.assertIn("[alpha] state: 1 ran here without a remote receipt", r.stdout)
        self.assertIn("[beta] state: 1 ran here without a remote receipt", r.stdout)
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


if __name__ == "__main__":
    unittest.main()
