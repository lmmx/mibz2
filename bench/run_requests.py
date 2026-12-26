#!/usr/bin/env python3
"""Run requests: workstation ready signals published as lightweight refs, reconciled by a
trusted job into the ready/<recipe> and hold/<recipe> tags the deployed runner already reads.

Any participant that can push a branch can ask for a run of a frozen, reviewed, green recipe
under the 9 November standing authorisation, with no interactive workflow dispatch, no pull
request and no master commit per signal:

    python3 bench/run_requests.py publish --recipe R --sha S --branch B \
        --claim C --session X --pr N --review ID [--supersedes OLD]
    python3 bench/run_requests.py publish --action hold --recipe R
    python3 bench/run_requests.py withdraw refs/heads/run-request/R/ID

A request is one commit on refs/heads/run-request/<recipe>/<12 hex> holding request.toml. It
confers no authority. The reconciler (`reconcile --apply`, run only from the default branch by
.github/workflows/run-signal.yml on a schedule) reads every request as untrusted data and sets
ready/<recipe> only when, at that moment, all of these hold:

  - the request parses strictly (known keys, bounded size, safe identifiers) and its ref names
    the same recipe; it is under 72 hours old and not withdrawn;
  - the default branch's bench/workstation-queue.txt lists the recipe on that branch;
  - the default branch's claim C is a queue claim (mechanism workstation-queue, or it owns the
    queue file) whose text names the recipe, with status open or review and nothing needing
    Louis; hold/C is live, unreleased, with session X. Or C is an investigation
    PROGRAMME--SLUG (bench/cooperative/LIFECYCLE.md section 3): the programme card is open or
    review without needing Louis, hold/C is live with session X, and the plan
    bench/cooperative/<recipe>.json at S is an admissible registration of investigation C whose
    budget fits what the investigation has left (its receipts' spend on origin/evidence);
  - S is on origin's B; PR N is open or merged, its head exactly S on this repository's B;
    review ID is at S and no review at S requests changes;
  - the workstation would admit S, by its own check (bench/ab_recipe_ci.py): for a recipe with a
    validator, S carries the recipe's queue row and the validator passed there;
  - green as CLAUDE.md defines it: every check run on S passed or was skipped, the required
    checks (check-commit, no-ai-attribution) and pre-commit.ci's status have reported success
    (or, by frontier/tools/ci_checks.py's exact-head equivalence, the repository's own
    `pre-commit (all files)` Actions check succeeded at S, and no other status failed),
    and every Actions workflow on S has finished. Not waited for: a macOS job still waiting for
    a runner, and a cancelled run whose same-named twin passed. A macOS job that started,
    timed out or was cancelled holds (fail closed: use manual dispatch);
  - hold/<recipe> is not set; ready/<recipe> is unset, already S, or exactly SUPERSEDES;
  - no receipt run-receipt/<recipe>/<S> exists, and the request is not older than the
    recipe's latest receipt (so a request can't revive a run or hold after it was cleared).

Activation is one atomic push of ready/<recipe> (leased on its old value) and the annotated
receipt run-receipt/<recipe>/<S>. The receipt is the tombstone: once a run has been signalled
from a request, no request (old, replayed or new) signals that recipe at that commit again,
even after ready/<recipe> is cleared. A deliberate repeat at the same commit still goes
through the manual dispatch of run-signal.yml, with a delta saying why. A hold request needs
only a queued recipe (it can only stop work) and leaves run-receipt/<recipe>/hold-<request
commit>, so a manual clear is never undone by the same request. Withdrawal only stops a
request not yet acted on; an activated run is stopped by a hold. Nothing here executes request
content, checks out a candidate or interpolates request text into a shell.

Queue rows (claim queue-row-signal): each row of the default branch's queue that carries
pin=, claim=, pr= and review= columns is also a run request, decided after the explicit
requests by the same gates and the same leased activation and receipt ("Queue rows" below;
docs/ops/run-requests.md). A pinned row left more than 20 minutes without ready/<recipe> at its
pin is recorded, with its failing gate and the fix, on refs/heads/queue-watch for
`frontier.py brief`. run-signal.yml also runs the reconciler on pushes to the default branch
that change the queue.

The exploratory lane (owner sign-off, 21 December 2026; bench/exploratory.py, frontier/OPERATIONS.md):
a queue row that carries `lane=exploratory` and `claim=` (and no pr= or review=) is decided by the
row gates above with these changes, and only these: the pull request, review and CI gates are
replaced by the lane's own two. The pin's diff against its merge-base with the default branch
touches nothing in src/, Cargo.toml or Cargo.lock (and what builds them), and the exploratory-check
workflow has set exploratory-ok/<recipe>/<pin> after the recipe resolved and its own
validate-bench-* recipe passed. The claim, its live exclusive hold, flags, the queue and release
references, tombstones and the one-signal-per-pin rule are unchanged, and the receipt is labelled
`lane: exploratory`. Such a run is never acceptance or adoption evidence.
"""

from __future__ import annotations

import argparse
import dataclasses
import datetime as dt
import itertools
import json
import math
import os
import pathlib
import re
import secrets
import subprocess
import sys
import tomllib
import urllib.error
import urllib.request

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))  # for a caller that loads this file by path
import exploratory  # noqa: E402

RECIPE = re.compile(r"^[a-z0-9][a-z0-9-]{0,63}$")
SHA = re.compile(r"^[0-9a-f]{40}$")
BRANCH = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._/-]{0,127}$")
CLAIM = re.compile(r"^[a-z0-9][a-z0-9-]{0,79}$")
SESSION = re.compile(r"^[0-9a-f]{8,64}$")
REQUEST_REF = re.compile(r"^refs/heads/run-request/([a-z0-9][a-z0-9-]{0,63})/([0-9a-f]{12})$")
# a release reference named in a queue row's args= (v0.5.28, py-0.5.27): such a tag must be pinned
# by a refs= column, name@<40 hex peeled commit>, and exist on origin at that commit
RELEASE_REF = re.compile(r"^(?:[a-z]+-)?v?\d+\.\d+\.\d+(?:[-.][0-9A-Za-z.]+)*$")
FULL_SHA = re.compile(r"^[0-9a-f]{40}$")
REF_PIN = re.compile(r"^([A-Za-z0-9][A-Za-z0-9._-]{0,63})@([0-9a-f]{40})$")
# a queue row on the default branch that names its pin, claim, pull request and review as
# columns (queue_rows.py writes them) is itself a run request: see "Queue rows" below
ROW_COLUMN = re.compile(r"^([a-z]+)=(\S*)$")
POSITIVE = re.compile(r"^[1-9][0-9]{0,14}$")
# rows written before the columns: queue_rows.py's `CID (#N, review M)` right after the
# columns, and the hand-written `(claim C, #N at <pin prefix>, review M)`
LEGACY_ROW = re.compile(
    r"^([a-z0-9][a-z0-9-]*--[a-z0-9][a-z0-9-]*) \(#([1-9][0-9]{0,8}), review ([1-9][0-9]{0,14})\)"
)
LEGACY_HAND = re.compile(
    r"\(claim ([a-z0-9][a-z0-9-]{0,79}), #([1-9][0-9]{0,8}) at ([0-9a-f]{7,40}), "
    r"review ([1-9][0-9]{0,14})[;)]"
)
WATCH_REF = "refs/heads/queue-watch"
WATCH_FILE = "watch.json"
WATCH_AFTER = dt.timedelta(minutes=20)
BLAME_WINDOW = dt.timedelta(days=3)
MAX_BYTES = 4096
MAX_AGE = dt.timedelta(hours=72)
MAX_SKEW = dt.timedelta(minutes=10)
READY_KEYS = {
    "version",
    "action",
    "recipe",
    "sha",
    "branch",
    "claim",
    "session",
    "pr",
    "review",
    "created",
}
OPTIONAL_KEYS = {"supersedes", "note"}
HOLD_KEYS = {"version", "action", "recipe", "created"}
WITHDRAW_KEYS = {"version", "action", "recipe", "created"}
PASSED = {"success", "neutral", "skipped"}
# CLAUDE.md: a macOS job waiting for a runner never holds a merge; one that started and then
# failed, timed out or was cancelled may be a real result, so it holds (fail closed)
MACOS_WAITING = {"queued", "waiting", "pending", "requested"}
# a head is green only once these have reported: absent is not green
REQUIRED_CHECKS = {"check-commit", "no-ai-attribution"}
REQUIRED_STATUSES = {"pre-commit.ci - pr"}
CLAIM_OK = {"open", "review"}


TOOLS = pathlib.Path(__file__).resolve().parent.parent / "frontier" / "tools"


def _tool(name):
    """A frontier/tools module of this checkout (the default branch's, in the reconciler)."""
    import importlib.util

    mod = sys.modules.get(name)
    if mod is None:
        spec = importlib.util.spec_from_file_location(name, TOOLS / f"{name}.py")
        mod = importlib.util.module_from_spec(spec)
        sys.modules[name] = mod
        spec.loader.exec_module(mod)
    return mod


class Unavailable(Exception):
    """A remote read failed: the request is refused this time and looked at again next time."""


class Refused(Exception):
    pass


