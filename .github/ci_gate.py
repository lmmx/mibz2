#!/usr/bin/env python3
"""The merge gate: is every check that applies to a pull request's exact head validated?

    ci_gate.py merge --pr N --sha SHA --repo DIR    judge the head; exit 0 only if it may merge
    ci_gate.py request --pr N --sha SHA             keep the `ready` label and status truthful (ready.yml)

`.github/coordination/coord.py checks` runs `merge` from a fresh copy of master, never from the
pull request's own files. The `ready` label asks for the heavy checks; it decides nothing here.

ci_checks.json lists each job that a merge needs, and when: `light` on every push, `requested`
when `ready` is added, `requested_by_path` likewise where a changed path matches the workflow's own
filter. A job's condition is `always`, one of ci_scope.py's two answers (`full`, `submit`), or paths.

Each job gets one state, and only the first three let a merge through:
  validated  succeeded in the newest run of its workflow at this exact head, asked for by the label
             now on the pull request, with the workflow and toolchain that master has today
  omitted    the complete diff cannot reach it
  excepted   did not run, and a standing exception says that this merge need not wait for it. It is
             no evidence: it is listed apart, to be named in the squash message
  pending    still queued or running
  never run  no such job at this head, or it was skipped, or its pass is stale or withdrawn
  failed     anything else, a cancelled job included, on every platform
An answer that cannot be read is an error (exit 2), never a pass. An earlier head's pass is never
reused: its inputs would have to be proven identical, and running the check is the simpler proof.

The exceptions (frontier/OPERATIONS.md, "The merge gates"). None covers a check that failed: a
failure at this head, whatever started its run, stands until the same job passes there in this pull
request's own, whatever was re-run, asked for again or unlabelled since. They decide merges only. Workstation admission (bench/run_requests.py) has its
own rules for an exact pin and reads nothing from here.
  macOS       a requested job on a GitHub macOS runner that never got one, or whose setup ended
              before any project step
  queue-only  the diff is bench/workstation-queue.txt alone, and the queue's own test passes here
  blog-only   ordinary blog content, and check_prose.py passes here: `look` and the preview need
              not have finished
"""

import argparse
import contextlib
import datetime as dt
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
REPO = os.environ.get("GITHUB_REPOSITORY") or "lmmx/mibz2"
TABLE = ".github/ci_checks.json"
WORKFLOWS = ".github/workflows/"
TOOLCHAIN = "rust-toolchain.toml"
ADVISORY = "ready.yml"  # runs `request`; neither it nor its status is evidence of anything
STATUS = "ready"  # the status context `request` posts: whether the heavy checks were asked for
PASSES = {"validated", "omitted", "excepted"}
SETS = ("light", "requested", "requested_by_path")
sys.path.insert(0, str(HERE.parent / "frontier" / "tools"))

QUEUE = "bench/workstation-queue.txt"
BLOG = (
    "docs/site/blog/**",
    "docs/site/assets/social/**",
    "docs/scripts/figures_*.py",
    "zensical.toml",
    "frontier/blog/**",
    "frontier/deltas/**",
)
# Steps that only fetch tools or source. Any other name is a project step.
SETUP = re.compile(
    r"Set up job|Complete job|Post .+|Run (actions/(checkout|setup-[\w-]+)|dtolnay/rust-toolchain"
    r"|Swatinem/rust-cache)@\S+"
)
SETUP_INPUTS = {TOOLCHAIN, "pyproject.toml", "Cargo.lock"}
FAILED = {"failure", "timed_out", "action_required", "startup_failure"}


# ---- the judgement: facts in, rows out ----------------------------------------------------------


def when(text):
    return dt.datetime.fromisoformat(text.replace("Z", "+00:00"))


def glob(pattern):
    """A GitHub path filter as a regular expression. Only `*` and `**` are used here."""
    if re.search(r"[?+\[\]]", pattern):
        raise ValueError(f"path filter {pattern!r} uses syntax this gate does not read")
    parts = re.split(r"(\*\*|\*)", pattern)
    return re.compile(
        "".join({"**": ".*", "*": "[^/]*"}.get(p, re.escape(p)) for p in parts) + r"\Z", re.S
    )


