"""The release chain: start the §3.5 preflight when its prerequisites pass, and the release
when the preflight passes (owner direction, 17 December 2026).

A release used to wait on an agent twice after its last measurement was queued: once to read
the §5c worker-count sweep and set the preflight's ready signal, and once to read the
preflight back, commit its receipt and dispatch Deploy Release. The chain does both from the
default branch, on run-signal.yml's 15-minute schedule, from one committed declaration:

    bench/release-chain.toml   (armed by the release holder once the other §3 gates pass)

        version = "0.5.34"                 # the release this chain publishes
        claim = "release-0-5-34"           # the open release claim (verify requires it)
        candidate = "<40-hex>"             # the qualified candidate on master
        base_tag = "v0.5.33"               # the latest stable release
        bump = "patch"
        sweep = "bench-recalibrate-0534"   # the §5c sweep recipe, or "" when not required
        paired_bench_run = 123456789       # the §3.2 Benchmark run against base_tag

Each pass decides from what it reads, never from what it did before, and acts at most once
per release through create-only marker tags (`chain/<version>/preflight`,
`chain/<version>/deploy`): a pass acts only if its own push created the marker. A marker is
never moved or deleted by the chain: a marker whose action did not follow (no ready tag at it;
no Deploy Release run in flight and no release tag) blocks every later pass, which fails the
job, until an agent finishes by hand; so does a stale, adopting or unreadable sweep.

1. **Common gates.** The declaration parses; `v<version>` is not yet tagged; the candidate is
   on master and contains `base_tag`, the latest stable release; the claim is open, pins the
   candidate and has no `needs_louis`; every check run on the candidate has completed without
   failure; the paired Benchmark run concluded success on the candidate.
2. **Start the preflight** when, in addition, the sweep (if declared) has returned evidence
   whose archive digest matches its receipt, finished, measured a commit whose worker-cost
   inputs equal the candidate's, and whose every verdict file shows no adoption, no VOID
   family and "the reference stays" at every count; and the default branch's queue holds a
   `bench-release-preflight` row with `args=<candidate>,<base_tag>`; and no preflight attempt
   for the candidate has started. Then: marker, and `ready/bench-release-preflight` at the
   current master head (the run-signal ready path, its checks included).
3. **Start the release** when a preflight attempt for the candidate against `base_tag` has
   returned evidence and the receipt it earns, committed locally on master, makes
   `release_preflight.py verify --candidate --bump` (Deploy Release's own gate) allow it. Then:
   the receipt is pushed to master (with a lease on the master it was verified on), the deploy
   marker set, and Deploy Release dispatched. Deploy Release verifies again from fresh master.

    python3 bench/release_chain.py plan     # read-only: what the next pass would do, and why
    python3 bench/release_chain.py apply    # the scheduled job (default branch only)
"""

from __future__ import annotations

import argparse
import io
import json
import re
import subprocess
import sys
import tarfile
import tempfile
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_preflight as rp  # noqa: E402

REPO = Path(__file__).resolve().parents[1]
DECLARATION = "bench/release-chain.toml"
PREFLIGHT = "bench-release-preflight"
QUEUE = "bench/workstation-queue.txt"
VERSION_RE = re.compile(r"^\d+\.\d+\.\d+$")
RECIPE_RE = re.compile(r"^bench-[a-z0-9-]+$")
OK_CONCLUSIONS = {"success", "neutral", "skipped"}


class ChainError(RuntimeError):
    pass


def git(repo: Path, *args: str, binary: bool = False, check: bool = True):
    r = subprocess.run(["git", *args], cwd=repo, capture_output=True, text=not binary)
    if check and r.returncode != 0:
        err = r.stderr if isinstance(r.stderr, str) else r.stderr.decode(errors="replace")
        raise ChainError(f"git {' '.join(args)}: {err.strip()}")
    return r


def show(repo: Path, ref: str, path: str, binary: bool = False):
    r = git(repo, "show", f"{ref}:{path}", binary=binary, check=False)
    return r.stdout if r.returncode == 0 else None


# --- the declaration ----------------------------------------------------------------------


@dataclass
class Declaration:
    version: str
    claim: str
    candidate: str
    base_tag: str
    bump: str
    sweep: str
    paired_bench_run: int


