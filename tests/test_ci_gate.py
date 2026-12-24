"""The merge gate (.github/ci_gate.py): every way a head could pass without its checks is refused."""

import contextlib
import copy
import datetime as dt
import importlib.util
import io
import itertools
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import urllib.error
from unittest import mock

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[1]
WORKFLOWS = ROOT / ".github/workflows"


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, ROOT / path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


gate = load("ci_gate", ".github/ci_gate.py")
coord = load("coord", ".github/coordination/coord.py")
sys.path[:0] = [str(ROOT / "bench"), str(ROOT / "frontier/tools")]
import ab_recipe_ci  # noqa: E402
import run_requests  # noqa: E402

TABLE = json.loads((ROOT / gate.TABLE).read_text())
HEAD, OTHER = "a" * 40, "b" * 40
T0 = dt.datetime(2026, 12, 24, 12, tzinfo=dt.timezone.utc)
READY = "github.event.label.name == 'ready'"


def stamp(minutes):
    return (T0 + dt.timedelta(minutes=minutes)).strftime("%Y-%m-%dT%H:%M:%SZ")


def workflow(name):
    # every scalar as written: YAML 1.1 would read `on` as true and `2_28` as 228
    flow = yaml.load((WORKFLOWS / name).read_text(), Loader=yaml.BaseLoader)
    on = flow["on"]
    return flow, on if isinstance(on, dict) else dict.fromkeys([on] if isinstance(on, str) else on)


def job_names(flow):
    """{check name: job id}, the matrix expanded as GitHub names it."""
    out = {}
    for key, job in flow["jobs"].items():
        matrix = job.get("strategy", {}).get("matrix")
        if matrix is None:
            out[job.get("name", key)] = key
        elif isinstance(matrix, str) or any(isinstance(axis, str) for axis in matrix.values()):
            out[f"{key} (*)"] = key  # computed by an earlier job
        else:
            for row in itertools.product(*matrix.values()):
                values = [
                    v for part in row for v in (part.values() if isinstance(part, dict) else [part])
                ]
                out[f"{key} ({', '.join(values)})"] = key
    return out


class TableMatchesWorkflows(unittest.TestCase):
    """A job added, renamed or dropped without its row fails here, on every push."""

    # Jobs that a merge does not wait for, and why
    NOT_NEEDED = {
        "frontier.yml": {"mirror"},  # publishes from master only
        "aarch64.yml": {"bench"},  # dispatches only
        "ab-recipe-validation.yml": {
            "validate (*)"
        },  # each leg is judged by the ab-recipe-validation job
        "site.yml": {
            "deploy-branch",
            "preview",
        },  # master's; a convenience, which fails its run if it fails
        "CI.yml": {"Release", "Publish crate"},  # tags and dispatches only
    }

    def test_every_pull_request_workflow_is_listed_once(self):
        listed = [w for kind in gate.SETS for w in TABLE[kind]]
        self.assertEqual(len(listed), len(set(listed)))
        triggered = {
            p.name
            for p in WORKFLOWS.glob("*.y*ml")
            if "pull_request" in (workflow(p.name)[1] or {})
        }
        self.assertEqual(triggered, set(listed) | {gate.ADVISORY})
        for path in WORKFLOWS.glob("*.y*ml"):
            self.assertNotIn("pull_request_target", workflow(path.name)[1])

    def test_every_job_is_listed_or_excused(self):
        for kind in gate.SETS:
            for name, jobs in TABLE[kind].items():
                with self.subTest(workflow=name):
                    self.assertEqual(
                        set(job_names(workflow(name)[0])),
                        set(jobs) | self.NOT_NEEDED.get(name, set()),
                    )

    def test_light_checks_run_on_every_push_and_heavy_ones_only_when_asked(self):
        for name in TABLE["light"]:
            on = workflow(name)[1]["pull_request"] or {}
            self.assertNotIn("paths", on)
            self.assertLessEqual(
                {"opened", "synchronize", "reopened"},
                set(on.get("types", ["opened", "synchronize", "reopened"])),
            )
        for kind in ("requested", "requested_by_path"):
            for name in TABLE[kind]:
                with self.subTest(workflow=name):
                    flow, on = workflow(name)
                    types = set(on["pull_request"]["types"])
                    self.assertLessEqual(types, {"labeled", "closed"})
                    self.assertIn("labeled", types)
                    self.assertEqual("paths" in on["pull_request"], kind == "requested_by_path")
                    self.assertNotIn("paths-ignore", on["pull_request"])
                    for key, job in flow["jobs"].items():
                        if (
                            "needs" not in job
                            and job.get("if") != "github.event_name != 'pull_request'"
                        ):
                            self.assertIn(READY, job.get("if", ""), key)
                    group = flow.get("concurrency", {}).get("group", "")
                    if group:  # another label's run must not cancel the requested one
                        self.assertIn("github.event.label.name", group)

    def test_conditions_are_the_workflows_own(self):
        """`full` and `submit` rows are exactly the jobs whose `if` reads the classifier."""
        for name, jobs in TABLE["requested"].items():
            flow = workflow(name)[0]
            ids = job_names(flow)
            for job, condition in jobs.items():
                with self.subTest(workflow=name, job=job):
                    said = self.classified(flow, ids[job])
                    self.assertEqual(
                        {"always": set(), "full": {"full"}, "submit": {"full", "submit"}}[
                            condition
                        ],
                        said,
                    )

    def classified(self, flow, key):
        job = flow["jobs"][key]
        said = set(re.findall(r"outputs\.(full|submit) [!=]= '(?:true|false)'", job.get("if", "")))
        needs = job.get("needs", [])
        if not said and "always()" not in job.get("if", ""):  # skipped with what it needs
            for need in [needs] if isinstance(needs, str) else needs:
                said |= self.classified(flow, need)
        return said

    def test_path_filters_read_as_yaml_reads_them(self):
        for name in TABLE["requested_by_path"]:
            want = workflow(name)[1]["pull_request"]["paths"]
            self.assertEqual(gate.path_filters((WORKFLOWS / name).read_text()), want, name)
            for pattern in want:
                gate.glob(pattern.removeprefix("!"))
            self.assertTrue(
                gate.reaches([f".github/workflows/{name}"], want), f"{name} does not list itself"
            )

    def test_a_filter_it_cannot_read_reaches_everything(self):
        for text in (
            "on: pull_request\n",
            "on:\n  pull_request:\n    types: [labeled]\n",
            "on:\n  push:\n    paths:\n      - a\n",
            "on:\n  pull_request:\n    paths: [a, b]\n",
            "on:\n  pull_request:\n    paths:\n      - a b c\n",
            "on:\n  pull_request:\n    paths-ignore:\n      - a\n",
            "",
        ):
            self.assertEqual(gate.path_filters(text), ["**"], text)

    def test_the_preview_is_deployed_when_asked_for(self):
        # the action's `auto` ignores `labeled`: it deployed nothing, and the job waited 20 minutes for it
        step = next(
            s
            for s in workflow("site.yml")[0]["jobs"]["preview"]["steps"]
            if "pr-preview-action" in s.get("uses", "")
        )
        self.assertEqual(
            step["with"]["action"], "${{ github.event.action == 'closed' && 'remove' || 'deploy' }}"
        )

    def test_path_filter_semantics(self):
        reaches = gate.reaches
        self.assertTrue(reaches(["src/a/b.rs"], ["src/**"]))
        self.assertFalse(reaches(["src/a/b.rs"], ["src/*"]))
        self.assertFalse(reaches(["xsrc/a.rs", "src/a.rsx"], ["src/*.rs"]))
        self.assertFalse(reaches(["bench/submit.sh"], ["bench/**", "!bench/submit.sh"]))
        self.assertTrue(
            reaches(["bench/submit.sh"], ["!bench/submit.sh", "bench/**"])
        )  # order decides
        self.assertTrue(reaches(["bench/submit.sh", "bench/x"], ["bench/**", "!bench/submit.sh"]))
        self.assertFalse(reaches(["a\nsrc/b"], ["src/**"]))
        self.assertFalse(reaches(["srcx"], ["src."]))
        with self.assertRaises(ValueError):
            reaches(["ab"], ["a?"])


# ---- the judgement ------------------------------------------------------------------------------


def job_of(name, conclusion="success", **changed):
    label = next(
        (w for w in re.findall(r"[\w.-]+", name) if w.startswith("macos-")), "ubuntu-latest"
    )
    steps = [
        ("Set up job", "success"),
        ("Run actions/checkout@v6", "success"),
        ("Build and test", conclusion),
        ("Post Run actions/checkout@v6", "success"),
        ("Complete job", "success"),
    ]
    return {
        "name": name,
        "status": "completed",
        "conclusion": conclusion,
        "labels": [label],
        "runner_id": 7,
        "attempt": 1,
        "completed_at": stamp(10),
        "steps": [{"name": n, "conclusion": c} for n, c in steps],
        **changed,
    }


def without_runner(job, status="completed", conclusion="cancelled"):
    job.update(
        status=status,
        conclusion=conclusion if status == "completed" else None,
        runner_id=0,
        steps=[],
    )


def run_of(name, jobs, number, **changed):
    jobs = [job_of(j) for j in jobs]
    return {
        "id": number,
        "workflow": name,
        "event": "pull_request",
        "head_sha": HEAD,
        "status": "completed",
        "conclusion": "success",
        "created_at": stamp(1),
        "attempt": 1,
        "suite": number,
        "bases": {1: OTHER},
        "changed": [],
        "jobs": jobs,
        "history": jobs,
        **changed,
    }


