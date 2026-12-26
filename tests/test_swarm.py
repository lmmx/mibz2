#!/usr/bin/env python3
"""Hermetic tests for frontier/tools/swarm.py and its hooks in frontier.py (frontier/SWARM.md).

Each test builds a bare origin and independent clones in a temporary directory: settings and
quiet, the launch target, incident sensing, run records by compare-and-swap, flux charging gates,
the feedback cursor, and `claim` refusing while the swarm is quiet. Standard library only.
"""

from __future__ import annotations

import contextlib
import datetime as dt
import importlib.util
import io
import json
import os
import pathlib
import random
import shutil
import subprocess
import sys
import tempfile
import tomllib
import unittest
from unittest import mock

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
flux_max_rate = 4
"""
# A clear observation: nothing pending, no duplicates, affirmed reliable.
OBS = (
    "--useful",
    "0",
    "--pending",
    "0",
    "--duplicates",
    "0",
    "--capability-blocked",
    "0",
    "--reliable",
    "1",
)
CONFIG = "status_issue = 943\nneeds_louis_issue = 944\nmax_live_holds = 3\nmax_open_claims = 12\nprotected = []\n"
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
    r = subprocess.run(
        ["git", "-C", str(cwd), *args],
        capture_output=True,
        text=True,
        env={**os.environ, **GIT_ENV},
    )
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
            (fr / "config.toml").write_text(
                CONFIG.replace(
                    "max_live_holds = 3", 'limits_file = "limits.toml"\nmax_live_holds = 0'
                )
            )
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
    return subprocess.run(
        [sys.executable, str(repo / "frontier" / "tools" / name), *args],
        cwd=str(repo),
        capture_output=True,
        text=True,
        env={**os.environ, **GIT_ENV, "FRONTIER_PRESENCE": "off"},
    )


def module(repo):
    spec = importlib.util.spec_from_file_location(
        f"swarm_{id(repo)}", repo / "frontier" / "tools" / "swarm.py"
    )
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
        self.assertEqual(
            (mod.launch_target(values), mod.tempo(values)[0], problems), (0, "open", [])
        )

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
        report = (
            "---\nkind: push-refused\nby: claude-code\noperation: claim\n---\n**Observed:** x\n"
        )
        sb.commit("frontier/incidents/2026-11-28T190300Z-5be0a3.md", report)
        sb.commit("frontier/incidents/bad-name.md", report)
        a = sb.clone("a")
        lines = module(a).incident_lines(a / "frontier")
        self.assertTrue(
            any("push-refused" in line and "2 unreviewed" in line for line in lines), lines
        )
        self.assertTrue(any("bad-name.md" in line and "illegible" in line for line in lines))
        receipt = "---\nreport: 2026-11-28T190300Z-5be0a3.md\ndisposition: tracked\n---\nclaim c1\n"
        sb.commit("frontier/incidents/review-2026-11-28T190300Z-5be0a3.md", receipt)
        b = sb.clone("b")
        lines = module(b).incident_lines(b / "frontier")
        self.assertTrue(any("1 unreviewed (bad-name.md)" in line for line in lines), lines)

    def test_off_master_incident_and_receipt_are_visible_without_pr(self):
        sb = Sandbox(self.tmp)
        a = sb.clone("a")
        b = sb.clone("b")
        name = "2026-11-28T190300Z-5be0a3.md"
        report = self.tmp / name
        report.write_text(
            "---\nkind: push-refused\nby: test\noperation: claim\n---\nObserved refusal\n"
        )
        result = tool(a, "swarm.py", "incidents", "record", str(report))
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        result = tool(b, "swarm.py", "incidents", "show", name)
        self.assertEqual(result.stdout, report.read_text())
        result = tool(b, "swarm.py", "incidents")
        self.assertIn("1 unreviewed", result.stdout)
        self.assertFalse((b / "frontier" / "incidents" / name).exists())
        receipt = self.tmp / ("review-" + name)
        receipt.write_text(
            f"---\nreport: {name}\ndisposition: transient\n---\nVerified transient\n"
        )
        result = tool(b, "swarm.py", "incidents", "record", str(receipt))
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        result = tool(a, "swarm.py", "incidents")
        self.assertIn("no unreviewed incidents", result.stdout)
        result = tool(a, "swarm.py", "incidents", "record", str(report))
        self.assertEqual(result.returncode, 0)
        self.assertIn("already published", result.stdout)
        report.write_text(report.read_text() + "different\n")
        result = tool(a, "swarm.py", "incidents", "record", str(report))
        self.assertNotEqual(result.returncode, 0)
        result = tool(b, "swarm.py", "incidents", "show", name)
        self.assertNotIn("different", result.stdout)

    def test_incident_receipt_edges(self):
        sb = Sandbox(self.tmp)
        bad = "no front matter at all\n"
        sb.commit("frontier/incidents/2026-11-28T190300Z-aaaaaa.md", bad)
        sb.commit(
            "frontier/incidents/review-2026-11-28T000000Z-ffffff.md",
            "---\nreport: 2026-11-28T000000Z-ffffff.md\ndisposition: transient\n---\nx\n",
        )
        sb.commit("frontier/incidents/notes.txt", "stray\n")
        sb.commit(
            "frontier/incidents/review-2026-11-28T190300Z-aaaaaa.md",
            "---\nreport: 2026-11-28T190300Z-aaaaaa.md\ndisposition: tracked\n---\n\n",
        )
        a = sb.clone("a")
        lines = "\n".join(module(a).incident_lines(a / "frontier"))
        self.assertIn("orphan receipt", lines)
        self.assertIn("notes.txt: not read", lines)
        self.assertIn("explanation", lines)  # an empty receipt does not clear
        self.assertIn("unknown", lines)  # the malformed report stays an unreviewed observation
        sb.commit(
            "frontier/incidents/review-2026-11-28T190300Z-aaaaaa.md",
            "---\nreport: 2026-11-28T190300Z-aaaaaa.md\ndisposition: tracked\n---\nclaim c1 carries it\n",
        )
        b = sb.clone("b")
        lines = "\n".join(module(b).incident_lines(b / "frontier"))
        self.assertNotIn(
            "aaaaaa.md: front matter", lines
        )  # a valid receipt clears its format problems
        self.assertNotIn("unknown", lines)

    def test_check_keeps_incidents_append_only(self):
        sb = Sandbox(self.tmp)
        sb.commit("frontier/incidents/2026-11-28T190300Z-5be0a3.md", "---\nkind: x\n---\n")
        a = sb.clone("a")
        (a / "frontier/incidents/2026-11-28T190300Z-5be0a3.md").write_text("---\nkind: y\n---\n")
        _git(a, "commit", "-am", "edit")
        r = tool(a, "frontier.py", "check")
        self.assertIn("incident reports are immutable", r.stdout + r.stderr)

    def _start(self, repo, *args):
        r = tool(repo, "swarm.py", "run", "start", *args)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        return r.stdout.split()[1]

    def _age(self, repo, tag, minutes):
        """Move a run's start (not its deadline) back, so the next charge falls in a later window."""
        m = module(repo)
        ref = f"refs/heads/swarm/run/{tag}"
        sha, data = m.read_ref(ref, "run.json")
        t = m._parse_time(data["started_at"]) - dt.timedelta(minutes=minutes)
        ok, out = m.write_ref(ref, "run.json", {**data, "started_at": m.stamp(t)}, sha, "age")
        self.assertTrue(ok, out)

    def test_incumbent_flux_cannot_charge_past_an_unregistered_recruiter(self):
        a = Sandbox(self.tmp).clone("launcher")
        tag = self._start(a, "--mode", "flux")
        m = module(a)
        before, data = m.read_ref(m.RUN_PREFIX + tag, "run.json")
        orphan = "20261130T120000Z-abcdef"
        self.assertTrue(m.write_ref(m.RUN_PREFIX + orphan, "run.json",
                                    {**data, "mode": "pulse"}, "", "unregistered start")[0])
        args = ["swarm.py", "run", "charge", tag, "--live", "0", "--spare", "2", *OBS]
        result = tool(a, *args)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("exclusive recruitment", result.stderr)
        self.assertEqual(m.read_ref(m.RUN_PREFIX + tag, "run.json")[0], before)

    def test_charge_fails_closed_on_missing_or_unreliable_observations(self):
        a = Sandbox(self.tmp).clone("a")
        tag = self._start(a, "--mode", "flux")
        base = ("run", "charge", tag, "--live", "0", "--spare", "5")
        r = tool(a, "swarm.py", *base)  # the pre-flow call: every new observation unknown
        self.assertEqual(r.returncode, 1)
        self.assertIn(
            "unknown observation(s): useful, pending, duplicates, capability_blocked", r.stderr
        )
        r = tool(a, "swarm.py", *base, *OBS[:-1], "0")
        self.assertIn("not affirmed reliable", r.stderr)
        self.assertEqual(
            module(a).read_ref(f"refs/heads/swarm/run/{tag}", "run.json")[1]["attempts"], 0
        )

    def test_deferral_records_its_cause_and_paired_action_once(self):
        a = Sandbox(self.tmp).clone("a")
        tag = self._start(a, "--mode", "flux")
        busy = (
            "--useful",
            "0",
            "--pending",
            "5",
            "--duplicates",
            "0",
            "--capability-blocked",
            "0",
            "--reliable",
            "1",
        )
        ref = f"refs/heads/swarm/run/{tag}"
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5", *busy)
        self.assertEqual(r.returncode, 3, r.stdout + r.stderr)
        self.assertIn("integration congestion", r.stdout)
        self.assertIn("next window opens", r.stdout)
        sha1, data = module(a).read_ref(ref, "run.json")
        self.assertEqual(
            (data["attempts"], data["flow"]["rate"], data["flow"]["paused"]), (0, 0, True)
        )
        self.assertIn("exact-head review", data["reason"])
        tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5", *busy)
        self.assertEqual(module(a).read_ref(ref, "run.json")[0], sha1)  # unchanged: no new commit
        # Cleared inside the same window: still paused (hysteresis); the next window resumes at 1.
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5", *OBS)
        self.assertEqual(r.returncode, 3)
        self._age(a, tag, minutes=5)
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5", *OBS)
        self.assertIn("admitted 1 of rate 1", r.stdout)
        # brief's swarm section shows the recorded reason.
        self.assertIn("rate 1 this window", tool(a, "frontier.py", "brief").stdout)

    def test_zero_ceiling_refuses_and_an_unsensed_recovery_lane_admits_nobody(self):
        sb = Sandbox(self.tmp)
        a = sb.clone("a")
        tag = self._start(a, "--mode", "flux")
        busy = (
            "--useful",
            "0",
            "--pending",
            "5",
            "--duplicates",
            "0",
            "--capability-blocked",
            "0",
            "--reliable",
            "1",
        )
        # The sandbox has no pressure_relief.py: the lane is closed and says so; nothing charged.
        r = tool(
            a,
            "swarm.py",
            "run",
            "charge",
            tag,
            "--live",
            "0",
            "--spare",
            "5",
            *busy,
            "--arrivals",
            "0",
        )
        self.assertEqual(r.returncode, 3, r.stdout + r.stderr)
        self.assertIn("no recovery admission: recovery sensor failed", r.stdout)
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5", *busy)
        self.assertIn("pending arrivals unknown", r.stdout)
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "-1", "--spare", "5", *OBS)
        self.assertEqual(r.returncode, 1)
        self.assertIn("live is unknown or negative", r.stderr)
        r = tool(
            a,
            "swarm.py",
            "run",
            "charge",
            tag,
            "--live",
            "0",
            "--spare",
            "5",
            "--useful",
            "0",
            "--pending",
            "-2",
            "--duplicates",
            "0",
            "--capability-blocked",
            "0",
            "--reliable",
            "1",
        )
        self.assertEqual(r.returncode, 1)
        self.assertIn("negative observation(s): pending", r.stderr)
        sb.commit("frontier/swarm.toml", SETTINGS.replace("flux_max_rate = 4", "flux_max_rate = 0"))
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5", *OBS)
        self.assertEqual(r.returncode, 1)
        self.assertIn("the owner has stopped recruitment", r.stderr)
        self.assertEqual(
            module(a).read_ref(f"refs/heads/swarm/run/{tag}", "run.json")[1]["attempts"], 0
        )

    def test_swarm_run_record_and_requested_bound(self):
        a = Sandbox(self.tmp).clone("a")
        r = tool(a, "swarm.py", "run", "start", "--mode", "swarm", "--requested", "21")
        self.assertNotEqual(r.returncode, 0)
        tag = self._start(a, "--mode", "swarm")
        r = tool(
            a,
            "swarm.py",
            "run",
            "note",
            tag,
            "--started",
            "20",
            "--archived",
            "5",
            "--unarchived",
            "15",
            "--state",
            "draining",
            "--reason",
            "custody sweep",
        )
        self.assertEqual(r.returncode, 0, r.stderr)
        _, data = module(a).read_ref(f"refs/heads/swarm/run/{tag}", "run.json")
        self.assertEqual(
            (data["requested"], data["archived"], data["blocked"], data["state"]),
            (20, 5, None, "draining"),
        )
        r = tool(a, "swarm.py", "run", "note", tag, "--state", "active", "--reason", "x")
        self.assertNotEqual(r.returncode, 0)

    def test_flux_charging_gates_and_one_run_at_a_time(self):
        sb = Sandbox(self.tmp)
        a = sb.clone("a")
        tag = self._start(a, "--mode", "flux")
        self.assertNotEqual(tool(a, "swarm.py", "run", "start", "--mode", "flux").returncode, 0)
        self.assertNotEqual(
            tool(
                a, "swarm.py", "run", "charge", tag, "--live", "2", "--spare", "5", *OBS
            ).returncode,
            0,
        )
        self.assertNotEqual(
            tool(
                a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "0", *OBS
            ).returncode,
            0,
        )
        for n in (1, 2):
            r = tool(a, "swarm.py", "run", "charge", tag, "--live", "1", "--spare", "5", *OBS)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            self.assertIn(f"charged attempt {n} of 3", r.stdout)
        # The start rate is two a window: a third charge now is deferred, and charges nothing.
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "1", "--spare", "5", *OBS)
        self.assertEqual(r.returncode, 3, r.stdout + r.stderr)
        self.assertIn("window budget spent", r.stdout)
        self._age(a, tag, minutes=5)  # the next window
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "1", "--spare", "5", *OBS)
        self.assertIn("charged attempt 3 of 3", r.stdout)
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "1", "--spare", "5", *OBS)
        self.assertIn("attempts 3 of 3 spent", r.stdout + r.stderr)
        # A lowered current limit applies at once; disabling stops charging.
        sb.commit("frontier/swarm.toml", SETTINGS.replace("flux_enabled = 1", "flux_enabled = 0"))
        b = sb.clone("b")
        tag2 = tag
        r = tool(b, "swarm.py", "run", "charge", tag2, "--live", "0", "--spare", "5", *OBS)
        self.assertIn("flux_enabled is not 1", r.stdout + r.stderr)

    def test_charge_race_admits_one(self):
        sb = Sandbox(self.tmp)
        a, b = sb.clone("a"), sb.clone("b")
        tag = self._start(a, "--mode", "flux")
        ma = module(a)
        sha, data = ma.read_ref(f"refs/heads/swarm/run/{tag}", "run.json")
        ok1, _ = ma.write_ref(
            f"refs/heads/swarm/run/{tag}", "run.json", {**data, "attempts": 1}, sha, "x"
        )
        ok2, _ = module(b).write_ref(
            f"refs/heads/swarm/run/{tag}", "run.json", {**data, "attempts": 1}, sha, "y"
        )
        self.assertEqual((ok1, ok2), (True, False))

    def test_feedback_cursor_lists_new_fields(self):
        sb = Sandbox(self.tmp)
        a = sb.clone("a")
        r = tool(a, "swarm.py", "feedback", "--init")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        delta = (
            "claim: c1\nby: claude-code\noutcome: done\nevidence: x\n\n"
            "**Friction:** the brief repeats itself\n**Utility:** 2 | a fix\n**Enjoyment:** n/a\n"
        )
        sb.commit("frontier/deltas/2026-11-28-c1.md", delta)
        r = tool(a, "swarm.py", "feedback", "--advance")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("Friction: the brief repeats itself", r.stdout)
        self.assertNotIn("Enjoyment", r.stdout)
        r = tool(a, "swarm.py", "feedback")
        self.assertIn("0 new file(s)", r.stdout)


def _c(cid, status="open", priority=3, kind="build", **kw):
    return {
        "id": cid,
        "status": status,
        "priority": priority,
        "kind": kind,
        "question": f"q {cid}",
        "stop_test": "s",
        "done_when": "d",
        **kw,
    }


def _d(name, claim, **fields):
    body = f"claim: {claim}\nby: claude-code\noutcome: done\nevidence: x\n\n" + "".join(
        f"**{k}:** {v}\n" for k, v in fields.items()
    )
    return body


class ConsolidationTests(unittest.TestCase):
    """The handover's consolidation cases, on the pure sensor (asoc-autom tools/test_pressure.py)."""

    @classmethod
    def setUpClass(cls):
        cls.m = module(REPO_ROOT)

    def deltas(self, *items):
        return [self.m.parse_delta(n, b) for n, b in items]

    def cands(self, claims, deltas, **kw):
        return {x["id"]: x for x in self.m.consolidation(claims, deltas, **kw)[1]}

    def test_flag_creates_actionable_pressure_and_only_the_flagged_claim_addresses_it(self):
        claims = [_c("one"), _c("other")]
        flag = (
            "2026-11-28-a.md",
            _d("2026-11-28-a.md", "other", Flag="one | merge | duplicates other"),
        )
        got = self.cands(claims, self.deltas(flag))
        self.assertTrue(got["one"]["take"])
        self.assertIn("merge: duplicates other", got["one"]["why"][0])
        elsewhere = ("2026-11-28-b.md", _d("x", "other", Addresses="2026-11-28-a.md"))
        self.assertIn("one", self.cands(claims, self.deltas(flag, elsewhere)))
        answered = ("2026-11-28-c.md", _d("x", "one", Addresses="2026-11-28-a.md"))
        self.assertNotIn("one", self.cands(claims, self.deltas(flag, answered)))

    def test_held_and_owner_blocked_are_shown_but_not_takeable(self):
        claims = [_c("held"), _c("louis", needs_louis="RULES D")]
        flags = self.deltas(
            *[
                (f"2026-11-28-{c}.md", _d("x", "z", Flag=f"{c} | rest | done elsewhere"))
                for c in ("held", "louis")
            ]
        )
        got = self.cands(claims, flags, held={"held"})
        self.assertFalse(got["held"]["take"] or got["louis"]["take"])

    def test_low_utility_alone_creates_pressure_and_changes_nothing(self):
        claims = [_c("weak")]
        ds = self.deltas(
            *[(f"2026-11-28-{i}.md", _d("x", "weak", Utility="1 | peripheral")) for i in (1, 2)]
        )
        got = self.cands(claims, ds)
        self.assertIn("diminishing value", got["weak"]["why"][0])
        self.assertEqual(claims[0]["status"], "open")
        one = self.deltas(("2026-11-28-1.md", _d("x", "weak", Utility="0 | none")))
        self.assertNotIn("weak", self.cands(claims, one))  # one score is not a pattern

    def test_missing_utility_is_not_zero(self):
        d = self.m.parse_delta("a.md", _d("x", "c", Utility="n/a"))
        self.assertIsNone(d["utility"])

    def test_retain_discharges_and_change_or_new_flag_restores(self):
        parent = _c("parent")
        kids = [_c(f"k{i}", status="idea", links=["frontier/claims/parent.toml"]) for i in range(3)]
        claims = [parent, *kids]
        self.assertIn("follow-ons", self.cands(claims, [])["parent"]["why"][0])
        fp = self.m.fingerprint(parent, claims)
        keep = (
            "2026-11-28-r.md",
            _d("x", "parent", **{"Retain obligations": f"{fp} | each kid is a distinct arm"}),
        )
        self.assertNotIn("parent", self.cands(claims, self.deltas(keep)))
        claims.append(_c("k3", status="idea", links=["frontier/claims/parent.toml"]))
        self.assertIn("parent", self.cands(claims, self.deltas(keep)))  # obligation set changed
        claims.pop()
        flag = ("2026-11-28-s.md", _d("x", "other", Flag="parent | focus | new evidence"))
        self.assertIn(
            "parent", self.cands(claims, self.deltas(keep, flag))
        )  # new critical evidence

    def test_release_critical_is_guarded(self):
        claims = [_c("release-0-6-0", priority=1)]
        flag = self.deltas(("2026-11-28-a.md", _d("x", "z", Flag="release-0-6-0 | rest | slow")))
        self.assertIn(
            "never rest or drop", " ".join(self.cands(claims, flag)["release-0-6-0"]["guard"])
        )

    def test_elevated_growth_names_oldest_ideas_and_unknown_rates_stay_unknown(self):
        claims = [_c(f"i{i}", status="idea") for i in range(5)]
        over, got = self.m.consolidation(
            claims,
            [],
            max_open=2,
            created=None,
            resolved=None,
            added_at={f"i{i}": 100 - i for i in range(5)},
        )
        self.assertIn("unknown", over[0])
        self.assertIn("ELEVATED", over[0])
        self.assertEqual(
            [x["id"] for x in got], ["i4"]
        )  # backlog 5, target 4: the single oldest idea
        _, calm = self.m.consolidation(claims, [], max_open=12, created=3, resolved=3)
        self.assertEqual(calm, [])

    def test_shallow_history_still_names_excess_ideas(self):
        """Incident 6cfd07: elevated pressure with no history must not read as nothing to do."""
        claims = [_c(f"i{i}", status="idea", priority=2 + (i % 3)) for i in range(5)]
        over, got = self.m.consolidation(
            claims, [], max_open=2, created=None, resolved=None, added_at={}, drifted=set()
        )
        self.assertIn("ELEVATED", over[0])
        self.assertTrue(any("--unshallow" in line for line in over))
        self.assertEqual(len(got), 1)  # backlog 5 against target 4
        self.assertEqual(got[0]["id"], "i2")  # lowest priority first (priority 4), then id
        self.assertIn("shallow", got[0]["why"][0])

    def test_retained_idea_leaves_the_excess_pool(self):
        """A Retain line at the current fingerprint quiets the backlog reason; a stale one doesn't."""
        claims = [_c(f"i{i}", status="idea", priority=2 + (i % 3)) for i in range(5)]
        # Shallow history names i2 (priority 4) then i1; full history names i4 (oldest) then i3.
        for added_at, first, then in (
            ({}, "i2", "i1"),
            ({f"i{i}": 100 - i for i in range(5)}, "i4", "i3"),
        ):
            fp = self.m.fingerprint(next(c for c in claims if c["id"] == first), claims)
            for line, want in ((f"{fp} | deferred", then), ("000000000000 | stale", first)):
                ds = self.deltas(
                    ("2026-11-28-r.md", _d("x", first, **{"Retain obligations": line}))
                )
                over, got = self.m.consolidation(
                    claims, ds, max_open=2, created=None, resolved=None, added_at=added_at
                )
                self.assertIn("ELEVATED", over[0])  # retention quiets candidates, not the count
                self.assertEqual([x["id"] for x in got], [want])

    def test_calibration_and_prediction(self):
        claims = [_c("one", expected_utility=3)]
        ds = self.deltas(
            ("2026-11-28-a.md", _d("x", "one", Utility="3 | big")),
            (
                "2026-11-28-b.md",
                _d(
                    "x",
                    "one",
                    Utility="1 | small",
                    Calibration="2026-11-28-a.md | 1 | only peripheral",
                ),
            ),
        )
        over = "\n".join(self.m.consolidation(claims, ds)[0])
        self.assertIn("3 -> 1/3", over)
        self.assertIn("mean shift -1.0", over)