def reaches(paths, filters):
    """Whether any path is selected; the last filter that matches a path decides it."""
    rules = [(not f.startswith("!"), glob(f.removeprefix("!"))) for f in filters]
    return any(
        next((keep for keep, rule in reversed(rules) if rule.match(path)), False) for path in paths
    )


def merged_table(tables):
    """{workflow: (set, {job: [conditions]}, {jobs the head no longer lists})}.

    What either side needs is needed, under either side's condition, so a pull request cannot
    drop a check from its own judgement."""
    master, head = tables
    out = {}
    for table in tables:
        for kind in SETS:
            for workflow, jobs in table[kind].items():
                _, conditions, _ = out.setdefault(workflow, (kind, {}, set()))
                for job, condition in jobs.items():
                    conditions.setdefault(job, []).append(condition)
    for kind in SETS:
        for workflow, jobs in master[kind].items():
            now = next((head[k][workflow] for k in SETS if workflow in head[k]), {})
            out[workflow][2].update(set(jobs) - set(now))
    return out


def judge(facts, retired=()):
    """The rows for one head. `facts` is what collect() read; nothing here reads anything."""
    rows = []
    kind_of_diff = facts["diff"]
    for workflow, (kind, jobs, dropped) in merged_table(facts["tables"]).items():

        def row(job, state, why, workflow=workflow):
            rows.append({"check": f"{workflow}/{job}", "state": state, "why": why})

        needed = []
        if kind == "requested_by_path" and not reaches(facts["paths"], facts["filters"][workflow]):
            row("*", "omitted", "no changed path matches the workflow's filter")
            jobs = {}
        for job, conditions in jobs.items():
            if job in dropped and f"{workflow}/{job}" in retired:
                row(job, "omitted", "retired by this pull request, named with --retired")
            elif any(
                c == "always"
                or (reaches(facts["paths"], c) if isinstance(c, list) else facts["scope"][c])
                for c in conditions
            ):
                needed.append(job)
            else:
                row(job, "omitted", "the diff cannot reach it (.github/ci_scope.py)")
        bad = unresolved(facts, workflow, lambda name: not any(names(job, name) for job in needed))
        if bad:
            row("(any run)", "failed", bad)
        if not needed:
            continue
        run, refused = newest_run(facts, workflow, kind)
        if kind_of_diff == "queue-only":
            for job in needed:
                state, why = refused or judge_job(job, run)
                bad = unresolved(facts, workflow, lambda name, job=job: names(job, name))
                if bad:
                    state, why = "failed", bad
                elif state != "validated":
                    state, why = "excepted", f"queue-only: {state}, {why}"
                row(job, state, why)
            continue
        if refused:
            state, why = refused
            for job in needed:
                row(
                    job,
                    state,
                    why
                    + ("; this pull request removes it: see --retired" if job in dropped else ""),
                )
            continue
        excused = {}
        for job in run["jobs"]:
            why = no_mac(facts, workflow, job) or unwatched(facts, workflow, job)
            if why and not unresolved(facts, workflow, lambda name, job=job: name == job["name"]):
                excused[job["name"]] = why
        for job in needed:
            state, why = ("excepted", excused[job]) if job in excused else judge_job(job, run)
            bad = state == "validated" and unresolved(
                facts, workflow, lambda name, job=job: names(job, name)
            )
            row(job, *(("failed", bad) if bad else (state, why)))
        rest = [j for j in run["jobs"] if j["name"] not in excused]
        settled = all(
            j["status"] == "completed" and j["conclusion"] in ("success", "skipped") for j in rest
        )
        if (
            excused
            and settled
            and run["conclusion"] in (None, "success", "failure", "cancelled", "timed_out")
        ):
            row("(run)", "excepted", f"run {run['id']} waits only on what is excepted above")
        elif run["status"] != "completed":
            row("(run)", "pending", f"run {run['id']} is {run['status']}")
        elif run["conclusion"] != "success":
            row("(run)", "failed", f"run {run['id']} concluded {run['conclusion']}")
    state = facts["others"]
    if state != "none":
        rows.append(
            {
                "check": "other checks and statuses at the head",
                "state": {"success": "validated", "failure": "failed"}.get(
                    state,
                    "excepted"
                    if kind_of_diff == "queue-only" and state == "pending"
                    else "pending",
                ),
                "why": state,
            }
        )
    if kind_of_diff in PREREQUISITE:
        rows.append(
            {
                "check": f"{' '.join(PREREQUISITE[kind_of_diff])} at the head, run here",
                "state": "validated" if facts["prerequisite"] is True else "failed",
                "why": f"the {kind_of_diff} exception needs it",
            }
        )
    return rows