def facts(paths=("src/lib.rs", "research/lean-bwt/X.lean"), full=True, submit=True, **changed):
    """A head whose every applicable check has passed."""
    filters = {
        w: gate.path_filters((WORKFLOWS / w).read_text()) for w in TABLE["requested_by_path"]
    }
    runs = []
    for kind in gate.SETS:
        for name, jobs in TABLE[kind].items():
            if kind == "requested_by_path" and not gate.reaches(paths, filters[name]):
                continue
            want = [j.replace("(*)", "(3.13)") for j in jobs]
            runs.append(
                run_of(name, want, 100 + len(runs), created_at=stamp(-5 if kind == "light" else 1))
            )
    return {
        "head": HEAD,
        "paths": list(paths),
        "scope": {"full": full, "submit": submit},
        "tables": [TABLE, copy.deepcopy(TABLE)],
        "filters": filters,
        "asked_at": T0,
        "retargeted_at": None,
        "runs": runs,
        "now": T0 + dt.timedelta(hours=1),
        "others": "none",
        "diff": None,
        "prerequisite": None,
        "macos": {
            w: gate.mac_labels((WORKFLOWS / w).read_text())
            for kind in gate.SETS
            for w in TABLE[kind]
        },
        **changed,
    }


def states(given, retired=()):
    return {r["check"]: r["state"] for r in gate.judge(given, retired)}


def passes(given, retired=()):
    return set(states(given, retired).values()) <= gate.PASSES


def validated(given):
    """Passes with no exception called on."""
    return set(states(given).values()) <= {"validated", "omitted"}


class Judgement(unittest.TestCase):
    def setUp(self):
        self.facts = facts()

    def run_(self, name):
        return next(r for r in self.facts["runs"] if r["workflow"] == name)

    def job(self, name, job):
        return next(j for j in self.run_(name)["jobs"] if j["name"] == job)

    def test_a_head_with_every_applicable_check_validated_passes(self):
        got = states(self.facts)
        self.assertTrue(passes(self.facts), got)
        self.assertEqual(got["CI.yml/macos (macos-15, aarch64)"], "validated")
        self.assertEqual(got["aarch64.yml/tests (macos-15)"], "validated")
        self.assertEqual(got["pmu.yml/*"], "omitted")

    def test_each_job_missing_skipped_unfinished_or_failed_is_refused(self):
        """Every job of every workflow, on every platform, one at a time."""
        want = {
            "missing": "never run",
            "skipped": "never run",
            "queued": "pending",
            "in_progress": "pending",
            "failure": "failed",
            "cancelled": "failed",
            "timed_out": "failed",
            "neutral": "failed",
            "action_required": "failed",
            "stale": "failed",
            "startup_failure": "failed",
            None: "failed",
        }
        for r, job in [(r, j) for r in self.facts["runs"] for j in list(r["jobs"])]:
            for how, state in want.items():
                with self.subTest(workflow=r["workflow"], job=job["name"], how=how):
                    kept = list(r["jobs"]), dict(job)
                    if how == "missing":
                        r["jobs"].remove(job)
                    elif state == "pending":
                        job.update(status=how, conclusion=None)
                    else:
                        job.update(conclusion=how)
                    listed = (
                        f"{r['workflow']}/{re.sub(r'^python [(].*', 'python (*)', job['name'])}"
                    )
                    self.assertEqual(states(self.facts)[listed], state)
                    self.assertFalse(passes(self.facts))
                    r["jobs"][:] = kept[0]
                    job.clear()
                    job.update(kept[1])
        self.assertTrue(passes(self.facts))

    def test_each_workflow_that_never_ran_is_refused(self):
        for r in list(self.facts["runs"]):
            with self.subTest(workflow=r["workflow"]):
                self.facts["runs"].remove(r)
                self.assertEqual(
                    {s for c, s in states(self.facts).items() if c.startswith(r["workflow"])},
                    {"never run"},
                )
                self.facts["runs"].append(r)

    def test_a_removed_label_withdraws_every_heavy_pass(self):
        self.facts["asked_at"] = None
        got = states(self.facts)
        self.assertEqual(got["test.yml/rust"], "never run")
        self.assertEqual(got["site.yml/build"], "never run")
        self.assertEqual(got["frontier.yml/check"], "validated")
        self.assertFalse(passes(self.facts))

    def test_an_unlabelled_research_change_has_only_its_light_checks(self):
        self.facts = facts(paths=("docs/notebook/x.md",), full=False, submit=False, asked_at=None)
        self.facts["runs"] = [r for r in self.facts["runs"] if r["workflow"] in TABLE["light"]]
        self.assertFalse(passes(self.facts))

    def test_a_pass_from_before_the_latest_request_is_superseded(self):
        self.facts["asked_at"] = T0 + dt.timedelta(minutes=30)
        self.assertEqual(states(self.facts)["test.yml/rust"], "never run")

    def test_a_pass_at_another_head_never_counts(self):
        for r in self.facts["runs"]:
            r["head_sha"] = OTHER
        self.assertEqual(
            {s for c, s in states(self.facts).items() if not c.endswith("/*")}, {"never run"}
        )

    def test_the_newest_run_decides_whichever_way_it_went(self):
        old = self.run_("test.yml")
        for change, state in (
            ({"conclusion": "failure"}, "failed"),
            ({"status": "queued", "conclusion": None}, "pending"),
            ({"status": "in_progress", "conclusion": None}, "pending"),
            ({"conclusion": "cancelled"}, "failed"),
            ({"conclusion": "startup_failure"}, "failed"),
        ):
            with self.subTest(change=change):
                self.facts["runs"].insert(
                    0, {**copy.deepcopy(old), "id": 999, "jobs": [], "history": [], **change}
                )
                self.assertFalse(passes(self.facts))
                self.assertEqual(states(self.facts)["test.yml/(run)"], state)
                self.facts["runs"].pop(0)

    def test_a_run_whose_jobs_all_passed_but_which_did_not_is_refused(self):
        # an unlisted job failed: a validator's leg, the preview
        self.run_("ab-recipe-validation.yml")["conclusion"] = "failure"
        self.assertFalse(passes(self.facts))

    def test_another_labels_run_neither_passes_nor_hides(self):
        for name in [*TABLE["requested"], *TABLE["requested_by_path"]]:
            self.facts["runs"].append(
                run_of(name, [], 900, conclusion="skipped", created_at=stamp(5))
            )
        self.assertTrue(passes(self.facts))
        self.facts["runs"] = [
            r
            for r in self.facts["runs"]
            if r["conclusion"] == "skipped" or r["workflow"] in TABLE["light"]
        ]
        self.assertEqual(states(self.facts)["test.yml/scope"], "never run")

    def test_the_close_of_a_reopened_pull_request_is_no_build(self):
        self.facts["runs"].append(run_of("site.yml", ["pages"], 900, created_at=stamp(5)))
        self.facts["runs"][-1]["jobs"].append(job_of("build", "skipped"))
        self.assertEqual(states(self.facts)["site.yml/build"], "never run")

    def test_only_this_pull_requests_own_event_counts(self):
        for event in ("push", "workflow_dispatch", "schedule", "another pull request's"):
            with self.subTest(event=event):
                self.run_("miri.yml")["event"] = event
                self.assertEqual(states(self.facts)["miri.yml/miri"], "never run")

    def test_a_stale_pass_is_refused(self):
        r = self.run_("test.yml")
        r["changed"] = ["rust-toolchain.toml"]
        self.assertEqual(states(self.facts)["test.yml/rust"], "never run")
        r["changed"] = []
        self.assertTrue(passes({**self.facts, "now": T0 + dt.timedelta(days=6)}))
        said = {
            r["check"]: r["why"]
            for r in gate.judge({**self.facts, "now": T0 + dt.timedelta(days=8)})
        }
        self.assertIn(
            "(ask again)", said["test.yml/rust"]
        )  # the label does not start the light checks
        self.assertIn("(merge master and push)", said["frontier.yml/check"])
        # a run asked for again merges into the base of the last push, so asking cannot clear this
        r["changed"] = ["rust-toolchain.toml"]
        said = {r["check"]: r["why"] for r in gate.judge(self.facts)}
        self.assertIn("(merge master and push:", said["test.yml/rust"])
        self.assertNotIn("(ask again)", said["test.yml/rust"])
        r["changed"] = []
        self.assertFalse(passes({**self.facts, "now": T0 + dt.timedelta(days=8)}))

    def test_a_pass_against_another_base_branch_is_refused(self):
        self.facts["retargeted_at"] = T0 + dt.timedelta(minutes=2)
        self.assertEqual(states(self.facts)["test.yml/rust"], "never run")
        self.assertEqual(states(self.facts)["frontier.yml/check"], "never run")

    def test_one_missing_python_leg_is_seen_by_its_run_and_a_failed_one_by_its_job(self):
        self.run_("test.yml")["jobs"].append(job_of("python (3.10)", "failure"))
        self.assertEqual(states(self.facts)["test.yml/python (*)"], "failed")

    def test_a_skipped_job_passes_only_where_the_diff_cannot_reach_it(self):
        light = facts(paths=("frontier/tools/x.py",), full=False, submit=False)
        for r in light["runs"]:
            for job in r["jobs"]:
                if TABLE["requested"].get(r["workflow"], {}).get(
                    re.sub(r"^python .*", "python (*)", job["name"])
                ) in ("full", "submit"):
                    job["conclusion"] = "skipped"
        got = states(light)
        self.assertEqual(
            (got["test.yml/rust"], got["test.yml/submit"], got["test.yml/scope"]),
            ("omitted", "omitted", "validated"),
        )
        self.assertTrue(passes(light))
        light["scope"] = {"full": False, "submit": True}
        self.assertEqual(states(light)["test.yml/submit"], "never run")
        light["scope"] = {
            "full": True,
            "submit": True,
        }  # the workflow's own answer is not taken for it
        self.assertEqual(states(light)["test.yml/rust"], "never run")

    def test_a_pull_request_cannot_drop_or_loosen_a_check(self):
        mine = self.facts["tables"][1]
        del mine["requested"]["test.yml"]["rust"]
        mine["requested"]["test.yml"]["moonshot"] = ["never/**"]
        del mine["requested_by_path"]["miri.yml"]
        self.run_("test.yml")["jobs"] = [
            j for j in self.run_("test.yml")["jobs"] if j["name"] not in ("rust", "moonshot")
        ]
        self.facts["runs"].remove(self.run_("miri.yml"))
        got = states(self.facts)
        self.assertEqual(
            (got["test.yml/rust"], got["test.yml/moonshot"], got["miri.yml/miri"]),
            ("never run",) * 3,
        )
        # a retirement has to be named, and names only what the pull request really removes
        self.assertEqual(states(self.facts, ["test.yml/rust"])["test.yml/rust"], "omitted")
        self.assertFalse(
            passes(self.facts, ["test.yml/rust", "miri.yml/miri", "test.yml/moonshot"])
        )

    def test_a_check_the_pull_request_adds_is_needed(self):
        self.facts["tables"][1]["light"]["pre-commit.yml"]["new"] = "always"
        self.facts["tables"][1]["requested"]["new.yml"] = {"new": "always"}
        got = states(self.facts)
        self.assertEqual((got["pre-commit.yml/new"], got["new.yml/new"]), ("never run",) * 2)

    def test_a_failure_counts_whatever_started_its_run(self):
        """Each job of each workflow, failed by a run that is no evidence of a pass, with every row validated."""
        for event in ("workflow_dispatch", "push", "schedule", "another pull request's"):
            for r in list(self.facts["runs"]):
                for job in r["jobs"]:
                    with self.subTest(event=event, workflow=r["workflow"], job=job["name"]):
                        late = run_of(r["workflow"], [], 900, event=event, conclusion="failure")
                        late["jobs"] = late["history"] = [
                            job_of(job["name"], "failure", completed_at=stamp(20))
                        ]
                        self.facts["runs"].append(late)
                        self.assertFalse(passes(self.facts))
                        late["history"].append(
                            job_of(job["name"], attempt=2, completed_at=stamp(30))
                        )
                        self.assertFalse(passes(self.facts), "its own later pass is no answer")
                        kept, job["completed_at"] = job["completed_at"], stamp(40)
                        self.assertTrue(passes(self.facts), "this pull request's later pass is")
                        job["completed_at"] = kept
                        self.facts["runs"].pop()

    def test_a_failure_in_a_job_that_no_row_lists_counts(self):
        for workflow, job in (("miri.yml", "miri"), ("pmu.yml", "pmu"), ("CI.yml", "Release")):
            late = run_of(workflow, [], 900, event="workflow_dispatch", conclusion="failure")
            late["jobs"] = late["history"] = [job_of(job, "failure", completed_at=stamp(20))]
            self.facts["runs"].append(late)
            self.assertFalse(passes(self.facts), workflow)
            self.facts["runs"].pop()
        self.facts["runs"].append(
            run_of("pmu.yml", [], 900, event="workflow_dispatch", conclusion="startup_failure")
        )
        self.assertFalse(passes(self.facts))

    def test_what_ended_last_decides_not_what_started_last(self):
        old = run_of("test.yml", ["rust"], 1, conclusion="failure", created_at=stamp(-3))
        self.facts["runs"].insert(0, old)
        old["history"] = [job_of("rust", "failure", completed_at=stamp(5))]
        self.assertTrue(passes(self.facts))  # the newer run's pass came after it
        old["history"].append(job_of("rust", "failure", attempt=2, completed_at=stamp(20)))
        self.assertFalse(
            passes(self.facts)
        )  # the older run was run again, and failed after that pass
        old["history"][1].update(status="in_progress", conclusion=None, completed_at=None)
        self.assertFalse(passes(self.facts))  # a step has failed; the job has not ended

    def test_a_dispatched_run_that_only_waits_or_was_cancelled_is_no_failure(self):
        for change in (
            dict(status="queued", conclusion=None, steps=[]),
            dict(conclusion="cancelled", steps=[]),
        ):
            late = run_of("test.yml", ["rust"], 900, event="workflow_dispatch")
            late["jobs"][0].update(change)
            self.facts["runs"].append(late)
            self.assertTrue(passes(self.facts))
            self.facts["runs"].pop()

    def test_other_checks_at_the_head_still_bind(self):
        for others, state in (
            ("failure", "failed"),
            ("pending", "pending"),
            ("surprise", "pending"),
            ("success", "validated"),
        ):
            self.facts["others"] = others
            self.assertEqual(states(self.facts)["other checks and statuses at the head"], state)