# the fix the watchdog names for each gate a queue row can fail
FIXES = {
    "row-fields": "give the row pin=<40 hex> claim=<id> pr=<n> review=<id> columns "
    "(queue_rows.py writes them) in a queue-only PR; an exploratory row is pin=<40 hex> "
    "claim=<id> lane=exploratory, with no pr= or review=",
    "duplicate-row": "leave one row for the recipe on master",
    "hold": "hold/<recipe> is deliberate: clear it with run-signal.yml signal=clear only once "
    "the run should go ahead",
    "release-refs": "publish the release tag at the commit refs= pins, or correct refs=",
    "claim": "name in claim= a workstation queue claim (a run card with mechanism "
    "workstation-queue or owning the queue file) whose text names the recipe, or an investigation "
    "PROGRAMME--SLUG; reopen the claim or settle its needs_louis",
    "registration": "register bench/cooperative/<recipe>.json for the investigation at the pin, "
    "within its remaining budget",
    "receipt": "the pin was signalled before and cleared: a deliberate repeat is a manual "
    "run-signal.yml ready dispatch with a delta saying why; otherwise re-pin or remove the row",
    "flag": "resolve the open flag that names the claim, recipe or its paths",
    "lease": "renew hold/<claim> (frontier.py renew <claim> --session S) or reacquire it",
    "branch": "push the pin to the row's branch, or correct the row's branch or pin",
    "pr": "re-pin the row at the PR's current head with a fresh review, or reopen the PR",
    "review": "post an exact-head review at the pin and address any changes requested",
    "admission": "the workstation would refuse this pin: put the recipe's live row in the queue "
    "file on its own branch, let ab-recipe-validation pass at that head, get an exact-head review "
    "and re-pin the row",
    "ci": "wait for or fix CI at the pin (rerun failed jobs where the failure is spurious)",
    "ready-moved": "ready/<recipe> is at another commit: after checking that run, dispatch "
    "run-signal.yml ready at the pin, or publish a request with supersedes",
    "exploratory-claim": "an exploratory row names a plain workstation queue claim (mechanism "
    "workstation-queue, its text naming the recipe), not an investigation: a cooperative plan is "
    "not part of the lane",
    "exploratory-diff": "keep the pin's diff off src/, Cargo.toml and Cargo.lock, or take the "
    "production lane (drop lane=exploratory and add pr= and review=)",
    "exploratory-check": "dispatch the Exploratory check workflow with the recipe and the pin; it "
    "sets exploratory-ok/<recipe>/<pin> once the recipe resolves and its validate-bench-* recipe "
    "passes, and the next reconcile signals the row",
    "unavailable": "a read failed; the next pass retries (check the Run signal workflow if it "
    "persists)",
}


class Gate(Refused):
    """A queue row's refusal, named by the gate that failed, for the watchdog."""

    def __init__(self, gate, reason):
        super().__init__(reason)
        self.gate = gate


def _gated(gate, fn, *args):
    try:
        return fn(*args)
    except Gate:
        raise
    except Refused as e:
        raise Gate(gate, str(e)) from None


@dataclasses.dataclass
class Decision:
    ref: str
    recipe: str
    outcome: str  # activated | eligible | done | withdrawn | refused
    reason: str = ""
    gate: str = ""  # a queue row's failing gate (refused rows only)

    def line(self):
        return f"{self.outcome:<9} {self.ref}{': ' + self.reason if self.reason else ''}"


def _toml(text, what):
    """Parse TOML read from origin (a lease any agent can push, a claim): bad data refuses."""
    try:
        table = tomllib.loads(text)
    except (tomllib.TOMLDecodeError, TypeError, ValueError):
        raise Refused(f"{what} is not valid TOML") from None
    return table


def render(fields: dict) -> str:
    """request.toml: one `key = value` line per field; strings JSON-quoted (valid TOML)."""
    return "".join(f"{k} = {json.dumps(v)}\n" for k, v in fields.items() if v is not None)


# ---------------------------------------------------------------- git and the GitHub API


def _git(cwd, *args, input=None, env=None, check=True):
    p = subprocess.run(
        ["git", *args],
        cwd=cwd,
        input=input,
        text=True,
        capture_output=True,
        env={**os.environ, **(env or {})},
    )
    if check and p.returncode:
        raise Unavailable(f"git {' '.join(args[:2])}: {p.stderr.strip()[:300]}")
    return p


class GitHubAPI:
    def __init__(self, token: str, base="https://api.github.com"):
        self.token, self.base = token, base

    def get(self, path):
        req = urllib.request.Request(
            f"{self.base}/{path}",
            headers={
                "Authorization": f"Bearer {self.token}",
                "Accept": "application/vnd.github+json",
                "X-GitHub-Api-Version": "2022-11-28",
                "User-Agent": "run-requests",
            },
        )
        try:
            with urllib.request.urlopen(req, timeout=30) as r:
                return json.load(r)
        except (urllib.error.URLError, TimeoutError, ValueError) as e:
            raise Unavailable(f"GitHub API {path.split('?')[0]}: {e}") from e