class RetainRebindTests(unittest.TestCase):
    """A retain receipt binds to the obligation its own change landed (#2223's re-attraction)."""

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = pathlib.Path(self._tmp.name)
        self.sb = Sandbox(self.tmp)
        self.repo = self.sb.seed
        self.m = module(self.repo)

    def tearDown(self):
        self._tmp.cleanup()

    def claims(self):
        return [
            {**tomllib.loads(p.read_text()), "id": p.stem}
            for p in sorted((self.repo / "frontier" / "claims").glob("*.toml"))
        ]

    def fp(self):
        cs = self.claims()
        return self.m.fingerprint(cs[0], cs)

    def quiet(self, rebound):
        cs, ds = self.claims(), self.m.load_deltas(self.repo / "frontier")
        cands = self.m.consolidation(cs, ds, drifted={"c1"}, rebound=rebound)[1]
        return "c1" not in {x["id"] for x in cands}

    def test_receipt_binds_to_its_own_landed_obligation_and_later_change_reattracts(self):
        before = self.fp()
        narrowed = CLAIM.replace('question = "q"', 'question = "q, narrowed"')
        receipt = _d("x", "c1", **{"Retain obligations": f"{before} | narrowed and kept"})
        (self.repo / "frontier" / "deltas" / "2026-12-02-r.md").write_text(receipt)
        self.sb.commit("frontier/claims/c1.toml", narrowed, "retain c1, narrowed")
        landed = self.fp()
        self.assertNotEqual(before, landed)
        cs, ds = self.claims(), self.m.load_deltas(self.repo / "frontier")
        self.assertFalse(self.quiet(()))  # as written, the receipt names the replaced text
        rebound = self.m.retain_rebinds(cs, ds, ref="HEAD")
        self.assertEqual(rebound, {("c1", landed)})
        self.assertTrue(self.quiet(rebound))
        # a later change to the obligation is not covered by the old receipt
        self.sb.commit("frontier/claims/c1.toml", narrowed.replace("narrowed", "changed"))
        cs, ds = self.claims(), self.m.load_deltas(self.repo / "frontier")
        rebound = self.m.retain_rebinds(cs, ds, ref="HEAD")
        self.assertEqual(rebound, {("c1", landed)})
        self.assertFalse(self.quiet(rebound))

    def test_receipt_whose_change_leaves_the_card_keeps_its_name(self):
        self.sb.commit(
            "frontier/deltas/2026-12-02-r.md",
            _d("x", "c1", **{"Retain obligations": "000000000000 | mistyped"}),
        )
        cs, ds = self.claims(), self.m.load_deltas(self.repo / "frontier")
        self.assertEqual(self.m.retain_rebinds(cs, ds, ref="HEAD"), set())
        self.assertFalse(self.quiet(()))

    def test_successor_added_since_the_receipt_reattracts(self):
        before = self.fp()
        receipt = _d("x", "c1", **{"Retain obligations": f"{before} | kept"})
        (self.repo / "frontier" / "deltas" / "2026-12-02-r.md").write_text(receipt)
        self.sb.commit("frontier/claims/c1.toml", CLAIM.replace('"q"', '"q2"'), "retain")
        kid = CLAIM.replace('id = "c1"', 'id = "k1"').replace(
            "links = []", 'links = ["frontier/claims/c1.toml"]'
        )
        self.sb.commit("frontier/claims/k1.toml", kid, "follow-on")
        cs, ds = self.claims(), self.m.load_deltas(self.repo / "frontier")
        rebound = self.m.retain_rebinds(cs, ds, ref="HEAD")
        self.assertEqual(len(rebound), 1)
        self.assertNotIn(("c1", self.m.fingerprint(cs[0], cs)), rebound)

    def test_shallow_history_rebinds_nothing(self):
        clone = self.tmp / "shallow"
        _git(self.tmp, "clone", "--depth", "1", f"file://{self.sb.remote}", str(clone))
        m = module(clone)
        cs = [
            {**tomllib.loads(p.read_text()), "id": p.stem}
            for p in sorted((clone / "frontier" / "claims").glob("*.toml"))
        ]
        ds = [m.parse_delta("r.md", _d("x", "c1", **{"Retain obligations": "000000000000 | x"}))]
        self.assertEqual(m.retain_rebinds(cs, ds, ref="HEAD"), set())

    def test_check_refuses_a_new_receipt_naming_another_obligation(self):
        clone = self.sb.clone("work")
        fr = clone / "frontier"
        narrowed = CLAIM.replace('question = "q"', 'question = "q, narrowed"')
        before = module(clone).fingerprint(
            {**tomllib.loads(CLAIM), "id": "c1"}, [{**tomllib.loads(CLAIM), "id": "c1"}]
        )
        (fr / "claims" / "c1.toml").write_text(narrowed)
        delta = fr / "deltas" / "2026-12-02-r.md"
        delta.parent.mkdir(exist_ok=True)
        delta.write_text(_d("x", "c1", **{"Retain obligations": f"{before} | kept"}))
        out = tool(clone, "frontier.py", "check")
        self.assertNotEqual(out.returncode, 0)
        self.assertIn("Retain obligations names", out.stdout + out.stderr)
        cs = [{**tomllib.loads(narrowed), "id": "c1"}]
        after = module(clone).fingerprint(cs[0], cs)
        delta.write_text(_d("x", "c1", **{"Retain obligations": f"{after} | kept"}))
        out = tool(clone, "frontier.py", "check")
        self.assertNotIn("Retain obligations names", out.stdout + out.stderr)


class ConsolidationWorkTests(unittest.TestCase):
    """Consolidation as held work, and the checks that keep evidence and release obligations."""

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = pathlib.Path(self._tmp.name)

    def tearDown(self):
        self._tmp.cleanup()

    def test_consolidate_holds_an_idea_but_plain_claim_does_not(self):
        sb = Sandbox(self.tmp)
        sb.commit(
            "frontier/claims/c2.toml", CLAIM.replace('"c1"', '"c2"').replace('"open"', '"idea"')
        )
        a = sb.clone("a")
        r = tool(a, "frontier.py", "claim", "c2", "--by", "test")
        self.assertIn("--consolidate", r.stdout + r.stderr)
        r = tool(a, "frontier.py", "claim", "c2", "--by", "test", "--consolidate")
        self.assertIn("acquired c2", r.stdout, r.stderr)
        r = tool(a, "frontier.py", "claim", "c2", "--by", "other", "--consolidate")
        self.assertIn("is held by", r.stdout + r.stderr)

    def test_invariant_flag_blocks_but_advisory_flag_does_not(self):
        sb = Sandbox(self.tmp)
        sb.commit("frontier/deltas/2026-11-28-x.md", _d("x", "none", Flag="c1 | rest | overlaps"))
        a = sb.clone("a")
        r = tool(a, "frontier.py", "claim", "c1", "--by", "test")
        self.assertIn("acquired c1", r.stdout, r.stderr)
        sb2 = Sandbox(self.tmp / "second") if (self.tmp / "second").mkdir() is None else None
        sb2.commit(
            "frontier/flags/2026-11-28-c1.md",
            "by: claude-code\nstatus: open\nflags: c1\ninvariant: C2\n\nevidence\n",
        )
        b = sb2.clone("b")
        r = tool(b, "frontier.py", "claim", "c1", "--by", "test")
        self.assertIn("open flag", r.stdout + r.stderr)

    def test_dropped_claims_keep_evidence_and_release_obligations_move(self):
        sb = Sandbox(self.tmp)
        rel = CLAIM.replace('"c1"', '"release-0-6-0"').replace("priority = 3", "priority = 1")
        sb.commit("frontier/claims/release-0-6-0.toml", rel)
        a = sb.clone("a")
        (a / "frontier/claims/c1.toml").unlink()
        p = a / "frontier/claims/release-0-6-0.toml"
        p.write_text(rel.replace('status = "open"', 'status = "dropped"'))
        _git(a, "commit", "-qam", "consolidate badly")
        out = tool(a, "frontier.py", "check").stdout
        self.assertIn("never deleted", out)
        self.assertIn("merged_into", out)
        _git(a, "checkout", "-q", "HEAD~1", "--", "frontier/claims/c1.toml")
        p.write_text(rel.replace('status = "open"', 'status = "dropped"\nmerged_into = "c1"'))
        _git(a, "commit", "-qam", "merge into c1")
        out = tool(a, "frontier.py", "check").stdout
        self.assertNotIn("never deleted", out)
        self.assertNotIn("release-critical", out)


class SecondReviewTests(unittest.TestCase):
    """Findings of the second independent review on PR #1400, each reproduced first."""

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = pathlib.Path(self._tmp.name)

    def tearDown(self):
        self._tmp.cleanup()

    def test_settings_command_fetches(self):
        sb = Sandbox(self.tmp)
        a = sb.clone("a")
        sb.commit("frontier/swarm.toml", SETTINGS + 'quiet_at = "2020-01-01T00:00Z"\n', "quiet")
        self.assertIn("QUIET since", tool(a, "swarm.py", "settings").stdout)

    def test_toml_datetimes_naive_unreadable_offset_normalised(self):
        m = module(REPO_ROOT)
        self.assertIsNone(m._parse_time(dt.datetime(2026, 11, 28, 23, 0)))
        t = m._parse_time(
            dt.datetime(2026, 11, 28, 23, 0, tzinfo=dt.timezone(dt.timedelta(hours=2)))
        )
        self.assertEqual(m.stamp(t), "2026-11-28T21:00:00Z")

    def test_charge_respects_the_claude_ceiling(self):
        sb = Sandbox(self.tmp, SETTINGS.replace("claude_swarm_size = 49", "claude_swarm_size = 1"))
        a = sb.clone("a")
        tag = tool(a, "swarm.py", "run", "start", "--mode", "flux").stdout.split()[1]
        self.assertEqual(
            tool(
                a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5", *OBS
            ).returncode,
            0,
        )
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5", *OBS)
        self.assertIn("attempts 1 of 1 spent", r.stdout + r.stderr)

    def test_racing_flux_starts_admit_one(self):
        sb = Sandbox(self.tmp)
        a, b = sb.clone("a"), sb.clone("b")
        ma, mb = module(a), module(b)
        sha_a, _ = ma.read_ref(ma.FLUX_POINTER, "flux.json")
        sha_b, _ = mb.read_ref(mb.FLUX_POINTER, "flux.json")
        ok_a, _ = ma.write_ref(ma.FLUX_POINTER, "flux.json", {"run": "x"}, sha_a, "a")
        ok_b, _ = mb.write_ref(mb.FLUX_POINTER, "flux.json", {"run": "y"}, sha_b, "b")
        self.assertEqual((ok_a, ok_b), (True, False))
        # End to end on a fresh medium: the first start wins, the second is refused.
        sb2 = Sandbox(self.tmp / "s2") if (self.tmp / "s2").mkdir() is None else None
        c, d = sb2.clone("c"), sb2.clone("d")
        self.assertEqual(tool(c, "swarm.py", "run", "start", "--mode", "flux").returncode, 0)
        r = tool(d, "swarm.py", "run", "start", "--mode", "flux")
        self.assertIn("one at a time", r.stdout + r.stderr)

    def test_pointer_without_record_admits_nobody_and_loser_stops_its_record(self):
        sb = Sandbox(self.tmp)
        a, b = sb.clone("a"), sb.clone("b")
        ma = module(a)
        sha, _ = ma.read_ref(ma.FLUX_POINTER, "flux.json")
        ma.write_ref(ma.FLUX_POINTER, "flux.json", {"run": "ghost"}, sha, "ghost")
        r = tool(b, "swarm.py", "run", "start", "--mode", "flux")
        self.assertIn("has no record", r.stdout + r.stderr)
        self.assertNotEqual(r.returncode, 0)
        # Lose the pointer swap after publishing: the loser's own record is stopped at once.
        sb2 = Sandbox(self.tmp / "s2") if (self.tmp / "s2").mkdir() is None else None
        c = sb2.clone("c")
        mc = module(c)
        real = mc.write_ref

        def racing(ref, name, data, parent, message):
            if ref == mc.FLUX_POINTER:
                real(ref, name, {"run": "other"}, parent, "a rival got there first")
            return real(ref, name, data, parent, message)

        mc.write_ref = racing
        with self.assertRaises(SystemExit):
            mc.run_start("flux", None)
        mc.write_ref = real
        own = [d for _, _, d in mc.runs()]
        self.assertEqual([d["state"] for d in own], ["stopped"])

    def test_charge_refuses_a_run_the_pointer_does_not_name(self):
        sb = Sandbox(self.tmp)
        a = sb.clone("a")
        tag = tool(a, "swarm.py", "run", "start", "--mode", "flux").stdout.split()[1]
        m = module(a)
        sha, _ = m.read_ref(m.FLUX_POINTER, "flux.json")
        m.write_ref(m.FLUX_POINTER, "flux.json", {"run": "elsewhere"}, sha, "moved")
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5", *OBS)
        self.assertIn("names elsewhere", r.stdout + r.stderr)
        self.assertNotEqual(r.returncode, 0)

    def test_non_utf8_incident_is_reported_not_fatal(self):
        sb = Sandbox(self.tmp)
        p = sb.seed / "frontier/incidents/2026-11-28T190300Z-abcdef.md"
        p.write_bytes(b"---\nkind: x\n---\n\xff\xfe\n")
        _git(sb.seed, "add", ".")
        _git(sb.seed, "commit", "-qm", "binary")
        _git(sb.seed, "push", "-q", "origin", "master")
        a = sb.clone("a")
        r = tool(a, "frontier.py", "brief")
        self.assertEqual(r.returncode, 0, r.stderr[-400:])
        self.assertIn("not readable as UTF-8", r.stdout)

    def test_cli_errors_are_usage_not_tracebacks(self):
        a = Sandbox(self.tmp).clone("a")
        for args in (
            ("run", "start", "--mode"),
            ("run", "note"),
            ("run", "charge", "t", "--live", "abc"),
            ("flux", "replay", "--fixed"),
        ):
            r = tool(a, "swarm.py", *args)
            self.assertNotIn("Traceback", r.stderr, args)
            self.assertNotEqual(r.returncode, 0, args)

    def test_malformed_feedback_cursor_refuses_cleanly(self):
        a = Sandbox(self.tmp).clone("a")
        m = module(a)
        self.assertTrue(m.write_ref(m.FEEDBACK_REF, "feedback.json", {}, "", "x")[0])
        env = m.identity()
        rc, blob = m.git("hash-object", "-w", "--stdin", inp="{not json")
        rc, tree = m.git("mktree", inp=f"100644 blob {blob}\tfeedback.json\n")
        sha, _ = m.read_ref(m.FEEDBACK_REF, "feedback.json")
        rc, c = m.git("commit-tree", tree, "-p", sha, "-m", "broken", env=env)
        m.git("push", "-q", "origin", f"{c}:{m.FEEDBACK_REF}")
        r = tool(a, "swarm.py", "feedback")
        self.assertNotIn("Traceback", r.stderr)
        self.assertIn("cursor unchanged", r.stdout + r.stderr)


class DepartTests(unittest.TestCase):
    """custody-recovery (#1435) frozen fixtures: the invariant is preservation of intended work.

    `depart` is read-only by default. A local ref is redundant only if its tip is reachable from
    a branch verified live on origin after a fresh fetch (never a cached tracking ref, never "it
    was squash-merged"). `--prune` removes redundant refs only with a clean worktree, no stash,
    one worktree and no unreachable detached HEAD, each deletion compare-and-swap on its tip.
    """

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = pathlib.Path(self._tmp.name)
        self.sb = Sandbox(self.tmp)
        self.a = self.sb.clone("a")

    def tearDown(self):
        self._tmp.cleanup()

    def commit(self, name, branch=None):
        if branch:
            _git(self.a, "checkout", "-q", "-b", branch)
        (self.a / name).write_text(name + "\n")
        _git(self.a, "add", name)
        _git(self.a, "commit", "-qm", name)

    def heads(self):
        return set(_git(self.a, "for-each-ref", "--format=%(refname:short)", "refs/heads").split())

    def depart(self, *args):
        return tool(self.a, "swarm.py", "depart", *args)

    def test_clean_pushed_branch_is_preserved_and_default_is_read_only(self):
        self.commit("w.txt", "work")
        _git(self.a, "push", "-q", "origin", "work")
        before = self.heads()
        r = self.depart()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("departure: work preserved", r.stdout)
        self.assertEqual(self.heads(), before)  # no mutation without --prune

    def test_stale_master_and_fetched_pr_ref_are_redundant_and_prunable(self):
        _git(self.a, "branch", "pr1407", "origin/master")  # a fetched PR head copy
        self.commit("w.txt", "work")
        _git(self.a, "push", "-q", "origin", "work")
        r = self.depart()
        self.assertIn("redundant: master, pr1407", r.stdout)
        r = self.depart("--prune")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.heads(), {"work"})  # the checked-out branch is never touched

    def test_local_only_commit_is_unpreserved_and_never_deleted(self):
        self.commit("u.txt", "unsaved")
        r = self.depart("--prune")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("local-only: unsaved (1 commit)", r.stdout)
        self.assertIn("departure: work NOT preserved", r.stdout)
        self.assertIn("unsaved", self.heads())

    def test_squash_merged_branch_whose_remote_was_deleted_is_not_redundant(self):
        self.commit("s.txt", "squashed")
        _git(self.a, "push", "-q", "origin", "squashed")
        _git(self.sb.seed, "push", "-q", "origin", "--delete", "squashed")  # deleted since fetch
        _git(self.a, "checkout", "-q", "master")
        r = self.depart("--prune")
        self.assertIn("local-only: squashed", r.stdout)  # cached origin/squashed is not trusted
        self.assertIn("squashed", self.heads())

    def test_dirty_tree_stash_and_extra_worktree_block_prune_but_not_diagnosis(self):
        _git(self.a, "branch", "pr1407", "origin/master")
        (self.a / "dirty.txt").write_text("d\n")
        r = self.depart("--prune")
        self.assertIn("untracked or changed: 1", r.stdout)
        self.assertIn("prune refused", r.stdout)
        self.assertIn("pr1407", self.heads())
        (self.a / "dirty.txt").unlink()
        (self.a / "s.txt").write_text("s\n")
        _git(self.a, "stash", "-u", "-q")
        r = self.depart("--prune")
        self.assertIn("stashes: 1", r.stdout)
        self.assertIn("prune refused", r.stdout)
        self.assertNotEqual(r.returncode, 0)
        _git(self.a, "stash", "drop", "-q")
        _git(self.a, "worktree", "add", "-q", str(self.tmp / "wt"), "-b", "other")
        r = self.depart("--prune")
        self.assertIn("worktrees: 2", r.stdout)
        self.assertIn("prune refused", r.stdout)

    def test_detached_head_with_unreachable_commit_is_unpreserved(self):
        _git(self.a, "checkout", "-q", "--detach")
        (self.a / "d.txt").write_text("d\n")
        _git(self.a, "add", "d.txt")
        _git(self.a, "commit", "-qm", "detached")
        r = self.depart()
        self.assertIn("detached HEAD: 1 commit on no live remote branch", r.stdout)
        self.assertIn("departure: work NOT preserved", r.stdout)

    def test_fetch_failure_or_missing_remote_is_unknown_and_mutates_nothing(self):
        _git(self.a, "branch", "pr1407", "origin/master")
        _git(self.a, "remote", "set-url", "origin", str(self.tmp / "gone.git"))
        r = self.depart("--prune")
        self.assertIn("departure: UNKNOWN", r.stdout)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("pr1407", self.heads())

    def test_output_is_sanitised(self):
        self.commit("secret-name.txt", "work")
        r = self.depart()
        self.assertNotIn(
            "secret-name.txt", r.stdout
        )  # counts and ref names only, no paths or diffs