class MacOS(unittest.TestCase):
    """The macOS exception: a requested job that no project step of ran. Never a failure, never `validated`."""

    MACS = [
        ("CI.yml", "macos (macos-15, x86_64)"),
        ("CI.yml", "macos (macos-15, aarch64)"),
        ("aarch64.yml", "tests (macos-15)"),
    ]

    def setUp(self):
        self.facts = facts()

    run_, job = Judgement.run_, Judgement.job

    def end(self, workflow, conclusion="failure"):
        self.run_(workflow)["conclusion"] = conclusion

    def test_a_job_no_runner_took_is_excepted_and_said_so(self):
        for workflow, name in self.MACS:
            for how in (
                "queued",
                "waiting",
                "pending",
                "cancelled",
                "timed_out",
                "failure",
                "startup_failure",
            ):
                with self.subTest(job=name, how=how):
                    self.facts = facts()
                    done = how not in ("queued", "waiting", "pending")
                    without_runner(self.job(workflow, name), "completed" if done else how, how)
                    self.run_(workflow).update(
                        status="completed" if done else "in_progress",
                        conclusion="failure" if done else None,
                    )
                    got = states(self.facts)
                    self.assertEqual(
                        (got[f"{workflow}/{name}"], got[f"{workflow}/(run)"]),
                        ("excepted", "excepted"),
                    )
                    self.assertTrue(passes(self.facts))
                    self.assertFalse(validated(self.facts))

    def test_setup_that_ended_before_any_project_step_is_excepted(self):
        for workflow, name in self.MACS:
            for how in ("failure", "cancelled", "timed_out"):
                self.facts = facts()
                self.job(workflow, name).update(
                    conclusion=how,
                    steps=[
                        dict(name="Set up job", conclusion="success"),
                        dict(name="Run actions/checkout@v6", conclusion=how),
                        dict(name="Build wheels", conclusion="skipped"),
                        dict(name="Complete job", conclusion="success"),
                    ],
                )
                self.end(workflow)
                self.assertEqual(states(self.facts)[f"{workflow}/{name}"], "excepted")
                self.assertTrue(passes(self.facts))
                # not where the diff could have broken that setup
                for path in (
                    f".github/workflows/{workflow}",
                    "rust-toolchain.toml",
                    "pyproject.toml",
                    "Cargo.lock",
                ):
                    self.facts["paths"] = ["src/lib.rs", "research/lean-bwt/X.lean", path]
                    self.assertEqual(states(self.facts)[f"{workflow}/{name}"], "failed", path)

    def test_a_job_whose_project_steps_ran_is_judged_like_any_other(self):
        workflow, name = self.MACS[0]
        for how, steps in {
            "failed": [("Build wheels", "failure")],
            "cut short": [("Build wheels", "cancelled")],
            "after setup": [("Build wheels", "success"), ("Upload wheels", "failure")],
            "both": [("Run actions/checkout@v6", "failure"), ("Build wheels", "success")],
            "unknown step": [("Run actions/checkout@v6", "failure"), ("Machine", "success")],
            "unfinished step": [("Run actions/checkout@v6", "failure"), ("Build wheels", None)],
            "no setup failure": [("Set up job", "success"), ("Build wheels", "skipped")],
            "nothing said": [],
        }.items():
            for conclusion in ("failure", "cancelled", "timed_out"):
                with self.subTest(how=how, conclusion=conclusion):
                    self.job(workflow, name).update(
                        conclusion=conclusion, steps=[dict(name=n, conclusion=c) for n, c in steps]
                    )
                    self.end(workflow)
                    self.assertEqual(states(self.facts)[f"{workflow}/{name}"], "failed")
                    self.assertFalse(passes(self.facts))

    def test_a_running_a_missing_and_a_skipped_job_are_not_excepted(self):
        workflow, name = self.MACS[0]
        self.job(workflow, name).update(status="in_progress", conclusion=None)
        self.run_(workflow).update(status="in_progress", conclusion=None)
        self.assertEqual(states(self.facts)[f"{workflow}/{name}"], "pending")
        for runner, steps in (
            (0, []),
            (7, [dict(name="Set up job", conclusion=None)]),
        ):  # just taken; still in setup
            self.job(workflow, name).update(runner_id=runner, steps=steps)
            self.assertEqual(states(self.facts)[f"{workflow}/{name}"], "pending")
        self.facts = facts()
        without_runner(self.job(workflow, name), conclusion="skipped")
        self.assertEqual(states(self.facts)[f"{workflow}/{name}"], "never run")
        self.run_(workflow)["jobs"].remove(self.job(workflow, name))
        self.assertEqual(states(self.facts)[f"{workflow}/{name}"], "never run")

    def test_it_has_to_have_been_asked_for_at_this_head(self):
        for change in (
            {"asked_at": None},
            {"asked_at": T0 + dt.timedelta(minutes=30)},
            {"retargeted_at": T0 + dt.timedelta(minutes=2)},
            {"now": T0 + dt.timedelta(days=8)},
        ):
            self.facts = facts(**change)
            without_runner(self.job(*self.MACS[0]))
            self.end("CI.yml")
            self.assertEqual(states(self.facts)["CI.yml/macos (macos-15, x86_64)"], "never run")

    def test_no_other_platform_has_it(self):
        for workflow, name in (
            ("CI.yml", "windows (windows-latest, x64)"),
            ("CI.yml", "sdist"),
            ("test.yml", "rust"),
            ("aarch64.yml", "tests (ubuntu-24.04-arm)"),
        ):
            self.facts = facts()
            without_runner(self.job(workflow, name))
            self.end(workflow)
            self.assertEqual(states(self.facts)[f"{workflow}/{name}"], "failed")

    def test_a_pull_request_cannot_claim_it_with_a_runner_that_master_does_not_use(self):
        for labels in (
            ["macos-14"],
            ["macos-15-huge"],
            ["ubuntu-latest"],
            [],
            ["macos-15", "macos-14"],
        ):
            self.facts = facts()
            without_runner(self.job(*self.MACS[0]))
            self.job(*self.MACS[0])["labels"] = labels
            self.end("CI.yml")
            self.assertEqual(
                states(self.facts)["CI.yml/macos (macos-15, x86_64)"], "failed", labels
            )
        self.assertEqual(
            gate.mac_labels((WORKFLOWS / "CI.yml").read_text()), {"macos-15"}
        )  # its comments name macos-14

    def test_it_excuses_nothing_else_in_the_run(self):
        for name, change in {
            "windows (windows-latest, x64)": dict(conclusion="failure"),
            "sdist": dict(conclusion="cancelled"),
            "ledger": dict(status="queued", conclusion=None),
            "unlisted": dict(conclusion="failure"),
        }.items():
            with self.subTest(other=name):
                self.facts = facts()
                without_runner(self.job(*self.MACS[0]))
                if name == "unlisted":
                    self.run_("CI.yml")["jobs"].append(job_of(name))
                self.job("CI.yml", name).update(change)
                self.end("CI.yml")
                self.assertFalse(passes(self.facts))
                self.assertEqual(states(self.facts)["CI.yml/(run)"], "failed")

    def test_a_run_that_ended_some_other_way_is_not_excused(self):
        without_runner(self.job(*self.MACS[0]))
        for conclusion in ("startup_failure", "action_required", "stale", "neutral"):
            self.end("CI.yml", conclusion)
            self.assertEqual(states(self.facts)["CI.yml/(run)"], "failed", conclusion)

    def test_a_failure_without_a_runner_is_not_excused_where_the_diff_could_have_caused_it(self):
        for path in (
            ".github/workflows/CI.yml",
            "rust-toolchain.toml",
            "pyproject.toml",
            "Cargo.lock",
        ):
            self.facts = facts(paths=("src/lib.rs", "research/lean-bwt/X.lean", path))
            for conclusion, state in (
                ("failure", "failed"),
                ("startup_failure", "failed"),
                ("cancelled", "excepted"),
                ("timed_out", "excepted"),
            ):
                without_runner(self.job(*self.MACS[0]), conclusion=conclusion)
                self.end("CI.yml")
                self.assertEqual(
                    states(self.facts)["CI.yml/macos (macos-15, x86_64)"], state, (path, conclusion)
                )

    def test_a_dispatched_runs_real_failure_is_not_excepted(self):
        without_runner(self.job(*self.MACS[0]))
        self.end("CI.yml")
        self.assertTrue(passes(self.facts))
        late = run_of("CI.yml", [], 900, event="workflow_dispatch", conclusion="failure")
        late["history"] = [job_of(self.MACS[0][1], "failure", completed_at=stamp(20))]
        self.facts["runs"].append(late)
        self.assertFalse(passes(self.facts))
        without_runner(late["history"][0])  # nor is a runner that never came to it a failure
        self.assertTrue(passes(self.facts))

    def test_a_real_failure_is_not_hidden_by_running_it_again(self):
        workflow, name = self.MACS[0]
        for how in ("another attempt", "asked for again"):
            for since, state in (
                (None, "pending"),
                ("success", "excepted"),
            ):  # what it did between the two
                with self.subTest(how=how, since=since):
                    self.facts = facts()
                    run = self.run_(workflow)
                    before = [job_of(name, "failure")] + (
                        [job_of(name, attempt=2)] if since else []
                    )
                    without_runner(self.job(workflow, name), "queued")
                    run.update(status="queued", conclusion=None)
                    self.job(workflow, name)["attempt"] = 3
                    if how == "another attempt":
                        run["history"] = before + run["jobs"]
                    else:
                        self.facts["runs"].insert(
                            0, run_of(workflow, [], 1, history=before, created_at=stamp(-3))
                        )
                    self.assertEqual(states(self.facts)[f"{workflow}/{name}"], state)