def parse_declaration(text: str | None) -> Declaration | None:
    """None when no release is armed (no file, or `version` empty)."""
    if not text:
        return None
    data = tomllib.loads(text)
    if not data.get("version"):
        return None
    problems = []
    version = str(data["version"])
    if not VERSION_RE.fullmatch(version):
        problems.append(f"version {version!r}")
    if data.get("claim") != "release-" + version.replace(".", "-"):
        problems.append(f"claim {data.get('claim')!r} is not release-{version.replace('.', '-')}")
    if not rp.SHA40_RE.fullmatch(str(data.get("candidate", ""))):
        problems.append("candidate must be a full 40-hex commit")
    if not rp.SEMVER_TAG_RE.fullmatch(str(data.get("base_tag", ""))):
        problems.append(f"base_tag {data.get('base_tag')!r}")
    if data.get("bump") not in ("patch", "minor", "major"):
        problems.append(f"bump {data.get('bump')!r}")
    sweep = str(data.get("sweep", ""))
    if sweep and not RECIPE_RE.fullmatch(sweep):
        problems.append(f"sweep {sweep!r}")
    m = rp.SEMVER_TAG_RE.fullmatch(str(data.get("base_tag", "")))
    if m and data.get("bump") in ("patch", "minor", "major") and VERSION_RE.fullmatch(version):
        v = list(map(int, m.groups()))
        i = {"major": 0, "minor": 1, "patch": 2}[data["bump"]]
        v[i] += 1
        v[i + 1 :] = [0] * (2 - i)
        if ".".join(map(str, v)) != version:
            problems.append(
                f"{data['base_tag']} with a {data['bump']} bump is {'.'.join(map(str, v))}, not {version}"
            )
    run = data.get("paired_bench_run")
    if not isinstance(run, int) or isinstance(run, bool) or run <= 0:
        problems.append("paired_bench_run must be the Benchmark run's id")
    if problems:
        raise ChainError("bench/release-chain.toml: " + "; ".join(problems))
    return Declaration(
        version, data["claim"], data["candidate"], data["base_tag"], data["bump"], sweep, run
    )


# --- evidence receipts --------------------------------------------------------------------


@dataclass
class Attempt:
    path: str
    started: dict
    evidence: dict | None
    ended: dict | None


def attempts(repo: Path, recipe: str, ref: str = "refs/remotes/origin/evidence") -> list[Attempt]:
    r = git(repo, "ls-tree", "-d", "--name-only", ref, f"receipts/{recipe}/", check=False)
    out = []
    for d in sorted(r.stdout.split()) if r.returncode == 0 else []:

        def j(name):
            t = show(repo, ref, f"{d}/{name}")
            try:
                return json.loads(t) if t else None
            except json.JSONDecodeError:
                return None

        started = j("started.json")
        if started:
            out.append(Attempt(d, started, j("evidence.json"), j("ended.json")))
    return out


def bundle_bytes(repo: Path, ev: dict, ref: str = "refs/remotes/origin/evidence") -> bytes:
    """The archive an evidence receipt names, its digest checked against receipt and sidecar."""
    import hashlib

    commit, path, digest = ev.get("evidence_commit", ""), ev.get("bundle", ""), ev.get("sha256", "")
    if (
        not (rp.SHA40_RE.fullmatch(commit) and rp.SHA64_RE.fullmatch(digest))
        or ".." in path
        or path.startswith("/")
    ):
        raise ChainError(f"malformed evidence receipt {ev!r}")
    if git(repo, "merge-base", "--is-ancestor", commit, ref, check=False).returncode != 0:
        raise ChainError(f"evidence commit {commit[:8]} is not on the evidence branch")
    data = show(repo, commit, path, binary=True)
    side = show(repo, commit, path + ".sha256")
    if not data or not side:
        raise ChainError(f"missing {path} or its sidecar at {commit[:8]}")
    actual = hashlib.sha256(data).hexdigest()
    if actual != digest or side.split()[0] != digest:
        raise ChainError(f"{path}: digest {actual} != receipt {digest} / sidecar {side.split()[0]}")
    return data


def members(tar: bytes) -> dict[str, bytes]:
    out = {}
    with tarfile.open(fileobj=io.BytesIO(tar), mode="r:*") as t:
        for m in t.getmembers():
            if m.isfile():
                f = t.extractfile(m)
                if f is not None:
                    out[m.name.split("/", 1)[-1]] = f.read()
    return out


# --- the sweep ----------------------------------------------------------------------------