class DepartBatchTests(unittest.TestCase):
    """depart-latency: one query for all the refs, with the answer the per-ref check gave.

    `per_ref` below is that earlier check, one process a ref, kept here as the oracle.
    """

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = pathlib.Path(self._tmp.name)
        self.sb = Sandbox(self.tmp)
        self.a = self.sb.clone("a")

    def tearDown(self):
        self._tmp.cleanup()

    def grow(self, repo, *parents, name="c"):
        """A new commit on `parents`, on no branch."""
        tree = _git(repo, "rev-parse", "origin/master^{tree}")
        flags = [flag for parent in parents for flag in ("-p", parent)]
        return _git(repo, "commit-tree", tree, "-m", name, *flags)

    def publish(self, repo, **branches):
        """Set branches on origin without leaving a tracking ref in `repo`."""
        refs = [f"+{sha}:refs/heads/{name}" for name, sha in branches.items()]
        _git(repo, "push", "-q", str(self.sb.remote), *refs)
        for name in branches:  # newer git writes one even for a push to origin's path
            _git(repo, "update-ref", "-d", f"refs/remotes/origin/{name}")

    def load(self, repo):
        (repo / ".git" / "info" / "exclude").write_text("__pycache__/\n")  # `module` leaves one
        return module(repo)

    def depart(self, *args, repo=None, during=None):
        """(exit status, output, the git commands run); `during` may act before each command."""
        m = self.load(repo or self.a)
        real, calls = m.git, []

        def spy(*argv, **kw):
            calls.append(argv)
            if during:
                during(argv)
            return real(*argv, **kw)

        m.git = spy
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            rc = m.depart(prune="--prune" in args)
        return rc, out.getvalue(), calls

    def per_ref(self, repo):
        def run(*args):
            return subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True)

        _git(repo, "fetch", "-q", "--no-tags", "--prune", "origin")
        live = {row.split()[0] for row in _git(repo, "ls-remote", "--heads", "origin").splitlines()}
        here = [sha for sha in live if not run("cat-file", "-e", f"{sha}^{{commit}}").returncode]
        count = {}
        rows = _git(repo, "for-each-ref", "--format=%(refname:short) %(objectname)", "refs/heads")
        for row in [*rows.splitlines(), f"HEAD {_git(repo, 'rev-parse', 'HEAD')}"]:
            name, sha = row.split()
            count[name] = int(_git(repo, "rev-list", "--count", sha, "--not", *here))
        detached = count.pop("HEAD")
        lines = [f"redundant: {', '.join(sorted(n for n in count if not count[n])) or 'none'}"]
        lines += [
            f"local-only: {name} ({n} commit{'' if n == 1 else 's'})"
            for name, n in sorted(count.items())
            if n
        ]
        lines += [f"detached HEAD: {detached} commit on no live remote branch"] if detached else []
        return lines, int(any(count.values()) or detached > 0)

    def test_random_histories_get_the_per_ref_answer(self):
        verdicts = set()
        for seed in range(8):
            rng = random.Random(seed)
            a = self.sb.clone(f"r{seed}")
            pool = [_git(a, "rev-parse", "origin/master")]
            for i in range(24):  # merges, and now and then an unrelated root
                parents = rng.sample(pool, min(len(pool), rng.choice((0, 1, 1, 1, 2))))
                pool.append(self.grow(a, *parents, name=f"{seed}.{i}"))
            self.publish(a, **{f"r{seed}-{i}": sha for i, sha in enumerate(rng.sample(pool, 9))})
            top = self.grow(self.sb.seed, "origin/master", name=f"{seed}.elsewhere")
            self.publish(self.sb.seed, **{f"r{seed}-absent": top})
            for i, sha in enumerate(rng.sample(pool, rng.choice((1, 6)))):
                _git(a, "branch", f"local-{i}", sha)
            _git(a, "checkout", "-q", "--detach", rng.choice(pool))
            rc, out, _ = self.depart(repo=a)
            lines, status = self.per_ref(a)
            self.assertEqual((rc, out.splitlines()[: len(lines)]), (status, lines), f"seed {seed}")
            self.assertIn("untracked or changed: 0", out.splitlines()[len(lines)])
            verdicts.add(rc)
        self.assertEqual(verdicts, {0, 1})  # the histories exercise both answers

    def test_git_processes_do_not_grow_with_the_branches_on_origin(self):
        _git(self.a, "checkout", "-q", "-b", "mine", self.grow(self.a, "origin/master"))
        few = len(self.depart()[2])
        heads = {f"n{i}": self.grow(self.a, "origin/master", name=f"n{i}") for i in range(40)}
        self.publish(self.a, **heads)
        rc, out, calls = self.depart()
        self.assertEqual((rc, len(calls)), (1, few), out)
        self.publish(self.a, mine=_git(self.a, "rev-parse", "mine"))
        rc, out, calls = self.depart()
        self.assertEqual(rc, 0, out)
        self.assertLess(len(calls), few)

    def test_origin_that_lists_but_cannot_be_fetched_settles_only_what_is_already_here(self):
        _git(self.a, "branch", "old", "origin/master")
        _git(self.a, "config", "remote.origin.fetch", "+refs/heads/gone:refs/remotes/origin/gone")
        rc, out, calls = self.depart()
        self.assertEqual(rc, 0, out)  # each tip is on a branch that origin lists now
        self.assertNotIn("fetch", [c[0] for c in calls])
        _git(self.a, "checkout", "-q", "-b", "mine", self.grow(self.a, "origin/master"))
        rc, out, _ = self.depart("--prune")
        self.assertEqual(rc, 1)
        self.assertIn("departure: UNKNOWN", out)
        self.assertTrue(_git(self.a, "rev-parse", "old"))  # and nothing was pruned

    def test_origin_lost_after_the_first_listing_is_unknown(self):
        _git(self.a, "checkout", "-q", "-b", "mine", self.grow(self.a, "origin/master"))
        listings = []

        def lose(argv):
            listings.extend(argv[:1] if argv[0] == "ls-remote" else [])
            if len(listings) == 2:
                _git(self.a, "remote", "set-url", "origin", str(self.tmp / "gone.git"))

        rc, out, _ = self.depart("--prune", during=lose)
        self.assertEqual(rc, 1)
        self.assertIn("departure: UNKNOWN", out)

    def test_work_under_a_branch_that_moved_on_is_found_by_fetching(self):
        self.moved_on()
        rc, out, calls = self.depart()
        self.assertEqual(rc, 0, out)
        self.assertEqual([c[0] for c in calls].count("fetch"), 1)

    def test_a_master_that_moved_on_is_settled_without_fetching_every_branch(self):
        self.sb.commit("later.txt", "later")
        _git(self.a, "config", "remote.origin.fetch", "+refs/heads/gone:refs/remotes/origin/gone")
        _git(self.a, "update-ref", "-d", "refs/remotes/origin/master")
        rc, out, calls = self.depart()
        self.assertEqual(rc, 0, out)
        fetches = [c for c in calls if c[0] == "fetch"]
        self.assertEqual([c[-2:] for c in fetches], [("origin", "refs/heads/master")])

    def test_a_clone_that_fetches_into_its_own_branches_keeps_its_unpushed_work(self):
        mine = self.grow(self.a, "origin/master")
        _git(self.a, "branch", "mine", mine)
        moved = self.grow(self.sb.seed, "origin/master", name="moved")
        self.publish(self.sb.seed, mine=moved)
        _git(self.a, "config", "remote.origin.fetch", "+refs/heads/*:refs/heads/*")
        rc, out, _ = self.depart()
        self.assertEqual(rc, 1, out)
        self.assertEqual(_git(self.a, "rev-parse", "mine"), mine)

    def test_a_branch_name_with_unicode_spaces_is_read_whole(self):
        sha = self.grow(self.a, "origin/master")
        for i, space in enumerate(("\u00a0", "\u2028", "\u0085")):
            self.publish(self.a, **{f"a{space}b{i}": sha})
        _git(self.a, "branch", "x\u2028y", sha)
        rc, out, _ = self.depart()
        self.assertEqual(rc, 0, out)

    def corrupt(self, repo, sha):
        path = repo / ".git" / "objects" / sha[:2] / sha[2:]
        path.chmod(0o644)
        path.write_bytes(b"not an object")

    def test_an_unreadable_live_head_costs_only_its_own_answer(self):
        good, bad = (self.grow(self.a, "origin/master", name=n) for n in ("good", "bad"))
        self.publish(self.a, good=good, bad=bad)
        _git(self.a, "branch", "work", good)
        self.corrupt(self.a, bad)
        rc, out, _ = self.depart()
        self.assertEqual(rc, 0, out)
        self.assertIn("redundant: master, work", out)

    def test_a_tracking_ref_to_an_unreadable_commit_is_unknown(self):
        bad = self.grow(self.a, "origin/master", name="bad")
        self.publish(self.a, bad=bad)
        _git(self.a, "update-ref", "refs/remotes/origin/bad", bad)
        self.corrupt(self.a, bad)
        rc, out, _ = self.depart("--prune")
        self.assertEqual(rc, 1)
        self.assertIn("departure: UNKNOWN", out)

    def test_an_unreadable_local_tip_is_never_preserved_or_pruned(self):
        good, bad = (self.grow(self.a, "origin/master", name=n) for n in ("good", "bad"))
        self.publish(self.a, good=good)
        _git(self.a, "branch", "work", good)
        _git(self.a, "branch", "broken", bad)
        self.corrupt(self.a, bad)
        rc, out, _ = self.depart("--prune")
        self.assertEqual(rc, 1, out)
        self.assertNotIn("work preserved", out)
        self.assertTrue((self.a / ".git" / "refs" / "heads" / "broken").exists())
        m = module(self.a)  # the walk itself blames only the broken tip
        self.assertEqual(m._unique_commits({good, bad}, {good}), {good: 0, bad: None})

    def test_an_unreadable_parent_is_not_mistaken_for_the_end_of_history(self):
        lost = self.grow(self.a, "origin/master", name="lost")
        tip = self.grow(self.a, lost, name="tip")
        self.corrupt(self.a, lost)
        m = module(self.a)
        self.assertEqual(m._unique_commits({tip}, set()), {tip: None})

    def test_a_damaged_local_ref_is_unknown_not_skipped(self):
        # git leaves it out of `for-each-ref` and `stash list`, with a warning and exit 0
        (self.a / "w.txt").write_text("w\n")
        _git(self.a, "stash", "-u", "-q")
        _git(self.a, "branch", "work", self.grow(self.a, "origin/master"))
        _git(self.a, "tag", "keep", "work")
        refs = self.a / ".git" / "refs"
        for name in ("heads/work", "stash", "tags/keep"):
            whole = (refs / name).read_bytes()
            for damage in (b"", b"\0" * 41, b"0" * 40 + b"\n", b"junk\n"):
                (refs / name).write_bytes(damage)
                rc, out, _ = self.depart("--prune")
                self.assertEqual(rc, 1, (name, damage, out))
                self.assertIn("departure: UNKNOWN", out)
            (refs / name).write_bytes(whole)
        self.assertIn("NOT preserved", self.depart()[1])

    def test_a_damaged_tracking_ref_is_left_to_the_fetch_which_refuses(self):
        (self.a / ".git" / "refs" / "remotes" / "origin" / "master").write_bytes(b"")
        rc, out, calls = self.depart()
        self.assertIn("fetch", [c[0] for c in calls])
        self.assertEqual(rc, 1)
        self.assertIn("departure: UNKNOWN", out)

    def test_refs_that_cannot_be_listed_are_unknown(self):
        m = self.load(self.a)
        real = m.git
        out = io.StringIO()
        with (
            mock.patch.object(
                m, "git", lambda *a, **k: (1, "") if a[0] == "for-each-ref" else real(*a, **k)
            ),
            contextlib.redirect_stdout(out),
        ):
            self.assertEqual(m.depart(), 1)
        self.assertIn("departure: UNKNOWN (local refs unreadable)", out.getvalue())

    def moved_on(self):
        """`mine` is checked out here; origin has it only under a branch not fetched yet."""
        mine = self.grow(self.a, "origin/master")
        _git(self.a, "checkout", "-q", "-b", "mine", mine)
        self.publish(self.a, mine=mine)
        _git(self.sb.seed, "fetch", "-q", "origin")
        self.publish(self.sb.seed, mine=self.grow(self.sb.seed, mine))
        return mine

    def test_a_commit_made_while_the_fetch_runs_is_seen(self):
        mine = self.moved_on()

        def work(argv):
            if argv[0] == "fetch":
                _git(self.a, "update-ref", "refs/heads/mine", self.grow(self.a, mine, name="late"))

        rc, out, _ = self.depart(during=work)
        self.assertEqual(rc, 1)
        self.assertIn("local-only: mine (1 commit)", out)

    def test_a_branch_checked_out_while_the_fetch_runs_is_not_pruned(self):
        self.moved_on()

        def switch(argv):
            if argv[0] == "fetch":
                _git(self.a, "checkout", "-q", "master")

        rc, out, _ = self.depart("--prune", during=switch)
        self.assertEqual(rc, 0, out)
        self.assertIn("(pruned: mine)", out)
        self.assertEqual(_git(self.a, "branch", "--format=%(refname:short)"), "master")

    def test_a_branch_deleted_while_the_fetch_runs_proves_nothing(self):
        held = self.grow(self.a, "origin/master", name="held")
        self.publish(self.a, held=held)
        _git(self.a, "branch", "held", held)
        _git(self.a, "branch", "unsettled", self.grow(self.a, "origin/master", name="other"))

        def delete(argv):
            if argv[0] == "fetch":
                _git(self.sb.remote, "update-ref", "-d", "refs/heads/held")

        rc, out, _ = self.depart("--prune", during=delete)
        self.assertEqual(rc, 1)
        self.assertIn("local-only: held (1 commit)", out)
        self.assertEqual(_git(self.a, "rev-parse", "held"), held)

    def test_a_tip_that_is_a_tag_counts_the_commits_under_it(self):
        only = self.grow(self.a, "origin/master")
        _git(self.a, "tag", "-a", "-m", "t", "v1", only)
        tag = _git(self.a, "rev-parse", "refs/tags/v1")
        self.assertNotEqual(tag, only)
        _git(self.a, "symbolic-ref", "refs/heads/odd", "refs/tags/v1")
        rc, out, _ = self.depart("--prune")
        self.assertEqual(rc, 1)
        self.assertIn("local-only: odd (1 commit)", out)
        self.publish(self.a, kept=only)
        self.assertEqual(self.depart()[0], 0)
        m = module(self.a)
        tree = _git(self.a, "rev-parse", "HEAD^{tree}")
        self.assertEqual(m._unique_commits({tag, tree}, set())[tree], None)

    def test_history_still_unreadable_after_the_fetch_is_not_zero(self):
        m = self.load(self.a)
        _git(self.a, "branch", "odd", self.grow(self.a, "origin/master"))
        odd = _git(self.a, "rev-parse", "odd")

        def blind(tips, present):
            return {tip: None if tip == odd else 0 for tip in tips}

        for at, said in (("master", "local-only: odd (? commits)"), (odd, "departure: UNKNOWN")):
            _git(self.a, "checkout", "-q", at)
            out = io.StringIO()
            with (
                mock.patch.object(m, "_unique_commits", blind),
                contextlib.redirect_stdout(out),
            ):
                self.assertEqual(m.depart(prune=True), 1)
            self.assertIn(said, out.getvalue())
            self.assertEqual(_git(self.a, "rev-parse", "odd"), odd)

    def test_prune_keeps_a_branch_that_moves_and_still_deletes_the_others(self):
        for name in ("one", "two"):
            _git(self.a, "branch", name, "origin/master")
        late = self.grow(self.a, "origin/master")

        def move(argv):
            if argv[:3] == ("update-ref", "-d", "refs/heads/one"):
                _git(self.a, "update-ref", "refs/heads/one", late)

        _, out, _ = self.depart("--prune", during=move)
        self.assertIn("(pruned: two)", out)
        self.assertEqual(_git(self.a, "rev-parse", "one"), late)

    def partial(self, *flags):
        """A single-branch clone whose origin has 12 other branches, one of them over `mine`."""
        _git(self.sb.remote, "config", "uploadpack.allowFilter", "true")
        _git(self.sb.remote, "config", "uploadpack.allowAnySHA1InWant", "true")
        c = self.tmp / "c"
        _git(self.tmp, "clone", "-q", "--single-branch", *flags, self.sb.remote.as_uri(), str(c))
        mine = self.grow(c, "origin/master", name="mine")
        self.publish(c, mine=mine)
        seed = self.sb.seed
        _git(seed, "fetch", "-q", "origin")
        heads = {f"n{i}": self.grow(seed, "origin/master", name=f"n{i}") for i in range(12)}
        self.publish(seed, mine=self.grow(seed, mine), **heads)
        return c, mine

    def traced(self, repo):
        """(exit status, output, how many `git fetch` ran, those git started itself included)."""
        log = self.tmp / "trace"
        log.unlink(missing_ok=True)
        with mock.patch.dict(os.environ, {"GIT_TRACE2_EVENT": str(log)}):
            rc, out, _ = self.depart(repo=repo)
        rows = [json.loads(row) for row in log.read_text().splitlines()]
        starts = [row["argv"] for row in rows if row["event"] == "start"]
        return rc, out, sum("fetch" in argv for argv in starts)

    def test_a_partial_clone_never_fetches_the_heads_one_by_one(self):
        c, mine = self.partial("--filter=blob:none")
        rc, out, fetches = self.traced(c)
        self.assertEqual((rc, fetches), (0, 0), out)  # settled by master alone
        _git(c, "branch", "renamed", mine)  # origin has it only under `mine`
        rc, out, fetches = self.traced(c)
        self.assertEqual((rc, fetches), (0, 2), out)  # its refspec, then every absent head at once
        self.assertIn("redundant: master, renamed", out)

    def test_asking_one_at_a_time_does_not_fetch_one_at_a_time(self):
        c, _ = self.partial("--filter=blob:none")
        torn = self.grow(c, "origin/master", name="torn")
        self.publish(c, torn=torn)
        self.corrupt(c, torn)  # fails the batch, so each head is asked for alone
        rc, out, fetches = self.traced(c)
        self.assertEqual((rc, fetches), (0, 0), out)

    def test_a_full_single_branch_clone_reports_what_it_cannot_see_as_unpreserved(self):
        c, mine = self.partial()
        _git(c, "branch", "renamed", mine)  # origin has it only under `mine`
        rc, out, _ = self.depart(repo=c)
        self.assertEqual(rc, 1)
        self.assertIn("local-only: renamed (1 commit)", out)
        self.assertEqual(self.per_ref(c)[1], 1)
        _git(c, "branch", "-m", "renamed", "mine")
        self.assertEqual(self.depart(repo=c)[0], 0)  # found by its name; the old check missed it

    def test_retirement_still_fetches_the_evidence_it_reads(self):
        m = self.load(self.a)
        with mock.patch.object(m, "_verify_terminal_ownership"), mock.patch.object(m, "_frontier"):
            landed = self.grow(self.sb.seed, "origin/master", name="landed")
            self.publish(self.sb.seed, landed=landed)  # after this clone last fetched
            self.assertIsNotNone(m._verify_peer_disposition(self.a, "i", landed))
            _git(self.a, "config", "remote.origin.fetch", "+refs/heads/no:refs/remotes/origin/no")
            with self.assertRaisesRegex(RuntimeError, "could not be fetched"):
                m._verify_peer_disposition(self.a, "i", landed)


class PeerCloneDepartTests(unittest.TestCase):
    """Shared-filesystem runtimes (SWARM.md): a custodian checks a finished peer's own clone.

    `depart --repo DIR` runs the same read-only check on another checkout, so a launcher whose
    harness has no `unpushed_work` flag can inspect each peer's clone itself. It never prunes
    a peer's refs, and a path that is not the top of a checkout is unknown, not preserved.
    """

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = pathlib.Path(self._tmp.name)
        self.sb = Sandbox(self.tmp)
        self.launcher = self.sb.clone("launcher")
        self.peer = self.sb.clone("peer")

    def tearDown(self):
        self._tmp.cleanup()

    def check(self, *args):
        return tool(self.launcher, "swarm.py", "depart", "--repo", *map(str, args))

    def test_peer_with_local_only_commit_is_not_preserved(self):
        _git(self.peer, "checkout", "-q", "-b", "work")
        (self.peer / "w.txt").write_text("w\n")
        _git(self.peer, "add", "w.txt")
        _git(self.peer, "commit", "-qm", "w")
        r = self.check(self.peer)
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("local-only: work (1 commit)", r.stdout)
        _git(self.peer, "push", "-q", "origin", "work")
        r = self.check(self.peer)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("departure: work preserved", r.stdout)

    def test_peer_dirty_tree_is_seen_and_launcher_state_is_irrelevant(self):
        (self.launcher / "mine.txt").write_text("launcher's own change\n")
        r = self.check(self.peer)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)  # the peer, not the launcher
        (self.peer / "dirty.txt").write_text("d\n")
        r = self.check(self.peer)
        self.assertIn("untracked or changed: 1", r.stdout)
        self.assertNotEqual(r.returncode, 0)

    def test_prune_is_refused_and_nothing_changes(self):
        _git(self.peer, "branch", "pr1407", "origin/master")
        r = tool(self.launcher, "swarm.py", "depart", "--repo", str(self.peer), "--prune")
        self.assertEqual(r.returncode, 2)
        self.assertIn("pr1407", _git(self.peer, "branch", "--format=%(refname:short)"))

    def test_subdirectory_or_missing_path_is_unknown(self):
        for bad in (self.peer / "frontier", self.tmp / "absent"):
            r = self.check(bad)
            self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
            self.assertIn("departure: UNKNOWN", r.stdout)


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
        q = (dt.datetime.now(dt.timezone.utc) + dt.timedelta(minutes=45)).strftime(
            "%Y-%m-%dT%H:%MZ"
        )
        sb = Sandbox(self.tmp, SETTINGS + f'quiet_at = "{q}"\n', cap="max_live_holds = 2\n")
        a = sb.clone("a")
        r = tool(a, "frontier.py", "claim", "c1", "--by", "test", "--hours", "8")
        s = self._session(r)
        self.assertIn("CLOSING", r.stdout)
        expires = r.stdout.split("until ")[1].split(";")[0]
        self.assertLessEqual(
            dt.datetime.fromisoformat(expires),
            dt.datetime.fromisoformat(q.replace("Z", ":00+00:00")),
        )
        r = tool(a, "frontier.py", "renew", "c1", "--session", s, "--hours", "8")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        renewed = r.stdout.split("renewed until ")[1].strip()
        self.assertLessEqual(
            dt.datetime.fromisoformat(renewed),
            dt.datetime.fromisoformat(q.replace("Z", ":00+00:00")),
        )

    def test_quiet_passed_refuses_new_work_but_not_release(self):
        sb = Sandbox(self.tmp, cap="max_live_holds = 2\n")
        a = sb.clone("a")
        s = self._session(tool(a, "frontier.py", "claim", "c1", "--by", "test"))
        sb.commit("frontier/swarm.toml", SETTINGS + 'quiet_at = "2020-01-01T00:00Z"\n', "quiet")
        for args in (("renew", "c1", "--session", s), ("verify", "c1", "--session", s)):
            r = tool(a, "frontier.py", *args)
            self.assertNotEqual(r.returncode, 0, args)
            self.assertIn("QUIET", r.stdout + r.stderr, args)
        r = tool(a, "frontier.py", "release", "c1", "--session", s)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_quiet_reaches_a_worker_that_has_not_fetched(self):
        """The review's finding: every checkpoint must fetch before it reads the rest state."""
        sb = Sandbox(self.tmp, cap="max_live_holds = 2\n")
        a = sb.clone("a")
        s = self._session(tool(a, "frontier.py", "claim", "c1", "--by", "test"))
        sb.commit("frontier/swarm.toml", SETTINGS + 'quiet_at = "2020-01-01T00:00Z"\n', "quiet")
        for args in (("renew", "c1", "--session", s), ("verify", "c1", "--session", s)):
            r = tool(a, "frontier.py", *args)  # no manual fetch here
            self.assertNotEqual(r.returncode, 0, (args, r.stdout))
            self.assertIn("QUIET", r.stdout + r.stderr, args)

    def test_flux_refuses_under_drain(self):
        sb = Sandbox(self.tmp, cap="max_live_holds = 2\n")
        a = sb.clone("a")
        r = tool(a, "swarm.py", "run", "start", "--mode", "flux")
        tag = r.stdout.split()[1]
        sb.commit("frontier/limits.toml", "max_live_holds = 0\n", "drain")
        r = tool(
            a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5"
        )  # no manual fetch
        self.assertIn("drain", r.stdout + r.stderr)
        self.assertNotEqual(r.returncode, 0)
        sb.commit("frontier/limits.toml", "max_live_holds = 2\n", "reopen")
        sb.commit("frontier/swarm.toml", SETTINGS + 'quiet_at = "2020-01-01T00:00Z"\n', "quiet")
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5", *OBS)
        self.assertIn("QUIET", r.stdout + r.stderr)
        self.assertNotEqual(r.returncode, 0)
        sb.commit("frontier/swarm.toml", SETTINGS, "open")
        (sb.seed / "frontier/limits.toml").unlink()
        _git(sb.seed, "commit", "-qam", "limits lost")
        _git(sb.seed, "push", "-q", "origin", "master")
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5", *OBS)
        self.assertIn("missing after migration", r.stdout + r.stderr)

    def test_consolidation_hold_cannot_pass_verify_for_an_idea(self):
        sb = Sandbox(self.tmp, cap="max_live_holds = 2\n")
        sb.commit(
            "frontier/claims/c2.toml", CLAIM.replace('"c1"', '"c2"').replace('"open"', '"idea"')
        )
        a = sb.clone("a")
        s = self._session(tool(a, "frontier.py", "claim", "c2", "--by", "t", "--consolidate"))
        r = tool(a, "frontier.py", "verify", "c2", "--session", s)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("consolidation hold", r.stdout + r.stderr)

    def test_deleting_swarm_settings_is_refused(self):
        sb = Sandbox(self.tmp)
        a = sb.clone("a")
        _git(a, "rm", "-q", "frontier/swarm.toml")
        _git(a, "commit", "-qm", "reopen by deletion")
        self.assertIn("silently reopen", tool(a, "frontier.py", "check").stdout)

    def test_unreadable_limits_read_as_quiet(self):
        sb = Sandbox(self.tmp, cap="max_live_holds = 2\n")
        sb.commit("frontier/limits.toml", "max_live_holds = [broken\n", "damage")
        a = sb.clone("a")
        r = tool(a, "frontier.py", "brief")
        self.assertIn("QUIET: the operational limits cannot be read", r.stdout)
        r = tool(a, "frontier.py", "claim", "c1", "--by", "test")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("QUIET", r.stdout + r.stderr)




class FlowRuleTests(unittest.TestCase):
    """The flux admission rule (sensate-flow-regulation) on the pure function and frozen traces."""

    @classmethod
    def setUpClass(cls):
        cls.m = module(REPO_ROOT)

    def obs(self, **kw):
        base = dict(
            live=0, max_live=10, spare=10, useful=0, pending=0, duplicates=0, capability_blocked=0
        )
        return {**base, **kw}

    def drain(self, flow, window, ceiling=4, **kw):
        """Charge until deferred within one window: (flow, admitted, last reason)."""
        o, n = self.obs(**kw), 0
        while True:
            flow, ok, why = self.m.flow_decide(
                flow, {**o, "live": o["live"] + n, "spare": o["spare"] - n}, window, ceiling
            )
            if not ok:
                return flow, n, why
            n += 1

    def test_deterministic_and_bounded_burst(self):
        a = self.drain(None, 0)
        self.assertEqual(a, self.drain(None, 0))
        self.assertEqual(a[1], 2)  # the start rate, not the ceiling
        flow = a[0]
        for w in range(1, 8):  # always absorbed: rises by one a window, never past the ceiling
            flow, n, _ = self.drain(flow, w, useful=99)
            self.assertLessEqual(n, 4)
        self.assertEqual(n, 4)

    def test_skipped_windows_earn_no_credit(self):
        flow, _, _ = self.drain(None, 0)
        flow, n, _ = self.drain(flow, 50, useful=2)  # forty-nine idle windows later
        self.assertEqual(n, 3)

    def test_unabsorbed_admissions_halve_but_never_starve(self):
        flow, _, _ = self.drain(None, 0)
        flow, n1, _ = self.drain(flow, 1, useful=2)  # 3
        flow, n2, _ = self.drain(flow, 2, useful=1)  # partly absorbed: held at 3
        flow, n3, _ = self.drain(flow, 3, useful=0)  # nothing absorbed: halved to 1
        flow, n4, _ = self.drain(flow, 4, useful=0)  # max(1, 1 // 2)
        self.assertEqual((n1, n2, n3, n4), (3, 3, 1, 1))

    def test_restraints_pause_name_their_repair_and_recover_slowly(self):
        flow, _, _ = self.drain(None, 0)
        flow, n, why = self.drain(flow, 1, useful=2, duplicates=1)
        self.assertEqual((n, flow["rate"]), (0, 0))
        self.assertIn("review them", why)
        flow, n, why = self.drain(flow, 2, pending=5, useful=1)
        self.assertEqual(n, 0)
        self.assertIn("exact-head review", why)
        flow, n, _ = self.drain(flow, 3, pending=2, useful=3)  # cleared: resumes at one
        self.assertEqual(n, 1)

    def test_capacity_supply_and_capability_defer_without_changing_rate(self):
        flow, _, why = self.drain(None, 0, live=10)
        self.assertIn("capacity", why)
        self.assertEqual(flow["rate"], 2)
        _, n, why = self.drain(None, 0, spare=0, capability_blocked=1)
        self.assertEqual(n, 0)
        self.assertIn("report the unmet capability", why)
        _, _, why = self.drain(None, 0, spare=0)
        self.assertIn("nothing to repair", why)

    def test_lowered_ceiling_applies_at_once_and_zero_stops(self):
        flow, _, _ = self.drain(None, 0)
        flow, _, _ = self.drain(flow, 1, useful=2)
        self.assertEqual(self.drain(dict(flow, admitted=0), 1, ceiling=1)[1], 1)
        self.assertEqual(self.drain(None, 0, ceiling=0)[1], 0)

    def test_frozen_traces_replay_as_registered(self):
        fl = REPO_ROOT / "frontier" / "flux"
        expect = {
            "replay-03c7dc.json": [2, 0, 0, 0],
            "synthetic-abundant.json": [2, 3, 4, 4, 4, 4],
            "synthetic-congestion.json": [2, 3, 0, 0, 1, 2, 3],
            "synthetic-depleting.json": [2, 2, 0, 1],
            "synthetic-congestion-recovery.json": [2, 3, 1, 1, 0, 1, 2],
        }
        for name, admitted in expect.items():
            trace = json.loads((fl / name).read_text(encoding="utf-8"))
            self.assertEqual([r[1] for r in self.m.replay(trace, 4)], admitted, name)
            fixed = [r[1] for r in self.m.replay(trace, 4, fixed=4)]
            self.assertGreaterEqual(sum(fixed), sum(admitted), name)
        last = self.m.replay(json.loads((fl / "replay-03c7dc.json").read_text()), 4)[-1]
        self.assertIn("recruitment stops", last[3])

    def test_recovery_lane_admits_one_per_window_only_against_sensed_remedies(self):
        flow, _, _ = self.drain(None, 0)
        # Congestion pauses ordinary inflow; two sensed remedies still admit exactly one a window.
        flow, n, why = self.drain(flow, 1, useful=2, pending=6, recovery=2)
        self.assertEqual((n, flow["rate"], flow["admitted"], flow["recovery"]), (1, 0, 0, 1))
        self.assertIn("integration congestion", why)
        # No remedy sensed: nobody, and the reason says why (an unknown projection supplies none).
        _, n, why = self.drain(
            dict(flow, window=2), 2, pending=6, recovery=0, recovery_note="snapshot not fresh"
        )
        self.assertEqual(n, 0)
        self.assertIn("no recovery admission: snapshot not fresh", why)
        # A full house, or the owner's zero ceiling, closes the lane too.
        self.assertEqual(self.drain(None, 0, duplicates=1, recovery=3, live=10)[1], 0)
        self.assertEqual(self.drain(None, 0, duplicates=1, recovery=3, ceiling=0)[1], 0)
        # Relief is the signal clearing, not the remedy's admission: the rate restarts at 1.
        flow, n, _ = self.drain(flow, 2, useful=3, pending=0)
        self.assertEqual((n, flow["rate"]), (1, 1))

    def test_recovery_admissions_fail_closed(self):
        m = module(REPO_ROOT)
        self.assertEqual(m.recovery_admissions(None, 5)[0], 0)  # arrivals unknown
        self.assertEqual(m.recovery_admissions(-1, 5)[0], 0)  # negative arrivals fail closed
        m.sense_recovery = lambda can=None: (None, None, None, "sensor down")
        self.assertEqual(m.recovery_admissions(0, 5), (0, "sensor down"))
        eligible = {"claim:a": ("r1",), "integration:7:" + "a" * 40: ("r2", "r3")}
        m.sense_recovery = lambda can=None: ({"eligible": eligible, "blocked": ()}, None, None, [])
        self.assertEqual(m.recovery_admissions(0, 5)[0], 2)
        self.assertEqual(m.recovery_admissions(1, 5)[0], 1)  # a pending arrival consumes supply
        self.assertEqual(m.recovery_admissions(0, 1)[0], 1)  # never beyond remaining capacity