class QueueOnly(unittest.TestCase):
    """A diff of the queue alone waits for no CI. It still answers for a failure and for the queue's own test."""

    def setUp(self):
        self.facts = facts(
            paths=(gate.QUEUE,),
            full=False,
            submit=True,
            asked_at=None,
            diff="queue-only",
            prerequisite=True,
        )
        self.whole = self.facts["runs"]
        self.facts["runs"] = []

    run_, job = Judgement.run_, Judgement.job

    def test_it_waits_for_nothing_and_says_that_nothing_ran(self):
        got = states(self.facts)
        self.assertTrue(passes(self.facts), got)
        self.assertEqual(
            (got["frontier.yml/check"], got["test.yml/submit"], got["test.yml/rust"]),
            ("excepted", "excepted", "omitted"),
        )
        self.assertEqual(
            [c for c, s in got.items() if s == "validated"],
            ["bench/test_workstation_queue.py at the head, run here"],
        )
        self.facts["others"] = "pending"
        self.assertTrue(passes(self.facts))

    def test_the_queues_own_test_has_to_pass(self):
        for said in (False, None):
            self.facts["prerequisite"] = said
            self.assertFalse(passes(self.facts))

    def test_what_did_run_is_said_to_be_validated(self):
        self.facts["runs"] = [r for r in self.whole if r["workflow"] in TABLE["light"]]
        self.assertEqual(states(self.facts)["frontier.yml/check"], "validated")

    def test_unfinished_and_cancelled_jobs_are_not_waited_for(self):
        for change in (
            dict(status="queued", conclusion=None),
            dict(status="in_progress", conclusion=None),
            dict(conclusion="cancelled"),
        ):
            self.facts["runs"] = [run_of("frontier.yml", ["check"], 5)]
            self.job("frontier.yml", "check").update(change, steps=[])
            self.assertEqual(states(self.facts)["frontier.yml/check"], "excepted")

    def test_no_failure_is_waived_labelled_or_not_rerun_or_not(self):
        for asked in (None, T0):
            for r in copy.deepcopy(self.whole):
                for index, job in enumerate(r["jobs"]):
                    for how in ("failure", "timed_out", "cancelled after a failed step"):
                        with self.subTest(
                            asked=asked, workflow=r["workflow"], job=job["name"], how=how
                        ):
                            self.facts.update(asked_at=asked, runs=[copy.deepcopy(r)])
                            bad = self.facts["runs"][0]["jobs"][index]
                            bad.update(job_of(job["name"], "failure"))
                            bad["conclusion"] = how.split()[0]
                            self.assertFalse(passes(self.facts))
        # then run again, and not finished; then passed
        again = run_of(
            "frontier.yml",
            ["check"],
            5,
            history=[job_of("check", "failure"), job_of("check", attempt=2)],
        )
        self.facts["runs"] = [again]
        again["jobs"] = [job_of("check", None, status="queued", attempt=2, steps=[])]
        again["history"] = [job_of("check", "failure"), *again["jobs"]]
        self.assertFalse(passes(self.facts))
        again["jobs"] = [job_of("check", attempt=2)]
        again["history"] = [job_of("check", "failure"), *again["jobs"]]
        self.assertTrue(passes(self.facts))

    def test_a_failure_elsewhere_at_the_head_still_binds(self):
        for others in ("failure", "surprise"):
            self.facts["others"] = others
            self.assertFalse(passes(self.facts))
        self.facts.update(
            others="none", runs=[run_of("ab-recipe-validation.yml", ["validate (bench-x)"], 5)]
        )
        self.facts["runs"][0]["jobs"][0].update(job_of("validate (bench-x)", "failure"))
        self.assertFalse(passes(self.facts))
        self.facts["runs"] = [run_of("frontier.yml", [], 5, conclusion="startup_failure")]
        self.assertFalse(passes(self.facts))