class World:
    """Everything the reconciler reads: origin's refs and default branch (git), and the GitHub
    API (pull requests, reviews, checks). Request content is only ever read as a blob."""

    def __init__(self, remote, repo, api, cwd, default="master"):
        self.remote, self.repo, self.api, self.cwd, self.default = remote, repo, api, cwd, default
        self._tags = None
        self._fetch(f"+refs/heads/{default}:refs/reconcile/default")

    def _fetch(self, *refspecs):
        _git(self.cwd, "fetch", "-q", "--no-tags", self.remote, *refspecs)

    def _show(self, rev, path, limit=1 << 20):
        ls = _git(self.cwd, "ls-tree", "-l", rev, "--", path, check=False)
        if ls.returncode or not ls.stdout.strip():
            return None
        lines = ls.stdout.splitlines()
        if len(lines) != 1:
            return None
        head_meta, _, entry_path = lines[0].partition("\t")
        parts = head_meta.split()
        if len(parts) != 4 or parts[0] not in ("100644", "100755") or parts[1] != "blob":
            return None
        if entry_path != path or not parts[3].isdigit() or int(parts[3]) > limit:
            return None
        p = _git(self.cwd, "cat-file", "blob", parts[2], check=False)
        return p.stdout if p.returncode == 0 else None

    # requests
    def requests(self):
        out = _git(self.cwd, "ls-remote", self.remote, "refs/heads/run-request/*").stdout
        refs = [line.split("\t")[1] for line in out.splitlines() if "\t" in line]
        refs = sorted(r for r in refs if REQUEST_REF.match(r))
        refspecs = [
            f"+{r}:refs/reconcile/request/{r[len('refs/heads/run-request/') :]}" for r in refs
        ]
        for i in range(0, len(refspecs), 100):
            self._fetch(*refspecs[i : i + 100])
        found = []
        for ref in refs:
            local = "refs/reconcile/request/" + ref[len("refs/heads/run-request/") :]
            p_meta = _git(self.cwd, "show", "-s", "--format=%H %ct", local, check=False)
            meta = p_meta.stdout.split() if p_meta.returncode == 0 else []
            if len(meta) != 2 or not meta[1].isdigit():
                found.append((ref, "", dt.datetime.fromtimestamp(0, dt.timezone.utc), None))
                continue
            text = self._show(local, "request.toml", MAX_BYTES)
            found.append(
                (ref, meta[0], dt.datetime.fromtimestamp(int(meta[1]), dt.timezone.utc), text)
            )
        return sorted(found, key=lambda r: (r[2], r[0]))

    # the default branch
    def queue(self):
        text = self._show("refs/reconcile/default", "bench/workstation-queue.txt") or ""
        entries = {}
        for line in text.splitlines():
            parts = line.split()
            if parts and not line.startswith("#") and len(parts) >= 2:
                entries.setdefault(parts[0], parts[1])
        return entries

    def queue_rows(self, recipe):
        """Every queue row of the recipe on the default branch: (branch, args, refs), where args
        and refs are the comma lists of their columns (the columns are in the third to sixth
        fields, beside expect=, ahead of the free description)."""
        text = self._show("refs/reconcile/default", "bench/workstation-queue.txt") or ""
        rows = []
        for line in text.splitlines():
            parts = line.split()
            if len(parts) < 2 or line.lstrip().startswith("#") or parts[0] != recipe:
                continue
            col = {}
            for field in parts[2:6]:
                key, eq, value = field.partition("=")
                if eq and key in ("args", "refs") and value and key not in col:
                    col[key] = value.split(",")
            rows.append((parts[1], col.get("args", []), col.get("refs", [])))
        return rows

    def queue_text(self):
        return self._show("refs/reconcile/default", "bench/workstation-queue.txt") or ""

    def row_times(self, now):
        """{queue line number (1-based): when that line reached the default branch}, from blame
        over a bounded window; a line older than the window maps to None (known to be old)."""
        return blame_times(self.cwd, "refs/reconcile/default", now)

    def watch_record(self):
        """(tip, record) of origin's queue watch, ('', None) when there is none yet."""
        p = _git(
            self.cwd, "fetch", "-q", "--no-tags", self.remote,
            f"+{WATCH_REF}:refs/reconcile/watch", check=False,
        )
        if p.returncode:
            if "couldn't find remote ref" in p.stderr:
                return "", None
            raise Unavailable(f"queue watch: {p.stderr.strip()[:200]}")
        tip = _git(self.cwd, "rev-parse", "refs/reconcile/watch").stdout.strip()
        text = self._show("refs/reconcile/watch", WATCH_FILE, 1 << 16)
        try:
            return tip, json.loads(text) if text else None
        except ValueError:
            return tip, None

    def write_watch(self, record, tip, now):
        """Append one commit holding the record to origin's queue watch (a fast-forward, never
        forced; a lost race leaves the newer record and is reported, not retried)."""
        text = json.dumps(record, indent=1, sort_keys=True) + "\n"
        env = {
            "GIT_AUTHOR_DATE": now.isoformat(), "GIT_COMMITTER_DATE": now.isoformat(),
            "GIT_AUTHOR_NAME": "run-requests", "GIT_AUTHOR_EMAIL": "run-requests@users.noreply.github.com",
            "GIT_COMMITTER_NAME": "run-requests",
            "GIT_COMMITTER_EMAIL": "run-requests@users.noreply.github.com",
        }
        blob = _git(self.cwd, "hash-object", "-w", "--stdin", input=text).stdout.strip()
        tree = _git(self.cwd, "mktree", input=f"100644 blob {blob}\t{WATCH_FILE}\n").stdout.strip()
        parent = ["-p", tip] if tip else []
        commit = _git(
            self.cwd, "commit-tree", tree, *parent, "-m", "queue watch", env=env
        ).stdout.strip()
        _git(self.cwd, "push", "-q", f"--force-with-lease={WATCH_REF}:{tip}", self.remote,
             f"{commit}:{WATCH_REF}")
        return commit

    def resolve_tag(self, name):
        """The commit an origin tag peels to, '' when it is absent. A failed read is Unavailable,
        never absent, so the gate cannot pass on an origin it could not read."""
        full = f"refs/tags/{name}"
        p = _git(self.cwd, "ls-remote", "--tags", self.remote, full, full + "^{}", check=False)
        if p.returncode:
            raise Unavailable(
                f"could not read tag {name} on {self.remote}: {p.stderr.strip()[:200]}"
            )
        plain = peeled = ""
        for line in p.stdout.splitlines():
            sha, _, ref = line.partition("\t")
            if ref == full:
                plain = sha
            elif ref == full + "^{}":
                peeled = sha
        return peeled or plain

    def runner_lane(self, recipe):
        """The recipe's lane by the waiter's own check, which refuses mixed or unknown lanes."""
        try:
            return exploratory.lane_of(self.queue_text(), recipe)
        except exploratory.Refusal as e:
            raise Refused(str(e)) from None

    def runner_entries(self, recipe):
        """The distinct (branch, arguments) entries of a production recipe that the runner can
        run. The runner's own commands read them (RUNNER_ENTRIES), so that no second parser can
        disagree; equal rows are one entry. An args= column that the runner would drop without a
        word is refused."""
        lane = self.runner_lane(recipe)
        if lane != exploratory.PRODUCTION:
            raise Refused(f"{recipe}'s queue row is in the {lane} lane, not production")
        text = self.queue_text()
        for line in text.splitlines():
            fields = re.split(r"[ \t]+", line.strip(" \t"))
            columns = list(itertools.takewhile(COLUMN.match, fields[2:]))
            if fields[0] == recipe and any(c.startswith("args=") for c in columns[2:]):
                raise Refused(
                    f"{recipe}'s queue row has args= where the runner does not read it: "
                    "make it the third or fourth field"
                )
        rows = []
        for entry in runner_read(text):
            if entry[0] == recipe and entry[1:] not in rows:
                rows.append(entry[1:])
        return rows

    def admission_refusal(self, sha, recipe):
        """Why the workstation would refuse the recipe at `sha`, or None: its own admission check
        (bench/ab_recipe_ci.py admit, run by bench/await-submit.sh), with the arguments that the
        runner would pass for every row of the recipe it can run."""
        import ab_recipe_ci

        def manifest():
            local = f"refs/reconcile/{ab_recipe_ci.STORE}"
            p = _git(
                self.cwd, "fetch", "-q", "--no-tags", self.remote,
                f"+refs/heads/{ab_recipe_ci.STORE}:{local}", check=False,
            )
            if p.returncode:
                if "couldn't find remote ref" in p.stderr:
                    return None
                raise Unavailable(f"{ab_recipe_ci.STORE}: {p.stderr.strip()[:200]}")
            text = self._show(local, f"manifests/{sha}.json")
            return json.loads(text) if text else None

        try:
            entries = self.runner_entries(recipe)
            if len(entries) > 1:
                return f"{recipe} has queue rows that differ: the runner would try each of them"
            for _, args in entries or [("", [])]:
                problem = ab_recipe_ci.refusal(
                    self.cwd, sha, recipe, args, lambda: self.checks(sha), manifest
                )
                if problem:
                    return problem
            return None
        except (ValueError, OSError, subprocess.SubprocessError) as e:
            raise Unavailable(f"cannot read {recipe}'s validation at {sha[:12]}: {e}") from None

    def on_default(self, sha):
        """Whether the full commit is on the default branch's history (a candidate release pin)."""
        p = _git(
            self.cwd, "merge-base", "--is-ancestor", sha, "refs/reconcile/default", check=False
        )
        if p.returncode not in (0, 1):
            raise Unavailable(f"could not read {sha[:12]} against the default branch")
        return p.returncode == 0

    def claim(self, claim_id):
        text = self._show("refs/reconcile/default", f"frontier/claims/{claim_id}.toml")
        return _toml(text, f"claim {claim_id}") if text else None

    def open_flags(self):
        """Read open (or malformed-status) flags from the default branch's frontier/flags/."""
        p = _git(
            self.cwd,
            "ls-tree",
            "-r",
            "--name-only",
            "refs/reconcile/default",
            "--",
            "frontier/flags",
            check=False,
        )
        if p.returncode:
            raise Unavailable("cannot list frontier/flags on default branch")
        active = []
        for rel in sorted(p.stdout.splitlines()):
            name = pathlib.PurePosixPath(rel).name
            if not name.endswith(".md") or name == "README.md":
                continue
            body = self._show("refs/reconcile/default", rel, MAX_BYTES * 8)
            if body is None:
                raise Refused(f"cannot read frontier flag {name}")
            head = {}
            for line in body.splitlines()[:10]:
                if ":" in line and not line.startswith("**"):
                    k, v = line.split(":", 1)
                    head[k.strip()] = v.strip()
            if head.get("status") != "resolved":
                active.append((name, head.get("flags", "").split()))
        return active

    def lease(self, claim_id):
        p = _git(
            self.cwd,
            "fetch",
            "-q",
            "--no-tags",
            self.remote,
            f"+refs/heads/hold/{claim_id}:refs/reconcile/hold/{claim_id}",
            check=False,
        )
        if p.returncode:
            if "couldn't find remote ref" in p.stderr:
                return None
            raise Unavailable(f"hold/{claim_id}: {p.stderr.strip()[:200]}")
        text = self._show(f"refs/reconcile/hold/{claim_id}", "lease.toml", MAX_BYTES)
        return _toml(text, f"hold/{claim_id}'s lease") if text else None

    def on_branch(self, sha, branch):
        local = f"refs/reconcile/branch/{branch}"
        p = _git(
            self.cwd, "fetch", "-q", "--no-tags", self.remote,
            f"+refs/heads/{branch}:{local}", check=False,
        )
        if p.returncode:
            if "couldn't find remote ref" in p.stderr:
                return False  # no such branch on origin: the pin is not on it
            raise Unavailable(f"branch {branch}: {p.stderr.strip()[:200]}")
        return (
            _git(self.cwd, "merge-base", "--is-ancestor", sha, local, check=False).returncode == 0
        )

    def default_head(self):
        return _git(self.cwd, "rev-parse", "refs/reconcile/default").stdout.strip()

    # tags: {name: commit}, annotated tags peeled
    def tags(self):
        if self._tags is None:
            out = _git(
                self.cwd,
                "ls-remote",
                "--tags",
                self.remote,
                "refs/tags/ready/*",
                "refs/tags/hold/*",
                "refs/tags/run-receipt/*",
                "refs/tags/exploratory-ok/*",
            ).stdout
            plain, peeled = {}, {}
            for line in out.splitlines():
                sha, ref = line.split("\t")
                name = ref[len("refs/tags/") :]
                (peeled if name.endswith("^{}") else plain)[name.removesuffix("^{}")] = sha
            self._tags = {**plain, **peeled}
            self._raw = plain
        return self._tags

    def raw(self, name):
        """A tag's own value (the tag object, for an annotated tag): what a lease compares."""
        self.tags()
        return self._raw.get(name, "")

    def receipt_times(self, recipe, holds):
        """When each of the recipe's ready receipts (holds=False) or hold receipts (holds=True)
        was written: its tagger date."""
        if not any(n.startswith(f"run-receipt/{recipe}/") for n in self.tags()):
            return []
        local = f"refs/reconcile/receipt/{recipe}/"
        self._fetch(f"+refs/tags/run-receipt/{recipe}/*:{local}*")
        out = _git(
            self.cwd, "for-each-ref", "--format=%(refname:lstrip=-1) %(taggerdate:unix)", local
        ).stdout
        times = []
        for line in out.splitlines():
            name, _, stamp = line.partition(" ")
            if name.startswith("hold-") == holds and stamp.isdigit():
                times.append(dt.datetime.fromtimestamp(int(stamp), dt.timezone.utc))
        return times

    # the GitHub API
    def pr(self, n):
        return self.api.get(f"repos/{self.repo}/pulls/{n}")

    def reviews(self, n):
        return self.api.get(f"repos/{self.repo}/pulls/{n}/reviews?per_page=100")

    def plan(self, sha, recipe):
        """The cooperative registration bench/cooperative/<recipe>.json at the reviewed head."""
        local = "refs/reconcile/plan"
        self._fetch(f"+{sha}:{local}")
        text = self._show(local, f"bench/cooperative/{recipe}.json", 1 << 16)
        if text is None:
            return None
        try:
            return json.loads(text)
        except ValueError:
            raise Refused(f"bench/cooperative/{recipe}.json at {sha[:12]} is not JSON") from None

    def exploratory_refusal(self, sha, recipe):
        """The exploratory lane's admission rule at the pin, against the default branch
        (bench/exploratory.py). The branch is already fetched, so the pin's history is here."""
        try:
            return exploratory.admission_refusal(self.cwd, sha, recipe, "refs/reconcile/default")
        except OSError as e:
            raise Unavailable(f"exploratory admission: {e}") from None

    def attempts(self):
        """{attempt: {event: receipt}} from origin's evidence branch receipts (read once)."""
        if getattr(self, "_attempts", None) is None:
            self._attempts = self._read_attempts()
        return self._attempts

    def _read_attempts(self):
        p = _git(
            self.cwd, "fetch", "-q", "--no-tags", self.remote,
            "+refs/heads/evidence:refs/reconcile/evidence", check=False,
        )
        if p.returncode:
            if "couldn't find remote ref" in p.stderr:
                return {}  # no evidence branch yet: no attempt has spent anything
            raise Unavailable(f"evidence: {p.stderr.strip()[:200]}")
        attempts, error = _tool("workstation_receipts").read(
            cwd=self.cwd, ref="refs/reconcile/evidence", days=None
        )
        if error:
            raise Unavailable(error)
        return attempts

    def checks(self, sha):
        return self.api.get(f"repos/{self.repo}/commits/{sha}/check-runs?per_page=100")

    def suites(self, sha):
        return self.api.get(f"repos/{self.repo}/commits/{sha}/check-suites?per_page=100")

    def status(self, sha):
        return self.api.get(f"repos/{self.repo}/commits/{sha}/status?per_page=100")

    # the one write: an atomic push of tags, each with a lease on its old value
    def push_tags(self, updates, now):
        """updates: [(tag name, target commit, annotation or None, expected old value or '')]"""
        args, specs = [], []
        when = {"GIT_COMMITTER_DATE": now.isoformat()}  # the receipt's tagger date
        for name, target, message, old in updates:
            if message is None:
                specs.append(f"{target}:refs/tags/{name}")
            else:
                _git(
                    self.cwd,
                    "-c",
                    "user.name=run-requests",
                    "-c",
                    "user.email=run-requests@users.noreply.github.com",
                    "tag",
                    "-f",
                    "-a",
                    "-m",
                    message,
                    name,
                    target,
                    env=when,
                )
                specs.append(f"refs/tags/{name}:refs/tags/{name}")
            args.append(f"--force-with-lease=refs/tags/{name}:{old}")
        _git(self.cwd, "push", "-q", "--atomic", *args, self.remote, *specs)
        for name, target, message, _ in updates:
            self.tags()[name] = target
            if message is None:
                self._raw[name] = target