def sweep_verdict(files: dict[str, bytes]) -> list[str]:
    """Problems with a §5c sweep bundle's mechanical verdict (empty: no adoption anywhere)."""
    problems = []
    if "finished.txt" not in files:
        problems.append("the sweep did not finish (no finished.txt)")
    verdicts = {
        k: v.decode("utf-8", "replace") for k, v in files.items() if k.endswith("-verdict.txt")
    }
    if not verdicts:
        problems.append("the sweep has no verdict files")
    for name, text in sorted(verdicts.items()):
        choices = [ln for ln in text.splitlines() if ln.startswith("THE CHOICE at ")]
        if not choices:
            problems.append(f"{name}: no THE CHOICE line")
        for ln in choices:
            if not ln.rstrip().endswith(": none; the reference stays"):
                problems.append(f"{name}: {ln.strip()}")
        for ln in text.splitlines():
            if ln.startswith("VERDICT for ") and "NOT ADOPTED" not in ln:
                problems.append(f"{name}: {ln.strip()[:160]}")
            if re.search(r"\bVOID\b", ln):
                problems.append(f"{name}: {ln.strip()[:160]}")
    return problems


def sweep_evidence(repo: Path, decl: Declaration) -> tuple[dict | None, list[str], bool]:
    """The newest evidenced sweep attempt, if it is fresh for the candidate and a plain
    no-adoption: (its evidence, [], False). Otherwise (None, why, stop): stop is False only
    while no attempt has evidence yet (waiting for the workstation); an unreadable, stale or
    adopting sweep stops the chain for an agent (review of #3631, C3)."""
    why: list[str] = []
    for a in reversed(attempts(repo, decl.sweep)):
        if not a.evidence:
            why.append(f"{a.path}: no evidence yet")
            continue
        try:
            files = members(bundle_bytes(repo, a.evidence))
        except (ChainError, tarfile.TarError) as e:
            return None, [f"{a.path}: unreadable: {e}"], True
        commit = files.get("commit.txt", b"").decode().strip()
        if not rp.SHA40_RE.fullmatch(commit):
            return None, [f"{a.path}: no measured commit (commit.txt)"], True
        try:
            stale = rp.classify_paths(rp._changed_paths(repo, commit, decl.candidate))[
                "worker_cost"
            ]
        except rp.PreflightError as e:
            return None, [f"{a.path}: {e}"], True
        if stale:
            return (
                None,
                [
                    f"{a.path}: measured {commit[:8]}; worker-cost inputs changed since "
                    f"({', '.join(stale[:3])}): a new §5c sweep is needed"
                ],
                True,
            )
        problems = sweep_verdict(files)
        if problems:
            return (
                None,
                [f"{a.path}: " + p for p in problems]
                + ["the sweep's verdict is not a plain no-adoption; an agent reads it"],
                True,
            )
        return {"commit": commit, **a.evidence}, [], False
    return None, why or [f"no {decl.sweep} attempt yet"], False


# --- GitHub reads (injectable for tests) ----------------------------------------------------


def gh_api(path: str) -> dict:
    r = subprocess.run(["gh", "api", path], capture_output=True, text=True)
    if r.returncode != 0:
        raise ChainError(f"gh api {path}: {r.stderr.strip()}")
    return json.loads(r.stdout)


def ci_problems(decl: Declaration, repo_slug: str, api=gh_api) -> list[str]:
    problems = []
    runs = []
    page = 1
    while True:
        got = api(f"repos/{repo_slug}/commits/{decl.candidate}/check-runs?per_page=100&page={page}")
        runs += got.get("check_runs", [])
        if len(got.get("check_runs", [])) < 100:
            break
        page += 1
    if not runs:
        problems.append("no check runs on the candidate")
    for c in runs:
        if c.get("status") != "completed":
            problems.append(f"check {c.get('name')!r} is {c.get('status')}")
        elif c.get("conclusion") not in OK_CONCLUSIONS:
            problems.append(f"check {c.get('name')!r} concluded {c.get('conclusion')}")
    run = api(f"repos/{repo_slug}/actions/runs/{decl.paired_bench_run}")
    if run.get("head_sha") != decl.candidate or run.get("conclusion") != "success":
        problems.append(
            f"paired Benchmark run {decl.paired_bench_run}: {run.get('conclusion')} at {str(run.get('head_sha'))[:8]}, "
            f"not success at the candidate"
        )
    elif "bench" not in str(run.get("path", "")) and "Bench" not in str(run.get("name", "")):
        problems.append(
            f"run {decl.paired_bench_run} is {run.get('name')!r}, not the Benchmark workflow"
        )
    return problems


# --- the plan -----------------------------------------------------------------------------


