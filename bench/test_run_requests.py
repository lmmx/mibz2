"""bench/run_requests.py: declarative run requests on lightweight refs, reconciled into the
existing ready tags (claim declarative-ready-signal). Hermetic: a scratch bare origin for the
refs and tags, and a fake GitHub API for pull requests, reviews and checks. Nothing is
dispatched, nothing runs and no network is used.

    python3 bench/test_run_requests.py

Frozen before the implementation (stop_test of frontier/claims/declarative-ready-signal.toml).
"""

import datetime as dt
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run_requests as rr  # noqa: E402

# the module's own git calls (publish, withdraw) need an identity on a bare CI runner
for _k, _v in (
    ("GIT_AUTHOR_NAME", "t"),
    ("GIT_AUTHOR_EMAIL", "t@t"),
    ("GIT_COMMITTER_NAME", "t"),
    ("GIT_COMMITTER_EMAIL", "t@t"),
):
    os.environ.setdefault(_k, _v)

NOW = dt.datetime(2026, 11, 27, 9, 0, tzinfo=dt.timezone.utc)
RECIPE = "bench-demo"
BRANCH = "bench/demo"
CLAIM = "demo-queue"
SESSION = "abcdef123456"


def git(cwd, *args, input=None):
    env = dict(
        os.environ,
        GIT_AUTHOR_NAME="t",
        GIT_AUTHOR_EMAIL="t@t",
        GIT_COMMITTER_NAME="t",
        GIT_COMMITTER_EMAIL="t@t",
        GIT_CONFIG_GLOBAL="/dev/null",
        GIT_CONFIG_SYSTEM="/dev/null",
    )
    return subprocess.run(
        ["git", *args], cwd=cwd, env=env, check=True, capture_output=True, text=True, input=input
    ).stdout.strip()


class FakeAPI:
    """The GitHub API the reconciler reads, as plain data; a missing entry is an API error."""

    def __init__(self):
        self.prs, self.reviews, self.checks, self.statuses, self.suites = {}, {}, {}, {}, {}
        self.down = False

    def get(self, path):
        if self.down:
            raise rr.Unavailable(f"api down: {path}")
        parts = path.split("?")[0].strip("/").split("/")
        # repos/o/r/pulls/N[/reviews], repos/o/r/commits/S/{check-runs,check-suites,status}
        if parts[3] == "pulls" and len(parts) == 5:
            table, key = self.prs, int(parts[4])
        elif parts[3] == "pulls" and parts[5] == "reviews":
            table, key = self.reviews, int(parts[4])
        elif parts[5] == "check-runs":
            table, key = self.checks, parts[4]
        elif parts[5] == "check-suites":
            table, key = self.suites, parts[4]
        elif parts[5] == "status":
            table, key = self.statuses, parts[4]
        else:
            raise AssertionError(path)
        if key not in table:
            raise rr.Unavailable(f"404 {path}")
        return table[key]


def green():
    """A head that is green as CLAUDE.md defines it: one finished Actions suite whose runs
    passed or were skipped, the required checks among them, and pre-commit.ci's status."""
    suite = {"id": 1}
    runs = [
        ("rust", "success"),
        ("bench", "skipped"),
        ("check-commit", "success"),
        ("no-ai-attribution", "success"),
    ]
    return (
        {
            "total_count": len(runs),
            "check_runs": [
                {"name": n, "status": "completed", "conclusion": c, "check_suite": suite}
                for n, c in runs
            ],
        },
        {
            "total_count": 1,
            "check_suites": [
                {
                    "id": 1,
                    "status": "completed",
                    "conclusion": "success",
                    "app": {"slug": "github-actions"},
                }
            ],
        },
        {
            "state": "success",
            "total_count": 1,
            "statuses": [{"context": "pre-commit.ci - pr", "state": "success"}],
        },
    )


