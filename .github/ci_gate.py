#!/usr/bin/env python3
"""The merge gate: is every check that applies to a pull request's exact head validated?

    ci_gate.py merge --pr N --sha SHA --repo DIR    judge the head; exit 0 only if it may merge
    ci_gate.py request --pr N --sha SHA             keep the `ready` label and status truthful (ready.yml)

`.github/coordination/coord.py checks` runs `merge` from a fresh copy of master, never from the
pull request's own files. The `ready` label asks for the heavy checks; it decides nothing here.

ci_checks.json lists each job that a merge needs, and when: `light` on every push, `requested`
when `ready` is added, `requested_by_path` likewise where a changed path matches the workflow's own
filter. A job's condition is `always`, one of ci_scope.py's two answers (`full`, `submit`), or paths.

Each job gets one state, and only the first two pass:
  validated  succeeded in the newest run of its workflow at this exact head, asked for by the label
             now on the pull request, with the workflow and toolchain that master has today
  omitted    the complete diff cannot reach it
  pending    still queued or running
  never run  no such job at this head, or it was skipped, or its pass is stale or withdrawn
  failed     anything else, a cancelled job included, on every platform
An answer that cannot be read is an error (exit 2), never a pass. An earlier head's pass is never
reused: its inputs would have to be proven identical, and running the check is the simpler proof.
"""

import argparse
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
PASSES = {"validated", "omitted"}
SETS = ("light", "requested", "requested_by_path")
sys.path.insert(0, str(HERE.parent / "frontier" / "tools"))


# ---- the judgement: facts in, rows out ----------------------------------------------------------


def when(text):
    return dt.datetime.fromisoformat(text.replace("Z", "+00:00"))


def glob(pattern):
    """A GitHub path filter as a regular expression. Only `*` and `**` are used here."""
    if re.search(r"[?+\[\]]", pattern):
        raise ValueError(f"path filter {pattern!r} uses syntax this gate does not read")
    parts = re.split(r"(\*\*|\*)", pattern)
    return re.compile("".join({"**": ".*", "*": "[^/]*"}.get(p, re.escape(p)) for p in parts) + r"\Z", re.S)


def reaches(paths, filters):
    """Whether any path is selected; the last filter that matches a path decides it."""
    rules = [(not f.startswith("!"), glob(f.removeprefix("!"))) for f in filters]
    return any(next((keep for keep, rule in reversed(rules) if rule.match(path)), False) for path in paths)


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
    for workflow, (kind, jobs, dropped) in merged_table(facts["tables"]).items():
        def row(job, state, why, workflow=workflow):
            rows.append({"check": f"{workflow}/{job}", "state": state, "why": why})

        if kind == "requested_by_path" and not reaches(facts["paths"], facts["filters"][workflow]):
            row("*", "omitted", "no changed path matches the workflow's filter")
            continue
        needed = []
        for job, conditions in jobs.items():
            if job in dropped and f"{workflow}/{job}" in retired:
                row(job, "omitted", "retired by this pull request, named with --retired")
            elif any(c == "always" or (reaches(facts["paths"], c) if isinstance(c, list) else facts["scope"][c])
                     for c in conditions):
                needed.append(job)
            else:
                row(job, "omitted", "the diff cannot reach it (.github/ci_scope.py)")
        if not needed:
            continue
        run, refused = newest_run(facts, workflow, kind)
        if refused:
            state, why = refused
            for job in needed:
                row(job, state, why + ("; this pull request removes it: see --retired" if job in dropped else ""))
            continue
        for job in needed:
            row(job, *judge_job(job, run))
        if run["status"] != "completed":
            row("(run)", "pending", f"run {run['id']} is {run['status']}")
        elif run["conclusion"] != "success":
            row("(run)", "failed", f"run {run['id']} concluded {run['conclusion']}")
    state = facts["others"]
    if state != "none":
        rows.append({"check": "other checks and statuses at the head",
                     "state": {"success": "validated", "failure": "failed"}.get(state, "pending"), "why": state})
    return rows


def newest_run(facts, workflow, kind):
    """(run, None), or (None, (state, why)) when no run at this head can vouch for anything."""
    asked = kind != "light"
    if asked and facts["asked_at"] is None:
        return None, ("never run", f"not requested: no `{facts['tables'][0]['label']}` label")
    # A run that skipped every job (another label was added) is no run. It hides none either.
    # A dispatched run is no evidence: its author chose its inputs, and it did not test the merge.
    runs = [r for r in facts["runs"] if r["workflow"] == workflow and r["event"] == "pull_request"
            and r["head_sha"] == facts["head"] and r["conclusion"] != "skipped"]
    if not runs:
        return None, ("never run", "no run of the workflow at this head")
    run = max(runs, key=lambda r: r["id"])
    at, renew = when(run["created_at"]), "ask again" if asked else "merge master and push"
    if asked and at < facts["asked_at"]:
        return None, ("never run", f"run {run['id']} is older than the request; the new run has not appeared")
    if facts["retargeted_at"] and at <= facts["retargeted_at"]:
        return None, ("never run", f"run {run['id']} is stale: the base branch changed after it ({renew})")
    if facts["now"] - at > dt.timedelta(days=facts["tables"][0]["max_age_days"]):
        return None, ("never run", f"run {run['id']} is stale: older than {facts['tables'][0]['max_age_days']} days ({renew})")
    if run["changed"]:
        return None, ("never run", f"run {run['id']} is stale: master has since changed {', '.join(run['changed'])} ({renew})")
    return run, None