# ---------------------------------------------------------------- deciding


def parse(text):
    if text is None:
        raise Refused("no request.toml, or larger than 4096 bytes")
    try:
        req = tomllib.loads(text)
    except tomllib.TOMLDecodeError as e:
        raise Refused(f"not TOML: {e}") from None
    action = req.get("action")
    allowed = {"ready": READY_KEYS, "hold": HOLD_KEYS, "withdraw": WITHDRAW_KEYS}.get(action)
    if allowed is None:
        raise Refused(f"unknown action {str(action)[:20]!r}")
    keys = set(req)
    extra = keys - allowed - (OPTIONAL_KEYS if action == "ready" else {"note"})
    if extra or allowed - keys:
        raise Refused(f"keys: missing {sorted(allowed - keys)}, unknown {sorted(extra)}")
    if type(req["version"]) is not int or req["version"] != 1:
        raise Refused("version is not 1")
    checks = [("recipe", RECIPE)]
    if action == "ready":
        checks += [("sha", SHA), ("branch", BRANCH), ("claim", CLAIM), ("session", SESSION)]
        if "supersedes" in req:
            checks.append(("supersedes", SHA))
        for k in ("pr", "review"):
            if type(req[k]) is not int or req[k] <= 0:
                raise Refused(f"{k} is not a positive integer")
        if ".." in req["branch"] or req["branch"].endswith((".lock", "/")):
            raise Refused("bad branch")
    for k, pattern in checks:
        # fullmatch, not match: `$` also matches before a final newline, so "id\n" would pass
        if not isinstance(req[k], str) or not pattern.fullmatch(req[k]):
            raise Refused(f"bad {k}")
    if "note" in req and (not isinstance(req["note"], str) or len(req["note"]) > 500):
        raise Refused("bad note")
    try:
        dt.datetime.fromisoformat(str(req["created"]))
    except ValueError:
        raise Refused("bad created") from None
    return req


def check_ci(world, sha):
    """Green as CLAUDE.md defines it: every check run and the legacy commit status, with every
    workflow finished and the required ones succeeded (absent or skipped is not green)."""
    runs = world.checks(sha)
    got = runs.get("check_runs", [])
    if runs.get("total_count", 0) > len(got):
        raise Refused("more than 100 check runs: not all could be read")

    # by name, across workflows: a superseded run's twin lives in another workflow run's suite
    # (on #1104, `mirror` was cancelled in one run and skipped in another), so keying on the
    # suite would hold every request on routine duplicates
    def key(r):
        return r.get("name")

    succeeded = {
        key(r) for r in got if r.get("status") == "completed" and r.get("conclusion") == "success"
    }
    missing = REQUIRED_CHECKS - succeeded
    if missing:
        raise Refused(f"required check(s) {sorted(missing)} have not succeeded on {sha[:12]}")

    passed = {
        key(r) for r in got if r.get("status") == "completed" and r.get("conclusion") in PASSED
    }

    def waiting_macos(r):
        return "macos" in str(r.get("name", "")).lower() and r.get("status") in MACOS_WAITING

    for run in got:
        name, status, concl = run.get("name", "?"), run.get("status"), run.get("conclusion")
        if name in REQUIRED_CHECKS:
            if status == "completed" and concl == "success":
                continue
            if status == "completed" and concl == "cancelled" and name in succeeded:
                continue
            raise Refused(f"required check {name!r} is {status}/{concl}")
        if status == "completed" and concl in PASSED:
            continue
        if waiting_macos(run):
            continue  # CLAUDE.md: a macOS job waiting for a runner never holds a merge
        if status == "completed" and concl == "cancelled" and key(run) in passed:
            continue  # a superseded duplicate of a job that passed or was skipped
        raise Refused(f"check {name!r} is {status}/{concl}")
    suites = world.suites(sha)
    listed = suites.get("check_suites", [])
    if suites.get("total_count", 0) > len(listed):
        raise Refused("more than 100 check suites: not all could be read")
    for suite in listed:
        if (suite.get("app") or {}).get("slug") != "github-actions":
            continue
        suite_runs = [r for r in got if (r.get("check_suite") or {}).get("id") == suite.get("id")]
        if suite.get("status") == "completed":
            concl = suite.get("conclusion")
            if concl in PASSED:
                continue
            if (
                concl == "cancelled"
                and suite_runs
                and all(
                    (r.get("status") == "completed" and r.get("conclusion") in PASSED)
                    or (
                        r.get("status") == "completed"
                        and r.get("conclusion") == "cancelled"
                        and key(r) in passed
                    )
                    for r in suite_runs
                )
            ):
                continue
            raise Refused(f"a workflow on {sha[:12]} completed with {concl!r}")
        pending = [r for r in suite_runs if r.get("status") != "completed"]
        if pending and all(waiting_macos(r) for r in pending):
            continue
        raise Refused(f"a workflow on {sha[:12]} is still {suite.get('status')}")
    st = world.status(sha)
    ci = _tool("ci_checks")
    # the exact-head equivalence merges use: the repository's own all-files pre-commit check at
    # this full SHA stands in for the external pre-commit.ci context, never for anything else
    equivalent = ci.equivalent_precommit(got, sha)
    try:
        eff = ci.effective_status(got, st, sha)
    except ValueError as e:
        raise Refused(str(e)) from None
    contexts = {x.get("context"): x.get("state") for x in eff.get("statuses", [])}
    for context in sorted(REQUIRED_STATUSES):
        if contexts.get(context) != "success" and not equivalent:
            raise Refused(f"status {context!r} is {contexts.get(context, 'absent')}")
    if eff.get("statuses") or not equivalent:
        if eff.get("state") != "success":
            raise Refused(f"commit status is {eff.get('state')}")


def _overlaps(a, b):
    """Whether two repository paths contain one another, by path segment."""
    pa, pb = pathlib.PurePosixPath(a.lstrip("/")), pathlib.PurePosixPath(b.lstrip("/"))
    return pa == pb or pa in pb.parents or pb in pa.parents


def _matching_open_flag(world, claim_id, recipe, claim):
    """Return the first open flag filename matching claim_id, recipe, or owned/premise paths."""
    paths = list(claim.get("owned_paths", []) or []) + list(claim.get("premises", []) or [])
    for name, targets in world.open_flags():
        if claim_id in targets or recipe in targets:
            return name
        if any(_overlaps(tok, p) for tok in targets for p in paths):
            return name
    return None


def names_recipe(claim, recipe):
    text = " ".join(
        str(claim.get(k, "")) for k in ("title", "question", "why", "stop_test", "done_when")
    )
    return re.search(rf"(?<![a-z0-9-]){re.escape(recipe)}(?![a-z0-9-])", text) is not None


def older_than_a_signal(world, recipe, when, holds):
    """A request published before the recipe's latest request-made signal of its own kind is
    retired by it: after that signal is cleared, an older request can't revive the run, nor an
    older hold the hold. Only like retires like, so a ready receipt never retires a hold."""
    latest = max(world.receipt_times(recipe, holds), default=None)
    if latest is not None and when < latest:
        raise Refused(f"published before the latest signal for {recipe} ({latest.isoformat()})")