@dataclass
class Plan:
    action: str  # none | wait | blocked | ready-preflight | release
    reasons: list[str] = field(default_factory=list)
    decl: Declaration | None = None
    master: str = ""
    receipt: str = ""
    receipt_path: str = ""


def remote_tag(repo: Path, name: str) -> str | None:
    """The commit of a tag as last fetched (run-signal.yml fetches v*, py-*, chain/* and ready/*)."""
    r = git(repo, "rev-parse", "--verify", "-q", f"refs/tags/{name}^{{commit}}", check=False)
    return r.stdout.strip() or None


def queue_row(repo: Path, ref: str, decl: Declaration) -> bool:
    text = show(repo, ref, QUEUE) or ""
    want = f"args={decl.candidate},{decl.base_tag}"
    return any(
        ln.split()[:1] == [PREFLIGHT] and want in ln.split()
        for ln in text.splitlines()
        if ln.strip() and not ln.lstrip().startswith("#")
    )


def preflight_attempts(repo: Path, decl: Declaration) -> list[Attempt]:
    out = []
    for a in attempts(repo, PREFLIGHT):
        args = str(a.started.get("args", "")).replace(",", " ").split()
        if decl.candidate in args or any(
            decl.candidate.startswith(x) and len(x) >= 12 for x in args
        ):
            out.append(a)
    return out


def receipt_text(
    decl: Declaration, base_sha: str, ev: dict, sweep: dict | None, attempt: str
) -> str:
    if sweep:
        recal = [
            "- `preflight_recalibration`: `completed`",
            f"- `preflight_recalibration_commit`: `{sweep['commit']}`",
            f"- `preflight_recalibration_evidence`: `{sweep['evidence_commit']} {sweep['bundle']} (sha256 {sweep['sha256']}), "
            "no adoption in any family; the shipped plan is retained`",
        ]
    else:
        recal = ["- `preflight_recalibration`: `not required`"]
    return "\n".join(
        [
            f"claim: {decl.claim}",
            "by: release-chain",
            "outcome: partial",
            "verdict: preflight-pass",
            f"evidence: [i9 preflight]({ev['evidence_commit']}:{ev['bundle']})",
            "",
            f"# {decl.version} physical release gate (release chain)",
            "",
            f"- `preflight_candidate`: `{decl.candidate}`",
            f"- `preflight_base`: `{base_sha}`",
            f"- `preflight_evidence_commit`: `{ev['evidence_commit']}`",
            f"- `preflight_bundle`: `{ev['bundle']}`",
            f"- `preflight_sha256`: `{ev['sha256']}`",
            *recal,
            "",
            f"Written by bench/release_chain.py from attempt {attempt}. Deploy Release's own verifier",
            "(`release_preflight.py verify`) re-judged the archive from the evidence branch and allowed",
            "the release before this receipt was pushed; the agent's readback (the release delta) follows.",
            "",
        ]
    )


