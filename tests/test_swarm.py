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
# A fresh, quiet flow observation for `run charge` (no congestion, nothing absorbed yet).
OBS = ("--useful", "0", "--pending", "0", "--duplicates", "0", "--capability-blocked", "0")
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


def _age_run(repo, tag, minutes):
    """Move a run's start back `minutes`, as if that much time had passed (deadline unchanged)."""
    m = module(repo)
    ref = f"refs/heads/swarm/run/{tag}"
    sha, data = m.read_ref(ref, "run.json")
    started = m._parse_time(data["started_at"]) - dt.timedelta(minutes=minutes)
    ok, out = m.write_ref(ref, "run.json", {**data, "started_at": m.stamp(started)}, sha, "age")
    assert ok, out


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
        # The bounded start rate (two per window) is spent; the next window, absorbed, admits.
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "1", "--spare", "5", *OBS)
        self.assertIn("rate 2 per window spent", r.stdout + r.stderr)
        _age_run(a, tag, minutes=5)
        absorbed = ("--useful", "2", *OBS[2:])
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "1", "--spare", "5", *absorbed)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        # Absorbed, but the default ceiling (flux_rate_max unset) holds the rate at two.
        self.assertIn("charged attempt 3 of 3 (ordinary; rate 2/window", r.stdout)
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
            a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5", *OBS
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


def _obs(useful=0, pending=0, duplicates=0, capability_blocked=0, reliable=True, repair=0):
    return {
        "useful": useful,
        "pending": pending,
        "duplicates": duplicates,
        "capability_blocked": capability_blocked,
        "reliable": reliable,
        "repair": repair,
    }


class FlowTests(unittest.TestCase):
    """sensate-flow-regulation's frozen stop test, clause by clause (no spend, no live launch)."""

    m = module(REPO_ROOT)

    def admit_all(self, state, window, obs, spare, ceiling, cap=50):
        """Charge until the controller refuses; return (state, kinds, last decision)."""
        kinds = []
        while len(kinds) < cap:
            state, d = self.m.flow_decide(state, window, obs, spare - len(kinds), ceiling)
            kind = "ordinary" if d["ordinary"] else "repair" if d["repair"] else None
            if not kind:
                return state, kinds, d
            state[kind] += 1
            kinds.append(kind)
        return state, kinds, d

    def test_1_rate_is_distinct_from_live_and_total_caps(self):
        _, kinds, d = self.admit_all(None, 0, _obs(), spare=20, ceiling=6)
        self.assertEqual(len(kinds), self.m.FLOW_START)  # bounded start, below 20 spare, cap 50
        self.assertIn("per window spent", d["limit"])
        _, kinds, _ = self.admit_all(None, 0, _obs(), spare=1, ceiling=6)
        self.assertEqual(len(kinds), 1)  # fresh spare binds below the rate

    def test_2_deterministic_bounded_burst_and_unknown_admits_nobody(self):
        a = self.m.flow_decide({"window": 0, "rate": 3, "ordinary": 3}, 1, _obs(useful=3), 9, 4)
        b = self.m.flow_decide({"window": 0, "rate": 3, "ordinary": 3}, 1, _obs(useful=3), 9, 4)
        self.assertEqual(a, b)
        state, kinds, _ = self.admit_all({"window": 0, "rate": 3, "ordinary": 3}, 1, _obs(3), 9, 4)
        self.assertEqual(len(kinds), 4)  # rate rose by one; never above the ceiling
        _, d = self.m.flow_decide(None, 0, _obs(reliable=False, repair=5), 9, 4)
        self.assertEqual((d["ordinary"], d["repair"]), (0, 0))

    def test_3_startup_and_recovery_without_deadlock(self):
        state, kinds, _ = self.admit_all(None, 0, _obs(), spare=5, ceiling=4)
        self.assertTrue(kinds)
        state, kinds, _ = self.admit_all(state, 1, _obs(useful=0, pending=5), 5, 4)
        self.assertEqual(kinds, [])
        state, kinds, _ = self.admit_all(state, 2, _obs(useful=2, pending=1), 5, 4)
        self.assertEqual(kinds, ["ordinary"])  # resume at one after a pause (hysteresis)

    def test_4_congestion_duplicates_capability_and_depletion_pause(self):
        cases = [
            (_obs(pending=self.m.PENDING_LIMIT), 9, "integration congestion"),
            (_obs(duplicates=1), 9, "duplicated work"),
            (_obs(capability_blocked=2), 2, "missing capability"),
            (_obs(), 0, "no eligible independent work"),
        ]
        for obs, spare, words in cases:
            _, d = self.m.flow_decide(None, 0, obs, spare, 4)
            self.assertEqual(d["ordinary"], 0, words)
            self.assertIn(words, d["limit"])

    def test_5_recovery_is_additive_and_idle_windows_bank_no_credit(self):
        state, _, _ = self.admit_all({"window": 0, "rate": 1, "ordinary": 1}, 1, _obs(1), 20, 6)
        self.assertEqual(state["rate"], 2)
        state, kinds, _ = self.admit_all({"window": 0, "rate": 2, "ordinary": 0}, 7, _obs(), 20, 6)
        self.assertEqual(len(kinds), 2)  # six idle windows later: still two, no burst
        state, _, _ = self.admit_all({"window": 0, "rate": 4, "ordinary": 4}, 1, _obs(1), 20, 6)
        self.assertEqual(state["rate"], 2)  # not absorbed: halves

    def test_8_every_remediable_pause_names_its_action_and_repair_is_bounded(self):
        for obs in (_obs(pending=4), _obs(duplicates=1)):
            _, d = self.m.flow_decide(None, 0, obs, 9, 4)
            self.assertTrue(d["action"])
            self.assertEqual(d["repair"], 0)  # no eligible unheld repair counted: nobody
            state, kinds, _ = self.admit_all(None, 0, {**obs, "repair": 3}, 9, 4)
            self.assertEqual(kinds, ["repair"])  # overlapping demands: one per window
        # External or unknown blockers invent no repair.
        for obs, spare in ((_obs(reliable=False, repair=2), 9), (_obs(repair=2), 0)):
            self.assertEqual(self.m.flow_decide(None, 0, obs, spare, 4)[1]["repair"], 0)
        # A repair admitted does not restore ordinary inflow while the signal persists.
        state, _, _ = self.admit_all(None, 0, _obs(pending=4, repair=1), 9, 4)
        _, d = self.m.flow_decide(state, 1, _obs(useful=1, pending=4, repair=0), 9, 4)
        self.assertEqual((d["ordinary"], d["repair"]), (0, 0))
        # The owner's zero ceiling stops both.
        _, d = self.m.flow_decide(None, 0, _obs(pending=4, repair=2), 9, 0)
        self.assertEqual((d["ordinary"], d["repair"]), (0, 0))

    def test_frozen_replays_and_selective_redistribution(self):
        flux = REPO_ROOT / "frontier" / "flux"
        got = {}
        for name in ("replay-03c7dc", "synthetic-abundant", "synthetic-congestion"):
            trace = json.loads((flux / f"{name}.json").read_text())
            got[name] = [r["admitted"] for r in self.m.flow_replay(trace, "flow", 4)]
            fixed = sum(r["admitted"] for r in self.m.flow_replay(trace, "fixed"))
            self.assertLessEqual(sum(got[name]), fixed)
        self.assertEqual(got["replay-03c7dc"], [2, 0, 0, 0])
        self.assertEqual(got["synthetic-abundant"], [2, 3, 4, 4, 4, 4])
        self.assertEqual(got["synthetic-congestion"], [2, 3, 0, 0, 1, 2, 3])
        # Prospective (written with the controller, not frozen): congestion with an unheld repair.
        congested = json.loads((flux / "synthetic-congestion.json").read_text())
        for w in congested["windows"][2:4]:
            w["repair"] = 1
        rows = self.m.flow_replay(congested, "flow", 4)
        self.assertEqual([r["repair"] for r in rows], [0, 0, 1, 1, 0, 0, 0])


