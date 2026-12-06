#!/usr/bin/env python3
"""The exact-head merge check (frontier/OPERATIONS.md, "The merge gates").

    head-sha --pr N --sha SHA [--merged]   exit 0 only if SHA is the PR's exact full head;
                                           with --merged, only if the PR is merged at that head

Exit status: 0 when the check passes, 1 when it does not, 2 on a usage or network error.
Nothing here posts, edits or deletes anything. GitHub reads go through the REST API
(GITHUB_TOKEN if set, else unauthenticated).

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
import sys
import urllib.request

REPO = "lmmx/mibz2"
API = f"https://api.github.com/repos/{REPO}"


def get(url):
    req = urllib.request.Request(url, headers={"Accept": "application/vnd.github+json",
                                               "User-Agent": "mibz2-merge-check"})
    token = os.environ.get("GITHUB_TOKEN")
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


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("head-sha"); a.add_argument("--pr", type=int, required=True)
    a.add_argument("--sha", required=True)
    a.add_argument("--merged", action="store_true",
                   help="after the merge: the PR must be merged, at exactly this head")
    a = sub.add_parser("checks"); a.add_argument("--pr", type=int, required=True)
    a.add_argument("--sha", required=True)
    args = p.parse_args(argv)
    try:
        out = head_sha(args.pr, args.sha, getattr(args, "merged", False))
        if args.cmd == "checks" and out["ok"]:
            sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2]))
            from frontier.tools.continuation import summarise_checks
            from frontier.tools.ci_checks import complete_items
            payload = get(f"{API}/commits/{args.sha}/check-runs?filter=latest&per_page=100")
            runs = complete_items(payload, "check_runs")
            status = get(f"{API}/commits/{args.sha}/status?per_page=100")
            complete_items(status, "statuses")
            out["validation"] = summarise_checks(runs, status, args.sha)[0]
            out["ok"] = out["validation"] == "success"
    except (OSError, ValueError, KeyError) as e:
        print(json.dumps({"error": str(e)}), file=sys.stderr)
        return 2
    print(json.dumps(out, indent=2))
    return 0 if out["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