def plan(
    repo: Path, repo_slug: str, master_ref: str = "refs/remotes/origin/master", api=gh_api
) -> Plan:
    master = git(repo, "rev-parse", "--verify", f"{master_ref}^{{commit}}").stdout.strip()
    try:
        decl = parse_declaration(show(repo, master, DECLARATION))
    except (ChainError, tomllib.TOMLDecodeError) as e:
        return Plan("blocked", [str(e)], master=master)
    if decl is None:
        return Plan("none", ["no release armed (bench/release-chain.toml)"], master=master)
    p = Plan("wait", [], decl, master)
    if remote_tag(repo, f"v{decl.version}") or remote_tag(repo, f"py-{decl.version}"):
        p.action, p.reasons = "none", [f"{decl.version} is already tagged"]
        return p
    base_sha = remote_tag(repo, decl.base_tag)
    blocked = []
    if not base_sha:
        blocked.append(f"no tag {decl.base_tag}")
    if (
        git(repo, "merge-base", "--is-ancestor", decl.candidate, master, check=False).returncode
        != 0
    ):
        blocked.append("the candidate is not on master")
    elif (
        base_sha
        and git(
            repo, "merge-base", "--is-ancestor", base_sha, decl.candidate, check=False
        ).returncode
        != 0
    ):
        blocked.append(f"the candidate does not contain {decl.base_tag}")
    if base_sha:
        tags, conflicts = rp._release_inventory(repo)
        if not tags or tags[0][2] != base_sha or tags[0][0] in conflicts:
            blocked.append(f"{decl.base_tag} is not the latest unambiguous stable release")
        blocked += rp._pinned_release_claim(repo, master, decl.candidate, decl.base_tag, decl.bump)
    if blocked:
        p.action, p.reasons = "blocked", blocked
        return p
    try:
        ci = ci_problems(decl, repo_slug, api)
    except ChainError as e:
        ci = [str(e)]
    if ci:
        p.reasons = ["candidate checks: " + c for c in ci]
        return p

    sweep = None
    if not decl.sweep:
        try:
            cost = rp.classify_paths(rp._changed_paths(repo, base_sha, decl.candidate))[
                "worker_cost"
            ]
        except rp.PreflightError as e:
            cost = [str(e)]
        if cost:
            p.action, p.reasons = (
                "blocked",
                [
                    f"no sweep declared, but worker-cost inputs changed since {decl.base_tag} "
                    f"({', '.join(cost[:3])}): §5c requires one"
                ],
            )
            return p
    if decl.sweep:
        sweep, why, stop = sweep_evidence(repo, decl)
        if sweep is None:
            p.reasons = why
            if stop:
                p.action = "blocked"
            return p

    started = preflight_attempts(repo, decl)
    if not started:
        if not queue_row(repo, master, decl):
            p.action, p.reasons = (
                "blocked",
                [f"no {PREFLIGHT} row with args={decl.candidate},{decl.base_tag} in the queue"],
            )
        elif marked := remote_tag(repo, f"chain/{decl.version}/preflight"):
            if remote_tag(repo, f"ready/{PREFLIGHT}") == marked:
                p.reasons = ["the preflight is signalled; waiting for the workstation to start it"]
            else:
                # the marker went up but the signal did not land at it (check-refs or signal
                # refused, or the push failed): nothing will start it (review of #3631, C3)
                p.action, p.reasons = (
                    "blocked",
                    [
                        f"chain/{decl.version}/preflight is at {marked[:12]} but ready/{PREFLIGHT} is not: "
                        f"the signal failed; an agent signals the preflight by hand"
                    ],
                )
        else:
            p.action, p.reasons = "ready-preflight", ["prerequisites pass"]
        return p

    evidenced = [a for a in started if a.evidence]
    if not evidenced:
        p.reasons = [f"preflight {started[-1].path} running"]
        return p
    a = evidenced[-1]
    if remote_tag(repo, f"chain/{decl.version}/deploy"):
        try:
            runs = api(
                f"repos/{repo_slug}/actions/workflows/deploy.yml/runs?event=workflow_dispatch&per_page=1"
            )
        except ChainError as e:
            p.action, p.reasons = (
                "blocked",
                [f"Deploy Release is dispatched, but its runs are unreadable: {e}"],
            )
            return p
        run = (runs.get("workflow_runs") or [None])[0]
        if run and run.get("status") != "completed":
            p.reasons = [
                f"Deploy Release run {run.get('id')} is {run.get('status')}; waiting for its tag"
            ]
        else:
            # dispatched, no release tag, and no Deploy run in flight: the dispatch or the
            # release failed, and every later pass would otherwise wait in silence (C3)
            seen = (
                f"its latest run {run.get('id')} concluded {run.get('conclusion')}"
                if run
                else "no Deploy Release run"
            )
            p.action, p.reasons = (
                "blocked",
                [
                    f"chain/{decl.version}/deploy is set but {decl.version} is not tagged and "
                    f"{seen}: an agent finishes the release by hand"
                ],
            )
        return p
    started_at = str(a.started.get("started_at", ""))
    if not re.fullmatch(r"\d{4}-\d{2}-\d{2}T.*", started_at):
        p.action, p.reasons = (
            "blocked",
            [f"{a.path}: started.json has no started_at to date the receipt"],
        )
        return p
    p.receipt = receipt_text(decl, base_sha, a.evidence, sweep, a.path)
    p.receipt_path = f"frontier/deltas/{started_at[:10]}-{decl.claim}-chain-receipt.md"
    p.action, p.reasons = (
        "release",
        [f"preflight {a.path}: {a.evidence.get('outcome', '')}; verify decides"],
    )
    return p


# --- applying a plan ----------------------------------------------------------------------


