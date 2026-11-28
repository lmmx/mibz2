#!/usr/bin/env python3
"""Hermetic tests for frontier/tools/swarm.py and its hooks in frontier.py (frontier/SWARM.md).

Each test builds a bare origin and independent clones in a temporary directory: settings and
quiet, the launch target, incident sensing, run records by compare-and-swap, flux charging gates,
the feedback cursor, and `claim` refusing while the swarm is quiet. Standard library only.
"""

from __future__ import annotations

import datetime as dt
import importlib.util
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import unittest

REPO_ROOT = pathlib.Path(__file__).resolve().parents[1]
TOOLS = REPO_ROOT / "frontier" / "tools"
GIT_ENV = {
    "GIT_AUTHOR_NAME": "Swarm Test",
    "GIT_AUTHOR_EMAIL": "swarm-test@example.invalid",
    "GIT_COMMITTER_NAME": "Swarm Test",
    "GIT_COMMITTER_EMAIL": "swarm-test@example.invalid",
}
SETTINGS = """\
swarm_size = 20
claude_swarm_size = 49
flux_enabled = 1
flux_max_live = 2
flux_max_launches = 3
flux_minutes = 30
flux_check_minutes = 5
"""
CONFIG = 'status_issue = 943\nneeds_louis_issue = 944\nmax_live_holds = 3\nmax_open_claims = 12\nprotected = []\n'
CLAIM = """\
id = "c1"
title = "t"
kind = "probe"
zone = "smooth"
needs = []
priority = 3
status = "open"
pr = 0
owned_paths = []
mechanisms = []
needs_louis = ""
question = "q"
why = "w"
stop_test = "s"
done_when = "d"
premises = []
links = []
"""


def _git(cwd, *args):
    r = subprocess.run(["git", "-C", str(cwd), *args], capture_output=True, text=True,
                       env={**os.environ, **GIT_ENV})
    if r.returncode:
        raise AssertionError(f"git {' '.join(args)}: {r.stdout}{r.stderr}")
    return r.stdout.strip()


class Sandbox:
    def __init__(self, tmp: pathlib.Path, settings: str | None = SETTINGS, cap: str | None = None):
        self.tmp = tmp
        self.remote = tmp / "origin.git"
        _git(tmp, "init", "--bare", "-b", "master", str(self.remote))
        seed = tmp / "seed"
        _git(tmp, "clone", str(self.remote), str(seed))
        fr = seed / "frontier"
        for sub in ("tools", "claims", "blog", "deltas", "flags", "incidents"):
            (fr / sub).mkdir(parents=True)
        for name in ("frontier.py", "swarm.py"):
            shutil.copy2(TOOLS / name, fr / "tools" / name)
        if cap is None:
            (fr / "config.toml").write_text(CONFIG)
        else:  # migrated layout: config.toml carries the interlock, limits.toml the ceiling
            (fr / "config.toml").write_text(CONFIG.replace("max_live_holds = 3",
                                                           'limits_file = "limits.toml"\nmax_live_holds = 0'))
            (fr / "limits.toml").write_text(cap)
        (fr / "claims" / "c1.toml").write_text(CLAIM)
        (fr / "dead-ends.tsv").write_text("claim\tverdict\twhat it showed\tevidence\n")
        (fr / "surface.tsv").write_text(
            "target\tpart\twhat\troom_1w\troom_8w\tstate\tevidence\tclaims\n"
            "demo\tscan\tdemo row\t10 ms\t2 ms\tmeasured\tabc123\tc1\n"
        )
        (fr / "README.md").write_text("# fixture\n\n<!-- brief -->\nBrief.\n<!-- /brief -->\n")
        if settings is not None:
            (fr / "swarm.toml").write_text(settings)
        _git(seed, "add", ".")
        _git(seed, "commit", "-m", "seed")
        _git(seed, "push", "-u", "origin", "master")
        self.seed = seed

    def clone(self, name):
        dst = self.tmp / name
        _git(self.tmp, "clone", str(self.remote), str(dst))
        _git(dst, "config", "--local", "user.name", GIT_ENV["GIT_AUTHOR_NAME"])
        _git(dst, "config", "--local", "user.email", GIT_ENV["GIT_AUTHOR_EMAIL"])
        return dst

    def commit(self, path, body, message="change"):
        p = self.seed / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(body)
        _git(self.seed, "add", ".")
        _git(self.seed, "commit", "-m", message)
        _git(self.seed, "push", "origin", "master")