class RegulationTests(unittest.TestCase):
    """`swarm.py regulate`: the regulatory swarm's scope, actions and launch bound."""

    @classmethod
    def setUpClass(cls):
        cls.m = module(REPO_ROOT)
        cls.pr = cls.m._tool("pressure_relief")
        cls.head = "b" * 40

    def card(self, cid, status="open", premises=("frontier/SWARM.md",), **kw):
        return {
            "id": cid,
            "status": status,
            "premises": list(premises),
            "needs": ["shell"],
            "needs_louis": "",
            **kw,
        }

    def frontier(self, claims, signals=(), prs=(), holds=None, can=("shell",)):
        live = lambda lease: lease.get("live", True)  # noqa: E731
        return self.m.regulation_frontier(
            self.pr,
            list(signals),
            claims=claims,
            all_holds=holds or {},
            live=live,
            prs=list(prs),
            can=set(can),
        )

    def test_scope_is_derived_from_premises_not_a_list(self):
        claims = [
            self.card("reg-a"),
            self.card("reg-b", status="done"),
            self.card("research", premises=("frontier/DECODER.md",)),
            self.card("reg-idea", status="idea"),
        ]
        self.assertEqual(self.m.regulation_ids(claims), ["reg-a"])
        out = self.frontier(claims)
        self.assertEqual(list(out["eligible"]), ["claim:reg-a"])

    def test_held_external_and_unknown_supply_nothing(self):
        claims = [
            self.card("held"),
            self.card("owner", needs_louis="decide"),
            self.card("rust", needs=["rust"]),
            self.card("review", status="review", pr=9),
        ]
        out = self.frontier(claims, holds={"held": (None, {"holder": "x"})})
        self.assertEqual(out["eligible"], {})
        self.assertEqual(len(out["blocked"]), 4)

    def test_draft_and_unpinned_prs_are_not_advertised_for_take_review(self):
        claims = [
            self.card("reg-draft", status="review", pr=11),
            self.card("reg-bad-head", status="review", pr=12),
        ]
        prs = [
            {"number": 11, "draft": True, "head": {"sha": self.head}, "body": "Claim: reg-draft\n"},
            {"number": 12, "head": {"sha": "short"}, "body": "Claim: reg-bad-head\n"},
        ]
        out = self.frontier(claims, prs=prs)
        self.assertEqual(out["eligible"], {})
        self.assertEqual(len(out["blocked"]), 2)

    def test_shared_integration_counts_once_and_routes_through_take_review(self):
        from unittest import mock

        claims = [self.card("reg-pr", status="review", pr=7)]
        prs = [{"number": 7, "head": {"sha": self.head}, "body": "Claim: reg-pr\n"}]
        red = self.pr.Signal(
            f"integration-check:7:{self.head}",
            f"integration:7:{self.head}",
            "terminal check failure: no-ai-attribution",
        )
        unrelated = self.pr.Signal(
            f"integration-check:8:{self.head}", f"integration:8:{self.head}", "red"
        )
        with mock.patch.dict(self.pr.OBSERVED_ANCESTRY, {(self.head, self.head): True}):
            out = self.frontier(claims, signals=[red, unrelated], prs=prs,
                                holds={"reg-pr": (None, {"holder": "producer", "live": False,
                                                        "base": self.head})})
        self.assertEqual(list(out["eligible"]), [f"integration:7:{self.head}"])
        self.assertEqual(
            len(out["eligible"][f"integration:7:{self.head}"]), 2
        )  # two roots, one action
        self.assertIn(
            "take-review reg-pr --pr 7", out["actions"][f"integration:7:{self.head}"].reason
        )

    def test_bound_is_a_ceiling_with_floor_zero(self):
        b = self.m.regulatory_bound
        eligible = {"claim:a": (), "claim:b": (), f"integration:7:{self.head}": ()}
        self.assertEqual(b(eligible, 0, 20, 10)[0], 3)  # never fills spare launch slots
        self.assertEqual(b(eligible, 2, 20, 10)[0], 1)  # pending arrivals consume supply
        self.assertEqual(b(eligible, 5, 20, 10)[0], 0)
        self.assertEqual(b(eligible, 0, 20, 0)[0], 1)  # only the take-review needs no new hold
        self.assertEqual(b(eligible, 0, 20, 10, headroom=2)[0], 2)
        self.assertEqual(b({}, 0, 20, 10)[0], 0)  # empty means stop

    def test_regulate_reports_unavailable_without_the_live_adapter(self):
        with tempfile.TemporaryDirectory() as tmp:
            a = Sandbox(pathlib.Path(tmp)).clone("a")
            r = tool(a, "swarm.py", "regulate", "--arrivals", "0")
            self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
            self.assertIn("unavailable; launch nobody", r.stdout)
            r = tool(a, "swarm.py", "regulate")
            self.assertIn("pending arrivals unknown", r.stdout)
            r = tool(a, "swarm.py", "regulate", "--arrivals", "-1")
            self.assertEqual(r.returncode, 1)
            self.assertIn("pending arrivals unknown or negative", r.stdout)
            r = tool(a, "swarm.py", "regulate", "--arrivals", "0", "--headroom", "-2")
            self.assertEqual(r.returncode, 1)
            self.assertIn("native headroom cannot be negative", r.stdout)


class RegulatoryDemandTests(unittest.TestCase):
    """Regulatory demand, eligibility and supply, kept distinct (owner direction, 2 December 2026).

    Frozen before implementation. The fixtures are this morning's incidents: a parked
    consolidation integration (#2003 behind #2202), moved-head completion of a recurring claim
    (#2164, finish-review-recurring-moved-head), independent recovery of a stranded reservation
    (#1816, stranded-lease-recovery), preservation of interrupted work held by a vanished
    checkout (take-review-parked-consolidation's clone), and late verified custody evidence after
    a stopped run (pulse-durable-terminal-receipts). A regulatory mechanism is recognised by its
    declared function, not by which file it lives in; zero eligible launches is not zero demand.
    """

    H2202, H2003, BASE = "a" * 40, "c" * 40, "d" * 40

    @classmethod
    def setUpClass(cls):
        cls.m = module(REPO_ROOT)
        cls.pr = cls.m._tool("pressure_relief")

    def card(self, cid, status="open", premises=("frontier/tools/frontier.py",), **kw):
        return {"id": cid, "status": status, "premises": list(premises), "needs": ["shell"],
                "needs_louis": "", "owned_paths": [], "mechanisms": [], **kw}

    def frontier(self, claims, prs=(), holds=None, max_open=None, open_count=None, deltas=()):
        from unittest import mock

        live = lambda lease: lease.get("live", True)  # noqa: E731
        obs = {
            "OBSERVED_ANCESTRY": {(self.BASE, self.H2003): True, (self.BASE, self.H2202): True},
            "OBSERVED_SHAPES": {(2003, self.H2003): True},
            "OBSERVED_HEAD_CARDS": {(2003, self.H2003): {"id": "preflight-scope-alignment",
                                                         "status": "idea"}},
        }
        with mock.patch.multiple(self.pr, **{k: dict(v) for k, v in obs.items()}):
            return self.m.regulation_frontier(
                self.pr, [], claims=claims, all_holds=holds or {}, live=live, prs=list(prs),
                can={"shell", "repo-write"}, max_open=max_open, open_count=open_count,
                deltas=deltas)

    # --- classification: function, not location -------------------------------------------

    def test_vocabulary_is_closed_and_names_regulatory_functions(self):
        for f in ("ownership", "admission", "integration", "reservation-liveness",
                  "contribution-terminality", "preservation", "custody", "recruitment",
                  "pressure-sensing", "recovery"):
            self.assertIn(f, self.m.REGULATORY_FUNCTIONS)

    def test_declared_function_is_regulatory_wherever_the_mechanism_lives(self):
        c = self.card("take-review-parked-consolidation", regulates=["ownership", "integration"],
                      premises=["frontier/tools/frontier.py", "frontier/tools/pressure_relief.py"])
        cls = self.m.regulatory_class(c)
        self.assertEqual(cls["functions"], ("integration", "ownership"))
        self.assertEqual(cls["source"], "declared")
        self.assertEqual(self.m.regulation_ids([c]), ["take-review-parked-consolidation"])

    def test_legacy_location_inference_is_kept_and_labelled(self):
        c = self.card("pulse-local-custody-barrier", status="review", pr=1808,
                      premises=["frontier/tools/swarm.py", "frontier/SWARM.md"])
        cls = self.m.regulatory_class(c)
        self.assertEqual(cls["source"], "inferred")
        self.assertEqual(self.m.regulation_ids([c]), ["pulse-local-custody-barrier"])

    def test_explicit_empty_declaration_opts_out_and_unknown_function_is_malformed(self):
        research = self.card("research-on-swarm-doc", regulates=[], premises=["frontier/SWARM.md"])
        self.assertEqual(self.m.regulatory_class(research)["source"], None)
        self.assertEqual(self.m.regulation_ids([research]), [])
        bad = self.card("typo", regulates=["ownrship"])
        cls = self.m.regulatory_class(bad)
        self.assertIn("ownrship", cls["error"])
        # A malformed declaration is visible demand (fail closed), never silently dropped.
        self.assertIn("typo", self.m.regulatory_demand([bad]))

    def test_unadmitted_regulatory_claims_are_demand_but_not_admitted_scope(self):
        claims = [
            self.card("finish-review-recurring-moved-head", status="idea",
                      regulates=["contribution-terminality", "reservation-liveness"]),
            self.card("done-one", status="done", regulates=["ownership"]),
            self.card("dropped-one", status="dropped", regulates=["ownership"]),
        ]
        self.assertEqual(self.m.regulation_ids(claims), [])
        self.assertEqual(self.m.regulatory_demand(claims), ["finish-review-recurring-moved-head"])

    def test_every_declared_regulates_on_this_checkout_is_known(self):
        import tomllib

        bad = {}
        for path in sorted((REPO_ROOT / "frontier" / "claims").glob("*.toml")):
            card = tomllib.loads(path.read_text())
            if "regulates" in card and self.m.regulatory_class(card)["error"]:
                bad[path.name] = self.m.regulatory_class(card)["error"]
        self.assertEqual(bad, {})

    # --- the five incidents -----------------------------------------------------------------

    def parked(self):
        claims = [
            self.card("take-review-parked-consolidation", status="review", pr=2202,
                      regulates=["ownership", "integration"],
                      links=["https://github.com/lmmx/mibz2/pull/2003"]),
            self.card("preflight-scope-alignment", status="idea",
                      premises=["docs/RELEASING.md"]),
        ]
        prs = [
            {"number": 2202, "head": {"sha": self.H2202},
             "body": "Claim: take-review-parked-consolidation\n"},
            {"number": 2003, "head": {"sha": self.H2003},
             "body": "Claim: preflight-scope-alignment\n"},
        ]
        holds = {
            "take-review-parked-consolidation": (None, {"holder": "codex", "live": False,
                                                       "released": True, "base": self.BASE}),
            "preflight-scope-alignment": (None, {"holder": "codex", "live": True,
                                                 "purpose": "consolidation", "phase": "parked",
                                                 "pr": 2003, "base": self.BASE,
                                                 "producer": "codex"}),
        }
        return claims, prs, holds

    def test_parked_consolidation_repair_and_its_verification_dependency_are_actions(self):
        claims, prs, holds = self.parked()
        out = self.frontier(claims, prs=prs, holds=holds)
        self.assertIn("take-review-parked-consolidation", out["demand"])
        self.assertIn(f"integration:2202:{self.H2202}", out["eligible"])
        # done_when names #2003's disposition: operational verification follows the link.
        self.assertIn(f"integration:2003:{self.H2003}", out["eligible"])
        self.assertIn("take-review preflight-scope-alignment --pr 2003",
                      out["actions"][f"integration:2003:{self.H2003}"].reason)

    def test_parked_dependency_with_an_active_integration_holder_stays_visible_and_held(self):
        claims, prs, holds = self.parked()
        holds["preflight-scope-alignment"][1].update(phase="integration",
                                                     expires="2999-01-01T00:00:00+00:00")
        out = self.frontier(claims, prs=prs, holds=holds)
        self.assertNotIn(f"integration:2003:{self.H2003}", out["eligible"])
        why = dict(out["blocked"]).get("regulation:take-review-parked-consolidation", "")
        self.assertIn("active integration holder", " ".join(w for r, w in out["blocked"]))
        del why

    def test_a_linked_registration_pr_without_a_claim_names_its_actual_route(self):
        c = self.card("stranded-lease-recovery", status="idea", regulates=["recovery"],
                      links=["https://github.com/lmmx/mibz2/pull/1816"])
        prs = [{"number": 1816, "head": {"sha": self.H2202}, "body": "Claim: none\n"}]
        out = self.frontier([c], prs=prs, max_open=12, open_count=12)
        reasons = " ".join(w for _r, w in out["blocked"])
        self.assertIn("declares no claim", reasons)
        self.assertNotIn("not on master", reasons)

    def test_moved_head_recurring_completion_waits_on_admission_with_exact_obstruction(self):
        c = self.card("finish-review-recurring-moved-head", status="idea",
                      regulates=["contribution-terminality", "reservation-liveness"],
                      links=["https://github.com/lmmx/mibz2/pull/2164"])
        at_cap = self.frontier([c], max_open=12, open_count=12)
        self.assertEqual(at_cap["eligible"], {})
        self.assertEqual(at_cap["demand"], ["finish-review-recurring-moved-head"])
        reasons = " ".join(w for _r, w in at_cap["blocked"])
        self.assertIn("admit:finish-review-recurring-moved-head", reasons)
        self.assertIn("12/12", reasons)
        below = self.frontier([c], max_open=12, open_count=11)
        self.assertIn("admit:finish-review-recurring-moved-head", below["eligible"])
        self.assertIn("claim finish-review-recurring-moved-head --consolidate",
                      below["actions"]["admit:finish-review-recurring-moved-head"].reason)
        unknown = self.frontier([c])
        self.assertEqual(unknown["eligible"], {})
        self.assertIn("unknown", " ".join(w for _r, w in unknown["blocked"]))

    def test_stranded_reservation_recovery_is_demand_and_a_live_consolidation_holds_it(self):
        c = self.card("stranded-lease-recovery", status="idea",
                      regulates=["reservation-liveness", "recovery", "preservation"],
                      premises=["frontier/tools/frontier.py", "frontier/tools/pressure_relief.py"])
        held = self.frontier([c], max_open=12, open_count=11,
                             holds={"stranded-lease-recovery": (None, {"holder": "x",
                                                                       "purpose": "consolidation"})})
        self.assertEqual(held["eligible"], {})
        self.assertIn("held", " ".join(w for _r, w in held["blocked"]))
        self.assertEqual(held["demand"], ["stranded-lease-recovery"])

    def test_interrupted_work_held_by_a_vanished_checkout_is_not_revoked_or_duplicated(self):
        c = self.card("take-review-parked-consolidation", regulates=["ownership", "integration"],
                      owned_paths=["frontier/tools/frontier.py"])
        out = self.frontier([c], holds={"take-review-parked-consolidation":
                                        (None, {"holder": "codex", "live": True})})
        self.assertEqual(out["eligible"], {})
        self.assertEqual(out["demand"], ["take-review-parked-consolidation"])
        self.assertIn("held by codex", " ".join(w for _r, w in out["blocked"]))

    def test_late_custody_evidence_after_a_stopped_run_is_regulatory_demand(self):
        c = self.card("pulse-durable-terminal-receipts", status="idea",
                      regulates=["custody", "preservation"],
                      premises=["frontier/SWARM.md", "frontier/tools/swarm.py"])
        out = self.frontier([c], max_open=12, open_count=12)
        self.assertEqual(out["demand"], ["pulse-durable-terminal-receipts"])
        self.assertEqual(out["eligible"], {})

    # --- retention: an unchanged retained idea is obstructed, never silently re-admitted --------

    def retained(self, **kw):
        c = self.card("pulse-durable-terminal-receipts", status="idea",
                      regulates=["custody", "preservation"],
                      premises=["frontier/SWARM.md", "frontier/tools/swarm.py"], **kw)
        name = "2026-12-06-pulse-durable-terminal-receipts.md"
        body = (f"claim: {c['id']}\nby: claude-code\noutcome: done\n\n"
                f"**Retain obligations:** {self.m.fingerprint(c, [c])} | durable terminal event\n")
        return c, self.m.parse_delta(name, body)

    def test_retained_idea_at_its_fingerprint_is_obstructed_naming_the_delta(self):
        c, d = self.retained()
        out = self.frontier([c], max_open=12, open_count=0, deltas=[d])
        self.assertEqual(out["eligible"], {})
        self.assertNotIn(f"admit:{c['id']}", out["actions"])
        self.assertEqual(out["demand"], [c["id"]])
        reasons = dict(out["blocked"])
        self.assertIn("retained pending named lever", reasons[f"regulation:{c['id']}"])
        self.assertIn(d["name"], reasons[f"regulation:{c['id']}"])
        self.assertEqual(self.m.regulatory_bound(out["eligible"], 0, 40, 10)[0], 0)
        lines = "\n".join(self.m.regulation_report(out, 0))
        self.assertIn("retained pending named lever", lines)
        self.assertIn("Regulatory demand: 1", lines)
        # Without the retention the same claim is an eligible admission.
        bare = self.frontier([c], max_open=12, open_count=0)
        self.assertIn(f"admit:{c['id']}", bare["eligible"])

    def test_changed_obligations_restore_admission(self):
        c, d = self.retained()
        for key in ("question", "stop_test", "done_when"):
            changed = dict(c, **{key: "a materially new lever exists"})
            out = self.frontier([changed], max_open=12, open_count=0, deltas=[d])
            self.assertIn(f"admit:{c['id']}", out["eligible"], key)
        succ = self.card("successor", status="idea", regulates=["custody"],
                         links=[f"frontier/claims/{c['id']}.toml"])
        out = self.frontier([c, succ], max_open=12, open_count=0, deltas=[d])
        self.assertIn(f"admit:{c['id']}", out["eligible"])
        later = self.m.parse_delta("2026-12-07-pulse-durable-terminal-receipts-defer.md",
                                   f"claim: {c['id']}\nby: x\noutcome: done\n")
        out = self.frontier([c], max_open=12, open_count=0, deltas=[later, d])
        self.assertIn(f"admit:{c['id']}", out["eligible"])  # a later decision supersedes it

    def test_retention_never_suppresses_integration_or_verification_roots(self):
        c, d = self.retained(links=["https://github.com/lmmx/mibz2/pull/2202"])
        prs = [{"number": 2202, "head": {"sha": self.H2202}, "body": "Claim: other\n"},
               {"number": 2003, "head": {"sha": self.H2003},
                "body": "Claim: pulse-durable-terminal-receipts\n"}]
        out = self.frontier([c], prs=prs, max_open=12, open_count=0, deltas=[d])
        self.assertIn(f"integration:2202:{self.H2202}", out["actions"])
        self.assertIn(f"integration:2003:{self.H2003}", out["actions"])
        self.assertNotIn("retained pending", " ".join(w for _r, w in out["blocked"]))

    def test_retention_leaves_needs_louis_and_held_classifications_unchanged(self):
        c, d = self.retained(needs_louis="decide")
        out = self.frontier([c], max_open=12, open_count=0, deltas=[d])
        self.assertEqual(out["eligible"], {})
        self.assertNotIn("retained pending", " ".join(w for _r, w in out["blocked"]))
        c, d = self.retained()
        out = self.frontier([c], max_open=12, open_count=0, deltas=[d],
                            holds={c["id"]: (None, {"holder": "x", "live": True})})
        reasons = " ".join(w for _r, w in out["blocked"])
        self.assertIn("held by x", reasons)
        self.assertNotIn("retained pending", reasons)

    def test_retention_never_hides_a_release_critical_admission(self):
        c, d = self.retained(priority=1)
        out = self.frontier([c], max_open=12, open_count=0, deltas=[d])
        self.assertIn(f"admit:{c['id']}", out["eligible"])

    # --- reporting: empty eligibility is not health -------------------------------------------

    def test_report_separates_demand_eligibility_and_supply(self):
        c = self.card("finish-review-recurring-moved-head", status="idea",
                      regulates=["contribution-terminality"])
        out = self.frontier([c], max_open=12, open_count=12)
        lines = "\n".join(self.m.regulation_report(out, 0))
        self.assertIn("Regulatory demand: 1", lines)
        self.assertIn("finish-review-recurring-moved-head", lines)
        self.assertIn("contribution-terminality", lines)
        self.assertIn("12/12", lines)
        self.assertIn("not a healthy regulatory system", lines)
        self.assertNotIn("empty means stop", lines)
        none = self.frontier([])
        self.assertIn("no regulatory demand", "\n".join(self.m.regulation_report(none, 0)))

    def test_gates_are_not_relaxed_to_make_the_projection_nonzero(self):
        claims = [
            self.card("owner", regulates=["ownership"], needs_louis="decide"),
            self.card("rust", regulates=["ownership"], needs=["rust"]),
            self.card("held", regulates=["ownership"]),
        ]
        out = self.frontier(claims, holds={"held": (None, {"holder": "x"})},
                            max_open=12, open_count=0)
        self.assertEqual(out["eligible"], {})
        self.assertEqual(sorted(out["demand"]), ["held", "owner", "rust"])
        self.assertEqual(self.m.regulatory_bound(out["eligible"], 0, 40, 10)[0], 0)

    def test_admit_and_consolidate_actions_require_free_holds(self):
        # claim --consolidate consumes a budgeted live hold, so admit:/consolidate: cannot
        # supply launches when max_live_holds is full; integration take-review still can.
        b = self.m.regulatory_bound
        self.assertEqual(b({"admit:x": ["r"]}, 0, 40, 0, 10)[0], 0)
        self.assertEqual(b({"consolidate:x": ["r"]}, 0, 40, 0, 10)[0], 0)
        self.assertEqual(b({"admit:x": ["r"]}, 0, 40, 1, 10)[0], 1)
        self.assertEqual(b({"admit:x": ["r"], f"integration:2202:{self.H2202}": ["r"]},
                           0, 40, 0, 10)[0], 1)

    def test_zero_max_open_reports_exact_cap_instead_of_unknown(self):
        c = self.card("finish-review-recurring-moved-head", status="idea",
                      regulates=["contribution-terminality"])
        out = self.frontier([c], max_open=0, open_count=0)
        lines = "\n".join(self.m.regulation_report(out, 0))
        self.assertIn("open claims 0/0", lines)
        self.assertNotIn("open-claim count unknown", lines)

    # --- shared open-claim capacity: free slots are charged once across all admit actions ------

    def admits(self, n, open_count, max_open=15):
        claims = [self.card(f"reg-{i}", status="idea", regulates=["admission"]) for i in range(n)]
        return self.frontier(claims, max_open=max_open, open_count=open_count)

    def test_free_slots_bound_admit_supply_and_name_the_sharing(self):
        # (a) k free slots, n > k eligible admit candidates: at most k count toward the bound,
        # the rest are reported as sharing the slot(s), every acquisition command still listed.
        out = self.admits(5, open_count=13)
        self.assertEqual(len(out["eligible"]), 5)
        admits, free = self.m.admit_slots(out["eligible"], out["admission"])
        self.assertEqual((len(admits), free), (5, 2))
        n, bounds = self.m.regulatory_bound(out["eligible"], 0, 40, 10, free_slots=free)
        self.assertEqual(n, 2)
        self.assertEqual(bounds["free open slots"], 2)
        lines = "\n".join(self.m.regulation_report(out, 0, (n, bounds)))
        self.assertIn("5 admit actions share 2 free open-claim slot(s)", lines)
        for i in range(5):
            self.assertIn(f"claim reg-{i} --consolidate --by AGENT", lines)
        self.assertIn("free open slots 2", lines)
        # A claim: or take-review action still counts once on top of the shared slots.
        bound = self.m.regulatory_bound(
            dict(out["eligible"], **{"claim:x": ["r"], f"integration:7:{'a' * 40}": ["r"]}),
            0, 40, 10, free_slots=free)
        self.assertEqual(bound[0], 4)

    def test_at_the_cap_every_admit_stays_blocked(self):
        # (b) unchanged: at the cap each admit is blocked with the exact count, none eligible.
        out = self.admits(3, open_count=15)
        self.assertEqual(out["eligible"], {})
        for root, why in out["blocked"]:
            self.assertIn("open claims 15/15", why)
        self.assertNotIn("share", "\n".join(self.m.regulation_report(out, 0)))

    def test_slot_charge_leaves_non_admit_bounds_unchanged(self):
        # (c) without eligible admits (or with enough slots) the bound and report are unchanged.
        b = self.m.regulatory_bound
        eligible = {"claim:a": (), "claim:b": (), f"integration:7:{'a' * 40}": ()}
        self.assertEqual(b(eligible, 0, 20, 10, free_slots=0), b(eligible, 0, 20, 10))
        out = self.admits(2, open_count=10)
        free = self.m.admit_slots(out["eligible"], out["admission"])[1]
        self.assertEqual(b(out["eligible"], 0, 40, 10, free_slots=free)[0],
                         b(out["eligible"], 0, 40, 10)[0])
        self.assertNotIn("share", "\n".join(self.m.regulation_report(out, 0)))
        self.assertEqual(self.m.admit_slots(out["eligible"], (None, 15)),
                         (sorted(out["eligible"]), None))

    def test_a_retained_idea_takes_no_slot(self):
        c, d = self.retained()
        others = [self.card(f"reg-{i}", status="idea", regulates=["admission"]) for i in range(2)]
        out = self.frontier([c, *others], max_open=15, open_count=14, deltas=[d])
        self.assertEqual(sorted(out["eligible"]), ["admit:reg-0", "admit:reg-1"])
        self.assertIn("2 admit actions share 1 free", "\n".join(self.m.regulation_report(out, 0)))