def verify_with_receipt(repo: Path, p: Plan) -> dict:
    """Commit the receipt on top of master locally and run Deploy Release's own verifier
    against that snapshot (no fetch: the caller fetched master, evidence and tags)."""
    git(repo, "checkout", "-q", "--detach", p.master)
    (repo / p.receipt_path).write_text(p.receipt)
    git(repo, "add", p.receipt_path)
    git(
        repo,
        "-c",
        "user.name=github-actions",
        "-c",
        "user.email=github-actions@users.noreply.github.com",
        "commit",
        "-q",
        "-m",
        f"frontier: {p.decl.version} preflight receipt (release chain)",
    )
    head = git(repo, "rev-parse", "HEAD").stdout.strip()
    git(repo, "update-ref", "refs/remotes/origin/master", head)
    try:
        res = rp.verify_release(
            repo,
            expected_head=head,
            candidate=p.decl.candidate,
            bump=p.decl.bump,
            base_tag=p.decl.base_tag,
            fetch=False,
        )
    finally:
        git(repo, "update-ref", "refs/remotes/origin/master", p.master)
    res["receipt_commit"] = head
    return res


def create_marker(repo: Path, name: str, sha: str) -> None:
    """Create-only: fails unless this push created the marker on origin (one action per release).

    A plain push of a tag that already names the same commit succeeds ("Everything
    up-to-date"), so the marker would not stop a second action (review of #3631, C2). Porcelain
    output flags a newly created ref `*`; anything else (`=` up to date, `!` rejected) refuses."""
    r = git(repo, "push", "--porcelain", "origin", f"{sha}:refs/tags/{name}", check=False)
    flags = [ln.split("\t", 1)[0] for ln in r.stdout.splitlines() if f":refs/tags/{name}\t" in ln]
    if r.returncode != 0 or flags != ["*"]:
        raise ChainError(
            f"{name} was not created on origin (it exists, or the push failed): {r.stdout.strip()} {r.stderr.strip()}"
        )


def apply(repo: Path, repo_slug: str) -> int:
    p = plan(repo, repo_slug)
    print(json.dumps({"action": p.action, "reasons": p.reasons, "master": p.master}))
    if p.action == "ready-preflight":
        create_marker(repo, f"chain/{p.decl.version}/preflight", p.master)
        subprocess.run(
            ["python3", "bench/run_requests.py", "check-refs", "--recipe", PREFLIGHT],
            cwd=repo,
            check=True,
        )
        subprocess.run(
            ["python3", "bench/ab_recipe_ci.py", "signal", p.master, PREFLIGHT, repo_slug],
            cwd=repo,
            check=True,
        )
        git(repo, "push", "-f", "origin", f"{p.master}:refs/tags/ready/{PREFLIGHT}")
        got = git(
            repo, "ls-remote", "--tags", "origin", f"refs/tags/ready/{PREFLIGHT}"
        ).stdout.split()
        if not got or got[0] != p.master:
            print(f"::error::ready/{PREFLIGHT} is not at {p.master}")
            return 1
        print(f"release-chain: {p.decl.version}: ready/{PREFLIGHT} at {p.master}")
        return 0
    if p.action == "release":
        res = verify_with_receipt(repo, p)
        if not res.get("allowed"):
            print(f"release-chain: verify does not allow {p.decl.version}: {res.get('reason')}")
            return 0 if "VALID FAIL" in str(res.get("reason")) else 1
        # the receipt lands only on the master it was verified on
        git(
            repo,
            "push",
            f"--force-with-lease=refs/heads/master:{p.master}",
            "origin",
            f"{res['receipt_commit']}:refs/heads/master",
        )
        create_marker(repo, f"chain/{p.decl.version}/deploy", p.decl.candidate)
        subprocess.run(
            [
                "gh",
                "workflow",
                "run",
                "deploy.yml",
                "--repo",
                repo_slug,
                "--ref",
                "master",
                "-f",
                f"candidate={p.decl.candidate}",
                "-f",
                f"bump={p.decl.bump}",
            ],
            check=True,
        )
        print(
            f"release-chain: {p.decl.version}: receipt {res['receipt_commit'][:8]} pushed, Deploy Release dispatched"
        )
        return 0
    return 1 if p.action == "blocked" else 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("cmd", choices=("plan", "apply"))
    ap.add_argument("--repo", type=Path, default=REPO)
    ap.add_argument("--slug", default="lmmx/mibz2")
    a = ap.parse_args(argv)
    if a.cmd == "plan":
        p = plan(a.repo, a.slug)
        print(f"release-chain: {p.action}" + (f" ({p.decl.version})" if p.decl else ""))
        for r in p.reasons:
            print(f"  - {r}")
        return 0
    return apply(a.repo, a.slug)


if __name__ == "__main__":
    sys.exit(main())