def tool(repo, name, *args):
    return subprocess.run([sys.executable, str(repo / "frontier" / "tools" / name), *args],
                          cwd=str(repo), capture_output=True, text=True,
                          env={**os.environ, **GIT_ENV, "FRONTIER_PRESENCE": "off"})


def module(repo):
    spec = importlib.util.spec_from_file_location(f"swarm_{id(repo)}", repo / "frontier" / "tools" / "swarm.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class SwarmTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = pathlib.Path(self._tmp.name)

    def tearDown(self):
        self._tmp.cleanup()

    def test_launch_target_is_the_smaller_ceiling_and_invalid_means_none(self):
        sb = Sandbox(self.tmp, SETTINGS.replace("swarm_size = 20", "swarm_size = 100"))
        mod = module(sb.clone("a"))
        values, problems = mod.settings()
        self.assertEqual(problems, [])
        self.assertEqual(mod.launch_target(values), 49)
        sb.commit("frontier/swarm.toml", SETTINGS.replace("swarm_size = 20", 'swarm_size = "many"'))
        mod = module(sb.clone("b"))
        values, problems = mod.settings()
        self.assertEqual(mod.launch_target(values), 0)
        self.assertTrue(any("swarm_size" in p for p in problems))

    def test_missing_file_is_legacy_not_quiet(self):
        sb = Sandbox(self.tmp, settings=None)
        mod = module(sb.clone("a"))
        values, problems = mod.settings()
        self.assertEqual((mod.launch_target(values), mod.tempo(values)[0], problems), (0, "open", []))

    def test_quiet_closing_and_unreadable(self):
        mod = module(Sandbox(self.tmp).clone("a"))
        t = dt.datetime(2026, 11, 28, 12, 0, tzinfo=dt.timezone.utc)
        ahead = {"quiet_at": t + dt.timedelta(minutes=30)}
        self.assertEqual(mod.tempo(ahead, t)[0], "closing")
        self.assertIn("30 minute", mod.tempo(ahead, t)[1])
        self.assertEqual(mod.tempo({"quiet_at": t}, t)[0], "quiet")
        self.assertEqual(mod.tempo({"unreadable": True}, t)[0], "quiet")

    def test_claim_refuses_while_quiet_and_brief_says_so(self):
        sb = Sandbox(self.tmp, SETTINGS + 'quiet_at = "2020-01-01T00:00Z"\n')
        a = sb.clone("a")
        r = tool(a, "frontier.py", "claim", "c1", "--by", "test")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("QUIET", r.stdout + r.stderr)
        r = tool(a, "frontier.py", "brief")
        self.assertIn("QUIET since", r.stdout)
        sb.commit("frontier/swarm.toml", SETTINGS, "reopen")
        b = sb.clone("b")
        r = tool(b, "frontier.py", "claim", "c1", "--by", "test")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("acquired c1", r.stdout)

    def test_incidents_group_unreviewed_and_receipts_clear(self):
        sb = Sandbox(self.tmp)
        report = "---\nkind: push-refused\nby: claude-code\noperation: claim\n---\n**Observed:** x\n"
        sb.commit("frontier/incidents/2026-11-28T190300Z-5be0a3.md", report)
        sb.commit("frontier/incidents/bad-name.md", report)
        a = sb.clone("a")
        lines = module(a).incident_lines(a / "frontier")
        self.assertTrue(any("push-refused" in line and "2 unreviewed" in line for line in lines), lines)
        self.assertTrue(any("bad-name.md" in line and "illegible" in line for line in lines))
        receipt = "---\nreport: 2026-11-28T190300Z-5be0a3.md\ndisposition: tracked\n---\nclaim c1\n"
        sb.commit("frontier/incidents/review-2026-11-28T190300Z-5be0a3.md", receipt)
        b = sb.clone("b")
        lines = module(b).incident_lines(b / "frontier")
        self.assertTrue(any("1 unreviewed (bad-name.md)" in line for line in lines), lines)

    def test_check_keeps_incidents_append_only(self):
        sb = Sandbox(self.tmp)
        sb.commit("frontier/incidents/2026-11-28T190300Z-5be0a3.md", "---\nkind: x\n---\n")
        a = sb.clone("a")
        (a / "frontier/incidents/2026-11-28T190300Z-5be0a3.md").write_text("---\nkind: y\n---\n")
        _git(a, "commit", "-am", "edit")
        r = tool(a, "frontier.py", "check")
        self.assertIn("append-only", r.stdout + r.stderr)

    def _start(self, repo, *args):
        r = tool(repo, "swarm.py", "run", "start", *args)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        return r.stdout.split()[1]

    def test_swarm_run_record_and_requested_bound(self):
        a = Sandbox(self.tmp).clone("a")
        r = tool(a, "swarm.py", "run", "start", "--mode", "swarm", "--requested", "21")
        self.assertNotEqual(r.returncode, 0)
        tag = self._start(a, "--mode", "swarm")
        r = tool(a, "swarm.py", "run", "note", tag, "--started", "20", "--archived", "5",
                 "--unarchived", "15", "--state", "draining", "--reason", "custody sweep")
        self.assertEqual(r.returncode, 0, r.stderr)
        _, data = module(a).read_ref(f"refs/heads/swarm/run/{tag}", "run.json")
        self.assertEqual((data["requested"], data["archived"], data["blocked"], data["state"]),
                         (20, 5, None, "draining"))
        r = tool(a, "swarm.py", "run", "note", tag, "--state", "active", "--reason", "x")
        self.assertNotEqual(r.returncode, 0)

    def test_flux_charging_gates_and_one_run_at_a_time(self):
        sb = Sandbox(self.tmp)
        a = sb.clone("a")
        tag = self._start(a, "--mode", "flux")
        self.assertNotEqual(tool(a, "swarm.py", "run", "start", "--mode", "flux").returncode, 0)
        self.assertNotEqual(tool(a, "swarm.py", "run", "charge", tag, "--live", "2", "--spare", "5").returncode, 0)
        self.assertNotEqual(tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "0").returncode, 0)
        for n in (1, 2, 3):
            r = tool(a, "swarm.py", "run", "charge", tag, "--live", "1", "--spare", "5")
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            self.assertIn(f"charged attempt {n} of 3", r.stdout)
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "1", "--spare", "5")
        self.assertIn("attempts 3 of 3 spent", r.stdout + r.stderr)
        # A lowered current limit applies at once; disabling stops charging.
        sb.commit("frontier/swarm.toml", SETTINGS.replace("flux_enabled = 1", "flux_enabled = 0"))
        b = sb.clone("b")
        tag2 = tag
        r = tool(b, "swarm.py", "run", "charge", tag2, "--live", "0", "--spare", "5")
        self.assertIn("flux_enabled is not 1", r.stdout + r.stderr)

    def test_charge_race_admits_one(self):
        sb = Sandbox(self.tmp)
        a, b = sb.clone("a"), sb.clone("b")
        tag = self._start(a, "--mode", "flux")
        ma = module(a)
        sha, data = ma.read_ref(f"refs/heads/swarm/run/{tag}", "run.json")
        ok1, _ = ma.write_ref(f"refs/heads/swarm/run/{tag}", "run.json", {**data, "attempts": 1}, sha, "x")
        ok2, _ = module(b).write_ref(f"refs/heads/swarm/run/{tag}", "run.json", {**data, "attempts": 1}, sha, "y")
        self.assertEqual((ok1, ok2), (True, False))

    def test_feedback_cursor_lists_new_fields(self):
        sb = Sandbox(self.tmp)
        a = sb.clone("a")
        r = tool(a, "swarm.py", "feedback", "--init")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        delta = ("claim: c1\nby: claude-code\noutcome: done\nevidence: x\n\n"
                 "**Friction:** the brief repeats itself\n**Utility:** 2 | a fix\n**Enjoyment:** n/a\n")
        sb.commit("frontier/deltas/2026-11-28-c1.md", delta)
        r = tool(a, "swarm.py", "feedback", "--advance")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("Friction: the brief repeats itself", r.stdout)
        self.assertNotIn("Enjoyment", r.stdout)
        r = tool(a, "swarm.py", "feedback")
        self.assertIn("0 new file(s)", r.stdout)