PULSE = SETTINGS + """\
pulse_enabled = 1
pulse_generations = 3
pulse_wave_size = 2
pulse_max_launches = 5
pulse_minutes = 480
pulse_reserve_minutes = 30
pulse_check_minutes = 5
"""
QUEUE_HEAD = "# repo: lmmx/mibz2\n# channel: 145\n"


class PulseTests(unittest.TestCase):
    """pulsed-flux's frozen hermetic cases (frontier/claims/pulsed-flux.toml stop_test).

    Each sandbox has a real queue file, ready/hold tags and an evidence branch whose bundles
    record exact pins, so the barrier is the one `frontier.py workstation` reports.
    """

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = pathlib.Path(self._tmp.name)
        self.sb = Sandbox(self.tmp, PULSE)
        self.sb.commit("bench/workstation-queue.txt", QUEUE_HEAD, "queue")
        self.evidence({})
        self.a = self.sb.clone("a")

    def tearDown(self):
        self._tmp.cleanup()

    # ------------------------------------------------------------ fixtures

    def evidence(self, bundles):
        """Publish origin/evidence with {path: pinned sha} bundles (commit.txt inside each)."""
        import io
        import tarfile

        seed = self.sb.seed
        index = self.tmp / f"ev-index-{secrets_token()}"
        env = {**os.environ, **GIT_ENV, "GIT_INDEX_FILE": str(index)}
        placeholder = subprocess.run(
            ["git", "-C", str(seed), "hash-object", "-w", "--stdin"],
            input=b"evidence\n", capture_output=True, check=True, env=env,
        ).stdout.decode().strip()
        subprocess.run(
            ["git", "-C", str(seed), "update-index", "--add", "--cacheinfo",
             f"100644,{placeholder},README.md"], check=True, env=env,
        )
        for rel, pin in bundles.items():
            buf = io.BytesIO()
            with tarfile.open(fileobj=buf, mode="w:gz") as tf:
                data = f"{pin}\n".encode()
                ti = tarfile.TarInfo(name="run/commit.txt")
                ti.size = len(data)
                tf.addfile(ti, io.BytesIO(data))
            blob = subprocess.run(
                ["git", "-C", str(seed), "hash-object", "-w", "--stdin"],
                input=buf.getvalue(), capture_output=True, check=True, env=env,
            ).stdout.decode().strip()
            subprocess.run(
                ["git", "-C", str(seed), "update-index", "--add", "--cacheinfo",
                 f"100644,{blob},{rel}"], check=True, env=env,
            )
        tree = subprocess.run(
            ["git", "-C", str(seed), "write-tree"], capture_output=True, text=True, check=True,
            env=env,
        ).stdout.strip()
        sha = _git(seed, "commit-tree", tree, "-m", "evidence")
        _git(seed, "push", "-f", "origin", f"{sha}:refs/heads/evidence")

    def queue(self, *recipes):
        self.sb.commit(
            "bench/workstation-queue.txt",
            QUEUE_HEAD + "".join(f"{r} bench/{r} what it measures\n" for r in recipes),
            "queue " + " ".join(recipes),
        )

    def tag(self, kind, recipe, sha):
        _git(self.sb.seed, "push", "-f", "origin", f"{sha}:refs/tags/{kind}/{recipe}")

    def start(self, repo=None):
        r = tool(repo or self.a, "swarm.py", "run", "start", "--mode", "pulse")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        return r.stdout.split()[1]

    def open(self, tag, gen, unarchived=0, unhanded=0, uncertain=0, spare=5, repo=None):
        args = ["run", "open", tag, "--generation", str(gen), "--headroom", "5", "--arrivals", "0"]
        for k, v in (("unarchived", unarchived), ("unhanded", unhanded),
                     ("uncertain", uncertain), ("spare", spare)):
            if v is not None:
                args += [f"--{k}", str(v)]
        return tool(repo or self.a, "swarm.py", *args)

    def charge(self, tag, repo=None):
        _, data = self.record(tag)
        return tool(repo or self.a, "swarm.py", "run", "charge", tag,
                    "--generation", str(data["generation"]), "--attempt", str(data["attempts"] + 1),
                    "--spare", "5", "--headroom", "5", "--arrivals", "0")

    def record(self, tag):
        return module(self.a).read_ref(f"refs/heads/swarm/run/{tag}", "run.json")

    def edit(self, tag, **changes):
        m = module(self.a)
        sha, data = self.record(tag)
        data.update(changes)
        self.assertTrue(m.write_ref(f"refs/heads/swarm/run/{tag}", "run.json", data, sha, "edit")[0])

    def seed_sha(self):
        return _git(self.sb.seed, "rev-parse", "HEAD")

    # ------------------------------------------------------------ cases

    def draining_terminal_run(self):
        def run(*args):
            result = tool(self.a, "swarm.py", "run", *args)
            self.assertEqual(result.returncode, 0, result.stderr)
            return result.stdout

        tag = run("start", "--mode", "pulse", "--custody", "terminal").split()[1]
        shared = ["--headroom", "2", "--spare", "2", "--arrivals", "0"]
        run("open", tag, "--generation", "1", "--unarchived", "0", "--outstanding", "0",
            "--uncertain", "0", "--unhanded", "0", *shared)
        workers = [self.sb.clone("worker-one"), self.sb.clone("worker-two")]
        for n, worker in enumerate(workers, 1):
            run("charge", tag, "--generation", "1", "--attempt", str(n),
                "--peer", f"private-peer-{n}", "--repo", str(worker), *shared)
        run("note", tag, "--state", "draining", "--started", "2", "--unarchived", "2",
            "--archived", "0", "--blocked", "2", "--reason", "native inventory unavailable")
        return tag, workers

    def authorize_closure(self, tag, head):
        self.sb.commit("frontier/claims/pulse-reconnect-drain-recovery.toml",
                       f'expired_pulse_closure = "{tag}@{head}"\n', "authorise one expired pulse closure")

    def test_reconnect_deadline_closure_and_custody_after_registry_pruning(self):
        tag, workers = self.draining_terminal_run()
        # Preserve an unrelated uncommitted file, an active hold, and both private charge bindings.
        dirty = workers[0] / "research"
        dirty.write_text("work in progress")
        m = module(self.sb.clone("recovery"))
        hold = "refs/heads/hold/important"
        self.assertTrue(m.write_ref(hold, "ownership.json", {"keep": True}, "", "hold")[0])
        old_hold = m.read_ref(hold, "ownership.json")
        bindings = [(p / ".git/pulse-terminal-binding").read_bytes() for p in workers]
        head, before = self.record(tag)
        ptr = m.read_ref(m.FLUX_POINTER, "flux.json")
        self.authorize_closure(tag, head)
        result = tool(m.REPO, "swarm.py", "run", "recover", tag)
        self.assertEqual(result.returncode, 0, result.stderr)
        snapshot = json.loads(result.stdout)
        self.assertEqual(snapshot["local_binding"], "other checkout")
        self.assertEqual(snapshot["outstanding"], 2)
        self.assertIsNone(snapshot["native_headroom"])
        self.assertNotIn("private-peer-", result.stdout)
        self.assertFalse((m.REPO / ".git/frontier-instance").exists())
        self.assertFalse((m.REPO / ".git/pulse-terminal-key").exists())
        deadline = m._parse_time(before["custody_deadline"])
        m.now = lambda: deadline - dt.timedelta(seconds=1)
        with self.assertRaisesRegex(RuntimeError, "custody deadline"):
            m.pulse_recover(tag, head)
        self.assertEqual(self.record(tag), (head, before))
        m.now = lambda: deadline
        m.pulse_recover(tag, head)
        stopped, after = self.record(tag)
        self.assertEqual(_git(m.REPO, "rev-parse", stopped + "^"), head)
        self.assertEqual(after["state"], "stopped")
        for key in before.keys() - {"state", "reason", "updated_at"}:
            self.assertEqual(after[key], before[key], key)
        self.assertEqual(after["administrative_closure"]["source_head"], head)
        self.assertEqual(after["administrative_closure"]["outstanding"], 2)
        m.pulse_recover(tag, head)
        self.assertEqual(self.record(tag)[0], stopped)
        self.assertEqual(m.read_ref(m.FLUX_POINTER, "flux.json"), ptr)
        self.assertEqual(m.read_ref(hold, "ownership.json"), old_hold)
        self.assertEqual(dirty.read_text(), "work in progress")
        self.assertEqual(bindings, [(p / ".git/pulse-terminal-binding").read_bytes() for p in workers])
        self.assertNotEqual(self.open(tag, 2).returncode, 0)
        self.assertNotEqual(self.charge(tag).returncode, 0)
        # Even after the stopped pointer can be replaced, unknown or shared custody admits nobody.
        independent = self.sb.clone("native-flux")
        def flux(repo, *args):
            return tool(repo, "swarm.py", "run", "start", "--mode", "flux", *args)
        attestation = ["--independent-run", f"{tag}@{stopped}", "--headroom", "1", "--arrivals", "0"]
        self.assertNotEqual(flux(independent).returncode, 0)
        self.assertNotEqual(flux(independent, "--independent-run", f"{tag}@{head}").returncode, 0)
        self.assertNotEqual(flux(independent, *attestation[:2]).returncode, 0)
        self.assertNotEqual(flux(self.a, *attestation).returncode, 0)
        started = flux(independent, *attestation)
        self.assertEqual(started.returncode, 0, started.stderr)
        new = started.stdout.split()[1]
        charge = ["run", "charge", new, "--live", "0", "--spare", "1", *OBS]
        self.assertNotEqual(tool(independent, "swarm.py", *charge).returncode, 0)
        self.assertEqual(tool(independent, "swarm.py", *charge, *attestation).returncode, 0)
        self.assertEqual(self.record(tag)[0], stopped)

    def test_recovery_requires_matching_authority_lineage_and_wins_only_one_cas(self):
        tag, _ = self.draining_terminal_run()
        head, before = self.record(tag)
        m = module(self.sb.clone("replacement"))
        m.now = lambda: m._parse_time(before["custody_deadline"])
        with self.assertRaisesRegex(RuntimeError, "authori"):
            m.pulse_recover(tag, head)
        self.authorize_closure(tag, head)
        with self.assertRaisesRegex(RuntimeError, "head"):
            m.pulse_recover(tag, "0" * 40)
        real = m.write_ref
        def race(ref, name, record, parent, message):
            self.assertTrue(real(ref, name, {**before, "reason": "fresh checkpoint"},
                                 parent, "concurrent checkpoint")[0])
            return real(ref, name, record, parent, message)
        m.write_ref = race
        with self.assertRaises((RuntimeError, SystemExit)):
            m.pulse_recover(tag, head)
        self.assertEqual(self.record(tag)[1]["state"], "draining")
        m.write_ref = real
        with self.assertRaisesRegex(RuntimeError, "head"):
            m.pulse_recover(tag, head)
        revision, _ = self.record(tag)
        self.authorize_closure(tag, revision)
        m.write_ref = lambda *args: (False, "read-only remote")
        with self.assertRaisesRegex(SystemExit, "push failure"):
            m.pulse_recover(tag, revision)
        self.assertEqual(self.record(tag)[0], revision)
        m.write_ref = real
        for changes in ({"custody_deadline": before["deadline"]}, {"started": True},
                        {"attempts": 1}, {"custodian": "invalid"},
                        {"terminal_peers": [{**before["terminal_peers"][0], "evidence": self.seed_sha()},
                                            before["terminal_peers"][1]]}):
            self.assertTrue(real(m.RUN_PREFIX + tag, "run.json", {**before, **changes},
                                 revision, "malformed checkpoint")[0])
            with self.assertRaises((RuntimeError, ValueError)):
                m.pulse_recover(tag)
            # Each corruption is independent, directly atop the same good hermetic checkpoint.
            _git(self.sb.remote, "update-ref", m.RUN_PREFIX + tag, revision, self.record(tag)[0])
        with self.assertRaises((RuntimeError, SystemExit)):
            m.pulse_recover("20250101T000000Z-000000")

    def test_recovery_intact_launcher_and_lost_private_key(self):
        tag, workers = self.draining_terminal_run()
        m = module(self.a)
        self.assertEqual(m.pulse_recover(tag)["local_binding"], "original checkout and key")
        bound = m.pulse_recover(tag, attempt=1, handle="private-peer-1", repo=workers[0])
        self.assertEqual(bound["verified_clone_attempt"], 1)
        self.assertEqual(bound["outstanding"], 2)
        for wrong_handle, wrong_clone in (("private-peer-2", workers[0]), ("private-peer-1", workers[1])):
            with self.assertRaises(RuntimeError):
                m.pulse_recover(tag, attempt=1, handle=wrong_handle, repo=wrong_clone)
        for n, worker in enumerate(workers, 1):
            with self.assertRaisesRegex(RuntimeError, "outstanding terminal custody"):
                m.run_note(tag, {}, "stopped", "early")
            m.pulse_retire(tag, n, f"private-peer-{n}", str(worker), self.seed_sha(), True)
            self.assertEqual(m.pulse_recover(tag)["outstanding"], 2 - n)
        (self.a / ".git/pulse-terminal-key").unlink()
        self.assertEqual(m.pulse_recover(tag)["local_binding"], "original checkout without matching key")
        m.run_note(tag, {}, "stopped", "complete custody")
        self.assertEqual(self.record(tag)[1]["state"], "stopped")

    def test_recovery_unregistered_birth_preserves_other_live_membership(self):
        # A launcher dies between record creation and registry CAS.
        self.sb.commit("frontier/swarm.toml", PULSE + "\npulse_max_concurrent = 2\n")
        live = self.start()
        m = module(self.sb.clone("crashed-launcher"))
        real = m.write_ref
        def crash(ref, *args):
            if ref == m.FLUX_POINTER:
                raise RuntimeError("simulated crash")
            return real(ref, *args)
        m.write_ref = crash
        with self.assertRaisesRegex(RuntimeError, "simulated crash"):
            m.run_start("pulse", None, "terminal")
        tag, head, record = next(row for row in m.runs() if row[0] != live)
        self.authorize_closure(tag, head)
        other = module(self.sb.clone("new-checkout"))
        registry = other.read_ref(other.FLUX_POINTER, "flux.json")
        incumbent = self.record(live)
        self.assertFalse(other.pulse_recover(tag)["registered"])
        other.now = lambda: other._parse_time(record["custody_deadline"])
        other.pulse_recover(tag, head)
        self.assertEqual(other.read_ref(other.FLUX_POINTER, "flux.json"), registry)
        self.assertEqual(self.record(live), incumbent)
        self.assertIsNone(self.record(tag)[1]["started"])
        self.assertEqual(other.pulse_recover(tag)["outstanding"], 0)

    def test_independent_pulse_rechecks_stopped_exceptions_at_open_and_charge(self):
        self.sb.commit("frontier/swarm.toml", PULSE + "\npulse_max_concurrent = 2\n")
        tag, _ = self.draining_terminal_run()
        independent = self.sb.clone("other-launcher")
        other = self.start(independent)
        head, original = self.record(tag)
        self.authorize_closure(tag, head)
        recovery = module(self.sb.clone("admin"))
        recovery.now = lambda: recovery._parse_time(original["custody_deadline"])
        recovery.pulse_recover(tag, head)
        closed = self.record(tag)[0]
        attest = ["--independent-run", f"{tag}@{closed}", "--headroom", "2", "--arrivals", "0"]
        open_gen = ["run", "open", other, "--generation", "1", "--unarchived", "0",
                    "--unhanded", "0", "--uncertain", "0", "--spare", "1"]
        self.assertNotEqual(tool(independent, "swarm.py", *open_gen).returncode, 0)
        self.assertEqual(tool(independent, "swarm.py", *open_gen, *attest).returncode, 0)
        charge = ["run", "charge", other, "--generation", "1", "--attempt", "1", "--spare", "1"]
        self.assertNotEqual(tool(independent, "swarm.py", *charge).returncode, 0)
        self.assertEqual(self.record(other)[1]["attempts"], 0)
        self.assertEqual(tool(independent, "swarm.py", *charge, *attest).returncode, 0)
        self.assertEqual(self.record(tag)[0], closed)

    def test_terminal_custody_requires_preservation_and_recovered_capacity(self):
        repo = self.sb.clone("independent")
        def run(*args):
            return tool(self.a, "swarm.py", "run", *args)
        started = run("start", "--mode", "pulse", "--custody", "terminal")
        self.assertEqual(started.returncode, 0, started.stderr)
        tag = started.stdout.split()[1]
        shared = ["--headroom", "2", "--arrivals", "0", "--spare", "2"]
        local = ["--unhanded", "0", "--uncertain", "0", "--outstanding", "0"]
        first = ["open", tag, "--generation", "1", "--unarchived", "0", *local, *shared]
        self.assertEqual(run(*first).returncode, 0)
        charge = ["charge", tag, "--generation", "1", "--attempt", "1", *shared]
        self.assertNotEqual(run(*charge).returncode, 0)
        self.assertNotEqual(run(*charge, "--peer", "one", "--repo", str(self.a)).returncode, 0)
        admitted = run(*charge, "--peer", "one", "--repo", str(repo))
        self.assertEqual(admitted.returncode, 0, admitted.stderr)
        self.assertEqual(run("seal", tag, "--reason", "bounded wave").returncode, 0)
        note = ["note", tag, "--started", "1", "--archived", "0", "--unarchived", "1",
                "--busy-headroom", "1", "--generation", "1"]
        self.assertEqual(run(*note).returncode, 0)
        self.assertNotEqual(run("note", tag, "--archived", "1").returncode, 0)
        second = ["open", tag, "--generation", "2", "--unarchived", "1", *local]
        self.assertNotEqual(run(*second, *shared).returncode, 0)
        evidence = ["retire", tag, "--attempt", "1", "--peer", "one", "--repo", str(repo),
                    "--evidence", self.seed_sha()]
        self.assertNotEqual(run(*evidence).returncode, 0)
        dirty = repo / "unpublished"
        dirty.write_text("preserve this")
        self.assertNotEqual(run(*evidence, "--verified-terminal").returncode, 0)
        dirty.unlink()
        m = module(self.a)
        bad = "refs/heads/hold/unreadable"
        self.assertTrue(m.write_ref(bad, "invalid.json", {"other": True}, "", "broken lease")[0])
        refused = run(*evidence, "--verified-terminal")
        self.assertIn("malformed hold", refused.stderr)
        self.assertNotIn("evidence", self.record(tag)[1]["terminal_peers"][0])
        _git(self.sb.seed, "push", "origin", ":" + bad)
        done = run(*evidence, "--verified-terminal")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertNotEqual(run(*evidence, "--verified-terminal").returncode, 0)
        self.assertNotEqual(run(*second, "--headroom", "1", "--spare", "2", "--arrivals", "0").returncode, 0)
        self.assertNotEqual(run(*second[:-1], "1", *shared).returncode, 0)
        opened = run(*second, *shared)
        self.assertEqual(opened.returncode, 0, opened.stderr)
        record = self.record(tag)[1]
        self.assertEqual(record["archived"], 0)
        self.assertEqual(record["unarchived"], 1)
        self.assertEqual(record["generations"][-1]["planned"], 1)
        receipt = record["terminal_peers"][0]
        self.assertEqual(receipt["evidence"], self.seed_sha())
        self.assertNotIn("handle", receipt)
        self.assertRegex(receipt["handle_digest"], r"^[0-9a-f]{64}$")

    def test_terminal_clone_binding_excludes_other_pulse_and_unreadable_holds(self):
        self.sb.commit("frontier/swarm.toml", PULSE + "\npulse_max_concurrent = 2\n")
        other = self.sb.clone("second-launcher")
        worker = self.sb.clone("worker")
        shared = ["--headroom", "2", "--arrivals", "0", "--spare", "2"]
        for launcher, expected in ((self.a, True), (other, False)):
            result = tool(launcher, "swarm.py", "run", "start", "--mode", "pulse", "--custody", "terminal")
            self.assertEqual(result.returncode, 0, result.stderr)
            tag = result.stdout.split()[1]
            result = tool(launcher, "swarm.py", "run", "open", tag, "--generation", "1",
                          "--unarchived", "0", "--outstanding", "0", "--unhanded", "0",
                          "--uncertain", "0", *shared)
            self.assertEqual(result.returncode, 0, result.stderr)
            result = tool(launcher, "swarm.py", "run", "charge", tag, "--generation", "1",
                          "--attempt", "1", "--peer", "private-worker-handle", "--repo", str(worker), *shared)
            self.assertEqual(result.returncode == 0, expected, result.stderr)
            data = self.record(tag)[1]
            self.assertNotIn("private-worker-handle", str(data))
            self.assertEqual(data["attempts"], int(expected))
        frontier = module(self.a)._frontier()
        frontier.git = lambda *args, **kwargs: (1, "unavailable")
        with self.assertRaisesRegex(SystemExit, "cannot enumerate fetched holds"):
            frontier.holds(fetch=False, strict=True)


    def test_terminal_retirement_refuses_unattributed_live_legacy_ownership(self):
        m = module(self.a)
        frontier = m._frontier()
        lease = {"expires": "2099-01-01T00:00:00Z", "released": False}
        frontier.holds = lambda **kwargs: {"legacy": ("pin", lease)}
        for owner in (None, "", "invalid", "0123456789abcdef"):
            lease["instance"] = owner
            with self.assertRaises(RuntimeError):
                m._verify_terminal_ownership(frontier, "0123456789abcdef")
        lease["instance"] = "fedcba9876543210"
        m._verify_terminal_ownership(frontier, "0123456789abcdef")
        lease.update(instance=None, released=True)
        m._verify_terminal_ownership(frontier, "0123456789abcdef")

    def test_start_bounds_window_and_one_recruiting_run(self):
        tag = self.start()
        _, d = self.record(tag)
        t0 = module(self.a)._parse_time(d["started_at"])
        self.assertEqual(module(self.a)._parse_time(d["custody_deadline"]) - t0, dt.timedelta(hours=8))
        self.assertEqual(module(self.a)._parse_time(d["deadline"]) - t0, dt.timedelta(minutes=450))
        self.assertEqual((d["generation"], d["phase"], d["attempts"]), (0, "barrier", 0))
        # Pulse and asynchronous flux share the one-at-a-time pointer, both ways.
        r = tool(self.a, "swarm.py", "run", "start", "--mode", "flux")
        self.assertIn("one at a time", r.stdout + r.stderr)
        self.assertNotEqual(tool(self.a, "swarm.py", "run", "start", "--mode", "pulse").returncode, 0)
        tool(self.a, "swarm.py", "run", "note", tag, "--state", "stopped", "--reason", "test")
        ftag = tool(self.a, "swarm.py", "run", "start", "--mode", "flux").stdout.split()[1]
        r = tool(self.a, "swarm.py", "run", "start", "--mode", "pulse")
        self.assertIn(f"flux run {ftag}", r.stdout + r.stderr)
        # A pulse run cannot be charged through flux's gates, nor a flux run opened.
        self.assertIn("not a pulse run", self.open(ftag, 1).stdout + self.open(ftag, 1).stderr)

    def test_concurrent_pulses_migrate_legacy_pointer_and_keep_independent_barriers(self):
        first = self.start()  # legacy single-run pointer and existing bounds
        self.sb.commit("frontier/swarm.toml", PULSE + "\npulse_max_concurrent = 2\n")
        b = self.sb.clone("b")
        second = self.start(b)
        self.assertNotEqual(first, second)
        m = module(self.a)
        _, ptr = m.read_ref(m.FLUX_POINTER, "flux.json")
        self.assertEqual(ptr["run"], first)
        self.assertIn(second, ptr["pulses"])
        self.assertEqual(self.open(first, 1, spare=1).returncode, 0)
        self.assertEqual(self.charge(first).returncode, 0)
        # The other run's work is not this run's custody, but shared evidence still gates both.
        self.queue("bench-a")
        pin = self.seed_sha()
        self.tag("ready", "bench-a", pin)
        self.assertIn("outstanding exact pin(s)", self.open(second, 1, repo=b).stderr)
        self.evidence({"a/run-1.tar.gz": pin})
        self.assertEqual(self.open(second, 1, spare=1, repo=b).returncode, 0)
        self.assertEqual(self.charge(second, b).returncode, 0)
        self.assertIn("unarchived 1 is not 0", self.open(first, 2, unarchived=1).stderr)
        self.assertEqual(self.open(first, 2, spare=1).returncode, 0)
        self.assertEqual(self.charge(first).returncode, 0)
        self.assertEqual(self.record(first)[1]["attempts"], 2)
        self.assertEqual(self.record(second)[1]["attempts"], 1)
        report = tool(b, "swarm.py", "run", "barrier", second, "--spare", "1", "--headroom", "1", "--arrivals", "0")
        self.assertEqual(report.returncode, 0, report.stdout + report.stderr)
        self.assertIn("concurrent pulse", report.stdout)
        self.assertNotIn("prior custody unfinished", report.stdout)

    def test_concurrent_pulse_cap_and_flux_exclusion(self):
        self.sb.commit("frontier/swarm.toml", PULSE + "\npulse_max_concurrent = 2\n")
        b = self.sb.clone("b")
        first = self.start()
        duplicate = tool(self.a, "swarm.py", "run", "start", "--mode", "pulse")
        self.assertIn("already has pulse", duplicate.stderr)
        second = self.start(b)
        for mode in ("pulse", "flux"):
            r = tool(self.a, "swarm.py", "run", "start", "--mode", mode)
            self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
        tool(self.a, "swarm.py", "run", "note", first, "--state", "draining")
        self.assertNotEqual(
            tool(self.a, "swarm.py", "run", "start", "--mode", "pulse").returncode, 0
        )
        tool(self.a, "swarm.py", "run", "note", first, "--state", "stopped")
        third = self.start()
        self.assertNotEqual(third, second)
        self.assertEqual(self.open(second, 1, spare=1, repo=b).returncode, 0)
        self.assertEqual(self.charge(second, b).returncode, 0)
        self.assertEqual(self.open(third, 1, spare=1).returncode, 0)
        self.assertEqual(self.charge(third).returncode, 0)
        self.sb.commit("frontier/swarm.toml", PULSE + "\npulse_max_concurrent = 1\n")
        self.assertNotEqual(
            tool(self.a, "swarm.py", "run", "start", "--mode", "pulse").returncode, 0
        )
        # A lower concurrent-run cap prevents new runs, not existing custody or budgeted charges.
        self.assertEqual(self.open(second, 2, spare=1, repo=b).returncode, 0)
        self.assertEqual(self.charge(second, b).returncode, 0)

    def test_concurrent_start_cas_loss_preserves_existing_pulse(self):
        first = self.start()
        self.sb.commit("frontier/swarm.toml", PULSE + "\npulse_max_concurrent = 2\n")
        m = module(self.sb.clone("racer"))
        real = m.write_ref

        def racing(ref, name, data, parent, message):
            if ref == m.FLUX_POINTER:
                _, current = m.read_ref(ref, name)
                real(ref, name, current, parent, "concurrent registry update")
            return real(ref, name, data, parent, message)

        m.write_ref = racing
        with self.assertRaises(SystemExit):
            m.run_start("pulse", None)
        m.write_ref = real
        self.assertEqual(self.record(first)[1]["state"], "active")
        self.assertEqual(
            [d["state"] for tag, _, d in m.runs() if tag != first], ["stopped"]
        )
        self.assertEqual(self.open(first, 1, spare=1).returncode, 0)
        self.assertEqual(self.charge(first).returncode, 0)

    def test_uncertain_registry_acknowledgement_preserves_the_published_run(self):
        m = module(self.a)
        real = m.write_ref

        def ambiguous(ref, *args):
            result = real(ref, *args)
            return (False, "connection lost after push") if ref == m.FLUX_POINTER else result

        m.write_ref = ambiguous
        with self.assertRaisesRegex(SystemExit, "acknowledgement uncertain"):
            m.run_start("pulse", None)
        _, ptr = m.read_ref(m.FLUX_POINTER, "flux.json")
        _, record = self.record(ptr["run"])
        self.assertEqual((record["state"], record["attempts"]), ("active", 0))

    def test_orphan_pulse_is_not_an_authorised_concurrent_run(self):
        self.sb.commit("frontier/swarm.toml", PULSE + "\npulse_max_concurrent = 2\n")
        first = self.start()
        m = module(self.a)
        _, data = self.record(first)
        orphan = "20261130T120000Z-abcdef"
        self.assertTrue(m.write_ref(
            m.RUN_PREFIX + orphan, "run.json", data, "", "unregistered run"
        )[0])
        self.assertNotEqual(
            tool(self.a, "swarm.py", "run", "start", "--mode", "pulse").returncode, 0
        )
        self.assertNotEqual(self.open(orphan, 1).returncode, 0)
        self.assertNotEqual(self.open(first, 1).returncode, 0)

    def test_start_refuses_without_pulse_settings(self):
        sb = Sandbox(self.tmp / "legacy") if (self.tmp / "legacy").mkdir() is None else None
        a = sb.clone("a")
        r = tool(a, "swarm.py", "run", "start", "--mode", "pulse")
        self.assertIn("pulse_enabled is not 1", r.stdout + r.stderr)
        # ...while ordinary settings and flux read exactly as before.
        self.assertEqual(module(a).settings()[1], [])
        self.assertEqual(tool(a, "swarm.py", "run", "start", "--mode", "flux").returncode, 0)

    def test_round_one_only_after_prior_custody(self):
        batch = tool(self.a, "swarm.py", "run", "start", "--mode", "swarm").stdout.split()[1]
        tag = self.start()
        r = self.open(tag, 1)
        self.assertIn(f"prior custody unfinished: swarm run {batch}", r.stdout + r.stderr)
        self.assertEqual(self.record(tag)[1]["generation"], 0)
        tool(self.a, "swarm.py", "run", "note", batch, "--state", "stopped", "--reason", "swept")
        r = self.open(tag, 1)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("generation 1 of 3 open", r.stdout)

    def test_foreign_reswarm_does_not_clock_generation_five(self):
        # #1904: after 32 verified departures, an independent 40-peer wave still has 35 peers.
        b = self.sb.clone("other-custodian")
        batch = tool(b, "swarm.py", "run", "start", "--mode", "reswarm").stdout.split()[1]
        config = PULSE.replace("pulse_generations = 3", "pulse_generations = 12")
        config = config.replace("pulse_max_launches = 5", "pulse_max_launches = 45")
        self.sb.commit("frontier/swarm.toml", config)
        self.sb.commit("frontier/config.toml", CONFIG.replace("max_live_holds = 3", "max_live_holds = 80"))
        tag = self.start()
        generations = [{"n": n, "planned": 8, "charged": 8, "sealed": "spent"} for n in range(1, 5)]
        self.edit(tag, generation=4, attempts=32, started=32, archived=32, generations=generations)
        args = ["--generation", "5", "--unarchived", "0", "--unhanded", "0",
                "--uncertain", "0", "--spare", "4"]
        for state in ("launching", "active", "draining"):
            self.edit(batch, state=state, started=40, archived=5, unarchived=35)
            result = tool(self.a, "swarm.py", "run", "barrier", tag)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("shared admission unknown", result.stdout)
            self.assertIn("independent reswarm", result.stdout)
            for capacity in ([], ["--headroom", "0", "--arrivals", "0"],
                             ["--headroom", "3", "--arrivals", "4"]):
                result = tool(self.a, "swarm.py", "run", "open", tag, *args, *capacity)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(self.record(tag)[1]["generation"], 4)
        # Limit both by actual native headroom and by the remaining distinct supply.
        before = self.record(tag)[1]
        capacity = ["--headroom", "3", "--arrivals", "3"]
        result = tool(self.a, "swarm.py", "run", "open", tag, *args, *capacity)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(self.record(tag)[1]["generations"][-1]["planned"], 1)
        self.edit(tag, **before)
        self.edit(batch, state="stopped")
        result = tool(self.a, "swarm.py", "run", "open", tag, *args, *capacity)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(self.record(tag)[1]["generations"][-1]["planned"], 1)

    def test_shared_reservations_and_transfers_bound_overlap(self):
        self.sb.commit("frontier/config.toml", CONFIG.replace("max_live_holds = 3", "max_live_holds = 1"))
        other = self.sb.clone("holder")
        hold = tool(other, "frontier.py", "claim", "c1", "--by", "tester")
        self.assertEqual(hold.returncode, 0, hold.stderr)
        tag = self.start()
        tool(other, "swarm.py", "run", "start", "--mode", "swarm")
        obs = ["--headroom", "2", "--spare", "2", "--arrivals", "0"]
        local = ["--generation", "1", "--unarchived", "0", "--unhanded", "0", "--uncertain", "0"]
        for sub, args in (("barrier", []), ("open", local)):
            result = tool(self.a, "swarm.py", "run", sub, tag, *args, *obs)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("shared reservation headroom exhausted", result.stdout + result.stderr)
        # A verified exact-head review transfers an existing reservation even at the ceiling.
        result = tool(self.a, "swarm.py", "run", "open", tag, *local, *obs, "--transfers", "1")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(self.record(tag)[1]["generations"][-1]["planned"], 1)

    def test_pinned_charge_and_mutations_belong_to_run_custodian(self):
        tag = self.start()
        self.assertEqual(self.open(tag, 1).returncode, 0)
        other = self.sb.clone("observer")
        args = ["swarm.py", "run", "charge", tag, "--generation", "1", "--attempt", "1"]
        before = self.record(tag)[0]
        for cmd in (args, ["swarm.py", "run", "seal", tag],
                    ["swarm.py", "run", "note", tag, "--state", "stopped"]):
            self.assertNotEqual(tool(other, *cmd).returncode, 0)
        self.assertEqual(self.record(tag)[0], before)
        self.assertEqual(tool(self.a, *args).returncode, 0)
        self.assertNotEqual(tool(self.a, *args).returncode, 0)
        self.assertEqual(self.record(tag)[1]["attempts"], 1)
        batch = tool(other, "swarm.py", "run", "start", "--mode", "swarm").stdout.split()[1]
        args[-1] = "2"
        self.assertNotEqual(tool(self.a, *args).returncode, 0)
        caps = ["--spare", "1", "--headroom", "1", "--arrivals", "1"]
        report = tool(self.a, "swarm.py", "run", "barrier", tag, *caps)
        self.assertNotEqual(report.returncode, 0)
        self.assertIn("pending arrivals", report.stdout)
        self.assertIn("pending arrivals", tool(self.a, *args, *caps).stderr)
        self.edit(batch, custodian="bad")
        self.assertIn("invalid custodian", tool(self.a, *args, *caps).stderr)
        self.assertEqual(self.record(tag)[1]["attempts"], 1)

    def test_legacy_finite_attribution_requires_current_native_attestation(self):
        tag = self.start()
        b = self.sb.clone("legacy")
        batch = tool(b, "swarm.py", "run", "start", "--mode", "swarm").stdout.split()[1]
        m = module(self.a)
        sha, old = self.record(batch)
        old.pop("custodian", None)
        self.assertTrue(m.write_ref(m.RUN_PREFIX + batch, "run.json", old, sha, "legacy")[0])
        pin = self.record(batch)[0]
        report = ["swarm.py", "run", "barrier", tag, "--headroom", "1", "--spare", "1", "--arrivals", "0"]
        self.assertNotEqual(tool(self.a, *report).returncode, 0)
        args = ["--independent-run", f"{batch}@{pin}"]
        self.assertEqual(tool(self.a, *report, *args).returncode, 0)
        self.edit(batch, state="draining")
        self.assertNotEqual(tool(self.a, *report, *args).returncode, 0)
        self.edit(batch, custodian=self.record(tag)[1]["custodian"])
        current = ["--independent-run", f"{batch}@{self.record(batch)[0]}"]
        self.assertNotEqual(tool(self.a, *report, *current).returncode, 0)

    def test_missing_or_inconsistent_ledger_never_recharges_an_ordinal(self):
        tag = self.start()
        self.assertEqual(self.open(tag, 1).returncode, 0)
        self.assertEqual(self.charge(tag).returncode, 0)
        m = module(self.a)
        _, original = self.record(tag)
        missing = dict(original)
        del missing["attempts"]
        for invalid in (missing, {**original, "attempts": 0}, {**original, "generation": 2},
                        {**original, "generations": [{"n": 1, "planned": 1, "charged": -1}]}):
            sha, _ = self.record(tag)
            self.assertTrue(m.write_ref(m.RUN_PREFIX + tag, "run.json", invalid, sha, "damage")[0])
            before = self.record(tag)[0]
            replay = tool(self.a, "swarm.py", "run", "charge", tag,
                          "--generation", "1", "--attempt", "1")
            self.assertNotEqual(replay.returncode, 0)
            self.assertNotEqual(tool(self.a, "swarm.py", "run", "barrier", tag).returncode, 0)
            self.assertEqual(self.record(tag)[0], before)

    def test_migrated_pulse_preserves_custody_of_newer_local_batch(self):
        tag = self.start()
        sha, old = self.record(tag)
        old.pop("custodian")
        m = module(self.a)
        self.assertTrue(m.write_ref(m.RUN_PREFIX + tag, "run.json", old, sha, "legacy pulse")[0])
        batch = tool(self.a, "swarm.py", "run", "start", "--mode", "swarm").stdout.split()[1]
        args = ["--independent-run", f"{batch}@{self.record(batch)[0]}", "--headroom", "2",
                "--arrivals", "0", "--spare", "2"]
        local = ["--generation", "1", "--unarchived", "0", "--unhanded", "0", "--uncertain", "0"]
        before = self.record(tag)[0]
        for sub, extra in (("barrier", []), ("open", local)):
            result = tool(self.a, "swarm.py", "run", sub, tag, *extra, *args)
            self.assertIn("prior custody unfinished", result.stdout + result.stderr)
            self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.record(tag)[0], before)

    def test_departure_observations_block_and_unknown_admits_nobody(self):
        tag = self.start()
        before = self.record(tag)[0]
        for kw, words in (
            ({"unarchived": 1}, "unarchived 1 is not 0"),
            ({"unhanded": 1}, "unhanded 1 is not 0"),
            ({"uncertain": 2}, "uncertain 2 is not 0"),
            ({"unarchived": None}, "unarchived is unknown"),
            ({"spare": None}, "spare is unknown"),
        ):
            r = self.open(tag, 1, **kw)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn(words, r.stdout + r.stderr)
        self.assertEqual(self.record(tag)[0], before)  # refusals never write

    def test_workstation_barrier_exact_pins(self):
        old, tag = self.seed_sha(), self.start()
        self.queue("bench-a")
        new = self.seed_sha()
        self.tag("ready", "bench-a", new)
        r = self.open(tag, 1)
        self.assertIn("outstanding exact pin(s) bench-a@" + new[:12], r.stdout + r.stderr)
        # Stale evidence (another pin of the same recipe) is not completion.
        self.evidence({"a/run-1.tar.gz": old})
        r = self.open(tag, 1)
        self.assertIn("outstanding exact pin(s) bench-a@", r.stdout + r.stderr)
        # Exact-pin evidence clears it; a bare orphan tag and a held recipe neither block nor count.
        self.evidence({"a/run-1.tar.gz": old, "a/run-2.tar.gz": new})
        self.tag("ready", "bench-orphan", new)
        self.queue("bench-a", "bench-held")
        self.tag("ready", "bench-held", self.seed_sha())
        self.tag("hold", "bench-held", self.seed_sha())
        r = self.open(tag, 1, spare=1)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("held recipes, excluded from the barrier: bench-held", r.stdout)
        g = self.record(tag)[1]["generations"][0]
        self.assertEqual((g["planned"], g["held"], g["orphan_tags"]), (1, ["bench-held"], 1))
        self.assertIn(["bench-a", new], g["observed_pins"])
        self.assertEqual(self.charge(tag).returncode, 0)
        # A queue addition observed before the next admission is included in its barrier.
        self.queue("bench-a", "bench-held", "bench-b")
        self.tag("ready", "bench-b", self.seed_sha())
        r = self.open(tag, 2)
        self.assertIn("outstanding exact pin(s) bench-b@", r.stdout + r.stderr)
        self.assertEqual(self.record(tag)[1]["generation"], 1)

    def test_unreadable_workstation_state_blocks(self):
        tag = self.start()
        _git(self.sb.seed, "push", "origin", ":refs/heads/evidence")
        r = self.open(tag, 1)
        self.assertIn("workstation barrier unknown", r.stdout + r.stderr)
        self.sb.commit("bench/workstation-queue.txt", "", "x")
        _git(self.sb.seed, "rm", "-q", "bench/workstation-queue.txt")
        _git(self.sb.seed, "commit", "-qm", "no queue")
        _git(self.sb.seed, "push", "-q", "origin", "master")
        self.evidence({})
        r = self.open(tag, 1)
        self.assertIn("workstation barrier unknown", r.stdout + r.stderr)

    def test_verified_empty_queue_clears_and_no_telemetry_needed(self):
        tag = self.start()
        r = tool(self.a, "swarm.py", "run", "barrier", tag)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("workstation: clear", r.stdout)
        self.assertIn("physical state unknown", r.stdout)
        self.assertEqual(self.open(tag, 1).returncode, 0)

    def test_generation_bounded_no_refill_and_duplicate_wakeups(self):
        tag = self.start()
        self.assertEqual(self.open(tag, 1, spare=9).returncode, 0)
        self.assertEqual(self.record(tag)[1]["generations"][0]["planned"], 2)  # wave size
        # A duplicate wakeup cannot reopen, skip ahead or open while admitting.
        self.assertIn("still admitting", self.open(tag, 2).stdout + self.open(tag, 2).stderr)
        self.assertIn("record is at generation 1", self.open(tag, 1).stderr)
        self.assertIn("record is at generation 1", self.open(tag, 3).stderr)
        for n in (1, 2):
            r = self.charge(tag)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            self.assertIn(f"generation 1: {n} of 2", r.stdout)
        r = self.charge(tag)
        self.assertIn("not admitting (no refill)", r.stdout + r.stderr)
        d = self.record(tag)[1]
        self.assertEqual((d["attempts"], d["phase"], d["generations"][0]["sealed"]), (2, "barrier", "spent"))
        # Fewer spare items than the wave: the generation starts only as many.
        r = self.open(tag, 2, spare=1)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        d = self.record(tag)[1]
        self.assertEqual((d["generations"][1]["planned"], "closed_at" in d["generations"][0]), (1, True))

    def test_seal_ends_admission(self):
        tag = self.start()
        self.open(tag, 1)
        self.assertEqual(self.charge(tag).returncode, 0)
        r = tool(self.a, "swarm.py", "run", "seal", tag, "--reason", "harness refused a start")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("not admitting", self.charge(tag).stdout + self.charge(tag).stderr)
        self.assertEqual(self.record(tag)[1]["attempts"], 1)

    def test_ceilings_drain_durably(self):
        tag = self.start()
        for gen in (1, 2):
            self.assertEqual(self.open(tag, gen).returncode, 0)
            while self.charge(tag).returncode == 0:
                pass
        d = self.record(tag)[1]
        self.assertEqual((d["attempts"], d["generations"][1]["planned"]), (4, 2))
        self.assertEqual(self.open(tag, 3).returncode, 0)  # one attempt left of five
        self.assertEqual(self.record(tag)[1]["generations"][2]["planned"], 1)
        self.assertEqual(self.charge(tag).returncode, 0)
        r = self.open(tag, 4)
        self.assertIn("draining", r.stdout)
        d = self.record(tag)[1]
        self.assertEqual(d["state"], "draining")
        self.assertIn("attempts 5 of 5 spent", d["reason"])
        self.assertIn("3 of 3 generation(s) complete", d["reason"])
        self.assertNotEqual(self.charge(tag).returncode, 0)
        self.assertNotEqual(self.open(tag, 4).returncode, 0)  # a drained run never reopens

    def test_lowered_current_limits_apply_and_owner_stop_drains(self):
        tag = self.start()
        self.sb.commit("frontier/swarm.toml", PULSE.replace("pulse_wave_size = 2", "pulse_wave_size = 1"))
        self.assertEqual(self.open(tag, 1).returncode, 0)
        self.assertEqual(self.record(tag)[1]["generations"][0]["planned"], 1)
        self.charge(tag)
        self.sb.commit("frontier/swarm.toml", PULSE.replace("pulse_enabled = 1", "pulse_enabled = 0"))
        r = self.open(tag, 2)
        self.assertIn("owner stop", r.stdout)
        self.assertEqual(self.record(tag)[1]["state"], "draining")

    def test_no_work_finishes_early_and_cutoff_drains(self):
        tag = self.start()
        r = self.open(tag, 1, spare=0)
        self.assertIn("no independently takeable work", r.stdout)
        self.assertEqual(self.record(tag)[1]["state"], "draining")
        tool(self.a, "swarm.py", "run", "note", tag, "--state", "stopped", "--reason", "done")
        tag2 = self.start()
        self.open(tag2, 1)
        self.edit(tag2, deadline="2020-01-01T00:00:00Z")
        r = self.charge(tag2)
        self.assertIn("recruitment cutoff has passed", r.stdout + r.stderr)
        self.assertEqual(self.record(tag2)[1]["attempts"], 0)

    def test_quiet_and_drain(self):
        tag = self.start()
        self.sb.commit(
            "frontier/config.toml",
            CONFIG.replace("max_live_holds = 3", 'limits_file = "limits.toml"\nmax_live_holds = 0'),
        )
        self.sb.commit("frontier/limits.toml", "max_live_holds = 0\n", "drain")
        r = self.open(tag, 1)
        self.assertIn("pause, not a stop", r.stdout + r.stderr)
        self.assertIn("drain", r.stdout + r.stderr)
        self.assertEqual(self.record(tag)[1]["state"], "active")
        self.sb.commit("frontier/limits.toml", "max_live_holds = 3\n", "reopen")
        self.sb.commit("frontier/swarm.toml", PULSE + 'quiet_at = "2020-01-01T00:00Z"\n')
        r = self.open(tag, 1)
        self.assertIn("QUIET", r.stdout)
        self.assertEqual(self.record(tag)[1]["state"], "draining")

    def test_cas_race_and_pointer_mismatch_admit_nobody(self):
        tag = self.start()
        self.open(tag, 1)
        m = module(self.a)
        real = m.write_ref

        def racing(ref, name, data, parent, message):
            sha, cur = m.read_ref(ref, name)
            real(ref, name, {**cur, "reason": "a rival wrote first"}, sha, "rival")
            return real(ref, name, data, parent, message)

        m.write_ref = racing
        with self.assertRaises(SystemExit):
            m.run_charge(tag, None, None, generation=1, attempt=1)
        m.write_ref = real
        self.assertEqual(self.record(tag)[1]["attempts"], 0)
        sha, _ = m.read_ref(m.FLUX_POINTER, "flux.json")
        m.write_ref(m.FLUX_POINTER, "flux.json", {"run": "elsewhere"}, sha, "moved")
        r = self.charge(tag)
        self.assertIn("names elsewhere", r.stdout + r.stderr)

    def test_stale_master_admits_nobody(self):
        tag = self.start()
        m = module(self.a)
        m.fetch_master = lambda: "origin/master cannot be fetched"
        with self.assertRaises(SystemExit) as cm:
            m.pulse_open(tag, 1, 0, 0, 0, 5)
        self.assertIn("admit nobody", str(cm.exception))
        with self.assertRaises(SystemExit):
            m.run_charge(tag, None, None)
        self.assertEqual(self.record(tag)[1]["generation"], 0)

    def test_runs_and_brief_show_generation(self):
        tag = self.start()
        self.open(tag, 1)
        r = tool(self.a, "swarm.py", "runs")
        self.assertIn(f"{tag}: pulse active generation 1/3 (admitting)", r.stdout)
        r = tool(self.a, "frontier.py", "brief")
        self.assertIn(f"run {tag}: pulse active generation 1/3 (admitting)", r.stdout)


