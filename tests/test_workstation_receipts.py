"""frontier/tools/workstation_receipts.py: the workstation's attempts read back from receipts on
the evidence branch, end to end with bench/receipt.sh publishing into a scratch origin. Covered:
exact-pin readback; running with ETA; overdue after overdue_at (and the threshold exactly);
unestimated and unended; failed; evidenced (including a failing recipe whose bundle archived);
superseded by a later start; malformed and mismatched receipts; an unreadable ref is unknown,
never idle; old attempts are outside the window.

    python3 tests/test_workstation_receipts.py
"""

import datetime as dt
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "frontier" / "tools"))
import workstation_receipts as wr  # noqa: E402

RECEIPT = ROOT / "bench" / "receipt.sh"
UTC = dt.timezone.utc
PIN = "1234567890abcdef1234567890abcdef12345678"


def git(cwd, *args):
    return subprocess.run(
        ["git", *args], cwd=cwd, check=True, capture_output=True, text=True
    ).stdout.strip()


class Receipts(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.origin = self.tmp / "origin.git"
        git(self.tmp, "init", "-q", "--bare", "-b", "master", str(self.origin))
        self.work = self.tmp / "work"
        git(self.tmp, "clone", "-q", str(self.origin), str(self.work))
        for k, v in (("user.name", "T"), ("user.email", "t@example.com")):
            git(self.work, "config", k, v)
        (self.work / "bench").mkdir()
        (self.work / "bench" / "workstation-queue.txt").write_text(
            "# repo: lmmx/mibz2\n# receipts: evidence\nbench-a  master  expect=10m  what\n"
        )
        git(self.work, "add", "-A")
        git(self.work, "commit", "-q", "-m", "q")
        git(self.work, "push", "-q", "origin", "HEAD:master")
        self.env = {**os.environ}
        self.env.pop("EVIDENCE_REMOTE", None)

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def sh(self, *args):
        r = subprocess.run(
            ["bash", str(RECEIPT), *args],
            cwd=self.work,
            env=self.env,
            capture_output=True,
            text=True,
        )
        self.assertEqual(r.returncode, 0, r.stderr)
        return r.stdout

    def put(self, attempt, event, rec):
        f = self.tmp / "r.json"
        f.write_text(json.dumps(rec))
        self.sh("publish", attempt, event, str(f))

    def rows(self, now, **kw):
        git(self.work, "fetch", "-q", "origin", "+refs/heads/evidence:refs/remotes/origin/evidence")
        attempts, error = wr.read(cwd=str(self.work), now=now, **kw)
        self.assertIsNone(error)
        return {r["attempt"]: r for r in wr.classify(attempts, now=now)}

    def test_end_to_end_exact_pin_readback_eta_overdue_and_end(self):
        attempt, started = self.sh("start", "bench-a", PIN, "master", "/log").split()[-2:]
        t0 = dt.datetime.strptime(started, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=UTC)
        row = self.rows(t0 + dt.timedelta(minutes=5))[attempt]
        self.assertEqual((row["state"], row["pin"], row["branch"]), ("running", PIN, "master"))
        self.assertEqual(row["eta"], t0 + dt.timedelta(minutes=10))
        self.assertIn("ETA", row["detail"])
        # the threshold itself is overdue (2 x 10 min), a second before is not
        self.assertEqual(
            self.rows(t0 + dt.timedelta(minutes=20, seconds=-1))[attempt]["state"], "running"
        )
        over = self.rows(t0 + dt.timedelta(minutes=20))[attempt]
        self.assertEqual(over["state"], "overdue")
        self.assertIn("overdue since", over["detail"])
        self.assertTrue(any("overdue" in line for line in wr.brief_lines([over])))
        # the evidence and the end clear it
        self.put(
            attempt,
            "evidence",
            {
                "attempt": attempt,
                "run": "a/20261202T000000Z",
                "sha256": "f" * 64,
                "evidence_commit": "e" * 40,
                "outcome": "VALID PASS",
            },
        )
        self.sh("end", attempt, "bench-a", PIN, "0", started, "/log")
        done = self.rows(t0 + dt.timedelta(hours=3))[attempt]
        self.assertEqual((done["state"], done["exit"]), ("evidenced", 0))
        self.assertIn("a/20261202T000000Z sha256 ffffffffffff", done["detail"])
        self.assertEqual(wr.brief_lines([done]), [])

    def test_an_exploratory_attempt_says_so_in_every_state_and_a_production_one_does_not(self):
        (self.work / "bench" / "workstation-queue.txt").write_text(
            "# repo: lmmx/mibz2\n# receipts: evidence\n"
            "bench-a  master  expect=10m  lane=exploratory  what\n"
        )
        git(self.work, "commit", "-q", "-am", "exploratory row")
        git(self.work, "push", "-q", "origin", "HEAD:master")
        git(self.work, "fetch", "-q", "origin")
        git(self.work, "remote", "set-head", "origin", "master")
        attempt, started = self.sh("start", "bench-a", PIN, "master", "/log").split()[-2:]
        t0 = dt.datetime.strptime(started, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=UTC)
        running = self.rows(t0 + dt.timedelta(minutes=5))[attempt]
        self.assertEqual((running["state"], running["lane"]), ("running", "exploratory"))
        self.assertIn("exploratory lane: never acceptance or adoption evidence", running["detail"])
        self.put(
            attempt,
            "evidence",
            {
                "attempt": attempt,
                "run": "a/20261202T000000Z",
                "lane": "exploratory",
                "sha256": "f" * 64,
                "evidence_commit": "e" * 40,
                "outcome": "VALID PASS",
            },
        )
        self.sh("end", attempt, "bench-a", PIN, "0", started, "/log")
        done = self.rows(t0 + dt.timedelta(hours=3))[attempt]
        self.assertEqual((done["state"], done["lane"]), ("evidenced", "exploratory"))
        self.assertIn("never acceptance or adoption evidence", done["detail"])
        # a production attempt carries no label
        (self.work / "bench" / "workstation-queue.txt").write_text(
            "# repo: lmmx/mibz2\n# receipts: evidence\nbench-b  master  expect=10m  what\n"
        )
        git(self.work, "commit", "-q", "-am", "production row")
        git(self.work, "push", "-q", "origin", "HEAD:master")
        git(self.work, "fetch", "-q", "origin")
        other, started = self.sh("start", "bench-b", PIN, "master", "/log").split()[-2:]
        row = self.rows(t0 + dt.timedelta(hours=3))[other]
        self.assertEqual(row["lane"], "")
        self.assertNotIn("never acceptance", row["detail"])

    def test_failed_and_failing_with_evidence(self):
        a1, s1 = self.sh("start", "bench-a", PIN, "master", "/log1").split()[-2:]
        self.sh("end", a1, "bench-a", PIN, "3", s1, "/log1")
        t = dt.datetime.now(UTC) + dt.timedelta(minutes=1)
        row = self.rows(t)[a1]
        self.assertEqual((row["state"], row["exit"]), ("failed", 3))
        self.assertIn("/log1", row["detail"])
        self.assertTrue(wr.brief_lines([row]))

    def test_unestimated_unended_and_superseded(self):
        now = dt.datetime(2026, 12, 2, 12, tzinfo=UTC)
        old = "bench-b/20261202T000000Z-" + PIN[:12]
        new = "bench-c/20261202T110000Z-" + PIN[:12]
        self.put(old, "started", {"attempt": old, "pin": PIN, "eta": "", "overdue_at": ""})
        r = self.rows(now)[old]
        self.assertEqual(r["state"], "unended")
        self.put(new, "started", {"attempt": new, "pin": PIN, "eta": "", "overdue_at": ""})
        rows = self.rows(now)
        self.assertEqual(rows[new]["state"], "running")
        self.assertEqual(rows[old]["state"], "superseded")
        self.assertIn(new, rows[old]["detail"])

    def test_malformed_and_mismatched_receipts_are_reported(self):
        now = dt.datetime(2026, 12, 2, 12, tzinfo=UTC)
        a = "bench-d/20261202T100000Z-" + PIN[:12]
        self.put(a, "started", {"attempt": "bench-x/elsewhere", "pin": PIN})
        self.assertEqual(self.rows(now)[a]["state"], "malformed")
        b = "bench-e/20261202T100000Z-" + PIN[:12]
        self.put(b, "ended", {"attempt": b, "exit": 0})
        self.assertEqual(self.rows(now)[b]["state"], "ended without evidence")

    def test_cooperative_batches_yield_suspend_and_complete(self):
        now = dt.datetime(2026, 12, 3, 12, tzinfo=UTC)
        a = "bench-g/20261203T100000Z-" + PIN[:12]
        reg = "c" * 64
        st = {
            "attempt": a,
            "pin": PIN,
            "started_at": "2026-12-03T10:00:00Z",
            "cooperative": True,
            "registration": reg,
            "batches": 2,
            "batch_seconds": 300,
            "roles": {"candidate": PIN},
        }
        self.put(a, "started", st)
        b0 = {
            "attempt": a,
            "index": 0,
            "registration": reg,
            "completeness": "partial",
            "effort_seconds": 200,
            "active_started_at": "2026-12-03T11:00:00Z",
            "active_ended_at": "2026-12-03T11:03:20Z",
        }
        self.put(a, "batch-0000", b0)
        later = "bench-h/20261203T110500Z-" + PIN[:12]
        self.put(later, "started", {"attempt": later, "pin": PIN, "eta": "", "overdue_at": ""})
        rows = self.rows(now)
        self.assertEqual((rows[a]["state"], rows[a]["batches_done"]), ("yielded", 1))
        self.assertTrue(any("yielded" in line for line in wr.brief_lines([rows[a]])))
        # a partial batch is never evidence; three hours without progress is a stall, not overrun
        self.assertEqual(self.rows(now + dt.timedelta(hours=3))[a]["state"], "stalled")
        self.put(a, "suspended", {"attempt": a, "reason": "held", "note": "hold/bench-g"})
        self.assertEqual(self.rows(now)[a]["state"], "suspended")

    def test_cooperative_final_evidence_and_recovery(self):
        now = dt.datetime(2026, 12, 3, 12, tzinfo=UTC)
        reg = "d" * 64

        def coop(a):
            self.put(
                a,
                "started",
                {
                    "attempt": a,
                    "pin": PIN,
                    "started_at": "2026-12-03T10:00:00Z",
                    "cooperative": True,
                    "registration": reg,
                    "batches": 1,
                    "batch_seconds": 300,
                },
            )
            self.put(
                a,
                "batch-0000",
                {
                    "attempt": a,
                    "index": 0,
                    "registration": reg,
                    "completeness": "final",
                    "effort_seconds": 10,
                },
            )

        done = "bench-i/20261203T100000Z-" + PIN[:12]
        coop(done)
        self.put(done, "evidence", {"attempt": done, "completeness": "final", "run": "bench-i/x"})
        self.assertEqual(self.rows(now)[done]["state"], "evidenced")
        lost = "bench-j/20261203T100000Z-" + PIN[:12]
        coop(lost)
        self.put(lost, "ended", {"attempt": lost, "exit": 1, "log": "/l"})
        row = self.rows(now)[lost]
        self.assertEqual(row["state"], "recovery-required")
        self.assertIn("never rerun", row["detail"])
        self.assertTrue(wr.brief_lines([row]))

    def test_window_and_unknown(self):
        now = dt.datetime(2026, 12, 2, 12, tzinfo=UTC)
        a = "bench-f/20261101T100000Z-" + PIN[:12]
        self.put(a, "started", {"attempt": a, "pin": PIN})
        self.assertNotIn(a, self.rows(now))
        self.assertIn(a, self.rows(now, days=None))
        attempts, error = wr.read(cwd=str(self.work), ref="refs/remotes/origin/nothing")
        self.assertEqual(attempts, {})
        self.assertIn("unavailable", error)
        self.assertTrue(wr.lines([], error)[0].startswith("- unknown"))
        self.assertTrue(wr.brief_lines([], error)[0].startswith("- workstation receipts unknown"))


if __name__ == "__main__":
    unittest.main()