class BlogOnly(unittest.TestCase):
    """Blog content waits for the build and its prose check, not for the look or the preview."""

    def setUp(self):
        self.facts = facts(
            paths=("docs/site/blog/x.md",),
            full=False,
            submit=False,
            diff="blog-only",
            prerequisite=True,
        )
        self.run_("site.yml")["jobs"].append(job_of("preview"))

    run_, job = Judgement.run_, Judgement.job

    def unfinished(self, *jobs):
        for name in jobs:
            self.job("site.yml", name).update(status="in_progress", conclusion=None, steps=[])
        self.run_("site.yml").update(status="in_progress", conclusion=None)

    def test_the_look_and_the_preview_are_not_waited_for(self):
        self.unfinished("look", "preview")
        self.assertTrue(passes(self.facts), states(self.facts))
        self.assertEqual(states(self.facts)["site.yml/look"], "excepted")
        self.facts["prerequisite"] = False
        self.assertFalse(passes(self.facts))

    def test_the_build_is(self):
        self.unfinished("build", "look")
        self.assertEqual(states(self.facts)["site.yml/build"], "pending")
        self.assertFalse(passes(self.facts))

    def test_their_failures_count(self):
        for name in ("look", "preview", "build"):
            self.setUp()
            self.job("site.yml", name).update(job_of(name, "failure"))
            self.run_("site.yml")["conclusion"] = "failure"
            self.assertFalse(passes(self.facts), name)

    def test_any_other_diff_waits(self):
        self.facts.update(diff=None, prerequisite=None)
        self.unfinished("look")
        self.assertFalse(passes(self.facts))


# ---- the classifier, on this repository's own tree ----------------------------------------------