def names(listed, name):
    """Whether a job's name is the one a row lists; `(*)` stands for any matrix leg."""
    return name == listed or (
        "(*)" in listed and bool(glob(listed.replace("(*)", "(**)")).match(name))
    )


def before_project(job):
    """Whether a job ended in its setup: some setup step failed, and every project step was skipped."""
    setup = [s for s in job["steps"] if SETUP.fullmatch(s["name"])]
    return any(s["conclusion"] not in ("success", "skipped") for s in setup) and all(
        s["conclusion"] == "skipped" for s in job["steps"] if s not in setup
    )


def no_mac(facts, workflow, job):
    """Why a macOS job is excepted, or None. A project step that ran, or a doubt, is never excepted."""
    on = [label for label in job["labels"] if label.startswith("macos-")]
    # the label must be one that master's own workflow asks for: a pull request cannot name a
    # runner that does not exist and have its job excused for it
    if "macos" not in job["name"] or not on or not set(on) <= facts["macos"].get(workflow, set()):
        return None
    ended = job["status"] == "completed"
    if ended and job["conclusion"] not in FAILED | {"cancelled"}:
        return None
    # a definition that this diff broke can also end with no runner and no steps, as a failure
    edited = {WORKFLOWS + workflow, *SETUP_INPUTS} & set(facts["paths"])
    if not job["runner_id"] and not job["steps"]:
        if edited and job["conclusion"] in FAILED - {"timed_out"}:
            return None
        if ended or job["status"] in ("queued", "waiting", "pending"):
            return f"macOS: no runner took it ({job['conclusion'] or job['status']})"
    elif ended and before_project(job) and not edited:
        return f"macOS: {job['conclusion']} in setup, before any project step"
    return None


def unwatched(facts, workflow, job):
    if (
        (facts["diff"], workflow) == ("blog-only", "site.yml")
        and job["name"] in ("look", "preview")
        and job["status"] != "completed"
    ):
        return f"blog-only: still {job['status']}"
    return None


def unresolved(facts, workflow, wanted):
    """The failure at this head that no later pass of the same job has answered, if there is one.

    Over every run and attempt, asked for or not, whatever started it: a dispatched run, or one
    of another pull request, is no evidence of a pass but its failure is real. Only a pass of
    this pull request's own answers one. Re-running the job, asking again or taking the label
    off does not, until it passes."""
    said = []
    for run in facts["runs"]:
        if run["workflow"] != workflow or run["head_sha"] != facts["head"]:
            continue
        own, called = run["event"] == "pull_request", f"run {run['id']} ({run['event']})"
        for job in run["history"]:
            broke = job["conclusion"] in FAILED or any(
                s["conclusion"] in FAILED for s in job["steps"]
            )
            passed = job["conclusion"] == "success"
            if wanted(job["name"]) and (
                own if passed else broke and not no_mac(facts, workflow, job)
            ):
                said.append(
                    (
                        job["completed_at"] or "~",
                        run["id"],
                        job["attempt"],
                        job["name"],
                        None
                        if passed
                        else f"{job['name']} failed in {called} attempt {job['attempt']} and has not passed since",
                    )
                )
        if run["conclusion"] == "startup_failure" or own and run["conclusion"] == "success":
            said.append(
                (
                    run["created_at"],
                    run["id"],
                    0,
                    "",
                    None if run["conclusion"] == "success" else f"{called} did not start",
                )
            )
    last = {name: why for *_, name, why in sorted(said, key=lambda s: s[:3])}  # by when each ended
    return next((why for why in last.values() if why), None)


