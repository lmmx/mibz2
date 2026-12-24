"""Reconcile reviewed completion grants into a queue-only PR. Never signal or merge.

    python3 frontier/tools/queue_rows.py --preflight PROGRAMME--SLUG=20m [...]
    python3 frontier/tools/queue_rows.py --write PROGRAMME--SLUG=20m [...]
    python3 frontier/tools/queue_rows.py --check PROGRAMME--SLUG=20m [...]
    python3 frontier/tools/queue_rows.py --before-signal PROGRAMME--SLUG=20m
    python3 frontier/tools/queue_rows.py --confirm PROGRAMME--SLUG=20m [...]

Run on a fresh branch from origin/master. Check the committed PR
tree against a new snapshot before merging. Each row carries pin=, claim=, pr=
and review= columns: once merged, the run-signal reconciler treats the row as a
run request and sets its ready tag under the request gates, within minutes of
the merge (bench/run_requests.py, "Queue rows"). --before-signal and --confirm
remain for the manual route and to check the tag. On a collision,
start again on the new master, omitting already landed rows. Never replace the
queue with an older snapshot. The usual release and dispatch gates still apply.
"""

import argparse
import json
import math
import os
import re
import subprocess
import sys
import tempfile

import ci_checks
import experiment_lifecycle as lifecycle
import frontier as f
import workstation_receipts

sys.path.insert(0, str(f.REPO / "bench"))
import ab_recipe_ci


def refuse(message):
    raise SystemExit(f"queue reconciliation refused: {message}")


def git(*args):
    return subprocess.check_output(["git", *args], cwd=f.REPO)


def render(base, rows):
    """Append only. Queue order and every byte of the prior snapshot survive."""
    if not base or not base.endswith(b"\n"):
        refuse("missing or unterminated queue")
    lines = [
        s.strip()
        for s in base.decode().splitlines()
        if s.strip() and not s.lstrip().startswith("#")
    ]
    additions = []
    for cid, recipe, branch, seconds, pin, pr, review in rows:
        if not f.split_investigation(cid) or not f._RECIPE_RE.fullmatch(recipe):
            refuse("invalid investigation or recipe")
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._/-]{0,127}", branch):
            refuse("invalid branch")
        if not re.fullmatch(r"[1-9][0-9]{0,5}[smh]", seconds):
            refuse("invalid duration")
        if not f._FULL_SHA_RE.fullmatch(pin) or any(
            type(i) is not int or i <= 0 for i in (pr, review)
        ):
            refuse("invalid pin or review")
        why = f.queue_row_queue_error(cid, recipe, lines)
        if why:
            refuse(why)
        # pin=, claim=, pr= and review= are the columns the run-signal reconciler reads to
        # treat the merged row as its own run request (bench/run_requests.py, "Queue rows")
        row = (
            f"{recipe}    {branch}    expect={seconds}    pin={pin}    claim={cid}    "
            f"pr={pr}    review={review}    {cid} (#{pr}, review {review})"
        )
        lines.append(row)
        additions.append(row)
    if not additions:
        refuse("no submissions")
    return base + ("\n".join(additions) + "\n").encode()


def legacy_row(row):
    """The row as written before the request columns (rows already landed in that shape)."""
    cid, recipe, branch, seconds, pin, pr, review = row
    return (
        f"{recipe}    {branch}    expect={seconds}    pin={pin}    {cid} (#{pr}, review {review})"
    ).encode()


def verify_landed(base, row):
    """Exactly one matching row, still behind every release and recalibration."""
    expected = render(b"#\n", [row]).splitlines()[-1]
    lines = [
        line for line in base.splitlines() if line.strip() and not line.lstrip().startswith(b"#")
    ]
    actual = [line for line in lines if f.queue_row_queue_error(row[0], row[1], [line.decode()])]
    if actual not in ([expected], [legacy_row(row)]):
        refuse(f"{row[1]}: master lacks the unique submitted row")
    if any(
        line.split()[0].startswith((b"bench-release-", b"bench-recalibrate-"))
        for line in lines[lines.index(actual[0]) + 1 :]
    ):
        refuse(f"{row[1]}: release priority was lost")