def judge_job(name, run):
    pattern = glob(name.replace("(*)", "(**)")) if "(*)" in name else None
    found = [j for j in run["jobs"] if (pattern.match(j["name"]) if pattern else j["name"] == name)]
    if not found:
        return ("pending", "not started") if run["status"] != "completed" else (
            "never run", f"run {run['id']} has no such job")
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
            f"https://api.github.com/repos/{REPO}/{path}", method=method,
            data=json.dumps(fields).encode() if fields else None,
            headers={"Accept": "application/vnd.github+json", "Content-Type": "application/json",
                     "User-Agent": "mibz2-merge-check", "Authorization": f"Bearer {token}"})
        with urllib.request.urlopen(req, timeout=60) as got:
            text = got.read()
    else:
        argv = ["gh", "api", "-X", method, f"repos/{REPO}/{path}"]
        for key, value in fields.items():
            argv += ["-f", f"{key}={value}"]
        got = subprocess.run(argv, capture_output=True, timeout=60)
        if got.returncode:
            raise OSError(f"{method} {path.split('?')[0]}: {got.stderr.decode(errors='replace').strip()[:300]}")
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
    lines = [line.strip() for line in text.splitlines() if line.strip() and not line.strip().startswith("#")]
    items = [re.fullmatch(r"""- (?:"([^"]+)"|'([^']+)'|([^\s"'#]+))(?:\s+#.*)?""", line) for line in lines]
    return [m[1] or m[2] or m[3] for m in items] if items and all(items) else ["**"]


def table_at(repo, commit, fallback):
    got = git(repo, "show", f"{commit}:{TABLE}", check=False)
    if got.returncode == 0:
        return json.loads(got.stdout)
    if git(repo, "ls-tree", commit, "--", TABLE).stdout.strip():
        raise OSError(f"cannot read {TABLE} at {commit[:12]}")
    return fallback  # a branch cut before the table existed


def scope_of(repo, base, head):
    """ci_scope.py's own answer for base..head: this copy of it, run as its workflow job runs it."""
    with tempfile.TemporaryDirectory() as tmp:
        # A repository of its own that borrows the objects: the classifier reads HEAD
        git(tmp, "init", "-q")
        objects = git(repo, "rev-parse", "--path-format=absolute", "--git-path", "objects").stdout.decode().strip()
        pathlib.Path(tmp, ".git/objects/info/alternates").write_text(objects + "\n")
        shallow = git(repo, "rev-parse", "--path-format=absolute", "--git-path", "shallow").stdout.decode().strip()
        if os.path.exists(shallow):
            pathlib.Path(tmp, ".git/shallow").write_bytes(pathlib.Path(shallow).read_bytes())
        git(tmp, "update-ref", "--no-deref", "HEAD", head)
        event, out = pathlib.Path(tmp, "event.json"), pathlib.Path(tmp, "out")
        event.write_text(json.dumps({"before": base}))
        out.touch()
        env = {**os.environ, "GITHUB_EVENT_NAME": "push", "GITHUB_REF": "refs/heads/judged",
               "GITHUB_EVENT_PATH": str(event), "GITHUB_OUTPUT": str(out)}
        subprocess.run([sys.executable, str(HERE / "ci_scope.py")], cwd=tmp, env=env,
                       stdout=subprocess.DEVNULL, check=True, timeout=300)
        said = dict(line.split("=", 1) for line in out.read_text().splitlines())
    if set(said) != {"full", "submit"} or not set(said.values()) <= {"true", "false"}:
        raise ValueError("ci_scope.py gave no usable answer")
    # Test's submit job runs for either answer
    return {"full": said["full"] == "true", "submit": "true" in said.values()}


def label_times(pr, label):
    """(when the label now on the pull request was added, when its base branch last changed)."""
    asked = retargeted = None
    for event in every(f"issues/{pr}/events"):
        if (event.get("label") or {}).get("name") == label and event["event"] in ("labeled", "unlabeled"):
            asked = when(event["created_at"]) if event["event"] == "labeled" else None
        if event["event"] == "base_ref_changed":
            retargeted = when(event["created_at"])
    return asked, retargeted