class Classification(unittest.TestCase):
    """ci_scope.py decides, unmodified; the gate only has to put the real diff to it. The paths are
    the counterexamples found in review of the research and tooling scopes."""

    @classmethod
    def setUpClass(cls):
        tmp = tempfile.TemporaryDirectory()
        cls.addClassCleanup(tmp.cleanup)
        cls.repo = pathlib.Path(tmp.name)
        cls.git("init", "-q")
        objects = subprocess.check_output(
            ["git", "rev-parse", "--path-format=absolute", "--git-path", "objects"],
            cwd=ROOT,
            text=True,
        )
        (cls.repo / ".git/objects/info/alternates").write_text(objects)
        cls.tree = subprocess.check_output(
            ["git", "rev-parse", "HEAD^{tree}"], cwd=ROOT, text=True
        ).strip()
        cls.base = cls.commit(cls.tree)

    @classmethod
    def git(cls, *args, stdin=None):
        env = {
            **os.environ,
            **{
                f"GIT_{who}_{k}": v
                for who in ("AUTHOR", "COMMITTER")
                for k, v in (("NAME", "T"), ("EMAIL", "t@example.com"))
            },
        }
        return subprocess.run(
            ["git", "-C", str(cls.repo), *args],
            input=stdin,
            env=env,
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()

    @classmethod
    def commit(cls, tree, *parents):
        return cls.git("commit-tree", tree, "-m", "x", *(a for p in parents for a in ("-p", p)))

    def scope(self, write=(), remove=(), move=()):
        self.git("read-tree", self.base)
        blob = self.git("hash-object", "-w", "--stdin", stdin="changed\n")
        for path in write:
            self.git("update-index", "--add", "--cacheinfo", f"100644,{blob},{path}")
        for path in remove:
            self.git("rm", "-r", "-q", "--cached", path)
        for old, new in move:
            entry = self.git("ls-files", "-s", old).split()
            self.git("update-index", "--force-remove", old)
            self.git("update-index", "--add", "--cacheinfo", f"{entry[0]},{entry[1]},{new}")
        head = self.commit(self.git("write-tree"), self.base)
        return gate.scope_of(self.repo, self.base, head)

    FULL = {"full": True, "submit": True}

    def test_what_nothing_heavy_reads(self):
        self.assertEqual(
            self.scope(["docs/notebook/x.md", "frontier/claims/x.toml"]),
            {"full": False, "submit": False},
        )
        self.assertEqual(
            self.scope(["bench/submit.sh", "docs/notebook/x.md"]), {"full": False, "submit": True}
        )

    def test_what_decides_the_product_or_its_checks_is_full(self):
        for path in (
            "src/lib.rs",
            "Cargo.toml",
            "Cargo.lock",
            "pyproject.toml",
            "rust-toolchain.toml",
            "build.rs",
            "tests/test_ci_gate.py",
            ".github/ci_gate.py",
            ".github/ci_scope.py",
            gate.TABLE,
            ".github/workflows/test.yml",
            "unheard-of/file",
        ):
            self.assertEqual(self.scope([path]), self.FULL, path)

    def test_mixed_tooling_scopes_are_full(self):
        self.assertEqual(self.scope(["bench/submit.sh", "frontier/tools/frontier.py"]), self.FULL)

    def test_review_counterexamples_stay_full(self):
        # a queued validator's imports and price tables; a manifest that would unpackage a crate's files
        for path in (
            "research/cost-map/plan.py",
            "research/composition-probes/cycle-tape-emitter-i9/Cargo.toml",
            "bench/workstation-queue.txt\nsrc/lib.rs",
        ):
            self.assertEqual(self.scope([path]), self.FULL, path)

    def test_a_move_counts_at_both_ends(self):
        self.assertEqual(self.scope(move=[("src/lib.rs", "docs/notebook/lib.md")]), self.FULL)

    def test_a_removed_directory_is_full(self):
        self.assertEqual(self.scope(remove=["src"]), self.FULL)


# ---- from GitHub's answers to the verdict -------------------------------------------------------


class GitHub:
    """Serves what one pull request's API would, over real history."""

    def __init__(self, repo, head, base):
        self.repo, self.head, self.base = repo, head, base
        self.pull = {
            "number": 1,
            "state": "open",
            "head": {"sha": head, "ref": "topic", "repo": {"full_name": gate.REPO}},
            "base": {"ref": "master", "sha": base},
            "labels": [{"name": "ready"}],
        }
        self.events = [{"event": "labeled", "label": {"name": "ready"}, "created_at": stamp(0)}]
        self.runs, self.jobs, self.checks, self.statuses, self.calls = [], {}, [], [], []
        self.short = set()  # listings that GitHub truncates
        self.hook = lambda path: None
        for kind in gate.SETS:
            for name, jobs in TABLE[kind].items():
                if kind != "requested_by_path":
                    self.add(name, jobs, stamp(-5 if kind == "light" else 1))

    def add(self, name, jobs, at, head=None, conclusion="success", **changed):
        number = 100 + len(self.runs)
        self.runs.append(
            {
                "id": number,
                "name": name,
                "path": gate.WORKFLOWS + name,
                "event": "pull_request",
                "head_sha": head or self.head,
                "head_branch": "topic",
                "status": "completed",
                "head_repository": {"full_name": gate.REPO},
                "conclusion": conclusion,
                "created_at": at,
                "run_attempt": 1,
                "check_suite_id": number,
                "pull_requests": [{"number": 1, "base": {"sha": self.base}}],
                **changed,
            }
        )
        self.jobs[number] = []
        for job in jobs:
            job = {
                **job_of(job.replace("(*)", "(3.13)"), conclusion),
                "head_sha": head or self.head,
                "run_attempt": 1,
                "completed_at": at,
            }
            self.jobs[number].append(job)
            self.checks.append(
                {
                    **job,
                    "id": len(self.checks) + 1,
                    "app": {"id": 1, "slug": "github-actions"},
                    "check_suite": {"id": number},
                    "completed_at": at,
                }
            )
        return self.runs[-1]

    def __call__(self, path, method="GET", **fields):
        self.calls.append((method, path.split("?")[0], fields))
        self.hook(path)
        if method != "GET":
            return None
        path, _, query = path.partition("?")
        query = dict(q.split("=") for q in query.split("&")) if query else {}
        first = (int(query.get("page", 1)) - 1) * 100

        def page(key, items):
            count = len(items) + (key in self.short)
            return {"total_count": count, key: items[first : first + 100]}

        if path == "pulls/1":
            return copy.deepcopy(self.pull)
        if path == "issues/1/events":
            return self.events[first : first + 100]
        if path.startswith("compare/"):
            return {"merge_base_commit": {"sha": self.base}}
        if path == "actions/runs":
            return page(
                "workflow_runs",
                [
                    r
                    for r in self.runs
                    if r["head_sha"] == query.get("head_sha", r["head_sha"])
                    and r["status"] == query.get("status", r["status"])
                ],
            )
        if path.startswith("actions/runs/"):
            jobs = self.jobs[int(path.split("/")[2])]
            last = max((j["run_attempt"] for j in jobs), default=1)
            return page(
                "jobs", [j for j in jobs if query["filter"] == "all" or j["run_attempt"] == last]
            )
        if path.endswith("/check-runs"):
            return page("check_runs", [c for c in self.checks if c["head_sha"] == self.head])
        if path.endswith("/status"):
            bad = {s["state"] for s in self.statuses}
            state = (
                "failure"
                if bad & {"failure", "error"}
                else "pending"
                if "pending" in bad or not bad
                else "success"
            )
            return {
                "state": state,
                "statuses": copy.deepcopy(self.statuses),
                "total_count": len(self.statuses) + ("statuses" in self.short),
            }
        raise AssertionError(path)


class EndToEnd(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.repo = pathlib.Path(tmp.name)
        self.git("init", "-q", "-b", "master")
        for name in ["CI.yml", *TABLE["requested_by_path"]]:
            self.write(gate.WORKFLOWS + name, (WORKFLOWS / name).read_text())
        self.write(gate.TABLE, json.dumps(TABLE))
        self.write("rust-toolchain.toml", "one\n")
        self.write("src/bwt.rs", "".join(f"line {n}\n" for n in range(50)))
        self.base = self.commit()
        self.git("update-ref", "refs/remotes/origin/master", self.base)
        self.git("checkout", "-q", "-b", "topic")
        self.write("pyproject.toml", "changed\n")
        self.head = self.commit()
        self.hub = GitHub(self.repo, self.head, self.base)
        now = mock.patch.object(gate.dt, "datetime", wraps=dt.datetime)
        now.start().now.return_value = T0 + dt.timedelta(hours=1)
        self.addCleanup(now.stop)

    def git(self, *args):
        return subprocess.run(
            [
                "git",
                "-C",
                str(self.repo),
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.com",
                *args,
            ],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()

    def write(self, path, text):
        (self.repo / path).parent.mkdir(parents=True, exist_ok=True)
        (self.repo / path).write_text(text)

    def commit(self):
        self.git("add", "-A")
        self.git("commit", "-qm", "x", "--allow-empty")
        return self.git("rev-parse", "HEAD")

    def judge(self, sha=None, *extra):
        out, err = io.StringIO(), io.StringIO()
        with (
            mock.patch.object(gate, "api", self.hub),
            contextlib.redirect_stdout(out),
            contextlib.redirect_stderr(err),
        ):
            code = gate.main(
                ["merge", "--pr", "1", "--sha", sha or self.head, "--repo", str(self.repo), *extra]
            )
        self.out = json.loads(out.getvalue() or err.getvalue())
        self.states = {r["check"]: r["state"] for r in self.out.get("checks", [])}
        return code

    def test_a_validated_head_passes(self):
        self.assertEqual(self.judge(), 0, self.out)
        self.assertEqual(self.out["verdict"], "validated")
        self.assertEqual(self.states["miri.yml/*"], "omitted")

    def test_a_new_push_a_prefix_and_a_closed_or_retargeted_pull_request_are_refused(self):
        self.assertEqual(self.judge(self.head[:12]), 1)
        self.hub.pull["head"]["sha"] = OTHER
        self.assertEqual(self.judge(), 1)
        self.hub.pull["head"]["sha"] = self.head
        self.hub.pull["state"] = "closed"
        self.assertEqual(self.judge(), 1)
        self.hub.pull.update(state="open", base={"ref": "topic-below", "sha": self.base})
        self.assertEqual(self.judge(), 1)

    def test_a_removed_label_is_refused_though_every_check_passed(self):
        self.hub.pull["labels"] = [{"name": "bug"}]
        self.assertEqual(self.judge(), 1)
        self.assertEqual(self.states["test.yml/rust"], "never run")
        # removed and added again: the earlier runs do not answer the new request
        self.hub.pull["labels"] = [{"name": "ready"}]
        self.hub.events += [
            {"event": "unlabeled", "label": {"name": "ready"}, "created_at": stamp(20)},
            {"event": "labeled", "label": {"name": "ready"}, "created_at": stamp(21)},
        ]
        self.assertEqual(self.judge(), 1)
        self.assertEqual(self.states["CI.yml/sdist"], "never run")

    def test_a_dispatched_or_borrowed_runs_failure_is_read_from_github(self):
        for change in (
            {"event": "workflow_dispatch", "pull_requests": []},
            {"pull_requests": [{"number": 2, "base": {"sha": self.base}}]},
        ):
            for macs in (False, True):
                with self.subTest(change=change, macs=macs):
                    self.hub = GitHub(self.repo, self.head, self.base)
                    if macs:
                        self.lose_the_macs()
                    self.assertEqual(self.judge(), 0, self.out)
                    self.hub.add(
                        *(
                            ("CI.yml", ["macos (macos-15, x86_64)"])
                            if macs
                            else ("test.yml", ["rust"])
                        ),
                        stamp(9),
                        conclusion="failure",
                        **change,
                    )
                    self.assertEqual(self.judge(), 1)
                    self.assertEqual(
                        self.states["CI.yml/macos (macos-15, x86_64)" if macs else "test.yml/rust"],
                        "failed",
                    )

    def test_every_way_the_base_can_change_is_seen(self):
        for event in (
            "base_ref_changed",
            "automatic_base_change_succeeded",
            "base_ref_force_pushed",
        ):
            self.hub.events = self.hub.events[:1] + [{"event": event, "created_at": stamp(9)}]
            self.assertEqual(self.judge(), 1)
            self.assertEqual(self.states["test.yml/rust"], "never run", event)

    def test_a_label_that_survived_a_push_validates_nothing(self):
        old, self.hub.head = self.hub.head, OTHER
        for r in self.hub.runs:
            if r["path"].removeprefix(gate.WORKFLOWS) not in TABLE["light"]:
                r["head_sha"] = OTHER
        self.hub.head = old
        self.assertEqual(self.judge(), 1)
        self.assertEqual(
            {self.states[f"{w}/{j}"] for w in TABLE["requested"] for j in TABLE["requested"][w]},
            {"never run"},
        )

    def lose_the_macs(self):
        """What GitHub said of ece9408a03, 24 December 2026: no runner came, and the run reads as failed."""
        run = next(r for r in self.hub.runs if r["name"] == "CI.yml")
        run["conclusion"] = "failure"
        for job in self.hub.jobs[run["id"]]:
            if job["name"].startswith("macos"):
                without_runner(job)
        for check in self.hub.checks:
            if check["name"].startswith("macos"):
                check["conclusion"] = "cancelled"
        return run

    def test_macs_that_never_came_are_excepted_by_name_and_never_validated(self):
        self.lose_the_macs()
        self.assertEqual(self.judge(), 0, self.out)
        self.assertEqual(self.out["verdict"], "may merge under an exception")
        self.assertEqual(
            {
                self.states[f"CI.yml/{j}"]
                for j in TABLE["requested"]["CI.yml"]
                if j.startswith("macos")
            },
            {"excepted"},
        )
        self.assertIn("macOS: no runner took it (cancelled)", self.out["name_in_squash_message"][0])

    def test_a_mac_that_failed_and_was_run_again_is_read_from_every_attempt(self):
        run = self.lose_the_macs()
        run["run_attempt"] = 2
        jobs = self.hub.jobs[run["id"]]
        first = [
            {**j, **job_of(j["name"], "failure"), "run_attempt": 1}
            for j in jobs
            if j["name"].startswith("macos")
        ]
        for job in jobs:
            job["run_attempt"] = 2
        jobs += first
        self.assertEqual(self.judge(), 1)
        self.assertEqual(self.states["CI.yml/macos (macos-15, x86_64)"], "failed")

    def queue_pull(self, text="bench-x master\n", more=()):
        self.git("checkout", "-q", "master")
        for path in ("bench/test_workstation_queue.py", "docs/scripts/check_prose.py"):
            self.write(
                path,
                "import pathlib, sys\nsys.exit('bad' in pathlib.Path('bench/workstation-queue.txt').read_text())\n",
            )
        self.write(gate.QUEUE, "\n")
        self.base = self.commit()
        self.git("update-ref", "refs/remotes/origin/master", self.base)
        self.git("checkout", "-q", "-B", "topic")
        self.write(gate.QUEUE, text)
        for path in more:
            self.write(path, "x\n")
        self.head = self.commit()
        self.hub = GitHub(self.repo, self.head, self.base)
        self.hub.pull["labels"], self.hub.events, self.hub.runs, self.hub.checks = [], [], [], []

    def test_a_queue_only_pull_request_needs_no_label_and_its_queues_test(self):
        self.queue_pull()
        self.assertEqual(self.judge(), 0, self.out)
        self.assertEqual(self.out["verdict"], "may merge under an exception")
        self.assertEqual(self.out["counts"]["validated"], 1)
        self.queue_pull("bad\n")
        self.assertEqual(self.judge(), 1)
        self.queue_pull(
            more=["docs/notebook/x.md"]
        )  # one line of anything else, and it waits like the rest
        self.assertEqual(self.judge(), 1)
        self.assertEqual(self.states["frontier.yml/check"], "never run")

    def test_a_queue_only_pull_requests_exact_head_and_failures_still_bind(self):
        self.queue_pull()
        self.assertEqual(self.judge(OTHER), 1)
        self.hub.add("frontier.yml", ["check"], stamp(1), conclusion="failure")
        self.assertEqual(self.judge(), 1)

    def test_only_the_text_of_the_queue_is_queue_only(self):
        self.queue_pull()
        (self.repo / gate.QUEUE).unlink()
        (self.repo / gate.QUEUE).symlink_to("run-queue.sh")
        linked = self.commit()
        self.assertIsNone(gate.diff_kind(self.repo, self.base, linked, [gate.QUEUE]))
        (self.repo / gate.QUEUE).unlink()
        self.assertIsNone(gate.diff_kind(self.repo, self.base, self.commit(), [gate.QUEUE]))

    def test_what_is_blog_only(self):
        for path, kind in (
            ("docs/site/blog/x.md", "blog-only"),
            ("docs/site/guide.md", None),
            ("docs/scripts/look_pages.py", None),
            ("frontier/blog/x.toml", None),
            ("CLAUDE.md", None),
        ):
            self.git("checkout", "-q", self.base)
            self.write(path, "x\n")
            head = self.commit()
            self.assertEqual(gate.diff_kind(self.repo, self.base, head, [path]), kind, path)
            both = sorted({path, "docs/site/blog/x.md"})
            want = "blog-only" if path.startswith(("docs/site/blog", "frontier/blog")) else None
            self.assertEqual(gate.diff_kind(self.repo, self.base, head, both), want, path)
        self.git("checkout", "-q", self.base)
        (self.repo / "docs/site/blog").mkdir(parents=True)
        (self.repo / "docs/site/blog/x.md").symlink_to("/etc/passwd")
        self.assertIsNone(
            gate.diff_kind(self.repo, self.base, self.commit(), ["docs/site/blog/x.md"])
        )

    def admission(self):
        """The workstation's two readers of a pin's CI, on this same head and unmodified."""

        class World:
            checks = staticmethod(
                lambda sha: {"total_count": len(self.hub.checks), "check_runs": self.hub.checks}
            )
            status = staticmethod(lambda sha: self.hub(f"commits/{sha}/status?per_page=100"))
            suites = staticmethod(
                lambda sha: {
                    "total_count": len(self.hub.runs),
                    "check_suites": [
                        {
                            "id": r["check_suite_id"],
                            "app": {"slug": "github-actions"},
                            "status": r["status"],
                            "conclusion": r["conclusion"],
                        }
                        for r in self.hub.runs
                    ],
                }
            )

        out = {}
        try:
            run_requests.check_ci(World, self.head)
            out["ci"] = None
        except run_requests.Refused as e:
            out["ci"] = str(e)
        with (
            mock.patch.object(ab_recipe_ci, "recipes", lambda *a: ["bench-x"]),
            mock.patch.object(ab_recipe_ci, "parameterised", lambda *a: {}),
        ):
            out["recipe"] = ab_recipe_ci.refusal(
                self.repo, self.head, "bench-x", (), lambda: World.checks(self.head)
            )
        return out

    def test_no_merge_exception_reaches_workstation_admission(self):
        self.assertEqual((self.judge(), self.admission()), (0, {"ci": None, "recipe": None}))
        self.lose_the_macs()  # may merge; a pin with a cancelled Mac is still not admitted
        self.assertEqual(self.judge(), 0)
        self.assertIn("macos", self.admission()["ci"])
        self.queue_pull()  # may merge; at such a head nothing may be measured
        self.assertEqual(self.judge(), 0)
        got = self.admission()
        self.assertIn("check-commit", got["ci"])
        self.assertIn("ab-recipe-validation must succeed", got["recipe"])

    def test_admission_refuses_a_head_nobody_asked_about(self):
        light = {r["id"] for r in self.hub.runs if r["name"] in TABLE["light"]}
        self.hub.runs = [r for r in self.hub.runs if r["id"] in light]
        self.hub.checks = [c for c in self.hub.checks if c["check_suite"]["id"] in light]
        self.assertEqual(self.judge(), 1)
        got = self.admission()
        self.assertTrue(got["ci"] and got["recipe"], got)

    def test_a_change_while_it_was_judged_is_refused(self):
        def later(change):
            def hook(path):
                if path.endswith("/status?per_page=100"):
                    change(self.hub.pull)

            return hook

        for change in (
            lambda p: p["head"].update(sha=OTHER),
            lambda p: p.update(labels=[]),
            lambda p: p.update(state="closed"),
        ):
            keep = copy.deepcopy(self.hub.pull)
            self.hub.hook = later(change)
            self.assertEqual(self.judge(), 1)
            self.assertIn("changed while", self.out["refused"])
            self.hub.pull, self.hub.hook = keep, lambda path: None

    def test_what_cannot_be_read_whole_is_an_error(self):
        for key in ("workflow_runs", "jobs", "check_runs", "statuses"):
            self.hub.short = {key}
            self.assertEqual(self.judge(), 2, key)
        self.hub.short = set()
        self.hub.events = []  # labelled, says the pull request; nothing says when
        self.assertEqual(self.judge(), 2)

    def test_an_error_from_github_is_an_error(self):
        def down(path):
            if path.startswith("actions/runs/"):
                raise urllib.error.URLError("down")

        self.hub.hook = down
        self.assertEqual(self.judge(), 2)

    def test_a_job_at_another_head_is_an_error(self):
        self.hub.jobs[100][0]["head_sha"] = OTHER
        self.assertEqual(self.judge(), 2)

    def test_more_than_a_page_of_runs_is_read(self):
        for _ in range(120):
            self.hub.add("test.yml", [], stamp(2), conclusion="skipped")
        self.hub.add("test.yml", ["scope"], stamp(3), conclusion="failure")
        self.assertEqual(self.judge(), 1)
        self.assertEqual(self.states["test.yml/scope"], "failed")

    def test_another_pull_requests_run_at_the_same_head_does_not_count(self):
        for r in self.hub.runs:
            if r["name"] == "test.yml":
                r["pull_requests"] = [{"number": 2, "base": {"sha": self.base}}]
        self.assertEqual(self.judge(), 1)
        self.assertEqual(self.states["test.yml/rust"], "never run")

    def master(self, path, text):
        self.git("checkout", "-q", "master")
        self.write(path, text)
        self.git("update-ref", "refs/remotes/origin/master", self.commit())

    def test_a_toolchain_or_workflow_that_moved_on_master_makes_the_pass_stale(self):
        self.master("docs/x.md", "nothing a check reads\n")
        self.assertEqual(self.judge(), 0, self.out)
        self.master(gate.WORKFLOWS + "test.yml", "changed\n")
        self.assertEqual(self.judge(), 1)
        self.assertEqual(
            (self.states["test.yml/rust"], self.states["CI.yml/sdist"]), ("never run", "validated")
        )
        self.master("rust-toolchain.toml", "two\n")
        self.assertEqual(self.judge(), 1)
        self.assertEqual(self.states["CI.yml/sdist"], "never run")

    def test_a_forks_run_is_dated_by_master_at_the_time(self):
        for r in self.hub.runs:
            r["pull_requests"] = []
            r["created_at"] = "2020-01-01T00:00:00Z"
        self.assertEqual(self.judge(), 2)  # no master commit is older than these runs
        for r in self.hub.runs:
            r["created_at"] = "2027-01-01T00:00:00Z"
        self.assertEqual(self.judge(), 0, self.out)
        # asked for again long after: it still tested the base of the last push
        for r in self.hub.runs:
            if r["name"] not in TABLE["light"]:
                r["created_at"] = "2027-01-03T00:00:00Z"
        self.git("checkout", "-q", "master")
        self.write(gate.WORKFLOWS + "test.yml", "changed\n")
        self.git("add", "-A")
        subprocess.run(
            [
                "git",
                "-C",
                str(self.repo),
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.com",
                "commit",
                "-qm",
                "x",
            ],
            check=True,
            env={**os.environ, "GIT_COMMITTER_DATE": "2027-01-02T00:00:00Z"},
        )
        self.git("update-ref", "refs/remotes/origin/master", "master")
        self.assertEqual(self.judge(), 1)
        self.assertEqual(self.states["test.yml/rust"], "never run")

    def test_a_pull_request_that_drops_a_job_from_its_table_still_needs_it(self):
        table = copy.deepcopy(TABLE)
        del table["requested"]["test.yml"]["rust"]
        self.write(gate.TABLE, json.dumps(table))
        self.head = self.commit()
        self.hub = GitHub(self.repo, self.head, self.base)
        self.hub.jobs[next(r["id"] for r in self.hub.runs if r["name"] == "test.yml")].pop(2)
        self.assertEqual(self.judge(), 1)
        self.assertEqual(self.states["test.yml/rust"], "never run")
        self.assertEqual(self.out["changes_gates"], [gate.TABLE])
        self.assertEqual(self.judge(None, "--retired", "test.yml/rust"), 0, self.out)

    def test_a_changed_filter_reaches_by_either_side(self):
        self.write("src/bwt.rs", "x\n")
        self.write(
            gate.WORKFLOWS + "miri.yml", 'on:\n  pull_request:\n    paths:\n      - "nothing"\n'
        )
        self.head = self.commit()
        self.hub = GitHub(self.repo, self.head, self.base)
        self.assertEqual(self.judge(), 1)
        self.assertEqual(self.states["miri.yml/miri"], "never run")

    def test_a_file_moved_out_of_a_filters_reach_still_reaches_it(self):
        self.write("docs/bwt.md", (self.repo / "src/bwt.rs").read_text())
        (self.repo / "src/bwt.rs").unlink()
        self.head = self.commit()
        self.hub = GitHub(self.repo, self.head, self.base)
        self.assertEqual(self.judge(), 1)
        self.assertEqual(self.states["miri.yml/miri"], "never run")

    def test_other_checks_and_statuses_bind_and_the_labels_own_status_does_not(self):
        self.hub.statuses = [{"context": "ready", "state": "pending"}]
        self.assertEqual(self.judge(), 0, self.out)
        self.hub.statuses = [
            {"context": "ready", "state": "success"},
            {"context": "x", "state": "failure"},
        ]
        self.assertEqual(self.judge(), 1)
        self.hub.statuses = [{"context": "pre-commit.ci - pr", "state": "error"}]
        self.assertEqual(self.judge(), 0, self.out)  # the all-files run stands in for the service
        self.hub.statuses = []
        self.hub.checks.append(
            {
                "id": 999,
                "name": "rust",
                "app": {"id": 2},
                "status": "completed",
                "head_sha": self.head,
                "conclusion": "failure",
                "check_suite": {"id": 5},
            }
        )
        self.assertEqual(self.judge(), 1)

    def test_a_check_with_the_right_name_from_elsewhere_is_no_pass(self):
        self.hub.jobs[next(r["id"] for r in self.hub.runs if r["name"] == "test.yml")].pop(2)
        self.hub.add("other.yml", ["rust"], stamp(2))
        self.hub.checks.append(
            {
                "id": 999,
                "name": "rust",
                "app": {"id": 2},
                "status": "completed",
                "head_sha": self.head,
                "conclusion": "success",
                "check_suite": {"id": 5},
            }
        )
        self.assertEqual(self.judge(), 1)
        self.assertEqual(self.states["test.yml/rust"], "never run")

    def test_the_label_helpers_own_run_is_no_evidence(self):
        self.hub.add(gate.ADVISORY, ["request"], stamp(2), conclusion="failure")
        self.assertEqual(self.judge(), 0, self.out)


# ---- the label ----------------------------------------------------------------------------------


class Request(unittest.TestCase):
    def setUp(self):
        self.hub = GitHub(None, HEAD, OTHER)

    def request(self):
        self.hub.calls.clear()
        with mock.patch.object(gate, "api", self.hub), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(gate.main(["request", "--pr", "1", "--sha", HEAD]), 0)
        return [(m, p, f.get("state")) for m, p, f in self.hub.calls if m != "GET"]

    def test_a_request_for_this_head_is_said(self):
        self.assertEqual(self.request(), [("POST", f"statuses/{HEAD}", "success")])

    def test_an_earlier_heads_label_is_withdrawn_even_after_another_label(self):
        self.hub.events[0]["created_at"] = stamp(-60)  # the light runs, and so the push, are at -5
        self.hub.add("test.yml", [], stamp(2), conclusion="skipped")
        self.assertEqual(
            self.request(),
            [("DELETE", "issues/1/labels/ready", None), ("POST", f"statuses/{HEAD}", "pending")],
        )

    def test_no_label_is_pending(self):
        self.hub.pull["labels"] = []
        self.assertEqual(self.request(), [("POST", f"statuses/{HEAD}", "pending")])

    def test_only_this_pull_requests_earlier_heavy_runs_are_stopped(self):
        def queued(number, name="test.yml", head=OTHER, **changed):
            r = self.hub.add(
                name, [], stamp(-9), head=head, conclusion=None, **{"status": "queued", **changed}
            )
            r["id"] = number

        queued(10)
        queued(11, "miri.yml", status="in_progress")
        queued(12, "frontier.yml")
        queued(13, head_branch="another")
        queued(14, head_repository={"full_name": "fork/mibz2"})
        queued(15, pull_requests=[{"number": 2}])
        queued(16, head=HEAD)
        queued(900)  # a newer head's
        self.assertEqual(
            [p for m, p, _ in self.request() if p.endswith("cancel")],
            ["actions/runs/10/cancel", "actions/runs/11/cancel"],
        )

    def test_a_head_already_replaced_is_left_alone(self):
        self.hub.pull["head"]["sha"] = OTHER
        self.assertEqual(self.request(), [])


class Command(unittest.TestCase):
    """coord.py: `ready` asks at the exact head, `checks` runs master's gate whatever this checkout holds."""

    def test_ready_waits_for_the_head_then_asks_again(self):
        heads, calls = [OTHER, OTHER, HEAD], []

        def get(url, method="GET", body=None):
            calls.append((method, url.removeprefix(coord.API), body))
            if method == "GET":
                return {"head": {"sha": heads.pop(0)}}
            if method == "DELETE":
                raise urllib.error.HTTPError(url, 404, "not there", {}, None)

        with (
            mock.patch.object(coord, "get", get),
            mock.patch.object(coord.time, "sleep"),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            self.assertEqual(coord.main(["ready", "--pr", "1", "--sha", HEAD]), 0)
        self.assertEqual(
            calls[3:],
            [
                ("DELETE", "/issues/1/labels/ready", None),
                ("POST", "/issues/1/labels", {"labels": ["ready"]}),
            ],
        )

    def test_what_is_sent_is_declared_json(self):
        # urllib calls a body a form unless told; GitHub answers 415 to that when a label is added
        for send in (
            lambda: coord.get(f"{coord.API}/x", "POST", {"labels": ["ready"]}),
            lambda: gate.api("x", "POST", labels=["ready"]),
        ):
            with (
                mock.patch.dict(os.environ, {"GH_TOKEN": "t"}),
                mock.patch("urllib.request.urlopen") as opened,
            ):
                opened.return_value.__enter__.return_value.read.return_value = b"{}"
                send()
            request = opened.call_args.args[0]
            self.assertEqual(
                (
                    request.get_method(),
                    request.get_header("Content-type"),
                    json.loads(request.data),
                ),
                ("POST", "application/json", {"labels": ["ready"]}),
            )

    def test_ready_asks_nothing_at_another_head(self):
        for sha in (HEAD, HEAD[:12]):
            with (
                mock.patch.object(coord, "get", return_value={"head": {"sha": OTHER}}) as get,
                mock.patch.object(coord.time, "sleep"),
                contextlib.redirect_stdout(io.StringIO()),
            ):
                self.assertEqual(coord.main(["ready", "--pr", "1", "--sha", sha]), 1)
            self.assertEqual({len(c.args) for c in get.call_args_list}, {1})  # reads only

    def test_what_is_extracted_can_classify(self):
        """The classifier, run from exactly what `checks` takes out of master. #3933's reads the live
        recipes through bench/, and without it calls every research note a full change."""
        with tempfile.TemporaryDirectory() as tmp:
            git = lambda where, *a: subprocess.run(
                ["git", "-C", where, "-c", "user.name=T", "-c", "user.email=t@example.com", *a],
                check=True,
                capture_output=True,
                text=True,
            ).stdout.strip()
            origin, clone = f"{tmp}/origin", f"{tmp}/clone"
            for path in (".github", "frontier/tools", "bench"):
                shutil.copytree(
                    ROOT / path,
                    f"{origin}/{path}",
                    ignore=shutil.ignore_patterns("__pycache__", "results*", "target", "*.bz2"),
                )
            scope = pathlib.Path(origin, ".github/ci_scope.py")
            scope.write_text(
                "import pathlib, sys\nsys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / 'bench'))\n"
                "import ab_recipe_ci\n"
                + scope.read_text().replace("from __future__ import annotations\n", "")
            )
            os.rename(f"{origin}/.github/ci_gate.py", f"{origin}/.github/real_gate.py")
            pathlib.Path(origin, ".github/ci_gate.py").write_text(
                "import sys, real_gate\nrepo, head = sys.argv[7], sys.argv[5]\n"
                "base = real_gate.git(repo, 'rev-parse', head + '^').stdout.decode().strip()\n"
                "sys.exit(0 if real_gate.scope_of(repo, base, head) == {'full': False, 'submit': False} else 1)\n"
            )
            git(tmp, "init", "-q", "-b", "master", origin)
            git(origin, "add", "-Af"), git(origin, "commit", "-qm", "x")
            git(tmp, "clone", "-q", origin, clone)
            pathlib.Path(clone, "docs/notebook").mkdir(parents=True)
            pathlib.Path(clone, "docs/notebook/x.md").write_text("a note\n")
            git(clone, "add", "-A"), git(clone, "commit", "-qm", "note")
            with mock.patch.object(coord, "ROOT", pathlib.Path(clone)):
                self.assertEqual(
                    coord.main(["checks", "--pr", "7", "--sha", git(clone, "rev-parse", "HEAD")]), 0
                )

    def test_checks_runs_masters_gate_and_returns_its_answer(self):
        with tempfile.TemporaryDirectory() as tmp:
            git = lambda where, *a: subprocess.run(
                ["git", "-C", where, "-c", "user.name=T", "-c", "user.email=t@example.com", *a],
                check=True,
                capture_output=True,
            )
            origin, clone = f"{tmp}/origin", f"{tmp}/clone"
            os.makedirs(f"{origin}/.github")
            os.makedirs(f"{origin}/frontier/tools")
            pathlib.Path(origin, "frontier/tools/x.py").touch()
            os.makedirs(f"{origin}/bench")
            pathlib.Path(origin, "bench/x.py").touch()
            script = pathlib.Path(origin, ".github/ci_gate.py")
            git(tmp, "init", "-q", "-b", "master", origin)
            script.write_text("raise SystemExit(0)\n")
            git(origin, "add", "-A"), git(origin, "commit", "-qm", "x")
            git(tmp, "clone", "-q", origin, clone)
            args = ["checks", "--pr", "7", "--sha", HEAD, "--retired", "a/b"]
            with mock.patch.object(coord, "ROOT", pathlib.Path(clone)):
                self.assertEqual(coord.main(args), 0)
                for code in (1, 2):  # moved on master after the clone was made
                    script.write_text(
                        f"import sys\nassert sys.argv[1:6] == ['merge', '--pr', '7', '--sha', '{HEAD}']\n"
                        f"assert sys.argv[-1] == '--retired=a/b'\nraise SystemExit({code})\n"
                    )
                    git(origin, "commit", "-qam", "y")
                    self.assertEqual(coord.main(args), code)
                (
                    git(origin, "rm", "-q", ".github/ci_gate.py"),
                    git(origin, "commit", "-qm", "z", "--allow-empty"),
                )
                with contextlib.redirect_stderr(io.StringIO()):
                    self.assertNotEqual(coord.main(args), 0)


if __name__ == "__main__":
    unittest.main()
