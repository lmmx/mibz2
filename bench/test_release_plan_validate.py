#!/usr/bin/env python3
"""The queued historical release plans: validated per argument set, admitted per argument set.

Uses the 0.5.29 recovery's actual queue arguments (v0.5.29,py-0.5.28 and v0.5.29,v0.5.28),
the same `ab_recipe_ci.refusal` the workstation's waiter runs before it signals a run, and
stand-in harnesses for the two generations (bench/test_legacy_ab.py's).
"""

from pathlib import Path
import os
import subprocess
import tempfile
import unittest

import ab_recipe_ci
import legacy_ab
import release_plan_validate as rpv
import test_legacy_ab as gen

NEW_COMMIT = "13b237d20a709695efcf6a3af989b752d162aa4a"
OLD_COMMIT = "233673b9a921fdf589c1304f24b2674f936a2fc5"
QUEUE = (
    "bench-release-scaling    master    args=v0.5.29,py-0.5.28    expect=90m    "
    f"refs=v0.5.29@{NEW_COMMIT},py-0.5.28@{OLD_COMMIT}    desc\n"
    "bench-release-decode-parallel    master    args=v0.5.29,v0.5.28    expect=60m    "
    f"refs=v0.5.29@{NEW_COMMIT},v0.5.28@{OLD_COMMIT}    desc\n"
)
JUST = (
    "validate-bench-release-scaling NEW OLD:\n    echo scaling {{NEW}} {{OLD}}\n"
    "validate-bench-release-decode-parallel NEW OLD:\n    echo decode {{NEW}} {{OLD}}\n"
)
SCALING = ("bench-release-scaling", ["v0.5.29", "py-0.5.28"])
DECODE = ("bench-release-decode-parallel", ["v0.5.29", "v0.5.28"])
OK = {
    "check_runs": [
        {
            "id": 1,
            "name": "ab-recipe-validation",
            "head_sha": None,
            "status": "completed",
            "conclusion": "success",
            "app": {"slug": "github-actions"},
        }
    ]
}


class Admission(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.repo = t.name
        self.git("init", "-q")
        self.git("config", "user.name", "T")
        self.git("config", "user.email", "t@example.com")
        self.git("commit", "-qm", "legacy", "--allow-empty")
        Path(self.repo, "Justfile").write_text(JUST)
        Path(self.repo, "bench").mkdir()
        Path(self.repo, "bench/workstation-queue.txt").write_text(QUEUE)
        self.git("add", ".")
        self.git("commit", "-qm", "plans")
        self.pin = self.git("rev-parse", "HEAD")

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.repo, text=True).strip()

    def refusal(self, recipe, args, checks=True):
        runs = {"check_runs": [dict(OK["check_runs"][0], head_sha=self.pin)] if checks else []}
        return ab_recipe_ci.refusal(self.repo, self.pin, recipe, args, lambda: runs)

    def test_the_queued_argument_sets_are_admitted_on_a_green_check(self):
        for recipe, args in (SCALING, DECODE):
            self.assertIsNone(self.refusal(recipe, args), recipe)

    def test_a_missing_or_failed_check_still_refuses_them(self):
        for recipe, args in (SCALING, DECODE):
            self.assertIn("must succeed", self.refusal(recipe, args, checks=False))

    def test_arguments_no_queue_row_carries_are_refused(self):
        for args in (
            ["v0.5.30", "v0.5.29"],
            ["v0.5.29"],
            ["py-0.5.28", "v0.5.29"],
            [],
            ["v0.5.29", "py-0.5.28", "extra"],
        ):
            self.assertIn("no validated queue row", self.refusal(SCALING[0], args), args)
        # another recipe's row never admits this recipe's arguments
        self.assertIn("no validated queue row", self.refusal(DECODE[0], SCALING[1]))

    def test_a_plain_validator_still_refuses_queue_arguments(self):
        Path(self.repo, "Justfile").write_text("validate-bench-plain:\n    echo dry\n")
        self.git("commit", "-qam", "plain")
        self.pin = self.git("rev-parse", "HEAD")
        self.assertIn("outside the validated default plan", self.refusal("bench-plain", ["a"]))

    def test_a_pin_without_the_validator_is_still_refused_when_the_plan_changed(self):
        # the failure that idled the workstation: the recipe runs `ab run --arms` and differs
        # from the legacy definition, yet declares no validator
        legacy = self.git("rev-parse", "HEAD~1")
        Path(self.repo, "Justfile").write_text(
            'bench-release-scaling NEW="" OLD="":\n    "$AB" run runs.jsonl --arms "$ARMS"\n'
        )
        self.git("commit", "-qam", "recipe without validator")
        self.pin = self.git("rev-parse", "HEAD")
        Path(self.repo, "bench/ab_recipe_ci.py").parent.mkdir(exist_ok=True)
        Path(self.repo, "bench/ab_recipe_ci.py").write_text("")
        self.git("add", ".")
        self.git("commit", "-qm", "reader")
        self.pin = self.git("rev-parse", "HEAD")
        from unittest import mock

        with mock.patch.object(ab_recipe_ci, "LEGACY_RECIPES", legacy):
            self.assertIn("needs validate-bench-release-scaling", self.refusal(*SCALING))

    def test_queue_arguments_are_read_from_the_pin(self):
        self.assertEqual(
            ab_recipe_ci.queue_args(self.repo, self.pin, "bench-release-scaling"),
            [["v0.5.29", "py-0.5.28"]],
        )
        self.assertEqual(
            ab_recipe_ci.parameterised(self.repo, self.pin),
            {"bench-release-scaling": 2, "bench-release-decode-parallel": 2},
        )