def newest_run(facts, workflow, kind):
    """(run, None), or (None, (state, why)) when no run at this head can vouch for anything."""
    asked = kind != "light"
    if asked and facts["asked_at"] is None:
        return None, ("never run", f"not requested: no `{facts['tables'][0]['label']}` label")
    # A run that skipped every job (another label was added) is no run. It hides none either.
    # A dispatched run is no evidence: its author chose its inputs, and it did not test the merge.
    runs = [
        r
        for r in facts["runs"]
        if r["workflow"] == workflow
        and r["event"] == "pull_request"
        and r["head_sha"] == facts["head"]
        and r["conclusion"] != "skipped"
    ]
    if not runs:
        return None, ("never run", "no run of the workflow at this head")
    run = max(runs, key=lambda r: r["id"])
    at, renew = when(run["created_at"]), "ask again" if asked else "merge master and push"
    if asked and at < facts["asked_at"]:
        return None, (
            "never run",
            f"run {run['id']} is older than the request; the new run has not appeared",
        )
    if facts["retargeted_at"] and at <= facts["retargeted_at"]:
        return None, (
            "never run",
            f"run {run['id']} is stale: the base branch changed after it ({renew})",
        )
    if facts["now"] - at > dt.timedelta(days=facts["tables"][0]["max_age_days"]):
        return None, (
            "never run",
            f"run {run['id']} is stale: older than {facts['tables'][0]['max_age_days']} days ({renew})",
        )
    if run["changed"]:
        return None, (
            "never run",
            f"run {run['id']} is stale: master has since changed {', '.join(run['changed'])} "
            "(merge master and push: a run asked for again tests the same base)",
        )
    return run, None


def judge_job(name, run):
    found = [j for j in run["jobs"] if names(name, j["name"])]
    if not found:
        return (
            ("pending", "not started")
            if run["status"] != "completed"
            else ("never run", f"run {run['id']} has no such job")
        )
    for job in found:
        if job["status"] != "completed":
            return "pending", f"{job['name']} is {job['status']}"
    for job in found:
        if job["conclusion"] == "skipped":
            return "never run", f"{job['name']} was skipped though it applies"
        if job["conclusion"] != "success":
            return "failed", f"{job['name']} concluded {job['conclusion']}"
    return "validated", f"run {run['id']} attempt {run['attempt']}"


# ---- reading GitHub and git ---------------------------------------------------------------------


def api(path, method="GET", **fields):
    token = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    if token:
        req = urllib.request.Request(
            f"https://api.github.com/repos/{REPO}/{path}",
            method=method,
            data=json.dumps(fields).encode() if fields else None,
            headers={
                "Accept": "application/vnd.github+json",
                "Content-Type": "application/json",
                "User-Agent": "mibz2-merge-check",
                "Authorization": f"Bearer {token}",
            },
        )
        with urllib.request.urlopen(req, timeout=60) as got:
            text = got.read()
    else:
        argv = ["gh", "api", "-X", method, f"repos/{REPO}/{path}"]
        for key, value in fields.items():
            argv += ["-f", f"{key}={value}"]
        got = subprocess.run(argv, capture_output=True, timeout=60)
        if got.returncode:
            raise OSError(
                f"{method} {path.split('?')[0]}: {got.stderr.decode(errors='replace').strip()[:300]}"
            )
        text = got.stdout
    return json.loads(text) if text.strip() else None


def every(path, key=None):
    """All pages of a listing; refuses one that GitHub does not return whole."""
    out, page = [], 1
    while True:
        got = api(f"{path}{'&' if '?' in path else '?'}per_page=100&page={page}")
        items = got[key] if key else got
        out += items
        if len(items) < 100:
            break
        page += 1
    if key and got["total_count"] != len(out):
        raise ValueError(f"incomplete {key}: {len(out)} of {got['total_count']}")
    return out


def git(repo, *args, check=True):
    got = subprocess.run(["git", "-C", str(repo), *args], capture_output=True)
    if check and got.returncode:
        raise OSError(f"git {args[0]}: {got.stderr.decode(errors='replace').strip()[:300]}")
    return got


def have(repo, commit):
    """Make sure of one commit's tree, whatever the depth of the clone."""
    if git(repo, "cat-file", "-e", f"{commit}^{{commit}}", check=False).returncode:
        git(repo, "fetch", "-q", "--no-tags", "--depth=1", "origin", commit)