def remote_refs():
    return {
        ref: sha
        for sha, ref in (
            line.split() for line in git("ls-remote", "--refs", "origin").decode().splitlines()
        )
    }


def check_refs(refs, master, evidence, grants, confirm, epoch, landed=False):
    if refs.get(f.ADMISSION_REF, "") != epoch:
        refuse("admission changed during the final hold check; refresh and reconcile again")
    if refs.get("refs/heads/master") != master or refs.get("refs/heads/evidence") != evidence:
        refuse("master or evidence moved; refresh and reconcile again")
    for cid, (tip, row) in grants.items():
        _, recipe, branch, _, pin, _, _ = row
        if refs.get("refs/heads/hold/" + cid) != tip:
            refuse(f"{cid}: lease moved")
        if refs.get("refs/heads/" + branch) != pin:
            refuse(f"{recipe}: reviewed branch moved")
        if "refs/tags/hold/" + recipe in refs:
            refuse(f"{recipe}: held")
        ready = refs.get(f"refs/tags/ready/{recipe}")
        receipt = f"refs/tags/run-receipt/{recipe}/{pin}" in refs
        if landed and ready == pin:
            # the reconciler signals a landed row itself (its receipt names the pin), or a
            # manual dispatch already did: nothing remains to dispatch, only to confirm
            print(
                f"{recipe}: ready/{recipe} is at the pin"
                + (" (signalled by the reconciler)" if receipt else "")
            )
            continue
        if receipt:
            refuse(f"{recipe}: already signalled by request")
        if confirm and ready != pin:
            refuse(f"{recipe}: ready tag missing or different")
        if not confirm and ready is not None:
            refuse(f"{recipe}: existing ready tag requires reconciliation")


def get(repo, path):
    data, err = f._github_get(f"repos/{repo}/{path}")
    if err or not isinstance(data, dict):
        refuse(err or f"cannot verify {path}")
    return data