def evaluate_investigation(world, req, programme):
    """An investigation lease may request its own registered cooperative experiment only.

    The plan at the reviewed head must be an admissible registration naming this exact
    investigation, and its budget must fit what the investigation has left after the effort
    already charged to it by receipts. Every other check (queue, hold, lease, PR, review, CI,
    tags) is the ordinary one.
    """
    inv, recipe, sha = req["claim"], req["recipe"], req["sha"]
    if programme.get("programme") is not True:
        raise Refused(f"{inv.partition('--')[0]} is not a programme: no investigation leases")
    plan = world.plan(sha, recipe)
    if plan is None:
        raise Refused(f"no bench/cooperative/{recipe}.json at {sha[:12]}")
    lc = _tool("experiment_lifecycle")
    errors = lc.validate_registration(plan)
    if errors:
        raise Refused(f"registration refused: {'; '.join(errors)[:200]}")
    if plan.get("investigation") != inv:
        raise Refused(f"the plan registers {plan.get('investigation')!r}, not {inv}")
    limit = plan.get("investigation_budget_seconds")
    if limit is None:
        raise Refused("an investigation's request needs its plan's investigation_budget_seconds")
    attempts = world.attempts()
    # an unreadable start of this recipe could be this investigation's: its spend is unknown
    for attempt, events in attempts.items():
        st = events.get("started") or {}
        if attempt.split("/", 1)[0] == recipe and (not st or st.get("malformed")):
            raise Refused(f"receipts of {attempt} are unreadable; {inv}'s spend is unknown")
    try:
        ceiling = lc.investigation_ceiling(attempts, inv)
        spent = lc.investigation_spend(attempts, inv, strict=True)
    except (lc.LifecycleError, TypeError, ValueError) as e:
        raise Refused(f"{inv}'s spend cannot be read: {e}"[:300]) from None
    if ceiling is not None and limit != ceiling:
        raise Refused(f"{inv}'s ceiling is {ceiling:.0f}s, recorded by its first attempt; not {limit}")
    if not math.isfinite(spent) or spent < 0 or spent + plan["budget_seconds"] > limit:
        raise Refused(
            f"{inv} has spent {spent:.0f}s of {limit:.0f}s; "
            f"{plan['budget_seconds']:.0f}s more does not fit"
        )


def check_release_refs(world, recipe):
    """Fail closed unless every release reference a queued row of the recipe names exists on origin
    at the commit the row expects (claim release-ready-ref-gate). A release reference is a tag in
    the row's args= (RELEASE_REF); it is declared as name@<40 hex peeled commit> in the row's refs=
    column, so the expectation is mechanical, not prose. An annotated tag is compared by the
    commit it peels to, not by its tag object; an absent tag, a tag at another commit, an unpinned
    reference and a malformed pin all refuse. Rows with no release reference pass unchanged."""
    for branch, args, refs in world.queue_rows(recipe):
        pins = {}
        for item in refs:
            m = REF_PIN.match(item)
            if not m or m.group(1) in pins:
                raise Refused(f"{recipe}: refs= entry {item!r} is not a unique name@<40 hex sha>")
            pins[m.group(1)] = m.group(2)
        named = [a for a in args if RELEASE_REF.match(a)]
        for name in named:
            if name not in pins:
                raise Refused(f"{recipe}: args= names release reference {name} with no refs= pin")
        # A release candidate may be named by its own full commit, pinned to itself, in a row that
        # compares it with a tag: it must be on the default branch's history, the same exact-commit
        # guarantee as a tag, for a release that is not yet tagged. Other rows are unchanged.
        for name, expected in pins.items():
            if FULL_SHA.match(name):
                if name != expected:
                    raise Refused(f"{recipe}: candidate pin {name[:12]} names another commit")
                if not world.on_default(name):
                    raise Refused(f"{recipe}: candidate {name[:12]} is not on the default branch")
                continue
            got = world.resolve_tag(name)
            if not got:
                raise Refused(f"{recipe}: release reference {name} is not on origin yet")
            if got != expected:
                raise Refused(
                    f"{recipe}: release reference {name} is at {got[:12]} on origin, "
                    f"the queue row expects {expected[:12]}"
                )


def check_lease(world, claim, now, session=None):
    """hold/<claim> is live: unreleased, not parked, for this claim and unexpired; with
    `session`, held by that session (a request names its session; a queue row does not)."""
    lease = world.lease(claim)
    if (
        not lease
        or lease.get("released") is not False
        or lease.get("phase") not in (None, "integration")
        or lease.get("id") != claim
        or (session is not None and lease.get("session") != session)
    ):
        who = f" for session {session}" if session is not None else ""
        raise Refused(f"no live lease on hold/{claim}{who}")
    try:
        if dt.datetime.fromisoformat(lease["expires"]) <= now:
            raise Refused(f"the lease on hold/{claim} expired")
    except (KeyError, TypeError, ValueError):
        raise Refused("the lease has no valid expiry") from None


def check_pr(world, number, sha, branch):
    """PR `number` is open or merged, not draft, targets the default branch, and its head is
    exactly `sha` on this repository's `branch`."""
    pr = world.pr(number)
    head = pr.get("head") or {}
    base = pr.get("base") or {}
    if (
        head.get("sha") != sha
        or head.get("ref") != branch
        or (head.get("repo") or {}).get("full_name") != world.repo
    ):
        raise Refused(f"PR #{number}'s head is not {sha[:12]} on {world.repo}'s {branch}")
    if base.get("ref") != world.default:
        raise Refused(f"PR #{number} targets {base.get('ref')!r}, not {world.default!r}")
    if pr.get("draft") is not False:
        raise Refused(f"PR #{number} is draft or draft status is unknown")
    if not (pr.get("state") == "open" or pr.get("merged") is True):
        raise Refused(f"PR #{number} is closed without merging")


def check_review(world, number, review, sha):
    """Review `review` of PR `number` is at `sha` with a body, and no review at `sha` requests
    changes."""
    reviews = world.reviews(number)
    if len(reviews) >= 100:
        raise Refused("100 or more reviews: not all could be read")
    named = [r for r in reviews if r.get("id") == review]
    if (
        not named
        or named[0].get("commit_id") != sha
        or named[0].get("state") not in ("APPROVED", "COMMENTED")
        or not (named[0].get("body") or "").strip()
    ):
        raise Refused(f"review {review} is not a review at {sha[:12]}")
    if any(r.get("commit_id") == sha and r.get("state") == "CHANGES_REQUESTED" for r in reviews):
        raise Refused(f"a review at {sha[:12]} requests changes")


COLUMN = re.compile(r"[a-z]+=")


# How the runner reads the queue: run-queue.sh's R_ENTRIES and run_one, then await-submit.sh's
# --args. The commands are theirs; bench/test_run_requests.py checks that the scripts still have them.
RUNNER_ENTRIES = r"""
queue=$(cat)
{ grep -v '^[[:space:]]*#' <<<"$queue" || true; } \
    | awk 'NF>=2 {a = "-"; for (k=3; k<=4 && k<=NF; k++) if ($k ~ /^args=./) a=substr($k,6); print $1, $2, a}' \
    | while IFS= read -r line; do
  read -r recipe branch args ready <<<"$line"
  given=$args; args=()
  [[ -n $given && $given != - ]] && IFS=, read -r -a args <<<"$given"
  printf '%s\0' "$recipe" "$branch" "${#args[@]}" "${args[@]}"
done
"""


def runner_read(text):
    """[(recipe, branch, [argument, ...])] for every row the runner can run."""
    p = subprocess.run(["bash", "-c", RUNNER_ENTRIES], input=text, capture_output=True, text=True)
    if p.returncode or p.stderr:
        raise Unavailable(f"cannot read the queue as the runner does: {p.stderr.strip()[:200]}")
    fields, entries = iter(p.stdout.split("\0")[:-1]), []
    for recipe in fields:
        branch, count = next(fields), int(next(fields))
        entries.append((recipe, branch, [next(fields) for _ in range(count)]))
    return entries


def check_admission(world, sha, recipe):
    """The workstation would admit the pin. A signal is spent once per pin, so one that it would
    refuse, such as a pin that does not carry the recipe's own queue row, must not be sent."""
    problem = world.admission_refusal(sha, recipe)
    if problem:
        raise Refused(problem)


def evaluate_ready(world, req, now, when):
    recipe, sha, tags = req["recipe"], req["sha"], world.tags()
    if f"run-receipt/{recipe}/{sha}" in tags:
        return "done", "already signalled from a request (receipt exists)"
    older_than_a_signal(world, recipe, when, holds=False)
    if f"hold/{recipe}" in tags:
        raise Refused(f"hold/{recipe} is set")
    if world.queue().get(recipe) != req["branch"]:
        raise Refused(f"the queue does not list {recipe} on {req['branch']}")
    check_release_refs(world, recipe)
    programme, sep, slug = req["claim"].partition("--")
    investigation = bool(sep)
    claim = world.claim(programme)
    if not claim:
        raise Refused(f"no claim {programme} on the default branch")
    if claim.get("needs_louis") or claim.get("status") not in CLAIM_OK:
        raise Refused(f"claim {programme} is {claim.get('status')} or needs Louis")
    if investigation:
        evaluate_investigation(world, req, claim)
    else:
        if "workstation-queue" not in claim.get(
            "mechanisms", []
        ) and "bench/workstation-queue.txt" not in claim.get("owned_paths", []):
            raise Refused(f"claim {req['claim']} is not a workstation queue claim")
        if not names_recipe(claim, recipe):
            raise Refused(f"claim {req['claim']} does not name {recipe}")
    # a flag naming the programme also holds every one of its investigations
    open_flag = _matching_open_flag(world, req["claim"], recipe, claim) or (
        _matching_open_flag(world, programme, recipe, claim) if investigation else None
    )
    if open_flag:
        raise Refused(f"open flag {open_flag} blocks {req['claim']}/{recipe}")
    check_lease(world, req["claim"], now, req["session"])
    if not world.on_branch(sha, req["branch"]):
        raise Refused(f"{sha[:12]} is not on {req['branch']}")
    check_pr(world, req["pr"], sha, req["branch"])
    check_review(world, req["pr"], req["review"], sha)
    check_admission(world, sha, recipe)
    check_ci(world, sha)
    current = tags.get(f"ready/{recipe}")
    if current not in (None, sha) and req.get("supersedes") != current:
        raise Refused(f"ready/{recipe} is at {current[:12]}; a move needs supersedes = it")
    if current is None and "supersedes" in req:
        raise Refused(f"supersedes is set but ready/{recipe} is not")
    return "eligible", ""


