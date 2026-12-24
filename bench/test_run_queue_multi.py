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
import fcntl, json, os, sys, subprocess, time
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


class ScratchRepos(unittest.TestCase):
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


class MultiRepo(ScratchRepos):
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
        self.assertIn("attempted remotely", recovered.stdout)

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

    def probe_during(self, recipe):
        """A hook for a recipe's run: asks the waiting probe its run was given, as the
        cooperative batch runner does at a batch past batch_seconds, and keeps the answer."""
        hook = self.tmp / "probe-hook.sh"
        hook.write_text(
            f"if [[ $1 == {recipe} ]]; then\n"
            f"$WORKSTATION_WAITING_PROBE > {self.tmp}/probe.out 2> {self.tmp}/probe.err\n"
            f"echo $? > {self.tmp}/probe.code\nfi\n"
        )
        return hook

    def probe_answer(self):
        return (
            int((self.tmp / "probe.code").read_text()),
            (self.tmp / "probe.out").read_text().splitlines(),
        )

    def test_waiting_probe_names_other_ready_entries_across_repositories(self):
        self.a.set_queue("a1", "a2", "a3")
        self.a.ready("a1", "a2", "a3")
        git(self.a.dev, "tag", "hold/a3", env=self.env)
        git(self.a.dev, "push", "-q", "origin", "refs/tags/hold/a3", env=self.env)
        self.b.set_queue("b1")
        self.b.ready("b1")
        self.write_config(self.a.ws, self.b.ws)
        r = self.run_queue(FAKE_AFTER_RUN=str(self.probe_during("a1")))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        code, lines = self.probe_answer()
        # the asking attempt and the held entry are left out; the rest are waiting
        self.assertEqual(code, 0, (self.tmp / "probe.err").read_text())
        # another repository's entries are counted, never named (the answer is published in
        # the asking repository's evidence)
        self.assertEqual(lines, [f"alpha a2 {self.a.head}", "1 entry in another served repository"])
        # the probe took no lock and ran nothing: the runs are the queue's own
        self.assertEqual(self.runs(), [("alpha", "a1"), ("beta", "b1"), ("alpha", "a2")])

    def test_waiting_probe_answers_none_when_nothing_else_is_ready(self):
        self.a.set_queue("a1", "a2")
        self.a.ready("a1")
        r = self.run_queue("--repo", str(self.a.ws), FAKE_AFTER_RUN=str(self.probe_during("a1")))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.probe_answer(), (1, []))

    def test_waiting_probe_leaves_out_the_asking_attempt_by_name(self):
        # with no ran/ marker to hide it, the asking attempt is left out by
        # WORKSTATION_QUEUE_CURRENT alone; any other runnable entry is still named
        self.a.set_queue("a1", "a2")
        self.a.ready("a1", "a2")
        probe = lambda current: subprocess.run(
            ["bash", str(HERE / "run-queue.sh"), "--waiting-probe"],
            cwd=self.tmp,
            capture_output=True,
            text=True,
            timeout=120,
            env={
                **self.env,
                "WORKSTATION_QUEUE_REPOS": f"{self.a.ws}\n",
                "WORKSTATION_QUEUE_CURRENT": current,
            },
        )
        r = probe(f"{self.a.ws} a1 {self.a.head}")
        self.assertEqual(
            (r.returncode, r.stdout.splitlines()), (0, [f"alpha a2 {self.a.head}"]), r.stderr
        )
        git(self.a.dev, "tag", "hold/a2", env=self.env)
        git(self.a.dev, "push", "-q", "origin", "refs/tags/hold/a2", env=self.env)
        r = probe(f"{self.a.ws} a1 {self.a.head}")
        self.assertEqual((r.returncode, r.stdout), (1, ""), r.stderr)
        # a different pin of the same recipe is not the asking attempt
        r = probe(f"{self.a.ws} a1 {'f' * 40}")
        self.assertEqual(
            (r.returncode, r.stdout.splitlines()), (0, [f"alpha a1 {self.a.head}"]), r.stderr
        )

    def test_waiting_probe_cannot_tell_without_its_repositories(self):
        r = subprocess.run(
            ["bash", str(HERE / "run-queue.sh"), "--waiting-probe"],
            cwd=self.tmp,
            env=self.env,
            capture_output=True,
            text=True,
            timeout=60,
        )
        self.assertEqual(r.returncode, 2, r.stdout + r.stderr)
        self.assertEqual(r.stdout, "")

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
        self.assertIn("attempted", r.stdout)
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