def green(repo, pin, recipe=None):
    """Manual route only. Never infer a runner outage from a red job alone."""
    runs = get(repo, f"commits/{pin}/check-runs?per_page=100")
    if recipe is not None:
        try:
            # Rows created by this tool always use the recipe's default arguments.
            problem = ab_recipe_ci.refusal(f.REPO, pin, recipe, (), lambda: runs)
        except (ValueError, OSError, subprocess.SubprocessError) as e:
            refuse(str(e))
        if problem:
            refuse(problem)
    status = get(repo, f"commits/{pin}/status?per_page=100")
    suites = get(repo, f"commits/{pin}/check-suites?per_page=100")
    actions = [
        s
        for s in ci_checks.complete_items(suites, "check_suites")
        if (s.get("app") or {}).get("slug") == "github-actions"
    ]
    checks = ci_checks.complete_items(runs, "check_runs")
    ci_checks.complete_items(status, "statuses")
    if not checks or any(r.get("head_sha") != pin for r in checks) or status.get("sha") != pin:
        refuse(f"{pin}: absent or mismatched CI")
    # A cancelled duplicate is superseded only by a later success of the same
    # app and name at this very head. Do not suppress real failures.
    winners = {
        (r["app"]["id"], r["name"]): r["id"]
        for r in ci_checks.latest_runs(checks)
        if r.get("status") == "completed"
        and r.get("conclusion") == "success"
        and (r.get("app") or {}).get("id")
        and type(r.get("id")) is int
    }
    required = {"check-commit", "no-ai-attribution"}
    passed, unstarted, superseded = set(), set(), set()
    for run in checks:
        name = run.get("name", "")
        if run.get("status") == "completed" and run.get("conclusion") in (
            "success",
            "neutral",
            "skipped",
        ):
            if name in required and run["conclusion"] != "success":
                refuse(f"{pin}: required check {name} did not succeed")
            if (
                run["conclusion"] == "success"
                and (run.get("app") or {}).get("slug") == "github-actions"
            ):
                passed.add(name)
            continue
        if (
            run.get("status") == "completed"
            and run.get("conclusion") == "cancelled"
            and type(run.get("id")) is int
            and winners.get(((run.get("app") or {}).get("id"), name), -1) > run["id"]
        ):
            superseded.add(run["id"])
            continue
        if (
            run.get("status") == "completed"
            and run.get("conclusion") == "cancelled"
            and name.startswith("macos (")
            and (run.get("app") or {}).get("slug") == "github-actions"
        ):
            job = get(repo, f"actions/jobs/{run['id']}")
            if (
                job.get("id") == run["id"]
                and job.get("head_sha") == pin
                and job.get("name") == name
                and job.get("conclusion") == "cancelled"
                and job.get("runner_id") == 0
                and job.get("steps") == []
            ):
                unstarted.add(run["id"])
                print(f"{pin}: {name}, no runner or steps, OPERATIONS exception {run['id']}")
                continue
        refuse(f"{pin}: check {name} not green")
    # A failed Actions suite is eligible only when the complete job list
    # accounts for that failure by unstarted macOS jobs. Never infer this
    # from a suite colour, a truncated list, or an unrelated cancellation.
    seen = set()
    for suite in actions:
        sid = suite.get("id")
        jobs = [r for r in checks if (r.get("check_suite") or {}).get("id") == sid]
        if (
            type(sid) is not int
            or sid in seen
            or suite.get("head_sha") != pin
            or suite.get("status") != "completed"
            or suite.get("latest_check_runs_count") != len(jobs)
        ):
            refuse(f"{pin}: incomplete or inconsistent Actions suite {sid}")
        seen.add(sid)
        result = suite.get("conclusion")
        if result in ("success", "skipped", "neutral"):
            continue
        cancelled = {r["id"] for r in jobs if r["conclusion"] == "cancelled"}
        if result == "cancelled" and cancelled and cancelled <= superseded | unstarted:
            continue
        if result == "failure" and cancelled and cancelled <= unstarted:
            continue
        refuse(f"{pin}: Actions suite {sid} concluded {result}")
    if not seen or any(
        (r.get("check_suite") or {}).get("id") not in seen
        for r in checks
        if (r.get("app") or {}).get("slug") == "github-actions"
    ):
        refuse(f"{pin}: missing Actions suite")
    eff = ci_checks.effective_status(checks, status, pin)
    if (
        not required <= passed
        or (
            not ci_checks.equivalent_precommit(checks, pin)
            and not any(
                s.get("context") == "pre-commit.ci - pr" and s.get("state") == "success"
                for s in status["statuses"]
            )
        )
        or (eff.get("statuses") and eff.get("state") != "success")
    ):
        refuse(f"{pin}: missing checks or failing status")


def budget(plan, cid, attempts):
    errors = lifecycle.validate_registration(plan)
    if errors or plan.get("investigation") != cid:
        refuse(f"{cid}: wrong or invalid plan {errors}")
    ceiling = lifecycle.investigation_ceiling(attempts, cid)
    limit = plan.get("investigation_budget_seconds")
    spent = lifecycle.investigation_spend(attempts, cid, strict=True)
    if (
        limit is None
        or ceiling not in (None, limit)
        or not math.isfinite(spent)
        or spent < 0
        or spent + plan["budget_seconds"] > limit
    ):
        refuse(f"{cid}: changed or exhausted investigation budget")