def secrets_token():
    import secrets

    return secrets.token_hex(4)




class BootstrapRecoveryTests(unittest.TestCase):
    """Bootstrap recovery (SWARM.md): one bounded exception, frozen against the #1982 deadlock.

    The motivating case: the stranded pulse's recovery admission (#1982, an idea card's
    consolidation PR) needed an independent reviewer, the producer checkout could not integrate
    it, and the recruiting record that could have attracted one was draining. Each paired case
    below changes one fact of that snapshot and must not charge. The projection is the merged
    regulatory contract (`regulation_frontier`, `recovery_supply`), never a re-derivation.
    """

    H, H2, BASE, EVIDENCE = "e" * 40, "f" * 40, "d" * 40, "9" * 40
    CID, TAG, ROOT = "pulse-reconnect-drain-recovery", "20261130T234200Z-81fbdd", \
        "regulation:pulse-reconnect-drain-recovery"
    ME, OTHER = "1" * 16, "2" * 16

    @classmethod
    def setUpClass(cls):
        cls.m = module(REPO_ROOT)
        cls.pr = cls.m._tool("pressure_relief")
        cls.t = dt.datetime(2026, 12, 2, 12, 0, tzinfo=dt.timezone.utc)

    def reg(self, *, held=False, head=None, extra_claims=(), extra_prs=(), demand=True, can=None):
        from unittest import mock

        head = head or self.H
        card = {"id": self.CID, "status": "idea", "premises": ["frontier/SWARM.md"],
                "needs": ["shell", "repo-write"], "needs_louis": "", "owned_paths": [],
                "mechanisms": [], "regulates": ["recovery", "custody"]}
        lease = {"holder": "producer", "live": held, "purpose": "consolidation",
                 "base": self.BASE, "instance": "a" * 16}
        claims = ([card] if demand else []) + list(extra_claims)
        prs = ([{"number": 1982, "head": {"sha": head},
                 "body": f"Claim: {self.CID}\n"}] if demand else []) + list(extra_prs)
        with mock.patch.multiple(self.pr, OBSERVED_ANCESTRY={(self.BASE, head): True},
                                 OBSERVED_SHAPES={(1982, head): True},
                                 OBSERVED_HEAD_CARDS={(1982, head): {"id": self.CID,
                                                                     "status": "open"}}):
            return self.m.regulation_frontier(
                self.pr, [], claims=claims, all_holds={self.CID: (None, lease)} if demand else {},
                live=lambda lease: lease.get("live", True), prs=prs,
                can=set(can or ("shell", "repo-write")), max_open=12, open_count=10)

    def record(self, state="draining", mode="pulse", minutes=60):
        return {"mode": mode, "state": state, "custodian": self.OTHER,
                "custody_deadline": self.m.stamp(self.t + dt.timedelta(minutes=minutes))}

    def verdict(self, reg=None, **kw):
        args = dict(tag=self.TAG, record=self.record(), registry={}, root=self.ROOT,
                    participants=0, headroom=1, arrivals=0, lifecycle="native", free_holds=1,
                    ledger=None, custodian=self.ME, t=self.t, pr=self.pr, history=[])
        args.update(kw)
        return self.m.bootstrap_verdict(self.reg() if reg is None else reg, **args)

    def receipt(self, attempt, lifecycle="native", at=None):
        """What `bootstrap_verify_retirement` returns after its checks: bound, dated, separate."""
        at = self.m.stamp(at or self.t)
        return {"evidence": self.EVIDENCE, "evidence_at": at, "instance": str(2 + attempt) * 16,
                "retired_at": at, "lifecycle": lifecycle}

    def charged(self, verdict, ledger=None, t=None, tag=None):
        return self.m.bootstrap_apply(ledger, verdict, tag=tag or self.TAG, custodian=self.ME,
                                      t=t or self.t, nonce="n")

    # --- the motivating deadlock admits exactly one peer -----------------------------------

    def test_motivating_1982_deadlock_admits_one_independent_take_review(self):
        v = self.verdict()
        self.assertTrue(v["admit"], v["reason"])
        self.assertEqual(v["remedy"], f"integration:1982:{self.H}")
        self.assertEqual(v["dependency"], "integration:1982")
        self.assertEqual(v["attempt"], 1)
        self.assertIn("draining", v["predicate"])
        # The motivating case's head-bearing root names the same obligation.
        self.assertTrue(self.verdict(root=f"admission-deadlock:1982:{self.H}")["admit"])

    def test_diagnostic_and_enforcement_are_one_function(self):
        # `bootstrap` without --charge prints, with --charge writes, the same verdict object.
        import inspect

        src = inspect.getsource(self.m.bootstrap)
        self.assertEqual(src.count("bootstrap_verdict("), 1)
        self.assertLess(src.index("bootstrap_verdict("), src.index("if not charge"))

    # --- paired snapshots that must not charge ---------------------------------------------

    def assertRefused(self, v, words):
        self.assertFalse(v["admit"], v)
        self.assertIn(words, v["reason"])

    def test_existing_eligible_peer_takes_it(self):
        self.assertRefused(self.verdict(participants=1), "existing eligible participant")
        self.assertRefused(self.verdict(participants=None), "absent presence is not an empty")

    def test_normal_recruitment_working_is_no_obstruction(self):
        self.assertRefused(self.verdict(record=self.record(state="active")), "not verified blocked")
        self.assertRefused(self.verdict(record=self.record(state="active", mode="swarm")),
                           "not verified blocked")
        held = {"other": {"mode": "pulse", "state": "active"}}
        v = self.verdict(record=self.record(state="active"), registry=held)
        self.assertTrue(v["admit"], v["reason"])
        self.assertIn("registry held by other", v["predicate"])
        self.assertRefused(self.verdict(record=self.record(state="active"),
                                        registry={self.TAG: {}, **held}), "not verified blocked")

    def test_unrelated_ordinary_p1_or_regulatory_work_charges_nothing(self):
        other = {"id": "pressure-convergence-refinement", "status": "open",
                 "premises": ["frontier/SWARM.md"], "needs": ["shell"], "needs_louis": "",
                 "owned_paths": [], "mechanisms": [], "regulates": ["pressure-sensing"]}
        reg = self.reg(held=True, extra_claims=[other])
        self.assertIn("claim:pressure-convergence-refinement", reg["eligible"])
        self.assertRefused(self.verdict(reg), "no eligible remedy")
        self.assertRefused(self.verdict(reg, root="regulation:pressure-convergence-refinement"),
                           "takeable by ordinary acquisition")

    def test_held_external_unknown_and_no_demand_charge_nothing(self):
        self.assertRefused(self.verdict(self.reg(held=True)), "held")
        self.assertRefused(self.verdict(self.reg(can=("shell",))), "no eligible remedy")
        self.assertRefused(self.verdict(None or {"blocked": (("snapshot", "stale"),)}),
                           "unknown or stale")
        self.assertRefused(self.m.bootstrap_verdict(None, **{
            k: v for k, v in dict(tag=self.TAG, record=self.record(), registry={},
                                  root=self.ROOT, participants=0, headroom=1, arrivals=0,
                                  lifecycle="native", free_holds=1, ledger=None,
                                  custodian=self.ME, t=self.t, pr=self.pr).items()}),
            "unknown or stale")
        self.assertRefused(self.verdict(self.reg(demand=False)), "no regulatory demand")

    def test_no_native_lifecycle_zero_headroom_arrivals_and_hold_cap(self):
        self.assertRefused(self.verdict(lifecycle=None), "no qualified native lifecycle")
        self.assertRefused(self.verdict(headroom=0), "headroom zero or unknown")
        self.assertRefused(self.verdict(headroom=None), "headroom zero or unknown")
        self.assertRefused(self.verdict(arrivals=None), "pending arrivals unknown")
        self.assertRefused(self.verdict(arrivals=1), "pending arrivals already cover")
        self.assertRefused(self.verdict(free_holds=0), "hold capacity")
        self.assertRefused(self.verdict(custodian=None), "cannot identify")

    def test_original_run_expired_or_missing_is_not_revived(self):
        self.assertRefused(self.verdict(record=self.record(minutes=-1)), "past its custody deadline")
        self.assertRefused(self.verdict(record=self.record(state="stopped")), "stopped")
        self.assertRefused(self.verdict(record=None), "no run record")

    def test_exact_review_transfer_in_flight_is_held(self):
        from unittest import mock

        lease = {"holder": "reviewer", "live": True, "phase": "integration", "pr": 1982,
                 "base": self.BASE, "producer": "producer",
                 "expires": (dt.datetime.now(dt.timezone.utc) + dt.timedelta(hours=1)).isoformat()}
        card = {"id": self.CID, "status": "idea", "premises": ["frontier/SWARM.md"],
                "needs": ["shell"], "needs_louis": "", "owned_paths": [], "mechanisms": [],
                "regulates": ["recovery"]}
        with mock.patch.multiple(self.pr, OBSERVED_ANCESTRY={(self.BASE, self.H): True},
                                 OBSERVED_SHAPES={(1982, self.H): True},
                                 OBSERVED_HEAD_CARDS={(1982, self.H): {"id": self.CID}}):
            reg = self.m.regulation_frontier(
                self.pr, [], claims=[card], all_holds={self.CID: (None, lease)},
                live=lambda l: l.get("live", True),
                prs=[{"number": 1982, "head": {"sha": self.H}, "body": f"Claim: {self.CID}\n"}],
                can={"shell"}, max_open=12, open_count=10)
        self.assertRefused(self.verdict(reg), "active integration holder")

    # --- one episode per operation: no clone by head, launcher, harness or wording ----------

    def test_same_root_new_head_and_reworded_root_find_the_same_episode(self):
        led = self.charged(self.verdict())
        moved = self.reg(head=self.H2)
        self.assertRefused(self.verdict(moved, ledger=led), "not verified retired")
        # A reworded root for the same operation is still that episode's, never a second one.
        self.assertRefused(self.verdict(moved, ledger=led, root=f"admission-deadlock:1982:{self.H2}"),
                           "is bound to regulation:pulse-reconnect-drain-recovery")
        self.assertEqual(len(led["episodes"]), 1)

    def test_launcher_or_harness_change_cannot_open_another_episode(self):
        led = self.charged(self.verdict())
        led = self.m.bootstrap_settle_ledger(led, tag=self.TAG, attempt=1, outcome="retired",
                                             receipt=self.receipt(1), custodian=self.ME)
        self.assertRefused(self.verdict(ledger=led, custodian=self.OTHER), "another custodian")
        # A different run tag is a different operation; it waits for this one's discharge.
        self.assertRefused(self.verdict(ledger=led, tag="20261202T120000Z-abcdef"),
                           "another episode is still open")

    def test_one_outstanding_peer_repository_wide(self):
        led = self.charged(self.verdict())
        led["episodes"][0].update(state="closed", relieved=False)  # even a (malformed-early) close keeps custody
        self.assertRefused(self.verdict(ledger=led, tag="20261202T120000Z-abcdef"),
                           "outstanding for")

    def test_at_most_two_charges_and_second_only_after_retirement_and_new_dependency(self):
        led = self.charged(self.verdict())
        self.assertRefused(self.verdict(ledger=led), "not verified retired")
        with self.assertRaises(RuntimeError):  # retirement is verified, never asserted alone
            self.m.bootstrap_settle_ledger(led, tag=self.TAG, attempt=1, outcome="retired",
                                           receipt=self.receipt(1), custodian=self.OTHER)
        with self.assertRaises(ValueError):
            self.m.bootstrap_settle_ledger(led, tag=self.TAG, attempt=1, outcome="retired",
                                           evidence="short", custodian=self.ME)
        led = self.m.bootstrap_settle_ledger(led, tag=self.TAG, attempt=1, outcome="retired",
                                             receipt=self.receipt(1), custodian=self.ME)
        # The same obligation at a new head is a retry, not a new dependency.
        self.assertRefused(self.verdict(self.reg(head=self.H2), ledger=led), "not a retry")
        # A distinct, newly necessary dependency under the same root may take the second charge.
        dep = {"number": 1990, "head": {"sha": self.H2}, "body": f"Claim: {self.CID}\n"}
        from unittest import mock

        with mock.patch.multiple(self.pr, OBSERVED_ANCESTRY={(self.BASE, self.H): True,
                                                             (self.BASE, self.H2): True},
                                 OBSERVED_SHAPES={(1990, self.H2): True},
                                 OBSERVED_HEAD_CARDS={(1990, self.H2): {"id": self.CID}}):
            card = {"id": self.CID, "status": "idea", "premises": ["frontier/SWARM.md"],
                    "needs": ["shell"], "needs_louis": "", "owned_paths": [], "mechanisms": [],
                    "regulates": ["recovery"]}
            reg = self.m.regulation_frontier(
                self.pr, [], claims=[card],
                all_holds={self.CID: (None, {"holder": "p", "live": False, "base": self.BASE,
                                             "purpose": "consolidation", "instance": "a" * 16})},
                live=lambda l: l.get("live", True), prs=[dep], can={"shell"},
                max_open=12, open_count=10)
        v = self.verdict(reg, ledger=led)
        self.assertTrue(v["admit"], v["reason"])
        self.assertEqual((v["attempt"], v["dependency"]), (2, "integration:1990"))
        led = self.charged(v, ledger=led)
        led = self.m.bootstrap_settle_ledger(led, tag=self.TAG, attempt=2, outcome="retired",
                                             receipt=self.receipt(2), custodian=self.ME)
        self.assertRefused(self.verdict(reg, ledger=led), "both charged attempts")

    def test_refusal_or_uncertain_creation_consumes_and_stops_admission(self):
        for outcome in ("refused", "uncertain"):
            led = self.charged(self.verdict())
            led = self.m.bootstrap_settle_ledger(led, tag=self.TAG, attempt=1, outcome=outcome,
                                                 evidence=None, custodian=self.ME)
            self.assertEqual(len(led["episodes"][0]["charges"]), 1)  # never refunded
            v = self.verdict(ledger=led)
            self.assertFalse(v["admit"])
        # An uncertain peer stays outstanding custody until verified retired.
        self.assertRefused(self.verdict(ledger=led, tag="20261202T120000Z-abcdef"), "outstanding")
        with self.assertRaises(RuntimeError):  # no un-refusal, no refund
            self.m.bootstrap_settle_ledger(led, tag=self.TAG, attempt=1, outcome="refused",
                                           evidence=None, custodian=self.ME)

    def test_crash_after_charge_keeps_the_attempt_outstanding(self):
        led = self.charged(self.verdict())  # charged, never settled: the launcher died
        self.assertEqual(led["episodes"][0]["charges"][0]["state"], "charged")
        self.assertRefused(self.verdict(ledger=led), "not verified retired")
        with self.assertRaises(RuntimeError):
            self.m.bootstrap_close_ledger(led, tag=self.TAG, reason="x", relieved=True,
                                          custodian=self.ME, t=self.t + dt.timedelta(hours=3))

    def test_fixed_window_and_final_reserve_never_rearm(self):
        led = self.charged(self.verdict(record=self.record(minutes=300)))
        led = self.m.bootstrap_settle_ledger(led, tag=self.TAG, attempt=1, outcome="retired",
                                             receipt=self.receipt(1), custodian=self.ME)
        ep = led["episodes"][0]
        self.assertEqual(ep["custody_deadline"], self.m.stamp(self.t + dt.timedelta(minutes=120)))
        late = self.t + dt.timedelta(minutes=91)
        self.assertRefused(self.verdict(ledger=led, t=late, record=self.record(minutes=300)),
                           "final reserve")
        with self.assertRaises(RuntimeError):  # not relieved and not yet at the deadline
            self.m.bootstrap_close_ledger(led, tag=self.TAG, reason="x", relieved=False,
                                          custodian=self.ME, t=late)
        closed = self.m.bootstrap_close_ledger(led, tag=self.TAG, reason="deadline",
                                               relieved=False, custodian=self.ME,
                                               t=self.t + dt.timedelta(minutes=121))
        self.assertRefused(self.verdict(ledger=closed, record=self.record(minutes=300)),
                           "never rearms")

    def test_relief_needs_a_fresh_checkpoint_not_a_merge(self):
        self.assertFalse(self.m.bootstrap_relieved(self.reg(), self.ROOT))
        self.assertFalse(self.m.bootstrap_relieved(self.reg(held=True), self.ROOT))  # still sensed
        self.assertFalse(self.m.bootstrap_relieved({"blocked": (("snapshot", "x"),)}, self.ROOT))
        self.assertFalse(self.m.bootstrap_relieved(None, self.ROOT))
        self.assertTrue(self.m.bootstrap_relieved(self.reg(demand=False), self.ROOT))

    def test_malformed_or_inconsistent_ledger_admits_nobody(self):
        for led in ({"episodes": "x"}, {"episodes": [{"operation": self.TAG}]}, [],
                    {"episodes": [{**self.charged(self.verdict())["episodes"][0],
                                   "charges": [{"attempt": 2, "state": "charged",
                                                "dependency": "x"}]}]}):
            self.assertRefused(self.verdict(ledger=led), "malformed")

    # --- the CAS charge on a real bare origin -----------------------------------------------

    def test_competing_cas_and_uncertain_acknowledgement_never_duplicate_or_refund(self):
        from unittest import mock

        with tempfile.TemporaryDirectory() as tmp:
            box = Sandbox(pathlib.Path(tmp))
            a, b = module(box.clone("a")), module(box.clone("b"))
            v = self.verdict()
            sha, led = a.read_ref(a.BOOTSTRAP_REF, "bootstrap.json")
            self.assertEqual((sha, led), ("", None))
            # b charges first from the same snapshot; a's CAS on the stale parent loses cleanly.
            rc, words = b.bootstrap_charge(self.TAG, v, sha, led, self.ME, self.t)
            self.assertEqual(rc, 0, words)
            self.assertIn(b.bootstrap_prompt(self.TAG, v), words)
            rc, words = a.bootstrap_charge(self.TAG, v, sha, led, self.ME, self.t)
            self.assertEqual(rc, 1)
            self.assertIn("another writer moved the ledger first", words)
            sha, led = a.read_ref(a.BOOTSTRAP_REF, "bootstrap.json")
            self.assertEqual(len(led["episodes"][0]["charges"]), 1)
            # A push whose acknowledgement is lost but which landed is consumed, not retried.
            real = a.write_ref

            def lost_ack(*args):
                real(*args)
                return False, "connection reset"

            led = a.bootstrap_settle_ledger(led, tag=self.TAG, attempt=1, outcome="retired",
                                            receipt=self.receipt(1), custodian=self.ME)
            ok, _ = a.write_ref(a.BOOTSTRAP_REF, "bootstrap.json", led, sha, "settle")
            self.assertTrue(ok)
            sha, led = a.read_ref(a.BOOTSTRAP_REF, "bootstrap.json")
            v2 = dict(v, attempt=2, dependency="integration:1990", remedy="integration:1990:" + self.H2)
            with mock.patch.object(a, "write_ref", lost_ack):
                rc, words = a.bootstrap_charge(self.TAG, v2, sha, led, self.ME, self.t)
            self.assertEqual(rc, 1)
            self.assertIn("uncertain", words)
            _, led = a.read_ref(a.BOOTSTRAP_REF, "bootstrap.json")
            self.assertEqual([c["state"] for c in led["episodes"][0]["charges"]],
                             ["retired", "charged"])
            # An unreadable ledger after a failed push is uncertain too, never "lost".
            with mock.patch.object(a, "write_ref", lambda *x: (False, "reset")), \
                    mock.patch.object(a, "read_ref", side_effect=RuntimeError("unreachable")):
                rc, words = a.bootstrap_charge(self.TAG, v2, sha, led, self.ME, self.t)
            self.assertIn("uncertain", words)

    def test_cli_refuses_without_the_live_adapter_and_writes_nothing(self):
        with tempfile.TemporaryDirectory() as tmp:
            a = Sandbox(pathlib.Path(tmp)).clone("a")
            r = tool(a, "swarm.py", "bootstrap", self.TAG, "--root", self.ROOT, "--participants",
                     "0", "--headroom", "1", "--arrivals", "0", "--lifecycle", "native", "--charge")
            self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
            self.assertIn("refused; admit nobody", r.stdout)
            self.assertEqual(_git(a, "ls-remote", "origin", "refs/heads/swarm/bootstrap"), "")
            r = tool(a, "swarm.py", "bootstrap", "status")
            self.assertIn("no bootstrap recovery episodes", r.stdout)

    # --- independent review of 61920d921b24 (frontier/flags/2026-12-02-bootstrap-recovery-
    # boundaries.md): each reproduced acceptance is now a refusal -----------------------------

    def test_review_r1_retirement_is_verified_never_asserted(self):
        led = self.charged(self.verdict())
        with self.assertRaises(ValueError):  # the reproducer's all-zero digest, and any digest alone
            self.m.bootstrap_settle_ledger(led, tag=self.TAG, attempt=1, outcome="retired",
                                           evidence="0" * 40, custodian=self.ME)
        bad = [dict(self.receipt(1), instance=self.ME),                         # custodian's own
               self.receipt(1, at=self.t - dt.timedelta(seconds=1)),            # predates charge
               self.receipt(1, lifecycle="terminal"),                           # other lifecycle
               dict(self.receipt(1), evidence="0" * 39)]                        # incomplete
        for receipt in bad:
            with self.assertRaises(RuntimeError, msg=receipt):
                self.m.bootstrap_settle_ledger(led, tag=self.TAG, attempt=1, outcome="retired",
                                               receipt=receipt, custodian=self.ME)
        # One peer checkout cannot retire two attempts.
        led = self.m.bootstrap_settle_ledger(led, tag=self.TAG, attempt=1, outcome="retired",
                                             receipt=self.receipt(1), custodian=self.ME)
        led["episodes"][0]["charges"].append({**led["episodes"][0]["charges"][0], "attempt": 2,
                                              "dependency": "integration:1990", "state": "charged"})
        with self.assertRaises(RuntimeError):
            self.m.bootstrap_settle_ledger(led, tag=self.TAG, attempt=2, outcome="retired",
                                           receipt=self.receipt(1), custodian=self.ME)

    def test_review_r1_cli_settle_cannot_retire_and_verification_reads_origin(self):
        with tempfile.TemporaryDirectory() as tmp:
            box = Sandbox(pathlib.Path(tmp))
            a = box.clone("a")
            r = tool(a, "swarm.py", "bootstrap", "settle", self.TAG, "--attempt", "1",
                     "--outcome", "retired", "--evidence", "0" * 40)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("bootstrap retire", r.stdout + r.stderr)
            m = module(a)
            pushed = _git(a, "rev-parse", "HEAD")
            got = m.bootstrap_verify_retirement(lifecycle="native", evidence=pushed,
                                                instance="6" * 16, archived=True)
            self.assertEqual((got["evidence"], got["instance"], got["lifecycle"]),
                             (pushed, "6" * 16, "native"))
            self.assertIsNotNone(m._parse_time(got["evidence_at"]))
            (a / "local.txt").write_text("x")
            _git(a, "add", "local.txt")
            _git(a, "commit", "-m", "never pushed")
            unpushed = _git(a, "rev-parse", "HEAD")
            for kw in (dict(evidence="0" * 40, instance="6" * 16, archived=True),
                       dict(evidence=unpushed, instance="6" * 16, archived=True),
                       dict(evidence=pushed, instance="6" * 16, archived=False),
                       dict(evidence=pushed, instance=None, archived=True)):
                with self.assertRaises(RuntimeError, msg=kw):
                    m.bootstrap_verify_retirement(lifecycle="native", **kw)
            with self.assertRaises(RuntimeError):  # terminal custody needs the peer's own clone
                m.bootstrap_verify_retirement(lifecycle="terminal", evidence=pushed)

    def terminal(self, custodian, retired=False):
        peer = {"handle_digest": "a" * 64, "instance": "5" * 16}
        if retired:
            peer.update(evidence=self.EVIDENCE, retired_at=self.m.stamp(self.t))
        return {**self.record(), "custodian": custodian, "custody_mode": "terminal",
                "attempts": 1, "archived": 0, "terminal_peers": [peer]}

    def test_review_r2_unresolved_or_unknown_custody_refuses(self):
        # The reproducer's record: this custodian, an unreadable terminal peer.
        record = dict(self.record(), custodian=self.ME, custody_mode="terminal", started=1,
                      archived=0, unarchived=1, terminal_peers=[{"attempt": 1}])
        self.assertRefused(self.verdict(record=record), "unknown custody")
        self.assertRefused(self.verdict(record=self.terminal(self.ME)), "uncertainty is not headroom")
        self.assertRefused(self.verdict(record=self.terminal(self.OTHER)), "--independent-run")
        self.assertTrue(self.verdict(record=self.terminal(self.ME, retired=True))["admit"])
        # A stopped historical run, absent from the registry, still carries its custody.
        old = ("20261130T000000Z-000000", "c" * 40, dict(self.terminal(self.ME), state="stopped"))
        self.assertRefused(self.verdict(history=[old]), "uncertainty is not headroom")
        other = (old[0], old[1], dict(self.terminal(self.OTHER), state="stopped"))
        self.assertRefused(self.verdict(history=[other]), "--independent-run")
        v = self.verdict(history=[other], independent_runs=[f"{old[0]}@{old[1]}"])
        self.assertTrue(v["admit"], v["reason"])
        self.assertRefused(self.verdict(history=None), "run history unknown")
        self.assertRefused(self.verdict(history=[(old[0], old[1], "x")]), "unknown custody")

    def test_review_r3_unrelieved_root_never_restarts_under_a_new_tag(self):
        led = self.charged(self.verdict())
        led = self.m.bootstrap_settle_ledger(led, tag=self.TAG, attempt=1, outcome="refused",
                                             custodian=self.ME)
        later = self.t + dt.timedelta(hours=3)
        closed = self.m.bootstrap_close_ledger(led, tag=self.TAG, reason="deadline", relieved=False,
                                               custodian=self.ME, t=later)
        self.assertIs(closed["episodes"][0]["relieved"], False)
        record = dict(self.record(), custody_deadline=self.m.stamp(later + dt.timedelta(hours=1)))
        new = "20261202T150000Z-abcdef"
        self.assertRefused(self.verdict(ledger=closed, tag=new, record=record, t=later),
                           "closed unrelieved")
        self.assertRefused(self.verdict(ledger=closed, tag=new, record=record, t=later,
                                        root=f"admission-deadlock:1982:{self.H}"),
                           "spent by an unrelieved closed episode")
        # Verified relief, then a separately authorised operation, may open a distinct episode.
        relieved = self.m.bootstrap_close_ledger(led, tag=self.TAG, reason="relief", relieved=True,
                                                 custodian=self.ME, t=self.t)
        v = self.verdict(ledger=relieved, tag=new, record=record, t=later)
        self.assertTrue(v["admit"], v["reason"])
        self.assertEqual(v["attempt"], 1)
        malformed = json.loads(json.dumps(closed))
        del malformed["episodes"][0]["relieved"]
        self.assertRefused(self.verdict(ledger=malformed), "malformed")

    def test_review_r4_window_frozen_at_first_checkpoint_inside_the_original_bounds(self):
        self.assertRefused(self.verdict(record=self.record(minutes=1 / 60)),
                           "never extends its deadline")
        self.assertRefused(self.verdict(record=self.record(minutes=30)), "final reserve")
        v = self.verdict(record=self.record(minutes=45))
        ep = self.charged(v)["episodes"][0]
        self.assertEqual(ep["custody_deadline"], self.m.stamp(self.t + dt.timedelta(minutes=45)))
        self.assertEqual(ep["original_deadline"], ep["custody_deadline"])
        self.assertRefused(self.verdict(ledger=self.charged(v), record=self.record(minutes=45),
                                        t=self.t + dt.timedelta(minutes=16)), "final reserve")
        # A checkpoint freezes the window without charging; a later charge never moves it.
        long = self.record(minutes=300)
        cp = self.m.bootstrap_apply(None, self.verdict(record=long), tag=self.TAG, custodian=self.ME,
                                    t=self.t, nonce="n", checkpoint=True)
        self.assertEqual(cp["episodes"][0]["charges"], [])
        with self.assertRaises(RuntimeError):
            self.m.bootstrap_apply(cp, self.verdict(record=long, ledger=cp), tag=self.TAG,
                                   custodian=self.ME, t=self.t, nonce="n", checkpoint=True)
        at = self.t + dt.timedelta(minutes=60)
        v = self.verdict(record=long, ledger=cp, t=at)
        self.assertTrue(v["admit"], v["reason"])
        ep = self.charged(v, ledger=cp, t=at)["episodes"][0]
        self.assertEqual((ep["opened_at"], ep["custody_deadline"]),
                         (self.m.stamp(self.t), self.m.stamp(self.t + dt.timedelta(minutes=120))))
        self.assertRefused(self.verdict(record=long, ledger=cp, t=self.t + dt.timedelta(minutes=91)),
                           "final reserve")
        stretched = json.loads(json.dumps(cp))
        stretched["episodes"][0]["custody_deadline"] = self.m.stamp(self.t + dt.timedelta(hours=3))
        self.assertRefused(self.verdict(record=long, ledger=stretched), "malformed")

    def test_review_r5_direct_invocation_collects_every_bootstrap_test(self):
        source = pathlib.Path(__file__).read_text()
        self.assertGreater(source.index('if __name__ == "__main__":'),
                           source.index("class BootstrapRecoveryTests"))

    def test_review_r6_charge_hands_the_peer_its_recovery_scope(self):
        v = self.verdict()
        self.assertIn(self.ROOT, v["scope"])
        self.assertIn("integration:1982", v["scope"])
        prompt = self.m.bootstrap_prompt(self.TAG, v)
        self.assertTrue(prompt.startswith("take one\n"))
        self.assertIn(v["scope"], prompt)
        self.assertIn("never launches a recovery peer", prompt)
        self.assertEqual(self.charged(v)["episodes"][0]["charges"][0]["scope"], v["scope"])