class Fixture(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.origin = self.tmp / "origin.git"
        git(self.tmp, "init", "-q", "--bare", "-b", "master", str(self.origin))
        self.work = self.tmp / "work"
        git(self.tmp, "clone", "-q", str(self.origin), str(self.work))
        w = self.work
        (w / "bench").mkdir()
        (w / "frontier" / "claims").mkdir(parents=True)
        (w / "bench" / "workstation-queue.txt").write_text(
            f"# repo: o/r\n# channel: 1\n{RECIPE:<28} {BRANCH:<24} the demo recipe\n"
        )
        self.write_claim()
        git(w, "add", "-A")
        git(w, "commit", "-qm", "master")
        git(w, "push", "-q", "origin", "master")
        git(w, "checkout", "-qb", BRANCH)
        (w / "recipe.txt").write_text("candidate\n")
        git(w, "add", "-A")
        git(w, "commit", "-qm", "candidate")
        self.sha = git(w, "rev-parse", "HEAD")
        git(w, "push", "-q", "origin", BRANCH)
        git(w, "checkout", "-q", "master")
        self.set_lease()
        self.api = FakeAPI()
        self.api.prs[7] = {
            "state": "open",
            "draft": False,
            "merged": False,
            "base": {"ref": "master"},
            "head": {"sha": self.sha, "ref": BRANCH, "repo": {"full_name": "o/r"}},
        }
        self.api.reviews[7] = [
            {
                "id": 99,
                "commit_id": self.sha,
                "state": "COMMENTED",
                "body": "Independent recipe review passed.",
            }
        ]
        self.make_green(self.sha)

    def make_green(self, sha):
        self.api.checks[sha], self.api.suites[sha], self.api.statuses[sha] = green()

    def write_claim(self, **over):
        fields = {
            "id": CLAIM,
            "status": "open",
            "mechanisms": ["workstation-queue"],
            "owned_paths": ["bench/workstation-queue.txt"],
            "stop_test": f"Queue {RECIPE} once, and bench-other too.",
        }
        fields.update(over)
        lines = [f"{k} = {json.dumps(v)}" for k, v in fields.items()]
        (self.work / "frontier" / "claims" / f"{CLAIM}.toml").write_text("\n".join(lines) + "\n")

    def set_lease(
        self, session=SESSION, expires="2026-11-27T12:00:00+00:00", released=False, claim=CLAIM
    ):
        lease = (
            f'id = "{claim}"\nholder = "x"\nsession = "{session}"\n'
            f'claimed_at = "2026-11-27T06:00:00+00:00"\nexpires = "{expires}"\n'
            f'owned_paths = ["bench/workstation-queue.txt"]\nreleased = {str(released).lower()}\n'
        )
        blob = git(self.work, "hash-object", "-w", "--stdin", input=lease)
        tree = git(self.work, "mktree", input=f"100644 blob {blob}\tlease.toml\n")
        commit = git(self.work, "commit-tree", tree, "-m", "lease")
        git(self.work, "push", "-qf", "origin", f"{commit}:refs/heads/hold/{claim}")

    def world(self):
        return rr.World(remote=str(self.origin), repo="o/r", api=self.api, cwd=self.work)

    def publish(self, **over):
        fields = dict(
            recipe=RECIPE,
            sha=self.sha,
            branch=BRANCH,
            claim=CLAIM,
            session=SESSION,
            pr=7,
            review=99,
        )
        fields.update(over)
        return rr.publish(remote=str(self.origin), cwd=self.work, now=NOW, **fields)

    def reconcile(self):
        return rr.reconcile(self.world(), now=NOW, apply=True)

    def tag(self, name):
        out = git(
            self.work, "ls-remote", str(self.origin), f"refs/tags/{name}", f"refs/tags/{name}^{{}}"
        )
        lines = dict(reversed(line.split("\t")) for line in out.splitlines())
        return lines.get(f"refs/tags/{name}^{{}}") or lines.get(f"refs/tags/{name}")


class Activation(Fixture):
    def test_eligible_request_becomes_the_ready_tag_with_a_receipt(self):
        ref = self.publish()
        self.assertTrue(ref.startswith(f"refs/heads/run-request/{RECIPE}/"))
        report = self.reconcile()
        self.assertEqual([d.outcome for d in report], ["activated"], report)
        self.assertEqual(self.tag(f"ready/{RECIPE}"), self.sha)
        self.assertEqual(self.tag(f"run-receipt/{RECIPE}/{self.sha}"), self.sha)

    def test_reconcile_is_idempotent(self):
        self.publish()
        self.reconcile()
        report = self.reconcile()
        self.assertEqual([d.outcome for d in report], ["done"], report)

    def test_dry_run_changes_nothing(self):
        self.publish()
        report = rr.reconcile(self.world(), now=NOW, apply=False)
        self.assertEqual([d.outcome for d in report], ["eligible"])
        self.assertIsNone(self.tag(f"ready/{RECIPE}"))

    def test_concurrent_publication_of_two_recipes_is_batched(self):
        other = "bench-other"
        q = self.work / "bench" / "workstation-queue.txt"
        q.write_text(q.read_text() + f"{other:<28} {BRANCH:<24} another\n")
        git(self.work, "commit", "-qam", "q")
        git(self.work, "push", "-q", "origin", "master")
        a = self.publish()
        b = self.publish(recipe=other)
        self.assertNotEqual(a, b)
        report = self.reconcile()
        self.assertEqual(sorted(d.outcome for d in report), ["activated", "activated"], report)
        self.assertEqual(self.tag(f"ready/{other}"), self.sha)

    def test_two_requests_for_the_same_run_activate_once(self):
        self.publish()
        self.publish()
        outcomes = sorted(d.outcome for d in self.reconcile())
        self.assertEqual(outcomes, ["activated", "done"], outcomes)


class Refusal(Fixture):
    def refused(self, needle):
        before = self.tag(f"ready/{RECIPE}")
        report = self.reconcile()
        self.assertEqual(len(report), 1, report)
        self.assertEqual(report[0].outcome, "refused", report)
        self.assertIn(needle, report[0].reason)
        self.assertEqual(self.tag(f"ready/{RECIPE}"), before)  # refused: nothing moved

    def test_hold_tag_takes_precedence(self):
        git(self.work, "push", "-q", "origin", f"{self.sha}:refs/tags/hold/{RECIPE}")
        self.publish()
        self.refused("hold")

    def test_no_queue_entry(self):
        self.publish(recipe="bench-unlisted")
        self.refused("queue")

    def test_branch_mismatch_with_queue(self):
        self.publish(branch="bench/elsewhere")
        self.refused("queue")

    def test_commit_not_on_branch(self):
        # a commit on origin but not on the branch (master's commit is the branch's ancestor)
        tree = git(self.work, "rev-parse", "master^{tree}")
        stray = git(self.work, "commit-tree", tree, "-m", "stray")
        git(self.work, "push", "-q", "origin", f"{stray}:refs/heads/elsewhere")
        self.api.prs[7]["head"]["sha"] = stray
        self.publish(sha=stray)
        self.refused("not on")

    def test_moved_pr_head(self):
        self.api.prs[7]["head"]["sha"] = "f" * 40
        self.publish()
        self.refused("head")

    def test_stale_review(self):
        self.api.reviews[7][0]["commit_id"] = "e" * 40
        self.publish()
        self.refused("review")

    def test_changes_requested_at_head(self):
        self.api.reviews[7].append(
            {"id": 100, "commit_id": self.sha, "state": "CHANGES_REQUESTED", "body": "no"}
        )
        self.publish()
        self.refused("changes")

    def test_failed_check(self):
        self.api.checks[self.sha]["check_runs"][0]["conclusion"] = "failure"
        self.publish()
        self.refused("check")

    def test_pending_check(self):
        self.api.checks[self.sha]["check_runs"][0].update(status="in_progress", conclusion=None)
        self.publish()
        self.refused("check")

    def test_no_checks_at_all(self):
        self.api.checks[self.sha] = {"total_count": 0, "check_runs": []}
        self.publish()
        self.refused("check")

    def test_status_error_holds_like_a_red_check(self):
        self.api.statuses[self.sha] = {"state": "error", "total_count": 1}
        self.publish()
        self.refused("status")

    def test_macos_real_failure_holds(self):
        self.api.checks[self.sha]["check_runs"].append(
            {"name": "wheel (macos-14)", "status": "completed", "conclusion": "failure"}
        )
        self.publish()
        self.refused("check")

    def test_macos_waiting_for_a_runner_does_not_hold(self):
        self.api.checks[self.sha]["check_runs"].append(
            {
                "name": "wheel (macos-14)",
                "status": "queued",
                "conclusion": None,
                "check_suite": {"id": 2},
            }
        )
        self.api.suites[self.sha]["check_suites"].append(
            {"id": 2, "status": "in_progress", "app": {"slug": "github-actions"}}
        )
        self.publish()
        self.assertEqual([d.outcome for d in self.reconcile()], ["activated"])

    def test_macos_started_holds(self):
        self.api.checks[self.sha]["check_runs"].append(
            {"name": "macos (macos-15)", "status": "in_progress", "conclusion": None}
        )
        self.publish()
        self.refused("check")

    def test_macos_timed_out_holds(self):
        self.api.checks[self.sha]["check_runs"].append(
            {"name": "macos (macos-15)", "status": "completed", "conclusion": "timed_out"}
        )
        self.publish()
        self.refused("check")

    def test_cancelled_duplicate_of_a_passed_job_does_not_hold(self):
        self.api.checks[self.sha]["check_runs"].append(
            {"name": "bench", "status": "completed", "conclusion": "cancelled"}
        )
        self.publish()
        self.assertEqual([d.outcome for d in self.reconcile()], ["activated"])

    def test_cancelled_twin_in_another_workflow_does_not_hold(self):
        # as on #1104: `mirror` cancelled in one workflow run, skipped in another
        self.api.checks[self.sha]["check_runs"].append(
            {
                "name": "bench",
                "status": "completed",
                "conclusion": "cancelled",
                "check_suite": {"id": 9},
            }
        )
        self.publish()
        self.assertEqual([d.outcome for d in self.reconcile()], ["activated"])

    def test_cancelled_job_without_a_passed_twin_holds(self):
        self.api.checks[self.sha]["check_runs"].append(
            {"name": "miri", "status": "completed", "conclusion": "cancelled"}
        )
        self.publish()
        self.refused("check")

    def test_required_check_absent_holds(self):
        runs = self.api.checks[self.sha]["check_runs"]
        runs[:] = [r for r in runs if r["name"] != "no-ai-attribution"]
        self.api.checks[self.sha]["total_count"] = len(runs)
        self.publish()
        self.refused("required")

    def test_required_status_absent_holds(self):
        self.api.statuses[self.sha] = {"state": "pending", "total_count": 0, "statuses": []}
        self.publish()
        self.refused("pre-commit.ci")

    def test_workflow_not_finished_holds(self):
        self.api.suites[self.sha]["check_suites"].append(
            {"id": 3, "status": "queued", "app": {"slug": "github-actions"}}
        )
        self.publish()
        self.refused("workflow")

    def test_malformed_lease_refuses_without_stopping_the_batch(self):
        blob = git(self.work, "hash-object", "-w", "--stdin", input="not [[ toml")
        tree = git(self.work, "mktree", input=f"100644 blob {blob}\tlease.toml\n")
        commit = git(self.work, "commit-tree", tree, "-m", "bad lease")
        git(self.work, "push", "-qf", "origin", f"{commit}:refs/heads/hold/{CLAIM}")
        self.publish()
        self.refused("lease")

    def test_claim_not_naming_the_recipe(self):
        self.write_claim(stop_test="Queue bench-demo-two only.")
        git(self.work, "commit", "-qam", "c")
        git(self.work, "push", "-q", "origin", "master")
        self.publish()
        self.refused("does not name")

    def test_claim_with_unknown_status(self):
        self.write_claim(status="paused")
        git(self.work, "commit", "-qam", "c")
        git(self.work, "push", "-q", "origin", "master")
        self.publish()
        self.refused("claim")

    def test_fork_pr_with_the_same_branch_name(self):
        self.api.prs[7]["head"]["repo"]["full_name"] = "someone/fork"
        self.publish()
        self.refused("head")

    def test_closed_unmerged_pr(self):
        self.api.prs[7]["state"] = "closed"
        self.publish()
        self.refused("closed")

    def test_boolean_version_is_refused(self):
        with self.assertRaises(rr.Refused):
            rr.parse(
                rr.render(dict(version=True, action="hold", recipe=RECIPE, created=NOW.isoformat()))
            )

    def test_api_unavailable_fails_closed(self):
        self.api.down = True
        self.publish()
        self.refused("unavailable")

    def test_lease_session_mismatch(self):
        self.publish(session="000000000000")
        self.refused("lease")

    def test_lease_expired(self):
        self.set_lease(expires="2026-11-27T08:00:00+00:00")
        self.publish()
        self.refused("lease")

    def test_lease_released(self):
        self.set_lease(released=True)
        self.publish()
        self.refused("lease")

    def test_claim_without_queue_mechanism(self):
        self.write_claim(mechanisms=["other"], owned_paths=["src/"])
        git(self.work, "commit", "-qam", "c")
        git(self.work, "push", "-q", "origin", "master")
        self.publish()
        self.refused("claim")

    def test_claim_needing_louis(self):
        self.write_claim(needs_louis="a decision")
        git(self.work, "commit", "-qam", "c")
        git(self.work, "push", "-q", "origin", "master")
        self.publish()
        self.refused("claim")

    def test_ready_already_elsewhere_without_supersedes(self):
        other = git(self.work, "rev-parse", "master")
        git(self.work, "push", "-q", "origin", f"{other}:refs/tags/ready/{RECIPE}")
        self.publish()
        self.refused("ready/")
        self.assertEqual(self.tag(f"ready/{RECIPE}"), other)

    def test_expired_request(self):
        rr.publish(
            remote=str(self.origin),
            cwd=self.work,
            now=NOW - dt.timedelta(hours=73),
            recipe=RECIPE,
            sha=self.sha,
            branch=BRANCH,
            claim=CLAIM,
            session=SESSION,
            pr=7,
            review=99,
        )
        self.refused("expired")


class Investigation(Fixture):
    """An investigation lease requests its own registered cooperative experiment (LIFECYCLE.md
    section 3); every ordinary check still applies."""

    INV = "demo-prog--paired"

    def setUp(self):
        super().setUp()
        w = self.work
        (w / "frontier" / "claims" / "demo-prog.toml").write_text(
            'id = "demo-prog"\nstatus = "open"\nprogramme = true\n'
        )
        git(w, "add", "-A")
        git(w, "commit", "-qm", "programme")
        git(w, "push", "-q", "origin", "master")
        self.set_lease(claim=self.INV)

    def with_plan(self, **over):
        plan = json.loads((HERE / "cooperative/plans/coop-policy-paired.json").read_text())
        plan.update(investigation=self.INV, roles={"candidate": "c" * 40},
                    investigation_budget_seconds=3600)
        plan.update(over)
        plan = {k: v for k, v in plan.items() if v is not None}
        w = self.work
        git(w, "checkout", "-q", BRANCH)
        (w / "bench" / "cooperative").mkdir(exist_ok=True)
        (w / "bench" / "cooperative" / f"{RECIPE}.json").write_text(json.dumps(plan))
        git(w, "add", "-A")
        git(w, "commit", "-qm", "register")
        self.sha = git(w, "rev-parse", "HEAD")
        git(w, "push", "-q", "origin", BRANCH)
        git(w, "checkout", "-q", "master")
        self.api.prs[7]["head"]["sha"] = self.sha
        self.api.reviews[7][0]["commit_id"] = self.sha
        self.make_green(self.sha)

    def spend(self, seconds, ceiling=3000, raw_batch=None, raw_started=None):
        """A cooperative attempt of the investigation with `seconds` of archived batch effort."""
        w = self.work
        attempt = f"receipts/{RECIPE}/20261126T100000Z-{'d' * 12}"
        started = {"recipe": RECIPE, "pin": "d" * 40, "cooperative": True,
                   "investigation": self.INV, "registration": "r", "batches": 4,
                   "started_at": "2026-11-26T10:00:00Z", "investigation_budget_seconds": ceiling}
        batch = {"index": 0, "registration": "r", "completeness": "partial",
                 "effort_seconds": seconds}
        files = (("started.json", raw_started or json.dumps(started)),
                 ("batch-0000.json", raw_batch or json.dumps(batch)))
        tree = git(w, "mktree", input="".join(
            f"100644 blob {git(w, 'hash-object', '-w', '--stdin', input=text)}\t{name}\n"
            for name, text in files
        ))
        for part in reversed(attempt.split("/")):
            tree = git(w, "mktree", input=f"040000 tree {tree}\t{part}\n")
        commit = git(w, "commit-tree", tree, "-m", "receipts")
        git(w, "push", "-qf", "origin", f"{commit}:refs/heads/evidence")

    def outcome(self):
        """The decision on the latest request (an earlier refused one may still be listed)."""
        return [d for d in self.reconcile() if d.ref == self.ref][0]

    def publish(self, **over):
        self.ref = super().publish(**over)
        return self.ref

    def test_investigation_requests_its_own_registered_plan(self):
        self.with_plan()
        self.publish(claim=self.INV)
        d = self.outcome()
        self.assertEqual(d.outcome, "activated", d.reason)
        self.assertEqual(self.tag(f"ready/{RECIPE}"), self.sha)

    def test_plan_of_another_investigation_is_refused(self):
        self.with_plan(investigation="demo-prog--other")
        self.publish(claim=self.INV)
        self.assertIn("registers", self.outcome().reason)
        self.assertIsNone(self.tag(f"ready/{RECIPE}"))

    def test_missing_or_inadmissible_plan_is_refused(self):
        self.publish(claim=self.INV)
        self.assertIn("no bench/cooperative", self.outcome().reason)
        self.with_plan(purpose="adoption-qualification")
        self.publish(claim=self.INV)
        self.assertIn("stays atomic", self.outcome().reason)

    def test_exhausted_investigation_budget_is_refused(self):
        self.with_plan(investigation_budget_seconds=3000)
        self.spend(1000)  # 1000 + 2400 > 3000
        self.publish(claim=self.INV)
        self.assertIn("does not fit", self.outcome().reason)
        self.spend(500)  # 500 + 2400 <= 3000
        self.assertEqual(self.outcome().outcome, "activated")

    def test_non_finite_missing_or_raised_ceiling_is_refused(self):
        for bad in (float("nan"), float("inf"), 1e308):
            self.with_plan(investigation_budget_seconds=bad)
            self.publish(claim=self.INV)
            self.assertIn("registration refused", self.outcome().reason)
        self.with_plan(investigation_budget_seconds=None)
        self.publish(claim=self.INV)
        self.assertIn("needs its plan's investigation_budget_seconds", self.outcome().reason)
        self.spend(100, ceiling=3000)  # the first attempt recorded the ceiling
        self.with_plan(investigation_budget_seconds=9000)
        self.publish(claim=self.INV)
        self.assertIn("recorded by its first attempt", self.outcome().reason)
        self.with_plan(investigation_budget_seconds=3000)
        self.publish(claim=self.INV)
        self.assertEqual(self.outcome().outcome, "activated")

    def test_unreadable_or_negative_spend_refuses(self):
        self.with_plan(investigation_budget_seconds=3000)
        cases = (
            dict(seconds=-5000),
            dict(seconds=float("nan")),
            dict(seconds=0, raw_batch="{not json"),
            dict(seconds="lots"),
            dict(seconds=0, raw_started="[]"),
        )
        for case in cases:
            self.spend(**case)
            self.publish(claim=self.INV)
            d = self.outcome()
            self.assertEqual(d.outcome, "refused", case)
            self.assertIsNone(self.tag(f"ready/{RECIPE}"), case)

    def test_open_flag_on_the_programme_holds_its_investigations(self):
        flags = self.work / "frontier" / "flags"
        flags.mkdir(parents=True, exist_ok=True)
        (flags / "2026-12-03-prog.md").write_text("flags: demo-prog\ninvariant: t\nby: a\nstatus: open\n")
        git(self.work, "add", "-A")
        git(self.work, "commit", "-qm", "flag the programme")
        git(self.work, "push", "-q", "origin", "master")
        self.with_plan()
        self.publish(claim=self.INV)
        self.assertIn("open flag 2026-12-03-prog.md", self.outcome().reason)

    def test_investigation_of_a_non_programme_is_refused(self):
        (self.work / "frontier" / "claims" / "demo-prog.toml").write_text(
            'id = "demo-prog"\nstatus = "open"\n'
        )
        git(self.work, "commit", "-qam", "not a programme")
        git(self.work, "push", "-q", "origin", "master")
        self.with_plan()
        self.publish(claim=self.INV)
        self.assertIn("not a programme", self.outcome().reason)

    def test_investigation_lease_of_another_session_is_refused(self):
        self.with_plan()
        self.set_lease(claim=self.INV, session="feedface0000")
        self.publish(claim=self.INV)
        self.assertIn("no live lease", self.outcome().reason)


class ExactHeadEquivalence(Fixture):
    """frontier/tools/ci_checks.py: the repository's own all-files pre-commit check at the
    exact head stands in for pre-commit.ci, and for nothing else (#2426)."""

    def equivalent(self, head=None):
        runs = self.api.checks[self.sha]
        runs["check_runs"].append({
            "id": 50, "name": "pre-commit (all files)", "head_sha": head or self.sha,
            "app": {"slug": "github-actions"}, "status": "completed", "conclusion": "success",
            "check_suite": {"id": 1},
        })
        runs["total_count"] = len(runs["check_runs"])

    def outcome(self):
        return [d for d in self.reconcile() if d.recipe == RECIPE][0]

    def test_equivalent_precommit_replaces_an_absent_external_status(self):
        self.api.statuses[self.sha] = {"state": "pending", "total_count": 0, "statuses": []}
        self.equivalent()
        self.publish()
        self.assertEqual(self.outcome().outcome, "activated")

    def test_equivalent_precommit_replaces_a_failed_external_status(self):
        self.api.statuses[self.sha] = {"state": "failure", "total_count": 1, "statuses": [
            {"context": "pre-commit.ci - pr", "state": "failure"}]}
        self.equivalent()
        self.publish()
        self.assertEqual(self.outcome().outcome, "activated")

    def test_other_failed_status_still_refuses(self):
        self.api.statuses[self.sha] = {"state": "failure", "total_count": 2, "statuses": [
            {"context": "pre-commit.ci - pr", "state": "failure"},
            {"context": "other", "state": "error"}]}
        self.equivalent()
        self.publish()
        self.assertIn("commit status is failure", self.outcome().reason)

    def test_equivalence_at_another_head_does_not_count(self):
        self.api.statuses[self.sha] = {"state": "pending", "total_count": 0, "statuses": []}
        self.equivalent(head="e" * 40)
        self.publish()
        self.assertIn("pre-commit.ci", self.outcome().reason)


class Malformed(Fixture):
    def raw_request(self, text, recipe=RECIPE, name="0123456789ab"):
        blob = git(self.work, "hash-object", "-w", "--stdin", input=text)
        tree = git(self.work, "mktree", input=f"100644 blob {blob}\trequest.toml\n")
        commit = git(self.work, "commit-tree", tree, "-m", "request")
        git(self.work, "push", "-q", "origin", f"{commit}:refs/heads/run-request/{recipe}/{name}")

    def test_malformed_requests_are_refused_not_crashing(self):
        good = rr.render(
            dict(
                version=1,
                action="ready",
                recipe=RECIPE,
                sha=self.sha,
                branch=BRANCH,
                claim=CLAIM,
                session=SESSION,
                pr=7,
                review=99,
                created=NOW.isoformat(),
            )
        )
        cases = {
            "aaaaaaaaaaa1": "not toml [[[",
            "aaaaaaaaaaa2": good.replace(self.sha, self.sha[:12]),
            "aaaaaaaaaaa3": good.replace(f'"{BRANCH}"', '"bench/demo; rm -rf /"'),
            "aaaaaaaaaaa4": good.replace('action = "ready"', 'action = "clear"'),
            "aaaaaaaaaaa5": good + 'extra = "field"\n',
            "aaaaaaaaaaa6": "x" * 5000,
        }
        for name, text in cases.items():
            self.raw_request(text, name=name)
        self.raw_request(good, recipe="bench-other", name="aaaaaaaaaaa7")  # ref/file mismatch
        report = self.reconcile()
        self.assertEqual(len(report), 7, report)
        self.assertTrue(all(d.outcome == "refused" for d in report), report)
        self.assertIsNone(self.tag(f"ready/{RECIPE}"))

    def test_bad_ref_names_are_ignored(self):
        good = rr.render(
            dict(
                version=1,
                action="ready",
                recipe=RECIPE,
                sha=self.sha,
                branch=BRANCH,
                claim=CLAIM,
                session=SESSION,
                pr=7,
                review=99,
                created=NOW.isoformat(),
            )
        )
        self.raw_request(good, recipe="Bad_Recipe", name="0123456789ab")
        self.raw_request(good, name="short")
        self.assertEqual(self.reconcile(), [])


class Replay(Fixture):
    def test_cleared_run_is_not_reactivated_by_the_old_request(self):
        self.publish()
        self.reconcile()
        git(self.work, "push", "-q", "origin", "--delete", f"refs/tags/ready/{RECIPE}")
        report = self.reconcile()
        self.assertEqual([d.outcome for d in report], ["done"], report)
        self.assertIsNone(self.tag(f"ready/{RECIPE}"))

    def test_new_request_for_a_received_run_is_done_not_rerun(self):
        self.publish()
        self.reconcile()
        git(self.work, "push", "-q", "origin", "--delete", f"refs/tags/ready/{RECIPE}")
        self.publish()
        self.assertEqual(sorted(d.outcome for d in self.reconcile()), ["done", "done"])
        self.assertIsNone(self.tag(f"ready/{RECIPE}"))

    def test_withdrawn_request_is_not_activated(self):
        ref = self.publish()
        rr.withdraw(remote=str(self.origin), cwd=self.work, ref=ref, now=NOW)
        self.assertEqual([d.outcome for d in self.reconcile()], ["withdrawn"])
        self.assertIsNone(self.tag(f"ready/{RECIPE}"))

    def test_supersedes_moves_ready_from_a_received_run(self):
        old = git(self.work, "rev-parse", "master")
        git(self.work, "push", "-q", "origin", f"{old}:refs/tags/ready/{RECIPE}")
        self.publish(supersedes=old)
        self.assertEqual([d.outcome for d in self.reconcile()], ["activated"])
        self.assertEqual(self.tag(f"ready/{RECIPE}"), self.sha)

    def test_an_older_request_does_not_revive_a_cleared_run(self):
        old = self.publish(note="older, for the same recipe")
        git(self.work, "checkout", "-q", BRANCH)
        (self.work / "recipe.txt").write_text("candidate 2\n")
        git(self.work, "commit", "-qam", "candidate 2")
        sha2 = git(self.work, "rev-parse", "HEAD")
        git(self.work, "push", "-q", "origin", BRANCH)
        git(self.work, "checkout", "-q", "master")
        self.make_green(sha2)
        self.api.prs[7]["head"]["sha"] = sha2
        self.api.reviews[7].append(
            {
                "id": 101,
                "commit_id": sha2,
                "state": "COMMENTED",
                "body": "Reviewed at the new head.",
            }
        )
        later = NOW + dt.timedelta(minutes=5)
        rr.publish(
            remote=str(self.origin),
            cwd=self.work,
            now=later,
            recipe=RECIPE,
            sha=sha2,
            branch=BRANCH,
            claim=CLAIM,
            session=SESSION,
            pr=7,
            review=101,
        )
        report = {d.ref: d for d in rr.reconcile(self.world(), now=later, apply=True)}
        self.assertEqual(report[old].outcome, "refused")  # the PR's head had moved on
        self.assertEqual(self.tag(f"ready/{RECIPE}"), sha2)
        git(self.work, "push", "-q", "origin", "--delete", f"refs/tags/ready/{RECIPE}")
        self.api.prs[7]["head"]["sha"] = self.sha  # even were the old head eligible again
        report = {d.ref: d for d in rr.reconcile(self.world(), now=later, apply=True)}
        self.assertEqual(report[old].outcome, "refused", report[old])
        self.assertIn("published before", report[old].reason)
        self.assertIsNone(self.tag(f"ready/{RECIPE}"))

    def test_supersedes_must_match_the_current_tag(self):
        git(
            self.work,
            "push",
            "-q",
            "origin",
            f"{git(self.work, 'rev-parse', 'master')}:refs/tags/ready/{RECIPE}",
        )
        self.publish(supersedes="d" * 40)
        report = self.reconcile()
        self.assertEqual(report[0].outcome, "refused")
        self.assertIn("supersedes", report[0].reason)


class Hold(Fixture):
    def test_hold_request_sets_hold_without_review_or_ci(self):
        self.api.down = True  # a hold needs no API: it only ever stops work
        rr.publish(remote=str(self.origin), cwd=self.work, now=NOW, action="hold", recipe=RECIPE)
        self.assertEqual([d.outcome for d in self.reconcile()], ["activated"])
        self.assertIsNotNone(self.tag(f"hold/{RECIPE}"))

    def test_a_cleared_hold_is_not_reapplied(self):
        rr.publish(remote=str(self.origin), cwd=self.work, now=NOW, action="hold", recipe=RECIPE)
        self.reconcile()
        git(self.work, "push", "-q", "origin", "--delete", f"refs/tags/hold/{RECIPE}")
        self.assertEqual([d.outcome for d in self.reconcile()], ["done"])
        self.assertIsNone(self.tag(f"hold/{RECIPE}"))

    def test_a_hold_in_the_same_pass_as_a_ready_request_wins(self):
        self.publish()  # the ready request, published first
        rr.publish(
            remote=str(self.origin),
            cwd=self.work,
            now=NOW + dt.timedelta(minutes=5),
            action="hold",
            recipe=RECIPE,
        )
        report = rr.reconcile(self.world(), now=NOW + dt.timedelta(minutes=10), apply=True)
        self.assertIsNotNone(self.tag(f"hold/{RECIPE}"))
        self.assertIsNone(self.tag(f"ready/{RECIPE}"))
        self.assertEqual(sorted(d.outcome for d in report), ["activated", "refused"])

    def test_a_ready_receipt_does_not_retire_a_later_pass_hold(self):
        self.publish()
        self.reconcile()  # ready activated, receipt written at NOW
        early = NOW - dt.timedelta(minutes=1)  # a hold published before that receipt
        rr.publish(remote=str(self.origin), cwd=self.work, now=early, action="hold", recipe=RECIPE)
        self.reconcile()
        self.assertIsNotNone(self.tag(f"hold/{RECIPE}"))

    def test_hold_request_for_unqueued_recipe_is_refused(self):
        rr.publish(
            remote=str(self.origin), cwd=self.work, now=NOW, action="hold", recipe="bench-unlisted"
        )
        self.assertEqual([d.outcome for d in self.reconcile()], ["refused"])


class SecurityHardening(Fixture):
    """Regression tests for the 4 security/protocol defects reproduced against #1104 (01181d78)."""

    def _commit_flag(self, filename, body):
        flags_dir = self.work / "frontier" / "flags"
        flags_dir.mkdir(parents=True, exist_ok=True)
        (flags_dir / filename).write_text(body)
        git(self.work, "add", "frontier/flags")
        git(self.work, "commit", "-qm", f"flag {filename}")
        git(self.work, "push", "-q", "origin", "master")

    def test_directory_request_toml_refused_without_halting_other_requests(self):
        """A directory named request.toml/ must be refused individually, never crashing the batch."""
        good_ref = self.publish()
        blob = git(self.work, "hash-object", "-w", "--stdin", input="x\n")
        sub = git(self.work, "mktree", input=f"100644 blob {blob}\tinner\n")
        root = git(self.work, "mktree", input=f"040000 tree {sub}\trequest.toml\n")
        commit = git(self.work, "commit-tree", root, "-m", "dir request")
        bad_ref = f"refs/heads/run-request/{RECIPE}/deadbeefcafe"
        git(self.work, "push", "-q", "origin", f"{commit}:{bad_ref}")

        report = {d.ref: d for d in self.reconcile()}
        self.assertEqual(report[bad_ref].outcome, "refused", report[bad_ref])
        self.assertEqual(report[good_ref].outcome, "activated", report[good_ref])
        self.assertEqual(self.tag(f"ready/{RECIPE}"), self.sha)

    def test_symlink_request_toml_refused_without_halting_other_requests(self):
        """A symlink (mode 120000) named request.toml must be refused without halting valid work."""
        good_ref = self.publish()
        target = git(self.work, "hash-object", "-w", "--stdin", input="other.toml")
        root = git(self.work, "mktree", input=f"120000 blob {target}\trequest.toml\n")
        commit = git(self.work, "commit-tree", root, "-m", "symlink request")
        bad_ref = f"refs/heads/run-request/{RECIPE}/cafebabedead"
        git(self.work, "push", "-q", "origin", f"{commit}:{bad_ref}")

        report = {d.ref: d for d in self.reconcile()}
        self.assertEqual(report[bad_ref].outcome, "refused", report[bad_ref])
        self.assertEqual(report[good_ref].outcome, "activated", report[good_ref])

    def test_completed_non_passing_check_suites_with_zero_runs_refused(self):
        """Completed Actions suites with startup_failure/failure/cancelled (0 runs) fail closed."""
        for bad_conclusion in (
            "startup_failure",
            "failure",
            "timed_out",
            "action_required",
            "cancelled",
            None,
        ):
            with self.subTest(conclusion=bad_conclusion):
                self.setUp()
                self.api.suites[self.sha]["check_suites"].append(
                    {
                        "id": 99,
                        "status": "completed",
                        "conclusion": bad_conclusion,
                        "app": {"slug": "github-actions"},
                    }
                )
                self.publish()
                report = self.reconcile()
                self.assertEqual(report[0].outcome, "refused", report)
                self.assertIn("completed with", report[0].reason)
                self.assertIsNone(self.tag(f"ready/{RECIPE}"))

    def test_completed_cancelled_suite_with_passed_twins_allowed(self):
        """A cancelled suite whose runs all have passed twins still activates cleanly."""
        self.api.suites[self.sha]["check_suites"].append(
            {
                "id": 9,
                "status": "completed",
                "conclusion": "cancelled",
                "app": {"slug": "github-actions"},
            }
        )
        self.api.checks[self.sha]["check_runs"].append(
            {
                "name": "bench",
                "status": "completed",
                "conclusion": "cancelled",
                "check_suite": {"id": 9},
            }
        )
        self.api.checks[self.sha]["total_count"] += 1
        self.publish()
        self.assertEqual([d.outcome for d in self.reconcile()], ["activated"])

    def test_required_check_skipped_and_neutral_refused(self):
        """Required checks (check-commit, no-ai-attribution) must succeed, not skip or neutral."""
        for req_name, bad_concl in (
            ("no-ai-attribution", "skipped"),
            ("check-commit", "neutral"),
            ("no-ai-attribution", "neutral"),
        ):
            with self.subTest(check=req_name, conclusion=bad_concl):
                self.setUp()
                for r in self.api.checks[self.sha]["check_runs"]:
                    if r["name"] == req_name:
                        r["conclusion"] = bad_concl
                self.publish()
                report = self.reconcile()
                self.assertEqual(report[0].outcome, "refused", report)
                self.assertIn("required", report[0].reason)
                self.assertIsNone(self.tag(f"ready/{RECIPE}"))

    def test_required_check_cancelled_duplicate_with_success_twin_allowed(self):
        """A superseded cancelled duplicate of a required check is allowed if a success twin exists."""
        self.api.checks[self.sha]["check_runs"].append(
            {
                "name": "no-ai-attribution",
                "status": "completed",
                "conclusion": "cancelled",
                "check_suite": {"id": 8},
            }
        )
        self.api.checks[self.sha]["total_count"] += 1
        self.publish()
        self.assertEqual([d.outcome for d in self.reconcile()], ["activated"])

    def test_parked_lease_refused_and_integration_lease_allowed(self):
        """Parked leases (yield-review) are refused; active integration leases remain accepted."""
        for phase, expected in (("parked", "refused"), ("integration", "activated")):
            with self.subTest(phase=phase):
                self.setUp()
                lease = (
                    f'id = "{CLAIM}"\nholder = "x"\nsession = "{SESSION}"\n'
                    f'phase = "{phase}"\n'
                    f'claimed_at = "2026-11-27T06:00:00+00:00"\n'
                    f'expires = "2026-11-27T12:00:00+00:00"\n'
                    f'owned_paths = ["bench/workstation-queue.txt"]\nreleased = false\n'
                )
                blob = git(self.work, "hash-object", "-w", "--stdin", input=lease)
                tree = git(self.work, "mktree", input=f"100644 blob {blob}\tlease.toml\n")
                commit = git(self.work, "commit-tree", tree, "-m", f"lease {phase}")
                git(self.work, "push", "-qf", "origin", f"{commit}:refs/heads/hold/{CLAIM}")
                self.publish()
                report = self.reconcile()
                self.assertEqual([d.outcome for d in report], [expected], report)

    def test_open_flags_block_claim_recipe_or_owned_path_but_not_resolved_or_unrelated(self):
        """Open flags matching claim, recipe, or owned path refuse; unrelated or resolved pass."""
        blocking = [
            ("2026-11-27-claim.md", f"flags: {CLAIM}\ninvariant: test\nby: a\nstatus: open\n"),
            ("2026-11-27-recipe.md", f"flags: {RECIPE}\ninvariant: test\nby: a\nstatus: open\n"),
            (
                "2026-11-27-path.md",
                "flags: bench/workstation-queue.txt\ninvariant: test\nby: a\nstatus: open\n",
            ),
            (
                "2026-11-27-bad-status.md",
                f"flags: {CLAIM}\ninvariant: test\nby: a\nstatus: unknown\n",
            ),
        ]
        for fname, body in blocking:
            with self.subTest(blocking=fname):
                self.setUp()
                self._commit_flag(fname, body)
                self.publish()
                report = self.reconcile()
                self.assertEqual(report[0].outcome, "refused", report)
                self.assertIn("open flag", report[0].reason)
                self.assertIsNone(self.tag(f"ready/{RECIPE}"))

        # Resolved flag on claim + unrelated open flag on another claim must NOT block
        self.setUp()
        self._commit_flag(
            "2026-11-27-resolved.md",
            f"flags: {CLAIM}\ninvariant: test\nby: a\nstatus: resolved\nresolved_by: b\n",
        )
        self._commit_flag(
            "2026-11-27-unrelated.md",
            "flags: other-claim-id\ninvariant: test\nby: a\nstatus: open\n",
        )
        self.publish()
        self.assertEqual([d.outcome for d in self.reconcile()], ["activated"])

    def test_draft_pr_and_non_default_base_branch_refused(self):
        """Draft PRs, missing draft field, and PRs targeting non-default bases are refused."""
        cases = [
            ("draft_true", {"draft": True}, "draft"),
            ("draft_missing", {"draft": None}, "draft"),
            ("wrong_base", {"base": {"ref": "feature-branch"}}, "targets"),
            ("missing_base", {"base": {}}, "targets"),
        ]
        for label, patch, needle in cases:
            with self.subTest(case=label):
                self.setUp()
                for k, v in patch.items():
                    if v is None:
                        self.api.prs[7].pop(k, None)
                    else:
                        self.api.prs[7][k] = v
                self.publish()
                report = self.reconcile()
                self.assertEqual(report[0].outcome, "refused", report)
                self.assertIn(needle, report[0].reason)
                self.assertIsNone(self.tag(f"ready/{RECIPE}"))

    def test_identifiers_with_a_trailing_newline_are_refused_at_parse(self):
        """`$` matches before a final newline; every identifier must match whole, not prefix."""
        fields = dict(
            version=1,
            action="ready",
            recipe=RECIPE,
            sha=self.sha,
            branch=BRANCH,
            claim=CLAIM,
            session=SESSION,
            pr=7,
            review=99,
            created=NOW.isoformat(),
        )
        for key in ("recipe", "sha", "branch", "claim", "session"):
            with self.subTest(key=key):
                text = rr.render({**fields, key: fields[key] + "\n"})
                with self.assertRaisesRegex(rr.Refused, f"bad {key}"):
                    rr.parse(text)


class ReleaseRefGate(Fixture):
    """Claim release-ready-ref-gate: a ready tag is issued only once every release reference the
    recipe's queue row names exists on origin and peels to the commit the row expects."""

    TAG = "v9.9.9"

    def queue_row(self, args=None, refs=None):
        cols = (f"args={args} " if args else "") + (f"refs={refs} " if refs else "")
        q = self.work / "bench" / "workstation-queue.txt"
        lines = [x for x in q.read_text().splitlines() if not x.startswith(RECIPE)]
        lines.append(f"{RECIPE:<28} {BRANCH:<24} {cols} the demo recipe")
        q.write_text("\n".join(lines) + "\n")
        git(self.work, "commit", "-qam", "queue")
        git(self.work, "push", "-q", "origin", "master")

    def push_tag(self, name, commit, annotated):
        if annotated:
            git(self.work, "tag", "-f", "-a", "-m", "release", name, commit)
        else:
            git(self.work, "tag", "-f", name, commit)
        git(self.work, "push", "-qf", "origin", f"refs/tags/{name}")

    def release_row(self, expected=None):
        expected = expected or self.sha
        self.queue_row(args=self.TAG, refs=f"{self.TAG}@{expected}")

    def refused(self, needle):
        self.publish()
        report = self.reconcile()
        self.assertEqual([d.outcome for d in report], ["refused"], report)
        self.assertIn(needle, report[0].reason)
        self.assertIsNone(self.tag(f"ready/{RECIPE}"))

    def test_reference_absent_when_the_ready_tag_would_be_issued(self):
        # the observed 0.5.28 race: the tag appears seconds after the signal
        self.release_row()
        self.refused("not on origin yet")

    def test_the_same_request_passes_once_the_reference_exists(self):
        self.release_row()
        self.publish()
        self.assertEqual([d.outcome for d in self.reconcile()], ["refused"])
        self.push_tag(self.TAG, self.sha, annotated=True)
        self.assertEqual([d.outcome for d in self.reconcile()], ["activated"])
        self.assertEqual(self.tag(f"ready/{RECIPE}"), self.sha)

    def test_reference_at_another_commit(self):
        self.release_row()
        other = git(self.work, "rev-parse", "master")
        self.push_tag(self.TAG, other, annotated=False)
        self.refused("expects")

    def test_annotated_tag_is_compared_by_the_commit_it_peels_to(self):
        self.release_row()
        self.push_tag(self.TAG, self.sha, annotated=True)
        self.publish()
        self.assertEqual([d.outcome for d in self.reconcile()], ["activated"])

    def test_lightweight_tag_passes_at_the_expected_commit(self):
        self.release_row()
        self.push_tag(self.TAG, self.sha, annotated=False)
        self.publish()
        self.assertEqual([d.outcome for d in self.reconcile()], ["activated"])

    def test_pin_naming_the_tag_object_not_its_commit_is_refused(self):
        self.push_tag(self.TAG, self.sha, annotated=True)
        obj = git(self.work, "rev-parse", self.TAG)
        self.assertNotEqual(obj, self.sha)
        self.release_row(expected=obj)
        self.refused("expects")

    def test_release_reference_without_a_pin_is_refused(self):
        self.push_tag(self.TAG, self.sha, annotated=True)
        self.queue_row(args=self.TAG)
        self.refused("no refs= pin")

    def test_malformed_pin_is_refused(self):
        self.queue_row(args=self.TAG, refs=f"{self.TAG}@abc123")
        self.refused("name@<40 hex sha>")

    def test_one_bad_reference_among_several_refuses(self):
        self.push_tag(self.TAG, self.sha, annotated=True)
        self.queue_row(
            args=f"{self.TAG},py-9.9.9", refs=f"{self.TAG}@{self.sha},py-9.9.9@{self.sha}"
        )
        self.refused("py-9.9.9")

    def test_commit_args_and_rows_without_references_are_unchanged(self):
        self.queue_row(args=f"{self.sha},{self.sha}")
        self.publish()
        self.assertEqual([d.outcome for d in self.reconcile()], ["activated"])

    def test_untagged_candidate_pinned_to_itself_must_be_on_the_default_branch(self):
        self.push_tag(self.TAG, self.sha, annotated=True)
        head = git(self.work, "rev-parse", "master")
        self.queue_row(
            args=f"{head},{self.TAG}", refs=f"{head}@{head},{self.TAG}@{self.sha}"
        )
        self.publish()
        self.assertEqual([d.outcome for d in self.reconcile()], ["activated"])

    def test_candidate_not_on_the_default_branch_is_refused(self):
        self.push_tag(self.TAG, self.sha, annotated=True)
        git(self.work, "checkout", "-q", "-b", "side")
        (self.work / "side.txt").write_text("x")
        git(self.work, "add", "side.txt")
        git(self.work, "commit", "-qm", "side")
        off = git(self.work, "rev-parse", "HEAD")
        git(self.work, "push", "-q", "origin", "side")
        git(self.work, "checkout", "-q", "master")
        self.queue_row(args=f"{off},{self.TAG}", refs=f"{off}@{off},{self.TAG}@{self.sha}")
        self.refused("not on the default branch")

    def test_candidate_pin_naming_another_commit_is_refused(self):
        self.push_tag(self.TAG, self.sha, annotated=True)
        head = git(self.work, "rev-parse", "master")
        self.queue_row(args=f"{head},{self.TAG}", refs=f"{head}@{self.sha},{self.TAG}@{self.sha}")
        self.refused("names another commit")

    def test_manual_signal_path_check_refs_command(self):
        self.release_row()
        argv = ["check-refs", "--recipe", RECIPE, "--remote", str(self.origin)]
        cwd = os.getcwd()
        os.chdir(self.work)
        try:
            self.assertEqual(rr.main(argv), 1)
            self.push_tag(self.TAG, self.sha, annotated=True)
            self.assertEqual(rr.main(argv), 0)
        finally:
            os.chdir(cwd)



class Admission(Fixture):
    """A recipe with a validator is signalled only at a pin the workstation would admit."""

    ROW = f"{RECIPE:<28} {BRANCH:<24} the demo recipe\n"

    def pin(self, row=True, manifest=True, status="passed"):
        """A new branch head whose recipe has a validator; the PR, review and checks follow it."""
        w = self.work
        git(w, "checkout", "-q", BRANCH)
        (w / "Justfile").write_text(f"validate-{RECIPE}:\n    true\n")
        (w / "bench" / "ab-validation-inputs.json").write_text(
            '{"version": 1, "shared": [], "recipes": {}}'
        )
        (w / "bench" / "workstation-queue.txt").write_text(self.ROW if row else "# none\n")
        self.repin(manifest and row, status)

    def repin(self, manifest=True, status="passed"):
        """Commit the branch, and move the PR, review, checks and manifest to it."""
        w = self.work
        git(w, "add", "-A")
        git(w, "commit", "-qm", "with a validator")
        self.sha = git(w, "rev-parse", "HEAD")
        git(w, "push", "-q", "origin", BRANCH)
        git(w, "checkout", "-q", "master")
        self.api.prs[7]["head"]["sha"] = self.api.reviews[7][0]["commit_id"] = self.sha
        self.make_green(self.sha)
        self.api.checks[self.sha]["check_runs"].append(
            {"id": 5, "name": "ab-recipe-validation", "status": "completed",
             "conclusion": "success", "head_sha": self.sha, "check_suite": {"id": 1},
             "app": {"slug": "github-actions"}}
        )
        self.api.checks[self.sha]["total_count"] += 1
        if manifest:
            import ab_recipe_ci

            key = ab_recipe_ci.validation_key(w, self.sha, RECIPE)[0]
            text = json.dumps(
                {"commit": self.sha, "recipes": {RECIPE: {"status": status, "key": key}}}
            )
            blob = git(w, "hash-object", "-w", "--stdin", input=text)
            sub = git(w, "mktree", input=f"100644 blob {blob}\t{self.sha}.json\n")
            tree = git(w, "mktree", input=f"040000 tree {sub}\tmanifests\n")
            commit = git(w, "commit-tree", tree, "-m", "manifest")
            git(w, "push", "-qf", "origin", f"{commit}:refs/heads/{ab_recipe_ci.STORE}")

    def queue_row(self):
        (self.work / "bench" / "workstation-queue.txt").write_text(
            f"# repo: o/r\n{RECIPE} {BRANCH} pin={self.sha} claim={CLAIM} pr=7 review=99 demo\n"
        )
        git(self.work, "add", "-A")
        git(self.work, "commit", "-qm", "row")
        git(self.work, "push", "-q", "origin", "master")
        return rr.reconcile_rows(self.world(), NOW, apply=True)[0][1]

    def spent(self):
        return self.tag(f"ready/{RECIPE}"), self.tag(f"run-receipt/{RECIPE}/{self.sha}")

    def test_a_pin_without_its_own_row_is_refused_and_not_spent(self):
        self.pin(row=False)
        d = self.queue_row()
        self.assertEqual((d.outcome, d.gate), ("refused", "admission"))
        self.assertIn("no live row", d.reason)
        self.assertEqual(self.spent(), (None, None))

    def test_the_repaired_pin_is_signalled(self):
        self.pin()
        self.assertEqual(self.queue_row().outcome, "activated")
        self.assertEqual(self.spent(), (self.sha, self.sha))

    def refused_unspent(self, **over):
        self.pin(**over)
        d = self.queue_row()
        self.assertEqual((d.outcome, d.gate), ("refused", "admission"))
        self.assertEqual(self.spent(), (None, None))

    def test_a_pin_with_no_manifest_is_refused(self):
        self.refused_unspent(manifest=False)

    def test_a_pin_whose_validator_failed_is_refused(self):
        self.refused_unspent(status="failed")

    # arguments: only what the runner would pass counts (bench/run-queue.sh reads args= from the
    # third or fourth field, and runs rows without a pin too)

    def with_args(self, *rows, pin_args="args=red", params="colour"):
        """A pin validated for `pin_args`, and `rows` on the default branch. (row, request)."""
        self.pin(row=False, manifest=False)
        w = self.work
        git(w, "checkout", "-q", BRANCH)
        (w / "Justfile").write_text(f"validate-{RECIPE} {params}:\n    true\n")
        (w / "bench" / "workstation-queue.txt").write_text(f"{RECIPE} {BRANCH} {pin_args} demo\n")
        self.repin()
        (w / "bench" / "workstation-queue.txt").write_text(
            "# repo: o/r\n" + "".join(row.format(sha=self.sha) + "\n" for row in rows))
        git(w, "add", "-A")
        git(w, "commit", "-qm", "rows")
        git(w, "push", "-q", "origin", "master")
        [(_, row)] = rr.reconcile_rows(self.world(), NOW, apply=True)
        spent = self.spent()
        self.publish()
        request = next(d for d in self.reconcile() if d.ref.startswith("refs/"))
        return row, spent, request

    PINNED = f"{RECIPE} {BRANCH} %s claim={CLAIM} pr=7 review=99 demo"

    def refused_on_both_paths(self, needle, *rows, **pin):
        row, spent, request = self.with_args(*rows, **pin)
        self.assertEqual((row.outcome, spent), ("refused", (None, None)))
        self.assertEqual(request.outcome, "refused")
        self.assertIn(needle, request.reason)
        self.assertEqual(self.spent(), (None, None))
        return row

    def test_arguments_where_the_runner_reads_them_are_signalled(self):
        for column in ("args=red pin={sha}", "expect=20m args=red pin={sha}"):
            with self.subTest(column):
                self.setUp()
                row, spent, _ = self.with_args(self.PINNED % column)
                self.assertEqual((row.outcome, spent), ("activated", (self.sha, self.sha)))

    def test_arguments_the_runner_would_drop_are_refused(self):
        row = self.refused_on_both_paths(
            "does not read it", self.PINNED % "expect=20m pin={sha} args=red")
        self.assertEqual(row.gate, "admission")

    def test_arguments_the_runner_would_split_differently_are_refused(self):
        for args, params in (("args=-", "colour"), ("args=red,", "colour size")):
            with self.subTest(args):
                self.setUp()
                row = self.refused_on_both_paths(
                    "no validated queue row carries", self.PINNED % (args + " pin={sha}"),
                    pin_args=args, params=params)
                self.assertEqual(row.gate, "admission")

    def test_args_in_the_description_is_prose(self):
        row, spent, _ = self.with_args(
            self.PINNED % "args=red pin={sha}" + " with args=blue later")
        self.assertEqual((row.outcome, spent), ("activated", (self.sha, self.sha)))

    def test_the_gate_reads_the_queue_with_the_runners_own_commands(self):
        here = Path(__file__).resolve().parent
        queue, waiter = (here / "run-queue.sh").read_text(), (here / "await-submit.sh").read_text()
        for script, theirs, ours in (
            (queue, "grep -v '^[[:space:]]*#' <<<\"$queue\"", None),
            (queue, "awk 'NF>=2 {a = \"-\"; for (k=3; k<=4 && k<=NF; k++) "
                    "if ($k ~ /^args=./) a=substr($k,6); print $1, $2, a}'", None),
            (queue, "read -r recipe branch args ready <<<", None),
            (queue, "[[ -n $args && $args != - ]]", "[[ -n $given && $given != - ]]"),
            (waiter, 'IFS=, read -r -a args <<<"$2"', 'IFS=, read -r -a args <<<"$given"'),
            (waiter, 'exploratory_py" lane --recipe "$recipe" --queue -', None),
        ):
            self.assertIn(theirs, script)
            if "exploratory_py" not in theirs:
                self.assertIn(ours or theirs, rr.RUNNER_ENTRIES)
        got = rr.runner_read(
            "# bench-z b\n  # bench-z b\nbench-a\nbench-a b args=- x\nbench-a b args=x, y\n"
            "bench-a b args=x,,y\nbench-a b d args=x\nbench-a b d e args=x\n"
            "bench-a b args=x\u00a0pin=1 y\n  bench-a\tb\targs= args=q\n")
        self.assertEqual(got, [("bench-a", "b", a) for a in (
            [], ["x"], ["x", "", "y"], ["x"], [], ["x\u00a0pin=1"], ["q"])])

    def test_rows_in_two_lanes_or_an_unknown_one_are_refused(self):
        for lane, needle in (("exploratory", "more than one lane"), ("mistake", "unknown lane")):
            with self.subTest(lane):
                self.setUp()
                row = self.refused_on_both_paths(
                    needle, f"{RECIPE} {BRANCH} args=red lane={lane} demo",
                    self.PINNED % "args=red pin={sha}")
                self.assertEqual(row.gate, "admission")

    def test_an_exploratory_row_beside_an_unknown_lane_is_refused(self):
        row = self.refused_on_both_paths(
            "unknown lane",
            f"{RECIPE} {BRANCH} args=red expect=5m pin={{sha}} claim={CLAIM} lane=exploratory demo",
            f"{RECIPE} {BRANCH} args=red lane=mistake demo")
        self.assertEqual(row.gate, "admission")
        self.assertIn("unknown lane", row.reason)

    def test_a_request_cannot_send_an_exploratory_row_to_production(self):
        self.refused_on_both_paths(
            "lane, not production", self.PINNED % "args=red pin={sha} lane=exploratory")

    def test_a_separator_only_python_splits_on_is_refused(self):
        self.refused_on_both_paths(
            "no validated queue row carries", self.PINNED % "args=red\u00a0pin={sha}")

    def test_equal_rows_are_one_entry(self):
        row, spent, _ = self.with_args(
            self.PINNED % "args=red pin={sha}", f"{RECIPE} {BRANCH} args=red again")
        self.assertEqual((row.outcome, spent), ("activated", (self.sha, self.sha)))

    def test_a_row_without_a_pin_that_the_runner_would_run_is_counted(self):
        for rows in ((f"{RECIPE} {BRANCH} demo", self.PINNED % "args=red pin={sha}"),
                     (self.PINNED % "args=red pin={sha}", f"{RECIPE} {BRANCH} demo")):
            with self.subTest(rows):
                self.setUp()
                self.assertEqual(self.refused_on_both_paths("rows that differ", *rows).gate, "duplicate-row")

    def test_rows_with_two_validated_arguments_are_refused_on_both_paths(self):
        row = self.refused_on_both_paths(
            "rows that differ", self.PINNED % "args=red pin={sha}",
            f"{RECIPE} {BRANCH} args=blue demo",
            pin_args="args=red demo\n" + f"{RECIPE} {BRANCH} args=blue")
        self.assertEqual(row.gate, "duplicate-row")

    def test_an_explicit_request_takes_the_same_gate(self):
        self.pin(row=False)
        self.publish()
        d = self.reconcile()[0]
        self.assertEqual(d.outcome, "refused")
        self.assertIn("no live row", d.reason)
        self.assertEqual(self.spent(), (None, None))


class QueueRows(Fixture):
    """Owner direction 19 December 2026 (claim queue-row-signal): a merged queue row carrying
    pin=, claim=, pr= and review= is itself a run request, under the same gates, with no
    manual signal; a row failing a gate for over 20 minutes is recorded with that gate."""

    OTHER, OTHER_BRANCH = "bench-other", "bench/second"

    def setUp(self):
        super().setUp()
        w = self.work
        git(w, "checkout", "-qb", self.OTHER_BRANCH, "master")
        (w / "second.txt").write_text("second candidate\n")
        git(w, "add", "-A")
        git(w, "commit", "-qm", "second candidate")
        self.sha2 = git(w, "rev-parse", "HEAD")
        git(w, "push", "-q", "origin", self.OTHER_BRANCH)
        git(w, "checkout", "-q", "master")
        self.api.prs[8] = {
            "state": "closed", "draft": False, "merged": True, "base": {"ref": "master"},
            "head": {"sha": self.sha2, "ref": self.OTHER_BRANCH, "repo": {"full_name": "o/r"}},
        }
        self.api.reviews[8] = [
            {"id": 199, "commit_id": self.sha2, "state": "APPROVED", "body": "Recipe review: fit."}
        ]
        self.make_green(self.sha2)

    def row(self, recipe, branch, pin, pr, review, claim=CLAIM, extra=""):
        return (f"{recipe:<28} {branch:<24} expect=20m pin={pin} claim={claim} pr={pr} "
                f"review={review}{extra} the {recipe} run\n")

    def merge(self, *rows, minutes_ago=30):
        """Merge rows onto master as one commit made `minutes_ago` before NOW."""
        q = self.work / "bench" / "workstation-queue.txt"
        q.write_text(q.read_text() + "".join(rows))
        when = (NOW - dt.timedelta(minutes=minutes_ago)).isoformat()
        env = dict(os.environ, GIT_AUTHOR_DATE=when, GIT_COMMITTER_DATE=when,
                   GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_SYSTEM="/dev/null")
        subprocess.run(["git", "commit", "-qam", "queue rows"], cwd=self.work, env=env, check=True)
        git(self.work, "push", "-q", "origin", "master")

    def both(self, **kw):
        self.merge(self.row(RECIPE, BRANCH, self.sha, 7, 99),
                   self.row(self.OTHER, self.OTHER_BRANCH, self.sha2, 8, 199), **kw)

    def rows_report(self, apply=True):
        return [d for d in rr.reconcile(self.world(), now=NOW, apply=apply)
                if d.ref.startswith("queue-row:")]

    def ready_tags(self):
        out = git(self.work, "ls-remote", str(self.origin), "refs/tags/ready/*")
        return {line.split("\t")[1][len("refs/tags/ready/"):]: line.split("\t")[0]
                for line in out.splitlines()}

    def watch(self, apply=True):
        world = self.world()
        rr.reconcile(world, now=NOW, apply=apply)
        entries, note = rr.record_watch(world, world.row_decisions, NOW, apply=apply)
        return entries, note

    def brief(self):
        git(self.work, "fetch", "-q", "origin", "+refs/heads/master:refs/remotes/origin/master")
        return rr.watch_lines(self.work, remote=str(self.origin), now=NOW)

    # requirement 4: two eligible rows, no manual signal, each exactly one ready tag at its pin
    def test_two_eligible_rows_each_get_exactly_one_ready_tag_at_their_pins(self):
        self.both()
        report = self.rows_report()
        self.assertEqual([d.outcome for d in report], ["activated", "activated"], report)
        self.assertEqual(self.ready_tags(), {RECIPE: self.sha, self.OTHER: self.sha2})
        self.assertEqual(self.tag(f"run-receipt/{RECIPE}/{self.sha}"), self.sha)
        self.assertEqual(self.tag(f"run-receipt/{self.OTHER}/{self.sha2}"), self.sha2)
        again = self.rows_report()  # idempotent: no second tag, no move
        self.assertEqual([d.outcome for d in again], ["done", "done"], again)
        self.assertEqual(self.ready_tags(), {RECIPE: self.sha, self.OTHER: self.sha2})
        self.assertEqual(self.brief(), [])

    def test_a_cleared_row_signal_is_not_reissued_and_says_why(self):
        self.both()
        self.rows_report()
        git(self.work, "push", "-q", "origin", f":refs/tags/ready/{RECIPE}")
        report = self.rows_report()
        self.assertEqual((report[0].outcome, report[0].gate), ("refused", "receipt"), report)
        self.assertNotIn(RECIPE, self.ready_tags())
        self.watch()
        self.assertIn("gate receipt:", " ".join(self.brief()))

    def test_a_hand_signalled_row_gets_its_tombstone(self):
        self.both()
        git(self.work, "push", "-q", "origin", f"{self.sha}:refs/tags/ready/{RECIPE}")
        report = self.rows_report()
        self.assertEqual(report[0].outcome, "done", report)
        self.assertEqual(self.tag(f"run-receipt/{RECIPE}/{self.sha}"), self.sha)
        git(self.work, "push", "-q", "origin", f":refs/tags/ready/{RECIPE}")
        self.assertEqual(self.rows_report()[0].gate, "receipt")
        self.assertNotIn(RECIPE, self.ready_tags())

    def test_an_explicit_request_and_its_row_signal_once(self):
        self.both()
        self.publish()
        report = rr.reconcile(self.world(), now=NOW, apply=True)
        self.assertEqual([d.outcome for d in report if d.ref.startswith("refs/")], ["activated"])
        self.assertEqual([d.outcome for d in report if d.ref.startswith("queue-row:")],
                         ["done", "activated"])
        self.assertEqual(self.ready_tags(), {RECIPE: self.sha, self.OTHER: self.sha2})

    def test_a_row_without_a_pin_is_not_a_request(self):
        report = self.rows_report()  # the fixture's own row has no pin=
        self.assertEqual(report, [])
        self.assertEqual(self.ready_tags(), {})

    # requirement 4: a failing gate gets no tag and shows in the brief with the right gate
    def test_failing_gate_gets_no_tag_and_shows_in_the_brief_with_that_gate(self):
        self.api.checks[self.sha2]["check_runs"][0]["conclusion"] = "failure"
        self.both()
        report = self.rows_report(apply=False)
        self.assertEqual([(d.outcome, d.gate) for d in report],
                         [("eligible", ""), ("refused", "ci")], report)
        entries, note = self.watch()
        self.assertEqual(note, "")
        self.assertEqual([(e["recipe"], e["gate"]) for e in entries], [(self.OTHER, "ci")])
        self.assertEqual(self.ready_tags(), {RECIPE: self.sha})
        lines = self.brief()
        self.assertEqual(len(lines), 1, lines)
        self.assertIn(f"BLOCKED {self.OTHER} at {self.sha2[:12]}", lines[0])
        self.assertIn("gate ci:", lines[0])
        self.assertIn("fix: wait for or fix CI", lines[0])

    def test_each_gate_is_named(self):
        cases = {
            "hold": lambda: git(self.work, "push", "-q", "origin",
                                f"{self.sha2}:refs/tags/hold/{self.OTHER}"),
            "lease": lambda: self.set_lease(released=True),
            "review": lambda: self.api.reviews[8].append(
                {"id": 200, "commit_id": self.sha2, "state": "CHANGES_REQUESTED", "body": "no"}),
            "pr": lambda: self.api.prs[8]["head"].update(sha="f" * 40),
            "ready-moved": lambda: git(self.work, "push", "-q", "origin",
                                       f"{self.sha}:refs/tags/ready/{self.OTHER}"),
        }
        for gate, breakit in cases.items():
            with self.subTest(gate=gate):
                self.setUp()  # a fresh origin per gate
                breakit()
                self.both()
                self.watch()
                report = self.rows_report()
                second = report[1]
                self.assertEqual((second.outcome, second.gate), ("refused", gate), second)
                self.assertNotEqual(self.ready_tags().get(self.OTHER), self.sha2)
                self.assertIn(f"gate {gate}:", " ".join(self.brief()))

    # the claim-to-recipe gates of a request apply to a row too (review 6425657977, finding 1)
    def test_a_queue_claim_that_does_not_name_the_recipe_is_refused(self):
        self.write_claim(stop_test="Queue something else entirely.")
        git(self.work, "commit", "-qam", "claim")
        git(self.work, "push", "-q", "origin", "master")
        self.both()
        report = self.rows_report()
        self.assertEqual([(d.outcome, d.gate) for d in report], [("refused", "claim")] * 2, report)
        self.assertEqual(self.ready_tags(), {})

    def test_a_claim_that_is_not_a_queue_claim_is_refused(self):
        self.write_claim(mechanisms=[], owned_paths=["src/x.rs"])
        git(self.work, "commit", "-qam", "claim")
        git(self.work, "push", "-q", "origin", "master")
        self.both()
        report = self.rows_report()
        self.assertEqual([(d.outcome, d.gate) for d in report], [("refused", "claim")] * 2, report)
        self.assertEqual(self.ready_tags(), {})
        self.watch()
        self.assertIn("gate claim:", " ".join(self.brief()))

    def test_an_investigation_needs_its_programme_and_registered_plan(self):
        inv = f"{CLAIM}--side"
        self.set_lease(claim=inv)
        self.merge(self.row(self.OTHER, self.OTHER_BRANCH, self.sha2, 8, 199, claim=inv))
        d = self.rows_report()[0]  # demo-queue is not a programme, and no plan at the pin
        self.assertEqual((d.outcome, d.gate), ("refused", "registration"), d)
        self.write_claim(programme=True)
        git(self.work, "commit", "-qam", "programme")
        git(self.work, "push", "-q", "origin", "master")
        d = self.rows_report()[0]
        self.assertEqual((d.outcome, d.gate), ("refused", "registration"), d)
        self.assertIn("no bench/cooperative", d.reason)
        self.assertEqual(self.ready_tags(), {})

    def test_a_malformed_plan_is_a_registration_gate_not_unavailable(self):
        inv = f"{CLAIM}--side"
        self.write_claim(programme=True)
        git(self.work, "commit", "-qam", "programme")
        git(self.work, "push", "-q", "origin", "master")
        self.set_lease(claim=inv)
        w = self.work
        git(w, "checkout", "-q", self.OTHER_BRANCH)
        (w / "bench" / "cooperative").mkdir(parents=True, exist_ok=True)
        (w / "bench" / "cooperative" / f"{self.OTHER}.json").write_text("{not json")
        git(w, "add", "-A")
        git(w, "commit", "-qm", "bad plan")
        bad = git(w, "rev-parse", "HEAD")
        git(w, "push", "-q", "origin", self.OTHER_BRANCH)
        git(w, "checkout", "-q", "master")
        self.api.prs[8]["head"]["sha"] = bad
        self.api.reviews[8][0]["commit_id"] = bad
        self.make_green(bad)
        self.merge(self.row(self.OTHER, self.OTHER_BRANCH, bad, 8, 199, claim=inv))
        d = self.rows_report()[0]
        self.assertEqual((d.outcome, d.gate), ("refused", "registration"), d)

    def test_a_young_refusal_shows_its_recorded_gate_once_old(self):
        self.api.checks[self.sha2]["check_runs"][0]["conclusion"] = "failure"
        self.both(minutes_ago=10)
        self.watch()  # recorded while young: in rows, not yet in blocked
        later = NOW + dt.timedelta(minutes=15)
        git(self.work, "fetch", "-q", "origin", "+refs/heads/master:refs/remotes/origin/master")
        lines = rr.watch_lines(self.work, remote=str(self.origin), now=later)
        self.assertEqual(len(lines), 1, lines)
        self.assertIn("gate ci;", lines[0])

    def test_pin_not_on_the_rows_branch(self):
        self.merge(self.row(self.OTHER, BRANCH, self.sha2, 8, 199))
        d = self.rows_report()[0]
        self.assertEqual((d.outcome, d.gate), ("refused", "branch"), d)

    def test_a_young_failing_row_is_not_yet_a_blocker(self):
        self.api.checks[self.sha2]["check_runs"][0]["conclusion"] = "failure"
        self.both(minutes_ago=10)
        entries, _ = self.watch()
        self.assertEqual(entries, [])
        self.assertEqual(self.brief(), [])

    def test_a_row_missing_request_columns_is_named_by_the_brief(self):
        self.merge(f"{self.OTHER:<28} {self.OTHER_BRANCH:<24} expect=5m pin={self.sha2} "
                   "a hand-written row with no review named\n")
        d = self.rows_report()[0]
        self.assertEqual((d.outcome, d.gate), ("refused", "row-fields"), d)
        self.assertIn("gate row-fields", self.brief()[0])

    def test_hand_written_and_queue_rows_shapes_without_columns_are_read(self):
        hand = rr.parse_row(f"{self.OTHER} {self.OTHER_BRANCH} pin={self.sha2} V6 run "
                            f"(claim {CLAIM}, #8 at {self.sha2[:8]}, review 199): rule frozen")
        self.assertEqual((hand.claim, hand.pr, hand.review, hand.missing), (CLAIM, 8, 199, ""))
        tool = rr.parse_row(f"{self.OTHER} {self.OTHER_BRANCH} expect=7m pin={self.sha2} "
                            "prog--slug (#8, review 199)")
        self.assertEqual((tool.claim, tool.pr, tool.review), ("prog--slug", 8, 199))
        wrong_prefix = rr.parse_row(f"{self.OTHER} b pin={self.sha2} "
                                    f"(claim {CLAIM}, #8 at {'0' * 8}, review 199)")
        self.assertTrue(wrong_prefix.missing)
        for bad in (f"r b pin={self.sha2} claim={CLAIM} pr=8 desc",  # partial columns
                    f"r b pin={self.sha2} pin={self.sha2} claim=c pr=1 review=2",
                    f"r b pin={self.sha2[:12]} claim=c pr=1 review=2",
                    f"r b pin={self.sha2} claim=C! pr=1 review=2",
                    f"r b pin={self.sha2} claim=c pr=0 review=2"):
            self.assertTrue(rr.parse_row(bad).missing, bad)
        self.assertIsNone(rr.parse_row(f"# r b pin={self.sha2} claim=c pr=1 review=2"))
        self.assertIsNone(rr.parse_row("r b expect=5m args=v0.5.1 a release row"))

    def test_a_prior_attempt_at_the_pin_is_done_not_resignalled(self):
        w = self.work
        attempt = f"receipts/{self.OTHER}/20261126T100000Z-{self.sha2[:12]}"
        blob = git(w, "hash-object", "-w", "--stdin", input=json.dumps({"pin": self.sha2}))
        tree = git(w, "mktree", input=f"100644 blob {blob}\tstarted.json\n")
        for part in reversed(attempt.split("/")):
            tree = git(w, "mktree", input=f"040000 tree {tree}\t{part}\n")
        git(w, "push", "-qf", "origin", f"{git(w, 'commit-tree', tree, '-m', 'r')}:refs/heads/evidence")
        self.both()
        report = self.rows_report()
        self.assertEqual([d.outcome for d in report], ["activated", "done"], report)
        self.assertNotIn(self.OTHER, self.ready_tags())

    def test_the_watch_record_is_appended_only_when_decisions_change(self):
        self.api.checks[self.sha2]["check_runs"][0]["conclusion"] = "failure"
        self.both()
        self.watch()
        tip = git(self.work, "ls-remote", str(self.origin), rr.WATCH_REF).split()[0]
        self.watch()
        self.assertEqual(git(self.work, "ls-remote", str(self.origin), rr.WATCH_REF).split()[0], tip)
        self.make_green(self.sha2)
        self.watch()
        new = git(self.work, "ls-remote", str(self.origin), rr.WATCH_REF).split()[0]
        self.assertNotEqual(new, tip)
        self.assertEqual(self.ready_tags(), {RECIPE: self.sha, self.OTHER: self.sha2})
        self.assertEqual(self.brief(), [])


class ExploratoryRows(Fixture):
    """The exploratory lane (owner sign-off, 21 December 2026): a row `lane=exploratory claim=C`
    is signalled from its pushed head with no pull request, review or CI, once the pin's diff
    leaves src/ and the Cargo files alone and the fast check's tag is on origin. The fake API has
    no pull request, review or check run for these pins, so any consult of them would refuse."""

    JUSTFILE = f"{RECIPE}:\n    echo run\n\nvalidate-{RECIPE}:\n    echo validate\n"
    # the queue-row fixtures' helpers, without their tests
    merge, rows_report, ready_tags, row = (
        QueueRows.merge, QueueRows.rows_report, QueueRows.ready_tags, QueueRows.row,
    )

    def candidate(self, name, **files):
        """A branch off master with the recipe's Justfile and these files; returns its head."""
        w = self.work
        git(w, "checkout", "-qb", name, "master")
        (w / "Justfile").write_text(self.JUSTFILE)
        for path, text in files.items():
            target = w / path.replace("__", "/")
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text)
        git(w, "add", "-A")
        git(w, "commit", "-qm", name)
        head = git(w, "rev-parse", "HEAD")
        git(w, "push", "-q", "origin", name)
        git(w, "checkout", "-q", "master")
        return head

    def xrow(self, branch, pin, claim=CLAIM, recipe=RECIPE, extra=""):
        return (f"{recipe:<28} {branch:<24} expect=20m pin={pin} claim={claim} "
                f"lane=exploratory{extra} exploratory probe\n")

    def merge_row(self, pin, branch="exp/probe", **kw):
        self.merge(self.xrow(branch, pin, **kw))
        # the queue names the recipe on this branch: the fixture's own row for it is replaced
        q = self.work / "bench" / "workstation-queue.txt"
        lines = [l for l in q.read_text().splitlines(keepends=True)
                 if not (l.startswith(f"{RECIPE} ") and "pin=" not in l)]
        q.write_text("".join(lines))
        git(self.work, "commit", "-qam", "drop the plain row", )
        git(self.work, "push", "-q", "origin", "master")

    def attest(self, pin, recipe=RECIPE, at=None):
        git(self.work, "push", "-q", "origin", f"{at or pin}:refs/tags/exploratory-ok/{recipe}/{pin}")

    def one(self, apply=True):
        report = self.rows_report(apply=apply)
        self.assertEqual(len(report), 1, report)
        return report[0]

    def setUp(self):
        super().setUp()
        self.api.prs.clear(), self.api.reviews.clear()
        self.api.checks.clear(), self.api.suites.clear(), self.api.statuses.clear()

    def test_an_admitted_attested_row_is_signalled_with_no_pr_review_or_ci(self):
        pin = self.candidate("exp/probe", **{"bench__probe.py": "print(1)\n"})
        self.merge_row(pin)
        self.attest(pin)
        d = self.one()
        self.assertEqual(d.outcome, "activated", d)
        self.assertEqual(self.ready_tags(), {RECIPE: pin})
        self.assertEqual(self.tag(f"run-receipt/{RECIPE}/{pin}"), pin)

    def test_the_production_admission_gate_is_not_applied_to_an_exploratory_row(self):
        for extra in (" note about args=blue", " args=blue note"):
            with self.subTest(extra):
                self.setUp()
                pin = self.candidate("exp/probe", **{"bench__probe.py": "print(1)\n"})
                self.merge_row(pin, extra=extra)
                self.attest(pin)
                d = self.one()
                self.assertEqual(d.outcome, "activated", d)
                self.assertEqual(self.tag(f"run-receipt/{RECIPE}/{pin}"), pin)

    def test_the_receipt_is_labelled_exploratory(self):
        pin = self.candidate("exp/probe", **{"bench__probe.py": "x\n"})
        self.merge_row(pin)
        self.attest(pin)
        self.one()
        git(self.work, "fetch", "-q", "origin", f"+refs/tags/run-receipt/{RECIPE}/{pin}:refs/tags/rr")
        body = git(self.work, "cat-file", "-p", "refs/tags/rr")
        self.assertIn('"lane": "exploratory"', body)

    def test_a_row_signals_once_and_a_cleared_tag_is_not_reissued(self):
        pin = self.candidate("exp/probe")
        self.merge_row(pin)
        self.attest(pin)
        self.assertEqual(self.one().outcome, "activated")
        self.assertEqual(self.one().outcome, "done")
        git(self.work, "push", "-q", "origin", f":refs/tags/ready/{RECIPE}")
        d = self.one()
        self.assertEqual((d.outcome, d.gate), ("refused", "receipt"), d)

    def test_without_the_fast_checks_tag_it_waits_and_says_what_to_run(self):
        pin = self.candidate("exp/probe")
        self.merge_row(pin)
        d = self.one()
        self.assertEqual((d.outcome, d.gate), ("refused", "exploratory-check"), d)
        self.assertNotIn(RECIPE, self.ready_tags())
        self.assertIn("Exploratory check", rr.FIXES["exploratory-check"])

    def test_a_tag_for_the_pin_that_names_another_commit_is_not_the_check(self):
        pin = self.candidate("exp/probe", **{"bench__a.py": "a\n"})
        other = self.candidate("exp/other", **{"bench__b.py": "b\n"})
        self.merge_row(pin)
        self.attest(pin, at=other)
        self.assertEqual(self.one().gate, "exploratory-check")

    def test_a_tag_for_another_recipe_is_not_the_check(self):
        pin = self.candidate("exp/probe")
        self.merge_row(pin)
        self.attest(pin, recipe="bench-other")
        self.assertEqual(self.one().gate, "exploratory-check")

    def test_a_diff_touching_src_or_cargo_files_is_refused_even_when_attested(self):
        for i, files in enumerate((
            {"src__lib.rs": "pub fn f() {}\n"},
            {"Cargo.toml": "[package]\n"},
            {"Cargo.lock": "# lock\n"},
            {"bench__ok.py": "fine\n", "research__lab__Cargo.toml": "[package]\n"},
        )):
            with self.subTest(files=sorted(files)):
                pin = self.candidate(f"exp/touch{i}", **files)
                self.merge_row(pin, branch=f"exp/touch{i}")
                self.attest(pin)
                d = self.one()
                self.assertEqual((d.outcome, d.gate), ("refused", "exploratory-diff"), d)
                self.assertNotIn(RECIPE, self.ready_tags())
                self.assertIn("production lane", d.reason)
                git(self.work, "checkout", "-q", "master")
                git(self.work, "reset", "-q", "--hard", "origin/master~2")
                git(self.work, "push", "-qf", "origin", "master")

    def test_a_recipe_without_a_validator_or_with_a_cooperative_plan_is_refused(self):
        w = self.work
        git(w, "checkout", "-qb", "exp/novalidator", "master")
        (w / "Justfile").write_text(f"{RECIPE}:\n    echo run\n")
        git(w, "add", "-A"), git(w, "commit", "-qm", "no validator")
        bare = git(w, "rev-parse", "HEAD")
        git(w, "push", "-q", "origin", "exp/novalidator"), git(w, "checkout", "-q", "master")
        self.merge_row(bare, branch="exp/novalidator")
        self.attest(bare)
        d = self.one()
        self.assertEqual((d.gate, "validate-" in d.reason), ("exploratory-diff", True), d)

    def test_a_cooperative_plan_at_the_pin_is_refused(self):
        pin = self.candidate("exp/coop", **{f"bench__cooperative__{RECIPE}.json": "{}\n"})
        self.merge_row(pin, branch="exp/coop")
        self.attest(pin)
        d = self.one()
        self.assertEqual(d.gate, "exploratory-diff", d)
        self.assertIn("cooperative", d.reason)

    def test_an_investigation_claim_is_refused_with_its_own_gate(self):
        pin = self.candidate("exp/probe")
        self.merge_row(pin, claim="demo-queue--probe")
        self.attest(pin)
        d = self.one()
        self.assertEqual((d.outcome, d.gate), ("refused", "exploratory-claim"), d)

    def test_the_exclusive_hold_and_claim_gates_are_unchanged(self):
        pin = self.candidate("exp/probe")
        self.merge_row(pin)
        self.attest(pin)
        self.set_lease(expires="2026-11-27T08:00:00+00:00")  # lapsed before NOW
        self.assertEqual(self.one(apply=False).gate, "lease")
        self.set_lease()
        self.write_claim(needs_louis="decide")
        git(self.work, "commit", "-qam", "claim needs louis"), git(self.work, "push", "-q", "origin", "master")
        self.assertEqual(self.one(apply=False).gate, "claim")
        self.write_claim(status="closed")
        git(self.work, "commit", "-qam", "claim closed"), git(self.work, "push", "-q", "origin", "master")
        self.assertEqual(self.one(apply=False).gate, "claim")
        self.assertNotIn(RECIPE, self.ready_tags())

    def test_a_hold_tag_and_a_moved_ready_tag_still_stop_it(self):
        pin = self.candidate("exp/probe")
        self.merge_row(pin)
        self.attest(pin)
        git(self.work, "push", "-q", "origin", f"{self.sha}:refs/tags/ready/{RECIPE}")
        self.assertEqual(self.one(apply=False).gate, "ready-moved")
        git(self.work, "push", "-q", "origin", f":refs/tags/ready/{RECIPE}")
        git(self.work, "push", "-q", "origin", f"{self.sha}:refs/tags/hold/{RECIPE}")
        self.assertEqual(self.one(apply=False).gate, "hold")

    def test_a_pin_not_on_the_rows_branch_is_refused(self):
        pin = self.candidate("exp/probe")
        self.merge_row(pin, branch="exp/other-branch")
        self.attest(pin)
        self.assertEqual(self.one().gate, "branch")

    def test_an_exploratory_row_never_carries_a_review_or_a_pull_request(self):
        pin = self.candidate("exp/probe")
        for extra in (" pr=7", " review=99", " pr=7 review=99"):
            with self.subTest(extra=extra):
                row = parse(self.xrow("exp/probe", pin, extra=extra))
                self.assertIn("never reviewed", row.missing)
                self.assertEqual(row.lane, "exploratory")

    def test_an_exploratory_row_must_name_its_claim_and_a_known_lane(self):
        pin = "a" * 40
        row = parse(f"{RECIPE} exp/probe pin={pin} lane=exploratory the run\n")
        self.assertIn("claim", row.missing)
        row = parse(f"{RECIPE} exp/probe pin={pin} claim={CLAIM} lane=express the run\n")
        self.assertIn("unknown lane", row.missing)
        row = parse(f"{RECIPE} exp/probe pin={pin} claim={CLAIM} lane=exploratory the run\n")
        self.assertIn("expect", row.missing)
        row = parse(f"{RECIPE} exp/probe pin={pin} claim={CLAIM} lane=exploratory expect=30m the run\n")
        self.assertEqual((row.missing, row.lane, row.claim, row.pr, row.review), ("", "exploratory", CLAIM, 0, 0))

    def test_a_production_row_is_still_gated_by_review_and_ci(self):
        self.api.prs[7] = {"state": "open", "draft": False, "merged": False, "base": {"ref": "master"},
                           "head": {"sha": self.sha, "ref": BRANCH, "repo": {"full_name": "o/r"}}}
        self.api.reviews[7] = [{"id": 99, "commit_id": self.sha, "state": "COMMENTED", "body": "ok"}]
        self.merge(self.row(RECIPE, BRANCH, self.sha, 7, 99))
        self.attest(self.sha)  # the exploratory tag buys a production row nothing
        d = self.one()
        self.assertEqual((d.outcome, d.gate), ("refused", "unavailable"), d)  # no CI to read: not green

    def test_the_lane_is_also_required_by_the_reconciler_for_the_tag_namespace(self):
        pin = self.candidate("exp/probe")
        self.merge_row(pin)
        self.attest(pin)
        self.assertEqual(rr.exploratory.attestation_tag(RECIPE, pin), f"exploratory-ok/{RECIPE}/{pin}")


parse = rr.parse_row


if __name__ == "__main__":
    unittest.main()