# ---------------------------------------------------------------- queue rows as requests
#
# A row of the default branch's bench/workstation-queue.txt that carries pin=<40 hex> is a run
# request in itself: the row was reviewed and merged, so it is master-trusted data (parsed,
# never executed or interpolated). It is decided by the same gates as a request, read from the
# row's columns instead of a request.toml: the pin on the row's branch; the PR open or merged,
# not draft, its head exactly the pin; the named review at the pin with no review there
# requesting changes; green CI; the claim's card open or review without needing Louis and no
# open flag on it; for an investigation with a plan at the pin, its budget; a live,
# unexpired, unreleased hold/<claim> (any session: a row names none); release references at
# their pins; no hold/<recipe>; no run-receipt/<recipe>/<pin>; no earlier attempt of the
# recipe at the pin on the evidence branch; and ready/<recipe> unset (a row never moves a tag
# that names another commit). Activation is the same leased atomic push of ready/<recipe> and
# the receipt run-receipt/<recipe>/<pin>, so a row signals at most once per pin.


@dataclasses.dataclass(frozen=True)
class Row:
    line: int  # 1-based line number in the queue file
    recipe: str
    branch: str
    pin: str
    claim: str = ""
    pr: int = 0
    review: int = 0
    missing: str = ""  # why the row cannot be read as a request, if it cannot
    lane: str = ""  # "" is the production lane; exploratory.LANE is the exploratory one


def parse_row(line, number=0):
    """A queue line carrying `pin=` as a Row (possibly with `missing` set), else None.

    The row's leading key=value columns are read until the free description; claim=, pr= and
    review= name the request. A row written before those columns may name them in its
    description, in exactly one of the two shapes LEGACY_ROW and LEGACY_HAND match (the hand
    shape's commit prefix must be the pin's); anything else, partial or ambiguous, is missing."""
    if line.lstrip().startswith("#"):
        return None
    parts = line.split()
    if len(parts) < 2 or not RECIPE.fullmatch(parts[0]):
        return None
    cols, dup, i = {}, set(), 2
    while i < len(parts):
        m = ROW_COLUMN.match(parts[i])
        if not m:
            break
        if m.group(1) in cols:
            dup.add(m.group(1))
        else:
            cols[m.group(1)] = m.group(2)
        i += 1
    if "pin" not in cols:
        return None
    recipe, branch, pin = parts[0], parts[1], cols["pin"]
    base = Row(number, recipe, branch, pin)

    def missing(why):
        return dataclasses.replace(base, missing=why)

    if dup:
        return missing(f"repeated column(s) {', '.join(sorted(dup))}")
    if not SHA.fullmatch(pin):
        return missing("pin= is not a full 40-character commit")
    if not BRANCH.fullmatch(branch) or ".." in branch or branch.endswith((".lock", "/")):
        return missing("bad branch")
    lane = cols.get("lane", "")
    if lane and lane not in exploratory.LANES:
        return missing(f"unknown lane={lane}")
    if lane:
        base = dataclasses.replace(base, lane=lane)
        if "pr" in cols or "review" in cols:
            return missing(f"a lane={lane} row is never reviewed: it carries no pr= or review=")
        if not CLAIM.fullmatch(cols.get("claim", "")):
            return missing(f"a lane={lane} row names its claim= (exclusive hold)")
        if "expect" not in cols:
            return missing(f"a lane={lane} row declares expect= (its overrun observation)")
        return dataclasses.replace(base, claim=cols["claim"])
    named = [k for k in ("claim", "pr", "review") if k in cols]
    if named and len(named) < 3:
        return missing(f"only {', '.join(named)} of claim=, pr=, review=")
    if named:
        claim, pr, review = cols["claim"], cols["pr"], cols["review"]
        if not CLAIM.fullmatch(claim) or not POSITIVE.fullmatch(pr) or not POSITIVE.fullmatch(review):
            return missing("claim=, pr= or review= is malformed")
        return dataclasses.replace(base, claim=claim, pr=int(pr), review=int(review))
    text = " ".join(parts[i:])
    found = set()
    m = LEGACY_ROW.match(text)
    if m:
        found.add((m.group(1), int(m.group(2)), int(m.group(3))))
    for m in LEGACY_HAND.finditer(text):
        if pin.startswith(m.group(3)):
            found.add((m.group(1), int(m.group(2)), int(m.group(4))))
    if len(found) != 1:
        return missing(
            "no claim=, pr=, review= columns"
            + (" and the description names several" if found else "")
        )
    claim, pr, review = found.pop()
    return dataclasses.replace(base, claim=claim, pr=pr, review=review)


def queue_rows_of(text):
    """Every pin-bearing row of a queue file's text, in queue order."""
    rows = []
    for n, line in enumerate(text.splitlines(), 1):
        r = parse_row(line, n)
        if r is not None:
            rows.append(r)
    return rows


def blame_times(cwd, rev, now=None):
    """{line number: when the line reached `rev`} for the queue file (committer time of the
    commit that introduced it). A line older than BLAME_WINDOW maps to None: known to be old.

    PRs land as squash merges here, so the introducing commit's committer time is the time the
    row reached the default branch; a merge commit or rebase would keep the branch commit's
    time and make a row look older (reported sooner, never later). When blame fails the caller
    has no ages and reports every refused row: louder, not silent."""
    now = now or dt.datetime.now(dt.timezone.utc)
    since = (now - BLAME_WINDOW).isoformat()
    p = _git(
        cwd, "blame", "--line-porcelain", f"--since={since}", rev, "--",
        "bench/workstation-queue.txt", check=False,
    )
    if p.returncode:
        raise Unavailable(f"cannot blame the queue: {p.stderr.strip()[:200]}")
    times, current, boundary, stamp = {}, None, False, None
    for line in p.stdout.splitlines():
        if line.startswith("\t"):
            if current is not None:
                times[current] = None if boundary or stamp is None else stamp
            current, boundary, stamp = None, False, None
            continue
        head = line.split(" ")
        if current is None and len(head) >= 3 and re.fullmatch(r"\^?[0-9a-f]{40}", head[0]):
            current, boundary = int(head[2]), head[0].startswith("^")
        elif head[0] == "boundary":
            boundary = True
        elif head[0] == "committer-time" and len(head) == 2 and head[1].isdigit():
            stamp = dt.datetime.fromtimestamp(int(head[1]), dt.timezone.utc)
    return times


def evaluate_row(world, row, rows, now):
    """("done" | "eligible", reason) for one pin-bearing queue row, or raise Gate."""
    recipe, sha, tags = row.recipe, row.pin, world.tags()
    receipt = f"run-receipt/{recipe}/{sha}" in tags
    if tags.get(f"ready/{recipe}") == sha:
        if receipt:
            return "done", "already signalled (receipt exists)"
        return "observed", f"ready/{recipe} is already at the pin"
    if f"hold/{recipe}" in tags:
        raise Gate("hold", f"hold/{recipe} is set")
    try:
        attempts = world.attempts()
    except Unavailable as e:
        raise Gate("unavailable", str(e)) from None
    if any(a.split("/", 1)[0] == recipe and a.endswith(f"-{sha[:12]}") for a in attempts):
        return "done", f"an attempt of {recipe} at {sha[:12]} is on the evidence branch"
    if receipt:
        # signalled once at this pin and since cleared, with no attempt: never again from a row
        raise Gate("receipt", f"run-receipt/{recipe}/{sha[:12]} exists: this pin was signalled before")
    if row.missing:
        raise Gate("row-fields", f"the row is not a run request: {row.missing}")
    _gated("admission", world.runner_lane, recipe)
    # the runner also runs rows without a pin, so in the production lane one that differs from
    # this row counts too (the exploratory lane keeps its own admission)
    if (
        sum(r.recipe == recipe for r in rows) > 1
        or world.queue().get(recipe) != row.branch
        or (not row.lane and len(_gated("admission", world.runner_entries, recipe)) > 1)
    ):
        raise Gate("duplicate-row", f"{recipe} has more than one queue row")
    _gated("release-refs", check_release_refs, world, recipe)
    programme, sep, _slug = row.claim.partition("--")
    claim = world.claim(programme)
    if not claim:
        raise Gate("claim", f"no claim {programme} on the default branch")
    if claim.get("needs_louis") or claim.get("status") not in CLAIM_OK:
        raise Gate("claim", f"claim {programme} is {claim.get('status')} or needs Louis")
    # the same claim-to-recipe gates as a request (evaluate_ready): an investigation needs its
    # registered plan at the pin within its budget; any other claim must be a workstation
    # queue claim whose text names the recipe
    if sep and row.lane:
        raise Gate(
            "exploratory-claim",
            f"claim {row.claim} is an investigation: its cooperative plan is not part of the "
            f"{row.lane} lane",
        )
    if sep:
        req = {"claim": row.claim, "recipe": recipe, "sha": sha}
        _gated("registration", evaluate_investigation, world, req, claim)
    else:
        if "workstation-queue" not in claim.get(
            "mechanisms", []
        ) and "bench/workstation-queue.txt" not in claim.get("owned_paths", []):
            raise Gate("claim", f"claim {row.claim} is not a workstation queue claim")
        if not names_recipe(claim, recipe):
            raise Gate("claim", f"claim {row.claim} does not name {recipe}")
    open_flag = _matching_open_flag(world, row.claim, recipe, claim) or (
        _matching_open_flag(world, programme, recipe, claim) if sep else None
    )
    if open_flag:
        raise Gate("flag", f"open flag {open_flag} blocks {row.claim}/{recipe}")
    _gated("lease", check_lease, world, row.claim, now)
    if not world.on_branch(sha, row.branch):
        raise Gate("branch", f"{sha[:12]} is not on {row.branch}")
    if row.lane:
        # the exploratory lane: neither a pull request, a review nor CI, but the admission rule
        # (diff off src/ and Cargo files) and the fast check's attestation, both at this pin
        why = world.exploratory_refusal(sha, recipe)
        if why:
            raise Gate("exploratory-diff", why)
        if tags.get(exploratory.attestation_tag(recipe, sha)) != sha:
            raise Gate(
                "exploratory-check",
                f"no {exploratory.attestation_tag(recipe, sha)}: the fast check has not passed at the pin",
            )
    else:
        _gated("pr", check_pr, world, row.pr, sha, row.branch)
        _gated("review", check_review, world, row.pr, row.review, sha)
        _gated("admission", check_admission, world, sha, recipe)
        _gated("ci", check_ci, world, sha)
    current = tags.get(f"ready/{recipe}")
    if current is not None:
        raise Gate("ready-moved", f"ready/{recipe} is at {current[:12]}, not the row's pin")
    return "eligible", ""