class IdleDiagnostics(ScratchRepos):
    """Under --wait the runner refreshes every poll; what it says must change only when the
    queue's picture does (claim workstation-queue-idle-diagnostics)."""

    def fake_clock(self, hook=None):
        clock = self.tmp / "clock"
        clock.write_text("0")
        fake = self.tmp / "bin"
        real_date = shutil.which("date")
        (fake / "date").write_text(
            f'#!/bin/bash\nif [[ $1 == +%s ]]; then cat {clock}; else exec {real_date} "$@"; fi\n'
        )
        call = f"bash {hook} $(wc -l < {self.tmp}/sleeps)\n" if hook else ""
        (fake / "sleep").write_text(
            f'#!/bin/bash\necho "$1" >> {self.tmp}/sleeps\n{call}'
            f"echo $(( $(cat {clock}) + $1 )) > {clock}\n"
        )
        for name in ("date", "sleep"):
            (fake / name).chmod(0o755)

    def publish_receipts(self, repo, receipts):
        """An evidence branch on repo's origin with receipts/<recipe>/<attempt>/<kind>.json."""
        ev = self.tmp / f"{repo.name}-evidence"
        git(self.tmp, "clone", "-q", str(repo.origin), str(ev), env=self.env)
        git(ev, "checkout", "-q", "--orphan", "evidence", env=self.env)
        git(ev, "rm", "-rqf", "--ignore-unmatch", ".", env=self.env)
        for (recipe, stamp, kind), body in receipts.items():
            d = ev / "receipts" / recipe / f"{stamp}-{repo.head[:12]}"
            d.mkdir(parents=True, exist_ok=True)
            (d / f"{kind}.json").write_text(json.dumps(body) + "\n")
        git(ev, "add", "-A", env=self.env)
        git(ev, "commit", "-qm", "receipts", env=self.env)
        git(ev, "push", "-q", "origin", "evidence", env=self.env)

    def test_terminal_entry_reported_once_across_idle_polls(self):
        self.fake_clock()
        self.a.set_queue("done1")
        self.a.ready("done1")
        first = self.run_queue("--repo", str(self.a.ws))
        self.assertEqual(self.runs(), [("alpha", "done1")], first.stdout)
        r = self.run_queue("--repo", str(self.a.ws), "--wait", "0.05")  # four 60 s polls
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertGreaterEqual(len((self.tmp / "sleeps").read_text().split()), 3)
        self.assertEqual(self.runs(), [("alpha", "done1")])
        lines = [x for x in r.stdout.splitlines() if "done1@" in x]
        self.assertEqual(len(lines), 1, r.stdout)
        self.assertIn("attempted on this machine with no published receipt", lines[0])
        idle = [x for x in r.stdout.splitlines() if "idle, nothing runnable" in x]
        self.assertEqual(len(idle), 1, r.stdout)
        self.assertIn("1 local unpublished", idle[0])

    def test_unchanged_idle_summary_repeats_only_at_the_heartbeat(self):
        self.fake_clock()
        self.a.set_queue("waiting")
        r = self.run_queue("--repo", str(self.a.ws), "--wait", "0.1", RUN_QUEUE_HEARTBEAT="180")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        idle = [x for x in r.stdout.splitlines() if "idle, nothing runnable" in x]
        # 360 s of polls: the first summary, then one per 180 s heartbeat
        self.assertEqual(len(idle), 3, r.stdout)
        self.assertTrue(all("1 not ready" in x for x in idle), idle)

    def test_remote_attempts_classified_by_their_receipts(self):
        self.a.set_queue("ev", "fl", "up", "ue", "fresh")
        self.a.ready("ev", "fl", "up", "ue", "fresh")
        pin = self.a.head
        started = lambda r: {"event": "started", "recipe": r, "pin": pin}  # noqa: E731
        self.publish_receipts(
            self.a,
            {
                ("ev", "20261201T000000Z", "started"): started("ev"),
                ("ev", "20261201T000000Z", "evidence"): {"event": "evidence"},
                ("ev", "20261201T000000Z", "ended"): {"event": "ended", "exit": 0},
                ("fl", "20261201T000000Z", "started"): started("fl"),
                ("fl", "20261201T000000Z", "ended"): {"event": "ended", "exit": 3},
                ("up", "20261201T000000Z", "started"): started("up"),
                ("up", "20261201T000000Z", "ended"): {"event": "ended", "exit": 0},
                ("ue", "20261201T000000Z", "started"): started("ue"),
            },
        )
        r = self.run_queue("--repo", str(self.a.ws))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("alpha", "fresh")])
        out = r.stdout
        self.assertIn(f"ev@{pin[:12]} completed: evidence published (receipts/ev/", out)
        self.assertIn(f"fl@{pin[:12]} attempted remotely and failed (exit 3)", out)
        self.assertIn(f"up@{pin[:12]} attempted remotely, ended 0 with no evidence receipt", out)
        self.assertIn(f"ue@{pin[:12]} attempted remotely with no ended receipt", out)

    def test_hold_lift_and_completion_reported_at_each_change(self):
        hook = self.tmp / "lift.sh"
        hook.write_text(
            f"if [[ $1 == 1 ]]; then cd {self.a.dev} && git tag -d hold/h1 >/dev/null "
            "&& git push -q origin :refs/tags/hold/h1; fi\n"
        )
        self.fake_clock(hook)
        self.a.set_queue("h1")
        self.a.ready("h1")
        git(self.a.dev, "tag", "hold/h1", env=self.env)
        git(self.a.dev, "push", "-q", "origin", "refs/tags/hold/h1", env=self.env)
        r = self.run_queue("--repo", str(self.a.ws), "--wait", "0.05")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("alpha", "h1")], r.stdout)
        out = r.stdout.splitlines()
        self.assertTrue(any("idle, nothing runnable: [alpha] 1 held" in x for x in out), r.stdout)
        self.assertIn("runnable", "\n".join(x for x in out if "h1@" in x))
        self.assertEqual(
            len([x for x in out if "h1@" in x and "attempted on this machine" in x]), 1, r.stdout
        )

    def test_unreadable_origin_reported_once_and_on_recovery(self):
        moved = self.tmp / "moved.git"
        hook = self.tmp / "break.sh"
        hook.write_text(
            f"[[ $1 == 1 ]] && mv {self.a.origin} {moved}\n"
            f"[[ $1 == 4 ]] && mv {moved} {self.a.origin}\ntrue\n"
        )
        self.fake_clock(hook)
        self.a.set_queue("idle1")
        r = self.run_queue("--repo", str(self.a.ws), "--wait", "0.1")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        out = r.stdout
        self.assertEqual(out.count("left out until it can be read"), 1, out)
        self.assertEqual(out.count("readable again"), 1, out)
        self.assertIn("unreadable (could not fetch master: fatal:", out)
        self.assertNotIn("Could not read from remote repository", out)  # git's own lines, once only