class InstructionContextTests(unittest.TestCase):
    """`swarm.py context`: mandatory instruction read sets per scenario and their pressure
    (claim standing-instruction-context-budget; frontier/SWARM.md, "Read by operation")."""

    PARA = " ".join(f"rule{i}" for i in range(30))  # one 30-word paragraph

    @classmethod
    def setUpClass(cls):
        cls.m = module(REPO_ROOT)

    def files(self, **over):
        files = {
            "COMMON.md": "# Common\n\nShared contract words here.\n\n## Depart\n\nLeave cleanly.\n",
            "flux.md": "# Flux\n\nFlux only words.\n",
            "ref.md": "# History\n\nOld story.\n",
        }
        files.update(over)
        return files

    def decl(self, common_imports=(), budget=100, extra_nodes=None, roots=("common",)):
        nodes = {
            "common": {"path": "COMMON.md", "imports": list(common_imports)},
            "depart": {"path": "COMMON.md", "section": "depart"},
            "flux": {"path": "flux.md", "when": ["flux"]},
        }
        nodes.update(extra_nodes or {})
        return {"version": 1, "nodes": nodes, "scenarios": [
            {"id": "swarm", "conditions": ["launcher"], "roots": list(roots), "budget_words": budget},
            {"id": "flux", "conditions": ["launcher", "flux"], "roots": ["common", "flux"],
             "budget_words": budget},
        ]}

    def run_(self, decl, files):
        return {s["id"]: s for s in self.m.instruction_context(decl, files.get)["scenarios"]}

    def test_clean_routing_is_in_budget_and_deduplicates_overlapping_nodes(self):
        r = self.run_(self.decl(roots=("common", "depart")), self.files())
        self.assertEqual(r["swarm"]["state"], "ok")
        self.assertEqual(r["swarm"]["words"], 10)  # the depart section counts once
        self.assertEqual(r["flux"]["state"], "ok")

    def test_flux_text_made_mandatory_for_ordinary_swarm_is_pressure(self):
        r = self.run_(self.decl(common_imports=["flux"]), self.files())
        self.assertEqual(r["swarm"]["state"], "pressure")
        self.assertIn("irrelevant mandatory: flux", r["swarm"]["pressures"][0])
        self.assertEqual(r["flux"]["state"], "ok")  # applicable where invoked

    def test_unnecessary_transitive_import_is_pressure(self):
        extra = {"middle": {"path": "ref.md", "imports": ["flux"]}}
        r = self.run_(self.decl(common_imports=["middle"], extra_nodes=extra), self.files())
        self.assertTrue(any(p.startswith("irrelevant mandatory: flux") for p in r["swarm"]["pressures"]))

    def test_duplicated_rule_is_pressure_but_short_repeats_are_not(self):
        files = self.files(**{"COMMON.md": f"# Common\n\n{self.PARA}\n", "flux.md": f"# Flux\n\n{self.PARA}\n"})
        r = self.run_(self.decl(), files)
        self.assertEqual(r["swarm"]["state"], "ok")  # flux.md is not in the ordinary closure
        self.assertTrue(any(p.startswith("duplicated rule in common, flux") for p in r["flux"]["pressures"]))
        short = self.files(**{"flux.md": "# Flux\n\nShared contract words here.\n"})
        self.assertEqual(self.run_(self.decl(), short)["flux"]["state"], "ok")

    def test_normal_path_growth_over_budget_is_pressure_but_optional_growth_is_not(self):
        grown = self.files(**{"COMMON.md": self.files()["COMMON.md"] + "\n" + self.PARA * 4 + "\n"})
        self.assertIn("over budget", self.run_(self.decl(), grown)["swarm"]["pressures"][-1])
        optional = self.files(**{"ref.md": "# History\n\n" + self.PARA * 40 + "\n"})
        r = self.run_(self.decl(), optional)
        self.assertEqual({s["state"] for s in r.values()}, {"ok"})

    def test_repair_clears_and_unchanged_evidence_is_stable(self):
        bad = self.decl(common_imports=["flux"])
        first, again = self.run_(bad, self.files()), self.run_(bad, self.files())
        self.assertEqual(first, again)
        self.assertEqual(self.run_(self.decl(), self.files())["swarm"]["state"], "ok")

    def test_unknown_and_malformed_fail_closed(self):
        cases = {
            "missing source": (self.decl(), {k: v for k, v in self.files().items() if k != "flux.md"}, "flux"),
            "missing section": (self.decl(extra_nodes={"depart": {"path": "COMMON.md", "section": "nope"}},
                                          roots=("common", "depart")), self.files(), "swarm"),
            "cycle": (self.decl(common_imports=["loop"],
                                extra_nodes={"loop": {"path": "ref.md", "imports": ["common"]}}),
                      self.files(), "swarm"),
            "unknown node": (self.decl(common_imports=["ghost"]), self.files(), "swarm"),
            "malformed when": (self.decl(extra_nodes={"flux": {"path": "flux.md", "when": "flux"}}),
                               self.files(), "flux"),
        }
        for name, (decl, files, sid) in cases.items():
            with self.subTest(name):
                rec = self.run_(decl, files)[sid]
                self.assertEqual(rec["state"], "unknown")
                self.assertNotIn("words", rec)
        bad = self.m.instruction_context({"version": 2}, self.files().get)
        self.assertEqual(bad["scenarios"], [])
        self.assertTrue(bad["unknown"])
        lines = self.m.instruction_context_lines(bad, quiet_when_ok=True)
        self.assertTrue(lines and lines[-1].startswith("- remedy:"))
        noroot = self.m.instruction_context(dict(self.decl(), scenarios=[{"id": "x", "roots": [],
                                                                          "budget_words": 1}]),
                                            self.files().get)
        self.assertTrue(noroot["unknown"])

    def test_brief_display_is_silent_only_when_everything_is_in_budget(self):
        ok = self.m.instruction_context(self.decl(), self.files().get)
        self.assertEqual(self.m.instruction_context_lines(ok, quiet_when_ok=True), [])
        bad = self.m.instruction_context(self.decl(common_imports=["flux"]), self.files().get)
        lines = self.m.instruction_context_lines(bad, quiet_when_ok=True)
        self.assertTrue(any("irrelevant mandatory" in x for x in lines))
        self.assertFalse(any(x.startswith("- flux:") for x in lines))

    def test_section_slugs_levels_and_duplicates(self):
        text = "# T\n\n## A (b; c)\n\nx\n\n### Sub\n\ny\n\n## A (b; c)\n\nz\n\n## Next\n"
        self.assertEqual(self.m._section(text, "a-b-c"), "## A (b; c)\n\nx\n\n### Sub\n\ny\n")
        self.assertEqual(self.m._section(text, "a-b-c-1"), "## A (b; c)\n\nz\n")
        self.assertIsNone(self.m._section(text, "missing"))

    def test_live_declaration_is_in_budget_and_covers_every_procedure(self):
        report = self.m.instruction_context_at()
        self.assertEqual(report["unknown"], [])
        self.assertEqual({s["state"] for s in report["scenarios"]}, {"ok"}, report)
        decl = tomllib.loads((REPO_ROOT / "frontier" / self.m.APPLICABILITY).read_text())
        declared = {n["path"] for n in decl["nodes"].values()}
        for proc in (REPO_ROOT / "frontier" / "swarm-procedures").glob("*.md"):
            if proc.name != "history.md":  # reference only, never mandatory
                self.assertIn(f"frontier/swarm-procedures/{proc.name}", declared)
        ordinary = {s["id"]: s for s in report["scenarios"]}
        for sid in ("take-one", "swarm", "take-one-scoped"):
            self.assertNotIn("flux-and-pulse", ordinary[sid]["closure"])
        # A peer told `take one within regulation`/`release`/`with preference for` still reads
        # its scope's section, which bound it when SWARM.md was one mandatory file.
        for node in ("scoped-peer-regulation", "scoped-peer-release", "scoped-peer-preference"):
            self.assertIn(node, ordinary["take-one-scoped"]["closure"])
            self.assertNotIn(node, ordinary["take-one"]["closure"])

    def test_premise_on_a_moved_procedure_is_still_inferred_regulatory(self):
        cls = self.m.regulatory_class({"id": "x", "premises": ["frontier/swarm-procedures/custody.md"]})
        self.assertEqual(cls["source"], "inferred")
        self.assertIsNone(self.m.regulatory_class({"id": "x", "premises": ["frontier/OTHER.md"]})["source"])