def path_filters(text):
    """`on.pull_request.paths` of a workflow file, without a YAML library.

    A trigger without one, or written in a form this does not read, is reached by every change."""
    for heading in ("on:", "  pull_request:", "    paths:"):
        indent = " " * (len(heading) - len(heading.lstrip()) + 1)
        block = re.search(rf"^{heading}[ \t]*(?:#.*)?\n((?:{indent}.*\n|[ \t]*\n)*)", text, re.M)
        if not block:
            return ["**"]
        text = block[1]
    lines = [
        line.strip()
        for line in text.splitlines()
        if line.strip() and not line.strip().startswith("#")
    ]
    items = [
        re.fullmatch(r"""- (?:"([^"]+)"|'([^']+)'|([^\s"'#]+))(?:\s+#.*)?""", line)
        for line in lines
    ]
    return [m[1] or m[2] or m[3] for m in items] if items and all(items) else ["**"]


def mac_labels(text):
    """The macOS runners a workflow uses. Its comments may name others, retired ones included."""
    return set(re.findall(r"macos-[\w.-]+", re.sub(r"(^|\s)#.*", "", text)))


def table_at(repo, commit, fallback):
    got = git(repo, "show", f"{commit}:{TABLE}", check=False)
    if got.returncode == 0:
        return json.loads(got.stdout)
    if git(repo, "ls-tree", commit, "--", TABLE).stdout.strip():
        raise OSError(f"cannot read {TABLE} at {commit[:12]}")
    return fallback  # a branch cut before the table existed


@contextlib.contextmanager
def head_only(repo, head):
    """An empty repository of its own at `head`, which borrows this one's objects."""
    with tempfile.TemporaryDirectory() as tmp:
        git(tmp, "init", "-q")
        objects = (
            git(repo, "rev-parse", "--path-format=absolute", "--git-path", "objects")
            .stdout.decode()
            .strip()
        )
        pathlib.Path(tmp, ".git/objects/info/alternates").write_text(objects + "\n")
        shallow = (
            git(repo, "rev-parse", "--path-format=absolute", "--git-path", "shallow")
            .stdout.decode()
            .strip()
        )
        if os.path.exists(shallow):
            pathlib.Path(tmp, ".git/shallow").write_bytes(pathlib.Path(shallow).read_bytes())
        git(tmp, "update-ref", "--no-deref", "HEAD", head)
        yield pathlib.Path(tmp)


def scope_of(repo, base, head):
    """ci_scope.py's own answer for base..head: this copy of it, run as its workflow job runs it."""
    with head_only(repo, head) as tmp:
        event, out = tmp / "event.json", tmp / "out"
        event.write_text(json.dumps({"before": base}))
        out.touch()
        env = {
            **os.environ,
            "GITHUB_EVENT_NAME": "push",
            "GITHUB_REF": "refs/heads/judged",
            "GITHUB_EVENT_PATH": str(event),
            "GITHUB_OUTPUT": str(out),
        }
        subprocess.run(
            [sys.executable, str(HERE / "ci_scope.py")],
            cwd=tmp,
            env=env,
            stdout=subprocess.DEVNULL,
            check=True,
            timeout=300,
        )
        said = dict(line.split("=", 1) for line in out.read_text().splitlines())
    if set(said) != {"full", "submit"} or not set(said.values()) <= {"true", "false"}:
        raise ValueError("ci_scope.py gave no usable answer")
    # Test's submit job runs for either answer
    return {"full": said["full"] == "true", "submit": "true" in said.values()}


# What each exception needs first. The diff cannot have changed these programs or what they import,
# so what runs here is master's code, over the pull request's text.
PREREQUISITE = {
    "queue-only": ["bench/test_workstation_queue.py"],
    "blog-only": ["docs/scripts/check_prose.py", "--changed"],
}


def diff_kind(repo, base, head, paths):
    """`queue-only`, `blog-only` or None. Both ends of a move are in `paths`."""
    # a file that became a link or a submodule is not the content that an exception is about
    modes = {
        line.split()[1]
        for line in git(repo, "diff", "--raw", "--no-renames", "--no-ext-diff", base, head)
        .stdout.decode(errors="replace")
        .splitlines()
    }
    if paths == [QUEUE] and modes == {"100644"}:
        return "queue-only"
    if not modes <= {"100644", "000000"}:
        return None
    if reaches(paths, ["docs/site/blog/**"]) and all(reaches([p], BLOG) for p in paths):
        return "blog-only"
    return None