class OverrunObserver(ScratchRepos):
    """Exact-pin observations on scratch remotes; no workstation execution or dispatch."""

    def prepare(self, estimate="1s", tool=True, declared_repo=True):
        git(self.a.ws, "config", "user.name", "Test", env=self.env)
        git(self.a.ws, "config", "user.email", "test@example.com", env=self.env)
        if tool:
            path = self.a.dev / "frontier" / "tools"
            path.mkdir(parents=True)
            shutil.copy(HERE.parent / "frontier" / "tools" / "swarm.py", path / "swarm.py")
        metadata = "# repo: lmmx/alpha\n" if declared_repo else ""
        (self.a.dev / "bench" / "workstation-queue.txt").write_text(
            metadata + f"a1 master expect={estimate} observation fixture\n"
        )
        self.a.head = self.a.commit("overrun fixture")
        self.a.ready("a1")

    def observe(self, seconds="5"):
        return self.run_queue(
            "--repo",
            str(self.a.ws),
            FAKE_JUST_SLEEP=seconds,
            AWAIT_SUBMIT_WATCH_POLL="1",
            WORKSTATION_OVERRUN_FACTOR="2",
            AWAIT_SUBMIT_RETRY_SECS="0",
        )

    def local_reports(self):
        return list((self.state / "alpha" / "workstation" / "incidents").glob("*.md"))

    def remote_reports(self):
        git(self.a.dev, "fetch", "-q", "origin", "swarm/incidents", env=self.env)
        return json.loads(git(self.a.dev, "show", "FETCH_HEAD:incidents.json", env=self.env))

    def test_overrun_publishes_once_and_keeps_run_and_pin(self):
        self.prepare()
        r = self.observe()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.runs(), [("alpha", "a1")])
        reports = self.remote_reports()
        self.assertEqual(len(reports), 1, reports)
        body = next(iter(reports.values()))
        self.assertIn(f"`a1` at `{self.a.head}`", body)
        self.assertIn("execution or finalisation unresolved", body)
        self.assertIn("observation, not a scientific verdict", body)
        self.assertEqual(
            git(self.a.dev, "ls-remote", "origin", "refs/tags/ready/a1").split()[0], self.a.head
        )
        local = self.local_reports()[0]
        again = subprocess.run(
            [
                "python3",
                str(self.a.dev / "frontier/tools/swarm.py"),
                "incidents",
                "record",
                str(local),
            ],
            cwd=self.a.ws,
            env=self.env,
            capture_output=True,
            text=True,
            timeout=30,
        )
        self.assertEqual(again.returncode, 0, again.stdout + again.stderr)
        self.assertEqual(len(self.remote_reports()), 1)
        self.assertEqual(self.calls("gh"), [])  # no retired issue fallback
        with open(self.state / "workstation" / "queue.lock", "a") as f:
            fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)

    def test_missing_declared_repo_uses_repository_name(self):
        self.prepare(declared_repo=False)
        r = self.observe()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(len(self.remote_reports()), 1)

    def test_unavailable_publisher_retains_report_without_channel_fallback(self):
        self.prepare(tool=False)
        r = self.observe("3")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(len(self.local_reports()), 1)
        logs = (self.state / "alpha" / "workstation" / "logs").glob("await-submit-*")
        self.assertIn("remote visibility unknown", "\n".join(p.read_text() for p in logs))
        self.assertEqual(self.calls("gh"), [])

    def test_observed_wrapper_return_separates_publication_from_execution(self):
        self.prepare()
        (self.a.dev / "bench/receipt.sh").write_text(
            "#!/bin/bash\nif [[ $1 == start ]]; then\n"
            ' echo "$2/20261201T191440Z-${3:0:12} 2026-12-01T19:14:40Z"\n'
            "elif [[ $1 == end ]]; then sleep 5; fi\n"
        )
        queue = self.a.dev / "bench/workstation-queue.txt"
        queue.write_text("# receipts: evidence\n" + queue.read_text())
        self.a.head = self.a.commit("delayed receipt fixture")
        self.a.ready("a1")
        r = self.observe("0")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        body = next(iter(self.remote_reports().values()))
        self.assertIn("wrapper returned exit 0; receipt publication or finalisation pending", body)
        self.assertIn("not a scientific verdict", body)

    def test_completion_joins_long_sleep_and_releases_machine_lock(self):
        self.prepare(estimate="1h")
        r = self.observe("0")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.local_reports(), [])
        with open(self.state / "workstation" / "queue.lock", "a") as f:
            fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)

    def test_malformed_estimate_never_manufactures_threshold(self):
        self.prepare(estimate="yesterday")
        r = self.observe("0")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.local_reports(), [])
        self.assertIn("duration unknown", r.stdout)


if __name__ == "__main__":
    unittest.main()