def _row_receipt(world, row, now, observed=False):
    return json.dumps(
        {
            "source": "queue-row",
            "queue_commit": world.default_head(),
            "queue_line": row.line,
            "recipe": row.recipe,
            "action": "observed" if observed else "ready",
            "sha": row.pin,
            "branch": row.branch,
            "claim": row.claim,
            "pr": row.pr,
            "review": row.review,
            "lane": row.lane or "production",
            "previous": None,
            "at": now.isoformat(),
        },
        indent=1,
    )


def reconcile_rows(world, now, apply=False):
    """Decide every pin-bearing queue row on the default branch (after the explicit requests,
    so a request that already signalled a row's pin leaves the row done)."""
    rows = queue_rows_of(world.queue_text())
    decisions = []
    for row in rows:
        ref = f"queue-row:{row.recipe}@{row.pin[:12] if SHA.fullmatch(row.pin) else row.pin[:40]}"
        d = Decision(ref, row.recipe, "refused")
        try:
            d.outcome, d.reason = evaluate_row(world, row, rows, now)
            if d.outcome == "observed":
                # signalled by hand at this pin: record the tombstone too, so that clearing the
                # tag later is not undone by this row (a row signals a pin at most once)
                d.outcome = "done"
                if apply:
                    world.push_tags(
                        [(f"run-receipt/{row.recipe}/{row.pin}", row.pin,
                          _row_receipt(world, row, now, observed=True), "")],
                        now,
                    )
                    d.reason += "; receipt recorded"
            if d.outcome == "eligible" and apply:
                receipt = _row_receipt(world, row, now)
                world.push_tags(
                    [
                        (f"ready/{row.recipe}", row.pin, None, world.raw(f"ready/{row.recipe}")),
                        (f"run-receipt/{row.recipe}/{row.pin}", row.pin, receipt, ""),
                    ],
                    now,
                )
                d.outcome = "activated"
        except Gate as e:
            d.outcome, d.reason, d.gate = "refused", str(e), e.gate
        except Refused as e:
            d.outcome, d.reason, d.gate = "refused", str(e), "unavailable"
        except Unavailable as e:
            d.outcome, d.reason, d.gate = "refused", f"unavailable (retried next time): {e}", "unavailable"
        decisions.append((row, d))
    return decisions


def watch_entries(row_decisions, times, now):
    """The watchdog: every pin-bearing row on the default branch for more than WATCH_AFTER
    whose decision is a refusal, with its failing gate and the fix."""
    out = []
    for row, d in row_decisions:
        if d.outcome != "refused":
            continue
        since = times.get(row.line, "unknown")
        if isinstance(since, dt.datetime) and now - since <= WATCH_AFTER:
            continue
        out.append(
            {
                "recipe": row.recipe,
                "pin": row.pin,
                "gate": d.gate or "unavailable",
                "reason": d.reason[:300],
                "fix": FIXES.get(d.gate or "unavailable", ""),
                "since": since.isoformat() if isinstance(since, dt.datetime) else None,
            }
        )
    return out


def record_watch(world, row_decisions, now, apply=False):
    """Compute the watchdog's entries; with `apply`, append them to origin's queue watch when
    they differ from the last record. Returns (entries, note)."""
    try:
        times = world.row_times(now)
    except Unavailable as e:
        times, note = {}, f"row ages unknown: {e}"
    else:
        note = ""
    entries = watch_entries(row_decisions, times, now)
    if not apply:
        return entries, note
    try:
        tip, last = world.watch_record()
        record = {
            "version": 1,
            "rows": [
                # an activation is recorded as done: the next pass reads it so
                {"recipe": r.recipe, "pin": r.pin,
                 "outcome": "done" if d.outcome == "activated" else d.outcome, "gate": d.gate}
                for r, d in row_decisions
            ],
            "blocked": entries,
        }
        # appended only when the decisions change, not on every pass or master commit
        same = last is not None and {
            k: v for k, v in last.items() if k not in ("at", "default_head")
        } == record
        if not same:
            world.write_watch(
                {**record, "at": now.isoformat(), "default_head": world.default_head()}, tip, now
            )
    except Unavailable as e:
        note = (note + "; " if note else "") + f"queue watch not written: {e}"
    return entries, note


def watch_lines(cwd, remote="origin", ref="refs/remotes/origin/master", now=None):
    """The brief's watchdog lines: each pin-bearing row on `ref` for more than WATCH_AFTER
    with neither ready/<recipe> at its pin nor its receipt, with the gate the reconciler last
    recorded for it and the fix. Read-only (one ls-remote, one fetch of the watch ref)."""
    now = now or dt.datetime.now(dt.timezone.utc)
    p = _git(cwd, "show", f"{ref}:bench/workstation-queue.txt", check=False)
    if p.returncode:
        return [f"- unknown: cannot read {ref}'s queue"]
    rows = queue_rows_of(p.stdout)
    if not rows:
        return []
    pats = sorted({f"refs/tags/ready/{r.recipe}" for r in rows}
                  | {f"refs/tags/run-receipt/{r.recipe}/{r.pin}" for r in rows})
    ls = _git(cwd, "ls-remote", "--tags", remote, *pats, check=False)
    if ls.returncode:
        return ["- unknown: origin's ready tags are unreadable"]
    tags = {}
    for line in ls.stdout.splitlines():
        sha, _, name = line.partition("\t")
        name = name.removeprefix("refs/tags/")
        if name.endswith("^{}"):
            tags[name[:-3]] = sha
        else:
            tags.setdefault(name, sha)
    try:
        times = blame_times(cwd, ref, now)
    except Unavailable:
        times = {}
    record, at = None, None
    f = _git(cwd, "fetch", "-q", "--no-tags", remote, f"+{WATCH_REF}:refs/frontier/queue-watch",
             check=False)
    if f.returncode == 0:
        body = _git(cwd, "show", f"refs/frontier/queue-watch:{WATCH_FILE}", check=False)
        try:
            record = json.loads(body.stdout) if body.returncode == 0 else None
            at = record.get("at") if isinstance(record, dict) else None
        except ValueError:
            record = None
    blocked = {(b.get("recipe"), b.get("pin")): b for b in (record or {}).get("blocked", [])
               if isinstance(b, dict)}
    decided = {(r.get("recipe"), r.get("pin")): r for r in (record or {}).get("rows", [])
               if isinstance(r, dict)}
    out = []
    for row in rows:
        if tags.get(f"ready/{row.recipe}") == row.pin:
            continue
        since = times.get(row.line, "unknown")
        if isinstance(since, dt.datetime) and now - since <= WATCH_AFTER:
            continue
        age = (f"{int((now - since).total_seconds() // 60)} min" if isinstance(since, dt.datetime)
               else "over 3 days" if since is None else "unknown time")
        b = blocked.get((row.recipe, row.pin))
        d = decided.get((row.recipe, row.pin), {})
        if b:
            out.append(f"- BLOCKED {row.recipe} at {row.pin[:12]} (on master {age}): gate "
                       f"{b.get('gate')}: {b.get('reason')}; fix: {b.get('fix')}")
        elif d.get("outcome") == "done":
            continue  # e.g. its attempt is already on the evidence branch
        elif d.get("outcome") == "refused" and d.get("gate"):
            # refused while younger than 20 minutes: the gate is recorded, the reason follows
            # on the next pass
            out.append(f"- BLOCKED {row.recipe} at {row.pin[:12]} (on master {age}): gate "
                       f"{d['gate']}; fix: {FIXES.get(d['gate'], '')}")
        elif f"run-receipt/{row.recipe}/{row.pin}" in tags:
            out.append(f"- BLOCKED {row.recipe} at {row.pin[:12]} (on master {age}): gate "
                       f"receipt: this pin was signalled before; fix: {FIXES['receipt']}")
        elif row.missing:
            out.append(f"- BLOCKED {row.recipe} at {row.pin[:12]} (on master {age}): gate "
                       f"row-fields: {row.missing}; fix: {FIXES['row-fields']}")
        else:
            out.append(f"- BLOCKED {row.recipe} at {row.pin[:12]} (on master {age}): gate unknown: "
                       f"no reconciler decision recorded{' since ' + at if at else ''}; fix: check "
                       "the Run signal workflow's reconcile job (it runs on queue pushes and "
                       "every 15 minutes)")
    return out