def prerequisite(repo, base, head, kind):
    with head_only(repo, head) as tmp:
        git(tmp, "read-tree", "HEAD")
        git(tmp, "checkout-index", "-q", "-a")
        env = {k: v for k, v in os.environ.items() if k not in ("GITHUB_TOKEN", "GH_TOKEN")}
        argv = PREREQUISITE[kind] + ([base] if kind == "blog-only" else [])
        return (
            subprocess.run(
                [sys.executable, *argv],
                cwd=tmp,
                env=env,
                timeout=300,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            ).returncode
            == 0
        )


def label_times(pr, label):
    """(when the label now on the pull request was added, when its base branch last changed)."""
    asked = retargeted = None
    for event in every(f"issues/{pr}/events"):
        if (event.get("label") or {}).get("name") == label and event["event"] in (
            "labeled",
            "unlabeled",
        ):
            asked = when(event["created_at"]) if event["event"] == "labeled" else None
        if event["event"] in (
            "base_ref_changed",
            "automatic_base_change_succeeded",
            "base_ref_force_pushed",
        ):
            retargeted = when(event["created_at"])
    return asked, retargeted


def job_facts(job):
    return {
        **{
            k: job[k]
            for k in ("name", "status", "conclusion", "labels", "runner_id", "completed_at")
        },
        "attempt": job["run_attempt"],
        "steps": [{k: step[k] for k in ("name", "conclusion")} for step in job["steps"] or []],
    }


def runs_at(head):
    return [
        {
            "id": r["id"],
            "workflow": r["path"].split("@")[0].removeprefix(WORKFLOWS),
            "event": r["event"],
            "head_sha": r["head_sha"],
            "status": r["status"],
            "conclusion": r["conclusion"],
            "created_at": r["created_at"],
            "attempt": r["run_attempt"],
            "suite": r["check_suite_id"],
            "bases": {p["number"]: p["base"]["sha"] for p in r["pull_requests"]},
        }
        for r in every(f"actions/runs?head_sha={head}", "workflow_runs")
    ]


def others_at(head, runs, listed):
    """The verdict on every check run and status that no listed workflow accounts for."""
    from ci_checks import complete_items, effective_status
    from continuation import summarise_checks

    checks = every(f"commits/{head}/check-runs?filter=latest", "check_runs")
    status = api(f"commits/{head}/status?per_page=100")
    complete_items(status, "statuses")
    left = [s for s in status["statuses"] if s["context"] != STATUS]
    if len(left) != len(status["statuses"]):  # our own note is no evidence either way
        states = {s["state"] for s in left}
        status = {
            **status,
            "statuses": left,
            "total_count": len(left),
            "state": "failure"
            if states & {"failure", "error"}
            else "pending"
            if states - {"success"}
            else "success",
        }
    status = effective_status(checks, status, head)  # pre-commit.ci's equivalent, as merges read it
    suites = {r["suite"] for r in runs if r["workflow"] in listed or r["workflow"] == ADVISORY}
    rest = [c for c in checks if (c.get("check_suite") or {}).get("id") not in suites]
    if not rest and not status["statuses"] and status["state"] in ("pending", "success"):
        return "none"
    return summarise_checks(rest, status, head)[0]