class FlowChargeTests(unittest.TestCase):
    """`run charge` end to end: observation required, pauses remembered, repair admission."""

    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = pathlib.Path(self._tmp.name)

    def tearDown(self):
        self._tmp.cleanup()

    def test_missing_observation_pause_and_repair(self):
        sb = Sandbox(self.tmp, SETTINGS.replace("flux_max_launches = 3", "flux_max_launches = 9"))
        a = sb.clone("a")
        tag = tool(a, "swarm.py", "run", "start", "--mode", "flux").stdout.split()[1]
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5")
        self.assertIn("flow observation missing", r.stdout + r.stderr)
        congested = ("--useful", "0", "--pending", "4", "--duplicates", "0")
        congested += ("--capability-blocked", "0")
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "5", *congested)
        self.assertIn("integration congestion", r.stdout + r.stderr)
        self.assertIn("constructive action: exact-head review", r.stdout + r.stderr)
        _, data = module(a).read_ref(f"refs/heads/swarm/run/{tag}", "run.json")
        self.assertEqual((data["attempts"], data["flow"]["paused"]), (0, True))
        args = ("run", "charge", tag, "--live", "0", "--spare", "5", *congested)
        r = tool(a, "swarm.py", *args, "--repair", "2", "--unreliable")
        self.assertNotEqual(r.returncode, 0)  # unknown state: no repair either
        r = tool(a, "swarm.py", *args, "--repair", "2")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("(repair;", r.stdout)
        r = tool(a, "swarm.py", *args, "--repair", "2")
        self.assertNotEqual(r.returncode, 0)  # one repair admission per window
        # Raising the ceiling mid-run never reaches it; the start snapshot binds.
        sb.commit("frontier/swarm.toml", SETTINGS + "flux_rate_max = 9\n", "raise")
        _age_run(a, tag, minutes=5)
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "9", *OBS)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("rate 1/window", r.stdout)  # resume at one after the pause
        r = tool(a, "swarm.py", "run", "charge", tag, "--live", "0", "--spare", "9", *OBS)
        self.assertIn("rate 1 per window spent", r.stdout + r.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