def verify(cid, duration, snapshot, evidence, claims, landed, confirm, attempts):
    tip, lease = snapshot.get(cid, (None, {}))
    recipe = lease.get("queue_row")
    if not recipe or f.queue_key(recipe) not in lease.get("owned_paths", []):
        refuse(f"{cid}: no independent grant")
    f.mine(cid, lease["session"], snapshot)
    if f.now() >= f.queue_grant_bound(lease):
        refuse(f"{cid}: grant expired")
    # Reuse the normal verification of quiet, session, scope, programme and flags.
    if f.main(["frontier.py", "verify", cid, "--session", lease["session"]]) != 0:
        refuse(f"{cid}: verification failed")
    pin, pr, review = lease["queue_pin"], lease["queue_pr"], lease["queue_review"]
    if landed:
        path = f.queue_row_proof(cid, recipe, pin, pr, review, claims=claims)
    else:
        path = f.queue_row_grant(cid, recipe, pin, pr, review, claims=claims)["queue_registration"]
    if path != lease["queue_registration"]:
        refuse(f"{cid}: registration changed")
    if not confirm:
        if path.startswith("bench/cooperative/"):
            raw = git("show", f"{pin}:{path}")
            if raw != git("show", f"origin/master:{path}"):
                refuse(f"{cid}: plan differs at the reviewed pin")
            budget(json.loads(raw), cid, attempts)
        if git("ls-tree", "-r", "--name-only", evidence, "--", f"receipts/{recipe}/"):
            refuse(f"{recipe}: prior receipts require readback")
    repo = f.github_repository()
    green(repo, pin, recipe)
    head = get(repo, f"pulls/{pr}")["head"]
    if head["sha"] != pin or head["repo"]["full_name"] != repo:
        refuse(f"#{pr}: changed head")
    return tip, (cid, recipe, head["ref"], duration, pin, pr, review)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    for mode in ("preflight", "write", "check", "before-signal", "confirm"):
        group.add_argument("--" + mode, action="store_true")
    parser.add_argument("requests", nargs="+", metavar="INVESTIGATION=20m")
    args = parser.parse_args()
    git(
        "fetch",
        "-q",
        "--no-tags",
        "origin",
        "+refs/heads/master:refs/remotes/origin/master",
        "+refs/heads/evidence:refs/remotes/origin/evidence",
    )
    master = git("rev-parse", "origin/master").decode().strip()
    evidence = git("rev-parse", "origin/evidence").decode().strip()
    if git("status", "--porcelain", "--untracked-files=no"):
        refuse("commit or preserve local changes first")
    if args.check:
        if f.git("merge-base", "--is-ancestor", master, "HEAD")[0]:
            refuse("queue commit must descend from fresh master")
        if git("diff", "--name-only", master, "HEAD").decode().splitlines() != [f.QUEUE_PATH]:
            refuse("require a queue-only tree at fresh master")
    elif git("rev-parse", "HEAD").decode().strip() != master:
        refuse("start on current master")
    base = git("show", master + ":" + f.QUEUE_PATH)
    snapshot = f.holds()
    attempts, err = workstation_receipts.read(cwd=f.REPO, ref=evidence, days=None)
    if err:
        refuse(err)
    if git("status", "--porcelain", "--untracked-files=all", "--", "frontier/claims"):
        refuse("uncommitted claim data")
    claims = f.load("claims")
    landed = args.before_signal or args.confirm
    grants = {}
    for request in args.requests:
        cid, _, duration = request.partition("=")
        if cid in grants or not f.split_investigation(cid):
            refuse(f"duplicate or invalid investigation {cid}")
        grants[cid] = verify(
            cid, duration, snapshot, evidence, claims, landed, args.confirm, attempts
        )
    rows = [row for _, row in grants.values()]
    if landed:
        for row in rows:
            verify_landed(base, row)
    else:
        proposed = render(base, rows)
    # New independent reservations during the slow proof pass are fine.
    # Fence just the short final conflict check, including maintenance.
    epoch = f.admission_snapshot()
    latest = f.holds()
    check_refs(remote_refs(), master, evidence, grants, args.confirm, epoch, landed)
    for cid in grants:
        lease = snapshot[cid][1]
        f.mine(cid, lease["session"], latest)
        if f.conflicts(cid, lease["owned_paths"], lease["mechanisms"], latest):
            refuse(f"{cid}: conflicting live hold")
        if f.now() >= f.queue_grant_bound(lease):
            refuse(f"{cid}: grant expired")
    if landed:
        state = "and ready tags" if args.confirm else "eligible for signalling"
        print(f"confirmed {len(rows)} exact rows {state} at {master}")
        return
    path = f.REPO / f.QUEUE_PATH
    if args.check:
        if git("show", "HEAD:" + f.QUEUE_PATH) != proposed:
            refuse("committed queue differs from verified append")
    elif args.write:
        with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
            tmp.write(proposed)
        try:
            if path.is_symlink() or path.read_bytes() != base:
                refuse("queue changed locally")
            os.chmod(tmp.name, path.stat().st_mode & 0o777)
            os.replace(tmp.name, path)
        finally:
            if os.path.exists(tmp.name):
                os.unlink(tmp.name)
    print(proposed[len(base) :].decode(), end="")


if __name__ == "__main__":
    main()