def collect(repo, pr, sha, pull):
    """Everything judge() needs, read once. `repo` is any clone; its checkout is not looked at."""
    master = git(repo, "rev-parse", "refs/remotes/origin/master").stdout.decode().strip()
    have(repo, sha)
    base = api(f"compare/{master}...{sha}")["merge_base_commit"]["sha"]
    have(repo, base)
    raw = git(repo, "diff", "--name-only", "--no-renames", "--no-ext-diff", "-z", base, sha).stdout
    paths = [os.fsdecode(p) for p in raw.split(b"\0") if p]
    if not paths:
        raise ValueError("the pull request changes nothing")
    mine = json.loads((HERE / "ci_checks.json").read_text())
    tables = [mine, table_at(repo, sha, mine)]
    table = merged_table(tables)
    asked, retargeted = label_times(pr, mine["label"])
    if mine["label"] not in {x["name"] for x in pull["labels"]}:
        asked = None
    elif asked is None:
        raise ValueError("the label is present but its event is not readable")
    filters = {}
    for workflow, (kind, _, _) in table.items():
        if kind == "requested_by_path":
            sides = [
                git(repo, "show", f"{ref}:{WORKFLOWS}{workflow}", check=False)
                for ref in (master, sha)
            ]
            found = [path_filters(s.stdout.decode()) for s in sides if s.returncode == 0]
            if not found:
                raise OSError(f"cannot read {workflow} on either side")
            # each side's filters are an ordered list with its own exclusions: reached by either
            filters[workflow] = max(found, key=lambda f: reaches(paths, f))
    runs = runs_at(sha)
    pushed = min((r["created_at"] for r in runs if r["event"] == "pull_request"), default=None)
    for run in runs:
        run["changed"], run["jobs"], run["history"] = [], [], []
        if run["workflow"] not in table or run["conclusion"] == "skipped":
            continue
        if run["event"] == "pull_request" and run["bases"] and pr not in run["bases"]:
            run["event"] = "another pull request's"
        jobs = every(f"actions/runs/{run['id']}/jobs?filter=latest", "jobs")
        if any(j["head_sha"] != sha for j in jobs):
            raise ValueError(f"run {run['id']} has a job at another head")
        run["jobs"] = [job_facts(j) for j in jobs]
        run["history"] = (
            run["jobs"]
            if run["attempt"] == 1
            else [job_facts(j) for j in every(f"actions/runs/{run['id']}/jobs?filter=all", "jobs")]
        )
        if run["event"] != "pull_request":
            continue  # never evidence of a pass, so what it tested does not matter
        # GitHub merges into the base as it was at the last push, however late the run. A fork's
        # run does not name it: master as it was when the head's first run started.
        tested = (
            run["bases"].get(pr)
            or git(repo, "rev-list", "-1", "--first-parent", f"--before={pushed}", master)
            .stdout.decode()
            .strip()
        )
        if not tested:
            raise ValueError(f"cannot tell what run {run['id']} was tested against")
        have(repo, tested)
        raw = git(
            repo,
            "diff",
            "--name-only",
            "--no-renames",
            tested,
            master,
            "--",
            WORKFLOWS + run["workflow"],
            TOOLCHAIN,
        ).stdout.decode()
        run["changed"] = raw.split()
    kind = diff_kind(repo, base, sha, paths)
    macos = {
        w: mac_labels(git(repo, "show", f"{master}:{WORKFLOWS}{w}", check=False).stdout.decode())
        for w in table
    }
    return {
        "diff": kind,
        "prerequisite": prerequisite(repo, base, sha, kind) if kind else None,
        "macos": macos,
        "head": sha,
        "paths": paths,
        "scope": scope_of(repo, base, sha),
        "tables": tables,
        "filters": filters,
        "asked_at": asked,
        "retargeted_at": retargeted,
        "runs": runs,
        "now": dt.datetime.now(dt.timezone.utc),
        "others": others_at(sha, runs, table),
        "master": master,
    }


def problem(pull, sha):
    if not re.fullmatch(r"[0-9a-f]{40}", sha) or pull["head"]["sha"] != sha:
        return f"{sha} is not the pull request's exact head"
    if pull["state"] != "open":
        return "the pull request is not open"
    if pull["base"]["ref"] != "master":
        return f"the base is {pull['base']['ref']}, not master"
    return None