class SignalAncestry(unittest.TestCase):
    """A squash-merged queue PR: its head carries the rows and passed CI, its merge commit has the
    same tree on another history. The runner takes only a pin on the branch, so only the merge
    commit may be signalled (the 0.5.32-campaign x4 signal at the PR head idled the workstation)."""

    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        root = Path(t.name)
        self.sh("init", "-q", "--bare", "-b", "master", str(root / "origin.git"), cwd=root)
        self.repo = root / "clone"
        self.sh("clone", "-q", str(root / "origin.git"), str(self.repo), cwd=root)
        for k, v in (("user.name", "T"), ("user.email", "t@example.com")):
            self.sh("config", k, v)
        (self.repo / "bench").mkdir()
        (self.repo / "bench/workstation-queue.txt").write_text("# queue\n")
        self.sh("add", ".")
        self.sh("commit", "-qm", "base")
        self.sh("push", "-q", "origin", "HEAD:master")
        self.sh("checkout", "-qb", "queue-pr")
        (self.repo / "bench/workstation-queue.txt").write_text(QUEUE)
        self.sh("commit", "-qam", "queue rows")
        self.pr_head = self.sh("rev-parse", "HEAD")
        # the squash merge: the PR's tree as one new commit on master; the head is not in master
        self.sh("checkout", "-q", "master")
        self.sh("checkout", "-q", self.pr_head, "--", "bench/workstation-queue.txt")
        self.sh("commit", "-qm", "queue rows (#1)")
        self.merge = self.sh("rev-parse", "HEAD")
        self.sh("push", "-q", "origin", "master")
        self.sh("fetch", "-q", "origin")

    def sh(self, *args, cwd=None):
        return subprocess.check_output(["git", *args], cwd=cwd or self.repo, text=True).strip()

    def test_the_trees_match_but_only_the_merge_commit_is_on_the_branch(self):
        self.assertEqual(
            self.sh("rev-parse", f"{self.pr_head}^{{tree}}"),
            self.sh("rev-parse", f"{self.merge}^{{tree}}"),
        )
        self.assertNotEqual(self.pr_head, self.merge)

    def test_a_squash_merged_pr_head_is_refused_and_its_merge_commit_admitted(self):
        for recipe in (SCALING[0], DECODE[0]):
            why = ab_recipe_ci.ancestry_refusal(
                self.repo, self.pr_head, recipe, queue_at="origin/master"
            )
            self.assertIn("is not on master", why)
            self.assertIn("squash-merged", why)
            self.assertIn(self.merge[:12], why)  # the branch head to signal instead
            self.assertIsNone(
                ab_recipe_ci.ancestry_refusal(
                    self.repo, self.merge, recipe, queue_at="origin/master"
                )
            )

    def test_an_untagged_candidate_is_resolved_by_its_own_commit_only_on_master(self):
        # a release candidate named by its full commit (0.5.32 candidate against 0.5.31)
        self.assertEqual(rpv.resolve(self.repo, self.merge), self.merge)
        with self.assertRaisesRegex(rpv.Refused, "is not on master"):
            rpv.resolve(self.repo, self.pr_head)

    def test_a_shallow_checkout_needs_only_the_candidate_commit(self):
        # the CI validation job clones at depth 2: ancestry is unanswerable there and is enforced
        # by the ready gate at full depth, so the validator accepts a present commit
        shallow = Path(tempfile.mkdtemp())
        self.addCleanup(lambda: __import__("shutil").rmtree(shallow, ignore_errors=True))
        self.sh(
            "clone",
            "-q",
            "--depth=1",
            f"file://{self.repo.parent / 'origin.git'}",
            str(shallow / "c"),
            cwd=shallow,
        )
        self.assertEqual(rpv.resolve(shallow / "c", self.merge), self.merge)

    def test_the_signal_command_refuses_the_head_before_the_tag_moves(self):
        env = {**os.environ, "GH": "false"}
        done = subprocess.run(
            [
                "python3",
                str(Path(__file__).with_name("ab_recipe_ci.py")),
                "signal",
                self.pr_head,
                SCALING[0],
                "o/r",
            ],
            cwd=self.repo,
            env=env,
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("is not on master", done.stderr)


class SignalAfterUnrelatedPushes(unittest.TestCase):
    """A History signal waits for ab-recipe-validation on the exact queue-row commit. Unrelated
    pushes after it must not restart the wait (the pin stays signallable on its own green check),
    and nothing borrows a later commit's check. A changed or removed row blocks the old pin, for a
    recipe with a validator (scaling) and one without (in-memory, which none validates)."""

    ROWS = (
        "bench-release-scaling    master    args=v0.5.33,py-0.5.32    expect=90m    desc\n"
        "bench-release-in-memory    master    args=v0.5.33    expect=40m    desc\n"
    )
    JUST = "validate-bench-release-scaling NEW OLD:\n    echo scaling {{NEW}} {{OLD}}\n"
    RECIPES = ("bench-release-scaling", "bench-release-in-memory")

    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        root = Path(t.name)
        self.sh("init", "-q", "--bare", "-b", "master", str(root / "origin.git"), cwd=root)
        self.repo = root / "clone"
        self.sh("clone", "-q", str(root / "origin.git"), str(self.repo), cwd=root)
        for k, v in (("user.name", "T"), ("user.email", "t@example.com")):
            self.sh("config", k, v)
        (self.repo / "bench").mkdir()
        (self.repo / "Justfile").write_text(self.JUST)
        self.commit("base", "# queue\n")
        self.pin = self.commit("queue: the History runs", "# queue\n" + self.ROWS)

    def sh(self, *args, cwd=None):
        return subprocess.check_output(["git", *args], cwd=cwd or self.repo, text=True).strip()

    def commit(self, message, queue=None):
        if queue is None:
            (self.repo / "unrelated.txt").write_text(message)
        else:
            (self.repo / "bench/workstation-queue.txt").write_text(queue)
        self.sh("add", ".")
        self.sh("commit", "-qm", message)
        self.sh("push", "-q", "origin", "HEAD:master")
        self.sh("fetch", "-q", "origin")
        return self.sh("rev-parse", "HEAD")

    def check(self, sha, conclusion, id_):
        return dict(OK["check_runs"][0], id=id_, head_sha=sha, conclusion=conclusion)

    def verdict(self, recipe, checks):
        runs = {"total_count": len(checks), "check_runs": checks}
        return ab_recipe_ci.ancestry_refusal(
            self.repo, self.pin, recipe, queue_at="origin/master"
        ) or (
            ab_recipe_ci.signal_refusal(
                self.repo, self.pin, recipe, lambda: runs, queue_at="origin/master"
            )
        )

    def test_unrelated_pushes_leave_the_pin_signallable_on_its_own_check(self):
        for n in range(3):
            self.commit(f"unrelated {n}")
        for recipe in self.RECIPES:
            self.assertIsNone(self.verdict(recipe, [self.check(self.pin, "success", 1)]), recipe)

    def test_a_cancelled_pin_is_not_rescued_by_a_later_commits_green_check(self):
        head = self.commit("unrelated")
        checks = [self.check(self.pin, "cancelled", 1), self.check(head, "success", 2)]
        why = self.verdict("bench-release-scaling", checks)
        self.assertIn("ab-recipe-validation must succeed", why)
        self.assertIn(self.pin[:12], why)

    def test_a_changed_row_blocks_the_old_pin(self):
        self.commit("unrelated")
        self.commit(
            "queue: the next release", "# queue\n" + self.ROWS.replace("v0.5.33", "v0.5.34")
        )
        for recipe in self.RECIPES:
            why = self.verdict(recipe, [self.check(self.pin, "success", 1)])
            self.assertIn("does not carry the default branch's queue row", why, recipe)
            self.assertIn("v0.5.34", why)

    def test_a_removed_row_blocks_the_old_pin(self):
        self.commit("queue: retire the History runs", "# queue\n")
        for recipe in self.RECIPES:
            why = self.verdict(recipe, [self.check(self.pin, "success", 1)])
            self.assertIn("no queue row on the default branch any more", why, recipe)

    def test_a_pin_carrying_no_rows_keeps_its_existing_judgement(self):
        # a research branch's pin carries no queue rows: nothing new is required of it
        before = self.sh("rev-parse", f"{self.pin}~1")
        runs = {"check_runs": []}
        self.assertIsNone(
            ab_recipe_ci.signal_refusal(
                self.repo, before, "bench-release-in-memory", lambda: runs, queue_at="origin/master"
            )
        )

    def test_the_signal_command_refuses_the_old_pin_once_its_row_is_gone(self):
        self.commit("queue: retire the History runs", "# queue\n")
        env = {**os.environ, "GH": "false"}
        done = subprocess.run(
            [
                "python3",
                str(Path(__file__).with_name("ab_recipe_ci.py")),
                "signal",
                self.pin,
                "bench-release-in-memory",
                "o/r",
            ],
            cwd=self.repo,
            env=env,
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("no queue row on the default branch any more", done.stderr)


class ValidationWorkflow(unittest.TestCase):
    """ab-recipe-validation runs in a workflow of its own whose default-branch runs are grouped
    per commit, so a later push neither cancels nor replaces a pending run for an earlier one."""

    ROOT = Path(__file__).resolve().parents[1]

    def workflow(self, name):
        import yaml

        return yaml.safe_load((self.ROOT / ".github/workflows" / name).read_text())

    # The workflow's two expressions, pinned verbatim and evaluated with GitHub's `a && b || c`
    # short-circuit semantics (github.ref and github.sha are never empty).
    GROUP = (
        "${{ github.workflow }}-${{ github.event_name == 'pull_request' && github.ref || github.sha }}"
        "-${{ github.event_name == 'schedule' && 'daily' || 'commit' }}-${{ github.event.label.name }}"
    )
    CANCEL = "${{ github.event_name == 'pull_request' }}"

    def group(self, text, event, ref, sha, label=""):
        self.assertEqual(text, self.GROUP)
        return (
            f"AB recipe validation-{ref if event == 'pull_request' else sha}"
            f"-{'daily' if event == 'schedule' else 'commit'}-{label}"
        )

    def evaluate(self, text, event, ref, sha):
        self.assertEqual(text, self.CANCEL)
        return event == "pull_request"

    def test_the_job_left_test_and_keeps_its_check_name(self):
        self.assertNotIn("ab-recipe-validation", self.workflow("test.yml")["jobs"])
        flow = self.workflow("ab-recipe-validation.yml")
        job = flow["jobs"]["ab-recipe-validation"]
        self.assertNotIn("name", job)  # the check run is named by the job id
        checkout = job["steps"][0]
        self.assertEqual(
            checkout["with"]["ref"], "${{ github.event.pull_request.head.sha || github.sha }}"
        )
        self.assertIn(
            "ab_recipe_ci.py aggregate", job["steps"][-1]["run"]
        )  # the aggregate of the matrix
        on = flow[True]  # YAML 1.1 reads `on` as true
        self.assertEqual(on["push"]["branches"], ["main", "master"])
        self.assertNotIn("paths", on["push"])  # every default-branch commit gets its own check

    def test_default_branch_runs_never_share_a_group_but_pull_requests_do(self):
        conc = self.workflow("ab-recipe-validation.yml")["concurrency"]
        a = self.group(conc["group"], "push", "refs/heads/master", "a" * 40)
        b = self.group(conc["group"], "push", "refs/heads/master", "b" * 40)
        self.assertNotEqual(a, b)
        self.assertFalse(self.evaluate(conc["cancel-in-progress"], "push", "", ""))
        p = self.group(conc["group"], "pull_request", "refs/pull/1/merge", "a" * 40, "ready")
        q = self.group(conc["group"], "pull_request", "refs/pull/1/merge", "b" * 40, "ready")
        self.assertEqual(p, q)
        # adding another label must not cancel the run that `ready` asked for
        self.assertNotEqual(
            p, self.group(conc["group"], "pull_request", "refs/pull/1/merge", "a" * 40, "bug")
        )
        self.assertTrue(self.evaluate(conc["cancel-in-progress"], "pull_request", "", ""))


class WikidataX4(unittest.TestCase):
    """The Wikidata x4 form takes the same two releases and the same whole-output arm."""

    def test_x4_recipe_is_a_whole_output_release_comparison(self):
        r = "bench-release-decode-parallel-x4"
        self.assertEqual(rpv.ARMS[r], rpv.ARMS["bench-release-decode-parallel"])
        self.assertEqual(rpv.WHOLE[r], b"mibz2-whole")

    def test_guards_recipe_plans_like_x4(self):
        g = "bench-release-decode-parallel-guards"
        self.assertEqual(rpv.ARMS[g], rpv.ARMS["bench-release-decode-parallel-x4"])
        self.assertEqual(rpv.WHOLE[g], b"mibz2-whole")

    def test_x4_row_is_found_by_its_own_name_only(self):
        row = (
            f"bench-release-decode-parallel-x4    master    args=v0.5.29,v0.5.28    expect=90m    "
            f"refs=v0.5.29@{NEW_COMMIT},v0.5.28@{OLD_COMMIT}    desc\n"
        )
        self.assertEqual(
            len(list(rpv.queue_rows(QUEUE + row, "bench-release-decode-parallel-x4"))), 1
        )
        self.assertEqual(len(list(rpv.queue_rows(QUEUE + row, "bench-release-decode-parallel"))), 1)


class Validator(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.tmp = Path(t.name)
        self.queue = self.tmp / "queue.txt"
        self.queue.write_text(QUEUE)
        self.repo = self.tmp / "repo"
        self.repo.mkdir()
        run = lambda *a: subprocess.run(["git", *a], cwd=self.repo, check=True, capture_output=True)
        run("init", "-q")
        run("config", "user.name", "T")
        run("config", "user.email", "t@example.com")
        run("commit", "-qm", "x", "--allow-empty")
        self.commit = subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=self.repo, text=True
        ).strip()
        self.run_git = run

    def exes(self, new_marker=True, old_marker=False, whole=True):
        text = "mibz2-whole" if whole else ""
        new = gen.script(self.tmp, "new", gen.CURRENT, marker=new_marker)
        old = gen.script(self.tmp, "old", gen.CURRENT if old_marker else gen.USAGE, {}, old_marker)
        for exe in (new, old):
            Path(exe).write_text(Path(exe).read_text() + f"\n# {text}\n")
        return new, old

    def validate(self, recipe, args, new, old, queue=None):
        return rpv.validate(recipe, *args, queue or self.queue, self.tmp, new, old, self.repo)

    def pin(self, queue_text):
        q = self.tmp / "q2.txt"
        q.write_text(queue_text)
        return q

    def tag_all(self, commit=None):
        for t in ("v0.5.29", "py-0.5.28", "v0.5.28"):
            self.run_git("tag", "-f", t, commit or self.commit)

    def pinned_to_head(self):
        return self.pin(QUEUE.replace(NEW_COMMIT, self.commit).replace(OLD_COMMIT, self.commit))

    def test_the_exact_queued_pair_plans_through_the_legacy_driver(self):
        self.tag_all()
        new, old = self.exes()
        q = self.pinned_to_head()
        for recipe, args in (SCALING, DECODE):
            mode, driver, arms, relabel = self.validate(recipe, args, new, old, q)
            self.assertEqual((mode, driver), ("legacy", old))
            self.assertTrue(relabel.startswith(rpv.ARMS[recipe] + "@"))

    def test_a_pair_that_both_speak_the_protocol_plans_as_current(self):
        self.tag_all()
        new, old = self.exes(old_marker=True)
        self.assertEqual(
            self.validate(*DECODE[:1], DECODE[1], new, old, self.pinned_to_head())[0], "current"
        )

    def test_unqueued_or_unpinned_releases_are_refused(self):
        self.tag_all()
        new, old = self.exes()
        with self.assertRaisesRegex(rpv.Refused, "no queue row"):
            self.validate(SCALING[0], ["v0.5.30", "v0.5.29"], new, old, self.pinned_to_head())
        bare = self.pin(
            QUEUE.replace(f"refs=v0.5.29@{NEW_COMMIT},py-0.5.28@{OLD_COMMIT}", "refs=-")
        )
        with self.assertRaisesRegex(rpv.Refused, "does not pin"):
            self.validate(*SCALING[:1], SCALING[1], new, old, bare)

    def test_a_moved_tag_is_refused(self):
        self.tag_all()
        new, old = self.exes()
        with self.assertRaisesRegex(rpv.Refused, "the queue row pins"):
            self.validate(SCALING[0], SCALING[1], new, old, self.queue)

    def test_an_arm_the_pair_cannot_run_is_refused_before_any_run(self):
        self.tag_all()
        new, old = self.exes()
        q = self.pinned_to_head()
        broken = gen.script(self.tmp, "old2", gen.USAGE, {"old2": {"termination": "exit 2"}})
        with self.assertRaisesRegex(rpv.Refused, "did not decode"):
            self.validate(SCALING[0], SCALING[1], new, broken, q)

    def test_decode_parallel_needs_the_whole_output_arm_in_both(self):
        self.tag_all()
        new, old = self.exes(whole=False)
        with self.assertRaisesRegex(rpv.Refused, "no mibz2-whole"):
            self.validate(DECODE[0], DECODE[1], new, old, self.pinned_to_head())

    def test_only_the_release_recipes_are_validated(self):
        with self.assertRaisesRegex(rpv.Refused, "not a release comparison"):
            rpv.validate("bench-other", "a", "b", self.queue, self.tmp, "x", "y", self.repo)


if __name__ == "__main__":
    unittest.main()