class StoppedRunDispositionTests(unittest.TestCase):
    """A later disposition supersedes a stopped snapshot in sensing (owner, 13 December 2026).

    Fixtures follow the four quota-interrupted runs of 12 December and their recovery runs:
    the snapshot says work not preserved; the recovery record preserved every clone at exact
    refs; retirement and scientific completion are separate facts (stop test frozen in
    frontier/claims/stopped-run-disposition-supersession.toml).
    """

    REV, MASTER, ME = "a" * 40, "b" * 40, "1" * 16
    RECOVERY = "swarm/run/20261213T122305Z-21bb5a@" + "c" * 40

    @classmethod
    def setUpClass(cls):
        cls.m = module(REPO_ROOT)

    def checks(self, refs=None, ancestors=(), paths=()):
        refs = {"refs/heads/master": self.MASTER,
                "refs/heads/swarm/run/20261213T122305Z-21bb5a": "c" * 40,
                **{f"refs/heads/preserve/r/{h}": f"{n:x}" * 40 for n, h in enumerate("pqrs", 1)},
                **(refs or {})}
        anc = set(ancestors)
        return {"resolve": refs.get,
                "contains": lambda commit, tip: commit == tip or (commit, tip) in anc,
                "has_path": lambda commit, path: (commit, path) in set(paths)}

    def snapshot(self, started=4):
        return {"mode": "swarm", "state": "stopped", "started": started, "archived": 0,
                "unarchived": started, "blocked": started,
                "reason": "all own-clone depart --repo checks exited 1 (work NOT preserved)"}

    def preserved(self, n, h):
        return {"ref": f"refs/heads/preserve/r/{h}", "commit": f"{n:x}" * 40, "depart": "exit 0",
                "evidence": self.RECOVERY}

    def disposition(self, retired="not-retired", complete="unfinished", **over):
        handles = {h: {"preserved": self.preserved(n, h), "retired": retired, "complete": complete}
                   for n, h in enumerate("pqrs", 1)}
        return {"run": "T", "revision": self.REV, "recorded_at": "2026-12-18T12:00:00Z",
                "by": self.ME, "evidence": [self.RECOVERY], "handles": handles, **over}

    def view(self, disposition, record=None, checks=None):
        return self.m.stopped_run_view("T", self.REV, record or self.snapshot(), disposition,
                                       "d" * 40, checks or self.checks())

    def test_a_later_preservation_supersedes_the_snapshot_without_touching_it(self):
        record = self.snapshot()
        frozen = json.dumps(record, sort_keys=True)
        v = self.view(self.disposition(), record)
        self.assertEqual((v["source"], v["problems"]), ("disposition", []))
        self.assertEqual(v["facts"]["preserved"], 4)
        self.assertEqual(json.dumps(record, sort_keys=True), frozen)
        self.assertEqual(v["snapshot"]["blocked"], 4)  # history still readable
        self.assertIn("supersedes snapshot", self.m.view_words(v))

    def test_b_preserved_unretired_is_custody_and_retired_unpreserved_is_not_preserved(self):
        f = self.view(self.disposition())["facts"]
        self.assertEqual((f["retired"], f["not_retired"], f["outstanding_custody"]), (0, 4, 4))
        d = self.disposition(retired={"how": "physical-kill", "evidence": self.RECOVERY})
        for h in d["handles"].values():
            h["preserved"] = "not-preserved"
        f = self.view(d)["facts"]
        self.assertEqual((f["retired"], f["preserved"], f["not_preserved"]), (4, 0, 4))
        self.assertEqual(f["outstanding_custody"], 0)

    def test_c_preserved_is_not_complete_without_a_merge_or_stop_verdict(self):
        d = self.disposition()
        merge, verdict = "e" * 40, "9" * 40
        d["handles"]["p"]["complete"] = {"how": "merged", "pr": 3197, "commit": merge}
        d["handles"]["q"]["complete"] = {"how": "stop-verdict", "path": "research/q/VERDICT.md",
                                         "commit": verdict}
        ok = self.checks(ancestors={(merge, self.MASTER), (verdict, self.MASTER)},
                         paths={(verdict, "research/q/VERDICT.md")})
        f = self.view(d, checks=ok)["facts"]
        self.assertEqual((f["preserved"], f["complete"], f["unfinished"]), (4, 2, 2))
        # A merge that is not on master proves nothing: the snapshot governs.
        v = self.view(d, checks=self.checks(paths={(verdict, "research/q/VERDICT.md")}))
        self.assertEqual(v["source"], "snapshot")
        self.assertIn("not on master", v["problems"][0])

    def test_d_wrong_revision_absent_ref_or_malformed_changes_nothing(self):
        cases = {
            "revision": self.disposition(revision="f" * 40),
            "run": self.disposition(run="other"),
            "absent": self.disposition(),
            "outside": self.disposition(),
            "malformed": {**self.disposition(), "extra": 1},
            "too many": self.disposition(),
            "depart": self.disposition(),
            "evidence": self.disposition(evidence=["swarm/run/missing@" + "c" * 40]),
            "how": self.disposition(retired={"how": "declared", "evidence": self.RECOVERY}),
        }
        cases["absent"]["handles"]["p"]["preserved"]["ref"] = "refs/heads/preserve/r/gone"
        cases["outside"]["handles"]["p"]["preserved"]["commit"] = "7" * 40
        cases["too many"]["handles"]["t"] = dict(cases["too many"]["handles"]["p"])
        cases["depart"]["handles"]["p"]["preserved"]["depart"] = "exit 1"
        for name, d in cases.items():
            with self.subTest(name):
                v = self.view(d)
                self.assertEqual(v["source"], "snapshot")
                self.assertTrue(v["problems"])
                self.assertNotIn("facts", v)
                self.assertIn("INVALID, snapshot governs", self.m.view_words(v))
        self.assertTrue(self.m.disposition_problems(
            "T", self.REV, {**self.snapshot(), "state": "draining"}, self.disposition(),
            self.checks()))
        lines = self.m.disposition_lines([self.view(cases["revision"])])
        self.assertEqual(len(lines), 1)
        self.assertIn("invalid, snapshot governs", lines[0])

    def test_d_unknown_stays_unknown_never_zero(self):
        d = self.disposition()
        del d["handles"]["s"]
        d["handles"]["r"]["retired"] = "unknown"
        d["handles"]["r"]["preserved"] = "unknown"
        f = self.view(d)["facts"]
        self.assertEqual((f["handles"], f["preserved"], f["preservation_unknown"]), (4, 2, 2))
        self.assertEqual((f["retirement_unknown"], f["completion_unknown"]), (2, 1))
        self.assertEqual(f["outstanding_custody"], 4)
        lines = self.m.disposition_lines(
            [{"tag": "T", "problems": ["T: disposition 0123 unreadable"], "source": "snapshot"}])
        self.assertIn("unreadable", lines[0])

    def test_e_four_runs_reproduce_the_recovery_accounts(self):
        """50 clones preserved; fef7c5's 16 retired as 21bb5a records; 34 others not retired."""
        runs = {"fef7c5": (16, {"how": "physical-kill", "evidence": self.RECOVERY}, 4),
                "e16abd": (16, "not-retired", 6), "b6e122": (6, "not-retired", 3),
                "fc222c": (12, "not-retired", 6)}
        views, refs, merged = [], {}, set()
        for tag, (n, retired, done) in runs.items():
            handles = {}
            for i in range(n):
                ref, commit = f"refs/heads/preserve/{tag}/h{i}", f"{tag}{i:02d}".ljust(40, "0")
                refs[ref] = commit
                complete = "unfinished"
                if i < done:
                    mc = f"{i:02d}{tag}".ljust(40, "e")
                    merged.add((mc, self.MASTER))
                    complete = {"how": "merged", "pr": 3186 + i, "commit": mc}
                handles[f"h{i}"] = {"preserved": {"ref": ref, "commit": commit, "depart": "exit 0",
                                                  "evidence": self.RECOVERY},
                                    "retired": retired, "complete": complete}
            views.append(({"run": tag, "revision": self.REV, "recorded_at": "2026-12-18T12:00:00Z",
                           "by": self.ME, "evidence": [self.RECOVERY], "handles": handles},
                          self.snapshot(n)))
        ok = self.checks(refs, ancestors=merged)
        got = [self.m.stopped_run_view(d["run"], self.REV, r, d, "d" * 40, ok) for d, r in views]
        self.assertEqual([v["problems"] for v in got], [[]] * 4)
        line = self.m.disposition_lines(got)[0]
        self.assertIn("of 50 handles preserved 50 (unknown 0), retired 16, outstanding custody 34 "
                      "(not retired 34, unknown 0), complete 19, unfinished 31", line)
        self.assertEqual([v["facts"]["retired"] for v in got], [16, 0, 0, 0])

    def test_dispose_appends_on_origin_and_runs_reads_it_over_the_frozen_snapshot(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        sb = Sandbox(pathlib.Path(tmp.name))
        a = sb.clone("a")
        m = module(a)
        tag, recovery = "20261212T163952Z-fef7c5", "20261213T122305Z-21bb5a"
        self.assertTrue(m.write_ref(m.RUN_PREFIX + tag, "run.json", self.snapshot(1), "", "stop")[0])
        self.assertTrue(m.write_ref(m.RUN_PREFIX + recovery, "run.json",
                                    {**self.snapshot(1), "blocked": 0}, "", "recovered")[0])
        _git(a, "commit", "--allow-empty", "-m", "preserved prototype")
        work = _git(a, "rev-parse", "HEAD")
        _git(a, "push", "origin", f"{work}:refs/heads/preserve/{tag}/slug")
        run_sha = _git(a, "ls-remote", "origin", m.RUN_PREFIX + tag).split()[0]
        before = _git(a, "show", f"{run_sha}:run.json")
        ev = f"swarm/run/{recovery}@" + _git(a, "ls-remote", "origin", m.RUN_PREFIX + recovery).split()[0]
        d = {"run": tag, "revision": run_sha, "recorded_at": "2026-12-18T12:00:00Z", "by": self.ME,
             "evidence": [ev], "handles": {"slug": {
                 "preserved": {"ref": f"refs/heads/preserve/{tag}/slug", "commit": work,
                               "depart": "exit 0", "evidence": ev},
                 "retired": {"how": "physical-kill", "evidence": ev}, "complete": "unfinished"}}}
        path = pathlib.Path(tmp.name) / "d.json"
        path.write_text(json.dumps(d))
        r = tool(a, "swarm.py", "run", "dispose", tag, "--file", str(path))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("preserved 1", r.stdout)
        self.assertEqual(_git(a, "ls-remote", "origin", m.RUN_PREFIX + tag).split()[0], run_sha)
        self.assertEqual(_git(a, "show", f"{run_sha}:run.json"), before)
        r = tool(a, "swarm.py", "runs")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("work NOT preserved", r.stdout)  # the snapshot still renders as history
        self.assertIn("now: disposition", r.stdout)
        self.assertIn("retired 1", r.stdout)
        first = _git(a, "ls-remote", "origin", m.DISPOSITION_PREFIX + tag).split()[0]
        # A disposition naming another revision is refused and writes nothing.
        path.write_text(json.dumps({**d, "revision": "f" * 40}))
        r = tool(a, "swarm.py", "run", "dispose", tag, "--file", str(path))
        self.assertEqual(r.returncode, 1)
        self.assertIn("nothing written", r.stderr)
        self.assertEqual(_git(a, "ls-remote", "origin", m.DISPOSITION_PREFIX + tag).split()[0], first)
        # A later valid disposition appends to the chain; the earlier one stays as history.
        d["handles"]["slug"]["complete"] = "unknown"
        path.write_text(json.dumps(d))
        self.assertEqual(tool(a, "swarm.py", "run", "dispose", tag, "--file", str(path)).returncode, 0)
        head = _git(a, "ls-remote", "origin", m.DISPOSITION_PREFIX + tag).split()[0]
        _git(a, "fetch", "-q", "origin", head)
        self.assertEqual(_git(a, "rev-parse", f"{head}^"), first)
        r = tool(a, "swarm.py", "dispositions")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("complete 0 (unfinished 0, unknown 1)", r.stdout)


if __name__ == "__main__":
    unittest.main(verbosity=2)
