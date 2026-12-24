#!/usr/bin/env python3
"""Adaptive, timed sync barrier against a temporary bare origin; never touches the live refs."""

from __future__ import annotations

from datetime import datetime, timedelta
from pathlib import Path
import json
import shlex
import sys
import tempfile
import unittest

from test_seat_c import EX, RELAY, build, git, relay, lease, pub, sh, sync, turn

sys.path.insert(0, str(RELAY))
from relay import timeout_budget


class TimedBarrier(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.origin, clones, self.start = build(Path(self.tmp.name), "HEAD")
        self.a, self.b, self.c = (clones[s] for s in "abc")
        cfg = self.a / EX / "relay/relay.toml"
        cfg.write_text(
            cfg.read_text().replace('three_way = ""', f'three_way = "{self.start}"', 1)
            + """
[exchange.barrier_timeout]
enabled = true
profile = "local-fixture"
cold_start_seconds = 3600
repair_seconds = 300
min_clean_per_seat = 1
multiplier = 2
"""
        )
        git(self.a, "commit", "-qam", "enable fixture timeout")
        git(self.a, "push", "-q", "origin", "HEAD:master")
        for d in self.b, self.c:
            sync(d)
        self.auth = ["--enabled", "true", "--expires", "2099-01-01T00:00:00Z"]

    def cmd(self, d, expected, *args):
        code, output = relay(d, *args)
        self.assertEqual(code, expected, output)
        return output

    def round(self):
        return json.loads(self.cmd(self.a, 0, "round"))

    def begin(self, d, seat, session, expected=0):
        return self.cmd(d, expected, "begin", "--seat", seat, "--session", session)

    def passing(self, d, seat, session):
        self.cmd(d, 0, "pass", "--seat", seat, "--session", session, *self.auth)
        self.cmd(d, 0, "end", "--seat", seat, "--session", session)

    def action(self, d, expected, op, seat, rnd, *args):
        return self.cmd(
            d, expected, op, "--seat", seat, "--round-number", str(rnd), *self.auth, *args
        )

    def start_round(self):
        self.begin(self.a, "seat-a", "a1")
        self.begin(self.b, "seat-b", "b1")
        self.begin(self.c, "seat-c", "c1")
        deadline = self.round()["timeout"]["deadline"]
        at = datetime.fromisoformat(deadline)
        later = (at + timedelta(minutes=6)).isoformat()
        return deadline, later

    def candidate(self):
        for f, data in turn("seat-b", 40).items():
            (self.b / f).write_text(data)
        git(self.b, "add", "-A")
        git(self.b, "commit", "-qm", "exchange(open): candidate")
        return git(self.b, "rev-parse", "HEAD")

    def prepare_skip(self):
        at, later = self.start_round()
        self.assertEqual(self.round()["timeout"]["timeout_source"], "cold-start")
        self.action(self.a, 8, "repair", "seat-b", 1)
        self.action(self.a, 0, "repair", "seat-b", 1, "--now", at)
        self.action(self.a, 3, "repair", "seat-b", 1, "--now", at)
        self.action(self.a, 8, "skip", "seat-b", 1, "--now", later, "--note", "Still open")
        self.passing(self.a, "seat-a", "a1")
        self.passing(self.c, "seat-c", "c1")
        self.action(self.a, 5, "skip", "seat-b", 1, "--now", later)
        self.action(self.a, 8, "skip", "seat-b", 1, "--now", at, "--note", "Still open")
        return later

    def test_published_wins_and_times_are_persisted(self):
        at, later = self.start_round()
        sha = self.candidate()
        code, out = pub(self.b, "seat-b", "b1", None)
        self.assertEqual(code, 0, out)
        self.assertEqual(self.round()["done"]["seat-b"], "turn")
        self.assertTrue(
            git(self.a, "ls-remote", "origin", "refs/heads/exchange/seat-b/published/1")
        )
        self.action(self.a, 8, "skip", "seat-b", 1, "--now", later, "--note", "Too late")
        self.assertEqual(git(self.origin, "rev-parse", "master"), sha)

    def test_skip_wins_publication_race_then_rejoin_at_boundary(self):
        later = self.prepare_skip()
        sha = self.candidate()
        wake = lease(self.b, "seat-b")["wake"]
        hook = [
            sys.executable,
            str(self.a / EX / "relay/relay.py"),
            "skip",
            "--seat",
            "seat-b",
            "--round-number",
            "1",
            *self.auth,
            "--now",
            later,
            "--note",
            "Carry the missing bound forward",
        ]
        body = """
import subprocess, sys
from pathlib import Path
script, cwd, hook, *args = sys.argv[1:]
sys.path.insert(0, str(Path(script).parent))
import relay
original = relay.ok
def race(*args):
    global hook
    if hook and args[:3] == ("push", "-q", "--atomic"):
        cmd, hook = hook, None
        subprocess.run(cmd, cwd=cwd, shell=True, check=True)
    return original(*args)
relay.ok = race
sys.argv = [script, *args]
raise SystemExit(relay.main())
"""
        r = sh(
            self.b,
            sys.executable,
            "-c",
            body,
            str(self.b / EX / "relay/relay.py"),
            str(self.a),
            shlex.join(hook),
            "publish",
            "--seat",
            "seat-b",
            "--session",
            "b1",
            "--wake",
            wake,
            *self.auth,
            check=False,
        )
        self.assertEqual(r.returncode, 8, r.stdout + r.stderr)
        self.assertNotEqual(git(self.origin, "rev-parse", "master"), sha)
        self.assertEqual(git(self.b, "rev-parse", "HEAD"), sha)
        state = self.round()
        self.assertEqual(state["round"], 2)
        self.assertEqual(state["seats"], ["seat-a", "seat-c"])
        self.assertEqual(state["history"][0]["done"]["seat-b"]["kind"], "skip")
        self.assertEqual(
            state["skip_handoffs"]["seat-b"]["note"], "Carry the missing bound forward"
        )
        self.begin(self.a, "seat-a", "a2")
        self.cmd(self.b, 0, "end", "--seat", "seat-b", "--session", "b1")
        seen = git(self.origin, "rev-parse", "master")
        self.action(self.b, 0, "rejoin", "seat-b", 1, "--seen", seen)
        self.begin(self.b, "seat-b", "b2", expected=2)
        self.begin(self.c, "seat-c", "c2")
        self.passing(self.a, "seat-a", "a2")
        self.passing(self.c, "seat-c", "c2")
        self.assertEqual(self.round()["seats"], ["seat-a", "seat-b", "seat-c"])
        self.begin(self.b, "seat-b", "b3")

    def test_known_publication_block_can_start_repair_early(self):
        self.start_round()
        self.candidate()
        (self.b / next(iter(turn("seat-b", 40)))).write_text("# no inherited answer\n")
        git(self.b, "commit", "-qam", "exchange(open): incomplete draft")
        code, out = pub(self.b, "seat-b", "b1", None)
        self.assertEqual(code, 5, out)
        self.assertEqual(
            self.cmd(
                self.a, 11, "wait", "--seat", "seat-a", "--expires", "2000-01-01T00:00:00Z"
            ).strip(),
            "EXPIRED",
        )
        self.action(self.a, 0, "repair", "seat-b", 1)
        self.assertEqual(self.round()["repairs"]["seat-b"]["reason"], "publication-blocked")

    def test_next_round_freezes_budget_from_actual_publication_records(self):
        self.start_round()
        for d, seat, session in [
            (self.a, "seat-a", "a1"),
            (self.b, "seat-b", "b1"),
            (self.c, "seat-c", "c1"),
        ]:
            sync(d)
            for f, data in turn(seat, 41).items():
                (d / f).write_text(data)
            git(d, "add", "-A")
            git(d, "commit", "-qm", "exchange(open): clean turn")
            code, out = pub(d, seat, session, None)
            self.assertEqual(code, 0, out)
            self.cmd(d, 0, "end", "--seat", seat, "--session", session)
        state = self.round()
        samples = state["timings"][0]["samples"]
        self.assertEqual(set(samples), {"seat-a", "seat-b", "seat-c"})
        self.begin(self.a, "seat-a", "a2")
        record = self.round()["timeout"]
        self.assertEqual(record["timeout_source"], "observed")
        self.assertEqual(int(record["timeout_seconds"]), max(1, 2 * max(samples.values())))
        self.assertEqual(record["sample_rounds"], "1")

    def test_budget_uses_slowest_clean_turn_from_comparable_roster(self):
        policy = {
            "profile": "same",
            "cold_start_seconds": 7200,
            "min_clean_per_seat": 2,
            "multiplier": 2,
        }
        seats = ["a", "b", "c"]

        def sample(rnd, profile, roster, samples):
            return {"round": rnd, "profile": profile, "seats": roster, "samples": samples}

        first = [sample(1, "same", seats, {"a": 360, "b": 540, "c": 1620})]
        self.assertEqual(timeout_budget(policy, seats, first)["timeout_seconds"], 7200)
        history = first + [
            sample(2, "same", seats, {"a": 90, "b": 1600, "c": 2409}),
            sample(3, "same", seats, {"a": 40, "b": 20}),
            sample(4, "other", seats, {"a": 9900}),
            sample(5, "same", ["a", "b"], {"a": 6700}),
        ]
        result = timeout_budget(policy, seats, history)
        self.assertEqual(result["timeout_seconds"], 4818)
        self.assertEqual(result["sample_rounds"], "1,2,3")


if __name__ == "__main__":
    unittest.main(verbosity=2)