def runs_at(head):
    return [{"id": r["id"], "workflow": r["path"].split("@")[0].removeprefix(WORKFLOWS), "event": r["event"],
             "head_sha": r["head_sha"], "status": r["status"], "conclusion": r["conclusion"],
             "created_at": r["created_at"], "attempt": r["run_attempt"], "suite": r["check_suite_id"],
             "bases": {p["number"]: p["base"]["sha"] for p in r["pull_requests"]}}
            for r in every(f"actions/runs?head_sha={head}", "workflow_runs")]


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
        status = {**status, "statuses": left, "total_count": len(left), "state":
                  "failure" if states & {"failure", "error"} else "pending" if states - {"success"} else "success"}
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
            sides = [git(repo, "show", f"{ref}:{WORKFLOWS}{workflow}", check=False) for ref in (master, sha)]
            found = [path_filters(s.stdout.decode()) for s in sides if s.returncode == 0]
            if not found:
                raise OSError(f"cannot read {workflow} on either side")
            # each side's filters are an ordered list with its own exclusions: reached by either
            filters[workflow] = max(found, key=lambda f: reaches(paths, f))
    runs = runs_at(sha)
    for run in runs:
        run["changed"], run["jobs"] = [], []
        if run["workflow"] not in table or run["conclusion"] == "skipped":
            continue
        if run["event"] == "pull_request" and run["bases"] and pr not in run["bases"]:
            run["event"] = "another pull request's"
            continue
        jobs = every(f"actions/runs/{run['id']}/jobs?filter=latest", "jobs")
        if any(j["head_sha"] != sha for j in jobs):
            raise ValueError(f"run {run['id']} has a job at another head")
        run["jobs"] = [{k: j[k] for k in ("name", "status", "conclusion")} for j in jobs]
        tested = run["bases"].get(pr) or git(  # a fork's run does not say: master as it then was
            repo, "rev-list", "-1", "--first-parent", f"--before={run['created_at']}", master).stdout.decode().strip()
        if not tested:
            raise ValueError(f"cannot tell what run {run['id']} was tested against")
        have(repo, tested)
        raw = git(repo, "diff", "--name-only", "--no-renames", tested, master, "--",
                  WORKFLOWS + run["workflow"], TOOLCHAIN).stdout.decode()
        run["changed"] = raw.split()
    return {"head": sha, "paths": paths, "scope": scope_of(repo, base, sha), "tables": tables,
            "filters": filters, "asked_at": asked, "retargeted_at": retargeted, "runs": runs,
            "now": dt.datetime.now(dt.timezone.utc), "others": others_at(sha, runs, table), "master": master}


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
        out["changes_gates"] = gates  # its own runs used its own copies: independent review reads them (C6)
    names = lambda p: sorted(x["name"] for x in p["labels"])
    if problem(after, sha) or names(after) != names(before):
        return {**out, "refused": "the pull request changed while it was judged"}
    worst = [state for state in ("failed", "never run", "pending") if state in counts]
    out["verdict"] = worst[0] if worst else "validated"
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
    here = [r for r in runs_at(sha) if r["event"] == "pull_request" and (not r["bases"] or pr in r["bases"])]
    asked = label_times(pr, label)[0] if label in {x["name"] for x in pull["labels"]} else None
    first = min((r for r in here if r["workflow"] in {**table["light"], ADVISORY: 0}), key=lambda r: r["id"])
    pushed = when(first["created_at"])
    requested = asked is not None and asked >= pushed
    # Within seconds of the push it may have asked for either head: leave it, and vouch for neither
    if asked and pushed - asked > dt.timedelta(seconds=10):
        api(f"issues/{pr}/labels/{label}", "DELETE")
        print(f"withdrew `{label}`: it asked for an earlier head")
    api(f"statuses/{sha}", "POST", context=STATUS, state="success" if requested else "pending",
        description="Heavy checks requested for this head; not a merge verdict" if requested
        else f"Heavy checks not requested for this head: add the `{label}` label")
    owner = (pull["head"]["repo"] or {}).get("full_name")
    for state in ("queued", "in_progress"):
        for r in every(f"actions/runs?event=pull_request&status={state}", "workflow_runs"):
            # Older than this head's first run, so never a newer head's
            if (r["path"].split("@")[0].removeprefix(WORKFLOWS) in heavy and r["head_sha"] != sha
                    and r["id"] < first["id"] and r["head_branch"] == pull["head"]["ref"]
                    and (r["head_repository"] or {}).get("full_name") == owner
                    and pr in {p["number"] for p in r["pull_requests"]}):
                api(f"actions/runs/{r['id']}/cancel", "POST")
                print(f"cancelled {r['name']} run {r['id']} at {r['head_sha'][:12]}")


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("merge")
    a.add_argument("--pr", type=int, required=True)
    a.add_argument("--sha", required=True)
    a.add_argument("--repo", required=True)
    a.add_argument("--retired", action="append", default=[], metavar="WORKFLOW/JOB",
                   help="a check this pull request removes, once its independent review has named it")
    a = sub.add_parser("request")
    a.add_argument("--pr", type=int, required=True)
    a.add_argument("--sha", required=True)
    args = p.parse_args(argv)
    try:
        if args.cmd == "request":
            request(args.pr, args.sha)
            return 0
        out = merge(args.repo, args.pr, args.sha, args.retired)
    except (OSError, ValueError, KeyError, TypeError, AttributeError, subprocess.SubprocessError) as e:
        print(json.dumps({"ok": False, "error": f"{type(e).__name__}: {e}"}), file=sys.stderr)
        return 2
    print(json.dumps(out, indent=1))
    return 0 if out["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