def _is_hold(text):
    try:
        return tomllib.loads(text or "").get("action") == "hold"
    except (tomllib.TOMLDecodeError, TypeError, ValueError):
        return False


def reconcile(world, now, apply=False):
    decisions = []
    queue_cache = None
    # holds first: a hold published in the same pass as a ready request always takes precedence
    found = world.requests()
    found.sort(key=lambda r: (not _is_hold(r[3]), r[2], r[0]))
    for ref, commit, when, text in found:
        recipe = REQUEST_REF.match(ref).group(1)
        d = Decision(ref, recipe, "refused")
        try:
            if when > now + MAX_SKEW or now - when > MAX_AGE:
                raise Refused(f"expired: published {when.isoformat()}")
            req = parse(text)
            if req["recipe"] != recipe:
                raise Refused("the ref and request.toml name different recipes")
            if req["action"] == "withdraw":
                d.outcome = "withdrawn"
            elif req["action"] == "hold":
                receipt_name = f"run-receipt/{recipe}/hold-{commit}"
                queue_cache = queue_cache if queue_cache is not None else world.queue()
                if receipt_name in world.tags():
                    d.outcome, d.reason = "done", "already applied (receipt exists)"
                elif recipe not in queue_cache:
                    raise Refused(f"the queue does not list {recipe}")
                else:
                    older_than_a_signal(world, recipe, when, holds=True)
                    is_set = f"hold/{recipe}" in world.tags()
                    d.outcome = "eligible"
                    d.reason = f"hold/{recipe} is already set" if is_set else ""
                    if apply:
                        receipt = json.dumps(
                            {
                                "request": ref,
                                "request_commit": commit,
                                "recipe": recipe,
                                "action": "hold",
                                "at": now.isoformat(),
                            },
                            indent=1,
                        )
                        head = world.default_head()
                        updates = [(receipt_name, head, receipt, "")]
                        if not is_set:
                            updates.insert(0, (f"hold/{recipe}", head, None, ""))
                        world.push_tags(updates, now)
                        d.outcome = "activated"
            else:
                d.outcome, d.reason = evaluate_ready(world, req, now, when)
                if d.outcome == "eligible" and apply:
                    sha = req["sha"]
                    old = world.tags().get(f"ready/{recipe}", "")
                    receipt = json.dumps(
                        {
                            "request": ref,
                            "request_commit": commit,
                            "recipe": recipe,
                            "action": "ready",
                            "sha": sha,
                            "branch": req["branch"],
                            "claim": req["claim"],
                            "session": req["session"],
                            "pr": req["pr"],
                            "review": req["review"],
                            "previous": old or None,
                            "at": now.isoformat(),
                        },
                        indent=1,
                    )
                    updates = [(f"run-receipt/{recipe}/{sha}", sha, receipt, "")]
                    if old != sha:
                        updates.insert(
                            0, (f"ready/{recipe}", sha, None, world.raw(f"ready/{recipe}"))
                        )
                    world.push_tags(updates, now)
                    d.outcome = "activated"
        except Refused as e:
            d.outcome, d.reason = "refused", str(e)
        except Unavailable as e:
            d.outcome, d.reason = "refused", f"unavailable (retried next time): {e}"
        decisions.append(d)
    # then every pin-bearing queue row on the default branch, as a request in itself
    try:
        world.row_decisions = reconcile_rows(world, now, apply=apply)
    except Unavailable as e:
        world.row_decisions = []
        decisions.append(Decision("queue-rows", "", "refused", f"unavailable: {e}", "unavailable"))
    decisions += [d for _, d in world.row_decisions]
    return decisions


# ---------------------------------------------------------------- publishing


def _commit_file(cwd, text, message, now, parent=None):
    env = {"GIT_AUTHOR_DATE": now.isoformat(), "GIT_COMMITTER_DATE": now.isoformat()}
    blob = _git(cwd, "hash-object", "-w", "--stdin", input=text).stdout.strip()
    tree = _git(cwd, "mktree", input=f"100644 blob {blob}\trequest.toml\n").stdout.strip()
    extra = ["-p", parent] if parent else []
    return _git(cwd, "commit-tree", tree, *extra, "-m", message, env=env).stdout.strip()


def publish(
    remote,
    cwd,
    now,
    recipe,
    action="ready",
    sha=None,
    branch=None,
    claim=None,
    session=None,
    pr=None,
    review=None,
    supersedes=None,
    note=None,
):
    fields = {"version": 1, "action": action, "recipe": recipe}
    if action == "ready":
        fields.update(
            sha=sha,
            branch=branch,
            claim=claim,
            session=session,
            pr=pr,
            review=review,
            supersedes=supersedes,
        )
    fields.update(created=now.isoformat(), note=note)
    text = render(fields)
    parse(text)  # refuse locally what the reconciler would refuse
    ref = f"refs/heads/run-request/{recipe}/{secrets.token_hex(6)}"
    commit = _commit_file(
        cwd, text, f"run request: {action} {recipe}" + (f" at {sha}" if sha else ""), now
    )
    _git(cwd, "push", "-q", remote, f"{commit}:{ref}")  # a new ref: never a force push
    return ref


def withdraw(remote, cwd, ref, now):
    m = REQUEST_REF.match(ref)
    if not m:
        raise SystemExit(f"not a request ref: {ref}")
    _git(cwd, "fetch", "-q", "--no-tags", remote, f"+{ref}:refs/reconcile/withdraw")
    parent = _git(cwd, "rev-parse", "refs/reconcile/withdraw").stdout.strip()
    text = render(
        {"version": 1, "action": "withdraw", "recipe": m.group(1), "created": now.isoformat()}
    )
    commit = _commit_file(cwd, text, f"run request: withdraw {m.group(1)}", now, parent)
    _git(cwd, "push", "-q", remote, f"{commit}:{ref}")  # a fast-forward of the request
    return commit


# ---------------------------------------------------------------- command line


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("reconcile", help="decide every request; --apply sets the tags")
    r.add_argument("--apply", action="store_true")
    r.add_argument("--remote", default="origin")
    r.add_argument("--repo", default=os.environ.get("GITHUB_REPOSITORY", ""))
    r.add_argument("--default", default="master")
    p = sub.add_parser("publish", help="publish one request ref")
    p.add_argument("--action", choices=["ready", "hold"], default="ready")
    p.add_argument("--recipe", required=True)
    for k in ("sha", "branch", "claim", "session", "supersedes", "note"):
        p.add_argument(f"--{k}")
    p.add_argument("--pr", type=int)
    p.add_argument("--review", type=int)
    p.add_argument("--remote", default="origin")
    w = sub.add_parser("withdraw", help="withdraw a published request")
    w.add_argument("ref")
    w.add_argument("--remote", default="origin")
    c = sub.add_parser(
        "check-refs", help="refuse (exit 1) unless the recipe's release references are on origin"
    )
    c.add_argument("--recipe", required=True)
    c.add_argument("--remote", default="origin")
    c.add_argument("--default", default="master")
    a = ap.parse_args(argv)
    now = dt.datetime.now(dt.timezone.utc).replace(microsecond=0)
    cwd = _git(".", "rev-parse", "--show-toplevel").stdout.strip()
    if a.cmd == "publish":
        try:
            ref = publish(
                a.remote,
                cwd,
                now,
                a.recipe,
                a.action,
                a.sha,
                a.branch,
                a.claim,
                a.session,
                a.pr,
                a.review,
                a.supersedes,
                a.note,
            )
        except (Refused, Unavailable) as e:
            raise SystemExit(f"not published: {e}") from None
        print(
            f"published {ref}\nIt confers no authority: the scheduled reconciler checks it. "
            f"See its decision in the Run signal workflow's summary, or: "
            f"git ls-remote --tags origin 'ready/{a.recipe}' 'run-receipt/{a.recipe}/*'"
        )
        return 0
    if a.cmd == "check-refs":
        try:
            check_release_refs(World(a.remote, "", None, cwd, a.default), a.recipe)
        except (Refused, Unavailable) as e:
            print(f"::error::not ready: {e}")
            return 1
        print(f"release references of {a.recipe} are on origin at the queued commits")
        return 0
    if a.cmd == "withdraw":
        print(f"withdrawn {a.ref} at {withdraw(a.remote, cwd, a.ref, now)}")
        return 0
    token = os.environ.get("GITHUB_TOKEN", "")
    if not (token and a.repo):
        raise SystemExit("reconcile needs GITHUB_TOKEN and --repo (or GITHUB_REPOSITORY)")
    world = World(a.remote, a.repo, GitHubAPI(token), cwd, a.default)
    decisions = reconcile(world, now, apply=a.apply)
    lines = [d.line() for d in decisions] or ["no run requests"]
    print("\n".join(lines))
    blocked, note = record_watch(world, getattr(world, "row_decisions", []), now, apply=a.apply)
    watch = [
        f"BLOCKED {b['recipe']} at {b['pin'][:12]}: gate {b['gate']} ({b['reason']}); "
        f"fix: {b['fix']}"
        for b in blocked
    ] + ([note] if note else [])
    for w in watch:
        print(f"::warning::{w}")
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as f:
            f.write("## Run requests\n\n```\n" + "\n".join(lines) + "\n```\n")
            if watch:
                f.write(
                    "\n## Queue rows unsignalled for over 20 minutes\n\n```\n"
                    + "\n".join(watch) + "\n```\n"
                )
    return 0


if __name__ == "__main__":
    sys.exit(main())
