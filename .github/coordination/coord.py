#!/usr/bin/env python3
"""The exact-head merge check (frontier/OPERATIONS.md, "The merge gates").

    head-sha --pr N --sha SHA [--merged]   exit 0 only if SHA is the PR's exact full head;
                                           with --merged, only if the PR is merged at that head
    ready --pr N --sha SHA                 ask for the heavy checks at that head, once GitHub has it:
                                           adds the `ready` label (again, if it is already there)
    checks --pr N --sha SHA                exit 0 only if every check that applies to that head is
                                           validated: .github/ci_gate.py, as master has it now

Exit status: 0 when the check passes, 1 when it does not, 2 on a usage or network error.
Only `ready` changes anything. GitHub is reached through the REST API (GITHUB_TOKEN or GH_TOKEN if
set, else unauthenticated here and `gh` in the gate).

History: until 2 December 2026 this file also routed and audited the coordinator's messages on
the channel PR #145 and the role inboxes (route, verify, check, audit, warn), with the
channel-routing workflow as their tripwire. The coordinator was abolished on 26 November 2026
and #145 retired on 2 December 2026 (issue #2393); that code is in this file's git history.
"""

import argparse
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

REPO = "lmmx/mibz2"
API = f"https://api.github.com/repos/{REPO}"


LABEL = "ready"
ROOT = pathlib.Path(__file__).resolve().parents[2]


def get(url, method="GET", body=None):
    req = urllib.request.Request(
        url,
        method=method,
        data=json.dumps(body).encode() if body else None,
        headers={
            "Accept": "application/vnd.github+json",
            "Content-Type": "application/json",
            "User-Agent": "mibz2-merge-check",
        },
    )
    token = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
    if token:
        req.add_header("Authorization", f"Bearer {token}")
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.load(r)


def head_sha(pr, sha, merged=False):
    """A merge's expected head must be the PR's exact 40-hex head, never a prefix or guess.

    Before a merge this checks the value; it cannot check that the value reached the merge.
    The merge tool takes it as `expectedHeadSha` and silently drops an unknown name such as
    `sha`, which is how #167, #170 and #184-#189 merged with no head check at all. So the
    check runs again after the merge with `merged=True`: it passes only if the PR is merged
    and its head, which GitHub keeps as the merged head, is still exactly `sha`.
    """
    pull = get(f"{API}/pulls/{pr}")
    head = pull["head"]["sha"]
    ok = bool(re.fullmatch(r"[0-9a-f]{40}", sha)) and sha == head
    out = {"pr": pr, "head": head, "given": sha}
    if merged:
        out["merged"] = bool(pull.get("merged"))
        ok = ok and out["merged"]
    out["ok"] = ok
    return out


def gate(pr, sha, retired=()):
    """Judge a head by master's copy of the gate, never this checkout's, which may be old or the PR's."""

    def git(*args):
        return subprocess.run(
            ["git", "-C", str(ROOT), *args], check=True, capture_output=True
        ).stdout

    git("fetch", "-q", "--no-tags", "origin", "+refs/heads/master:refs/remotes/origin/master")
    with tempfile.TemporaryDirectory() as tmp:
        # bench too: ci_scope.py reads the live recipes through bench/ab_recipe_ci.py
        subprocess.run(
            ["tar", "-x", "-C", tmp],
            check=True,
            input=git(
                "archive", "refs/remotes/origin/master", ".github", "frontier/tools", "bench"
            ),
        )
        argv = [
            sys.executable,
            f"{tmp}/.github/ci_gate.py",
            "merge",
            "--pr",
            str(pr),
            "--sha",
            sha,
            "--repo",
            str(ROOT),
        ]
        return subprocess.run(argv + [f"--retired={name}" for name in retired]).returncode


def ready(pr, sha, tries=12, wait=5):
    """Ask for the heavy checks at `sha`. A label added before GitHub has moved the pull request
    to a new push would ask for the old head, so wait for it."""
    for attempt in range(tries):
        out = head_sha(pr, sha)
        if out["ok"] or not re.fullmatch(r"[0-9a-f]{40}", sha):
            break
        if attempt + 1 < tries:
            time.sleep(wait)
    if out["ok"]:
        try:
            get(f"{API}/issues/{pr}/labels/{LABEL}", "DELETE")
        except urllib.error.HTTPError as e:
            if e.code != 404:  # it was not there
                raise
        get(f"{API}/issues/{pr}/labels", "POST", {"labels": [LABEL]})
        out["requested"] = True
    return out


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("head-sha")
    a.add_argument("--pr", type=int, required=True)
    a.add_argument("--sha", required=True)
    a.add_argument(
        "--merged",
        action="store_true",
        help="after the merge: the PR must be merged, at exactly this head",
    )
    a = sub.add_parser("ready")
    a.add_argument("--pr", type=int, required=True)
    a.add_argument("--sha", required=True)
    a = sub.add_parser("checks")
    a.add_argument("--pr", type=int, required=True)
    a.add_argument("--sha", required=True)
    a.add_argument(
        "--retired",
        action="append",
        default=[],
        metavar="WORKFLOW/JOB",
        help="a check this PR removes, once its independent review has named it",
    )
    args = p.parse_args(argv)
    try:
        if args.cmd == "checks":
            return gate(args.pr, args.sha, args.retired)
        out = (
            ready(args.pr, args.sha)
            if args.cmd == "ready"
            else head_sha(args.pr, args.sha, args.merged)
        )
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as e:
        print(json.dumps({"error": str(e)}), file=sys.stderr)
        return 2
    print(json.dumps(out, indent=2))
    return 0 if out["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