class RestStateTests(unittest.TestCase):
    """swarm-quiet-state's frozen stop test: drain, closing, quiet and fail-closed limits."""

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = pathlib.Path(self._tmp.name)

    def tearDown(self):
        self._tmp.cleanup()

    def _session(self, r):
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        return r.stdout.split("your session is ")[1].split()[0]

    def test_cap_zero_is_drain_and_release_and_mark_still_work(self):
        sb = Sandbox(self.tmp, cap="max_live_holds = 2\n")
        a = sb.clone("a")
        s = self._session(tool(a, "frontier.py", "claim", "c1", "--by", "test"))
        sb.commit("frontier/limits.toml", "max_live_holds = 0\n", "drain")
        _git(a, "fetch", "-q", "origin")
        r = tool(a, "frontier.py", "brief")
        self.assertIn("DRAIN: max_live_holds is 0", r.stdout)
        r = tool(a, "frontier.py", "claim", "c1", "--by", "other")
        self.assertIn("DRAIN", r.stdout + r.stderr)
        self.assertNotEqual(r.returncode, 0)
        r = tool(a, "frontier.py", "renew", "c1", "--session", s)  # drain: finish what you hold
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        r = tool(a, "frontier.py", "release", "c1", "--session", s)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        r = tool(a, "frontier.py", "mark", "c1", "--status", "done")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_quiet_ahead_clips_claim_and_renew(self):
        q = (dt.datetime.now(dt.timezone.utc) + dt.timedelta(minutes=45)).strftime("%Y-%m-%dT%H:%MZ")
        sb = Sandbox(self.tmp, SETTINGS + f'quiet_at = "{q}"\n', cap="max_live_holds = 2\n")
        a = sb.clone("a")
        r = tool(a, "frontier.py", "claim", "c1", "--by", "test", "--hours", "8")
        s = self._session(r)
        self.assertIn("CLOSING", r.stdout)
        expires = r.stdout.split("until ")[1].split(";")[0]
        self.assertLessEqual(dt.datetime.fromisoformat(expires),
                             dt.datetime.fromisoformat(q.replace("Z", ":00+00:00")))
        r = tool(a, "frontier.py", "renew", "c1", "--session", s, "--hours", "8")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        renewed = r.stdout.split("renewed until ")[1].strip()
        self.assertLessEqual(dt.datetime.fromisoformat(renewed),
                             dt.datetime.fromisoformat(q.replace("Z", ":00+00:00")))

    def test_quiet_passed_refuses_new_work_but_not_release(self):
        sb = Sandbox(self.tmp, cap="max_live_holds = 2\n")
        a = sb.clone("a")
        s = self._session(tool(a, "frontier.py", "claim", "c1", "--by", "test"))
        sb.commit("frontier/swarm.toml", SETTINGS + 'quiet_at = "2020-01-01T00:00Z"\n', "quiet")
        _git(a, "fetch", "-q", "origin")
        for args in (("renew", "c1", "--session", s), ("verify", "c1", "--session", s)):
            r = tool(a, "frontier.py", *args)
            self.assertNotEqual(r.returncode, 0, args)
            self.assertIn("QUIET", r.stdout + r.stderr, args)
        r = tool(a, "frontier.py", "release", "c1", "--session", s)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_unreadable_limits_read_as_quiet(self):
        sb = Sandbox(self.tmp, cap="max_live_holds = 2\n")
        sb.commit("frontier/limits.toml", "max_live_holds = [broken\n", "damage")
        a = sb.clone("a")
        r = tool(a, "frontier.py", "brief")
        self.assertIn("QUIET: the operational limits cannot be read", r.stdout)
        r = tool(a, "frontier.py", "claim", "c1", "--by", "test")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("QUIET", r.stdout + r.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