def merge(repo, pr, sha, retired):
    before = api(f"pulls/{pr}")
    out = {"pr": pr, "head": before["head"]["sha"], "given": sha, "ok": False}
    refused = problem(before, sha)
    if refused:
        return {**out, "refused": refused}
    facts = collect(repo, pr, sha, before)
    rows = judge(facts, retired)
    counts = {}
    for r in rows:
        counts[r["state"]] = counts.get(r["state"], 0) + 1
    out.update(policy=facts["master"], scope=facts["scope"], counts=counts, checks=rows)
    after = api(f"pulls/{pr}")
    gates = [p for p in facts["paths"] if p.startswith((".github/", ".pre-commit"))]
    if gates:
        out["changes_gates"] = (
            gates  # its own runs used its own copies: independent review reads them (C6)
        )
    labels = lambda p: sorted(x["name"] for x in p["labels"])
    if problem(after, sha) or labels(after) != labels(before):
        return {**out, "refused": "the pull request changed while it was judged"}
    worst = [state for state in ("failed", "never run", "pending") if state in counts]
    excepted = [f"{r['check']}: {r['why']}" for r in rows if r["state"] == "excepted"]
    if excepted:
        out["name_in_squash_message"] = excepted
    out["verdict"] = (
        worst[0] if worst else "may merge under an exception" if excepted else "validated"
    )
    out["ok"] = not worst and counts.get("validated", 0) > 0 and set(counts) <= PASSES
    return out


# ---- keeping the request truthful (ready.yml) ---------------------------------------------------


def request(pr, sha):
    """Withdraw a label that asked for an earlier head, stop that head's heavy runs, and post
    whether this head's were asked for. All advice: `merge` reads none of it."""
    table = json.loads((HERE / "ci_checks.json").read_text())
    label, heavy = table["label"], {**table["requested"], **table["requested_by_path"]}
    pull = api(f"pulls/{pr}")
    if pull["state"] != "open" or pull["head"]["sha"] != sha:
        return print(f"#{pr} is no longer open at {sha[:12]}: nothing to do")
    here = [
        r
        for r in runs_at(sha)
        if r["event"] == "pull_request" and (not r["bases"] or pr in r["bases"])
    ]
    asked = label_times(pr, label)[0] if label in {x["name"] for x in pull["labels"]} else None
    first = min(
        (r for r in here if r["workflow"] in {**table["light"], ADVISORY: 0}), key=lambda r: r["id"]
    )
    pushed = when(first["created_at"])
    requested = asked is not None and asked >= pushed
    # Within seconds of the push it may have asked for either head: leave it, and vouch for neither
    if asked and pushed - asked > dt.timedelta(seconds=10):
        api(f"issues/{pr}/labels/{label}", "DELETE")
        print(f"withdrew `{label}`: it asked for an earlier head")
    api(
        f"statuses/{sha}",
        "POST",
        context=STATUS,
        state="success" if requested else "pending",
        description="Heavy checks requested for this head; not a merge verdict"
        if requested
        else f"Heavy checks not requested for this head: add the `{label}` label",
    )
    owner = (pull["head"]["repo"] or {}).get("full_name")
    for state in ("queued", "in_progress"):
        for r in every(f"actions/runs?event=pull_request&status={state}", "workflow_runs"):
            # Older than this head's first run, so never a newer head's
            if (
                r["path"].split("@")[0].removeprefix(WORKFLOWS) in heavy
                and r["head_sha"] != sha
                and r["id"] < first["id"]
                and r["head_branch"] == pull["head"]["ref"]
                and (r["head_repository"] or {}).get("full_name") == owner
                and pr in {p["number"] for p in r["pull_requests"]}
            ):
                api(f"actions/runs/{r['id']}/cancel", "POST")
                print(f"cancelled {r['name']} run {r['id']} at {r['head_sha'][:12]}")


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("merge")
    a.add_argument("--pr", type=int, required=True)
    a.add_argument("--sha", required=True)
    a.add_argument("--repo", required=True)
    a.add_argument(
        "--retired",
        action="append",
        default=[],
        metavar="WORKFLOW/JOB",
        help="a check this pull request removes, once its independent review has named it",
    )
    a = sub.add_parser("request")
    a.add_argument("--pr", type=int, required=True)
    a.add_argument("--sha", required=True)
    args = p.parse_args(argv)
    try:
        if args.cmd == "request":
            request(args.pr, args.sha)
            return 0
        out = merge(args.repo, args.pr, args.sha, args.retired)
    except (
        OSError,
        ValueError,
        KeyError,
        TypeError,
        AttributeError,
        subprocess.SubprocessError,
    ) as e:
        print(json.dumps({"ok": False, "error": f"{type(e).__name__}: {e}"}), file=sys.stderr)
        return 2
    print(json.dumps(out, indent=1))
    return 0 if out["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
