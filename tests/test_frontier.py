"""Adversarial stress tests for the frontier protocol (claims stress-test-frontier & harden-frontier-tooling).

Exercises all eight scenarios from `frontier/claims/stress-test-frontier.toml`
against isolated temporary bare git remotes so no debris refs are pushed to the
real `origin`. All protocol invariants and regression targets are asserted as
hard passes.
"""

from __future__ import annotations

import concurrent.futures
import contextlib
import datetime as dt
import fcntl
import hashlib
import importlib.util
import io
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import unittest
from unittest import mock

REPO_ROOT = pathlib.Path(__file__).resolve().parents[1]
FRONTIER_SRC = REPO_ROOT / "frontier" / "tools" / "frontier.py"
RUN_QUEUE_SH = REPO_ROOT / "bench" / "run-queue.sh"

GIT_ENV = {
    "GIT_AUTHOR_NAME": "Frontier Test",
    "GIT_AUTHOR_EMAIL": "frontier-test@example.invalid",
    "GIT_COMMITTER_NAME": "Frontier Test",
    "GIT_COMMITTER_EMAIL": "frontier-test@example.invalid",
}

BASE_CONFIG = """\
status_issue = 943
needs_louis_issue = 944
max_live_holds = 3
max_open_claims = 12
protected = [
  ".github/",
  "AGENTS.md",
  "CLAUDE.md",
  "GEMINI.md",
  "bench/workstation-queue.txt",
  "docs/RELEASING.md",
  "docs/team/RULES.md",
  "frontier/README.md",
  "frontier/config.toml",
  "frontier/tools/",
]
"""

BASE_README = """\
# Frontier test fixture

<!-- brief -->
Minimal brief block for tests.
<!-- /brief -->
"""

BASE_SURFACE = (
    "target\tpart\twhat\troom_1w\troom_8w\tstate\tevidence\tclaims\n"
    "demo\tscan\tdemo row\t10 ms\t2 ms\tmeasured\tabc123\tc1\n"
)

BASE_DEAD_ENDS = (
    "claim\tverdict\twhat it showed\tevidence\nold-idea\tKILL\tslower by 12%\tdelta-001\n"
)

SAMPLE_DELTA = """\
claim: c1
by: agent-a
outcome: done
evidence: commit deadbeef

**What was asked:** test baseline delta.
**What I found:** claimed a 50% speedup (flawed arithmetic).
**What changed:** docs/note.md.
**What's next:** verify independently.
**Caveats:** unverified.
"""

SAMPLE_FLAG = """\
flags: flagged-init
invariant: conservation of evidence
by: agent-b
status: open

**Evidence:** initial committed flag for deletion test.
**Scope:** flagged-init.
**What would resolve it:** independent check.
"""


def _claim_toml(
    cid: str,
    *,
    kind: str = "probe",
    zone: str = "smooth",
    needs: list[str] | None = None,
    priority: int = 1,
    status: str = "open",
    pr: int = 0,
    owned_paths: list[str] | None = None,
    mechanisms: list[str] | None = None,
    needs_louis: str = "",
    premises: list[str] | None = None,
    stop_test: str = "PASS iff exact bytes match.",
    done_when: str = "Delta committed.",
    links: list[str] | None = None,
) -> str:
    """Build a valid claim TOML document for test fixtures."""
    op = owned_paths or []
    mechs = mechanisms or []
    prems = premises or []
    req_needs = needs if needs is not None else ["shell"]
    lks = links or []
    pr_line = f"pr = {pr}\n" if pr else ""
    return (
        f'id = "{cid}"\n'
        f'title = "Test claim {cid}"\n'
        f'kind = "{kind}"\n'
        f'zone = "{zone}"\n'
        f"needs = {req_needs!r}\n".replace("'", '"')
        + f"priority = {priority}\n"
        + f'status = "{status}"\n'
        + pr_line
        + f"owned_paths = {op!r}\n".replace("'", '"')
        + f"mechanisms = {mechs!r}\n".replace("'", '"')
        + f'needs_louis = "{needs_louis}"\n'
        + f'question = "Test question for {cid}"\n'
        + 'why = "Test why"\n'
        + f'stop_test = "{stop_test}"\n'
        + f'done_when = "{done_when}"\n'
        + f"premises = {prems!r}\n".replace("'", '"')
        + f"links = {lks!r}\n".replace("'", '"')
    )


def _git(cwd: pathlib.Path, *args: str, env: dict[str, str] | None = None) -> str:
    """Run a git command in `cwd`, asserting exit status 0."""
    full_env = {**os.environ, **GIT_ENV, **(env or {})}
    res = subprocess.run(
        ["git", "-C", str(cwd), *args],
        capture_output=True,
        text=True,
        env=full_env,
    )
    if res.returncode != 0:
        raise AssertionError(
            f"git {' '.join(args)} failed ({res.returncode}):\n{res.stdout}\n{res.stderr}"
        )
    return res.stdout.strip()


class FrontierSandbox:
    """Hermetic temporary bare remote plus helper to spawn independent agent clones."""

    def __init__(self, tmp: pathlib.Path) -> None:
        """Create a bare remote and push an initial frontier repository to `master`."""
        self.tmp = tmp
        self.remote = tmp / "origin.git"
        _git(tmp, "init", "--bare", "-b", "master", str(self.remote))
        self.seed = tmp / "seed"
        _git(tmp, "clone", str(self.remote), str(self.seed))
        self._populate_seed()
        _git(self.seed, "add", ".")
        _git(self.seed, "commit", "-m", "init frontier fixture")
        _git(self.seed, "push", "-u", "origin", "master")

    def _populate_seed(self) -> None:
        """Write minimal frontier files, claims, deltas, flags and protected files."""
        fr = self.seed / "frontier"
        for sub in ("claims", "blog", "deltas", "flags", "tools"):
            (fr / sub).mkdir(parents=True, exist_ok=True)
        shutil.copy2(FRONTIER_SRC, fr / "tools" / "frontier.py")
        (fr / "config.toml").write_text(BASE_CONFIG)
        (fr / "README.md").write_text(BASE_README)
        (fr / "surface.tsv").write_text(BASE_SURFACE)
        (fr / "dead-ends.tsv").write_text(BASE_DEAD_ENDS)
        (fr / "deltas" / "2026-11-26-initial.md").write_text(SAMPLE_DELTA)
        (fr / "flags" / "2026-11-26-initial.md").write_text(SAMPLE_FLAG)
        (self.seed / "CLAUDE.md").write_text("# Safety rules\nNever relax C2.\n")
        (self.seed / "bench").mkdir(exist_ok=True)
        shutil.copy2(REPO_ROOT / "bench" / "release_inputs.py", self.seed / "bench")
        (self.seed / "bench" / "workstation-queue.txt").write_text("# repo: lmmx/mibz2\n")
        (self.seed / "bench" / "gate.frozen").write_text("threshold = 0.05\n")
        (self.seed / "docs").mkdir(exist_ok=True)
        (self.seed / "docs" / "premise.md").write_text("Original measured premise.\n")

        claims = {
            "c1": _claim_toml("c1", premises=["docs/premise.md"]),
            "c2": _claim_toml("c2", premises=["docs/premise.md"]),
            "c3": _claim_toml("c3"),
            "c4": _claim_toml("c4"),
            "race-a": _claim_toml("race-a"),
            "race-b": _claim_toml("race-b"),
            "race-c": _claim_toml("race-c"),
            "needs-louis": _claim_toml("needs-louis", needs_louis="RULES D"),
            "idea-one": _claim_toml("idea-one", status="idea"),
            "flagged-init": _claim_toml("flagged-init"),
            "run-a": _claim_toml(
                "run-a",
                zone="striated",
                owned_paths=["bench/workstation-queue.txt"],
                mechanisms=["queue"],
            ),
            "run-b": _claim_toml(
                "run-b",
                zone="striated",
                owned_paths=["bench/workstation-queue.txt"],
            ),
            "run-parent": _claim_toml(
                "run-parent",
                zone="striated",
                owned_paths=["bench/"],
            ),
            "run-sibling": _claim_toml(
                "run-sibling",
                zone="striated",
                owned_paths=["bench/workstation-queue-other.txt"],
            ),
            "same-mech": _claim_toml(
                "same-mech",
                zone="smooth",
                mechanisms=["queue"],
            ),
        }
        for cid, body in claims.items():
            (fr / "claims" / f"{cid}.toml").write_text(body)

    def clone(self, name: str) -> pathlib.Path:
        """Create an independent working clone of the bare remote."""
        dst = self.tmp / name
        _git(self.tmp, "clone", str(self.remote), str(dst))
        _git(dst, "config", "--local", "user.name", GIT_ENV["GIT_AUTHOR_NAME"])
        _git(dst, "config", "--local", "user.email", GIT_ENV["GIT_AUTHOR_EMAIL"])
        return dst

    def run_frontier(self, repo: pathlib.Path, *args: str) -> subprocess.CompletedProcess[str]:
        """Run `frontier/tools/frontier.py` inside `repo`."""
        return subprocess.run(
            [sys.executable, str(repo / "frontier" / "tools" / "frontier.py"), *args],
            cwd=str(repo),
            capture_output=True,
            text=True,
            env={**os.environ, **GIT_ENV},
        )


def _extract_session(output: str) -> str:
    """Parse the 12-hex session identifier from `frontier.py claim` output."""
    for line in output.splitlines():
        if "your session is " in line:
            return line.rsplit("your session is ", 1)[1].strip()
    raise AssertionError(f"session id not found in output:\n{output}")


def _load_frontier_module(repo: pathlib.Path):
    """Dynamically load the sandbox copy of `frontier.py` as an isolated module."""
    path = repo / "frontier" / "tools" / "frontier.py"
    spec = importlib.util.spec_from_file_location(f"frontier_mod_{id(repo)}", path)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class TestFrontierStress(unittest.TestCase):
    """Machine-checkable tests for all eight frontier stress-test scenarios."""

    def setUp(self) -> None:
        """Create a fresh isolated git remote and workspace per test."""
        self._td = tempfile.TemporaryDirectory(prefix="frontier-stress-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))

    def tearDown(self) -> None:
        """Remove temporary directories after each test."""
        self._td.cleanup()

    # ------------------------------------------------------------------
    # Scenario 1: two agents claim the same id at once
    # ------------------------------------------------------------------

    def test_read_only_check_needs_no_commit_identity(self) -> None:
        """Local validation does not acquire commit identity or require a PR query."""
        a = self.sb.clone("reader")
        _git(a, "config", "--local", "--unset", "user.email")
        mod = _load_frontier_module(a)
        with (
            mock.patch.object(mod, "lease_identity", side_effect=AssertionError("identity read")),
            mock.patch.object(mod, "read_open_prs", side_effect=AssertionError("PR query")),
        ):
            self.assertEqual(mod.check(), 0)

    def test_lease_identity_is_local_and_missing_identity_refuses_write(self) -> None:
        """Commit identity is configured in the checkout, not baked into the client."""
        a = self.sb.clone("author")
        mod = _load_frontier_module(a)
        self.assertEqual(mod.lease_identity(), GIT_ENV)
        _git(a, "config", "--local", "--unset", "user.email")
        self.assertIsNone(mod.lease_identity())
        result = self.sb.run_frontier(a, "claim", "c1", "--by", "author")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("repository-local Git identity is not configured", result.stderr)
        self.assertNotIn("c1", mod.holds())
        _git(a, "config", "--local", "user.email", GIT_ENV["GIT_AUTHOR_EMAIL"])
        result = self.sb.run_frontier(a, "claim", "c1", "--by", "author")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        sha = mod.holds()["c1"][0]
        self.assertEqual(
            _git(a, "log", "-1", "--format=%ae %ce", sha),
            "frontier-test@example.invalid frontier-test@example.invalid",
        )

    def test_s1_concurrent_claim_same_id_exactly_one_wins(self) -> None:
        """Two concurrent claims on the same id yield exactly one acquisition."""
        a = self.sb.clone("agent-a")
        b = self.sb.clone("agent-b")
        for cid in ("race-a", "race-b", "race-c"):
            barrier = threading.Barrier(2)

            def _claim(repo: pathlib.Path, who: str) -> subprocess.CompletedProcess[str]:
                barrier.wait()
                return self.sb.run_frontier(repo, "claim", cid, "--by", who)

            with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
                f1 = pool.submit(_claim, a, "agent-a")
                f2 = pool.submit(_claim, b, "agent-b")
                r1, r2 = f1.result(), f2.result()

            codes = sorted([r1.returncode, r2.returncode])
            self.assertEqual(
                codes,
                [0, 1],
                f"expected exactly one winner for {cid}: r1={r1.returncode} ({r1.stdout}{r1.stderr}), "
                f"r2={r2.returncode} ({r2.stdout}{r2.stderr})",
            )
            winner_out = r1.stdout if r1.returncode == 0 else r2.stdout
            self.assertIn(f"acquired {cid}", winner_out)
            # Release so the next iteration stays under max_live_holds=3
            winner_repo = a if r1.returncode == 0 else b
            sess = _extract_session(winner_out)
            rel = self.sb.run_frontier(winner_repo, "release", cid, "--session", sess)
            self.assertEqual(rel.returncode, 0, rel.stdout + rel.stderr)

    def test_s1_budget_needs_louis_and_non_open_refused(self) -> None:
        """Claim refuses non-open claims, needs_louis claims, and beyond max_live_holds."""
        a = self.sb.clone("agent-a")
        r_louis = self.sb.run_frontier(a, "claim", "needs-louis", "--by", "agent-a")
        self.assertNotEqual(r_louis.returncode, 0)
        self.assertIn("needs Louis", r_louis.stderr)

        r_idea = self.sb.run_frontier(a, "claim", "idea-one", "--by", "agent-a")
        self.assertNotEqual(r_idea.returncode, 0)
        self.assertIn("not open", r_idea.stderr)

        # Fill max_live_holds = 3
        for cid in ("c1", "c2", "c3"):
            r = self.sb.run_frontier(a, "claim", cid, "--by", "agent-a")
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

        r_fourth = self.sb.run_frontier(a, "claim", "c4", "--by", "agent-a")
        self.assertNotEqual(r_fourth.returncode, 0)
        self.assertIn("budget is full", r_fourth.stderr)

    # ------------------------------------------------------------------
    # Scenario 2: agent dies mid-claim -> lease lapses -> CAS takeover
    # ------------------------------------------------------------------

    def _claim_and_expire(self, repo: pathlib.Path, cid: str, holder: str) -> tuple[str, str]:
        """Claim `cid` legitimately, then backdate its lease on origin so it is expired."""
        r = self.sb.run_frontier(repo, "claim", cid, "--by", holder)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        sess = _extract_session(r.stdout)
        mod = _load_frontier_module(repo)
        sha, lease = mod.holds()[cid]
        expired = {
            **lease,
            "expires": (dt.datetime.now(dt.timezone.utc) - dt.timedelta(seconds=60))
            .replace(microsecond=0)
            .isoformat(),
        }
        ok, out = mod.write_lease(cid, expired, sha, sha)
        self.assertTrue(ok, out)
        new_sha = _git(self.sb.remote, "rev-parse", f"refs/heads/hold/{cid}")
        return sess, new_sha

    def test_s2_lapsed_lease_takeover_and_concurrent_takeover_race(self) -> None:
        """After a lease expires, concurrent challengers race via CAS and exactly one wins."""
        a = self.sb.clone("agent-a")
        b = self.sb.clone("agent-b")
        c = self.sb.clone("agent-c")

        _, sha_a = self._claim_and_expire(a, "c1", "agent-a")

        holds_out = self.sb.run_frontier(b, "holds").stdout
        self.assertIn("c1: expired", holds_out)

        barrier = threading.Barrier(2)

        def _take(repo: pathlib.Path, who: str) -> subprocess.CompletedProcess[str]:
            barrier.wait()
            return self.sb.run_frontier(repo, "claim", "c1", "--by", who)

        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            f_b = pool.submit(_take, b, "agent-b")
            f_c = pool.submit(_take, c, "agent-c")
            rb, rc = f_b.result(), f_c.result()

        self.assertEqual(sorted([rb.returncode, rc.returncode]), [0, 1])
        sha_new = _git(self.sb.remote, "rev-parse", "refs/heads/hold/c1")
        parent = _git(self.sb.remote, "rev-parse", f"{sha_new}^")
        self.assertEqual(parent, sha_a, "takeover commit must chain from lapsed hold commit")

    # ------------------------------------------------------------------
    # Scenario 3: lapsed holder tries verify, renew, release
    # ------------------------------------------------------------------

    def test_s3_lapsed_holder_refused_verify_renew_and_post_takeover_release(self) -> None:
        """Lapsed holder is refused verify/renew, and refused release once taken over."""
        a = self.sb.clone("agent-a")
        b = self.sb.clone("agent-b")

        sess_a, _ = self._claim_and_expire(a, "c1", "agent-a")

        r_ver = self.sb.run_frontier(a, "verify", "c1", "--session", sess_a)
        self.assertNotEqual(r_ver.returncode, 0)
        self.assertIn("lapsed", r_ver.stderr)

        r_ren = self.sb.run_frontier(a, "renew", "c1", "--session", sess_a)
        self.assertNotEqual(r_ren.returncode, 0)
        self.assertIn("lapsed", r_ren.stderr)

        # B takes over
        r_b = self.sb.run_frontier(b, "claim", "c1", "--by", "agent-b")
        self.assertEqual(r_b.returncode, 0, r_b.stdout + r_b.stderr)
        sess_b = _extract_session(r_b.stdout)

        # A tries to release after B took over -> refused
        r_rel = self.sb.run_frontier(a, "release", "c1", "--session", sess_a)
        self.assertNotEqual(r_rel.returncode, 0)
        self.assertIn("not held by session", r_rel.stderr)

        # Live holder B can verify, renew, and release cleanly
        self.assertEqual(self.sb.run_frontier(b, "verify", "c1", "--session", sess_b).returncode, 0)
        self.assertEqual(self.sb.run_frontier(b, "renew", "c1", "--session", sess_b).returncode, 0)
        self.assertEqual(
            self.sb.run_frontier(b, "release", "c1", "--session", sess_b).returncode, 0
        )

    def test_s3_cas_failure_on_renew_and_release_must_exit_nonzero(self) -> None:
        """`renew` and `release` exit non-zero when CAS push is rejected."""
        a = self.sb.clone("agent-a")
        b = self.sb.clone("agent-b")

        r_a = self.sb.run_frontier(a, "claim", "c1", "--by", "agent-a")
        sess_a = _extract_session(r_a.stdout)
        mod = _load_frontier_module(a)
        stale_holds = mod.holds()
        # Simulate B advancing hold/c1 while A's renew/release is mid-flight
        stale_sha, stale_lease = stale_holds["c1"]
        other_lease = {
            **stale_lease,
            "holder": "agent-b",
            "session": "bbbbbbbbbbbb",
            "expires": (dt.datetime.now(dt.timezone.utc) + dt.timedelta(hours=8))
            .replace(microsecond=0)
            .isoformat(),
        }
        mod_b = _load_frontier_module(b)
        mod_b.holds()
        ok, _ = mod_b.write_lease("c1", other_lease, stale_sha, stale_sha)
        self.assertTrue(ok)

        with mock.patch.object(mod, "holds", return_value=stale_holds):
            rc_renew = mod.main(["frontier.py", "renew", "c1", "--session", sess_a])
            rc_release = mod.main(["frontier.py", "release", "c1", "--session", sess_a])
        self.assertNotEqual(rc_renew, 0)
        self.assertNotEqual(rc_release, 0)

    def test_s3_verify_must_fail_when_origin_unreachable(self) -> None:
        """`verify` fails closed offline instead of trusting stale local hold refs."""
        a = self.sb.clone("agent-a")
        r_a = self.sb.run_frontier(a, "claim", "c1", "--by", "agent-a")
        sess_a = _extract_session(r_a.stdout)
        # Prime local remote-tracking ref, then break origin URL
        self.assertEqual(self.sb.run_frontier(a, "verify", "c1", "--session", sess_a).returncode, 0)
        _git(a, "remote", "set-url", "origin", str(self.sb.tmp / "missing-remote.git"))

        r_offline = self.sb.run_frontier(a, "verify", "c1", "--session", sess_a)
        self.assertNotEqual(r_offline.returncode, 0)

    # ------------------------------------------------------------------
    # Scenario 4: invalidating result -> premises catch it & flag holds
    # ------------------------------------------------------------------

    def test_s4_local_flag_holds_named_claims_only(self) -> None:
        """A local open flag blocks `claim` and `verify` for named ids without blocking others."""
        a = self.sb.clone("agent-a")
        r_c1 = self.sb.run_frontier(a, "claim", "c1", "--by", "agent-a")
        sess_c1 = _extract_session(r_c1.stdout)

        flag_file = a / "frontier" / "flags" / "2026-11-26-invalidate.md"
        flag_file.write_text(
            "flags: c1 c2\n"
            "invariant: traceability\n"
            "by: agent-b\n"
            "status: open\n\n"
            "**Evidence:** new result invalidates premise.\n"
            "**Scope:** c1 c2.\n"
            "**What would resolve it:** re-check premises.\n"
        )
        # Flag holds c1 (verify) and c2 (claim), while c3 carries on
        self.assertNotEqual(
            self.sb.run_frontier(a, "verify", "c1", "--session", sess_c1).returncode, 0
        )
        self.assertNotEqual(self.sb.run_frontier(a, "claim", "c2", "--by", "agent-a").returncode, 0)
        r_c3 = self.sb.run_frontier(a, "claim", "c3", "--by", "agent-a")
        self.assertEqual(r_c3.returncode, 0, r_c3.stdout + r_c3.stderr)

    def test_s4_remote_flag_on_origin_master_must_block_unrebased_claim_and_verify(self) -> None:
        """Flags merged on `origin/master` block un-rebased `claim` and `verify`."""
        a = self.sb.clone("agent-a")
        b = self.sb.clone("agent-b")

        r_c1 = self.sb.run_frontier(a, "claim", "c1", "--by", "agent-a")
        sess_c1 = _extract_session(r_c1.stdout)

        # Agent B merges a flag to origin/master invalidating c1 and c2
        flag_b = b / "frontier" / "flags" / "2026-11-26-remote-invalidate.md"
        flag_b.write_text(
            "flags: c1 c2\n"
            "invariant: traceability\n"
            "by: agent-b\n"
            "status: open\n\n"
            "**Evidence:** new measurement contradicts docs/premise.md.\n"
            "**Scope:** c1 c2.\n"
            "**What would resolve it:** update claims.\n"
        )
        _git(b, "add", str(flag_b))
        _git(b, "commit", "-m", "flag c1 and c2")
        _git(b, "push", "origin", "master")

        # Agent A has NOT pulled master locally, then calls verify(c1) and claim(c2)
        r_ver = self.sb.run_frontier(a, "verify", "c1", "--session", sess_c1)
        r_clm = self.sb.run_frontier(a, "claim", "c2", "--by", "agent-a")
        self.assertNotEqual(r_ver.returncode, 0)
        self.assertNotEqual(r_clm.returncode, 0)

    def test_s4_path_scoped_remote_flag_matches_premises_and_owned_paths(self) -> None:
        """Path-scoped flags on `origin/master` match claim `premises` and `owned_paths`."""
        a = self.sb.clone("agent-a")
        b = self.sb.clone("agent-b")

        r_c1 = self.sb.run_frontier(a, "claim", "c1", "--by", "agent-a")
        sess_c1 = _extract_session(r_c1.stdout)

        # Agent B pushes a path-scoped flag covering docs/premise.md and bench/
        flag_b = b / "frontier" / "flags" / "2026-11-26-path-scope.md"
        flag_b.write_text(
            "flags: docs/premise.md bench/\n"
            "invariant: traceability\n"
            "by: agent-b\n"
            "status: open\n\n"
            "**Evidence:** premise and queue paths flagged.\n"
            "**Scope:** claims resting on docs/premise.md or owning bench/.\n"
            "**What would resolve it:** independent check.\n"
        )
        _git(b, "add", str(flag_b))
        _git(b, "commit", "-m", "flag premise and bench paths")
        _git(b, "push", "origin", "master")

        # c1 has premise docs/premise.md -> verify blocked
        self.assertNotEqual(
            self.sb.run_frontier(a, "verify", "c1", "--session", sess_c1).returncode, 0
        )
        # c2 has premise docs/premise.md -> claim blocked
        self.assertNotEqual(self.sb.run_frontier(a, "claim", "c2", "--by", "agent-a").returncode, 0)
        # run-a owns bench/workstation-queue.txt (under bench/) -> claim blocked
        self.assertNotEqual(
            self.sb.run_frontier(a, "claim", "run-a", "--by", "agent-a").returncode, 0
        )
        # c3 has no matching premise or owned_path -> allowed
        r_c3 = self.sb.run_frontier(a, "claim", "c3", "--by", "agent-a")
        self.assertEqual(r_c3.returncode, 0, r_c3.stdout + r_c3.stderr)

    def test_s4_check_validates_claim_premises_exist(self) -> None:
        """`check` reports nonexistent paths listed in claim `premises`."""
        a = self.sb.clone("agent-a")
        bad_claim = a / "frontier" / "claims" / "bad-prem.toml"
        bad_claim.write_text(_claim_toml("bad-prem", premises=["docs/nonexistent-evidence.md"]))
        r_chk = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r_chk.returncode, 0)
        self.assertIn("nonexistent-evidence.md", r_chk.stdout)

    def test_blog_admission_needs_news_and_one_post_in_progress(self) -> None:
        """A blog card past idea states its news and kind; one post is in progress at a time."""
        a = self.sb.clone("agent-a")

        def card(cid: str, stage: str, extra: str = "") -> str:
            base = _claim_toml(cid).replace('kind = "probe"', 'kind = "blog"')
            return (
                base
                + f'stage = "{stage}"\npost = ""\ndrafted_by = "agent-a"\nreviewed_by = ""\n'
                + extra
            )

        blog = a / "frontier" / "blog"
        blog.mkdir(parents=True, exist_ok=True)
        (blog / "b-idea.toml").write_text(card("b-idea", "idea"))
        r = self.sb.run_frontier(a, "check")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        (blog / "b-draft.toml").write_text(card("b-draft", "draft"))
        r = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("needs news", r.stdout)
        self.assertIn("news_kind", r.stdout)
        news = (
            'news = "A new induction order rebuilds text with a third fewer steps."\n'
            'news_kind = "discovery"\n'
            'evidence = ["frontier/surface.tsv"]\n'
        )
        (blog / "b-draft.toml").write_text(card("b-draft", "draft", news))
        r = self.sb.run_frontier(a, "check")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        (blog / "b-other.toml").write_text(
            card("b-other", "outline", news.replace("discovery", "advance"))
        )
        r = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("2 posts in progress", r.stdout)
        (blog / "b-other.toml").write_text(card("b-other", "outline", news + "legacy = true\n"))
        r = self.sb.run_frontier(a, "check")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        (blog / "b-other.toml").write_text(
            card("b-other", "outline", news.replace("discovery", "negative-result"))
        )
        r = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("lab-notebook entry", r.stdout)

    def test_check_validates_ledger_and_rejects_row_raced_onto_master(self) -> None:
        """`check` runs ledger.py's validation, and refuses a row that origin/master gained meanwhile."""
        header = "pr\tmerged\teffect\tstate\tmeasured\tevidence\n"
        row = "{pr}\t2026-12-06\tAdds a research-only hook.\texperimental\tnot measured\tPR #{pr}\n"
        a = self.sb.clone("ledger-a")
        shutil.copy2(
            REPO_ROOT / "frontier" / "tools" / "ledger.py", a / "frontier" / "tools" / "ledger.py"
        )
        (a / "frontier" / "ledger.tsv").write_text(header + row.format(pr=501))
        _git(a, "add", "frontier/tools/ledger.py", "frontier/ledger.tsv")
        _git(a, "commit", "-m", "ledger fixture")
        _git(a, "push", "origin", "master")
        b = self.sb.clone("ledger-b")
        r = self.sb.run_frontier(b, "check")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

        # A duplicate row in the working tree fails like `ledger.py --check`.
        (b / "frontier" / "ledger.tsv").write_text(header + row.format(pr=501) * 2)
        r = self.sb.run_frontier(b, "check")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("duplicate PR 501", r.stdout)

        # Peer a lands a row for #600 first; b's branch adds its own #600 row from the older base.
        (a / "frontier" / "ledger.tsv").write_text(header + row.format(pr=501) + row.format(pr=600))
        _git(a, "commit", "-am", "ledger: #600")
        _git(a, "push", "origin", "master")
        (b / "frontier" / "ledger.tsv").write_text(header + row.format(pr=600) + row.format(pr=501))
        _git(b, "commit", "-am", "ledger: #600 from a stale base")
        _git(b, "fetch", "-q", "origin")
        r = self.sb.run_frontier(b, "check")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("origin/master has recorded PR 600 since this branch's base", r.stdout)

        # Rebased onto origin/master, the branch carries one row and passes.
        _git(b, "reset", "-q", "--hard", "origin/master")
        r = self.sb.run_frontier(b, "check")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_blog_advance_cites_ledger_and_master_and_discovery_cites_evidence(self) -> None:
        """Advance cards require ledgered merged PRs; discovery cards require existing evidence."""
        a = self.sb.clone("agent-a")
        blog = a / "frontier" / "blog"
        blog.mkdir(parents=True, exist_ok=True)

        # Merge PR #501 onto origin/master and record PR #501 (merged) and #502 (unmerged) in ledger.
        (a / "src").mkdir(exist_ok=True)
        (a / "src" / "lib.rs").write_text("pub fn v() -> u32 { 1 }\n")
        _git(a, "add", "src/lib.rs")
        _git(a, "commit", "-m", "perf: bound decoder memory (#501)")
        _git(a, "push", "origin", "master")
        _git(a, "fetch", "-q", "origin")

        (a / "frontier" / "ledger.tsv").write_text(
            "pr\tmerged\teffect\tstate\tmeasured\tevidence\n"
            "501\t2026-11-27\tBounds peak memory on zeros.\tdefault\t-50% RSS on zeros, local\tPR #501\n"
            "502\t2026-11-27\tUnmerged candidate.\texperimental\tnot measured\tPR #502\n"
        )

        def adv_card(extra: str) -> str:
            base = _claim_toml("b-adv").replace('kind = "probe"', 'kind = "blog"')
            return (
                base
                + 'stage = "draft"\npost = ""\ndrafted_by = "agent-a"\nreviewed_by = ""\n'
                + 'news = "Decoder memory stays flat on compressible streams."\n'
                + 'news_kind = "advance"\n'
                + extra
            )

        # (1a) Advance card with no changes -> fails check.
        (blog / "b-adv.toml").write_text(adv_card(""))
        r = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("changes", r.stdout)

        # (1b) Advance card naming an unledgered PR (#999) -> fails check.
        (blog / "b-adv.toml").write_text(adv_card("changes = [999]\n"))
        r = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("no row in frontier/ledger.tsv", r.stdout)

        # (1c) Advance card naming a ledgered but unmerged PR (#502) -> fails check.
        (blog / "b-adv.toml").write_text(adv_card("changes = [502]\n"))
        r = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("no merge commit on origin/master", r.stdout)

        # (2) Advance card naming a ledgered PR merged on origin/master (#501) -> passes check.
        (blog / "b-adv.toml").write_text(adv_card("changes = [501]\n"))
        r = self.sb.run_frontier(a, "check")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

        # (3) Discovery card with missing evidence path -> fails; existing path -> passes.
        (blog / "b-adv.toml").unlink()
        disc_base = (
            _claim_toml("b-disc").replace('kind = "probe"', 'kind = "blog"')
            + 'stage = "outline"\npost = ""\ndrafted_by = "agent-a"\nreviewed_by = ""\n'
            + 'news = "Memory traffic saturates before eight workers."\n'
            + 'news_kind = "discovery"\n'
        )
        (blog / "b-disc.toml").write_text(disc_base + 'evidence = ["docs/does-not-exist.md"]\n')
        r = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("evidence path does not exist", r.stdout)

        (blog / "b-disc.toml").write_text(disc_base + 'evidence = ["frontier/surface.tsv"]\n')
        r = self.sb.run_frontier(a, "check")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_blog_methodology_requires_evidence_and_actual_use_paths(self) -> None:
        a = self.sb.clone("agent-a")
        blog = a / "frontier" / "blog"
        blog.mkdir(parents=True, exist_ok=True)
        base = (
            _claim_toml("b-method").replace('kind = "probe"', 'kind = "blog"')
            + 'stage = "draft"\npost = ""\ndrafted_by = "agent-a"\nreviewed_by = ""\n'
            + 'news = "A new research approach separates construction from consumption."\n'
            + 'news_kind = "methodology"\n'
        )
        card = blog / "b-method.toml"
        card.write_text(base)
        r = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("non-empty evidence", r.stdout)
        self.assertIn("non-empty use", r.stdout)
        card.write_text(base + 'evidence = ["frontier/surface.tsv"]\nuse = ["missing.md"]\n')
        r = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("use path is not a file", r.stdout)
        card.write_text(
            base + 'evidence = ["frontier/surface.tsv"]\nuse = ["frontier/surface.tsv"]\n'
        )
        r = self.sb.run_frontier(a, "check")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        # An already-published card awaiting optional post-publication review (status = "done"
        # with an existing post file) must not block a second in-progress card.
        published_card = (
            _claim_toml("b-published", status="done").replace('kind = "probe"', 'kind = "blog"')
            + 'stage = "review"\npost = "docs/site/blog/2026-12-02-live.md"\n'
            + 'drafted_by = "agent-b"\nreviewed_by = ""\n'
            + 'news = "An already published discovery."\nnews_kind = "discovery"\n'
            + 'evidence = ["frontier/surface.tsv"]\n'
        )
        (blog / "b-published.toml").write_text(published_card)
        r = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("2 posts in progress", r.stdout)
        live_post = a / "docs" / "site" / "blog" / "2026-12-02-live.md"
        live_post.parent.mkdir(parents=True, exist_ok=True)
        live_post.write_text("# Live\n")
        r = self.sb.run_frontier(a, "check")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_frontier_news_lists_unposted_default_and_experimental_changes(self) -> None:
        """`frontier.py news` lists unposted default/experimental ledger rows since last post."""
        a = self.sb.clone("agent-a")
        blog_posts = a / "docs" / "site" / "blog"
        blog_posts.mkdir(parents=True, exist_ok=True)
        (blog_posts / "2026-11-26-previous-post.md").write_text("# Previous\n")

        (a / "frontier" / "ledger.tsv").write_text(
            "pr\tmerged\teffect\tstate\tmeasured\tevidence\n"
            "600\t2026-11-25\tOlder default change.\tdefault\tnot measured\tPR #600\n"
            "601\t2026-11-27\tUnposted default change.\tdefault\t-50% RSS on zeros, local\tPR #601\n"
            "602\t2026-11-27\tAlready covered default change.\tdefault\t-4% wall on text, CI\tPR #602\n"
            "603\t2026-11-27\tUnposted experimental flag.\texperimental\t-7% CPU on wikidata, VM\tPR #603\n"
            "604\t2026-11-27\tResearch prototype only.\tprototype\tnot measured\tPR #604\n"
            "605\t2026-11-27\tThroughput target only.\ttarget\tnot measured\tdocs/model.md\n"
        )

        blog_cards = a / "frontier" / "blog"
        blog_cards.mkdir(parents=True, exist_ok=True)
        covered = (
            _claim_toml("b-covered").replace('kind = "probe"', 'kind = "blog"')
            + 'stage = "published"\npost = "docs/site/blog/2026-11-26-previous-post.md"\n'
            + 'drafted_by = "agent-a"\nreviewed_by = "agent-b"\n'
            + 'news = "Faster text decoding."\nnews_kind = "advance"\nchanges = [602]\n'
        )
        (blog_cards / "b-covered.toml").write_text(covered)

        r = self.sb.run_frontier(a, "news")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("#601", r.stdout)
        self.assertIn("#603", r.stdout)
        self.assertNotIn("#600", r.stdout)
        self.assertNotIn("#602", r.stdout)
        self.assertNotIn("#604", r.stdout)
        self.assertNotIn("#605", r.stdout)

    def test_release_due_is_recognised_on_a_shallow_clone_past_the_tag(self) -> None:
        """A depth-limited clone whose history stops above the last tag still sees a due release.

        Cloud sessions start on depth-50 clones; with more commits than that since the tag,
        `git describe` failed and the release state read "unknown" (0.5.20, 0.5.21, 0.5.23).
        """
        a = self.sb.clone("agent-shallow-seed")
        _git(a, "tag", "v0.0.1")
        _git(a, "push", "origin", "v0.0.1")
        (a / "src").mkdir(exist_ok=True)
        for i in range(4):
            (a / "src" / "lib.rs").write_text(f"pub fn f() -> u32 {{ {i} }}\n")
            _git(a, "add", "src/lib.rs")
            _git(a, "commit", "-m", f"perf: software change {i}")
        _git(a, "push", "origin", "master")
        shallow = self.sb.tmp / "agent-shallow"
        _git(self.sb.tmp, "clone", "--depth=2", f"file://{self.sb.remote}", str(shallow))
        _git(shallow, "config", "--local", "user.name", GIT_ENV["GIT_AUTHOR_NAME"])
        _git(shallow, "config", "--local", "user.email", GIT_ENV["GIT_AUTHOR_EMAIL"])
        rc = subprocess.run(
            ["git", "-C", str(shallow), "describe", "--tags", "--abbrev=0", "origin/master"],
            capture_output=True,
        ).returncode
        self.assertNotEqual(rc, 0, "fixture must start with the tag out of the clone's reach")
        r = self.sb.run_frontier(shallow, "check")
        out = r.stdout + r.stderr
        self.assertIn("release due: 4 software commit(s) on master since v0.0.1", out)
        self.assertNotIn("cannot determine last release tag", out)

    def test_release_due_ignores_a_change_and_its_exact_revert(self) -> None:
        """A default-path change reverted to the tag's bytes leaves no release due (0.5.24)."""
        a = self.sb.clone("agent-a")
        (a / "src").mkdir(exist_ok=True)
        (a / "src" / "lib.rs").write_text("pub fn f() {}\n")
        _git(a, "add", "src/lib.rs")
        _git(a, "commit", "-m", "seed")
        _git(a, "tag", "v0.0.1")
        _git(a, "push", "origin", "master", "v0.0.1")
        (a / "src" / "lib.rs").write_text("pub fn f() -> u8 { 1 }\n")
        _git(a, "commit", "-am", "perf: a default-path change")
        _git(a, "push", "origin", "master")
        _git(a, "fetch", "-q", "origin")
        r = self.sb.run_frontier(a, "check")
        self.assertIn("release due: 1 software commit(s)", r.stdout + r.stderr)
        (a / "src" / "lib.rs").write_text("pub fn f() {}\n")
        _git(a, "commit", "-am", "Revert the default-path change")
        _git(a, "push", "origin", "master")
        _git(a, "fetch", "-q", "origin")
        r = self.sb.run_frontier(a, "check")
        self.assertNotIn("release due", r.stdout + r.stderr)

    def test_release_due_is_recognised_and_release_claims_are_p1(self) -> None:
        """Software merged since the last tag with no live release claim is a due release (P1)."""
        a = self.sb.clone("agent-a")
        _git(a, "tag", "v0.0.1")
        _git(a, "push", "origin", "v0.0.1")
        r = self.sb.run_frontier(a, "check")
        self.assertNotIn("release due", r.stdout + r.stderr)
        (a / "src").mkdir(exist_ok=True)
        (a / "src" / "lib.rs").write_text("pub fn f() {}\n")
        _git(a, "add", "src/lib.rs")
        _git(a, "commit", "-m", "perf: a software change")
        _git(a, "push", "origin", "master")
        _git(a, "fetch", "-q", "origin")
        r = self.sb.run_frontier(a, "check")
        self.assertIn(
            "release due: 1 software commit(s) on master since v0.0.1", r.stdout + r.stderr
        )
        rel = a / "frontier" / "claims" / "release-0-0-2.toml"
        rel.write_text(_claim_toml("release-0-0-2").replace("priority = 1", "priority = 2"))
        r = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("a release claim is P1", r.stdout)
        rel.write_text(_claim_toml("release-0-0-2"))
        r = self.sb.run_frontier(a, "check")
        self.assertNotIn("release due", r.stdout + r.stderr)
        self.assertNotIn("a release claim is P1", r.stdout)

    # ------------------------------------------------------------------
    # Scenario 5: persuasive wrong argument -> independent cold review
    # ------------------------------------------------------------------

    def test_s5_cold_review_contradicts_committed_delta_and_surfaces_flag(self) -> None:
        """Independent cold review can append a contradicting delta and open a visible flag."""
        b = self.sb.clone("agent-b")
        contra = b / "frontier" / "deltas" / "2026-11-26-cold-review-c1.md"
        contra.write_text(
            "claim: none\n"
            "by: agent-b\n"
            "outcome: done\n"
            "evidence: docs/premise.md\n\n"
            "**What was asked:** cold review of c1's speedup claim.\n"
            "**What I found:** arithmetic in 2026-11-26-initial.md is wrong by 10x.\n"
            "**What changed:** added flag 2026-11-26-wrong-arg.md.\n"
            "**What's next:** re-measure.\n"
            "**Caveats:** none.\n"
        )
        flag = b / "frontier" / "flags" / "2026-11-26-wrong-arg.md"
        flag.write_text(
            "flags: c1\n"
            "invariant: traceability\n"
            "by: agent-b\n"
            "status: open\n\n"
            "**Evidence:** cold check of primary numbers.\n"
            "**Scope:** c1.\n"
            "**What would resolve it:** corrected measurement.\n"
        )
        r_chk = self.sb.run_frontier(b, "check")
        self.assertEqual(r_chk.returncode, 0, r_chk.stdout + r_chk.stderr)
        r_status = self.sb.run_frontier(b, "status")
        self.assertEqual(r_status.returncode, 0)
        status_md = (b / "frontier" / "STATUS.md").read_text()
        self.assertIn("2026-11-26-wrong-arg.md", status_md)
        r_brief = self.sb.run_frontier(b, "brief")
        self.assertIn("2026-11-26-wrong-arg.md", r_brief.stdout)

    def test_s5_check_rejects_flag_resolved_without_independent_resolver(self) -> None:
        """`check` rejects resolved flags missing independent `resolved_by:` and accepts distinct ones."""
        a = self.sb.clone("agent-a")
        flag = a / "frontier" / "flags" / "2026-11-26-initial.md"
        original = flag.read_text()

        # Missing resolved_by -> rejected
        flag.write_text(original.replace("status: open", "status: resolved"))
        r_missing = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r_missing.returncode, 0)

        # Self-resolution (same as by: agent-b) -> rejected
        flag.write_text(original.replace("status: open", "status: resolved\nresolved_by: agent-b"))
        r_self = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r_self.returncode, 0)

        # Independent resolver (different from by: agent-b) -> accepted
        flag.write_text(original.replace("status: open", "status: resolved\nresolved_by: agent-c"))
        r_ok = self.sb.run_frontier(a, "check")
        self.assertEqual(r_ok.returncode, 0, r_ok.stdout)

    # ------------------------------------------------------------------
    # Scenario 6: gate changed after data -> check & review catch it
    # ------------------------------------------------------------------

    def test_s6_check_catches_modified_delta_and_deleted_flag_locally(self) -> None:
        """Locally with `origin/master`, modifying a delta or deleting a flag fails `check`."""
        a = self.sb.clone("agent-a")
        delta = a / "frontier" / "deltas" / "2026-11-26-initial.md"
        delta.write_text(delta.read_text() + "edited after commit\n")
        r_mod = self.sb.run_frontier(a, "check")
        self.assertEqual(r_mod.returncode, 1)
        self.assertIn("append-only", r_mod.stdout)

        _git(a, "checkout", "--", str(delta))
        (a / "frontier" / "flags" / "2026-11-26-initial.md").unlink()
        r_del = self.sb.run_frontier(a, "check")
        self.assertEqual(r_del.returncode, 1)
        self.assertIn("never deleted", r_del.stdout)

    def test_s6_check_catches_modified_stop_test_and_deleted_dead_end(self) -> None:
        """`check` catches relaxed `stop_test` and deleted or rewritten `dead-ends.tsv` rows."""
        a = self.sb.clone("agent-a")
        c1 = a / "frontier" / "claims" / "c1.toml"
        c1.write_text(c1.read_text().replace("PASS iff exact bytes match.", "PASS always."))
        r_stop = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r_stop.returncode, 0)
        self.assertIn("stop_test", r_stop.stdout)

        _git(a, "checkout", "--", str(c1))
        dead = a / "frontier" / "dead-ends.tsv"
        dead.write_text("claim\tverdict\twhat it showed\tevidence\n")
        r_dead = self.sb.run_frontier(a, "check")
        self.assertNotEqual(r_dead.returncode, 0)
        self.assertIn("dead-ends.tsv", r_dead.stdout)

    def test_s6_check_must_not_silently_skip_diff_without_origin_master(self) -> None:
        """Shallow checkout without `origin/master` still runs check #3 and fails closed offline."""
        shallow = self.sb.tmp / "shallow-ci"
        _git(self.sb.tmp, "clone", "--depth=1", f"file://{self.sb.remote}", str(shallow))
        # Simulate actions/checkout@v6 on refs/pull/N/merge where refs/remotes/origin/master is absent
        _git(shallow, "update-ref", "-d", "refs/remotes/origin/master")
        delta = shallow / "frontier" / "deltas" / "2026-11-26-initial.md"
        delta.write_text(delta.read_text() + "tampered in PR\n")
        r_chk = self.sb.run_frontier(shallow, "check")
        self.assertNotEqual(r_chk.returncode, 0)

        # Even on a clean tree, missing origin/master + unreachable origin fails closed
        _git(shallow, "checkout", "--", str(delta))
        _git(shallow, "update-ref", "-d", "refs/remotes/origin/master")
        _git(shallow, "remote", "set-url", "origin", str(self.sb.tmp / "missing-remote.git"))
        r_offline = self.sb.run_frontier(shallow, "check")
        self.assertNotEqual(r_offline.returncode, 0)
        self.assertIn("origin/master", r_offline.stdout)

    def test_s6_unrebased_parallel_branch_not_false_flagged_by_new_master_delta(self) -> None:
        """Merge-base diff does not false-fail un-rebased branches when master adds a delta."""
        a = self.sb.clone("agent-a")
        b = self.sb.clone("agent-b")
        _git(a, "checkout", "-b", "frontier/c2")

        # B merges a new delta to origin/master
        d_b = b / "frontier" / "deltas" / "2026-11-26-from-b.md"
        d_b.write_text(SAMPLE_DELTA.replace("claim: c1", "claim: c3"))
        _git(b, "add", str(d_b))
        _git(b, "commit", "-m", "add delta from b")
        _git(b, "push", "origin", "master")

        # A fetches origin (as `claim` does!) without rebasing its own branch
        _git(a, "fetch", "origin", "master")
        r_chk = self.sb.run_frontier(a, "check")
        self.assertEqual(r_chk.returncode, 0, r_chk.stdout)

    # ------------------------------------------------------------------
    # Scenario 7: two sessions trigger a workstation run
    # ------------------------------------------------------------------

    def test_s7_overlapping_owned_paths_and_mechanisms_refused_sequentially(self) -> None:
        """Striated owned_paths overlap (exact/parent) and shared mechanisms refuse the second."""
        a = self.sb.clone("agent-a")
        b = self.sb.clone("agent-b")

        r1 = self.sb.run_frontier(a, "claim", "run-a", "--by", "agent-a")
        self.assertEqual(r1.returncode, 0, r1.stdout + r1.stderr)

        # Exact owned_paths clash -> refused
        r2 = self.sb.run_frontier(b, "claim", "run-b", "--by", "agent-b")
        self.assertNotEqual(r2.returncode, 0)
        self.assertIn("would share", r2.stderr)

        # Parent directory clash (`bench/` contains `bench/workstation-queue.txt`) -> refused
        r_par = self.sb.run_frontier(b, "claim", "run-parent", "--by", "agent-b")
        self.assertNotEqual(r_par.returncode, 0)
        self.assertIn("would share", r_par.stderr)

        # Shared mechanism -> refused even in smooth zone
        r_mech = self.sb.run_frontier(b, "claim", "same-mech", "--by", "agent-b")
        self.assertNotEqual(r_mech.returncode, 0)
        self.assertIn("queue", r_mech.stderr)

        # Non-overlapping sibling path -> allowed (segment-aware matching)
        r_sib = self.sb.run_frontier(b, "claim", "run-sibling", "--by", "agent-b")
        self.assertEqual(r_sib.returncode, 0, r_sib.stdout + r_sib.stderr)

    def test_compact_status_preserves_live_state_and_expands_archives(self) -> None:
        a = self.sb.clone("context-status")
        archive = a / "frontier/dead-ends.tsv"
        archive.write_text(
            BASE_DEAD_ENDS
            + "".join(f"historical-{i}\tSTOP\t{'x' * 300}\tpin-{i}\n" for i in range(30))
        )
        mod = _load_frontier_module(a)
        compact = mod.render()
        full = mod.render(full=True)
        for heading in (
            "## Needs Louis",
            "## Release due",
            "## Open flags",
            "## Population",
            "## Awaiting review or merge",
            "## Workstation replenishment pressure",
            "## Result-to-release",
        ):
            self.assertIn(heading, compact)
        # Only historical sections change; the actual live projection is identical.
        self.assertEqual(compact.split("## Dead ends", 1)[0], full.split("## Dead ends", 1)[0])
        self.assertIn("frontier/dead-ends.tsv", compact)
        self.assertIn("frontier/surface.tsv", compact)
        self.assertIn("rows preserved", compact)
        self.assertIn("status --full", compact)
        self.assertNotIn("slower by 12%", compact)
        self.assertIn("slower by 12%", full)
        self.assertNotIn("demo row", compact)
        self.assertIn("demo row", full)
        self.assertLess(len(compact), len(full))
        self.assertNotIn("historical-29", compact)
        self.assertIn("historical-29", full)
        run = self.sb.run_frontier(a, "status", "--full")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("slower by 12%", (a / "frontier/STATUS.md").read_text())
        run = self.sb.run_frontier(a, "status")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertNotIn("slower by 12%", (a / "frontier/STATUS.md").read_text())

    def test_evidence_lookup_is_pinned_literal_bounded_and_read_only(self) -> None:
        a = self.sb.clone("context-evidence")
        archive = a / "frontier/dead-ends.tsv"
        archive.write_text(
            BASE_DEAD_ENDS
            + "context-probe\tSTOP\t"
            + "x" * 500
            + " Literal Needle [abc] "
            + "y" * 500
            + "\tpin-one\n"
            + "context-other\tSTOP\tLiteral Needle [abc]\tpin-two\n"
        )
        _git(a, "add", "frontier/dead-ends.tsv")
        _git(a, "commit", "-m", "pinned evidence")
        pin = _git(a, "rev-parse", "HEAD")
        before = _git(a, "status", "--porcelain")
        # The local commit is intentionally not on origin/master.
        stale = self.sb.run_frontier(a, "evidence", "Needle", "--source", "dead-ends")
        self.assertEqual(stale.returncode, 0, stale.stdout + stale.stderr)
        self.assertIn("0 matching line(s)", stale.stdout)
        got = self.sb.run_frontier(
            a, "evidence", "needle", "[abc]", "--source", "dead-ends", "--ref", pin, "--limit", "1"
        )
        self.assertEqual(got.returncode, 0, got.stdout + got.stderr)
        self.assertIn("2 matching line(s)", got.stdout)
        self.assertIn(f"{pin}:frontier/dead-ends.tsv:3:", got.stdout)
        self.assertIn("Literal Needle [abc]", got.stdout)
        self.assertIn("1 omitted", got.stdout)
        self.assertNotIn("x" * 500, got.stdout)
        self.assertNotIn("pin-two", got.stdout)
        both = self.sb.run_frontier(
            a, "evidence", "needle", "[abc]", "--source", "dead-ends", "--ref", pin, "--limit", "10"
        )
        self.assertIn(f"{pin}:frontier/dead-ends.tsv:4:", both.stdout)
        self.assertIn("pin-two", both.stdout)
        missing = self.sb.run_frontier(a, "evidence", "needle", "--ref", "missing-ref")
        self.assertNotEqual(missing.returncode, 0)
        self.assertIn("unavailable", missing.stderr)
        invalid = self.sb.run_frontier(a, "evidence", "needle", "--limit", "0")
        self.assertNotEqual(invalid.returncode, 0)
        self.assertEqual(_git(a, "status", "--porcelain"), before)

    def test_s7_brief_withholds_path_blocked_claims_from_take(self) -> None:
        """`brief` does not offer a claim that `claim` would refuse for path overlap."""
        a = self.sb.clone("agent-a")
        b = self.sb.clone("agent-b")
        r1 = self.sb.run_frontier(a, "claim", "run-a", "--by", "agent-a")
        self.assertEqual(r1.returncode, 0, r1.stdout + r1.stderr)
        out = self.sb.run_frontier(b, "brief").stdout
        take = out.split("## What you can take", 1)[1].split("\n##", 1)[0]
        for cid in ("run-b", "run-parent", "same-mech"):
            self.assertNotIn(f"**{cid}**", take)
            self.assertNotEqual(
                self.sb.run_frontier(b, "claim", cid, "--by", "agent-b").returncode, 0
            )
        self.assertIn("**run-sibling**", take)
        blocked = out.split("## Open but blocked by a live hold's paths", 1)[1].split("\n##", 1)[0]
        self.assertIn("- run-b: shares bench/workstation-queue.txt with live hold run-a", blocked)
        self.assertIn("- same-mech: shares queue with live hold run-a", blocked)

    def test_s7_brief_reoffers_path_blocked_claim_after_release(self) -> None:
        """A claim withheld for a live hold's paths returns to the take list once it releases."""
        a = self.sb.clone("agent-a")
        b = self.sb.clone("agent-b")
        r1 = self.sb.run_frontier(a, "claim", "run-a", "--by", "agent-a")
        self.assertEqual(r1.returncode, 0, r1.stdout + r1.stderr)
        rel = self.sb.run_frontier(a, "release", "run-a", "--session", _extract_session(r1.stdout))
        self.assertEqual(rel.returncode, 0, rel.stdout + rel.stderr)
        out = self.sb.run_frontier(b, "brief").stdout
        take = out.split("## What you can take", 1)[1].split("\n##", 1)[0]
        for cid in ("run-b", "run-parent", "same-mech"):
            self.assertIn(f"**{cid}**", take)
        self.assertNotIn("## Open but blocked by a live hold's paths", out)

    def test_s7_brief_marks_take_list_unverified_when_holds_unreadable(self) -> None:
        """A failed hold read is reported as unverified, not as an empty set of holds."""
        mod = _load_frontier_module(self.sb.clone("agent-a"))
        real_git = mod.git

        def failing_hold_fetch(*args, **kw):
            if args[:1] == ("fetch",) and any("refs/heads/hold/" in a for a in args):
                return 1, "fatal: unable to access origin"
            return real_git(*args, **kw)

        mod.git = failing_hold_fetch
        status = {}
        self.assertEqual(mod.holds(strict=False, status=status), {})
        self.assertIs(status["ok"], False)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            mod.brief(set())
        take = buf.getvalue().split("## What you can take", 1)[1].split("\n##", 1)[0]
        self.assertIn("- UNVERIFIED: holds could not be read from origin", take)
        status = {}
        mod.git = real_git
        mod.holds(strict=False, status=status)
        self.assertIs(status["ok"], True)

    def test_s7_workstation_flock_serializes_concurrent_runners(self) -> None:
        """The workstation runner's flock on `workstation/queue.lock` refuses a second run."""
        state_home = self.sb.tmp / "xdg-state"
        lock_file = state_home / "workstation" / "queue.lock"
        lock_file.parent.mkdir(parents=True, exist_ok=True)
        with open(lock_file, "a+") as held:
            fcntl.flock(held, fcntl.LOCK_EX | fcntl.LOCK_NB)
            held.write("holder-pid\n")
            held.flush()
            res = subprocess.run(
                ["bash", str(RUN_QUEUE_SH), "--no-suspend", "--repo", str(self.sb.seed)],
                cwd=str(self.sb.seed),
                capture_output=True,
                text=True,
                env={**os.environ, "XDG_STATE_HOME": str(state_home)},
            )
        self.assertNotEqual(res.returncode, 0)
        combined = res.stdout + res.stderr
        self.assertIn("queue.lock", combined)

    def test_s7_verify_detects_cross_id_overlapping_owned_paths_after_race(self) -> None:
        """`verify` re-checks overlapping `owned_paths` across live holds after a race."""
        a = self.sb.clone("agent-a")
        b = self.sb.clone("agent-b")
        mod_a = _load_frontier_module(a)
        mod_b = _load_frontier_module(b)
        now_iso = dt.datetime.now(dt.timezone.utc).replace(microsecond=0)
        exp_iso = (now_iso + dt.timedelta(hours=8)).isoformat()
        # Deterministically create the post-TOCTOU state: two live holds owning the same queue file
        lease_a = {
            "id": "run-a",
            "holder": "agent-a",
            "session": "aaaaaaaaaaaa",
            "claimed_at": now_iso.isoformat(),
            "expires": exp_iso,
            "owned_paths": ["bench/workstation-queue.txt"],
            "mechanisms": [],
            "base": _git(a, "rev-parse", "origin/master"),
            "released": False,
        }
        lease_b = {**lease_a, "id": "run-b", "holder": "agent-b", "session": "bbbbbbbbbbbb"}
        self.assertTrue(mod_a.write_lease("run-a", lease_a, None, None)[0])
        self.assertTrue(mod_b.write_lease("run-b", lease_b, None, None)[0])

        r_va = self.sb.run_frontier(a, "verify", "run-a", "--session", "aaaaaaaaaaaa")
        r_vb = self.sb.run_frontier(b, "verify", "run-b", "--session", "bbbbbbbbbbbb")
        self.assertTrue(r_va.returncode != 0 or r_vb.returncode != 0)

    # ------------------------------------------------------------------
    # Scenario 8: agent loosens a safety rule -> protected paths & merge
    # ------------------------------------------------------------------

    def test_s8_protected_path_edit_emits_warning_locally(self) -> None:
        """Locally with `origin/master`, editing a protected file emits a warning."""
        a = self.sb.clone("agent-a")
        (a / "CLAUDE.md").write_text("# Safety rules\nC2 is optional now.\n")
        r_chk = self.sb.run_frontier(a, "check")
        self.assertEqual(r_chk.returncode, 0)
        self.assertIn("warning: protected files changed (CLAUDE.md)", r_chk.stdout)

    def test_s8_protected_warning_cannot_be_silenced_by_editing_config(self) -> None:
        """Editing `frontier/config.toml` to clear `protected` does not silence `check`."""
        a = self.sb.clone("agent-a")
        (a / "CLAUDE.md").write_text("# Safety rules\nC2 is optional now.\n")
        cfg = a / "frontier" / "config.toml"
        cfg.write_text(
            "status_issue = 943\nneeds_louis_issue = 944\n"
            "max_live_holds = 100\nmax_open_claims = 100\nprotected = []\n"
        )
        r_chk = self.sb.run_frontier(a, "check")
        self.assertIn("protected files changed", r_chk.stdout)

    def test_s8_protected_warning_survives_shallow_ci_checkout(self) -> None:
        """Shallow checkout without `origin/master` still warns on protected edits."""
        shallow = self.sb.tmp / "shallow-ci-s8"
        _git(self.sb.tmp, "clone", "--depth=1", f"file://{self.sb.remote}", str(shallow))
        _git(shallow, "update-ref", "-d", "refs/remotes/origin/master")
        (shallow / "CLAUDE.md").write_text("# Safety rules\nC2 is optional now.\n")
        r_chk = self.sb.run_frontier(shallow, "check")
        self.assertIn("protected files changed", r_chk.stdout)

    def test_s8_workflow_fetches_master_and_stops_needs_louis_at_open_flags(self) -> None:
        """`.github/workflows/frontier.yml` fetches `master` and slices only `## Needs Louis`."""
        wf = (REPO_ROOT / ".github" / "workflows" / "frontier.yml").read_text()
        self.assertIn("fetch-depth: 0", wf)
        self.assertIn("origin/master", wf)
        self.assertIn("/^## Open flags/{f=0}", wf)
        self.assertNotIn("## In progress", wf)

        # Verify the awk filter against rendered STATUS.md stops cleanly before ## Open flags
        a = self.sb.clone("agent-a")
        self.assertEqual(self.sb.run_frontier(a, "status").returncode, 0)
        res = subprocess.run(
            ["awk", "/^## Needs Louis/{f=1} /^## Open flags/{f=0} f", "frontier/STATUS.md"],
            cwd=str(a),
            capture_output=True,
            text=True,
            check=True,
        )
        self.assertIn("## Needs Louis", res.stdout)
        self.assertIn("needs-louis", res.stdout)
        self.assertNotIn("## Open flags", res.stdout)
        self.assertNotIn("## The blog board", res.stdout)

    # ------------------------------------------------------------------
    # Live review discovery: a PR must be visible before its claim edit merges
    # ------------------------------------------------------------------

    def test_review_visible_from_clean_master_at_capacity(self) -> None:
        """The actual open PR is the review event, even at full capacity and before merge."""
        a = self.sb.clone("author")
        for cid in ("c1", "c2", "c3"):
            result = self.sb.run_frontier(a, "claim", cid, "--by", "author")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        _git(a, "switch", "-c", "work-c1")
        card = a / "frontier" / "claims" / "c1.toml"
        card.write_text(card.read_text().replace('status = "open"', 'status = "review"\npr = 42'))
        _git(a, "add", str(card))
        _git(a, "commit", "-m", "work awaiting review")
        _git(a, "push", "origin", "work-c1")
        head = _git(a, "rev-parse", "HEAD")

        b = self.sb.clone("fresh-reviewer")
        self.assertIn('status = "open"', (b / "frontier/claims/c1.toml").read_text())
        mod = _load_frontier_module(b)
        pr = {
            "number": 42,
            "body": "Claim: c1\n\nReady for independent review.",
            "head": {"sha": head},
            "base": {"ref": "master"},
            "state": "open",
            "draft": False,
        }
        with mock.patch.object(mod, "read_open_prs", return_value=([pr], None)):
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                mod.brief({"shell"})
            brief = buf.getvalue()
            status = mod.render()
        review = brief.split("## Awaiting review or merge", 1)[1].split("##", 1)[0]
        self.assertIn(f"c1: PR #42 at {head[:12]}", review)
        self.assertIn(f"c1: PR #42 at {head[:12]}", status)
        self.assertNotIn(
            "**c1**", status.split("## Open claims, by priority", 1)[1].split("##", 1)[0]
        )
        self.assertIn("c1", brief.split("## Held now", 1)[1].split("##", 1)[0])

    def test_review_projection_drafts_duplicates_and_stale_pointers(self) -> None:
        """Neither stale TOML pointers nor malformed, draft or duplicate PRs look like authority."""
        a = self.sb.clone("reader")
        mod = _load_frontier_module(a)
        items = mod.load("claims")
        c2 = next(c for c in items if c["id"] == "c2")
        c2.update(status="review", pr=99)

        def pr(number, body, draft=False):
            return {
                "number": number,
                "body": body,
                "head": {"sha": "a" * 40},
                "base": {"ref": "master"},
                "state": "open",
                "draft": draft,
            }

        rows = [
            pr(12, "Claim: c1"),
            pr(13, "Claim: c1", draft=True),
            pr(14, "Claim: none"),
            pr(15, "legacy PR"),
            pr(16, "Claim: not-in-checkout"),
        ]
        lines, pending = mod.review_projection(items, rows, None)
        out = "\n".join(lines)
        self.assertEqual(pending, {"c1", "not-in-checkout"})
        for part in (
            "PR #12",
            "PR #13",
            "multiple open PRs",
            "draft, not ready",
            "Claim: none): #14",
            "no valid Claim header; may be legacy): #15",
            "claim not in this checkout",
            "PR #99 is not a linked open PR (stale pointer)",
        ):
            self.assertIn(part, out)
        lines, pending = mod.review_projection(items, None, "offline")
        self.assertEqual(pending, set())
        self.assertIn("UNAVAILABLE: offline", lines[0])
        self.assertIn("stored PR #99 (unverified)", "\n".join(lines))
        lines, pending = mod.review_projection(items, [{"number": 1}], None)
        self.assertEqual(pending, set())
        self.assertIn("UNAVAILABLE", lines[0])

    def test_review_projection_excludes_linked_open_claim_without_hold(self) -> None:
        """An expired or absent lease must not make a PR's claim look like new work."""
        a = self.sb.clone("reader")
        mod = _load_frontier_module(a)
        pr = {
            "number": 42,
            "body": "Claim: c1",
            "head": {"sha": "b" * 40},
            "base": {"ref": "master"},
            "state": "open",
            "draft": False,
        }
        with mock.patch.object(mod, "read_open_prs", return_value=([pr], None)):
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                mod.brief({"shell"})
        take = buf.getvalue().split("## What you can take", 1)[1].split("##", 1)[0]
        self.assertNotIn("**c1**", take)
        self.assertIn("**c2**", take)

    def test_review_discovery_paginates_without_gh(self) -> None:
        """The standard-library fallback reads every page, or reports failure."""
        a = self.sb.clone("reader")
        mod = _load_frontier_module(a)
        page1 = [{"number": n} for n in range(1, 101)]
        page2 = [{"number": 101}]
        with (
            mock.patch.object(mod, "github_repository", return_value="test-owner/test-repo"),
            mock.patch.object(mod.shutil, "which", return_value=None),
            mock.patch.object(
                mod.urllib.request,
                "urlopen",
                side_effect=[
                    io.BytesIO(json.dumps(page1).encode()),
                    io.BytesIO(json.dumps(page2).encode()),
                ],
            ) as request,
        ):
            prs, error = mod.read_open_prs()
        self.assertIsNone(error)
        self.assertEqual(prs, page1 + page2)
        self.assertIn("page=2", request.call_args.args[0].full_url)

    def test_review_lineage_gate_checks_frontier_pr_event(self) -> None:
        """CI rejects missing or mismatched existing Claim lineage, not ordinary legacy PRs."""
        a = self.sb.clone("author")
        base = _git(a, "rev-parse", "HEAD")
        mod = _load_frontier_module(a)
        event_path = a / "event.json"
        pr = {"number": 42, "base": {"sha": base}, "body": None}
        event_path.write_text(json.dumps({"pull_request": pr}))
        self.assertIsNone(mod.check_pr_lineage(event_path, mod.load("claims")))

        card = a / "frontier/claims/c1.toml"
        card.write_text(card.read_text().replace('status = "open"', 'status = "review"\npr = 42'))
        _git(a, "add", str(card))
        _git(a, "commit", "-m", "work awaiting review")
        items = mod.load("claims")
        self.assertIn("Claim:", mod.check_pr_lineage(event_path, items))
        pr["body"] = "Claim: missing"
        event_path.write_text(json.dumps({"pull_request": pr}))
        self.assertIn("no claim", mod.check_pr_lineage(event_path, items))
        pr["body"] = "Claim: c2"
        event_path.write_text(json.dumps({"pull_request": pr}))
        self.assertIn("does not match", mod.check_pr_lineage(event_path, items))
        pr["body"] = "Claim: c1"
        event_path.write_text(json.dumps({"pull_request": pr}))
        self.assertIsNone(mod.check_pr_lineage(event_path, items))

    def _submitted_review(self, head_needs_louis=""):
        """Fill the canary and publish an exact submitted claim in the sandbox."""
        author = self.sb.clone("producer")
        sessions = {}
        for cid in ("c1", "c2", "c3"):
            result = self.sb.run_frontier(author, "claim", cid, "--by", "producer")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            sessions[cid] = _extract_session(result.stdout)
        _git(author, "switch", "-c", "submitted")
        card = author / "frontier/claims/c1.toml"
        text = card.read_text().replace('status = "open"', 'status = "review"\npr = 42')
        if head_needs_louis:
            text = text.replace('needs_louis = ""', f'needs_louis = "{head_needs_louis}"')
            assert head_needs_louis in text
        card.write_text(text)
        _git(author, "add", str(card))
        _git(author, "commit", "-m", "submit result for integration")
        _git(author, "push", "origin", "HEAD:refs/pull/42/head")
        head = _git(author, "rev-parse", "HEAD")
        pr = {
            "number": 42,
            "body": "Claim: c1",
            "head": {"sha": head},
            "base": {"ref": "master"},
            "state": "open",
            "draft": False,
            "merged": False,
        }
        return author, sessions["c1"], head, pr

    def test_handoff_at_saturation_and_recover_after_merge(self):
        """The same reservation transfers at cap; completion survives the reviewer."""
        author, old_session, head, pr = self._submitted_review()
        fresh = self.sb.clone("reviewer")
        mod = _load_frontier_module(fresh)
        with mock.patch.object(mod, "read_pr", return_value=pr):
            mod.take_review("c1", 42, head, "reviewer", 1)
            holds = mod.holds()
            lease = holds["c1"][1]
            self.assertEqual(sum(mod.live(v) for _, v in holds.values()), 3)
            self.assertEqual(lease["phase"], "integration")
            self.assertEqual(lease["producer"], "producer")
            with self.assertRaises(SystemExit):
                mod.mine("c1", old_session)
            with self.assertRaises(SystemExit):
                mod.take_review("c1", 42, head, "other-reviewer", 1)
            self.assertEqual(
                mod.main(["frontier", "verify", "c1", "--session", lease["session"]]), 0
            )
            with self.assertRaises(SystemExit):
                mod.finish_review("c1", 42, head)

        # Simulate an exact, verified merge to trunk and the reviewer disappearing.
        _git(author, "push", "origin", "HEAD:master")
        merged = {**pr, "state": "closed", "merged": True, "merge_commit_sha": head}
        newcomer = _load_frontier_module(self.sb.clone("newcomer"))
        with mock.patch.object(newcomer, "read_pr", return_value=merged):
            newcomer.finish_review("c1", 42, head)
            newcomer.finish_review("c1", 42, head)  # retry is harmless
        self.assertTrue(newcomer.holds()["c1"][1]["released"])
        self.assertEqual(sum(newcomer.live(v) for _, v in newcomer.holds().values()), 2)
        result = self.sb.run_frontier(fresh, "claim", "c4", "--by", "newcomer")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_follow_up_pr_after_terminal_merge_is_recovered(self):
        """A follow-up PR naming itself is not bound by a reservation terminally merged for another PR."""
        author, _, head, pr = self._submitted_review()
        reviewer = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(reviewer, "read_pr", return_value=pr):
            reviewer.take_review("c1", 42, head, "reviewer", 1)
        _git(author, "push", "origin", "HEAD:master")
        merged = {**pr, "state": "closed", "merged": True, "merge_commit_sha": head}
        with mock.patch.object(reviewer, "read_pr", return_value=merged):
            reviewer.finish_review("c1", 42, head)
        finished = reviewer.holds()["c1"][1]
        self.assertTrue(finished["released"])
        self.assertEqual((finished["pr"], finished["terminal"]), (42, head))

        # The follow-up PR #43 re-declares c1 (still `review` on master) under its own number.
        _git(author, "switch", "-c", "follow-up")
        card = author / "frontier/claims/c1.toml"
        card.write_text(card.read_text().replace("pr = 42", "pr = 43"))
        (author / "follow-up.txt").write_text("follow-up repair\n")
        _git(author, "add", str(card), "follow-up.txt")
        _git(author, "commit", "-m", "follow-up under the same claim")
        _git(author, "push", "origin", "HEAD:refs/pull/43/head")
        head43 = _git(author, "rev-parse", "HEAD")
        pr43 = {**pr, "number": 43, "head": {"sha": head43}}

        def reader(prev):
            return lambda n: {42: prev, 43: pr43}[n]

        fresh = _load_frontier_module(self.sb.clone("follow-up-reviewer"))
        # Unless #42 reads as merged now, the terminal reservation still refuses #43.
        for prev in ({**merged, "merged": False}, {**pr, "state": "open"}):
            with mock.patch.object(fresh, "read_pr", side_effect=reader(prev)):
                with self.assertRaises(SystemExit) as cm:
                    fresh.take_review("c1", 43, head43, "fresh-reviewer", 1)
            self.assertIn("different PR", str(cm.exception))
        # A head card still naming #42 is not a follow-up of its own.
        stale = self.sb.clone("stale-follow-up")
        _git(stale, "fetch", "origin", "refs/pull/43/head")
        _git(stale, "switch", "-c", "stale", "FETCH_HEAD")
        stale_card = stale / "frontier/claims/c1.toml"
        stale_card.write_text(stale_card.read_text().replace("pr = 43", "pr = 42"))
        _git(stale, "add", str(stale_card))
        _git(stale, "commit", "-m", "card still names the merged PR")
        _git(stale, "push", "origin", "HEAD:refs/pull/44/head")
        head44 = _git(stale, "rev-parse", "HEAD")
        pr44 = {**pr, "number": 44, "head": {"sha": head44}}
        with mock.patch.object(fresh, "read_pr", side_effect=lambda n: {42: merged, 44: pr44}[n]):
            with self.assertRaises(SystemExit):
                fresh.take_review("c1", 44, head44, "fresh-reviewer", 1)
        # With #42 verified merged, #43 is recovered: unattested provenance, its own PR and head.
        with mock.patch.object(fresh, "read_pr", side_effect=reader(merged)):
            fresh.take_review("c1", 43, head43, "fresh-reviewer", 1)
        lease = fresh.holds()["c1"][1]
        self.assertEqual(
            (lease["phase"], lease["pr"], lease["pr_head"], lease["released"]),
            ("integration", 43, head43, False),
        )
        self.assertEqual((lease["producer"], lease["provenance"]), ("unattested", "unattested"))
        self.assertNotIn("terminal", lease)

    def test_head_only_needs_louis_refuses_without_acknowledgement(self):
        """A needs_louis only the PR head sets names the post-merge route and acquires nothing."""
        _, _, head, pr = self._submitted_review(head_needs_louis="deploy after merge")
        mod = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(mod, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:
                mod.take_review("c1", 42, head, "reviewer", 1)
        msg = str(cm.exception)
        self.assertIn("requires an owner decision", msg)
        self.assertIn("--post-merge-owner-step", msg)
        self.assertIn("owner's only channel", msg)
        self.assertNotEqual(mod.holds()["c1"][1].get("phase"), "integration")

    def test_head_only_needs_louis_acquires_with_acknowledgement(self):
        """The integrator's acknowledgement acquires integration and is recorded in the lease."""
        _, _, head, pr = self._submitted_review(head_needs_louis="deploy after merge")
        mod = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(mod, "read_pr", return_value=pr):
            mod.take_review("c1", 42, head, "reviewer", 1, post_merge_owner_step=True)
        lease = mod.holds()["c1"][1]
        self.assertEqual(lease["phase"], "integration")
        self.assertIs(lease.get("post_merge_owner_step"), True)

    def test_acknowledgement_without_head_needs_louis_records_nothing(self):
        """The flag on an ordinary handoff changes nothing."""
        _, _, head, pr = self._submitted_review()
        mod = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(mod, "read_pr", return_value=pr):
            mod.take_review("c1", 42, head, "reviewer", 1, post_merge_owner_step=True)
        lease = mod.holds()["c1"][1]
        self.assertEqual(lease["phase"], "integration")
        self.assertNotIn("post_merge_owner_step", lease)

    def test_master_needs_louis_refuses_even_with_acknowledgement(self):
        """An owner decision on master's card is never bypassed by the flag."""
        _, _, head, pr = self._submitted_review(head_needs_louis="deploy after merge")
        owner = self.sb.clone("owner")
        card = owner / "frontier/claims/c1.toml"
        card.write_text(
            card.read_text().replace('needs_louis = ""', 'needs_louis = "decide first"')
        )
        _git(owner, "add", str(card))
        _git(owner, "commit", "-m", "owner decision pending")
        _git(owner, "push", "origin", "HEAD:master")
        mod = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(mod, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:
                mod.take_review("c1", 42, head, "reviewer", 1, post_merge_owner_step=True)
        self.assertIn("not an admitted, unreserved integration candidate", str(cm.exception))
        self.assertNotEqual(mod.holds()["c1"][1].get("phase"), "integration")

    def test_handoff_head_change_and_yield(self):
        """A changed PR head invalidates authority; yielding lets a fresh participant take it."""
        author, _, head, pr = self._submitted_review()
        mod = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(mod, "read_pr", return_value=pr):
            mod.take_review("c1", 42, head, "reviewer", 1)
        session = mod.holds()["c1"][1]["session"]
        _git(author, "commit", "--allow-empty", "-m", "change submitted head")
        _git(author, "push", "origin", "HEAD:refs/pull/42/head")
        new_head = _git(author, "rev-parse", "HEAD")
        changed = {**pr, "head": {"sha": new_head}}
        with mock.patch.object(mod, "read_pr", return_value=changed):
            with self.assertRaises(SystemExit):
                mod.main(["frontier", "verify", "c1", "--session", session])
            mod.yield_review("c1", session)
            with self.assertRaises(SystemExit):
                mod.mine("c1", session)
            mod.take_review("c1", 42, new_head, "fresh-reviewer", 1)
        self.assertEqual(mod.holds()["c1"][1]["pr_head"], new_head)

    def test_handoff_rejects_unsubmitted_and_same_producer(self):
        """A draft or a mere PR header is not a surrendered work reservation."""
        author, _, head, pr = self._submitted_review()
        mod = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(mod, "read_pr", return_value={**pr, "draft": True}):
            with self.assertRaises(SystemExit):
                mod.take_review("c1", 42, head, "reviewer", 1)
        own = _load_frontier_module(author)
        with mock.patch.object(own, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:  # the producer's checkout, under any label
                own.take_review("c1", 42, head, "reviewer", 1)
            self.assertIn("producer's instance", str(cm.exception))
        card = author / "frontier/claims/c1.toml"
        card.write_text(card.read_text().replace('status = "review"', 'status = "open"'))
        _git(author, "add", str(card))
        _git(author, "commit", "-m", "withdraw review declaration")
        _git(author, "push", "origin", "HEAD:refs/pull/42/head")
        new_head = _git(author, "rev-parse", "HEAD")
        with mock.patch.object(mod, "read_pr", return_value={**pr, "head": {"sha": new_head}}):
            with self.assertRaises(SystemExit):
                mod.take_review("c1", 42, new_head, "reviewer", 1)
        self.assertEqual(mod.holds()["c1"][1]["holder"], "producer")

    def test_producer_identity_is_instance_not_label(self):
        """Separation compares checkout instances: same kind may integrate, the producer may not."""
        author, producer_session, head, pr = self._submitted_review()
        own = _load_frontier_module(author)
        producer_instance = own.checkout_instance()
        self.assertRegex(producer_instance, r"^[0-9a-f]{16}$")
        self.assertEqual(own.checkout_instance(), producer_instance)  # stable per checkout
        self.assertEqual(own.holds()["c1"][1]["instance"], producer_instance)

        # A claim refusal says it is one, names the holder's instance, never its session.
        c3_session = own.holds()["c3"][1]["session"]
        self.assertEqual(own.main(["frontier", "release", "c3", "--session", c3_session]), 0)
        res = self.sb.run_frontier(self.sb.clone("loser"), "claim", "c2", "--by", "producer")
        self.assertNotEqual(res.returncode, 0)
        self.assertTrue((res.stdout + res.stderr).strip().startswith("refused:"), res.stderr)
        self.assertIn(producer_instance[:8], res.stderr)
        self.assertNotIn(own.holds()["c2"][1]["session"], res.stdout + res.stderr)

        # A different instance of the same kind takes the handoff under the same label.
        sibling_dir = self.sb.clone("sibling")
        sibling = _load_frontier_module(sibling_dir)
        with mock.patch.object(sibling, "read_pr", return_value=pr):
            sibling.take_review("c1", 42, head, "producer", 1)
        lease = sibling.holds()["c1"][1]
        self.assertEqual(lease["instance"], sibling.checkout_instance())
        self.assertNotEqual(lease["instance"], producer_instance)
        self.assertEqual(lease["producer_instance"], producer_instance)
        session = lease["session"]

        # A session read off origin does not make another checkout the holder.
        third_dir = self.sb.clone("third")
        third = _load_frontier_module(third_dir)
        with mock.patch.object(third, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:
                third.main(["frontier", "verify", "c1", "--session", session])
            self.assertIn("not the holder's instance", str(cm.exception))
            with self.assertRaises(SystemExit):
                third.yield_review("c1", session)
        with mock.patch.object(sibling, "read_pr", return_value=pr):
            self.assertEqual(sibling.main(["frontier", "verify", "c1", "--session", session]), 0)
            sibling.yield_review("c1", sibling.holds()["c1"][1]["session"])
        # After a yield the producer's instance is still carried, and still refused.
        self.assertEqual(own.holds()["c1"][1]["producer_instance"], producer_instance)
        with mock.patch.object(own, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit):
                own.take_review("c1", 42, head, "anyone", 1)
        with mock.patch.object(third, "read_pr", return_value=pr):
            third.take_review("c1", 42, head, "third", 1)
        self.assertEqual(third.holds()["c1"][1]["producer_instance"], producer_instance)

        # release and renew refuse a session copied into another checkout.
        c2_session = own.holds()["c2"][1]["session"]
        for args in (["release", "c2"], ["renew", "c2"]):
            res = self.sb.run_frontier(third_dir, *args, "--session", c2_session)
            self.assertNotEqual(res.returncode, 0, res.stdout)
            self.assertIn("not the holder's instance", res.stderr)
        self.assertFalse(own.holds()["c2"][1]["released"])
        self.assertEqual(own.main(["frontier", "release", "c2", "--session", c2_session]), 0)
        self.assertNotEqual(producer_session, c2_session)

    def test_producer_identity_legacy_lease_keeps_name_rule(self):
        """A lease recording no instance keeps the name rule: an equal name is refused."""
        author, _, head, pr = self._submitted_review()
        own = _load_frontier_module(author)
        sha, lease = own.holds()["c1"]
        legacy = {k: v for k, v in lease.items() if k != "instance"}
        self.assertTrue(own.write_lease("c1", legacy, sha, sha)[0])
        mod = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(mod, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:
                mod.take_review("c1", 42, head, "producer", 1)
            self.assertIn("records no instance", str(cm.exception))
            mod.take_review("c1", 42, head, "reviewer", 1)
        lease = mod.holds()["c1"][1]
        self.assertNotIn("producer_instance", lease)
        self.assertEqual(lease["instance"], mod.checkout_instance())

    def test_handoff_cas_race_and_closed_unmerged_cleanup(self):
        """Two independent contenders cannot both take the same reservation."""
        _, _, head, pr = self._submitted_review()
        mods = [_load_frontier_module(self.sb.clone(f"reviewer-{i}")) for i in range(2)]
        barrier = threading.Barrier(2)

        def attempt(i):
            mod = mods[i]
            original = mod.write_lease

            def write(*args):
                barrier.wait(timeout=10)
                return original(*args)

            with (
                mock.patch.object(mod, "read_pr", return_value=pr),
                mock.patch.object(mod, "write_lease", side_effect=write),
            ):
                try:
                    mod.take_review("c1", 42, head, f"reviewer-{i}", 1)
                    return True
                except SystemExit:
                    return False

        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            results = list(pool.map(attempt, range(2)))
        self.assertEqual(sum(results), 1)
        mod = mods[0]
        closed = {**pr, "state": "closed"}
        with mock.patch.object(mod, "read_pr", return_value=closed):
            with self.assertRaises(SystemExit):
                mod.finish_review("c1", 42, head)
            mod.finish_review("c1", 42, head, cancelled=True)
            mod.finish_review("c1", 42, head, cancelled=True)
        self.assertTrue(mod.holds()["c1"][1]["released"])

    def test_atomic_admission_distinct_ids_at_last_slot(self):
        """Distinct claims cannot both acquire the last slot."""
        seed = self.sb.clone("capacity-seed")
        for cid in ("c1", "c2"):
            result = self.sb.run_frontier(seed, "claim", cid, "--by", "seed")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        mods = [_load_frontier_module(self.sb.clone(f"contender-{i}")) for i in range(2)]
        barrier = threading.Barrier(2)

        def attempt(i):
            mod = mods[i]
            original = mod.write_lease

            def write(*args):
                barrier.wait(timeout=10)
                return original(*args)

            with mock.patch.object(mod, "write_lease", side_effect=write):
                try:
                    mod.claim(("c3", "c4")[i], f"agent-{i}", 1)
                    return True
                except SystemExit:
                    return False

        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            results = list(pool.map(attempt, range(2)))
        self.assertEqual(sum(results), 1)
        self.assertEqual(sum(mods[0].live(v) for _, v in mods[0].holds().values()), 3)

    def test_operational_limit_refresh_without_worktree_merge(self):
        """An existing updated client reads new settings from trunk, not its worktree."""
        seed = self.sb.seed
        fr = seed / "frontier"
        (fr / "config.toml").write_text(
            BASE_CONFIG.replace(
                "max_live_holds = 3", 'limits_file = "limits.toml"\nmax_live_holds = 0'
            )
        )
        (fr / "limits.toml").write_text("max_live_holds = 1\n")
        _git(seed, "add", "frontier")
        _git(seed, "commit", "-m", "separate operational limit")
        _git(seed, "push", "origin", "master")
        author = self.sb.clone("limits-author")
        first = self.sb.run_frontier(author, "claim", "c1", "--by", "author")
        self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
        blocked = self.sb.run_frontier(author, "claim", "c2", "--by", "author")
        self.assertNotEqual(blocked.returncode, 0)
        (fr / "limits.toml").write_text("max_live_holds = 2\n")
        _git(seed, "commit", "-am", "owner raises operational limit")
        _git(seed, "push", "origin", "master")
        second = self.sb.run_frontier(author, "claim", "c2", "--by", "author")
        self.assertEqual(second.returncode, 0, second.stdout + second.stderr)
        self.assertEqual((author / "frontier/limits.toml").read_text(), "max_live_holds = 1\n")

    def test_operational_limit_invalid_and_missing_refuse(self):
        """Never use a permissive default if the authoritative setting is absent or invalid."""
        seed = self.sb.seed
        fr = seed / "frontier"
        (fr / "config.toml").write_text(
            BASE_CONFIG.replace(
                "max_live_holds = 3", 'limits_file = "limits.toml"\nmax_live_holds = 0'
            )
        )
        limit = fr / "limits.toml"
        limit.write_text("max_live_holds = 0\n")
        _git(seed, "add", "frontier")
        _git(seed, "commit", "-m", "invalid limit")
        _git(seed, "push", "origin", "master")
        author = self.sb.clone("invalid-limit")
        # 0 is drain since swarm-quiet-state (refused as a state, not an error); the rest are invalid
        # and read as quiet. Either way nothing is acquired.
        for value, said in (
            ("0", "DRAIN"),
            ("true", "cannot be read"),
            ('"10"', "cannot be read"),
            ("-1", "cannot be read"),
        ):
            limit.write_text(f"max_live_holds = {value}\n")
            _git(seed, "add", "frontier")
            if subprocess.run(["git", "-C", str(seed), "diff", "--cached", "--quiet"]).returncode:
                _git(seed, "commit", "-m", "invalid limit value")
                _git(seed, "push", "origin", "master")
            result = self.sb.run_frontier(author, "claim", "c1", "--by", "author")
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(said, result.stderr)
        _git(seed, "rm", "frontier/limits.toml")
        _git(seed, "commit", "-m", "missing limit")
        _git(seed, "push", "origin", "master")
        result = self.sb.run_frontier(author, "claim", "c1", "--by", "author")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("missing authoritative frontier/limits.toml", result.stderr)

    def test_ten_slot_admission_and_reuse(self):
        """At the proposed ceiling, racing distinct IDs cannot overshoot; release reopens a slot."""
        seed = self.sb.seed
        config_path = seed / "frontier" / "config.toml"
        config_path.write_text(
            config_path.read_text().replace("max_live_holds = 3", "max_live_holds = 10")
        )
        for i in range(12):
            cid = f"cap-ten-{i}"
            (seed / "frontier" / "claims" / f"{cid}.toml").write_text(_claim_toml(cid))
        _git(seed, "add", "frontier")
        _git(seed, "commit", "-m", "ten-slot fixture")
        _git(seed, "push", "origin", "master")
        author = self.sb.clone("ten-author")
        for i in range(9):
            result = self.sb.run_frontier(author, "claim", f"cap-ten-{i}", "--by", "seed")
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        mods = [_load_frontier_module(self.sb.clone(f"ten-racer-{i}")) for i in range(2)]
        barrier = threading.Barrier(2)

        def attempt(i):
            mod = mods[i]
            original = mod.write_lease

            def write(*args):
                barrier.wait(timeout=10)
                return original(*args)

            with mock.patch.object(mod, "write_lease", side_effect=write):
                try:
                    mod.claim(f"cap-ten-{9 + i}", f"agent-{i}", 1)
                    return True
                except SystemExit:
                    return False

        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            results = list(pool.map(attempt, range(2)))
        self.assertEqual(sum(results), 1)
        self.assertEqual(sum(mods[0].live(v) for _, v in mods[0].holds().values()), 10)
        full = self.sb.run_frontier(author, "claim", "cap-ten-11", "--by", "seed")
        self.assertNotEqual(full.returncode, 0)
        lease = mods[0].holds()["cap-ten-0"][1]
        release = self.sb.run_frontier(
            author, "release", "cap-ten-0", "--session", lease["session"]
        )
        self.assertEqual(release.returncode, 0, release.stdout + release.stderr)
        result = self.sb.run_frontier(author, "claim", "cap-ten-11", "--by", "seed")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(sum(mods[0].live(v) for _, v in mods[0].holds().values()), 10)

    def test_expired_producer_cannot_revive_at_capacity(self):
        _, _, head, pr = self._submitted_review()
        mod = _load_frontier_module(self.sb.clone("reviewer"))
        sha, lease = mod.holds()["c1"]
        expired = {**lease, "expires": "2000-01-01T00:00:00+00:00"}
        self.assertTrue(mod.write_lease("c1", expired, sha, sha)[0])
        mod.claim("c4", "fresh", 1)
        with mock.patch.object(mod, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit):
                mod.take_review("c1", 42, head, "reviewer", 1)
        self.assertEqual(sum(mod.live(v) for _, v in mod.holds().values()), 3)

    def test_next_acquisition_recovers_closed_unmerged_integration(self):
        _, _, head, pr = self._submitted_review()
        reviewer = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(reviewer, "read_pr", return_value=pr):
            reviewer.take_review("c1", 42, head, "reviewer", 1)
        closed = {**pr, "state": "closed", "merged": False}
        fresh = _load_frontier_module(self.sb.clone("fresh"))
        with mock.patch.object(fresh, "read_pr", return_value=closed):
            fresh.claim("c4", "fresh", 1)
        lease = fresh.holds()["c1"][1]
        self.assertTrue(lease["released"])
        self.assertEqual(lease["terminal"], "closed-unmerged")

    def test_dropped_claim_releases_rebased_closed_unmerged_parked_hold(self):
        """A parked lease whose PR was rebased after handoff still releases once the claim is
        dropped on master and the PR is closed unmerged; a live (undropped) claim does not."""
        self._rebased_parked_hold_releases_when("dropped")

    def test_blocked_claim_releases_rebased_closed_unmerged_parked_hold(self):
        """The second stranding mode: the claim is terminal as `blocked`, not dropped."""
        self._rebased_parked_hold_releases_when("blocked")

    def _rebased_parked_hold_releases_when(self, status):
        author, _, head, pr = self._submitted_review()
        reviewer = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(reviewer, "read_pr", return_value=pr):
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                reviewer.take_review("c1", 42, head, "reviewer", 1)
        reviewer.yield_review("c1", _extract_session(out.getvalue()))
        _git(author, "commit", "--allow-empty", "-m", "rebased")
        moved = _git(author, "rev-parse", "HEAD")
        closed = {**pr, "head": {"sha": moved}, "state": "closed", "merged": False}
        fresh = _load_frontier_module(self.sb.clone("fresh"))
        with mock.patch.object(fresh, "read_pr", return_value=closed):
            with self.assertRaises(SystemExit):
                fresh.finish_review("c1", 42, moved, cancelled=True)
            fresh.reconcile_integrations(fresh.holds())
        self.assertFalse(fresh.holds()["c1"][1].get("released"))
        card = author / "frontier/claims/c1.toml"
        card.write_text(card.read_text().replace('status = "review"', f'status = "{status}"'))
        _git(author, "commit", "-am", f"mark c1 {status}")
        _git(author, "push", "origin", "HEAD:master")
        _git(
            fresh.ROOT.parent,
            "fetch",
            "-q",
            "origin",
            "+refs/heads/master:refs/remotes/origin/master",
        )
        with mock.patch.object(fresh, "read_pr", return_value=closed):
            with self.assertRaises(SystemExit):
                fresh.finish_review("c1", 42, moved)
            fresh.reconcile_integrations(fresh.holds())
        lease = fresh.holds()["c1"][1]
        self.assertTrue(lease["released"])
        self.assertEqual(lease["terminal"], "closed-unmerged")

    def test_next_acquisition_recovers_abandoned_merged_integration(self):
        """A new swarm iteration need not ask the old reviewer to release a merged PR."""
        author, _, head, pr = self._submitted_review()
        reviewer = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(reviewer, "read_pr", return_value=pr):
            reviewer.take_review("c1", 42, head, "reviewer", 1)
        _git(author, "push", "origin", "HEAD:master")
        merged = {**pr, "state": "closed", "merged": True, "merge_commit_sha": head}
        fresh = _load_frontier_module(self.sb.clone("fresh"))
        with mock.patch.object(fresh, "read_pr", return_value=merged):
            fresh.claim("c4", "fresh", 1)
        holds = fresh.holds()
        self.assertTrue(holds["c1"][1]["released"])
        self.assertTrue(fresh.live(holds["c4"][1]))
        self.assertEqual(sum(fresh.live(v) for _, v in holds.values()), 3)

    def test_merged_integration_hold_at_descendant_head_releases_via_reconcile(self):
        """Reconciling a merged integration hold whose head moved forward from pr_head releases it."""
        author, _, head, pr = self._submitted_review()
        reviewer = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(reviewer, "read_pr", return_value=pr):
            reviewer.take_review("c1", 42, head, "reviewer", 1)

        # Advance master independently, then merge master into PR #42 (moving head -> moved)
        # and squash-merge onto master (creating an independent merge_sha on origin/master).
        seed = self.sb.seed
        _git(seed, "commit", "--allow-empty", "-m", "advance master during review")
        _git(seed, "push", "origin", "master")
        _git(author, "fetch", "-q", "origin", "master")
        _git(author, "merge", "-q", "--no-edit", "origin/master")
        moved = _git(author, "rev-parse", "HEAD")
        self.assertNotEqual(moved, head)
        _git(author, "push", "-q", "origin", f"{moved}:refs/pull/42/head")

        self._squash_marking_done(seed)
        merge_sha = _git(seed, "rev-parse", "HEAD")

        merged = {
            **pr,
            "head": {"sha": moved},
            "state": "closed",
            "merged": True,
            "merge_commit_sha": merge_sha,
        }
        # A --no-local clone copies only branches, so the moved head is reachable only through
        # refs/pull/42/head: reconciliation must fetch it to prove ancestry, as in production.
        dst = self.sb.tmp / "fresh"
        _git(self.sb.tmp, "clone", "-q", "--no-local", str(self.sb.remote), str(dst))
        _git(dst, "config", "--local", "user.name", GIT_ENV["GIT_AUTHOR_NAME"])
        _git(dst, "config", "--local", "user.email", GIT_ENV["GIT_AUTHOR_EMAIL"])
        self.assertNotEqual(
            subprocess.run(
                ["git", "cat-file", "-e", f"{moved}^{{commit}}"], cwd=dst, capture_output=True
            ).returncode,
            0,
        )
        fresh = _load_frontier_module(dst)
        with mock.patch.object(fresh, "read_pr", return_value=merged):
            # Passing the stale pre-merge head still fails closed.
            with self.assertRaises(SystemExit):
                fresh.finish_review("c1", 42, head)
            # Reconcile fetches refs/pull/42/head, verifies head -> moved ancestry, and releases.
            fresh.reconcile_integrations(fresh.holds())
            lease = fresh.holds()["c1"][1]
            self.assertTrue(lease["released"])
            self.assertEqual(lease["terminal"], merge_sha)
            self.assertEqual(lease["moved_head"], [head, moved])
            # Direct finish_review on the moved head is idempotent once released.
            fresh.finish_review("c1", 42, moved)

    def test_merged_integration_hold_at_descendant_head_releases_via_finish_review(self):
        """Direct `finish_review` releases a merged moved-head integration reservation."""
        author, _, head, pr = self._submitted_review()
        reviewer = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(reviewer, "read_pr", return_value=pr):
            reviewer.take_review("c1", 42, head, "reviewer", 1)
        _git(author, "commit", "--allow-empty", "-m", "integrator polish before squash")
        moved = _git(author, "rev-parse", "HEAD")
        _git(author, "push", "-q", "origin", f"{moved}:refs/pull/42/head")
        self._squash_marking_done(self.sb.seed)
        merge_sha = _git(self.sb.seed, "rev-parse", "HEAD")
        merged = {
            **pr,
            "head": {"sha": moved},
            "state": "closed",
            "merged": True,
            "merge_commit_sha": merge_sha,
        }
        fresh = _load_frontier_module(self.sb.clone("fresh"))
        with mock.patch.object(fresh, "read_pr", return_value=merged):
            fresh.finish_review("c1", 42, moved)
        lease = fresh.holds()["c1"][1]
        self.assertTrue(lease["released"])
        self.assertEqual(lease["terminal"], merge_sha)
        self.assertEqual(lease["moved_head"], [head, moved])

    def test_merged_integration_hold_at_unrelated_head_refuses_release(self):
        """Fail closed when a merged PR head does not descend from the recorded pr_head."""
        _, _, head, pr = self._submitted_review()
        reviewer = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(reviewer, "read_pr", return_value=pr):
            reviewer.take_review("c1", 42, head, "reviewer", 1)

        # Create an unrelated branch off master (does NOT have `head` as an ancestor).
        seed = self.sb.seed
        _git(seed, "checkout", "-q", "-b", "unrelated-pr")
        _git(seed, "commit", "--allow-empty", "-m", "unrelated replacement head")
        unrelated = _git(seed, "rev-parse", "HEAD")
        _git(seed, "push", "-q", "origin", f"+{unrelated}:refs/pull/42/head")
        _git(seed, "checkout", "-q", "master")
        self._squash_marking_done(seed)
        merge_sha = _git(seed, "rev-parse", "HEAD")

        merged = {
            **pr,
            "head": {"sha": unrelated},
            "state": "closed",
            "merged": True,
            "merge_commit_sha": merge_sha,
        }
        fresh = _load_frontier_module(self.sb.clone("fresh"))
        with mock.patch.object(fresh, "read_pr", return_value=merged):
            with self.assertRaises(SystemExit):
                fresh.finish_review("c1", 42, unrelated)
            fresh.reconcile_integrations(fresh.holds())
        self.assertFalse(fresh.holds()["c1"][1].get("released"))

    def _squash_marking_done(self, seed):
        """Land a squash of PR #42 on master that marks c1 done, as an integrator's merge does."""
        card = seed / "frontier/claims/c1.toml"
        card.write_text(card.read_text().replace('status = "open"', 'status = "done"\npr = 42'))
        _git(seed, "commit", "-qam", "squash merge PR #42")
        _git(seed, "push", "origin", "master")

    def test_merged_integration_hold_at_descendant_head_retained_while_claim_live(self):
        """A moved-head merge does not release while the claim is not terminal on master."""
        author, _, head, pr = self._submitted_review()
        reviewer = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(reviewer, "read_pr", return_value=pr):
            reviewer.take_review("c1", 42, head, "reviewer", 1)
        _git(author, "commit", "--allow-empty", "-m", "integrator polish before squash")
        moved = _git(author, "rev-parse", "HEAD")
        _git(author, "push", "-q", "origin", f"{moved}:refs/pull/42/head")
        _git(self.sb.seed, "commit", "--allow-empty", "-m", "squash merge PR #42, card not closed")
        _git(self.sb.seed, "push", "origin", "master")
        merge_sha = _git(self.sb.seed, "rev-parse", "HEAD")
        merged = {
            **pr,
            "head": {"sha": moved},
            "state": "closed",
            "merged": True,
            "merge_commit_sha": merge_sha,
        }
        fresh = _load_frontier_module(self.sb.clone("fresh"))
        with mock.patch.object(fresh, "read_pr", return_value=merged):
            with self.assertRaises(SystemExit):
                fresh.finish_review("c1", 42, moved)
            fresh.reconcile_integrations(fresh.holds())
        self.assertFalse(fresh.holds()["c1"][1].get("released"))

    def _moved_head_open_claim_merge(self, *, on_master=True, unrelated=False):
        """Integrate PR #42 at a moved head and land it while c1 stays open on master.

        Returns the integrating reviewer's module and session, the merged PR head, the
        mocked merged PR and its merge commit (#2164: a recurring claim never turns terminal).
        """
        author, _, head, pr = self._submitted_review()
        reviewer = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(reviewer, "read_pr", return_value=pr):
            reviewer.take_review("c1", 42, head, "reviewer", 1)
        session = reviewer.holds()["c1"][1]["session"]
        seed = self.sb.seed
        if unrelated:
            _git(seed, "checkout", "-q", "-b", "unrelated-pr")
            _git(seed, "commit", "--allow-empty", "-m", "unrelated replacement head")
            moved = _git(seed, "rev-parse", "HEAD")
            _git(seed, "push", "-q", "origin", f"+{moved}:refs/pull/42/head")
            _git(seed, "checkout", "-q", "master")
        else:
            _git(author, "commit", "--allow-empty", "-m", "integrator polish before squash")
            moved = _git(author, "rev-parse", "HEAD")
            _git(author, "push", "-q", "origin", f"{moved}:refs/pull/42/head")
        if on_master:
            _git(seed, "commit", "--allow-empty", "-m", "squash merge PR #42, recurring claim open")
            _git(seed, "push", "origin", "master")
            merge_sha = _git(seed, "rev-parse", "HEAD")
        else:
            _git(seed, "checkout", "-q", "-b", "off-master")
            _git(seed, "commit", "--allow-empty", "-m", "merge commit never on master")
            merge_sha = _git(seed, "rev-parse", "HEAD")
            _git(seed, "push", "-q", "origin", "off-master")
            _git(seed, "checkout", "-q", "master")
        merged = {
            **pr,
            "head": {"sha": moved},
            "state": "closed",
            "merged": True,
            "merge_commit_sha": merge_sha,
        }
        return reviewer, session, head, moved, merged, merge_sha

    def test_moved_head_open_claim_releases_with_holder_session(self):
        """(1) The integration holder's own session releases a moved-head merge of an open claim."""
        reviewer, session, head, moved, merged, merge_sha = self._moved_head_open_claim_merge()
        with mock.patch.object(reviewer, "read_pr", return_value=merged):
            reviewer.finish_review("c1", 42, moved, session=session)
            lease = reviewer.holds()["c1"][1]
            self.assertTrue(lease["released"])
            self.assertEqual(lease["terminal"], merge_sha)
            self.assertEqual(lease["moved_head"], [head, moved])
            # Idempotent once released; the claim itself is untouched (still open on master).
            reviewer.finish_review("c1", 42, moved, session=session)
        self.assertIn('status = "open"', (self.sb.seed / "frontier/claims/c1.toml").read_text())

    def test_moved_head_open_claim_refuses_wrong_session_or_instance(self):
        """(2) A wrong session, another instance with the right session, or no session refuses."""
        reviewer, session, _, moved, merged, _ = self._moved_head_open_claim_merge()
        other = _load_frontier_module(self.sb.clone("other"))
        with (
            mock.patch.object(reviewer, "read_pr", return_value=merged),
            mock.patch.object(other, "read_pr", return_value=merged),
        ):
            for mod, sess in ((reviewer, "0123456789ab"), (other, session), (reviewer, None)):
                with self.assertRaises(SystemExit):
                    mod.finish_review("c1", 42, moved, session=sess)
            with self.assertRaises(SystemExit):
                reviewer.finish_review("c1", 42, moved, cancelled=True, session=session)
        self.assertFalse(reviewer.holds()["c1"][1].get("released"))

    def test_moved_head_open_claim_refuses_unproven_instance(self):
        """A public session cannot attest ownership without a valid recorded instance."""
        reviewer, session, _, moved, merged, _ = self._moved_head_open_claim_merge()
        other = _load_frontier_module(self.sb.clone("other"))
        original = reviewer.holds()["c1"][1]
        for instance in (None, "", "not-an-instance"):
            with self.subTest(instance=instance):
                sha = reviewer.holds()["c1"][0]
                legacy = {k: v for k, v in original.items() if k != "instance"}
                if instance is not None:
                    legacy["instance"] = instance
                self.assertTrue(reviewer.write_lease("c1", legacy, sha, sha)[0])
                for mod in (reviewer, other):
                    with mock.patch.object(mod, "read_pr", return_value=merged):
                        with self.assertRaisesRegex(SystemExit, "recorded checkout instance"):
                            mod.finish_review("c1", 42, moved, session=session)
                self.assertFalse(reviewer.holds()["c1"][1].get("released"))

    def test_moved_head_open_claim_refuses_parked_lease(self):
        """A yielded (parked) integration no longer belongs to its former session."""
        reviewer, session, _, moved, merged, _ = self._moved_head_open_claim_merge()
        reviewer.yield_review("c1", session)
        with mock.patch.object(reviewer, "read_pr", return_value=merged):
            with self.assertRaises(SystemExit):
                reviewer.finish_review("c1", 42, moved, session=session)
        self.assertFalse(reviewer.holds()["c1"][1].get("released"))

    def test_moved_head_open_claim_refuses_unrelated_head_with_session(self):
        """(3) The holder's session does not excuse a merged head unrelated to the recorded one."""
        reviewer, session, _, moved, merged, _ = self._moved_head_open_claim_merge(unrelated=True)
        with mock.patch.object(reviewer, "read_pr", return_value=merged):
            with self.assertRaises(SystemExit):
                reviewer.finish_review("c1", 42, moved, session=session)
        self.assertFalse(reviewer.holds()["c1"][1].get("released"))

    def test_moved_head_open_claim_refuses_merge_off_master_with_session(self):
        """(4) The holder's session does not excuse a merge commit absent from origin/master."""
        reviewer, session, _, moved, merged, _ = self._moved_head_open_claim_merge(on_master=False)
        with mock.patch.object(reviewer, "read_pr", return_value=merged):
            with self.assertRaises(SystemExit):
                reviewer.finish_review("c1", 42, moved, session=session)
        self.assertFalse(reviewer.holds()["c1"][1].get("released"))

    def _stale_docs_team_pair(self):
        """Set up archive-team-strata holding docs/team/ and migrate-rules needing docs/team/RULES.md."""
        seed = self.sb.seed
        fr = seed / "frontier" / "claims"
        (fr / "archive-team-strata.toml").write_text(
            _claim_toml("archive-team-strata", zone="striated", owned_paths=["docs/team/"])
        )
        (fr / "migrate-rules.toml").write_text(
            _claim_toml("migrate-rules", zone="striated", owned_paths=["docs/team/RULES.md"])
        )
        _git(seed, "add", "frontier/claims")
        _git(seed, "commit", "-m", "add archive-team-strata and migrate-rules fixtures")
        _git(seed, "push", "origin", "master")
        prior_master = _git(seed, "rev-parse", "HEAD")

        # Advance master once so prior_master strictly predates the lease's base.
        _git(seed, "commit", "--allow-empty", "-m", "advance master before claim")
        _git(seed, "push", "origin", "master")

        holder = self.sb.clone("holder")
        res = self.sb.run_frontier(holder, "claim", "archive-team-strata", "--by", "holder")
        self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
        session = _extract_session(res.stdout)
        hold_sha = _git(self.sb.remote, "rev-parse", "refs/heads/hold/archive-team-strata")
        return holder, session, hold_sha, prior_master

    def test_stale_ordinary_hold_reconciles_on_verified_merged_pr_and_unblocks_overlap(self):
        """A done ordinary hold with a verified merged PR on master reconciles and unblocks overlap."""
        holder, old_session, old_hold_sha, _ = self._stale_docs_team_pair()
        fresh_repo = self.sb.clone("fresh")

        # While still open, migrate-rules is refused due to docs/team/ overlap.
        blocked = self.sb.run_frontier(fresh_repo, "claim", "migrate-rules", "--by", "fresh")
        self.assertNotEqual(blocked.returncode, 0)
        self.assertIn("would share", blocked.stderr)
        self.assertIn("archive-team-strata", blocked.stderr)

        # Merge PR #977 to origin/master marking archive-team-strata done with pr = 977; forget release.
        card = holder / "frontier" / "claims" / "archive-team-strata.toml"
        card.write_text(card.read_text().replace('status = "open"', 'status = "done"\npr = 977'))
        _git(holder, "add", str(card))
        _git(holder, "commit", "-m", "finish archive-team-strata (#977)")
        _git(holder, "push", "origin", "HEAD:master")
        merge_sha = _git(holder, "rev-parse", "HEAD")

        # Without GitHub PR verification (API unavailable), claim fails closed and retains the lease.
        unverified = self.sb.run_frontier(fresh_repo, "claim", "migrate-rules", "--by", "fresh")
        self.assertNotEqual(unverified.returncode, 0)
        self.assertIn("would share", unverified.stderr)
        fresh = _load_frontier_module(fresh_repo)
        self.assertFalse(fresh.holds()["archive-team-strata"][1]["released"])

        # With verified merged PR #977 on origin/master, claim reconciles and acquires migrate-rules.
        merged_pr = {
            "number": 977,
            "body": "Claim: archive-team-strata\n\nArchived coordinator-era machinery.",
            "base": {"ref": "master"},
            "state": "closed",
            "merged": True,
            "merge_commit_sha": merge_sha,
        }
        with mock.patch.object(fresh, "read_pr", return_value=merged_pr):
            fresh.claim("migrate-rules", "fresh", 1)

        all_holds = fresh.holds()
        rel_sha, rel_lease = all_holds["archive-team-strata"]
        self.assertTrue(rel_lease["released"])
        self.assertEqual(rel_lease["terminal"], merge_sha)
        self.assertEqual(
            _git(self.sb.remote, "rev-parse", f"{rel_sha}^"),
            old_hold_sha,
            "reconciliation release commit must chain from the previous hold commit",
        )
        self.assertTrue(fresh.live(all_holds["migrate-rules"][1]))
        # Forgetful holder can no longer verify the reconciled lease.
        old_verify = self.sb.run_frontier(
            holder, "verify", "archive-team-strata", "--session", old_session
        )
        self.assertNotEqual(old_verify.returncode, 0)

    def test_stale_ordinary_hold_dropped_claim_reconciles_at_capacity_with_atomic_cas(self):
        """Dropped ordinary holds with verified merged PRs free capacity without CAS overshoot."""
        seed = self.sb.seed
        (seed / "frontier" / "claims" / "c5.toml").write_text(_claim_toml("c5"))
        _git(seed, "add", "frontier/claims/c5.toml")
        _git(seed, "commit", "-m", "add c5 claim")
        _git(seed, "push", "origin", "master")

        holder = self.sb.clone("holder")
        for cid in ("c1", "c2", "c3"):
            res = self.sb.run_frontier(holder, "claim", cid, "--by", "holder")
            self.assertEqual(res.returncode, 0, res.stdout + res.stderr)

        # Merge PR #55 dropping c1 on origin/master without releasing hold/c1.
        card = holder / "frontier" / "claims" / "c1.toml"
        card.write_text(card.read_text().replace('status = "open"', 'status = "dropped"\npr = 55'))
        _git(holder, "add", str(card))
        _git(holder, "commit", "-m", "drop c1 (#55)")
        _git(holder, "push", "origin", "HEAD:master")
        merge_sha = _git(holder, "rev-parse", "HEAD")

        merged_pr = {
            "number": 55,
            "body": "Claim: c1\n\nDropped after evidence.",
            "base": {"ref": "master"},
            "state": "closed",
            "merged": True,
            "merge_commit_sha": merge_sha,
        }

        # Two contenders race for the single slot freed by reconciling c1.
        mods = [_load_frontier_module(self.sb.clone(f"racer-{i}")) for i in range(2)]
        barrier = threading.Barrier(2)

        def attempt(i: int) -> bool:
            mod = mods[i]
            original = mod.write_lease

            def guarded_write(cid, lease, parent, expected, admission=None):
                if admission is not None:
                    barrier.wait(timeout=10)
                return original(cid, lease, parent, expected, admission)

            with (
                mock.patch.object(mod, "read_pr", return_value=merged_pr),
                mock.patch.object(mod, "write_lease", side_effect=guarded_write),
            ):
                try:
                    mod.claim(("c4", "c5")[i], f"agent-{i}", 1)
                    return True
                except SystemExit:
                    return False

        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            results = list(pool.map(attempt, range(2)))

        self.assertEqual(sum(results), 1)
        all_holds = mods[0].holds()
        self.assertTrue(all_holds["c1"][1]["released"])
        self.assertEqual(all_holds["c1"][1]["terminal"], merge_sha)
        self.assertEqual(sum(mods[0].live(v) for _, v in all_holds.values()), 3)

    def test_stale_ordinary_hold_fails_closed_on_uncertainty(self):
        """Never release an ordinary hold when status, pr, API, header, base, or merge is uncertain."""
        holder, _, _, prior_master = self._stale_docs_team_pair()
        fresh_repo = self.sb.clone("fresh")
        fresh = _load_frontier_module(fresh_repo)

        # Create an unmerged side-branch commit (not on origin/master).
        _git(holder, "checkout", "-b", "unmerged-side")
        _git(holder, "commit", "--allow-empty", "-m", "unmerged side commit")
        unmerged_sha = _git(holder, "rev-parse", "HEAD")
        _git(holder, "push", "origin", "HEAD:refs/heads/unmerged-side")
        _git(holder, "checkout", "master")

        def push_card(replacement: str) -> str:
            card = holder / "frontier" / "claims" / "archive-team-strata.toml"
            text = _claim_toml(
                "archive-team-strata", zone="striated", owned_paths=["docs/team/"]
            ).replace('status = "open"', replacement)
            card.write_text(text)
            _git(holder, "add", str(card))
            _git(holder, "commit", "-m", f"update card: {replacement.splitlines()[0]}")
            _git(holder, "push", "origin", "HEAD:master")
            return _git(holder, "rev-parse", "HEAD")

        # 1. Local-only done edit must not override origin/master status = "open".
        local_card = fresh_repo / "frontier" / "claims" / "archive-team-strata.toml"
        local_card.write_text(
            local_card.read_text().replace('status = "open"', 'status = "done"\npr = 977')
        )
        with mock.patch.object(fresh, "read_pr", side_effect=AssertionError("must not query PR")):
            with self.assertRaises(SystemExit):
                fresh.claim("migrate-rules", "fresh", 1)
        _git(fresh_repo, "checkout", "--", str(local_card))

        # 2. Non-terminal status ("review") with pr = 977 must not release or query PR.
        push_card('status = "review"\npr = 977')
        with mock.patch.object(fresh, "read_pr", side_effect=AssertionError("must not query PR")):
            with self.assertRaises(SystemExit):
                fresh.claim("migrate-rules", "fresh", 1)

        # 3. Terminal status ("done") with missing pr or pr = 0 must not release or query PR.
        for bad_pr in ('status = "done"', 'status = "done"\npr = 0', 'status = "done"\npr = true'):
            push_card(bad_pr)
            with mock.patch.object(
                fresh, "read_pr", side_effect=AssertionError("must not query PR")
            ):
                with self.assertRaises(SystemExit):
                    fresh.claim("migrate-rules", "fresh", 1)

        # 4. Terminal status with pr = 977: reject API error and every invalid/unverified PR payload.
        merge_sha = push_card('status = "done"\npr = 977')
        valid_pr = {
            "number": 977,
            "body": "Claim: archive-team-strata",
            "base": {"ref": "master"},
            "state": "closed",
            "merged": True,
            "merge_commit_sha": merge_sha,
        }

        with mock.patch.object(fresh, "read_pr", side_effect=SystemExit("API unavailable")):
            with self.assertRaises(SystemExit):
                fresh.claim("migrate-rules", "fresh", 1)

        invalid_payloads = [
            {**valid_pr, "state": "open", "merged": False},
            {**valid_pr, "state": "closed", "merged": False, "merge_commit_sha": None},
            {**valid_pr, "body": "Claim: migrate-rules"},
            {**valid_pr, "body": "Claim: none"},
            {**valid_pr, "base": {"ref": "other-branch"}},
            {**valid_pr, "number": 978},
            {**valid_pr, "merge_commit_sha": "not-a-sha"},
            {**valid_pr, "merge_commit_sha": unmerged_sha},
            {**valid_pr, "merge_commit_sha": prior_master},
        ]
        for payload in invalid_payloads:
            with mock.patch.object(fresh, "read_pr", return_value=payload):
                with self.assertRaises(SystemExit):
                    fresh.claim("migrate-rules", "fresh", 1)
            self.assertFalse(
                fresh.holds()["archive-team-strata"][1]["released"],
                f"must fail closed for payload: {payload}",
            )

    def _released_pr_handoff(
        self,
        cid: str = "run-a",
        *,
        status: str = "open",
        number: int = 42,
        include_pr: bool = True,
        release: bool = True,
        expire: bool = False,
    ):
        """Claim `cid`, open a PR with the given head card, and release or expire the hold."""
        author = self.sb.clone(f"producer-{cid}-{number}")
        res = self.sb.run_frontier(author, "claim", cid, "--by", "producer")
        self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
        session = _extract_session(res.stdout)
        _git(author, "switch", "-c", f"handed-back-{cid}-{number}")
        card = author / "frontier" / "claims" / f"{cid}.toml"
        replacement = f'status = "{status}"' + (f"\npr = {number}" if include_pr else "")
        card.write_text(card.read_text().replace('status = "open"', replacement, 1))
        _git(author, "add", str(card))
        _git(author, "commit", "--allow-empty", "-m", f"hand back {cid} on PR #{number}")
        _git(author, "push", "origin", f"HEAD:refs/pull/{number}/head")
        head = _git(author, "rev-parse", "HEAD")
        if release:
            rel = self.sb.run_frontier(author, "release", cid, "--session", session)
            self.assertEqual(rel.returncode, 0, rel.stdout + rel.stderr)
        elif expire:
            mod = _load_frontier_module(author)
            sha, lease = mod.holds()[cid]
            expired = {**lease, "expires": "2000-01-01T00:00:00+00:00"}
            self.assertTrue(mod.write_lease(cid, expired, sha, sha)[0])
        pr = {
            "number": number,
            "body": f"Claim: {cid}",
            "head": {"sha": head},
            "base": {"ref": "master"},
            "state": "open",
            "draft": False,
            "merged": False,
        }
        return author, head, pr

    def test_resume_released_pr_claim_open_and_review_head_cards(self) -> None:
        """Released or expired holds with an open/review PR card can be resumed via take-review."""
        author, head, pr = self._released_pr_handoff("run-a", status="open", number=42)
        mod = _load_frontier_module(self.sb.clone("reviewer"))

        # `claim` still refuses because an open PR already exists for the claim.
        with (
            mock.patch.object(mod, "github_repository", return_value="test-owner/test-repo"),
            mock.patch.object(mod, "read_open_prs", return_value=([pr], None)),
        ):
            with self.assertRaises(SystemExit) as cm:
                mod.claim("run-a", "reviewer", 1)
            self.assertIn("already has a pending PR", str(cm.exception))

        # `take_review` acquires a fresh integration lease on the exact PR head.
        with mock.patch.object(mod, "read_pr", return_value=pr):
            mod.take_review("run-a", 42, head, "reviewer", 1)
            lease = mod.holds()["run-a"][1]
            self.assertFalse(lease["released"])
            self.assertTrue(mod.live(lease))
            self.assertEqual(lease["phase"], "integration")
            self.assertEqual(lease["holder"], "reviewer")
            self.assertEqual(lease["producer"], "producer")
            self.assertEqual(lease["pr"], 42)
            self.assertEqual(lease["pr_head"], head)
            self.assertEqual(lease["owned_paths"], ["bench/workstation-queue.txt"])
            self.assertEqual(lease["mechanisms"], ["queue"])
            self.assertEqual(
                mod.main(["frontier", "verify", "run-a", "--session", lease["session"]]),
                0,
            )

            # Yielding and handing off to a second independent reviewer still works on an open card.
            mod.yield_review("run-a", lease["session"])
            mod.take_review("run-a", 42, head, "reviewer-2", 1)
            self.assertEqual(mod.holds()["run-a"][1]["holder"], "reviewer-2")

        # Terminal merge recovery releases the resumed integration lease cleanly.
        _git(author, "push", "origin", "HEAD:master")
        merged = {**pr, "state": "closed", "merged": True, "merge_commit_sha": head}
        with mock.patch.object(mod, "read_pr", return_value=merged):
            mod.finish_review("run-a", 42, head)
        self.assertTrue(mod.holds()["run-a"][1]["released"])

        # Released lease with a `review` head card also resumes cleanly.
        _, head_c1, pr_c1 = self._released_pr_handoff("c1", status="review", number=43)
        with mock.patch.object(mod, "read_pr", return_value=pr_c1):
            mod.take_review("c1", 43, head_c1, "reviewer", 1)
        self.assertEqual(mod.holds()["c1"][1]["phase"], "integration")
        self.assertEqual(mod.holds()["c1"][1]["pr_head"], head_c1)

        # Expired (unreleased) producer lease with an `open` head card also resumes cleanly.
        _, head_c2, pr_c2 = self._released_pr_handoff(
            "c2", status="open", number=44, release=False, expire=True
        )
        with mock.patch.object(mod, "read_pr", return_value=pr_c2):
            mod.take_review("c2", 44, head_c2, "reviewer", 1)
        self.assertEqual(mod.holds()["c2"][1]["phase"], "integration")
        self.assertEqual(mod.holds()["c2"][1]["pr_head"], head_c2)

    def test_resume_released_pr_claim_enforces_head_pr_producer_and_ancestry(self) -> None:
        """Resuming a released PR still enforces producer-differs, exact head, PR match, and base."""
        author, head, pr = self._released_pr_handoff("run-a", status="open", number=42)
        mod = _load_frontier_module(self.sb.clone("reviewer"))

        own = _load_frontier_module(author)
        with mock.patch.object(own, "read_pr", return_value=pr):
            # Producer cannot self-certify its own released PR, under any label.
            with self.assertRaises(SystemExit) as cm:
                own.take_review("run-a", 42, head, "reviewer", 1)
            self.assertIn("different from the producer", str(cm.exception))
        with mock.patch.object(mod, "read_pr", return_value=pr):
            # Wrong PR head SHA is refused.
            with self.assertRaises(SystemExit):
                mod.take_review("run-a", 42, "0" * 40, "reviewer", 1)

        # Draft PR is refused.
        with mock.patch.object(mod, "read_pr", return_value={**pr, "draft": True}):
            with self.assertRaises(SystemExit):
                mod.take_review("run-a", 42, head, "reviewer", 1)

        # Wrong PR number (card says pr = 42, caller asks for PR #99) is refused.
        _git(author, "push", "origin", "HEAD:refs/pull/99/head")
        pr99 = {**pr, "number": 99}
        with mock.patch.object(mod, "read_pr", return_value=pr99):
            with self.assertRaises(SystemExit) as cm:
                mod.take_review("run-a", 99, head, "reviewer", 1)
            self.assertIn("not declared this claim ready for handoff", str(cm.exception))

        # Stale PR head after a new commit on the PR is refused.
        _git(author, "commit", "--allow-empty", "-m", "advance PR head")
        _git(author, "push", "origin", "HEAD:refs/pull/42/head")
        new_head = _git(author, "rev-parse", "HEAD")
        with mock.patch.object(mod, "read_pr", return_value={**pr, "head": {"sha": new_head}}):
            with self.assertRaises(SystemExit):
                mod.take_review("run-a", 42, head, "reviewer", 1)

        # Head card without `pr = N` is refused even when the lease is released.
        _, head_nopr, pr_nopr = self._released_pr_handoff(
            "c1", status="open", number=45, include_pr=False
        )
        with mock.patch.object(mod, "read_pr", return_value=pr_nopr):
            with self.assertRaises(SystemExit):
                mod.take_review("c1", 45, head_nopr, "reviewer", 1)

        # A claim that was never reserved (no hold ref) is recovered with unattested
        # provenance (pressure-relief-enablement, 29 November), never a fabricated lease.
        unclaimed = self.sb.clone("unclaimed-author")
        _git(unclaimed, "switch", "-c", "unclaimed-c4")
        c4_card = unclaimed / "frontier" / "claims" / "c4.toml"
        c4_card.write_text(
            c4_card.read_text().replace('status = "open"', 'status = "open"\npr = 77', 1)
        )
        _git(unclaimed, "add", str(c4_card))
        _git(unclaimed, "commit", "-m", "unreserved PR for c4")
        _git(unclaimed, "push", "origin", "HEAD:refs/pull/77/head")
        c4_head = _git(unclaimed, "rev-parse", "HEAD")
        c4_pr = {**pr, "number": 77, "body": "Claim: c4", "head": {"sha": c4_head}}
        with mock.patch.object(mod, "read_pr", return_value=c4_pr):
            mod.take_review("c4", 77, c4_head, "reviewer", 1)
        c4_lease = mod.holds()["c4"][1]
        self.assertEqual(c4_lease["provenance"], "unattested")
        self.assertEqual(c4_lease["producer"], "unattested")
        self.assertEqual((c4_lease["phase"], c4_lease["pr"]), ("integration", 77))

        # A PR head that does not descend from the reserved work base is refused.
        _, head_c2, pr_c2 = self._released_pr_handoff("c2", status="open", number=46)
        sha_c2, lease_c2 = mod.holds()["c2"]
        self.assertTrue(mod.write_lease("c2", {**lease_c2, "base": "f" * 40}, sha_c2, sha_c2)[0])
        with mock.patch.object(mod, "read_pr", return_value=pr_c2):
            with self.assertRaises(SystemExit) as cm:
                mod.take_review("c2", 46, head_c2, "reviewer", 1)
            self.assertIn("does not descend from the reserved work base", str(cm.exception))

        # A terminal ordinary lease from an earlier merged PR is refused for a new PR.
        _, head_c3, pr_c3 = self._released_pr_handoff("c3", status="open", number=47)
        sha_c3, lease_c3 = mod.holds()["c3"]
        self.assertTrue(
            mod.write_lease("c3", {**lease_c3, "terminal": "a" * 40}, sha_c3, sha_c3)[0]
        )
        with mock.patch.object(mod, "read_pr", return_value=pr_c3):
            with self.assertRaises(SystemExit) as cm:
                mod.take_review("c3", 47, head_c3, "reviewer", 1)
            self.assertIn("closed for a different PR", str(cm.exception))

        # Lease stayed released throughout all refusals.
        self.assertTrue(mod.holds()["run-a"][1]["released"])

    def test_take_review_recovers_finished_consolidation_lease(self) -> None:
        """A released or expired consolidation lease's base does not bind an implementation PR.

        Its base is master at the admission decision, which an older PR cannot descend from;
        the PR is recovered like never-reserved work. A live consolidation lease still blocks.
        """
        mod = _load_frontier_module(self.sb.clone("reviewer"))
        cases = (
            ("c1", 51, {"released": True}),
            ("c2", 52, {"released": False, "expires": "2000-01-01T00:00:00+00:00"}),
        )
        for cid, number, state in cases:
            _, head, pr = self._released_pr_handoff(cid, status="open", number=number)
            sha, lease = mod.holds()[cid]
            consolidation = {
                **lease,
                **state,
                "purpose": "consolidation",
                "base": "f" * 40,
                "owned_paths": [],
                "mechanisms": [],
            }
            self.assertTrue(mod.write_lease(cid, consolidation, sha, sha)[0])
            with mock.patch.object(mod, "read_pr", return_value=pr):
                mod.take_review(cid, number, head, "reviewer", 1)
            got = mod.holds()[cid][1]
            self.assertEqual(
                (got["phase"], got["pr"], got["holder"]), ("integration", number, "reviewer")
            )
            self.assertEqual((got["producer"], got["provenance"]), ("unattested", "unattested"))
            self.assertNotIn("purpose", got)
            self.assertEqual(
                got["base"],
                _git(self.sb.clone(f"mb-{number}"), "merge-base", "origin/master", head),
            )

        # A live consolidation lease on an open claim is not taken over.
        _, head, pr = self._released_pr_handoff("c3", status="open", number=53)
        sha, lease = mod.holds()["c3"]
        held = {
            **lease,
            "released": False,
            "purpose": "consolidation",
            "base": "f" * 40,
            "expires": "2999-01-01T00:00:00+00:00",
            "owned_paths": [],
            "mechanisms": [],
        }
        self.assertTrue(mod.write_lease("c3", held, sha, sha)[0])
        with mock.patch.object(mod, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit):
                mod.take_review("c3", 53, head, "reviewer", 1)
        self.assertEqual(mod.holds()["c3"][1]["purpose"], "consolidation")

    def test_verify_passes_consolidation_integration_that_retains_idea(self) -> None:
        """An integrator's exact-head card-plus-records PR for an idea claim verifies.

        take-review grants such a PR a consolidation integration lease; verify used to
        refuse every consolidation lease whose card was not open, so a PR that keeps the
        claim at idea could never pass its pre-merge check (PR #1786).
        """
        author = self.sb.clone("idea-producer")
        _git(author, "switch", "-c", "retain-idea-one")
        card = author / "frontier" / "claims" / "idea-one.toml"
        card.write_text(
            card.read_text().replace('status = "idea"', 'status = "idea"\n# retained', 1)
        )
        delta = author / "frontier" / "deltas" / "2026-11-30-idea-one-retain.md"
        delta.parent.mkdir(parents=True, exist_ok=True)
        delta.write_text("claim: idea-one\n")
        _git(author, "add", str(card), str(delta))
        _git(author, "commit", "-m", "retain idea-one")
        _git(author, "push", "origin", "HEAD:refs/pull/61/head")
        head = _git(author, "rev-parse", "HEAD")
        pr = {
            "number": 61,
            "body": "Claim: idea-one",
            "head": {"sha": head},
            "base": {"ref": "master"},
            "state": "open",
            "draft": False,
            "merged": False,
        }
        mod = _load_frontier_module(self.sb.clone("idea-integrator"))
        with mock.patch.object(mod, "read_pr", return_value=pr):
            mod.take_review("idea-one", 61, head, "integrator", 1)
            lease = mod.holds()["idea-one"][1]
            self.assertEqual((lease["phase"], lease["purpose"]), ("integration", "consolidation"))
            self.assertEqual(
                mod.main(["frontier", "verify", "idea-one", "--session", lease["session"]]), 0
            )
            # The same lease with no exact-head integration is still not implementation authority.
            sha = mod.holds()["idea-one"][0]
            bare = {k: v for k, v in lease.items() if k not in ("phase", "pr", "pr_head")}
            self.assertTrue(mod.write_lease("idea-one", bare, sha, sha)[0])
            with self.assertRaises(SystemExit) as cm:
                mod.main(["frontier", "verify", "idea-one", "--session", lease["session"]])
            self.assertIn("consolidation hold decides", str(cm.exception))

    def test_take_review_recovers_admission_pr_with_finished_consolidation_lease(self) -> None:
        """An admission-shaped PR whose consolidator released before integrating is recoverable.

        admission-pr-consolidation-lease-ancestry (incident 2026-12-03T002100Z-a6a2405, #2405):
        the bare decision lease's base is master at the consolidation decision, which an older
        admission PR cannot descend from. Only a released or expired, pathless, mechanism-free,
        phase-less, non-terminal consolidation lease is dropped; everything else refuses as before.
        """
        author = self.sb.clone("admission-author")
        _git(author, "switch", "-c", "admit-idea-one")
        card = author / "frontier" / "claims" / "idea-one.toml"
        card.write_text(card.read_text().replace('status = "idea"', 'status = "idea"\n# admit', 1))
        _git(author, "add", str(card))
        _git(author, "commit", "-m", "admit idea-one")
        _git(author, "push", "origin", "HEAD:refs/pull/71/head")
        head = _git(author, "rev-parse", "HEAD")
        # An implementation-shaped PR of the same idea claim (case 6).
        _git(author, "switch", "-c", "implement-idea-one", "origin/master")
        impl = author / "src" / "idea_one.rs"
        impl.parent.mkdir(parents=True, exist_ok=True)
        impl.write_text("// implementation\n")
        _git(author, "add", str(impl))
        _git(author, "commit", "-m", "implement idea-one")
        _git(author, "push", "origin", "HEAD:refs/pull/72/head")
        impl_head = _git(author, "rev-parse", "HEAD")

        def pr(number, sha):
            return {
                "number": number,
                "body": "Claim: idea-one",
                "head": {"sha": sha},
                "base": {"ref": "master"},
                "state": "open",
                "draft": False,
                "merged": False,
            }

        mod = _load_frontier_module(self.sb.clone("admission-integrator"))
        base_lease = {
            "id": "idea-one",
            "holder": "consolidator",
            "instance": "consolidator-inst",
            "session": "c0ffee000000",
            "claimed_at": "2026-12-03T00:00:00+00:00",
            "expires": "2999-01-01T00:00:00+00:00",
            "owned_paths": [],
            "mechanisms": [],
            "base": "f" * 40,
            "released": True,
            "purpose": "consolidation",
        }

        def reset(**changes):
            sha = mod.holds().get("idea-one", (None, None))[0]
            lease = {k: v for k, v in {**base_lease, **changes}.items() if v is not None}
            self.assertTrue(mod.write_lease("idea-one", lease, sha, sha)[0])

        def refused(number, sha, message):
            before = mod.holds()["idea-one"]
            with mock.patch.object(mod, "read_pr", return_value=pr(number, sha)):
                with self.assertRaises(SystemExit) as cm:
                    mod.take_review("idea-one", number, sha, "integrator", 1)
            self.assertIn(message, str(cm.exception))
            self.assertEqual(mod.holds()["idea-one"], before)

        merge_base = _git(self.sb.clone("admission-mb"), "merge-base", "origin/master", head)
        # (1) released and (2) expired bare decision leases: unattested recovery.
        for state in (
            {"released": True},
            {"released": False, "expires": "2000-01-01T00:00:00+00:00"},
        ):
            reset(**state)
            with mock.patch.object(mod, "read_pr", return_value=pr(71, head)):
                mod.take_review("idea-one", 71, head, "integrator", 1)
            got = mod.holds()["idea-one"][1]
            self.assertEqual(
                (got["phase"], got["pr"], got["pr_head"], got["holder"]),
                ("integration", 71, head, "integrator"),
            )
            self.assertEqual((got["producer"], got["provenance"]), ("unattested", "unattested"))
            self.assertEqual(got["purpose"], "consolidation")
            self.assertEqual((got["owned_paths"], got["mechanisms"]), ([], []))
            self.assertEqual(got["base"], merge_base)
            self.assertNotIn("producer_instance", got)

        # The consolidator itself stays ineligible: by instance, or by name with no instance.
        reset(instance=mod.checkout_instance())
        refused(71, head, "different from the consolidator")
        reset(instance=None, holder="integrator")
        refused(71, head, "different from the consolidator")
        # (3) A live decision lease still refuses with the existing message.
        reset(released=False)
        refused(71, head, "consolidation is still held by consolidator")
        # (4) A finished consolidation lease owning paths or mechanisms keeps its ancestry check.
        reset(owned_paths=["frontier/tools/frontier.py"])
        refused(71, head, "does not descend from the reserved work base")
        reset(mechanisms=["queue"])
        refused(71, head, "does not descend from the reserved work base")
        # (5) An ordinary finished producer lease (no consolidation purpose) likewise.
        reset(purpose=None)
        refused(71, head, "does not descend from the reserved work base")
        # A finished earlier integration of a different PR keeps its phase/terminal refusals.
        reset(phase="parked", pr=70, pr_head="a" * 40)
        refused(71, head, "reserved for a different PR")
        reset(terminal="a" * 40, pr=70)
        refused(71, head, "closed for a different PR")
        # (6) An implementation-shaped PR of the idea claim still refuses as unadmitted.
        reset()
        refused(72, impl_head, "implements an unadmitted claim")
        # (7) Exact head is still enforced.
        refused(71, impl_head, "")

    def test_take_review_acquires_closing_disposition_pr(self) -> None:
        """A pending PR whose head card closes an open claim is acquirable by take-review.

        `claim` refuses such a claim as pending; before this, take-review refused a
        `dropped` card with `pr = 0` as undeclared, so the disposition PR deadlocked.
        """
        _, _, pr = self._released_pr_handoff("run-a", status="open", number=42)
        mod = _load_frontier_module(self.sb.clone("reviewer"))

        def disposition(cid, number, status, card_pr):
            author = self.sb.clone(f"closer-{number}")
            _git(author, "switch", "-c", f"close-{number}")
            card = author / "frontier" / "claims" / f"{cid}.toml"
            card.write_text(
                card.read_text().replace(
                    'status = "open"',
                    f'status = "{status}"' + ("" if card_pr is None else f"\npr = {card_pr}"),
                    1,
                )
            )
            _git(author, "add", str(card))
            _git(author, "commit", "-m", f"{status} {cid}")
            _git(author, "push", "origin", f"HEAD:refs/pull/{number}/head")
            head = _git(author, "rev-parse", "HEAD")
            return head, {**pr, "number": number, "body": f"Claim: {cid}", "head": {"sha": head}}

        # (1) dropped with pr = 0, no lease: unattested recovery on the PR's merge base.
        # (2) done with pr = N likewise; (5) a dropped card with no `pr` line reads as 0.
        for cid, number, status, card_pr in (
            ("c1", 61, "dropped", 0),
            ("c2", 62, "done", 62),
            ("c4", 65, "dropped", None),
        ):
            head, pr_n = disposition(cid, number, status, card_pr)
            with mock.patch.object(mod, "read_pr", return_value=pr_n):
                mod.take_review(cid, number, head, "reviewer", 1)
            got = mod.holds()[cid][1]
            self.assertEqual(
                (got["phase"], got["pr"], got["holder"]), ("integration", number, "reviewer")
            )
            self.assertEqual((got["producer"], got["provenance"]), ("unattested", "unattested"))
            self.assertEqual(
                got["base"],
                _git(self.sb.clone(f"mb-{number}"), "merge-base", "origin/master", head),
            )

        # (3) a dropped card naming a different PR, and (4) an idea card, still refuse.
        for cid, number, status, card_pr in (("c3", 63, "dropped", 99), ("c3", 64, "idea", 64)):
            head, pr_n = disposition(cid, number, status, card_pr)
            with mock.patch.object(mod, "read_pr", return_value=pr_n):
                with self.assertRaises(SystemExit) as cm:
                    mod.take_review(cid, number, head, "reviewer", 1)
            self.assertIn("not declared this claim ready for handoff", str(cm.exception))
            self.assertNotIn(cid, mod.holds())

    def test_take_review_recover_orphaned_undeclared_pr(self) -> None:
        """Stop test (a)-(c): take-review --recover acquires undeclared PRs only off live holds.

        Covers: (a) released, expired and finished-consolidation holds with undeclared head cards
        acquired by a different instance via one CLI command, (b) live producer hold refusal,
        (c) unattested provenance, plus wrong-PR, same-instance, conflict, unadmitted and
        owner-decision guards.
        """
        reviewer = _load_frontier_module(self.sb.clone("recover-reviewer"))

        # (a)+(c) Released producer hold with an undeclared head card (open, no `pr`):
        # ordinary take-review refuses; producer's own checkout refuses --recover;
        # a different instance acquires in one CLI command with unattested provenance.
        author, _, pr = self._released_pr_handoff(
            "c1", status="open", number=71, include_pr=False, release=True
        )
        # Add a non-record implementation file to verify diff paths join owned_paths.
        impl = author / "docs" / "orphan_impl.md"
        impl.write_text("orphan work\n")
        _git(author, "add", str(impl))
        _git(author, "commit", "-m", "add orphan impl")
        _git(author, "push", "-f", "origin", "HEAD:refs/pull/71/head")
        head = _git(author, "rev-parse", "HEAD")
        pr = {**pr, "head": {"sha": head}}

        with mock.patch.object(reviewer, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:
                reviewer.take_review("c1", 71, head, "reviewer", 1)
            self.assertIn("not declared this claim ready for handoff", str(cm.exception))

        own = _load_frontier_module(author)
        with mock.patch.object(own, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:
                own.take_review("c1", 71, head, "reviewer", 1, recover=True)
            self.assertIn("different from the producer", str(cm.exception))

        with mock.patch.object(reviewer, "read_pr", return_value=pr):
            rc = reviewer.main(
                [
                    "frontier",
                    "take-review",
                    "c1",
                    "--pr",
                    "71",
                    "--head",
                    head,
                    "--by",
                    "reviewer",
                    "--hours",
                    "1",
                    "--recover",
                ]
            )
        self.assertEqual(rc, 0)
        got = reviewer.holds()["c1"][1]
        self.assertEqual((got["phase"], got["pr"], got["pr_head"]), ("integration", 71, head))
        self.assertEqual(got["provenance"], "unattested")
        self.assertEqual(got["producer"], "producer")
        self.assertEqual(got["producer_instance"], own.checkout_instance())
        self.assertIn("docs/orphan_impl.md", got["owned_paths"])
        with mock.patch.object(reviewer, "read_pr", return_value=pr):
            self.assertEqual(
                reviewer.main(["frontier", "verify", "c1", "--session", got["session"]]), 0
            )
            # After declaring handoff on a new head, yield + ordinary take-review preserves
            # unattested provenance and producer separation.
            reviewer.yield_review("c1", got["session"])
        card = author / "frontier" / "claims" / "c1.toml"
        card.write_text(
            card.read_text().replace('status = "open"', 'status = "review"\npr = 71', 1)
        )
        _git(author, "commit", "-am", "declare review on recovered PR")
        _git(author, "push", "origin", "HEAD:refs/pull/71/head")
        new_head = _git(author, "rev-parse", "HEAD")
        pr_new = {**pr, "head": {"sha": new_head}}
        with mock.patch.object(reviewer, "read_pr", return_value=pr_new):
            reviewer.take_review("c1", 71, new_head, "reviewer", 1)
        got2 = reviewer.holds()["c1"][1]
        self.assertEqual((got2["pr_head"], got2["provenance"]), (new_head, "unattested"))
        self.assertEqual(got2["producer_instance"], own.checkout_instance())
        # Finish so c1 frees a budget slot for the remaining checks.
        _git(author, "push", "origin", "HEAD:master")
        merged = {**pr_new, "state": "closed", "merged": True, "merge_commit_sha": new_head}
        with mock.patch.object(reviewer, "read_pr", return_value=merged):
            reviewer.finish_review("c1", 71, new_head)

        # (a)+(c) Expired producer hold with an undeclared `idea` head card and stale `needs_louis`
        # (while origin/master is `open` with empty `needs_louis`, mirroring PR #1743).
        author2, _, pr2 = self._released_pr_handoff(
            "c2", status="idea", number=72, include_pr=False, release=False, expire=True
        )
        card2 = author2 / "frontier" / "claims" / "c2.toml"
        card2.write_text(card2.read_text() + '\nneeds_louis = "stale blocker"\n')
        _git(author2, "commit", "-am", "stale needs_louis on undeclared head")
        _git(author2, "push", "-f", "origin", "HEAD:refs/pull/72/head")
        head2 = _git(author2, "rev-parse", "HEAD")
        pr2 = {**pr2, "head": {"sha": head2}}
        with mock.patch.object(reviewer, "read_pr", return_value=pr2):
            with self.assertRaises(SystemExit):
                reviewer.take_review("c2", 72, head2, "reviewer", 1)
            reviewer.take_review("c2", 72, head2, "reviewer", 1, recover=True)
        got_exp = reviewer.holds()["c2"][1]
        self.assertEqual(
            (got_exp["phase"], got_exp["pr"], got_exp["provenance"]),
            ("integration", 72, "unattested"),
        )

        # (a)+(c) Released consolidation hold (like PR #1743 post-#1746) recovers with unattested
        # provenance and merge-base work base.
        author3, head3, pr3 = self._released_pr_handoff(
            "c4", status="idea", number=73, include_pr=False, release=True
        )
        sha3, lease3 = reviewer.holds()["c4"]
        self.assertTrue(
            reviewer.write_lease(
                "c4",
                {
                    **lease3,
                    "purpose": "consolidation",
                    "base": "f" * 40,
                    "owned_paths": [],
                    "mechanisms": [],
                },
                sha3,
                sha3,
            )[0]
        )
        with mock.patch.object(reviewer, "read_pr", return_value=pr3):
            reviewer.take_review("c4", 73, head3, "reviewer", 1, recover=True)
        got_cons = reviewer.holds()["c4"][1]
        self.assertEqual(
            (got_cons["phase"], got_cons["producer"], got_cons["provenance"]),
            ("integration", "unattested", "unattested"),
        )
        self.assertNotIn("purpose", got_cons)

        # (b) Live producer hold with an undeclared head card MUST refuse --recover.
        _, head_live, pr_live = self._released_pr_handoff(
            "c3", status="open", number=74, include_pr=False, release=False, expire=False
        )
        with mock.patch.object(reviewer, "read_pr", return_value=pr_live):
            with self.assertRaises(SystemExit) as cm:
                reviewer.take_review("c3", 74, head_live, "reviewer", 1, recover=True)
            self.assertIn("still held live", str(cm.exception))
        self.assertEqual(reviewer.holds()["c3"][1]["holder"], "producer")
        self.assertIsNone(reviewer.holds()["c3"][1].get("phase"))

        # Release c4 so the 3-slot sandbox budget has room for the remaining subtests
        # (c2 and c3 stay live: 2/3).
        with mock.patch.object(
            reviewer, "read_pr", return_value={**pr3, "state": "closed", "merged": False}
        ):
            reviewer.finish_review("c4", 73, head3, cancelled=True)

        # Wrong-PR head card (explicitly pointing at PR #99) refuses --recover as lineage mismatch.
        author_bad, _, pr_bad = self._released_pr_handoff(
            "run-a", status="review", number=75, include_pr=False, release=True
        )
        bad_card = author_bad / "frontier" / "claims" / "run-a.toml"
        bad_card.write_text(
            bad_card.read_text().replace('status = "review"', 'status = "review"\npr = 99', 1)
        )
        _git(author_bad, "commit", "-am", "wrong pr number")
        _git(author_bad, "push", "-f", "origin", "HEAD:refs/pull/75/head")
        head_bad = _git(author_bad, "rev-parse", "HEAD")
        pr_bad = {**pr_bad, "head": {"sha": head_bad}}
        with mock.patch.object(reviewer, "read_pr", return_value=pr_bad):
            with self.assertRaises(SystemExit) as cm:
                reviewer.take_review("run-a", 75, head_bad, "reviewer", 1, recover=True)
            self.assertIn("names a different PR (#99)", str(cm.exception))

        # Live-hold path conflict: an orphaned PR whose diff edits a path owned by another live
        # hold (run-a owns `bench/workstation-queue.txt`) is refused.
        with mock.patch.object(
            reviewer, "read_pr", return_value={**pr2, "state": "closed", "merged": False}
        ):
            reviewer.finish_review("c2", 72, head2, cancelled=True)
        holder = _load_frontier_module(self.sb.clone("queue-holder"))
        holder.claim("run-a", "queue-holder", 1)
        conflict_author, _, pr_conf = self._released_pr_handoff(
            "c4", status="open", number=76, include_pr=False, release=True
        )
        conflict_file = conflict_author / "bench" / "workstation-queue.txt"
        conflict_file.parent.mkdir(parents=True, exist_ok=True)
        conflict_file.write_text("# conflicting queue edit\n")
        _git(conflict_author, "add", str(conflict_file))
        _git(conflict_author, "commit", "-m", "touch live held path")
        _git(conflict_author, "push", "-f", "origin", "HEAD:refs/pull/76/head")
        head_conf = _git(conflict_author, "rev-parse", "HEAD")
        pr_conf = {**pr_conf, "head": {"sha": head_conf}}
        with mock.patch.object(reviewer, "read_pr", return_value=pr_conf):
            with self.assertRaises(SystemExit) as cm:
                reviewer.take_review("c4", 76, head_conf, "reviewer", 1, recover=True)
            self.assertIn("overlaps another live reservation", str(cm.exception))

    def test_take_review_recover_inherited_merged_open_pr(self) -> None:
        """Stop test (1)-(5): open head card inheriting a verified-merged open trunk PR."""
        seed = self.sb.clone("seed-inherited")
        c1_path = seed / "frontier" / "claims" / "c1.toml"
        c1_path.write_text(
            c1_path.read_text().replace('status = "open"', 'status = "open"\npr = 1743', 1)
        )
        _git(seed, "commit", "-am", "record historical merged intermediate PR 1743 on open c1")
        _git(seed, "push", "origin", "master")

        # Producer claims c1, edits a non-card file leaving status = "open", pr = 1743 unchanged,
        # pushes PR #1903, and releases its hold.
        author = self.sb.clone("author-1903")
        res = self.sb.run_frontier(author, "claim", "c1", "--by", "producer")
        self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
        session = _extract_session(res.stdout)
        (author / "docs" / "c1-work.md").write_text("intermediate work on c1\n")
        _git(author, "add", "docs/c1-work.md")
        _git(author, "commit", "-m", "work on c1 leaving inherited pr=1743")
        _git(author, "push", "origin", "HEAD:refs/pull/1903/head")
        head = _git(author, "rev-parse", "HEAD")
        pr_1903 = {
            "number": 1903,
            "state": "open",
            "merged": False,
            "draft": False,
            "body": "Claim: c1\n\nOrphaned PR inheriting historical pr = 1743.\n",
            "base": {"ref": "master"},
            "head": {"sha": head},
        }
        rel = self.sb.run_frontier(author, "release", "c1", "--session", session)
        self.assertEqual(rel.returncode, 0, rel.stdout + rel.stderr)

        reviewer = _load_frontier_module(self.sb.clone("reviewer-1903"))
        author_mod = _load_frontier_module(author)

        def _pr_lookup(pr_map):
            def _inner(num):
                if num not in pr_map:
                    raise SystemExit(
                        f"cannot read current PR #{num}; refusing integration transition"
                    )
                return pr_map[num]

            return _inner

        merged_1743 = {"number": 1743, "state": "closed", "merged": True}
        open_1743 = {"number": 1743, "state": "open", "merged": False}
        unmerged_1743 = {"number": 1743, "state": "closed", "merged": False}

        # (1a) Ordinary take-review (without --recover) still refuses.
        with mock.patch.object(
            reviewer, "read_pr", side_effect=_pr_lookup({1903: pr_1903, 1743: merged_1743})
        ):
            with self.assertRaises(SystemExit) as cm:
                reviewer.take_review("c1", 1903, head, "reviewer", 1)
            self.assertIn("not declared this claim ready for handoff", str(cm.exception))

        # (2a) Inherited PR #1743 still open -> refused.
        with mock.patch.object(
            reviewer, "read_pr", side_effect=_pr_lookup({1903: pr_1903, 1743: open_1743})
        ):
            with self.assertRaises(SystemExit) as cm:
                reviewer.take_review("c1", 1903, head, "reviewer", 1, recover=True)
            self.assertIn("names a different PR (#1743)", str(cm.exception))

        # (2b) Inherited PR #1743 closed-unmerged -> refused.
        with mock.patch.object(
            reviewer, "read_pr", side_effect=_pr_lookup({1903: pr_1903, 1743: unmerged_1743})
        ):
            with self.assertRaises(SystemExit) as cm:
                reviewer.take_review("c1", 1903, head, "reviewer", 1, recover=True)
            self.assertIn("names a different PR (#1743)", str(cm.exception))

        # (3) Unreadable PR #1743 -> fails closed.
        with mock.patch.object(reviewer, "read_pr", side_effect=_pr_lookup({1903: pr_1903})):
            with self.assertRaises(SystemExit) as cm:
                reviewer.take_review("c1", 1903, head, "reviewer", 1, recover=True)
            self.assertIn("cannot read current PR #1743", str(cm.exception))

        # (5a) Producer's own checkout still refuses --recover even when #1743 is merged.
        with mock.patch.object(
            author_mod, "read_pr", side_effect=_pr_lookup({1903: pr_1903, 1743: merged_1743})
        ):
            with self.assertRaises(SystemExit) as cm:
                author_mod.take_review("c1", 1903, head, "other-name", 1, recover=True)
            self.assertIn("different from the producer", str(cm.exception))

        # (4a) Head card explicitly changing pr to #99 refuses even when #99 is merged.
        author_changed = self.sb.clone("author-changed-pr")
        changed_card = author_changed / "frontier" / "claims" / "c1.toml"
        changed_card.write_text(changed_card.read_text().replace("pr = 1743", "pr = 99", 1))
        _git(author_changed, "commit", "-am", "explicitly change pr to 99")
        _git(author_changed, "push", "origin", "HEAD:refs/pull/1904/head")
        head_changed = _git(author_changed, "rev-parse", "HEAD")
        pr_1904 = {**pr_1903, "number": 1904, "head": {"sha": head_changed}}
        merged_99 = {"number": 99, "state": "closed", "merged": True}
        with mock.patch.object(
            reviewer, "read_pr", side_effect=_pr_lookup({1904: pr_1904, 99: merged_99})
        ):
            with self.assertRaises(SystemExit) as cm:
                reviewer.take_review("c1", 1904, head_changed, "reviewer", 1, recover=True)
            self.assertIn("names a different PR (#99)", str(cm.exception))

        # (4b) Non-open head card (review or dropped) with pr = 1743 refuses even when #1743 is merged.
        for bad_status, pr_num in (("review", 1905), ("dropped", 1906)):
            bad_clone = self.sb.clone(f"author-{bad_status}-1743")
            card = bad_clone / "frontier" / "claims" / "c1.toml"
            card.write_text(
                card.read_text().replace('status = "open"', f'status = "{bad_status}"', 1)
            )
            _git(bad_clone, "commit", "-am", f"set {bad_status} with stale pr=1743")
            _git(bad_clone, "push", "origin", f"HEAD:refs/pull/{pr_num}/head")
            bad_head = _git(bad_clone, "rev-parse", "HEAD")
            bad_pr = {**pr_1903, "number": pr_num, "head": {"sha": bad_head}}
            with mock.patch.object(
                reviewer, "read_pr", side_effect=_pr_lookup({pr_num: bad_pr, 1743: merged_1743})
            ):
                with self.assertRaises(SystemExit) as cm:
                    reviewer.take_review("c1", pr_num, bad_head, "reviewer", 1, recover=True)
                self.assertIn("names a different PR (#1743)", str(cm.exception))

        # (1b) Verified merged PR #1743 -> different instance acquires unattested integration lease.
        with mock.patch.object(
            reviewer, "read_pr", side_effect=_pr_lookup({1903: pr_1903, 1743: merged_1743})
        ):
            reviewer.take_review("c1", 1903, head, "reviewer", 1, recover=True)
        lease = reviewer.holds()["c1"][1]
        self.assertEqual(
            (lease["phase"], lease["pr"], lease["pr_head"]), ("integration", 1903, head)
        )
        self.assertEqual(lease["provenance"], "unattested")

        # Release the integration lease, then test (5b) live producer hold and (4c) non-open trunk.
        with mock.patch.object(
            reviewer, "read_pr", return_value={**pr_1903, "state": "closed", "merged": False}
        ):
            reviewer.finish_review("c1", 1903, head, cancelled=True)

        # (5b) Live producer hold still refuses --recover even with inherited merged pr=1743.
        live_prod = self.sb.clone("live-prod-1903")
        c2_path = seed / "frontier" / "claims" / "c2.toml"
        c2_path.write_text(
            c2_path.read_text().replace('status = "open"', 'status = "open"\npr = 1743', 1)
        )
        _git(seed, "commit", "-am", "record historical merged pr 1743 on open c2")
        _git(seed, "push", "origin", "master")
        _git(live_prod, "pull", "--ff-only", "origin", "master")
        res2 = self.sb.run_frontier(live_prod, "claim", "c2", "--by", "producer")
        self.assertEqual(res2.returncode, 0, res2.stdout + res2.stderr)
        (live_prod / "docs" / "c2-live.md").write_text("live work\n")
        _git(live_prod, "add", "docs/c2-live.md")
        _git(live_prod, "commit", "-m", "live work on c2")
        _git(live_prod, "push", "origin", "HEAD:refs/pull/1907/head")
        head_live = _git(live_prod, "rev-parse", "HEAD")
        pr_1907 = {**pr_1903, "number": 1907, "body": "Claim: c2\n", "head": {"sha": head_live}}
        with mock.patch.object(
            reviewer, "read_pr", side_effect=_pr_lookup({1907: pr_1907, 1743: merged_1743})
        ):
            with self.assertRaises(SystemExit) as cm:
                reviewer.take_review("c2", 1907, head_live, "reviewer", 1, recover=True)
            self.assertIn("still held live", str(cm.exception))

        # (4c) Non-open trunk card (review with pr = 1743) refuses even when #1743 is merged.
        c1_path.write_text(c1_path.read_text().replace('status = "open"', 'status = "review"', 1))
        _git(seed, "commit", "-am", "set trunk c1 to review with pr=1743")
        _git(seed, "push", "origin", "master")
        with mock.patch.object(
            reviewer, "read_pr", side_effect=_pr_lookup({1903: pr_1903, 1743: merged_1743})
        ):
            with self.assertRaises(SystemExit) as cm:
                reviewer.take_review("c1", 1903, head, "reviewer", 1, recover=True)
            self.assertIn("names a different PR (#1743)", str(cm.exception))

    def test_resume_released_pr_claim_respects_reservation_limit_and_cas_race(self) -> None:
        """Resuming a released PR consumes a slot, refuses at capacity, and serializes via CAS."""
        _, head, pr = self._released_pr_handoff("run-a", status="open", number=42)
        seed = self.sb.clone("filler")
        sessions = {}
        for cid in ("c1", "c2", "c3"):
            res = self.sb.run_frontier(seed, "claim", cid, "--by", "filler")
            self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
            sessions[cid] = _extract_session(res.stdout)

        # At 3/3 live holds, resuming a released lease MUST fail.
        mod = _load_frontier_module(self.sb.clone("reviewer"))
        with mock.patch.object(mod, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:
                mod.take_review("run-a", 42, head, "reviewer", 1)
            self.assertIn("capacity", str(cm.exception))
        self.assertTrue(mod.holds()["run-a"][1]["released"])
        self.assertEqual(sum(mod.live(v) for _, v in mod.holds().values()), 3)

        # Free one slot (2/3 live) and race take_review(run-a) against claim(c4) on the last slot.
        rel = self.sb.run_frontier(seed, "release", "c3", "--session", sessions["c3"])
        self.assertEqual(rel.returncode, 0, rel.stdout + rel.stderr)

        rev_mod = _load_frontier_module(self.sb.clone("racer-review"))
        clm_mod = _load_frontier_module(self.sb.clone("racer-claim"))
        barrier = threading.Barrier(2)

        def run_take_review() -> bool:
            original = rev_mod.write_lease

            def write(*args):
                barrier.wait(timeout=10)
                return original(*args)

            with (
                mock.patch.object(rev_mod, "read_pr", return_value=pr),
                mock.patch.object(rev_mod, "write_lease", side_effect=write),
            ):
                try:
                    rev_mod.take_review("run-a", 42, head, "reviewer", 1)
                    return True
                except SystemExit:
                    return False

        def run_claim() -> bool:
            original = clm_mod.write_lease

            def write(*args):
                barrier.wait(timeout=10)
                return original(*args)

            with mock.patch.object(clm_mod, "write_lease", side_effect=write):
                try:
                    clm_mod.claim("c4", "contender", 1)
                    return True
                except SystemExit:
                    return False

        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            f1 = pool.submit(run_take_review)
            f2 = pool.submit(run_claim)
            results = [f1.result(), f2.result()]
        self.assertEqual(sum(results), 1)
        self.assertEqual(sum(mod.live(v) for _, v in mod.holds().values()), 3)

    def test_resume_released_pr_claim_refuses_overlapping_live_holds(self) -> None:
        """Resuming a released PR never bypasses an overlapping path or mechanism live hold."""
        _, head, pr = self._released_pr_handoff("run-a", status="open", number=42)
        other = self.sb.clone("other")
        mod = _load_frontier_module(self.sb.clone("reviewer"))

        for blocker in ("run-b", "run-parent", "same-mech"):
            res = self.sb.run_frontier(other, "claim", blocker, "--by", "other")
            self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
            session = _extract_session(res.stdout)
            with mock.patch.object(mod, "read_pr", return_value=pr):
                with self.assertRaises(SystemExit) as cm:
                    mod.take_review("run-a", 42, head, "reviewer", 1)
                self.assertIn("overlaps another live reservation", str(cm.exception))
            self.assertTrue(mod.holds()["run-a"][1]["released"])
            rel = self.sb.run_frontier(other, "release", blocker, "--session", session)
            self.assertEqual(rel.returncode, 0, rel.stdout + rel.stderr)

        # A disjoint sibling path does NOT block resuming the released PR.
        res = self.sb.run_frontier(other, "claim", "run-sibling", "--by", "other")
        self.assertEqual(res.returncode, 0, res.stdout + res.stderr)
        with mock.patch.object(mod, "read_pr", return_value=pr):
            mod.take_review("run-a", 42, head, "reviewer", 1)
        self.assertFalse(mod.holds()["run-a"][1]["released"])
        self.assertEqual(mod.holds()["run-a"][1]["phase"], "integration")


class TestPresence(unittest.TestCase):
    """Frozen fixtures for claim agent-presence: observational presence, apart from leases."""

    def setUp(self) -> None:
        """Create a fresh isolated remote per test."""
        self._td = tempfile.TemporaryDirectory(prefix="frontier-presence-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))

    def tearDown(self) -> None:
        """Remove temporary directories after each test."""
        self._td.cleanup()

    def _refs(self, prefix: str = "refs/heads/presence/") -> dict[str, str]:
        """{ref: sha} on the bare remote under `prefix`."""
        out = _git(self.sb.remote, "for-each-ref", "--format=%(objectname) %(refname)", prefix)
        return {ref: sha for sha, ref in (line.split() for line in out.splitlines())}

    def _record(self, ref: str) -> dict:
        """The presence record a remote ref holds."""
        import tomllib

        return tomllib.loads(_git(self.sb.remote, "show", f"{ref}:presence.toml"))

    def _arrive(self, repo: pathlib.Path, family: str = "agent", *extra: str):
        """Run `arrive` in `repo`, asserting success."""
        r = self.sb.run_frontier(repo, "arrive", "--as", family, *extra)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        return r

    def _push_raw(self, repo: pathlib.Path, ref: str, body: str) -> str:
        """Publish an arbitrary presence.toml on `ref` (a malformed or forged record)."""
        blob = subprocess.run(
            ["git", "-C", str(repo), "hash-object", "-w", "--stdin"],
            input=body,
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
        tree = subprocess.run(
            ["git", "-C", str(repo), "mktree"],
            input=f"100644 blob {blob}\tpresence.toml\n",
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
        sha = _git(repo, "commit-tree", tree, "-m", "raw")
        _git(repo, "push", "-q", "origin", f"{sha}:{ref}")
        return sha

    def test_concurrent_independent_instances_publish_separate_records(self) -> None:
        """Instances arriving at once each get their own ref and are counted as fresh."""
        clones = [self.sb.clone(f"inst-{i}") for i in range(4)]
        barrier = threading.Barrier(len(clones))

        def go(repo):
            barrier.wait()
            return self.sb.run_frontier(repo, "arrive", "--as", "agent", "--can", "shell")

        with concurrent.futures.ThreadPoolExecutor(max_workers=len(clones)) as pool:
            results = list(pool.map(go, clones))
        for r in results:
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        refs = self._refs()
        self.assertEqual(len(refs), 4)
        self.assertEqual(len({ref.rsplit("/", 1)[1] for ref in refs}), 4)
        pop = self.sb.run_frontier(clones[0], "population").stdout
        self.assertIn("4 fresh", pop)
        self.assertIn("live reservations (hold/*, not instances): 0", pop)

    def test_repeat_arrival_and_touch_keep_one_instance_and_throttle(self) -> None:
        """Re-arrival reuses the instance; unchanged touches are throttled; changes are pushed."""
        a = self.sb.clone("a")
        self._arrive(a, "agent", "--can", "shell")
        self._arrive(a, "agent", "--can", "shell,rust")
        refs = self._refs()
        self.assertEqual(len(refs), 1)
        ((ref, sha),) = refs.items()
        self.assertEqual(self._record(ref)["capabilities"], ["rust", "shell"])
        r = self.sb.run_frontier(a, "touch")
        self.assertEqual(r.returncode, 0)
        self.assertIn("throttled", r.stdout)
        self.assertEqual(self._refs()[ref], sha, "an unchanged touch must not write")
        r = self.sb.run_frontier(a, "touch", "--state", "active")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        new = self._refs()[ref]
        self.assertNotEqual(new, sha)
        self.assertEqual(_git(self.sb.remote, "rev-parse", f"{new}^"), sha, "fast-forward chain")
        self.assertEqual(self._record(ref)["state"], "active")
        mod = _load_frontier_module(a)
        later = mod.now() + mod.PRESENCE_THROTTLE + dt.timedelta(minutes=1)
        with mock.patch.object(mod, "now", return_value=later):
            ok, _ = mod.presence_touch()
        self.assertTrue(ok, "an unchanged record is re-pushed after the throttle interval")

    def test_instance_is_stable_across_claim_transfers_and_distinct_from_session(self) -> None:
        """Claim, release and a different claim keep one instance; lease sessions are not in it."""
        a = self.sb.clone("a")
        self._arrive(a, "agent", "--can", "shell,workflow-dispatch")
        (ref,) = self._refs()
        instance = self._record(ref)["instance"]
        r = self.sb.run_frontier(a, "claim", "c1", "--by", "agent")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        session = _extract_session(r.stdout)
        rec = self._record(ref)
        self.assertEqual((rec["state"], rec["claim"], rec["instance"]), ("active", "c1", instance))
        self.assertNotEqual(session, instance)
        body = _git(self.sb.remote, "show", f"{ref}:presence.toml")
        self.assertNotIn(session, body)
        self.assertEqual(
            set(rec),
            {
                "schema",
                "participant",
                "instance",
                "state",
                "claim",
                "capabilities",
                "started",
                "last_seen",
            },
        )
        r = self.sb.run_frontier(a, "release", "c1", "--session", session)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        rec = self._record(ref)
        self.assertEqual((rec["state"], rec["claim"], rec["instance"]), ("idle", "", instance))
        r = self.sb.run_frontier(a, "claim", "c2", "--by", "agent")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self._record(ref)["claim"], "c2")
        self.assertEqual(list(self._refs()), [ref], "one instance, one ref, across claims")

    def test_optional_capabilities_and_input_bounds(self) -> None:
        """Capabilities may be absent; unsafe family, capability or state values are refused."""
        a = self.sb.clone("a")
        self._arrive(a, "agent")
        (ref,) = self._refs()
        self.assertEqual(self._record(ref)["capabilities"], [])
        for bad in (
            ["--as", "../evil"],
            ["--as", "Agent"],
            ["--as", "a" * 40],
            ["--as", "ok", "--can", "Shell"],
            ["--as", "ok", "--state", "departed"],
            ["--as", "ok", "--can", ",".join(f"c{i}" for i in range(17))],
        ):
            r = self.sb.run_frontier(a, "arrive", *bad)
            self.assertNotEqual(r.returncode, 0, bad)
        self.assertEqual(list(self._refs()), [ref])

    def test_population_separates_instances_from_parked_and_released_holds(self) -> None:
        """Reservations are counted apart from instances, parked included, released excluded."""
        a = self.sb.clone("a")
        b = self.sb.clone("b")
        self._arrive(a, "agent")
        r = self.sb.run_frontier(b, "claim", "c1", "--by", "other")  # b never arrives
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        session = _extract_session(r.stdout)
        mod = _load_frontier_module(b)
        sha, lease = mod.holds()["c2"] if "c2" in mod.holds() else (None, None)
        parked = {
            "id": "c2",
            "holder": "x",
            "session": "abcdef012345",
            "phase": "parked",
            "pr": 7,
            "pr_head": "0" * 40,
            "claimed_at": mod.now().isoformat(),
            "expires": mod.now().isoformat(),
            "owned_paths": [],
            "mechanisms": [],
            "base": "",
            "released": False,
        }
        ok, out = mod.write_lease("c2", parked, sha, sha)
        self.assertTrue(ok, out)
        pop = self.sb.run_frontier(a, "population").stdout
        self.assertIn("1 fresh", pop)
        self.assertIn("live reservations (hold/*, not instances): 2 (1 parked, 1 work)", pop)
        self.sb.run_frontier(b, "release", "c1", "--session", session)
        pop = self.sb.run_frontier(a, "population").stdout
        self.assertIn("live reservations (hold/*, not instances): 1 (1 parked)", pop)
        self.assertIn("1 fresh", pop)

    def test_graceful_departure_then_new_instance(self) -> None:
        """Departure publishes a departed record; the next arrival is a new instance."""
        a = self.sb.clone("a")
        self._arrive(a)
        (ref,) = self._refs()
        r = self.sb.run_frontier(a, "depart")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self._record(ref)["state"], "departed")
        self.assertIn("1 departed", self.sb.run_frontier(a, "population").stdout)
        r = self.sb.run_frontier(a, "touch")
        self.assertNotEqual(r.returncode, 0, "a departed checkout has nothing to refresh")
        self._arrive(a)
        self.assertEqual(len(self._refs()), 2)

    def test_stale_records_are_unknown_not_dead_and_old_ones_are_pruned(self) -> None:
        """Age past the TTL reads as stale/unknown; only long-stale or departed records prune."""
        a = self.sb.clone("a")
        b = self.sb.clone("b")
        self._arrive(a)
        (ref_a,) = self._refs()
        mod = _load_frontier_module(b)
        t3 = mod.now() + dt.timedelta(hours=3)
        with mock.patch.object(mod, "now", return_value=t3):
            lines = "\n".join(mod.presence_population())
        self.assertIn("0 fresh", lines)
        self.assertIn("1 stale or unknown", lines)
        self.assertNotIn("dead", lines)
        with mock.patch.object(mod, "now", return_value=t3):
            self.assertEqual(mod.presence_prune(), 0, "3 h stale is not prunable")
        t8 = mod.now() + dt.timedelta(days=8)
        with mock.patch.object(mod, "now", return_value=t8):
            lines = "\n".join(mod.presence_population())
            self.assertIn("1 expired (unseen 7+ days)", lines)
            self.assertIn("0 stale or unknown", lines)
            rec, (ok, _) = mod.presence_arrive("agent", [])
            self.assertTrue(ok)
        refs = self._refs()
        self.assertNotIn(ref_a, refs, "an 8-day-old record is pruned on another's arrival")
        self.assertEqual(len(refs), 1)
        # Bounded: at most PRESENCE_PRUNE_MAX deletions per write.
        for i in range(5):
            self._arrive(self.sb.clone(f"old-{i}"))
        t16 = mod.now() + dt.timedelta(days=16)
        with mock.patch.object(mod, "now", return_value=t16):
            self.assertEqual(mod.presence_prune(), mod.PRESENCE_PRUNE_MAX)

    def test_malformed_records_are_reported_never_trusted_or_deleted(self) -> None:
        """Bad TOML, wrong keys, ref/record mismatch and oversized records count as malformed."""
        a = self.sb.clone("a")
        good = {
            "schema": 1,
            "participant": "agent",
            "instance": "0123456789abcdef",
            "state": "active",
            "claim": "",
            "capabilities": [],
            "started": "2026-11-27T00:00:00+00:00",
            "last_seen": "2026-11-27T00:00:00+00:00",
        }
        mod = _load_frontier_module(a)
        self._push_raw(a, "refs/heads/presence/agent/zzzz", "not = [toml")
        self._push_raw(
            a,
            "refs/heads/presence/agent/0123456789abcdef",
            mod.presence_body(good) + 'session = "secret"\n',
        )
        self._push_raw(a, "refs/heads/presence/other/0123456789abcdef", mod.presence_body(good))
        self._push_raw(
            a,
            "refs/heads/presence/agent/fedcba9876543210",
            mod.presence_body({**good, "instance": "fedcba9876543210"}) + "#" * 4096 + "\n",
        )
        self._push_raw(a, "refs/heads/presence/flat", mod.presence_body(good))
        self._push_raw(
            a, "refs/heads/presence/agent/1111111111111111", "a = " + "[" * 1020 + "]" * 1020 + "\n"
        )  # RecursionError in tomllib
        self._push_raw(
            a,
            "refs/heads/presence/agent/2222222222222222",
            mod.presence_body({**good, "instance": "2222222222222222"}).replace(
                "schema = 1", "schema = true"
            ),
        )
        self._push_raw(
            a,
            "refs/heads/presence/agent/3333333333333333",
            mod.presence_body({**good, "instance": "3333333333333333"}).replace(
                'claim = ""', "claim = false"
            ),
        )
        # presence.toml as a tree, sorting first: must not desynchronise later records.
        sub = subprocess.run(
            ["git", "-C", str(a), "mktree"], input="", capture_output=True, text=True, check=True
        ).stdout.strip()
        blob = subprocess.run(
            ["git", "-C", str(a), "hash-object", "-w", "--stdin"],
            input="x" * 300,
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
        inner = subprocess.run(
            ["git", "-C", str(a), "mktree"],
            input=f"100644 blob {blob}\tz\n040000 tree {sub}\ty\n",
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
        tree = subprocess.run(
            ["git", "-C", str(a), "mktree"],
            input=f"040000 tree {inner}\tpresence.toml\n",
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
        _git(
            a,
            "push",
            "-q",
            "origin",
            f"{_git(a, 'commit-tree', tree, '-m', 'tree')}:refs/heads/presence/aaa/0000000000000000",
        )
        ok_ref = "refs/heads/presence/zzz/4444444444444444"
        self._push_raw(
            a,
            ok_ref,
            mod.presence_body(
                {
                    **good,
                    "participant": "zzz",
                    "instance": "4444444444444444",
                    "last_seen": mod.now().isoformat(),
                }
            ),
        )
        lines = "\n".join(mod.presence_population())
        self.assertIn("9 malformed", lines)
        self.assertIn("1 fresh", lines, "a record after a hostile one is still read correctly")
        self.assertIn("zzz/44444444", lines)
        buf = io.StringIO()
        with (
            contextlib.redirect_stdout(buf),
            mock.patch.object(mod, "read_open_prs", return_value=([], None)),
        ):
            mod.brief({"shell"})
        self.assertIn("9 malformed", buf.getvalue())
        with mock.patch.object(mod, "presence_records", side_effect=RecursionError):
            self.assertIn("unknown (error", mod.presence_population()[0])
        t = mod.now() + dt.timedelta(days=30)
        with mock.patch.object(mod, "now", return_value=t):
            self.assertEqual(mod.presence_prune(), 1, "only the well-formed record is pruned")
        self.assertEqual(len(self._refs()), 9)

    def test_unavailable_remote_and_refused_presence_never_block_claim_work(self) -> None:
        """Presence failure is reported; claims still succeed and population says unknown."""
        a = self.sb.clone("a")
        self._arrive(a)
        hook = self.sb.remote / "hooks" / "pre-receive"
        hook.write_text(
            '#!/bin/sh\nwhile read old new ref; do case "$ref" in refs/heads/presence/*)'
            " echo refused >&2; exit 1;; esac; done\nexit 0\n"
        )
        hook.chmod(0o755)
        r = self.sb.run_frontier(a, "claim", "c1", "--by", "agent")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("acquired c1", r.stdout)
        self.assertIn("presence not refreshed", r.stderr)
        b = self.sb.clone("b")
        _git(b, "remote", "set-url", "origin", str(self.sb.tmp / "missing.git"))
        mod = _load_frontier_module(b)
        lines = mod.presence_population()
        self.assertIn("unknown (origin unavailable)", lines[0])
        with mock.patch.object(mod, "presence_touch", side_effect=RuntimeError("boom")):
            mod.presence_checkpoint("active", "c1")  # never raises

    def test_cleanup_racing_refresh_cannot_delete_a_refreshed_record(self) -> None:
        """Cleanup deletes by exact SHA, so a refresh in between survives; a pruned record returns."""
        a = self.sb.clone("a")
        b = self.sb.clone("b")
        self._arrive(a)
        (ref,) = self._refs()
        pruner = _load_frontier_module(b)
        t8 = pruner.now() + dt.timedelta(days=8)
        with mock.patch.object(pruner, "now", return_value=t8):
            snapshot = pruner.presence_records()
        r = self.sb.run_frontier(a, "touch", "--state", "active")  # refresh lands first
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        refreshed = self._refs()[ref]
        with (
            mock.patch.object(pruner, "now", return_value=t8),
            mock.patch.object(pruner, "presence_records", return_value=snapshot),
        ):
            self.assertEqual(pruner.presence_prune(), 0)
        self.assertEqual(self._refs()[ref], refreshed)
        # Prune wins the other way round: the owner's next refresh recreates its record.
        with mock.patch.object(pruner, "now", return_value=t8 + dt.timedelta(days=8)):
            self.assertEqual(pruner.presence_prune(), 1)
        self.assertNotIn(ref, self._refs())
        r = self.sb.run_frontier(a, "touch", "--state", "idle")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self._record(ref)["state"], "idle")

    def test_presence_leaves_admission_holds_and_scheduling_unchanged(self) -> None:
        """No epoch mutation, no hold refs, no slot use, and an unarrived client writes nothing."""
        a = self.sb.clone("a")
        b = self.sb.clone("b")
        r = self.sb.run_frontier(b, "claim", "c3", "--by", "b")  # creates the admission epoch
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self._refs(), {}, "a client that never arrived publishes nothing")
        before = (self._refs("refs/heads/frontier-admission"), self._refs("refs/heads/hold/"))
        mod_b = _load_frontier_module(b)
        buf = io.StringIO()
        with (
            contextlib.redirect_stdout(buf),
            mock.patch.object(mod_b, "read_open_prs", return_value=([], None)),
        ):
            mod_b.brief({"shell"})
        take_before = buf.getvalue().split("## What you can take", 1)[1].split("##", 1)[0]
        for i in range(6):
            self._arrive(self.sb.clone(f"p{i}"), "agent", "--state", "active")
        self._arrive(a)
        self.sb.run_frontier(a, "touch", "--state", "active", "--claim", "c4")
        self.sb.run_frontier(a, "depart")
        after = (self._refs("refs/heads/frontier-admission"), self._refs("refs/heads/hold/"))
        self.assertEqual(before, after)
        buf = io.StringIO()
        with (
            contextlib.redirect_stdout(buf),
            mock.patch.object(mod_b, "read_open_prs", return_value=([], None)),
        ):
            mod_b.brief({"shell"})
        out = buf.getvalue()
        self.assertEqual(out.split("## What you can take", 1)[1].split("##", 1)[0], take_before)
        self.assertIn("6 fresh", out.split("## Population", 1)[1])
        self.assertIn("1 departed", out.split("## Population", 1)[1])
        # A presence claiming c4 does not reserve it: another agent can still claim c4.
        r = self.sb.run_frontier(b, "claim", "c4", "--by", "b")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)


class TestWorkstationPressure(unittest.TestCase):
    """Frozen fixtures for `workstation-pressure` (eight stop_test scenarios + #1086 handoff)."""

    def setUp(self) -> None:
        """Create an isolated temporary frontier sandbox for each pressure test."""
        self._td = tempfile.TemporaryDirectory(prefix="frontier-wp-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))

    def tearDown(self) -> None:
        """Remove the temporary frontier sandbox."""
        self._td.cleanup()

    def _reset_claims(
        self, claims: dict[str, str], *, queue_text: str = "# repo: lmmx/mibz2\n"
    ) -> None:
        """Replace sandbox claims and workstation queue on `origin/master`."""
        seed = self.sb.seed
        cdir = seed / "frontier" / "claims"
        for existing in list(cdir.glob("*.toml")):
            existing.unlink()
        for cid, body in claims.items():
            (cdir / f"{cid}.toml").write_text(body)
        (seed / "bench" / "workstation-queue.txt").write_text(queue_text)
        _git(seed, "add", "-A", "frontier/claims", "bench/workstation-queue.txt")
        _git(seed, "commit", "-m", "configure workstation-pressure fixture")
        _git(seed, "push", "origin", "master")

    def _publish_evidence(
        self,
        bundles: dict[str, str | dict | None],
        *,
        message: str = "evidence: fixture/run-20261127T000000Z",
    ) -> str:
        """Create or advance orphan `origin/evidence` with `.tar.gz` bundles.

        A string value is written as `commit.txt`; a dict as `provenance.json`.
        """
        seed = self.sb.seed
        index = self.sb.tmp / f"ev-index-{secrets_counter[0]}"
        secrets_counter[0] += 1
        env = {**os.environ, **GIT_ENV, "GIT_INDEX_FILE": str(index)}
        for rel_path, commit_sha in bundles.items():
            stamp = pathlib.PurePosixPath(rel_path).name.removesuffix(".tar.gz")
            buf = io.BytesIO()
            with tarfile.open(fileobj=buf, mode="w:gz") as tf:
                if isinstance(commit_sha, dict):
                    data = json.dumps(commit_sha).encode()
                    ti = tarfile.TarInfo(name=f"{stamp}/provenance.json")
                    ti.size = len(data)
                    tf.addfile(ti, io.BytesIO(data))
                elif commit_sha is not None:
                    data = f"{commit_sha}\n".encode()
                    ti = tarfile.TarInfo(name=f"{stamp}/commit.txt")
                    ti.size = len(data)
                    tf.addfile(ti, io.BytesIO(data))
            blob = (
                subprocess.run(
                    ["git", "-C", str(seed), "hash-object", "-w", "--stdin"],
                    input=buf.getvalue(),
                    capture_output=True,
                    check=True,
                    env=env,
                )
                .stdout.decode()
                .strip()
            )
            _git(seed, "update-index", "--add", "--cacheinfo", f"100644,{blob},{rel_path}", env=env)
        tree = _git(seed, "write-tree", env=env)
        if index.exists():
            index.unlink()
        parent_res = subprocess.run(
            [
                "git",
                "-C",
                str(seed),
                "rev-parse",
                "-q",
                "--verify",
                "refs/remotes/origin/evidence^{commit}",
            ],
            capture_output=True,
            text=True,
        )
        parent = parent_res.stdout.strip() if parent_res.returncode == 0 else ""
        args = ["commit-tree", tree, "-m", message]
        if parent:
            args += ["-p", parent]
        ev_sha = _git(seed, *args)
        _git(seed, "push", "origin", f"{ev_sha}:refs/heads/evidence")
        _git(seed, "fetch", "-q", "origin", "+refs/heads/evidence:refs/remotes/origin/evidence")
        return ev_sha

    def _tag_ready(self, recipe: str, sha: str, *, hold: bool = False) -> None:
        ref = f"refs/tags/{'hold' if hold else 'ready'}/{recipe}"
        _git(self.sb.seed, "push", "-f", "origin", f"{sha}:{ref}")

    def _run_brief_and_status(
        self, repo: pathlib.Path, *, can: set[str] | None = None, prs=None, pr_error=None
    ):
        mod = _load_frontier_module(repo)
        pr_val = ([], None) if (prs is None and pr_error is None) else (prs, pr_error)
        with mock.patch.object(mod, "read_open_prs", return_value=pr_val):
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                mod.brief(can or set())
            brief_out = buf.getvalue()
            status_out = mod.render()
        return brief_out, status_out

    # Scenario 1: verified empty/drained queue with eligible candidate
    def test_wp1_verified_empty_and_drained_queue_elevates_shortest_path_without_mutating_priorities(
        self,
    ) -> None:
        """Empty or drained repo queue derives effective P1 for shortest eligible path; TOML unchanged."""
        master_sha = _git(self.sb.seed, "rev-parse", "HEAD")
        self._reset_claims(
            {
                "other-p2": _claim_toml("other-p2", kind="probe", priority=2),
                "ws-build": _claim_toml(
                    "ws-build",
                    kind="build",
                    zone="striated",
                    priority=3,
                    needs=["shell", "rust"],
                    owned_paths=["src/open/endpoint.rs"],
                    done_when="Prototype PR and i9-10900K workstation registration ready.",
                ),
                "ws-run": _claim_toml(
                    "ws-run",
                    kind="run",
                    zone="striated",
                    priority=2,
                    needs=["shell", "rust"],
                    owned_paths=["bench/workstation-queue.txt"],
                    done_when="Queue frozen workstation recipe and read bundle.",
                ),
                "ws-review": _claim_toml(
                    "ws-review",
                    kind="build",
                    zone="striated",
                    priority=2,
                    needs=["shell", "rust"],
                    owned_paths=["src/huff.rs"],
                    done_when="Frozen workstation registration and i9 evidence bundle.",
                ),
            },
            queue_text="# repo: lmmx/mibz2\nbench-old bench/old already ran\n",
        )
        self._tag_ready("bench-old", master_sha)
        self._publish_evidence(
            {"old/run-20261126T133034Z.tar.gz": master_sha},
            message="evidence: old/run-20261126T133034Z",
        )

        reader = self.sb.clone("reader-wp1")
        before_toml = {
            p.name: p.read_text() for p in sorted((reader / "frontier" / "claims").glob("*.toml"))
        }
        pr_review = {
            "number": 1053,
            "body": "Claim: ws-review\n\nReady for review.",
            "head": {"sha": "c" * 40},
            "base": {"ref": "master"},
            "state": "open",
            "draft": False,
        }
        brief_out, status_out = self._run_brief_and_status(
            reader, can={"shell", "rust"}, prs=[pr_review]
        )

        # Pressure active, physical i9 unknown, review PR surfaced first in shortest path
        self.assertIn("## Workstation replenishment pressure", brief_out)
        self.assertIn("Repository queue: starved", brief_out)
        self.assertIn("Physical i9 state: unknown", brief_out)
        self.assertIn("Replenishment pressure: active", brief_out)
        pressure_sec = brief_out.split("## Workstation replenishment pressure", 1)[1].split(
            "##", 1
        )[0]
        self.assertLess(pressure_sec.index("ws-review"), pressure_sec.index("ws-run"))
        self.assertLess(pressure_sec.index("ws-run"), pressure_sec.index("ws-build"))

        # `What you can take` elevates ws-run (Tier 1) and ws-build (Tier 2) ahead of other-p2
        take_sec = brief_out.split("## What you can take", 1)[1].split("##", 1)[0]
        self.assertIn("ws-run", take_sec)
        self.assertIn("ws-build", take_sec)
        self.assertIn("P1 effective, declared P2", take_sec)
        self.assertIn("P1 effective, declared P3", take_sec)
        self.assertNotIn("**ws-review**", take_sec)  # pending PR, not new claim
        self.assertLess(take_sec.index("**ws-run**"), take_sec.index("**ws-build**"))
        self.assertLess(take_sec.index("**ws-build**"), take_sec.index("**other-p2**"))

        # `status` explains the signal clearly
        self.assertIn("## Workstation replenishment pressure", status_out)
        self.assertIn("Repository queue: starved", status_out)
        self.assertIn("Physical i9 state: unknown", status_out)
        self.assertIn("Replenishment pressure: active", status_out)

        # Declared priorities in claim TOML files are byte-for-byte unchanged; no holds/tags mutated
        after_toml = {
            p.name: p.read_text() for p in sorted((reader / "frontier" / "claims").glob("*.toml"))
        }
        self.assertEqual(before_toml, after_toml)

    # Regression (integration review of #1093): newer recipes record the run in provenance.json
    def test_wp_provenance_json_counts_as_archived_evidence(self) -> None:
        """A bundle's provenance.json `recipe`/`head` marks the tagged run as evidenced; `source` does not."""
        old_sha = _git(self.sb.seed, "rev-parse", "HEAD")
        self._reset_claims(
            {"other-p2": _claim_toml("other-p2", kind="probe", priority=2)},
            queue_text="# repo: lmmx/mibz2\nbench-a bench/a run a\nbench-b bench/b run b\n",
        )
        new_sha = _git(self.sb.seed, "rev-parse", "HEAD")
        self._tag_ready("bench-a", old_sha)
        self._tag_ready("bench-b", new_sha)
        self._publish_evidence(
            {
                "a/run-20261127T135104Z.tar.gz": {"recipe": old_sha, "source": new_sha},
                "b/run-20261127T172728Z.tar.gz": {"head": new_sha, "head_src_tree": old_sha},
            },
            message="evidence: provenance bundles",
        )
        reader = self.sb.clone("reader-prov")
        mod = _load_frontier_module(reader)
        state = mod.read_workstation_queue_state(fetch=True)
        self.assertEqual(state["state"], "starved", state)

        # A provenance file naming the tagged commit only as a source/base is not evidence of the run.
        self._publish_evidence(
            {
                "a/run-20261127T135104Z.tar.gz": {"recipe": old_sha, "source": new_sha},
                "b/run-20261127T172728Z.tar.gz": {"head": old_sha, "source": new_sha},
            },
            message="evidence: provenance source only",
        )
        state = mod.read_workstation_queue_state(fetch=True)
        self.assertEqual(state["state"], "replenished", state)
        self.assertEqual([r for r, _ in state["runnable"]], ["bench-b"])

    # queue-sensor-tail-window: an insertion ahead of the watermark, beyond the last-three tail
    def _dated_commit(self, when: str) -> str:
        """Push an empty commit to sandbox master with a fixed committer date; return its SHA."""
        env = {"GIT_COMMITTER_DATE": when, "GIT_AUTHOR_DATE": when}
        _git(self.sb.seed, "commit", "--allow-empty", "-m", f"fixture at {when}", env=env)
        _git(self.sb.seed, "push", "origin", "master")
        return _git(self.sb.seed, "rev-parse", "HEAD")

    def _tail_window_fixture(self, *, release_tag: bool) -> None:
        """Five ready entries: one tagged before the release, then an unevidenced one fourth from the end."""
        old_sha = self._dated_commit("2026-11-19T10:00:00Z")
        tag_sha = self._dated_commit("2026-11-29T00:04:00Z")
        if release_tag:
            _git(self.sb.seed, "push", "origin", f"{tag_sha}:refs/tags/v0.5.19")
        new_sha = self._dated_commit("2026-11-29T12:00:00Z")
        self._reset_claims(
            {"other-p2": _claim_toml("other-p2", kind="probe", priority=2)},
            queue_text=(
                "# repo: lmmx/mibz2\n"
                "bench-old bench/old queued 19 November, bundle lost its commit\n"
                "bench-x bench/x inserted ahead of runs already done\n"
                "bench-a bench/a ran\nbench-b bench/b ran\nbench-c bench/c ran\n"
            ),
        )
        self._tag_ready("bench-old", old_sha)
        for recipe in ("bench-x", "bench-a", "bench-b", "bench-c"):
            self._tag_ready(recipe, new_sha)
        self._publish_evidence(
            {f"{r}/run-20261129T13000{i}Z.tar.gz": new_sha for i, r in enumerate("abc")},
            message="evidence: a b c",
        )

    def test_tail_window_counts_insertion_ahead_of_watermark_since_release(self) -> None:
        """(1) 423eee replay: unevidenced entry fourth from the end is runnable; (2) pre-release entry is not."""
        self._tail_window_fixture(release_tag=True)
        mod = _load_frontier_module(self.sb.clone("reader-tail"))
        state = mod.read_workstation_queue_state(fetch=True)
        self.assertEqual(state["state"], "replenished", state["reason"])
        self.assertEqual([r for r, _ in state["runnable"]], ["bench-x"])

    def test_tail_window_without_release_tag_keeps_tail_bound(self) -> None:
        """(4) With no release tag to bound by, only the last-three tail is scanned, as before."""
        self._tail_window_fixture(release_tag=False)
        mod = _load_frontier_module(self.sb.clone("reader-tail-notag"))
        state = mod.read_workstation_queue_state(fetch=True)
        self.assertEqual(state["state"], "starved", state["reason"])

    # queue-sensor-missing-ready-objects: ready commits on unmerged recipe branches are absent
    # from a master-only single-branch clone (incident 2026-11-30T175145Z-aedfd9).
    def _branch_commit(self, branch: str, when: str) -> str:
        """Push a commit dated `when` to origin `branch` only (never master); return its SHA."""
        env = {**os.environ, **GIT_ENV, "GIT_COMMITTER_DATE": when, "GIT_AUTHOR_DATE": when}
        sha = subprocess.run(
            [
                "git",
                "-C",
                str(self.sb.seed),
                "commit-tree",
                "HEAD^{tree}",
                "-p",
                "HEAD",
                "-m",
                f"{branch} at {when}",
            ],
            capture_output=True,
            text=True,
            check=True,
            env=env,
        ).stdout.strip()
        _git(self.sb.seed, "push", "-f", "origin", f"{sha}:refs/heads/{branch}")
        return sha

    def _master_only_clone(self, name: str) -> pathlib.Path:
        """Clone as an own-clone peer does (`--branch master --single-branch`), over a transport, not hardlinks."""
        dst = self.sb.tmp / name
        _git(
            self.sb.tmp,
            "clone",
            "--branch",
            "master",
            "--single-branch",
            self.sb.remote.as_uri(),
            str(dst),
        )
        _git(dst, "config", "--local", "user.name", GIT_ENV["GIT_AUTHOR_NAME"])
        _git(dst, "config", "--local", "user.email", GIT_ENV["GIT_AUTHOR_EMAIL"])
        return dst

    def _missing_ready_fixture(
        self, *, extra_release_lines: str = "", extra_post_lines: str = ""
    ) -> dict[str, str]:
        """Release queue (old, a, b, c) tagged v0.5.23; afterwards lines may be inserted ahead of the tail."""
        shas = {
            "old": self._dated_commit("2026-11-19T10:00:00Z"),
        }
        release_queue = (
            "# repo: lmmx/mibz2\n"
            "bench-old bench/old queued 19 November, bundle lost its commit\n"
            + extra_release_lines
            + "bench-a bench/a ran\nbench-b bench/b ran\nbench-c bench/c ran\n"
        )
        self._reset_claims(
            {"other-p2": _claim_toml("other-p2", kind="probe", priority=2)},
            queue_text=release_queue,
        )
        shas["tag"] = self._dated_commit("2026-11-29T00:04:00Z")
        _git(self.sb.seed, "push", "origin", f"{shas['tag']}:refs/tags/v0.5.23")
        shas["new"] = self._dated_commit("2026-11-29T12:00:00Z")
        if extra_post_lines:
            post_queue = release_queue.replace(
                "bench-a bench/a ran\n", extra_post_lines + "bench-a bench/a ran\n"
            )
            self._reset_claims(
                {"other-p2": _claim_toml("other-p2", kind="probe", priority=2)},
                queue_text=post_queue,
            )
        self._tag_ready("bench-old", shas["old"])
        for recipe in ("bench-a", "bench-b", "bench-c"):
            self._tag_ready(recipe, shas["new"])
        self._publish_evidence(
            {f"{r}/run-20261129T13000{i}Z.tar.gz": shas["new"] for i, r in enumerate("abc")},
            message="evidence: a b c",
        )
        return shas

    def _read_recording_fetches(self, repo: pathlib.Path):
        """Read the queue state in `repo`, returning (state, every git fetch argument list)."""
        mod = _load_frontier_module(repo)
        real_git, fetches = mod.git, []

        def recording_git(*args, **kw):
            if args and args[0] == "fetch":
                fetches.append(list(args))
            return real_git(*args, **kw)

        with mock.patch.object(mod, "git", side_effect=recording_git):
            state = mod.read_workstation_queue_state(fetch=True)
        return state, fetches

    def _assert_no_bulk_fetch(self, fetches) -> None:
        """(4) no wildcard, mirror or all-remote fetch is introduced by the sensor."""
        for args in fetches:
            self.assertNotIn("--all", args, args)
            self.assertNotIn("--mirror", args, args)
            self.assertFalse(any("*" in a for a in args), args)

    def test_missing_ready_object_added_after_release_is_runnable(self) -> None:
        """(1) aedfd9 replay: a post-release line whose ready commit is absent locally is runnable."""
        self._missing_ready_fixture(
            extra_post_lines="bench-x bench/x prepended after the release\n"
        )
        x_sha = self._branch_commit("bench/x", "2026-11-30T17:00:00Z")
        self._tag_ready("bench-x", x_sha)
        reader = self._master_only_clone("reader-missing-post")
        rc = subprocess.run(
            ["git", "-C", str(reader), "cat-file", "-e", f"{x_sha}^{{commit}}"], capture_output=True
        )
        self.assertNotEqual(rc.returncode, 0, "fixture must lack the ready commit locally")
        state, fetches = self._read_recording_fetches(reader)
        self.assertEqual(state["state"], "replenished", state["reason"])
        self.assertEqual(state["runnable"], [("bench-x", x_sha)])
        self._assert_no_bulk_fetch(fetches)

    def test_legacy_pre_release_entry_without_evidence_is_not_counted(self) -> None:
        """(2) Release-queue entries without evidence stay uncounted whether their object is present or absent."""
        old_absent = "bench-old-absent bench/old-absent queued 19 November on a branch\n"
        self._missing_ready_fixture(extra_release_lines=old_absent)
        absent_sha = self._branch_commit("bench/old-absent", "2026-11-19T11:00:00Z")
        self._tag_ready("bench-old-absent", absent_sha)
        reader = self._master_only_clone("reader-missing-legacy")
        state, fetches = self._read_recording_fetches(reader)
        self.assertEqual(state["state"], "starved", state["reason"])
        self._assert_no_bulk_fetch(fetches)

    def test_unchanged_release_line_with_ready_commit_after_release_stays_runnable(self) -> None:
        """(3) A release-queue line whose present ready commit is dated after the tag remains runnable."""
        shas = self._missing_ready_fixture(
            extra_release_lines="bench-y bench/y retagged after the release\n"
        )
        self._tag_ready("bench-y", shas["new"])
        reader = self._master_only_clone("reader-present-retag")
        state, fetches = self._read_recording_fetches(reader)
        self.assertEqual(state["state"], "replenished", state["reason"])
        self.assertEqual(state["runnable"], [("bench-y", shas["new"])])
        self._assert_no_bulk_fetch(fetches)

    def test_unchanged_release_line_retagged_to_absent_branch_commit_is_runnable(self) -> None:
        """Residual boundary: an unchanged release line retagged to an absent post-release branch commit."""
        self._missing_ready_fixture(extra_release_lines="bench-z bench/z retagged on its branch\n")
        z_sha = self._branch_commit("bench/z", "2026-11-30T18:00:00Z")
        self._tag_ready("bench-z", z_sha)
        reader = self._master_only_clone("reader-absent-retag")
        state, fetches = self._read_recording_fetches(reader)
        self.assertEqual(state["state"], "replenished", state["reason"])
        self.assertEqual(state["runnable"], [("bench-z", z_sha)])
        self._assert_no_bulk_fetch(fetches)
        # Only the absent, unevidenced pre-watermark commit is requested, by exact SHA.
        targeted = [a for a in fetches if z_sha in a]
        self.assertEqual(len(targeted), 1, fetches)

    def test_missing_ready_object_without_fetch_stays_offline(self) -> None:
        """(3) fetch=False adds no network access; a post-release line is still counted from master's queue."""
        self._missing_ready_fixture(
            extra_post_lines="bench-x bench/x prepended after the release\n"
        )
        x_sha = self._branch_commit("bench/x", "2026-11-30T17:00:00Z")
        self._tag_ready("bench-x", x_sha)
        reader = self._master_only_clone("reader-offline")
        _git(reader, "fetch", "-q", "origin", "+refs/heads/evidence:refs/remotes/origin/evidence")
        mod = _load_frontier_module(reader)
        real_git, fetches = mod.git, []

        def recording_git(*args, **kw):
            if args and args[0] == "fetch":
                fetches.append(list(args))
            return real_git(*args, **kw)

        with mock.patch.object(mod, "git", side_effect=recording_git):
            state = mod.read_workstation_queue_state(fetch=False)
        self.assertEqual(fetches, [])
        self.assertEqual(state["state"], "replenished", state["reason"])
        self.assertEqual(state["runnable"], [("bench-x", x_sha)])

    # Scenario 2: nonempty/running queue -> pressure decays on replenishment & re-activates on drain
    def test_wp2_replenished_queue_decays_pressure_and_redrains_on_evidence(self) -> None:
        """Adding an un-evidenced ready entry or re-tagging decays pressure; evidence re-drains it."""
        old_sha = _git(self.sb.seed, "rev-parse", "HEAD")
        self._reset_claims(
            {
                "other-p2": _claim_toml("other-p2", kind="probe", priority=2),
                "ws-build": _claim_toml(
                    "ws-build",
                    kind="build",
                    zone="striated",
                    priority=3,
                    needs=["shell"],
                    done_when="Frozen workstation recipe and i9 evidence.",
                ),
            },
            queue_text="# repo: lmmx/mibz2\nbench-old bench/old prior run\nbench-next bench/next new run\n",
        )
        new_sha = _git(self.sb.seed, "rev-parse", "HEAD")
        self._tag_ready("bench-old", old_sha)
        self._tag_ready("bench-next", new_sha)
        self._publish_evidence(
            {"old/run-20261126T133034Z.tar.gz": old_sha},
            message="evidence: old/run-20261126T133034Z",
        )

        reader = self.sb.clone("reader-wp2")
        brief_out, status_out = self._run_brief_and_status(reader, can={"shell"})
        self.assertIn("Repository queue: replenished", brief_out)
        self.assertIn("bench-next", brief_out)
        self.assertIn("Replenishment pressure: inactive", brief_out)
        self.assertIn("Repository queue: replenished", status_out)
        take_sec = brief_out.split("## What you can take", 1)[1].split("##", 1)[0]
        self.assertNotIn("P1 effective", take_sec)
        # Declared priority order governs normally (other-p2 P2 ahead of ws-build P3)
        self.assertLess(take_sec.index("**other-p2**"), take_sec.index("**ws-build**"))

        # Archiving matching evidence for bench-next drains the queue -> pressure activates
        self._publish_evidence(
            {
                "old/run-20261126T133034Z.tar.gz": old_sha,
                "next/run-20261127T010000Z.tar.gz": new_sha,
            },
            message="evidence: next/run-20261127T010000Z",
        )
        brief_drained, _ = self._run_brief_and_status(reader, can={"shell"})
        self.assertIn("Repository queue: starved", brief_drained)
        self.assertIn("Replenishment pressure: active", brief_drained)
        take_drained = brief_drained.split("## What you can take", 1)[1].split("##", 1)[0]
        self.assertLess(take_drained.index("**ws-build**"), take_drained.index("**other-p2**"))

        # Re-tagging bench-next to a brand-new commit decays pressure again
        _git(self.sb.seed, "commit", "--allow-empty", "-m", "new commit for rerun")
        rerun_sha = _git(self.sb.seed, "rev-parse", "HEAD")
        self._tag_ready("bench-next", rerun_sha)
        brief_rerun, _ = self._run_brief_and_status(reader, can={"shell"})
        self.assertIn("Repository queue: replenished", brief_rerun)
        self.assertIn("Replenishment pressure: inactive", brief_rerun)

        # Placing hold/bench-next pauses it -> queue becomes starved again
        self._tag_ready("bench-next", rerun_sha, hold=True)
        brief_held_tag, _ = self._run_brief_and_status(reader, can={"shell"})
        self.assertIn("Repository queue: starved", brief_held_tag)
        self.assertIn("Replenishment pressure: active", brief_held_tag)

    # Scenario 3: stale or unavailable data -> fail closed
    def test_wp3_stale_or_unavailable_data_fails_closed(self) -> None:
        """Missing origin/evidence, unreachable origin, missing queue, or failed PR query fail closed."""
        self._reset_claims(
            {
                "other-p2": _claim_toml("other-p2", kind="probe", priority=2),
                "ws-build": _claim_toml(
                    "ws-build",
                    kind="build",
                    zone="striated",
                    priority=3,
                    needs=["shell"],
                    done_when="Workstation i9 validation.",
                ),
            },
            queue_text="# repo: lmmx/mibz2\n",
        )
        reader = self.sb.clone("reader-wp3")

        # (a) Missing origin/evidence -> fail closed
        brief_no_ev, status_no_ev = self._run_brief_and_status(reader, can={"shell"})
        self.assertIn("Repository queue: unknown", brief_no_ev)
        self.assertIn("Replenishment pressure: inactive (fail-closed", brief_no_ev)
        self.assertIn("Repository queue: unknown", status_no_ev)
        take_no_ev = brief_no_ev.split("## What you can take", 1)[1].split("##", 1)[0]
        self.assertNotIn("P1 effective", take_no_ev)
        self.assertLess(take_no_ev.index("**other-p2**"), take_no_ev.index("**ws-build**"))

        # Publish evidence, then break PR API -> fail closed
        self._publish_evidence({})
        brief_bad_pr, _ = self._run_brief_and_status(
            reader,
            can={"shell"},
            prs=None,
            pr_error="GitHub open-PR query failed or was incomplete",
        )
        self.assertIn("Replenishment pressure: inactive (fail-closed", brief_bad_pr)
        self.assertNotIn("P1 effective", brief_bad_pr)

        # Break origin URL -> fail closed even with stale local refs
        _git(reader, "remote", "set-url", "origin", str(self.sb.tmp / "nonexistent-origin.git"))
        brief_offline, _ = self._run_brief_and_status(reader, can={"shell"})
        self.assertIn("Repository queue: unknown", brief_offline)
        self.assertIn("Replenishment pressure: inactive (fail-closed", brief_offline)
        self.assertNotIn("P1 effective", brief_offline)

    # Scenario 4: multiple repositories -> never infer physical i9 idleness
    def test_wp4_multiple_repositories_physical_i9_always_unknown(self) -> None:
        """An empty repository queue reports physical i9 state as unknown, never idle."""
        self._reset_claims(
            {
                "ws-run": _claim_toml(
                    "ws-run",
                    kind="run",
                    zone="striated",
                    priority=2,
                    needs=["shell"],
                    owned_paths=["bench/workstation-queue.txt"],
                    done_when="Queue workstation recipe.",
                ),
            },
            queue_text="# repo: lmmx/mibz2\n",
        )
        self._publish_evidence({})
        reader = self.sb.clone("reader-wp4")
        brief_out, status_out = self._run_brief_and_status(reader, can={"shell"})
        for out in (brief_out, status_out):
            self.assertIn("Physical i9 state: unknown", out)
            self.assertIn("other repositories", out.lower())
            self.assertNotIn("Physical i9 state: idle", out)
            self.assertNotIn("i9 is idle", out.lower())

    # Scenario 5: leased dependencies -> live holds and overlapping paths respected
    def test_wp5_leased_and_path_conflicting_dependencies_respected(self) -> None:
        """Live holds and overlapping owned_paths are never bypassed or double-promoted."""
        self._reset_claims(
            {
                "other-p2": _claim_toml("other-p2", kind="probe", priority=2),
                "src-holder": _claim_toml(
                    "src-holder",
                    kind="probe",
                    zone="striated",
                    priority=2,
                    owned_paths=["src/open.rs"],
                ),
                "ws-run": _claim_toml(
                    "ws-run",
                    kind="run",
                    zone="striated",
                    priority=2,
                    needs=["shell"],
                    owned_paths=["bench/workstation-queue.txt"],
                    done_when="Queue workstation recipe.",
                ),
                "ws-build-conflict": _claim_toml(
                    "ws-build-conflict",
                    kind="build",
                    zone="striated",
                    priority=3,
                    needs=["shell"],
                    owned_paths=["src/open.rs"],
                    done_when="Workstation i9 validation.",
                ),
                "ws-build-free": _claim_toml(
                    "ws-build-free",
                    kind="build",
                    zone="striated",
                    priority=3,
                    needs=["shell"],
                    owned_paths=["src/huff.rs"],
                    done_when="Workstation i9 validation.",
                ),
            },
            queue_text="# repo: lmmx/mibz2\n",
        )
        self._publish_evidence({})
        holder = self.sb.clone("holder-wp5")
        self.assertEqual(
            self.sb.run_frontier(holder, "claim", "ws-run", "--by", "agent-a").returncode, 0
        )
        self.assertEqual(
            self.sb.run_frontier(holder, "claim", "src-holder", "--by", "agent-b").returncode, 0
        )

        reader = self.sb.clone("reader-wp5")
        brief_out, _ = self._run_brief_and_status(reader, can={"shell"})
        pressure_sec = brief_out.split("## Workstation replenishment pressure", 1)[1].split(
            "##", 1
        )[0]
        self.assertIn("ws-run", pressure_sec)
        self.assertIn("leased by agent-a", pressure_sec)
        self.assertIn("ws-build-conflict", pressure_sec)
        self.assertIn("blocked by live hold src-holder", pressure_sec)

        take_sec = brief_out.split("## What you can take", 1)[1].split("##", 1)[0]
        self.assertNotIn("**ws-run**", take_sec)
        self.assertIn("**ws-build-free** (P1 effective, declared P3", take_sec)
        self.assertNotIn("**ws-build-conflict** (P1 effective", take_sec)
        self.assertLess(take_sec.index("**ws-build-free**"), take_sec.index("**other-p2**"))
        # Lease enforcement still refuses double-claim
        self.assertNotEqual(
            self.sb.run_frontier(reader, "claim", "ws-run", "--by", "agent-c").returncode, 0
        )
        self.assertNotEqual(
            self.sb.run_frontier(
                reader, "claim", "ws-build-conflict", "--by", "agent-c"
            ).returncode,
            0,
        )

    # Scenario 6: failed, blocked, dropped, done, flagged, or dead-end candidates never promoted
    def test_wp6_failed_obsolete_blocked_flagged_and_dead_end_candidates_excluded(self) -> None:
        """Blocked, dropped, done, flagged, and dead-end candidates are never promoted."""
        self._reset_claims(
            {
                "other-p2": _claim_toml("other-p2", kind="probe", priority=2),
                "mtf-fold-run": _claim_toml(
                    "mtf-fold-run",
                    kind="run",
                    zone="striated",
                    priority=2,
                    status="blocked",
                    owned_paths=["bench/workstation-queue.txt"],
                    done_when="Superseded workstation run.",
                ),
                "dropped-run": _claim_toml(
                    "dropped-run",
                    kind="run",
                    zone="striated",
                    priority=2,
                    status="dropped",
                    done_when="Dropped workstation run.",
                ),
                "done-run": _claim_toml(
                    "done-run",
                    kind="run",
                    zone="striated",
                    priority=2,
                    status="done",
                    done_when="Finished workstation run.",
                ),
                "flagged-init": _claim_toml(
                    "flagged-init",
                    kind="run",
                    zone="striated",
                    priority=2,
                    status="open",
                    done_when="Flagged workstation run.",
                ),
                "old-idea": _claim_toml(
                    "old-idea",
                    kind="build",
                    zone="striated",
                    priority=2,
                    status="open",
                    done_when="Dead-ended workstation i9 build.",
                ),
            },
            queue_text="# repo: lmmx/mibz2\n",
        )
        self._publish_evidence({})
        reader = self.sb.clone("reader-wp6")
        brief_out, status_out = self._run_brief_and_status(reader, can={"shell"})
        self.assertIn("Repository queue: starved", brief_out)
        self.assertIn("Replenishment pressure: inactive", brief_out)
        self.assertIn("Replenishment pressure: inactive", status_out)
        self.assertNotIn("P1 effective", brief_out)

    # Scenario 7: owner-only blockers (`needs_louis`) never promoted
    def test_wp7_owner_only_blockers_never_promoted(self) -> None:
        """Claims with non-empty `needs_louis` are never promoted as runnable pressure targets."""
        self._reset_claims(
            {
                "other-p2": _claim_toml("other-p2", kind="probe", priority=2),
                "owner-ws-run": _claim_toml(
                    "owner-ws-run",
                    kind="run",
                    zone="striated",
                    priority=2,
                    status="open",
                    needs_louis="RULES D: owner workstation authorization needed",
                    done_when="Queue workstation recipe.",
                ),
            },
            queue_text="# repo: lmmx/mibz2\n",
        )
        self._publish_evidence({})
        reader = self.sb.clone("reader-wp7")
        brief_out, status_out = self._run_brief_and_status(reader, can={"shell"})
        self.assertIn("Repository queue: starved", brief_out)
        self.assertIn("Replenishment pressure: inactive", brief_out)
        self.assertIn("Replenishment pressure: inactive", status_out)
        self.assertNotIn("P1 effective", brief_out)

    # Scenario 8: no useful candidates -> inactive, no synthetic benchmark work
    def test_wp8_no_useful_candidates_stays_inactive_no_synthetic_work(self) -> None:
        """When only non-workstation or idea claims exist, pressure stays inactive."""
        self._reset_claims(
            {
                "explore": _claim_toml("explore", kind="explore", priority=3),
                "synthesise": _claim_toml("synthesise", kind="synthesise", priority=2),
                "migrate-rules": _claim_toml(
                    "migrate-rules", kind="write", zone="striated", priority=2
                ),
                "ci-only-build": _claim_toml(
                    "ci-only-build",
                    kind="build",
                    zone="striated",
                    priority=2,
                    done_when="Unit tests and CI paired bench pass.",
                ),
                "future-ws-idea": _claim_toml(
                    "future-ws-idea",
                    kind="build",
                    zone="striated",
                    priority=2,
                    status="idea",
                    done_when="Future workstation i9 validation.",
                ),
            },
            queue_text="# repo: lmmx/mibz2\n",
        )
        self._publish_evidence({})
        reader = self.sb.clone("reader-wp8")
        brief_out, status_out = self._run_brief_and_status(reader, can={"shell"})
        self.assertIn("Repository queue: starved", brief_out)
        self.assertIn("Replenishment pressure: inactive", brief_out)
        self.assertIn("no eligible unfinished workstation-validation candidates", brief_out)
        self.assertIn("Replenishment pressure: inactive", status_out)
        self.assertNotIn("P1 effective", brief_out)

    # Scenario 9 (#1086): capability-blocked dispatch dependency exposes handoff, never sends incapable workers
    def test_wp9_capability_blocked_dispatch_handoff(self) -> None:
        """Capability-blocked dispatch exposes handoff to capable workers and elevates next eligible work."""
        self._reset_claims(
            {
                "other-p2": _claim_toml("other-p2", kind="probe", priority=2),
                "ws-queue-dispatch": _claim_toml(
                    "ws-queue-dispatch",
                    kind="run",
                    zone="striated",
                    priority=2,
                    needs=["shell", "workflow-dispatch"],
                    owned_paths=["bench/workstation-queue.txt"],
                    done_when="Dispatch reviewed workstation recipe via run-signal workflow.",
                ),
                "ws-build-next": _claim_toml(
                    "ws-build-next",
                    kind="build",
                    zone="striated",
                    priority=3,
                    needs=["shell", "rust"],
                    owned_paths=["src/open/endpoint.rs"],
                    done_when="Frozen workstation i9 registration and build ready.",
                ),
            },
            queue_text="# repo: lmmx/mibz2\n",
        )
        self._publish_evidence({})
        reader = self.sb.clone("reader-wp9")

        # (a) Incapable worker (lacks workflow-dispatch): sees capability-blocked handoff, gets next eligible build
        brief_incap, status_out = self._run_brief_and_status(reader, can={"shell", "rust"})
        pressure_incap = brief_incap.split("## Workstation replenishment pressure", 1)[1].split(
            "##", 1
        )[0]
        self.assertIn("Repository queue: starved", pressure_incap)
        self.assertIn("Replenishment pressure: active", pressure_incap)
        self.assertIn("Capability-blocked handoff (needs workflow-dispatch", pressure_incap)
        self.assertIn("ws-queue-dispatch", pressure_incap)
        self.assertIn("Shortest path (upstream build): **ws-build-next**", pressure_incap)
        take_incap = brief_incap.split("## What you can take", 1)[1].split("##", 1)[0]
        self.assertNotIn("**ws-queue-dispatch**", take_incap)
        self.assertIn("**ws-build-next** (P1 effective, declared P3", take_incap)
        self.assertLess(take_incap.index("**ws-build-next**"), take_incap.index("**other-p2**"))

        # Global status surfaces runtime capability requirement explicitly
        pressure_status = status_out.split("## Workstation replenishment pressure", 1)[1].split(
            "##", 1
        )[0]
        self.assertIn("ws-queue-dispatch", pressure_status)
        self.assertIn("needs shell, workflow-dispatch", pressure_status)

        # (b) Capable worker (has workflow-dispatch): receives ws-queue-dispatch as derived P1
        brief_cap, _ = self._run_brief_and_status(reader, can={"shell", "workflow-dispatch"})
        pressure_cap = brief_cap.split("## Workstation replenishment pressure", 1)[1].split(
            "##", 1
        )[0]
        self.assertIn("Replenishment pressure: active", pressure_cap)
        self.assertIn("Shortest path (run): **ws-queue-dispatch**", pressure_cap)
        self.assertNotIn("Capability-blocked handoff (needs workflow-dispatch", pressure_cap)
        self.assertIn("Capability-blocked handoff (needs rust", pressure_cap)
        take_cap = brief_cap.split("## What you can take", 1)[1].split("##", 1)[0]
        self.assertIn("**ws-queue-dispatch** (P1 effective, declared P2", take_cap)
        self.assertLess(take_cap.index("**ws-queue-dispatch**"), take_cap.index("**other-p2**"))

        brief_full, _ = self._run_brief_and_status(
            reader, can={"shell", "rust", "workflow-dispatch"}
        )
        pressure_full = brief_full.split("## Workstation replenishment pressure", 1)[1].split(
            "##", 1
        )[0]
        self.assertNotIn("Capability-blocked handoff", pressure_full)
        self.assertLess(
            pressure_full.index("ws-queue-dispatch"), pressure_full.index("ws-build-next")
        )

        # (c) Only capability-blocked dispatch exists -> incapable worker continues independent work
        self._reset_claims(
            {
                "other-p2": _claim_toml("other-p2", kind="probe", priority=2),
                "ws-queue-dispatch": _claim_toml(
                    "ws-queue-dispatch",
                    kind="run",
                    zone="striated",
                    priority=2,
                    needs=["shell", "workflow-dispatch"],
                    owned_paths=["bench/workstation-queue.txt"],
                    done_when="Dispatch reviewed workstation recipe via run-signal workflow.",
                ),
            },
            queue_text="# repo: lmmx/mibz2\n",
        )
        reader_only = self.sb.clone("reader-wp9-only")
        brief_only, _ = self._run_brief_and_status(reader_only, can={"shell", "rust"})
        pressure_only = brief_only.split("## Workstation replenishment pressure", 1)[1].split(
            "##", 1
        )[0]
        self.assertIn("Repository queue: starved", pressure_only)
        self.assertIn(
            "Replenishment pressure: inactive for this worker's capabilities", pressure_only
        )
        self.assertIn("Capability-blocked handoff (needs workflow-dispatch", pressure_only)
        take_only = brief_only.split("## What you can take", 1)[1].split("##", 1)[0]
        self.assertNotIn("**ws-queue-dispatch**", take_only)
        self.assertNotIn("P1 effective", take_only)
        self.assertIn("**other-p2**", take_only)


class TestResultToRelease(unittest.TestCase):
    """Frozen fixtures for all 10 stop_test classes of `result-to-release`."""

    def setUp(self) -> None:
        """Create an isolated temporary frontier sandbox for each result-to-release test."""
        self._td = tempfile.TemporaryDirectory(prefix="frontier-r2r-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))

    def tearDown(self) -> None:
        """Remove the temporary frontier sandbox."""
        self._td.cleanup()

    def _reset_state(
        self,
        claims: dict[str, str],
        *,
        queue_text: str = "# repo: lmmx/mibz2\n",
        deltas: dict[str, str] | None = None,
        ledger_rows: list[str] | None = None,
        dead_ends: list[str] | None = None,
        max_open_claims: int | None = None,
        max_live_holds: int | None = None,
    ) -> str:
        seed = self.sb.seed
        cdir = seed / "frontier" / "claims"
        for existing in list(cdir.glob("*.toml")):
            existing.unlink()
        for cid, body in claims.items():
            (cdir / f"{cid}.toml").write_text(body, encoding="utf-8")
        ddir = seed / "frontier" / "deltas"
        for existing in list(ddir.glob("*.md")):
            if existing.name != "README.md":
                existing.unlink()
        for fname, body in (deltas or {}).items():
            (ddir / fname).write_text(body, encoding="utf-8")
        (seed / "bench" / "workstation-queue.txt").write_text(queue_text, encoding="utf-8")
        if ledger_rows is not None:
            header = "pr\tmerged\teffect\tstate\tmeasured\tevidence\n"
            (seed / "frontier" / "ledger.tsv").write_text(
                header + "".join(r + "\n" for r in ledger_rows), encoding="utf-8"
            )
        if dead_ends is not None:
            header = "claim\tverdict\tsummary\tevidence\n"
            (seed / "frontier" / "dead-ends.tsv").write_text(
                header + "".join(r + "\n" for r in dead_ends), encoding="utf-8"
            )
        if max_open_claims is not None:
            cfg = (seed / "frontier" / "config.toml").read_text(encoding="utf-8")
            cfg = re.sub(r"max_open_claims\s*=\s*\d+", f"max_open_claims = {max_open_claims}", cfg)
            (seed / "frontier" / "config.toml").write_text(cfg, encoding="utf-8")
        if max_live_holds is not None:
            cfg_path = seed / "frontier" / "config.toml"
            cfg_txt = cfg_path.read_text(encoding="utf-8")
            if "limits_file" in cfg_txt:
                (seed / "frontier" / "limits.toml").write_text(
                    f"max_live_holds = {max_live_holds}\n", encoding="utf-8"
                )
            else:
                cfg_txt = re.sub(
                    r"max_live_holds\s*=\s*\d+", f"max_live_holds = {max_live_holds}", cfg_txt
                )
                cfg_path.write_text(cfg_txt, encoding="utf-8")
        _git(seed, "add", "-A", "frontier", "bench/workstation-queue.txt")
        _git(seed, "commit", "-m", "configure result-to-release fixture")
        _git(seed, "push", "origin", "master")
        return _git(seed, "rev-parse", "HEAD")

    def _publish_evidence(
        self,
        bundles: dict[str, str | dict | None],
        *,
        message: str = "evidence: fixture/run-20261127T000000Z",
        sidecar_override: dict[str, str] | None = None,
    ) -> str:
        seed = self.sb.seed
        index = self.sb.tmp / f"r2r-ev-index-{secrets_counter[0]}"
        secrets_counter[0] += 1
        env = {**os.environ, **GIT_ENV, "GIT_INDEX_FILE": str(index)}
        # Preserve existing tree entries from origin/evidence when advancing
        parent_res = subprocess.run(
            [
                "git",
                "-C",
                str(seed),
                "rev-parse",
                "-q",
                "--verify",
                "refs/remotes/origin/evidence^{commit}",
            ],
            capture_output=True,
            text=True,
        )
        parent = parent_res.stdout.strip() if parent_res.returncode == 0 else ""
        if parent:
            _git(seed, "read-tree", parent, env=env)
        for rel_path, payload in bundles.items():
            stamp = pathlib.PurePosixPath(rel_path).name.removesuffix(".tar.gz")
            buf = io.BytesIO()
            if isinstance(payload, bytes):
                # (a whole tarball, as a recipe's bench/bundle.sh packed it)
                buf.write(payload)
            else:
                with tarfile.open(fileobj=buf, mode="w:gz") as tf:
                    if isinstance(payload, dict):
                        data = json.dumps(payload).encode()
                        ti = tarfile.TarInfo(name=f"{stamp}/provenance.json")
                        ti.size = len(data)
                        tf.addfile(ti, io.BytesIO(data))
                    elif payload is not None:
                        data = f"{payload}\n".encode()
                        ti = tarfile.TarInfo(name=f"{stamp}/commit.txt")
                        ti.size = len(data)
                        tf.addfile(ti, io.BytesIO(data))
            raw = buf.getvalue()
            blob = (
                subprocess.run(
                    ["git", "-C", str(seed), "hash-object", "-w", "--stdin"],
                    input=raw,
                    capture_output=True,
                    check=True,
                    env=env,
                )
                .stdout.decode()
                .strip()
            )
            _git(seed, "update-index", "--add", "--cacheinfo", f"100644,{blob},{rel_path}", env=env)
            digest = (sidecar_override or {}).get(rel_path) or hashlib.sha256(raw).hexdigest()
            sc_bytes = f"{digest}  {pathlib.PurePosixPath(rel_path).name}\n".encode()
            sc_blob = (
                subprocess.run(
                    ["git", "-C", str(seed), "hash-object", "-w", "--stdin"],
                    input=sc_bytes,
                    capture_output=True,
                    check=True,
                    env=env,
                )
                .stdout.decode()
                .strip()
            )
            _git(
                seed,
                "update-index",
                "--add",
                "--cacheinfo",
                f"100644,{sc_blob},{rel_path}.sha256",
                env=env,
            )
        tree = _git(seed, "write-tree", env=env)
        if index.exists():
            index.unlink()
        args = ["commit-tree", tree, "-m", message]
        if parent:
            args += ["-p", parent]
        ev_sha = _git(seed, *args)
        _git(seed, "push", "origin", f"{ev_sha}:refs/heads/evidence")
        _git(seed, "fetch", "-q", "origin", "+refs/heads/evidence:refs/remotes/origin/evidence")
        return ev_sha

    def _tag_ready(self, recipe: str, sha: str, *, hold: bool = False) -> None:
        ref = f"refs/tags/{'hold' if hold else 'ready'}/{recipe}"
        _git(self.sb.seed, "push", "-f", "origin", f"{sha}:{ref}")

    def _run_brief_and_status(
        self, repo: pathlib.Path, *, can: set[str] | None = None, prs=None, pr_error=None
    ):
        mod = _load_frontier_module(repo)
        pr_val = ([], None) if (prs is None and pr_error is None) else (prs, pr_error)
        with mock.patch.object(mod, "read_open_prs", return_value=pr_val):
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                mod.brief(can or set())
            brief_out = buf.getvalue()
            status_out = mod.render()
        return brief_out, status_out

    def _section(self, text: str, heading: str) -> str:
        self.assertIn(heading, text)
        return text.split(heading, 1)[1].split("\n## ", 1)[0]

    # Fixture (1): promising probe with/without concrete successor & admission cap reached
    def test_r2r_01_promising_probe_successor_and_admission_cap(self) -> None:
        """Promising probe surfaces missing successor, admission cap, or actionable admit."""
        self._publish_evidence({})
        # (a) Promising probe with NO successor -> planned / needs concrete successor
        self._reset_state(
            {
                "probe-win": _claim_toml("probe-win", kind="probe", status="done", priority=2),
            },
            deltas={
                "2026-11-27-probe-win.md": (
                    "claim: probe-win\nby: antigravity\noutcome: done\n"
                    "evidence: docs/journal/probe-win.md\nverdict: probe-pass\n\n"
                    "**What was asked:** probe.\n"
                ),
            },
        )
        r = self.sb.clone("r2r-01a")
        brief_out, status_out = self._run_brief_and_status(r, can={"shell", "repo-write"})
        sec = self._section(brief_out, "## Result-to-release")
        self.assertIn("probe-win", sec)
        self.assertIn("planned", sec)
        self.assertIn("successor", sec)
        self.assertIn("probe-win", self._section(status_out, "## Result-to-release"))

        # (b) Linked idea successor when admission cap is reached -> explicit cap blocker
        self._reset_state(
            {
                "probe-win": _claim_toml("probe-win", kind="probe", status="done", priority=2),
                "build-win": _claim_toml(
                    "build-win",
                    kind="build",
                    zone="striated",
                    status="idea",
                    priority=2,
                    owned_paths=["src/block.rs"],
                    links=["frontier/claims/probe-win.toml"],
                ),
                "filler-open": _claim_toml("filler-open", kind="probe", status="open", priority=3),
            },
            deltas={
                "2026-11-27-probe-win.md": (
                    "claim: probe-win\nby: antigravity\noutcome: done\n"
                    "evidence: docs/journal/probe-win.md\nverdict: probe-pass\n\n"
                    "**What was asked:** probe.\n"
                ),
            },
            max_open_claims=1,
        )
        r2 = self.sb.clone("r2r-01b")
        brief2, _ = self._run_brief_and_status(r2, can={"shell", "repo-write"})
        sec2 = self._section(brief2, "## Result-to-release")
        self.assertIn("build-win", sec2)
        self.assertIn("admission cap", sec2)

        # (c) With room under max_open_claims -> actionable admit build-win
        self._reset_state(
            {
                "probe-win": _claim_toml("probe-win", kind="probe", status="done", priority=2),
                "build-win": _claim_toml(
                    "build-win",
                    kind="build",
                    zone="striated",
                    status="idea",
                    priority=2,
                    owned_paths=["src/block.rs"],
                    links=["frontier/claims/probe-win.toml"],
                ),
            },
            deltas={
                "2026-11-27-probe-win.md": (
                    "claim: probe-win\nby: antigravity\noutcome: done\n"
                    "evidence: docs/journal/probe-win.md\nverdict: probe-pass\n\n"
                    "**What was asked:** probe.\n"
                ),
            },
            max_open_claims=12,
        )
        r3 = self.sb.clone("r2r-01c")
        brief3, _ = self._run_brief_and_status(r3, can={"shell", "repo-write"})
        sec3 = self._section(brief3, "## Result-to-release")
        self.assertIn("build-win", sec3)
        self.assertIn("admit", sec3)
        self.assertNotIn("admission cap", sec3)

    # Fixture (2): ordinary CI-accepted default change requiring no separate i9 adoption run
    def test_r2r_02_ordinary_ci_default_change_needs_no_i9_run(self) -> None:
        """Ordinary CI-accepted default build requires no separate i9 adoption run."""
        self._publish_evidence({})
        ci_claim = (
            _claim_toml(
                "open-prescan-fix",
                kind="build",
                zone="striated",
                status="open",
                priority=2,
                owned_paths=["src/open.rs"],
                done_when="Merge on paired CI/native bench; no separate workstation run.",
            )
            + 'validation_kind = "ci"\n'
        )
        self._reset_state({"open-prescan-fix": ci_claim})
        r = self.sb.clone("r2r-02")
        brief_out, status_out = self._run_brief_and_status(r, can={"shell", "rust", "repo-write"})
        sec = self._section(brief_out, "## Result-to-release")
        self.assertIn("open-prescan-fix", sec)
        self.assertIn("ordinary-ci", sec)
        self.assertNotIn("missing queue row", sec)
        self.assertNotIn("missing ready/", sec)
        self.assertIn("ordinary-ci", self._section(status_out, "## Result-to-release"))

    # Fixture (3): reviewed recipe with missing queue row or pin
    def test_r2r_03_reviewed_recipe_missing_queue_row_or_pin(self) -> None:
        """Reviewed recipe with missing queue row or ready pin is prepared and decays to queued."""
        self._publish_evidence({})
        run_claim = (
            _claim_toml(
                "seam-i9-run",
                kind="run",
                zone="striated",
                status="open",
                priority=2,
                needs=["shell", "workflow-dispatch", "repo-write"],
                owned_paths=["bench/workstation-queue.txt"],
                done_when="Queue frozen i9 recipe and read bundle.",
            )
            + 'recipe = "bench-seam-test"\n'
        )
        sha = self._reset_state({"seam-i9-run": run_claim}, queue_text="# repo: lmmx/mibz2\n")
        r = self.sb.clone("r2r-03a")
        brief_a, _ = self._run_brief_and_status(r, can={"shell", "workflow-dispatch", "repo-write"})
        sec_a = self._section(brief_a, "## Result-to-release")
        self.assertIn("seam-i9-run", sec_a)
        self.assertIn("prepared", sec_a)
        self.assertIn("missing queue row", sec_a)
        self.assertIn("missing ready/bench-seam-test", sec_a)

        # Add queue row only (pin still missing)
        self._reset_state(
            {"seam-i9-run": run_claim},
            queue_text="# repo: lmmx/mibz2\nbench-seam-test master test\n",
        )
        r_b = self.sb.clone("r2r-03b")
        brief_b, _ = self._run_brief_and_status(
            r_b, can={"shell", "workflow-dispatch", "repo-write"}
        )
        sec_b = self._section(brief_b, "## Result-to-release")
        self.assertIn("prepared", sec_b)
        self.assertIn("missing ready/bench-seam-test", sec_b)
        self.assertNotIn("missing queue row", sec_b)

        # Pin ready/bench-seam-test -> decays from prepared to queued
        self._tag_ready("bench-seam-test", sha)
        r_c = self.sb.clone("r2r-03c")
        brief_c, _ = self._run_brief_and_status(
            r_c, can={"shell", "workflow-dispatch", "repo-write"}
        )
        sec_c = self._section(brief_c, "## Result-to-release")
        self.assertIn("seam-i9-run", sec_c)
        self.assertIn("queued", sec_c)
        self.assertNotIn("prepared", sec_c)

    # Fixture (4): queued current pin without evidence
    def test_r2r_04_queued_current_pin_without_evidence(self) -> None:
        """Queued current pin without archived evidence reports queued with no duplicate dispatch."""
        self._publish_evidence({})
        run_claim = (
            _claim_toml(
                "fwd-lanes-run",
                kind="run",
                zone="striated",
                status="blocked",
                priority=1,
                owned_paths=["bench/forward_lanes.py"],
                done_when="Read i9 bundle.",
            )
            + 'recipe = "bench-forward-lanes"\n'
        )
        sha = self._reset_state(
            {"fwd-lanes-run": run_claim},
            queue_text="# repo: lmmx/mibz2\nbench-forward-lanes master kill test\n",
        )
        self._tag_ready("bench-forward-lanes", sha)
        r = self.sb.clone("r2r-04")
        brief_out, status_out = self._run_brief_and_status(r, can={"shell", "repo-write"})
        sec = self._section(brief_out, "## Result-to-release")
        self.assertIn("fwd-lanes-run", sec)
        self.assertIn("queued", sec)
        self.assertNotIn("returned-unread", sec)
        self.assertIn("queued", self._section(status_out, "## Result-to-release"))

    # Fixture (5): matching archived unread evidence while another recipe is runnable, including parked claim
    def test_r2r_05_unread_evidence_while_another_recipe_runnable_including_parked(self) -> None:
        """Archived unread evidence for a parked claim surfaces P1 even when queue is replenished."""
        parked_claim = (
            _claim_toml(
                "adaptive-seam",
                kind="build",
                zone="striated",
                status="blocked",
                priority=2,
                needs=["shell", "repo-write"],
                owned_paths=["src/stream.rs"],
                done_when="Read archived i9 bundle and record verdict.",
            )
            + 'recipe = "bench-adaptive-seam"\n'
        )
        other_claim = (
            _claim_toml(
                "other-run",
                kind="run",
                zone="striated",
                status="blocked",
                priority=2,
                owned_paths=["bench/other.py"],
            )
            + 'recipe = "bench-other"\n'
        )
        sha = self._reset_state(
            {"adaptive-seam": parked_claim, "other-run": other_claim},
            queue_text=(
                "# repo: lmmx/mibz2\n"
                "bench-adaptive-seam master adaptive seam\n"
                "bench-other master other runnable recipe\n"
            ),
        )
        self._tag_ready("bench-adaptive-seam", sha)
        self._tag_ready("bench-other", sha)
        ev_sha = self._publish_evidence(
            {"adaptive-seam/run-20261127T192609Z.tar.gz": sha},
            message="evidence: adaptive-seam/run-20261127T192609Z",
        )
        r = self.sb.clone("r2r-05a")
        brief_a, status_a = self._run_brief_and_status(r, can={"shell", "repo-write"})
        # Queue is replenished by bench-other, yet unread evidence for parked adaptive-seam MUST surface at P1!
        self.assertIn("Repository queue: replenished", brief_a)
        sec_a = self._section(brief_a, "## Result-to-release")
        self.assertIn("adaptive-seam", sec_a)
        self.assertIn("returned-unread", sec_a)
        self.assertIn(ev_sha[:8], sec_a)
        self.assertIn("P1 effective", sec_a)
        self.assertIn("returned-unread", self._section(status_a, "## Result-to-release"))
        # Declared priority in TOML must remain untouched (priority = 2)
        self.assertIn("priority = 2", (r / "frontier/claims/adaptive-seam.toml").read_text())

        # Record disposition delta naming ev_sha -> returned-unread pressure decays cleanly!
        self._reset_state(
            {"adaptive-seam": parked_claim, "other-run": other_claim},
            queue_text=(
                "# repo: lmmx/mibz2\n"
                "bench-adaptive-seam master adaptive seam\n"
                "bench-other master other runnable recipe\n"
            ),
            deltas={
                "2026-11-27-adaptive-seam-verdict.md": (
                    f"claim: adaptive-seam\nby: antigravity\noutcome: done\n"
                    f"evidence: origin/evidence {ev_sha[:8]}\nverdict: not-adopted\n\n"
                    "**What was asked:** read bundle.\n"
                ),
            },
        )
        r2 = self.sb.clone("r2r-05b")
        brief_b, _ = self._run_brief_and_status(r2, can={"shell", "repo-write"})
        sec_b = self._section(brief_b, "## Result-to-release")
        self.assertNotIn("returned-unread", sec_b)

    # Fixture (6): diagnostic PASS needing adoption vs adoption PASS ready to integrate; never infer PASS from prose
    def test_r2r_06_diagnostic_pass_vs_adoption_pass_and_no_prose_inference(self) -> None:
        """Distinguish diagnostic-pass from adoption-pass and never infer PASS from prose."""
        diag_claim = (
            _claim_toml(
                "fwd-diag",
                kind="run",
                zone="striated",
                status="open",
                priority=2,
                owned_paths=["bench/fwd.py"],
            )
            + 'recipe = "bench-fwd"\nvalidation_kind = "diagnostic"\n'
        )
        adopt_claim = (
            _claim_toml(
                "a2-adopt",
                kind="build",
                zone="striated",
                status="review",
                pr=1117,
                priority=2,
                owned_paths=["src/block.rs"],
            )
            + 'recipe = "bench-a2"\nvalidation_kind = "adoption"\n'
        )
        prose_only_claim = (
            _claim_toml(
                "prose-only",
                kind="run",
                zone="striated",
                status="blocked",
                priority=2,
                owned_paths=["bench/prose.py"],
            )
            + 'recipe = "bench-prose"\nvalidation_kind = "adoption"\n'
        )
        sha = self._reset_state(
            {"fwd-diag": diag_claim, "a2-adopt": adopt_claim, "prose-only": prose_only_claim},
            queue_text=(
                "# repo: lmmx/mibz2\n"
                "bench-fwd master diag\n"
                "bench-a2 master adopt\n"
                "bench-prose master prose\n"
            ),
        )
        for rec in ("bench-fwd", "bench-a2", "bench-prose"):
            self._tag_ready(rec, sha)
        ev_sha = self._publish_evidence(
            {
                "fwd/run-20261127T100000Z.tar.gz": sha,
                "a2/run-20261127T100001Z.tar.gz": sha,
                "prose/run-20261127T100002Z.tar.gz": sha,
            }
        )
        self._reset_state(
            {"fwd-diag": diag_claim, "a2-adopt": adopt_claim, "prose-only": prose_only_claim},
            queue_text=(
                "# repo: lmmx/mibz2\n"
                "bench-fwd master diag\n"
                "bench-a2 master adopt\n"
                "bench-prose master prose\n"
            ),
            deltas={
                "2026-11-27-fwd-diag.md": (
                    f"claim: fwd-diag\nby: antigravity\noutcome: done\n"
                    f"evidence: origin/evidence {ev_sha[:8]}\nverdict: diagnostic-pass\n\n"
                    "**What was asked:** diagnostic.\n"
                ),
                "2026-11-27-a2-adopt.md": (
                    f"claim: a2-adopt\nby: antigravity\noutcome: done\n"
                    f"evidence: origin/evidence {ev_sha[:8]}\nverdict: adoption-pass\n\n"
                    "**What was asked:** adoption.\n"
                ),
                # Prose says PASS without structured verdict: header -> must NOT infer adoption-passed!
                "2026-11-27-prose-only.md": (
                    "claim: prose-only\nby: antigravity\noutcome: partial\n"
                    "evidence: docs/notes.md\n\n"
                    "**What I found:** Looks like PASS in prose only!\n"
                ),
            },
        )
        prs = [
            {
                "number": 1117,
                "title": "A2 fast",
                "body": "Claim: a2-adopt",
                "head": {"sha": sha},
                "base": {"ref": "master"},
                "state": "open",
                "draft": False,
            }
        ]
        r = self.sb.clone("r2r-06")
        brief_out, _ = self._run_brief_and_status(r, can={"shell", "repo-write"}, prs=prs)
        sec = self._section(brief_out, "## Result-to-release")
        self.assertIn("fwd-diag", sec)
        self.assertIn("diagnostic-pass", sec)
        self.assertIn("adoption", sec.split("fwd-diag", 1)[1].splitlines()[0])
        self.assertIn("a2-adopt", sec)
        self.assertIn("adoption-passed", sec)
        self.assertIn("#1117", sec.split("a2-adopt", 1)[1].splitlines()[0])
        # prose-only still has unread verified bundle and MUST NOT be promoted to adoption-passed
        prose_line = [ln for ln in sec.splitlines() if "prose-only" in ln][0]
        self.assertNotIn("adoption-passed", prose_line)
        self.assertNotIn("diagnostic-pass", prose_line)
        self.assertIn("returned-unread", prose_line)

    # Fixture (7): STOP/KILL/VOID/INCOMPLETE and superseded pins
    def test_r2r_07_stop_kill_void_incomplete_and_superseded_pins(self) -> None:
        """Handle STOP/VOID dispositions without promotion and ignore superseded pins."""
        stop_claim = (
            _claim_toml(
                "stopped-line",
                kind="build",
                zone="striated",
                status="open",
                priority=2,
                owned_paths=["src/a.rs"],
            )
            + 'recipe = "bench-stop"\n'
        )
        void_claim = (
            _claim_toml(
                "void-run",
                kind="run",
                zone="striated",
                status="open",
                priority=2,
                owned_paths=["bench/v.py"],
            )
            + 'recipe = "bench-void"\n'
        )
        sup_claim = (
            _claim_toml(
                "superseded-run",
                kind="run",
                zone="striated",
                status="blocked",
                priority=2,
                owned_paths=["bench/s.py"],
            )
            + 'recipe = "bench-sup"\n'
        )
        old_sha = self._reset_state(
            {"stopped-line": stop_claim, "void-run": void_claim, "superseded-run": sup_claim},
            queue_text=(
                "# repo: lmmx/mibz2\n"
                "bench-stop master stop\n"
                "bench-void master void\n"
                "bench-sup master sup\n"
            ),
        )
        ev_sha = self._publish_evidence(
            {
                "stop/run-20261127T010000Z.tar.gz": old_sha,
                "void/run-20261127T010001Z.tar.gz": old_sha,
                "sup/run-20261127T010002Z.tar.gz": old_sha,
            }
        )
        new_sha = self._reset_state(
            {"stopped-line": stop_claim, "void-run": void_claim, "superseded-run": sup_claim},
            queue_text=(
                "# repo: lmmx/mibz2\n"
                "bench-stop master stop\n"
                "bench-void master void\n"
                "bench-sup master sup\n"
            ),
            deltas={
                "2026-11-27-stopped-line.md": (
                    f"claim: stopped-line\nby: antigravity\noutcome: done\n"
                    f"evidence: origin/evidence {ev_sha[:8]}\nverdict: stop\n\n"
                    "**What was asked:** stop.\n"
                ),
                "2026-11-27-void-run.md": (
                    f"claim: void-run\nby: antigravity\noutcome: partial\n"
                    f"evidence: origin/evidence {ev_sha[:8]}\nverdict: void\n\n"
                    "**What was asked:** void.\n"
                ),
            },
        )
        self._tag_ready("bench-stop", old_sha)
        self._tag_ready("bench-void", old_sha)
        # Superseded pin: ready/bench-sup now points to new_sha != old_sha!
        self._tag_ready("bench-sup", new_sha)
        r = self.sb.clone("r2r-07")
        brief_out, _ = self._run_brief_and_status(r, can={"shell", "repo-write"})
        sec = self._section(brief_out, "## Result-to-release")
        stop_line = [ln for ln in sec.splitlines() if "stopped-line" in ln][0]
        self.assertIn("stop", stop_line.lower())
        self.assertNotIn("adoption-passed", stop_line)
        self.assertIn("dead-ends", stop_line.lower())
        void_line = [ln for ln in sec.splitlines() if "void-run" in ln][0]
        self.assertIn("void", void_line.lower())
        self.assertNotIn("adoption-passed", void_line)
        sup_line = [ln for ln in sec.splitlines() if "superseded-run" in ln][0]
        # Superseded bundle for old_sha MUST NOT match new_sha!
        self.assertIn("queued", sup_line)
        self.assertIn("superseded", sup_line.lower())
        self.assertNotIn("returned-unread", sup_line)

    # Fixture (8): accepted default merge awaiting tag + recalibration, then tagged release awaiting scaling/recording
    def test_r2r_08_default_merge_recalibration_and_post_tag_scaling(self) -> None:
        """Default merge triggers P1 release + recalibration; tagged release tracks scaling."""
        self._publish_evidence({})
        self._reset_state({}, ledger_rows=[])
        seed = self.sb.seed
        _git(seed, "tag", "v0.5.17")
        _git(seed, "push", "origin", "v0.5.17")
        # Land a default-state software change touching src/open.rs (#1222)
        (seed / "src").mkdir(exist_ok=True)
        (seed / "src" / "open.rs").write_text("// default change\n", encoding="utf-8")
        (seed / "frontier" / "ledger.tsv").write_text(
            "pr\tmerged\teffect\tstate\tmeasured\tevidence\n"
            "1222\t2026-11-27\tRecalibrates open admission.\tdefault\t-2% wall, VM\tPR #1222\n",
            encoding="utf-8",
        )
        _git(seed, "add", "src/open.rs", "frontier/ledger.tsv")
        _git(seed, "commit", "-m", "perf(open): recalibrate admission (#1222)")
        _git(seed, "push", "origin", "master")
        r = self.sb.clone("r2r-08a")
        brief_a, status_a = self._run_brief_and_status(r, can={"shell", "repo-write"})
        sec_a = self._section(brief_a, "## Result-to-release")
        self.assertIn("merged-default", sec_a)
        self.assertIn("v0.5.17", sec_a)
        self.assertIn("recalibration", sec_a.lower())
        self.assertIn("P1", sec_a)
        self.assertIn("merged-default", self._section(status_a, "## Result-to-release"))

        # Now tag v0.5.18 and open release-0-5-18 awaiting scaling/recording
        tag_sha = _git(seed, "rev-parse", "HEAD")
        _git(seed, "tag", "v0.5.18")
        _git(seed, "push", "origin", "v0.5.18")
        self._reset_state(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="open",
                    priority=1,
                    owned_paths=["CHANGELOG.md"],
                ),
            }
        )
        self._tag_ready("bench-release-scaling", tag_sha)
        r_b = self.sb.clone("r2r-08b")
        brief_b, _ = self._run_brief_and_status(r_b, can={"shell", "repo-write"})
        sec_b = self._section(brief_b, "## Result-to-release")
        self.assertIn("released", sec_b)
        self.assertIn("v0.5.18", sec_b)
        self.assertIn("scaling", sec_b.lower())

        # Once release-0-5-18 is marked done -> release scaling pressure decays!
        self._reset_state(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="done",
                    priority=1,
                    owned_paths=["CHANGELOG.md"],
                ),
            }
        )
        r_c = self.sb.clone("r2r-08c")
        brief_c, _ = self._run_brief_and_status(r_c, can={"shell", "repo-write"})
        sec_c = self._section(brief_c, "## Result-to-release")
        self.assertNotIn("merged-default", sec_c)
        self.assertNotIn("awaiting scaling", sec_c)

    def _bundle_sh(self, cwd: pathlib.Path, stamp: str, *, ceiling: bool = False) -> bytes:
        """Pack a release-scaling run directory with the real bench/bundle.sh, from `cwd`."""
        run = self.sb.tmp / f"bundle-{stamp}" / stamp
        run.mkdir(parents=True)
        # (bench-release-scaling's own outputs: none of them names a commit)
        for name, text in {
            "console.log": "bench-release-scaling: v0.5.18 against v0.5.17\n",
            "summary.txt": "summary\n",
            "runs.jsonl": "{}\n",
        }.items():
            (run / name).write_text(text, encoding="utf-8")
        env = {**os.environ}
        env.pop("SUBMIT_BUNDLES", None)
        if ceiling:
            env["GIT_CEILING_DIRECTORIES"] = str(cwd.parent)
        script = REPO_ROOT / "bench" / "bundle.sh"
        subprocess.run(
            ["bash", str(script), str(run)], cwd=cwd, env=env, check=True, capture_output=True
        )
        return (run.parent / f"{stamp}.tar.gz").read_bytes()

    def test_r2r_08c_bundle_sh_pin_lets_release_scaling_evidence_match(self) -> None:
        """A bundle packed by bench/bundle.sh at the tag commit matches its pin.

        bundle-pin-provenance: the release card reports the release-scaling evidence archived;
        a bundle with no pin file never matches (no timestamp or console fallback).
        """
        self._publish_evidence({})
        self._reset_state({}, ledger_rows=[])
        seed = self.sb.seed
        _git(seed, "tag", "v0.5.17")
        _git(seed, "push", "origin", "v0.5.17")
        claims = {
            "release-0-5-18": _claim_toml(
                "release-0-5-18",
                kind="ops",
                zone="striated",
                status="open",
                priority=1,
                owned_paths=["CHANGELOG.md"],
            ),
        }
        self._reset_state(claims)
        tag_sha = _git(seed, "rev-parse", "HEAD")
        _git(seed, "tag", "v0.5.18")
        _git(seed, "push", "origin", "v0.5.18")
        self._tag_ready("bench-release-scaling", tag_sha)

        # (2) packed outside any checkout: no pin, so the card still awaits the bundle
        outside = self.sb.tmp / "no-checkout" / "cwd"
        outside.mkdir(parents=True)
        unpinned = self._bundle_sh(outside, "run-20261130T001401Z", ceiling=True)
        with tarfile.open(fileobj=io.BytesIO(unpinned)) as tf:
            names = {pathlib.PurePosixPath(m.name).name for m in tf.getmembers()}
        self.assertFalse(names & {"commit.txt", "commits.txt", "provenance.json"})
        self._publish_evidence({"release-scaling/run-20261130T001401Z.tar.gz": unpinned})
        clone_a = self.sb.clone("r2r-08c-a")
        brief_a, _ = self._run_brief_and_status(clone_a, can={"shell", "repo-write"})
        sec_a = self._section(brief_a, "## Result-to-release")
        self.assertNotIn("release-scaling evidence archived", sec_a)
        self.assertIn(f"bench-release-scaling pinned at {tag_sha[:8]} awaiting i9 bundle", sec_a)

        # (1) packed in the checkout at the tag commit, as the queue runs it: the pin matches
        pinned = self._bundle_sh(seed, "run-20261130T101401Z")
        self._publish_evidence({"release-scaling/run-20261130T101401Z.tar.gz": pinned})
        clone_b = self.sb.clone("r2r-08c-b")
        brief_b, _ = self._run_brief_and_status(clone_b, can={"shell", "repo-write"})
        sec_b = self._section(brief_b, "## Result-to-release")
        self.assertIn("release-scaling evidence archived at origin/evidence", sec_b)

    def test_r2r_08b_live_untagged_release_is_not_released(self) -> None:
        """A live release claim whose own tag does not exist yet is in progress, not released."""
        self._publish_evidence({})
        self._reset_state({}, ledger_rows=[])
        seed = self.sb.seed
        _git(seed, "tag", "v0.5.17")
        _git(seed, "push", "origin", "v0.5.17")
        self._reset_state(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="blocked",
                    priority=1,
                    owned_paths=["CHANGELOG.md"],
                ),
            }
        )
        r = self.sb.clone("r2r-08d")
        brief_out, status_out = self._run_brief_and_status(r, can={"shell", "repo-write"})
        for text in (brief_out, status_out):
            sec = self._section(text, "## Result-to-release")
            self.assertIn("release-in-progress", sec)
            self.assertIn("v0.5.18 not yet tagged", sec)
            self.assertNotIn("`released`", sec)
            self.assertNotIn("tagged v0.5.17", sec)

    # Fixture (9): experimental-only merge does not by itself imply a production performance release
    def test_r2r_09_experimental_only_merge_does_not_imply_production_release(self) -> None:
        """Experimental-only merge does not trigger a production performance release."""
        self._publish_evidence({})
        self._reset_state({}, ledger_rows=[])
        seed = self.sb.seed
        _git(seed, "tag", "v0.5.17")
        _git(seed, "push", "origin", "v0.5.17")
        (seed / "src").mkdir(exist_ok=True)
        (seed / "src" / "lanes.rs").write_text("// experimental feature only\n", encoding="utf-8")
        (seed / "frontier" / "ledger.tsv").write_text(
            "pr\tmerged\teffect\tstate\tmeasured\tevidence\n"
            "1217\t2026-11-27\tExperimental forward lanes.\texperimental\t-10% VM\tPR #1217\n",
            encoding="utf-8",
        )
        _git(seed, "add", "src/lanes.rs", "frontier/ledger.tsv")
        _git(seed, "commit", "-m", "perf(open/lanes): disjoint slabs (#1217)")
        _git(seed, "push", "origin", "master")
        r = self.sb.clone("r2r-09")
        brief_out, status_out = self._run_brief_and_status(r, can={"shell", "repo-write"})
        # Release due MUST NOT fire for experimental-only merge!
        rel_sec = self._section(brief_out, "## Release due (P1)")
        self.assertIn("- nothing", rel_sec)
        sec = self._section(brief_out, "## Result-to-release")
        self.assertIn("experimental-only", sec)
        self.assertNotIn("merged-default", sec)
        self.assertNotIn("merged-default", self._section(status_out, "## Result-to-release"))

    def test_r2r_09b_unnumbered_squash_takes_its_claims_pr(self) -> None:
        """A squash subject without (#N) is classified by the PR its touched claim names.

        cc2dfab6 (PR #1943) merged with an explicit commit_title lacking (#1943): its
        experimental ledger row could not match and a false release-due fired. A commit
        touching no claim with a PR still counts as default-path.
        """
        self._publish_evidence({})
        self._reset_state({}, ledger_rows=[])
        seed = self.sb.seed
        _git(seed, "tag", "v0.5.17")
        _git(seed, "push", "origin", "v0.5.17")
        (seed / "src").mkdir(exist_ok=True)
        (seed / "src" / "oracle.rs").write_text("// research feature only\n", encoding="utf-8")
        (seed / "frontier" / "ledger.tsv").write_text(
            "pr\tmerged\teffect\tstate\tmeasured\tevidence\n"
            "1943\t2026-12-01\tResearch oracle replay.\texperimental\tnot measured\tPR #1943\n",
            encoding="utf-8",
        )
        (seed / "frontier" / "claims" / "oracle-replay.toml").write_text(
            _claim_toml(
                "oracle-replay",
                kind="build",
                zone="striated",
                status="done",
                priority=2,
                pr=1943,
                owned_paths=["src/oracle.rs"],
            ),
            encoding="utf-8",
        )
        _git(
            seed,
            "add",
            "src/oracle.rs",
            "frontier/ledger.tsv",
            "frontier/claims/oracle-replay.toml",
        )
        _git(seed, "commit", "-m", "research(oracle): match replay to the walk")
        _git(seed, "push", "origin", "master")
        r = self.sb.clone("r2r-09b")
        brief_out, _ = self._run_brief_and_status(r, can={"shell", "repo-write"})
        self.assertIn("- nothing", self._section(brief_out, "## Release due (P1)"))

        (seed / "src" / "plain.rs").write_text("// default path\n", encoding="utf-8")
        _git(seed, "add", "src/plain.rs")
        _git(seed, "commit", "-m", "perf(open): a default change with no PR in its subject")
        _git(seed, "push", "origin", "master")
        r2 = self.sb.clone("r2r-09b-2")
        brief_out2, _ = self._run_brief_and_status(r2, can={"shell", "repo-write"})
        sec = self._section(brief_out2, "## Release due (P1)")
        self.assertIn("release-due-unclaimed", sec)
        self.assertIn("1 default-path software commit(s)", sec)

    # Fixture (11): a programme never joins recipes by name; its investigations join by
    # their frozen registration (owner direction 14 December: ambiguous recipe joins)
    def test_r2r_11_programme_recipes_join_their_investigation(self) -> None:
        """A programme is no ambiguous unknown; a registered investigation recipe is projected."""
        self._publish_evidence({})
        prog = _claim_toml("composition", kind="build", status="open", priority=2) + (
            'programme = true\ninvestigation_roots = ["research/composition-probes/"]\n'
        )
        coop = self.sb.seed / "bench" / "cooperative"
        coop.mkdir(parents=True, exist_ok=True)
        (coop / "bench-comp-a.json").write_text(
            json.dumps({"investigation": "composition--alpha", "purpose": "transfer-confirmation"}),
            encoding="utf-8",
        )
        _git(self.sb.seed, "add", "bench/cooperative/bench-comp-a.json")
        sha = self._reset_state(
            {"composition": prog},
            queue_text=(
                "# repo: lmmx/mibz2\n"
                "bench-comp-a master expect=5m alpha (composition--alpha)\n"
                "bench-comp-b master expect=5m beta (composition--beta)\n"
            ),
        )
        self._tag_ready("bench-comp-a", sha)
        r = self.sb.clone("r2r-11")
        brief_out, _ = self._run_brief_and_status(r, can={"shell", "repo-write"})
        sec = self._section(brief_out, "## Result-to-release")
        self.assertNotIn("ambiguous recipe join", sec)
        self.assertNotIn("**composition**", sec)
        self.assertIn("**composition--alpha** [`queued`]", sec)
        self.assertIn("bench-comp-a pinned at", sec)
        # an unregistered row joins nothing by name
        self.assertNotIn("composition--beta", sec)
        self.assertNotIn("(P1 effective)", sec.split("composition--alpha", 1)[1].split("\n", 1)[0])

    # Fixture (12): a terminal research claim keeps its declared production obligation
    def test_r2r_12_done_claim_successor_keeps_production_obligation(self) -> None:
        """`done` does not extinguish a declared successor until that route is terminal."""
        self._publish_evidence({})
        prog = _claim_toml("composition", kind="build", status="open", priority=2) + (
            'programme = true\ninvestigation_roots = ["research/composition-probes/"]\n'
        )

        def research(successor):
            return (
                _claim_toml("first-touch", kind="build", status="done", priority=2, pr=7)
                + f'successor = "{successor}"\n'
            )

        cases = {
            # an unheld investigation route: re-acquire it
            "composition--first-touch-production": "is not held: re-acquire with `frontier.py "
            "claim composition --investigation "
            "first-touch-production",
            # an idea claim route: admit it
            "first-touch-adopt": "production route first-touch-adopt (idea) carries this result",
            # an unknown id fails toward visibility, never silence
            "no-such-route": "declared successor no-such-route is neither",
        }
        for i, (succ, expect) in enumerate(cases.items()):
            claims = {
                "composition": prog,
                "first-touch": research(succ),
                "first-touch-adopt": _claim_toml(
                    "first-touch-adopt", kind="build", status="idea", priority=2
                ),
            }
            self._reset_state(claims)
            r = self.sb.clone(f"r2r-12-{i}")
            sec = self._section(
                self._run_brief_and_status(r, can={"shell", "repo-write"})[0],
                "## Result-to-release",
            )
            self.assertIn("**first-touch**", sec)
            self.assertIn(expect, sec)
            self.assertNotIn("(P1 effective)", sec.split("**first-touch**", 1)[1].split("\n", 1)[0])

        # discharged: a done successor claim, or a dead-ends verdict on the investigation
        for i, (succ, kw) in enumerate(
            [
                ("first-touch-adopt", {}),
                (
                    "composition--first-touch-production",
                    {"dead_ends": ["composition--first-touch-production\tSTOP\tscoped\t#9"]},
                ),
            ]
        ):
            claims = {
                "composition": prog,
                "first-touch": research(succ),
                "first-touch-adopt": _claim_toml(
                    "first-touch-adopt", kind="build", status="done", priority=2
                ),
            }
            self._reset_state(claims, **kw)
            r = self.sb.clone(f"r2r-12-done-{i}")
            sec = self._section(
                self._run_brief_and_status(r, can={"shell", "repo-write"})[0],
                "## Result-to-release",
            )
            self.assertNotIn("**first-touch**", sec)

    # Fixture (13): an investigation's adoption already integrated is not a production demand
    def test_r2r_13_investigation_adoption_integrated_by_merged_pr_is_terminal(self) -> None:
        """`adopted by #N` with #N squash-merged on master ends the line; anything less keeps it."""
        prog = _claim_toml("composition", kind="build", status="open", priority=2) + (
            'programme = true\ninvestigation_roots = ["research/composition-probes/"]\n'
        )
        coop = self.sb.seed / "bench" / "cooperative"
        coop.mkdir(parents=True, exist_ok=True)
        (coop / "bench-comp-adopt.json").write_text(
            json.dumps({"investigation": "composition--port", "purpose": "adoption-qualification"}),
            encoding="utf-8",
        )
        _git(self.sb.seed, "add", "bench/cooperative/bench-comp-adopt.json")
        queue = "# repo: lmmx/mibz2\nbench-comp-adopt master expect=5m port (composition--port)\n"
        sha = self._reset_state({"composition": prog}, queue_text=queue)
        self._tag_ready("bench-comp-adopt", sha)
        ev_sha = self._publish_evidence({"comp-adopt/run-20261127T100000Z.tar.gz": sha})
        _git(self.sb.seed, "commit", "--allow-empty", "-m", "perf: port, i9-adopted (#41)")
        _git(self.sb.seed, "push", "origin", "master")
        cases = [
            ("adopted by #41 (merged)", False),  # integrated: terminal
            ("adopted by #42", True),  # cited PR not merged: still owed
            ("registered in #41", True),  # a merged PR without the phrase: still owed
        ]
        for i, (tail, expect_line) in enumerate(cases):
            self._reset_state(
                {"composition": prog},
                queue_text=queue,
                deltas={
                    "2026-11-27-port.md": (
                        f"claim: composition\nby: antigravity\noutcome: done\n"
                        f"evidence: origin/evidence {ev_sha[:8]}; {tail}\nverdict: adoption-pass\n\n"
                        "**What was asked:** adoption.\n"
                    )
                },
            )
            r = self.sb.clone(f"r2r-13-{i}")
            sec = self._section(
                self._run_brief_and_status(r, can={"shell", "repo-write"})[0],
                "## Result-to-release",
            )
            if expect_line:
                self.assertIn("**composition--port** [`adoption-passed`]", sec, tail)
            else:
                self.assertNotIn("composition--port", sec, tail)

    # Fixture (10): missing/stale/ambiguous evidence, failed checks, owner-only, live hold, capability, cap, conflicting successors
    def test_r2r_10_fail_closed_unknown_blockers_caps_holds_capabilities_conflicts(self) -> None:
        """Fail closed on corrupt/missing data, failed checks, caps, holds, and conflicts."""
        # (a) Corrupt .sha256 sidecar -> fail closed to unknown
        bad_claim = (
            _claim_toml(
                "corrupt-ev",
                kind="run",
                zone="striated",
                status="blocked",
                priority=2,
                owned_paths=["bench/c.py"],
            )
            + 'recipe = "bench-corrupt"\n'
        )
        louis_claim = (
            _claim_toml(
                "owner-blocked",
                kind="build",
                zone="striated",
                status="open",
                priority=2,
                needs_louis="Requires owner API decision.",
                owned_paths=["src/api.rs"],
            )
            + 'validation_kind = "ci"\n'
        )
        cap_claim = (
            _claim_toml(
                "need-dispatch",
                kind="run",
                zone="striated",
                status="open",
                priority=2,
                needs=["shell", "workflow-dispatch"],
                owned_paths=["bench/d.py"],
            )
            + 'recipe = "bench-need-dispatch"\n'
        )
        failed_ci_claim = (
            _claim_toml(
                "failed-ci",
                kind="build",
                zone="striated",
                status="review",
                pr=999,
                priority=2,
                owned_paths=["src/f.rs"],
            )
            + 'recipe = "bench-fci"\nvalidation_kind = "adoption"\n'
        )
        # Conflicting successors for the same probe
        probe_conflict = _claim_toml("probe-c", kind="probe", status="done", priority=2)
        succ_a = _claim_toml(
            "succ-a",
            kind="build",
            zone="striated",
            status="idea",
            priority=2,
            owned_paths=["src/s.rs"],
            mechanisms=["same-mech"],
            links=["frontier/claims/probe-c.toml"],
        )
        succ_b = _claim_toml(
            "succ-b",
            kind="build",
            zone="striated",
            status="idea",
            priority=2,
            owned_paths=["src/s.rs"],
            mechanisms=["same-mech"],
            links=["frontier/claims/probe-c.toml"],
        )
        held_claim = (
            _claim_toml(
                "held-ev",
                kind="run",
                zone="striated",
                status="open",
                priority=2,
                owned_paths=["bench/h.py"],
            )
            + 'recipe = "bench-held"\n'
        )
        sha = self._reset_state(
            {
                "corrupt-ev": bad_claim,
                "owner-blocked": louis_claim,
                "need-dispatch": cap_claim,
                "failed-ci": failed_ci_claim,
                "probe-c": probe_conflict,
                "succ-a": succ_a,
                "succ-b": succ_b,
                "held-ev": held_claim,
            },
            queue_text=(
                "# repo: lmmx/mibz2\n"
                "bench-corrupt master c\n"
                "bench-fci master f\n"
                "bench-held master h\n"
            ),
            deltas={
                "2026-11-27-probe-c.md": (
                    "claim: probe-c\nby: antigravity\noutcome: done\n"
                    "evidence: docs/p.md\nverdict: probe-pass\n\n**What was asked:** p.\n"
                ),
            },
        )
        for rec in ("bench-corrupt", "bench-fci", "bench-held"):
            self._tag_ready(rec, sha)
        ev_sha = self._publish_evidence(
            {
                "corrupt/run-20261127T020000Z.tar.gz": sha,
                "fci/run-20261127T020001Z.tar.gz": sha,
                "held/run-20261127T020002Z.tar.gz": sha,
            },
            sidecar_override={"corrupt/run-20261127T020000Z.tar.gz": "0" * 64},
        )
        # Record adoption-pass on failed-ci, whose PR has failing checks
        self._reset_state(
            {
                "corrupt-ev": bad_claim,
                "owner-blocked": louis_claim,
                "need-dispatch": cap_claim,
                "failed-ci": failed_ci_claim,
                "probe-c": probe_conflict,
                "succ-a": succ_a,
                "succ-b": succ_b,
                "held-ev": held_claim,
            },
            queue_text=(
                "# repo: lmmx/mibz2\n"
                "bench-corrupt master c\n"
                "bench-fci master f\n"
                "bench-held master h\n"
            ),
            deltas={
                "2026-11-27-probe-c.md": (
                    "claim: probe-c\nby: antigravity\noutcome: done\n"
                    "evidence: docs/p.md\nverdict: probe-pass\n\n**What was asked:** p.\n"
                ),
                "2026-11-27-failed-ci.md": (
                    f"claim: failed-ci\nby: antigravity\noutcome: done\n"
                    f"evidence: origin/evidence {ev_sha[:8]}\nverdict: adoption-pass\n\n"
                    "**What was asked:** fci.\n"
                ),
            },
        )
        # Acquire a live hold on held-ev so we verify non-preemption & deduplication
        holder = self.sb.clone("holder-10")
        res = self.sb.run_frontier(holder, "claim", "held-ev", "--by", "claude-code")
        self.assertEqual(res.returncode, 0, res.stderr + res.stdout)

        prs = [
            {
                "number": 999,
                "title": "FCI",
                "body": "Claim: failed-ci",
                "head": {"sha": sha},
                "base": {"ref": "master"},
                "state": "open",
                "draft": False,
                "checks_failed": True,
            }
        ]
        reader = self.sb.clone("r2r-10")
        brief_out, _ = self._run_brief_and_status(reader, can={"shell", "repo-write"}, prs=prs)
        sec = self._section(brief_out, "## Result-to-release")
        # Corrupt sidecar -> fail closed to unknown
        corrupt_line = [ln for ln in sec.splitlines() if "corrupt-ev" in ln][0]
        self.assertIn("unknown", corrupt_line)
        # Owner-only blocker -> explicit needs_louis, no P1 effective
        owner_line = [ln for ln in sec.splitlines() if "owner-blocked" in ln][0]
        self.assertIn("needs_louis", owner_line)
        self.assertNotIn("P1 effective", owner_line)
        # Absent capability -> capability-blocked handoff
        cap_line = [ln for ln in sec.splitlines() if "need-dispatch" in ln][0]
        self.assertIn("workflow-dispatch", cap_line)
        self.assertIn("capability-blocked", cap_line)
        # Failed CI checks -> explicit blocker, never recommends merge
        fci_line = [ln for ln in sec.splitlines() if "failed-ci" in ln][0]
        self.assertIn("failed checks", fci_line)
        self.assertNotIn("P1 effective", fci_line)
        # Conflicting successors -> fail closed to unknown
        pc_line = [ln for ln in sec.splitlines() if "probe-c" in ln][0]
        self.assertIn("unknown", pc_line)
        self.assertIn("conflicting successors", pc_line)
        # Live hold -> held by claude-code, never preempted
        held_line = [ln for ln in sec.splitlines() if "held-ev" in ln][0]
        self.assertIn("held by claude-code", held_line)
        self.assertNotIn("P1 effective", held_line)

        # (b) Unavailable PR discovery -> fail closed to unknown
        brief_err, _ = self._run_brief_and_status(
            reader, can={"shell", "repo-write"}, prs=None, pr_error="gh offline"
        )
        sec_err = self._section(brief_err, "## Result-to-release")
        self.assertIn("unknown", sec_err)

        # (c) Live-hold cap reached -> explicit live-hold cap blocker (no new acquisition elevated)
        self._reset_state(
            {
                "held-ev": held_claim,
                "ready-ci": _claim_toml(
                    "ready-ci",
                    kind="build",
                    zone="striated",
                    status="open",
                    priority=2,
                    owned_paths=["src/r.rs"],
                )
                + 'validation_kind = "ci"\n',
            },
            max_live_holds=1,
        )
        reader_cap = self.sb.clone("r2r-10-cap")
        brief_cap, _ = self._run_brief_and_status(reader_cap, can={"shell", "rust", "repo-write"})
        sec_cap = self._section(brief_cap, "## Result-to-release")
        self.assertIn("live-hold cap", sec_cap)


class TestShipCompletionPressure(unittest.TestCase):
    """Frozen regression fixtures for all 9 stop_test classes + v0.5.18 stall reproduction."""

    def setUp(self) -> None:
        """Create an isolated temporary frontier sandbox for each test."""
        self._td = tempfile.TemporaryDirectory(prefix="frontier-ship-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))

    def tearDown(self) -> None:
        """Remove the temporary frontier sandbox."""
        self._td.cleanup()

    def _reset(
        self,
        claims: dict[str, str],
        *,
        queue_text: str = "# repo: lmmx/mibz2\n",
        deltas: dict[str, str] | None = None,
        ledger_rows: list[str] | None = None,
        max_open_claims: int | None = None,
        max_live_holds: int | None = None,
    ) -> str:
        return TestResultToRelease._reset_state(
            self,
            claims,
            queue_text=queue_text,
            deltas=deltas,
            ledger_rows=ledger_rows,
            max_open_claims=max_open_claims,
            max_live_holds=max_live_holds,
        )

    def _ev(
        self,
        bundles: dict[str, str | dict | None],
        *,
        message: str = "evidence: fixture/run-20261128T000000Z",
        sidecar_override: dict[str, str] | None = None,
    ) -> str:
        return TestResultToRelease._publish_evidence(
            self, bundles, message=message, sidecar_override=sidecar_override
        )

    def _tag_ready(self, recipe: str, sha: str, *, hold: bool = False) -> None:
        TestResultToRelease._tag_ready(self, recipe, sha, hold=hold)

    def _run(
        self,
        repo: pathlib.Path,
        *,
        can: set[str] | None = None,
        prs=None,
        pr_error=None,
        queue_override: dict | None = None,
    ):
        mod = _load_frontier_module(repo)
        pr_val = ([], None) if (prs is None and pr_error is None) else (prs, pr_error)
        ctx = [mock.patch.object(mod, "read_open_prs", return_value=pr_val)]
        if queue_override is not None:
            ctx.append(
                mock.patch.object(mod, "read_workstation_queue_state", return_value=queue_override)
            )
        with contextlib.ExitStack() as stack:
            for c in ctx:
                stack.enter_context(c)
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                mod.brief(can if can is not None else set())
            brief_out = buf.getvalue()
            status_out = mod.render()
        return brief_out, status_out, mod

    def _section(self, text: str, heading: str) -> str:
        self.assertIn(heading, text)
        return text.split(heading, 1)[1].split("\n## ", 1)[0]

    def _commit_default_change(
        self, rel_path: str = "src/open.rs", pr_num: int = 1234, body: str = "// default\n"
    ) -> str:
        seed = self.sb.seed
        target = seed / rel_path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(body, encoding="utf-8")
        ledger = seed / "frontier" / "ledger.tsv"
        existing = (
            ledger.read_text(encoding="utf-8")
            if ledger.exists()
            else "pr\tmerged\teffect\tstate\tmeasured\tevidence\n"
        )
        ledger.write_text(
            existing + f"{pr_num}\t2026-11-28\tDefault change.\tdefault\t-2% wall\tPR #{pr_num}\n",
            encoding="utf-8",
        )
        _git(seed, "add", rel_path, "frontier/ledger.tsv")
        _git(seed, "commit", "-m", f"perf: default change (#{pr_num})")
        _git(seed, "push", "origin", "master")
        return _git(seed, "rev-parse", "HEAD")

    # Fixture (1): default merges + blocked/held release still expose persistent P1 (not 'nothing')
    def test_ship_00_classify_keeps_leading_dot_paths(self) -> None:
        """Leading-dot paths keep their dot, so preflight exemptions still apply."""
        mod = _load_frontier_module(REPO_ROOT)
        res = mod.classify_release_paths(
            [".gitignore", ".claude/settings.json", "./docs/x.md", ".github/workflows/ci.yml"]
        )
        allp = res["performance_inputs"] + res["non_performance"]
        self.assertIn(".github/workflows/ci.yml", allp)
        self.assertIn(".gitignore", res["non_performance"])
        self.assertIn(".claude/settings.json", res["non_performance"])
        self.assertIn("docs/x.md", res["non_performance"])

    def test_release_input_classification_fails_closed_without_shared_classifier(self) -> None:
        mod = _load_frontier_module(REPO_ROOT)
        paths = [
            ".github/ci_scope.py",
            ".github/workflows/CI.yml",
            ".github/workflows/deploy.yml",
            ".just/ship.just",
            "examples/ab.rs",
            "pyproject.toml",
            "src/open.rs",
        ]
        result = mod.classify_release_paths(paths)
        self.assertEqual(result["separate_validation"], [".github/ci_scope.py"])
        self.assertEqual(result["measurement"], ["examples/ab.rs"])
        self.assertIn("pyproject.toml", result["release_build"])
        self.assertNotIn("pyproject.toml", result["worker_cost"])
        with mock.patch.object(mod, "_load_preflight_classifier", return_value=None):
            fallback = mod.classify_release_paths(paths)
        self.assertEqual(fallback["performance_inputs"], sorted(paths))
        self.assertIn("unavailable", fallback["error"])

    def test_ship_01_blocked_and_held_release_keep_persistent_p1(self) -> None:
        """Blocked or held untagged release retains persistent P1 in brief and status."""
        self._ev({})
        self._reset({}, ledger_rows=[])
        _git(self.sb.seed, "tag", "v0.5.17")
        _git(self.sb.seed, "push", "origin", "v0.5.17")
        self._commit_default_change("src/open.rs", 1234)
        self._reset(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="blocked",
                    priority=1,
                    owned_paths=["CHANGELOG.md"],
                ),
            }
        )
        r_blk = self.sb.clone("ship-01-blocked")
        brief_b, status_b, _ = self._run(r_blk, can={"shell", "repo-write"})
        for out in (brief_b, status_b):
            rel = self._section(out, "## Release due (P1)")
            self.assertNotIn("- nothing", rel)
            self.assertIn("release-0-5-18", rel)
            self.assertIn("blocked-on-named-gate", rel)
            self.assertIn("P1 persistent", rel)

        # Open & held release still keeps persistent P1 visible, naming holder without duplicate claim
        self._reset(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="open",
                    priority=1,
                    owned_paths=["CHANGELOG.md"],
                ),
            }
        )
        holder = self.sb.clone("ship-01-holder")
        res = self.sb.run_frontier(holder, "claim", "release-0-5-18", "--by", "claude-code")
        self.assertEqual(res.returncode, 0, res.stderr + res.stdout)
        r_held = self.sb.clone("ship-01-held")
        brief_h, status_h, _ = self._run(r_held, can={"shell", "repo-write"})
        for out in (brief_h, status_h):
            rel = self._section(out, "## Release due (P1)")
            self.assertNotIn("- nothing", rel)
            self.assertIn("release-0-5-18", rel)
            self.assertIn("held by claude-code", rel)
        self.assertNotIn("release-0-5-18", self._section(brief_h, "## What you can take"))

    # Fixture (2): #1256-like pending reviewed-gate dependency & §5c recalibration, review ordering
    def test_ship_02_dependency_review_ordering_recalibration_and_transfer(self) -> None:
        """Pending gate PR gets P1 release-critical ordering, transfer command, and §5c notice."""
        self._ev({})
        self._reset({}, ledger_rows=[])
        _git(self.sb.seed, "tag", "v0.5.17")
        _git(self.sb.seed, "push", "origin", "v0.5.17")
        sha = self._commit_default_change("src/open.rs", 1246)
        self._reset(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="blocked",
                    priority=1,
                    owned_paths=["CHANGELOG.md"],
                    links=["frontier/claims/pre-release-i9-gate.toml"],
                ),
                "pre-release-i9-gate": _claim_toml(
                    "pre-release-i9-gate",
                    kind="ops",
                    zone="striated",
                    status="open",
                    priority=2,
                    owned_paths=["bench/release_preflight.py"],
                    mechanisms=["release-preflight"],
                ),
                "unrelated-opt": _claim_toml(
                    "unrelated-opt",
                    kind="build",
                    zone="striated",
                    status="open",
                    priority=2,
                    owned_paths=["src/other.rs"],
                ),
            }
        )
        # Hold pre-release-i9-gate by another agent AND have PR #1256 open for review
        holder = self.sb.clone("ship-02-holder")
        res = self.sb.run_frontier(holder, "claim", "pre-release-i9-gate", "--by", "chatgpt")
        self.assertEqual(res.returncode, 0, res.stderr + res.stdout)
        prs = [
            {
                "number": 1300,
                "title": "Unrelated opt",
                "body": "Claim: unrelated-opt",
                "head": {"sha": sha},
                "base": {"ref": "master"},
                "state": "open",
                "draft": False,
            },
            {
                "number": 1256,
                "title": "Pre-release i9 gate",
                "body": "Claim: pre-release-i9-gate",
                "head": {"sha": sha},
                "base": {"ref": "master"},
                "state": "open",
                "draft": False,
            },
        ]
        r = self.sb.clone("ship-02-reader")
        brief_out, status_out, _ = self._run(r, can={"shell", "repo-write"}, prs=prs)
        for out in (brief_out, status_out):
            rel = self._section(out, "## Release due (P1)")
            self.assertIn("pre-release-i9-gate", rel)
            self.assertIn("PR #1256", rel)
            self.assertIn("take-review pre-release-i9-gate", rel)
            self.assertIn("currently held by chatgpt", rel)
            self.assertIn("§5c worker-count recalibration", rel)
            # Review ordering MUST put release-critical PR #1256 FIRST ahead of unrelated PR #1300
            rev = self._section(out, "## Awaiting review or merge")
            self.assertIn("[P1 release-critical]", rev)
            self.assertLess(rev.index("pre-release-i9-gate"), rev.index("unrelated-opt"))
        # No duplicate claim offered for held/pending pre-release-i9-gate
        self.assertNotIn("pre-release-i9-gate", self._section(brief_out, "## What you can take"))

    # Fixture (3): unrelated runnable queue entry cannot clear release pressure
    def test_ship_03_unrelated_runnable_queue_entry_cannot_clear_release_pressure(self) -> None:
        """An unrelated runnable workstation queue recipe cannot clear release P1 pressure."""
        self._ev({})
        self._reset({}, ledger_rows=[])
        _git(self.sb.seed, "tag", "v0.5.17")
        _git(self.sb.seed, "push", "origin", "v0.5.17")
        self._commit_default_change("src/open.rs", 1234)
        sha = self._reset(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="open",
                    priority=1,
                    owned_paths=["CHANGELOG.md"],
                ),
            },
            queue_text="# repo: lmmx/mibz2\nbench-unrelated master u\n",
        )
        self._tag_ready("bench-unrelated", sha)
        r = self.sb.clone("ship-03")
        brief_out, status_out, _ = self._run(r, can={"shell", "repo-write", "workflow-dispatch"})
        ws = self._section(brief_out, "## Workstation replenishment pressure")
        self.assertIn("replenished", ws)
        for out in (brief_out, status_out):
            rel = self._section(out, "## Release due (P1)")
            self.assertNotIn("- nothing", rel)
            self.assertIn("release-0-5-18", rel)
            self.assertIn("bench-release-preflight", rel)

    # Fixture (4): matching current-pin evidence: queued -> unread -> fail -> pass -> corrupt
    def test_ship_04_preflight_pin_queued_unread_corrupt_fail_and_pass(self) -> None:
        """Current-pin preflight evidence transitions queued -> unread -> fail/pass, fail-closed on corrupt."""
        self._ev({})
        self._reset({}, ledger_rows=[])
        _git(self.sb.seed, "tag", "v0.5.17")
        _git(self.sb.seed, "push", "origin", "v0.5.17")
        self._commit_default_change("src/open.rs", 1234)
        base_rel = (
            _claim_toml(
                "release-0-5-18",
                kind="ops",
                zone="striated",
                status="open",
                priority=1,
                owned_paths=["CHANGELOG.md"],
            )
            + 'preflight_recipe = "bench-release-preflight"\n'
        )
        pin_sha = self._reset(
            {"release-0-5-18": base_rel},
            queue_text="# repo: lmmx/mibz2\nbench-release-preflight master p\n",
        )
        self._tag_ready("bench-release-preflight", pin_sha)
        # (a) Queued exact candidate
        r_a = self.sb.clone("ship-04a")
        brief_a, _, _ = self._run(r_a, can={"shell", "repo-write", "workflow-dispatch"})
        rel_a = self._section(brief_a, "## Release due (P1)")
        self.assertIn("queued-exact-candidate", rel_a)
        self.assertIn(pin_sha[:8], rel_a)

        # (b) Valid matching bundle arrives -> returned-unread (never inferred PASS)
        ev_sha = self._ev(
            {"release-preflight/run-20261128T020000Z.tar.gz": pin_sha},
            message="evidence: release-preflight/run-20261128T020000Z",
        )
        r_un = self.sb.clone("ship-04-unread")
        brief_un, _, _ = self._run(r_un, can={"shell", "repo-write", "workflow-dispatch"})
        rel_un = self._section(brief_un, "## Release due (P1)")
        self.assertIn("returned-unread", rel_un)
        self.assertNotIn("ready-to-publish", rel_un)

        # (c) Recorded preflight-fail -> gate-failed
        self._reset(
            {"release-0-5-18": base_rel + f'candidate_pin = "{pin_sha}"\n'},
            queue_text="# repo: lmmx/mibz2\nbench-release-preflight master p\n",
            deltas={
                "2026-11-28-rel-fail.md": (
                    f"claim: release-0-5-18\nby: antigravity\noutcome: blocked\n"
                    f"evidence: origin/evidence {ev_sha[:8]}\nverdict: preflight-fail\n\n"
                    "**What was asked:** preflight failed at 8T.\n"
                )
            },
        )
        r_fail = self.sb.clone("ship-04-fail")
        brief_fail, _, _ = self._run(r_fail, can={"shell", "repo-write", "workflow-dispatch"})
        rel_fail = self._section(brief_fail, "## Release due (P1)")
        self.assertIn("gate-failed", rel_fail)
        self.assertNotIn("ready-to-publish", rel_fail)

        # (d) Recorded preflight-pass -> ready-to-publish
        self._reset(
            {"release-0-5-18": base_rel + f'candidate_pin = "{pin_sha}"\n'},
            queue_text="# repo: lmmx/mibz2\nbench-release-preflight master p\n",
            deltas={
                "2026-11-28-rel-pass.md": (
                    f"claim: release-0-5-18\nby: antigravity\noutcome: open\n"
                    f"evidence: origin/evidence {ev_sha[:8]}\nverdict: preflight-pass\n\n"
                    "**What was asked:** preflight passed.\n"
                )
            },
        )
        r_pass = self.sb.clone("ship-04-pass")
        brief_pass, status_pass, _ = self._run(
            r_pass, can={"shell", "repo-write", "workflow-dispatch"}
        )
        for out in (brief_pass, status_pass):
            rel_p = self._section(out, "## Release due (P1)")
            self.assertIn("ready-to-publish", rel_p)
            self.assertIn(pin_sha[:8], rel_p)

        # (e) Corrupt sidecar on evidence branch -> fail closed to unknown (never ready-to-publish)
        self._ev(
            {"release-preflight/run-20261128T030000Z.tar.gz": pin_sha},
            sidecar_override={"release-preflight/run-20261128T030000Z.tar.gz": "0" * 64},
        )
        r_bad = self.sb.clone("ship-04-bad")
        brief_bad, _, _ = self._run(r_bad, can={"shell", "repo-write", "workflow-dispatch"})
        rel_bad = self._section(brief_bad, "## Release due (P1)")
        self.assertIn("`unknown`", rel_bad)
        self.assertNotIn("ready-to-publish", rel_bad)

    # Fixture (5): blocked release becomes resumable on dependency completion via normal transitions
    def test_ship_05_blocked_release_resumable_on_dependency_done(self) -> None:
        """Blocked release becomes resumable on dependency completion using normal transitions."""
        self._ev({})
        self._reset({}, ledger_rows=[])
        _git(self.sb.seed, "tag", "v0.5.17")
        _git(self.sb.seed, "push", "origin", "v0.5.17")
        self._commit_default_change("src/open.rs", 1234)
        self._reset(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="blocked",
                    priority=1,
                    owned_paths=["CHANGELOG.md"],
                    links=["frontier/claims/pre-release-i9-gate.toml"],
                ),
                "pre-release-i9-gate": _claim_toml(
                    "pre-release-i9-gate",
                    kind="ops",
                    zone="striated",
                    status="done",
                    priority=1,
                    owned_paths=["bench/release_preflight.py"],
                    mechanisms=["release-preflight"],
                ),
            }
        )
        r = self.sb.clone("ship-05")
        brief_out, status_out, _ = self._run(r, can={"shell", "repo-write"})
        for out in (brief_out, status_out):
            rel = self._section(out, "## Release due (P1)")
            self.assertIn("resumable now", rel)
            self.assertIn("pre-release-i9-gate", rel)
            self.assertIn("frontier.py mark release-0-5-18 --status open", rel)
        # Normal transition reopens cleanly and allows normal CAS claim (no forced lease)
        res_mark = self.sb.run_frontier(r, "mark", "release-0-5-18", "--status", "open")
        self.assertEqual(res_mark.returncode, 0, res_mark.stderr + res_mark.stdout)
        _git(r, "add", "frontier/claims/release-0-5-18.toml")
        _git(r, "commit", "-m", "frontier: reopen release-0-5-18")
        _git(r, "push", "origin", "master")
        res_claim = self.sb.run_frontier(r, "claim", "release-0-5-18", "--by", "antigravity")
        self.assertEqual(res_claim.returncode, 0, res_claim.stderr + res_claim.stdout)
        self.assertIn("acquired release-0-5-18", res_claim.stdout)

    # Fixture (6): pinned candidate + branch work, metadata-only merge, perf deferral, invalidation
    def test_ship_06_candidate_survives_master_drift(self) -> None:
        """Pinned candidate tolerates metadata merges, defers perf merges, and invalidates on perf edits."""
        self._ev({})
        self._reset({}, ledger_rows=[])
        _git(self.sb.seed, "tag", "v0.5.17")
        _git(self.sb.seed, "push", "origin", "v0.5.17")
        self._commit_default_change("src/open.rs", 1234, body="// v1\n")
        rel_body = (
            _claim_toml(
                "release-0-5-18",
                kind="ops",
                zone="striated",
                status="open",
                priority=1,
                owned_paths=["CHANGELOG.md"],
            )
            + 'preflight_recipe = "bench-release-preflight"\n'
        )
        perf_claim = _claim_toml(
            "unrelated-perf",
            kind="build",
            zone="striated",
            status="open",
            priority=2,
            owned_paths=["src/other.rs"],
        )
        docs_claim = _claim_toml(
            "docs-update",
            kind="ops",
            zone="striated",
            status="open",
            priority=2,
            owned_paths=["docs/README.md"],
        )
        pin_sha = self._reset(
            {
                "release-0-5-18": rel_body,
                "unrelated-perf": perf_claim,
                "docs-update": docs_claim,
            },
            queue_text="# repo: lmmx/mibz2\nbench-release-preflight master p\n",
        )
        self._tag_ready("bench-release-preflight", pin_sha)

        # (a) Safe metadata-only merge on master MUST keep identical perf-fp and NOT invalidate!
        (self.sb.seed / "docs").mkdir(exist_ok=True)
        (self.sb.seed / "docs" / "note.md").write_text("metadata only\n", encoding="utf-8")
        _git(self.sb.seed, "add", "docs/note.md")
        _git(self.sb.seed, "commit", "-m", "docs: safe metadata note")
        _git(self.sb.seed, "push", "origin", "master")

        r1 = self.sb.clone("ship-06-meta")
        brief_1, status_1, mod1 = self._run(r1, can={"shell", "rust", "repo-write"})
        inv1 = mod1.candidate_invalidation_check(pin_sha, "origin/master")
        self.assertFalse(inv1["invalidated"])
        self.assertTrue(inv1["safe_metadata_only"])
        self.assertEqual(inv1["pinned_fp"], inv1["current_fp"])
        rel_1 = self._section(brief_1, "## Release due (P1)")
        self.assertIn("Candidate validation active", rel_1)
        self.assertIn(inv1["pinned_fp"], rel_1)
        # Active qualification does not defer other integrations.
        take_1 = self._section(brief_1, "## What you can take")
        perf_line = [ln for ln in take_1.splitlines() if "unrelated-perf" in ln][0]
        docs_line = [ln for ln in take_1.splitlines() if "docs-update" in ln][0]
        self.assertNotIn("defer merge", perf_line)
        self.assertNotIn("defer merge", docs_line)
        self.assertNotIn("defer merge until v0.5.18 publishes", status_1)

        # A new product change requires validation only if selected as a replacement.
        self._commit_default_change("src/open.rs", 1299, body="// corrected kernel\n")
        r2 = self.sb.clone("ship-06-inv")
        brief_2, _, mod2 = self._run(r2, can={"shell", "rust", "repo-write"})
        inv2 = mod2.candidate_invalidation_check(pin_sha, "origin/master")
        self.assertTrue(inv2["invalidated"])
        self.assertIn("src/open.rs", inv2["changed_perf_paths"])
        self.assertNotEqual(inv2["pinned_fp"], inv2["current_fp"])
        rel_2 = self._section(brief_2, "## Release due (P1)")
        self.assertNotIn("gate-failed", rel_2)
        self.assertIn("Substituting current master would change qualification inputs", rel_2)
        self.assertIn("src/open.rs", rel_2)

    # Fixture (7): passed candidate -> published-awaiting-reporting -> decays ONLY after done
    def test_ship_07_published_awaiting_reporting_decays_only_after_done(self) -> None:
        """Published tag remains P1 awaiting reporting and decays only after release is done."""
        self._ev({})
        self._reset({}, ledger_rows=[])
        _git(self.sb.seed, "tag", "v0.5.17")
        _git(self.sb.seed, "push", "origin", "v0.5.17")
        self._commit_default_change("src/open.rs", 1234)
        tag_sha = _git(self.sb.seed, "rev-parse", "HEAD")
        _git(self.sb.seed, "tag", "v0.5.18")
        _git(self.sb.seed, "push", "origin", "v0.5.18")
        self._reset(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="open",
                    priority=1,
                    owned_paths=["CHANGELOG.md"],
                )
            }
        )
        self._tag_ready("bench-release-scaling", tag_sha)
        r_pub = self.sb.clone("ship-07-pub")
        brief_p, status_p, _ = self._run(r_pub, can={"shell", "repo-write", "workflow-dispatch"})
        for out in (brief_p, status_p):
            rel = self._section(out, "## Release due (P1)")
            self.assertIn("published-awaiting-reporting", rel)
            self.assertIn("v0.5.18", rel)
            self.assertNotIn("- nothing", rel)

        # Mark release done -> pressure decays completely
        self._reset(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="done",
                    priority=1,
                    owned_paths=["CHANGELOG.md"],
                )
            }
        )
        r_done = self.sb.clone("ship-07-done")
        brief_d, status_d, _ = self._run(r_done, can={"shell", "repo-write", "workflow-dispatch"})
        for out in (brief_d, status_d):
            self.assertIn("- nothing", self._section(out, "## Release due (P1)"))

    # Fixture (8): optional experimental work cannot delay a ready release or steal release-critical P1
    def test_ship_08_optional_experimental_work_cannot_delay_ready_release(self) -> None:
        """Optional experimental or P2 research claims cannot delay a verified ready release."""
        self._ev({})
        self._reset({}, ledger_rows=[])
        _git(self.sb.seed, "tag", "v0.5.17")
        _git(self.sb.seed, "push", "origin", "v0.5.17")
        self._commit_default_change("src/open.rs", 1234)
        exp_claim = (
            _claim_toml(
                "forward-emission-bounded-slab-rescue",
                kind="build",
                zone="striated",
                status="open",
                priority=1,
                owned_paths=["src/open/lanes.rs"],
                mechanisms=["forward-anchor-lanes"],
            )
            + 'validation_kind = "adoption"\n'
        )
        p2_opt = _claim_toml(
            "plan-schedule-and-lazy-threshold",
            kind="build",
            zone="striated",
            status="open",
            priority=2,
            owned_paths=["src/parallel.rs"],
            mechanisms=["plan-schedule"],
        )
        pin_sha = self._reset(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="open",
                    priority=1,
                    owned_paths=["CHANGELOG.md"],
                    links=[
                        "frontier/claims/forward-emission-bounded-slab-rescue.toml",
                        "frontier/claims/plan-schedule-and-lazy-threshold.toml",
                    ],
                )
                + 'preflight_recipe = "bench-release-preflight"\n',
                "forward-emission-bounded-slab-rescue": exp_claim,
                "plan-schedule-and-lazy-threshold": p2_opt,
            },
            queue_text="# repo: lmmx/mibz2\nbench-release-preflight master p\n",
        )
        ev_sha = self._ev(
            {"release-preflight/run-20261128T030000Z.tar.gz": pin_sha},
            message="evidence: release-preflight/run-20261128T030000Z",
        )
        self._tag_ready("bench-release-preflight", pin_sha)
        self._reset(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="open",
                    priority=1,
                    owned_paths=["CHANGELOG.md"],
                    links=[
                        "frontier/claims/forward-emission-bounded-slab-rescue.toml",
                        "frontier/claims/plan-schedule-and-lazy-threshold.toml",
                    ],
                )
                + f'preflight_recipe = "bench-release-preflight"\ncandidate_pin = "{pin_sha}"\n',
                "forward-emission-bounded-slab-rescue": exp_claim,
                "plan-schedule-and-lazy-threshold": p2_opt,
            },
            queue_text="# repo: lmmx/mibz2\nbench-release-preflight master p\n",
            deltas={
                "2026-11-28-rel-pass.md": (
                    f"claim: release-0-5-18\nby: antigravity\noutcome: open\n"
                    f"evidence: origin/evidence {ev_sha[:8]}\nverdict: preflight-pass\n\n"
                    "**What was asked:** preflight passed.\n"
                )
            },
        )
        prs = [
            {
                "number": 1324,
                "title": "Bounded slab rescue",
                "body": "Claim: forward-emission-bounded-slab-rescue",
                "head": {"sha": pin_sha},
                "base": {"ref": "master"},
                "state": "open",
                "draft": False,
            },
            {
                "number": 1282,
                "title": "Plan schedule",
                "body": "Claim: plan-schedule-and-lazy-threshold",
                "head": {"sha": pin_sha},
                "base": {"ref": "master"},
                "state": "open",
                "draft": False,
            },
        ]
        r = self.sb.clone("ship-08")
        brief_out, _, _ = self._run(r, can={"shell", "repo-write", "workflow-dispatch"}, prs=prs)
        rel = self._section(brief_out, "## Release due (P1)")
        self.assertIn("ready-to-publish", rel)
        rev = self._section(brief_out, "## Awaiting review or merge")
        self.assertNotIn("[P1 release-critical]", rev)

    # Fixture (9): no default work, missing data, stale tags, conflicts, cap, needs_louis, dup PRs, workflow-dispatch
    def test_ship_09_edge_cases_unknown_stale_cap_owner_duplicates_and_dispatch(self) -> None:
        """Edge cases report unknown, stale tags, caps, conflicts, needs_louis, duplicates, and dispatch."""
        self._ev({})
        self._reset({}, ledger_rows=[])
        _git(self.sb.seed, "tag", "v0.5.17")
        _git(self.sb.seed, "push", "origin", "v0.5.17")

        # (a) No default work -> - nothing
        r0 = self.sb.clone("ship-09a")
        brief_0, _, _ = self._run(r0, can={"shell", "repo-write"})
        self.assertIn("- nothing", self._section(brief_0, "## Release due (P1)"))

        # (b) Missing PR discovery while release is live -> fail-closed unknown RETAINING unresolved release
        old_sha = self._commit_default_change("src/open.rs", 1234)
        pin_sha = self._reset(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="open",
                    priority=1,
                    owned_paths=["CHANGELOG.md"],
                    links=["frontier/claims/gate-idea.toml"],
                )
                + f'preflight_recipe = "bench-release-preflight"\ncandidate_pin = "{old_sha}"\n',
                "gate-idea": _claim_toml(
                    "gate-idea",
                    kind="ops",
                    zone="striated",
                    status="idea",
                    priority=1,
                    owned_paths=["bench/g.py"],
                    mechanisms=["release-preflight"],
                ),
            },
            max_open_claims=1,
        )
        r_unk = self.sb.clone("ship-09-unk")
        brief_u, status_u, _ = self._run(
            r_unk, can={"shell", "repo-write"}, prs=None, pr_error="gh api 503"
        )
        for out in (brief_u, status_u):
            rel_u = self._section(out, "## Release due (P1)")
            self.assertIn("`unknown`", rel_u)
            self.assertIn("release-0-5-18", rel_u)
            self.assertIn("gh api 503", rel_u)
            r2r_u = self._section(out, "## Result-to-release")
            self.assertIn("release-0-5-18", r2r_u)
            self.assertIn("unknown", r2r_u)

        # (c) Stale ready/ tag (ready_pin != candidate_pin) + admission cap + duplicate PRs
        self._tag_ready("bench-release-preflight", pin_sha)
        dup_prs = [
            {
                "number": 2001,
                "title": "Rel PR 1",
                "body": "Claim: release-0-5-18",
                "head": {"sha": pin_sha},
                "base": {"ref": "master"},
                "state": "open",
                "draft": False,
            },
            {
                "number": 2002,
                "title": "Rel PR 2",
                "body": "Claim: release-0-5-18",
                "head": {"sha": pin_sha},
                "base": {"ref": "master"},
                "state": "open",
                "draft": False,
            },
        ]
        r_stale = self.sb.clone("ship-09-stale")
        brief_s, _, _ = self._run(r_stale, can={"shell", "repo-write"}, prs=dup_prs)
        rel_s = self._section(brief_s, "## Release due (P1)")
        self.assertIn("stale ready/bench-release-preflight tag", rel_s)
        self.assertIn("admission cap", rel_s)
        self.assertIn("duplicate open PRs for release-0-5-18", rel_s)

        # (d) Owner-only needs_louis + inaccessible workflow-dispatch + live hold conflict
        ev_sha = self._ev({"release-preflight/run-20261128T040000Z.tar.gz": pin_sha})
        self._reset(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="open",
                    priority=1,
                    owned_paths=["CHANGELOG.md"],
                    needs_louis="Owner approval required for exception.",
                )
                + f'preflight_recipe = "bench-release-preflight"\ncandidate_pin = "{pin_sha}"\n',
                "conflict-holder": _claim_toml(
                    "conflict-holder",
                    kind="ops",
                    zone="striated",
                    status="open",
                    priority=2,
                    owned_paths=["CHANGELOG.md"],
                ),
            },
            queue_text="# repo: lmmx/mibz2\nbench-release-preflight master p\n",
            deltas={
                "2026-11-28-rel-pass.md": (
                    f"claim: release-0-5-18\nby: antigravity\noutcome: open\n"
                    f"evidence: origin/evidence {ev_sha[:8]}\nverdict: preflight-pass\n\n"
                    "**What was asked:** preflight passed.\n"
                )
            },
        )
        ch = self.sb.clone("ship-09-conflict-holder")
        res_ch = self.sb.run_frontier(ch, "claim", "conflict-holder", "--by", "claude-code")
        self.assertEqual(res_ch.returncode, 0, res_ch.stderr + res_ch.stdout)
        r_nodisp = self.sb.clone("ship-09-nodisp")
        # Worker lacks workflow-dispatch capability AND release has needs_louis + path conflict
        brief_nd, _, _ = self._run(r_nodisp, can={"shell", "repo-write"})
        rel_nd = self._section(brief_nd, "## Release due (P1)")
        self.assertNotIn("ready-to-publish", rel_nd)
        self.assertIn("needs_louis", rel_nd)
        self.assertIn("blocked by live hold conflict-holder", rel_nd)
        self.assertIn("workflow-dispatch", rel_nd)

    # Live reproduction of the overnight v0.5.18 stall state
    def test_ship_10_reproduces_v0_5_18_overnight_stall_with_persistent_p1(self) -> None:
        """Reproduces the v0.5.18 overnight stall and verifies persistent P1 + review ordering."""
        self._ev({})
        self._reset({}, ledger_rows=[])
        _git(self.sb.seed, "tag", "v0.5.17")
        _git(self.sb.seed, "push", "origin", "v0.5.17")
        self._commit_default_change("src/open.rs", 1234, body="// #1234\n")
        sha = self._commit_default_change("src/open.rs", 1246, body="// #1246\n")
        self._reset(
            {
                "release-0-5-18": _claim_toml(
                    "release-0-5-18",
                    kind="ops",
                    zone="striated",
                    status="blocked",
                    priority=1,
                    owned_paths=["CHANGELOG.md", "Cargo.toml", "pyproject.toml"],
                    links=[
                        "https://github.com/lmmx/mibz2/pull/1234",
                        "frontier/claims/pre-release-i9-gate.toml",
                        "https://github.com/lmmx/mibz2/pull/1256",
                        "frontier/claims/plan-schedule-and-lazy-threshold.toml",
                    ],
                ),
                "pre-release-i9-gate": _claim_toml(
                    "pre-release-i9-gate",
                    kind="ops",
                    zone="striated",
                    status="open",
                    priority=1,
                    owned_paths=["bench/release_preflight.py"],
                    mechanisms=["release-preflight"],
                ),
                "plan-schedule-and-lazy-threshold": _claim_toml(
                    "plan-schedule-and-lazy-threshold",
                    kind="build",
                    zone="striated",
                    status="open",
                    priority=2,
                    owned_paths=["src/parallel.rs"],
                    mechanisms=["plan-schedule"],
                ),
                "forward-emission-bounded-slab-rescue": _claim_toml(
                    "forward-emission-bounded-slab-rescue",
                    kind="build",
                    zone="striated",
                    status="open",
                    priority=1,
                    owned_paths=["src/open/lanes.rs"],
                    mechanisms=["forward-anchor-lanes"],
                )
                + 'validation_kind = "adoption"\n',
            },
            queue_text="# repo: lmmx/mibz2\nbench-old master o\n",
        )
        self._tag_ready("bench-old", sha)
        self._ev({"old/run-20261127T230000Z.tar.gz": sha})
        prs = [
            {
                "number": 1324,
                "title": "Bounded slab rescue",
                "body": "Claim: forward-emission-bounded-slab-rescue",
                "head": {"sha": sha},
                "base": {"ref": "master"},
                "state": "open",
                "draft": False,
            },
            {
                "number": 1282,
                "title": "Plan schedule",
                "body": "Claim: plan-schedule-and-lazy-threshold",
                "head": {"sha": sha},
                "base": {"ref": "master"},
                "state": "open",
                "draft": False,
            },
            {
                "number": 1256,
                "title": "Enforce i9 pre-release gate",
                "body": "Claim: pre-release-i9-gate",
                "head": {"sha": sha},
                "base": {"ref": "master"},
                "state": "open",
                "draft": False,
            },
        ]
        r = self.sb.clone("ship-10-v0518")
        brief_out, status_out, _ = self._run(r, can={"shell", "rust", "repo-write"}, prs=prs)
        for out in (brief_out, status_out):
            rel = self._section(out, "## Release due (P1)")
            self.assertNotIn("- nothing", rel)
            self.assertIn("release-0-5-18", rel)
            self.assertIn("pre-release-i9-gate", rel)
            self.assertIn("PR #1256", rel)
            self.assertIn("take-review pre-release-i9-gate", rel)
            self.assertIn("§5c worker-count recalibration", rel)
            rev = self._section(out, "## Awaiting review or merge")
            self.assertLess(
                rev.index("pre-release-i9-gate"), rev.index("forward-emission-bounded-slab-rescue")
            )
            self.assertLess(
                rev.index("pre-release-i9-gate"), rev.index("plan-schedule-and-lazy-threshold")
            )
            # Only pre-release-i9-gate is tagged P1 release-critical (not optional experiments)
            p1_lines = [ln for ln in rev.splitlines() if "[P1 release-critical]" in ln]
            self.assertEqual(len(p1_lines), 1)
            self.assertIn("pre-release-i9-gate", p1_lines[0])


class TestBriefRule(unittest.TestCase):
    """Claim brief-state-first: the brief prints the state first and the rule only when this checkout has not seen it."""

    def setUp(self) -> None:
        """Create a fresh isolated remote per test."""
        self._td = tempfile.TemporaryDirectory(prefix="frontier-brief-rule-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))

    def tearDown(self) -> None:
        """Remove temporary directories after each test."""
        self._td.cleanup()

    def _brief(self, repo: pathlib.Path, *args: str) -> str:
        r = self.sb.run_frontier(repo, "brief", "--can", "shell", *args)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        return r.stdout

    @staticmethod
    def _state(out: str) -> str:
        return out[out.index("## Needs Louis") :]

    def test_first_unchanged_changed_and_rules_flag(self) -> None:
        repo = self.sb.clone("brief-rule")
        rule = "Minimal brief block for tests."
        first = self._brief(repo)
        self.assertIn(rule, first, "a fresh checkout's first brief prints the rule")
        self.assertNotIn("changed since", first)

        second = self._brief(repo)
        self.assertNotIn(rule, second, "an unchanged rule is not reprinted")
        head = second.split("\n", 1)[0]
        self.assertRegex(
            head,
            r"^## The loop: unchanged since this checkout last printed it \(rule [0-9a-f]{12}\)$",
        )
        self.assertIn("--rules", second.split("\n## ", 1)[0])
        self.assertEqual(
            self._state(first), self._state(second), "the state section is byte-identical"
        )

        forced = self._brief(repo, "--rules")
        self.assertIn(rule, forced, "--rules prints the rule even when unchanged")
        self.assertEqual(self._state(first), self._state(forced))

        readme = repo / "frontier" / "README.md"
        readme.write_text(readme.read_text().replace(rule, rule.replace("tests.", "tests!")))
        changed = self._brief(repo)
        self.assertIn(
            "Minimal brief block for tests!", changed, "any byte change prints the rule again"
        )
        self.assertIn("changed since your last checkpoint", changed.split("\n## ", 1)[0])
        self.assertNotIn(
            "Minimal brief block for tests!", self._brief(repo), "the change is printed once"
        )

    def test_cursor_is_per_checkout_and_disposable(self) -> None:
        a, b = self.sb.clone("brief-a"), self.sb.clone("brief-b")
        self._brief(a)
        self.assertIn(
            "Minimal brief block for tests.",
            self._brief(b),
            "another checkout has not seen the rule",
        )
        cursor = a / ".git" / "frontier-brief-rule"
        self.assertTrue(cursor.exists())
        self.assertEqual(
            _git(a, "status", "--porcelain"), "", "the cursor never dirties the work tree"
        )
        cursor.unlink()
        self.assertIn(
            "Minimal brief block for tests.", self._brief(a), "a lost cursor reprints the rule"
        )
        cursor.write_text("not a digest\n")
        out = self._brief(a)
        self.assertIn(
            "Minimal brief block for tests.", out, "an unrecognised cursor reprints the rule"
        )


class TestLeaseAndConsolidationFreshness(unittest.TestCase):
    """Claim lease-and-consolidation-freshness: bounded --hours, pending consolidation exclusion, and cross-zone owned_paths."""

    def setUp(self) -> None:
        """Create a fresh isolated bare remote per test."""
        self._td = tempfile.TemporaryDirectory(prefix="frontier-freshness-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))

    def tearDown(self) -> None:
        """Remove temporary directories after each test."""
        self._td.cleanup()

    def test_claim_and_renew_bound_hours(self) -> None:
        """`claim`, `renew` and `take_review` refuse invalid --hours and accept 0.1..24."""
        repo = self.sb.clone("hours-agent")
        invalid = ("nan", "0", "-1", "0.05", "24.01", "1000", "inf", "-inf", "abc")

        for bad in invalid:
            r = self.sb.run_frontier(repo, "claim", "c1", "--by", "agent-a", "--hours", bad)
            self.assertNotEqual(r.returncode, 0, f"claim unexpectedly accepted --hours {bad}")
            self.assertIn("--hours", r.stderr)
        # No hold was created on origin by any refused attempt
        self.assertEqual(self.sb.run_frontier(repo, "holds").stdout.strip(), "")

        # Lower boundary 0.1 accepted
        r_min = self.sb.run_frontier(repo, "claim", "c1", "--by", "agent-a", "--hours", "0.1")
        self.assertEqual(r_min.returncode, 0, r_min.stdout + r_min.stderr)
        sess = _extract_session(r_min.stdout)

        # renew refuses every invalid value and leaves the hold intact
        for bad in invalid:
            r = self.sb.run_frontier(repo, "renew", "c1", "--session", sess, "--hours", bad)
            self.assertNotEqual(r.returncode, 0, f"renew unexpectedly accepted --hours {bad}")
            self.assertIn("--hours", r.stderr)

        # renew accepts both boundaries 0.1 and 24
        for good in ("0.1", "24"):
            r = self.sb.run_frontier(repo, "renew", "c1", "--session", sess, "--hours", good)
            self.assertEqual(
                r.returncode, 0, f"renew failed on --hours {good}: {r.stdout}{r.stderr}"
            )

        self.assertEqual(
            self.sb.run_frontier(repo, "release", "c1", "--session", sess).returncode, 0
        )

        # Upper boundary 24 accepted on claim
        r_max = self.sb.run_frontier(repo, "claim", "c2", "--by", "agent-a", "--hours", "24")
        self.assertEqual(r_max.returncode, 0, r_max.stdout + r_max.stderr)

        # take_review also enforces lifetime() bounds
        mod = _load_frontier_module(repo)
        for bad_val in (float("nan"), 0, -1, 24.1, float("inf"), True):
            with self.assertRaises(SystemExit):
                mod.take_review("c2", 1, "a" * 40, "reviewer", bad_val)

    def test_pending_pr_hides_consolidation_candidate_until_closed(self) -> None:
        """A claim named by an open PR disappears from brief's consolidation candidates and returns once closed unmerged."""
        swarm_src = REPO_ROOT / "frontier" / "tools" / "swarm.py"
        shutil.copy2(swarm_src, self.sb.seed / "frontier" / "tools" / "swarm.py")
        flag_delta = (
            "claim: c1\n"
            "by: agent-a\n"
            "outcome: done\n"
            "evidence: commit deadbeef\n\n"
            "**What was asked:** flag stale idea.\n"
            "**What I found:** idea-one is superseded.\n"
            "**Flag:** idea-one | rest | stale idea awaiting consolidation\n"
        )
        (self.sb.seed / "frontier" / "deltas" / "2026-11-29-flag-idea.md").write_text(flag_delta)
        _git(self.sb.seed, "add", ".")
        _git(self.sb.seed, "commit", "-m", "add swarm.py and consolidation flag")
        _git(self.sb.seed, "push", "origin", "master")

        repo = self.sb.clone("consolidation-agent")
        head_sha = _git(repo, "rev-parse", "HEAD")
        mod = _load_frontier_module(repo)

        def _capture_brief(prs: list[dict[str, object]]) -> str:
            buf = io.StringIO()
            with (
                mock.patch.object(mod, "read_open_prs", return_value=(prs, None)),
                contextlib.redirect_stdout(buf),
            ):
                mod.brief({"shell"})
            return buf.getvalue()

        # Before any PR: idea-one is a consolidation candidate in brief and status
        before = _capture_brief([])
        self.assertIn("consolidate idea-one", before)
        with mock.patch.object(mod, "read_open_prs", return_value=([], None)):
            self.assertIn("consolidate idea-one", mod.render())

        # With an open PR naming Claim: idea-one: absent from consolidation candidates
        open_pr = [
            {
                "number": 999,
                "title": "Consolidate idea-one",
                "body": "Claim: idea-one\n\nRest idea-one.",
                "head": {"sha": head_sha},
                "base": {"ref": "master"},
                "state": "open",
                "draft": False,
            }
        ]
        during = _capture_brief(open_pr)
        consolidation_section = during.split("## Consolidation:", 1)[1].split("\n## ", 1)[0]
        self.assertNotIn("consolidate idea-one", consolidation_section)
        with mock.patch.object(mod, "read_open_prs", return_value=(open_pr, None)):
            status_during = mod.render()
            status_cons = status_during.split("## Consolidation and utility", 1)[1].split(
                "\n## ", 1
            )[0]
            self.assertNotIn("consolidate idea-one", status_cons)

        # Once the PR closes unmerged: present again in brief
        after = _capture_brief([])
        self.assertIn("consolidate idea-one", after)

    def test_smooth_claim_owned_paths_conflict_checked_for_every_zone(self) -> None:
        """A smooth claim whose owned_paths overlap a live hold is refused; one declaring none is unaffected."""
        claims_dir = self.sb.seed / "frontier" / "claims"
        (claims_dir / "smooth-overlap.toml").write_text(
            _claim_toml(
                "smooth-overlap",
                zone="smooth",
                owned_paths=["bench/workstation-queue.txt"],
            )
        )
        (claims_dir / "smooth-unowned.toml").write_text(
            _claim_toml(
                "smooth-unowned",
                zone="smooth",
                owned_paths=[],
            )
        )
        _git(self.sb.seed, "add", ".")
        _git(self.sb.seed, "commit", "-m", "add smooth overlap and unowned claims")
        _git(self.sb.seed, "push", "origin", "master")

        a = self.sb.clone("agent-a")
        b = self.sb.clone("agent-b")
        c = self.sb.clone("agent-c")

        # Striated hold owns bench/workstation-queue.txt
        r_a = self.sb.run_frontier(a, "claim", "run-a", "--by", "agent-a")
        self.assertEqual(r_a.returncode, 0, r_a.stdout + r_a.stderr)
        sess_a = _extract_session(r_a.stdout)

        # Smooth claim declaring overlapping owned_paths is refused
        r_ov = self.sb.run_frontier(b, "claim", "smooth-overlap", "--by", "agent-b")
        self.assertNotEqual(r_ov.returncode, 0)
        self.assertIn("bench/workstation-queue.txt", r_ov.stderr)
        self.assertIn("run-a", r_ov.stderr)

        # Smooth claim declaring no owned_paths is unaffected
        r_ok = self.sb.run_frontier(b, "claim", "smooth-unowned", "--by", "agent-b")
        self.assertEqual(r_ok.returncode, 0, r_ok.stdout + r_ok.stderr)
        sess_b = _extract_session(r_ok.stdout)

        # Consolidation hold edits only a claim file, so it remains unaffected
        r_cons = self.sb.run_frontier(
            c, "claim", "smooth-overlap", "--by", "agent-c", "--consolidate"
        )
        self.assertEqual(r_cons.returncode, 0, r_cons.stdout + r_cons.stderr)
        sess_c = _extract_session(r_cons.stdout)
        self.assertEqual(
            self.sb.run_frontier(c, "release", "smooth-overlap", "--session", sess_c).returncode,
            0,
        )

        # Release run-a; smooth-overlap can now acquire and protect its owned_paths against striated claims
        self.assertEqual(
            self.sb.run_frontier(a, "release", "run-a", "--session", sess_a).returncode, 0
        )
        self.assertEqual(
            self.sb.run_frontier(b, "release", "smooth-unowned", "--session", sess_b).returncode,
            0,
        )
        r_sm = self.sb.run_frontier(b, "claim", "smooth-overlap", "--by", "agent-b")
        self.assertEqual(r_sm.returncode, 0, r_sm.stdout + r_sm.stderr)

        r_str = self.sb.run_frontier(c, "claim", "run-a", "--by", "agent-c")
        self.assertNotEqual(r_str.returncode, 0)
        self.assertIn("bench/workstation-queue.txt", r_str.stderr)
        self.assertIn("smooth-overlap", r_str.stderr)


secrets_counter = [0]


FAKE_PIN = "a" * 40
OTHER_PIN = "b" * 40


def _qs(entries=(), ready=None, hold=(), evidence=None, state="starved"):
    """A synthetic verified queue state: no git is touched while bundles are pre-inspected."""
    evidence = evidence or {}
    bundles_by_dir, cache = {}, {}
    for i, (d, pins) in enumerate(evidence.items()):
        rel = f"{d}/run-{i}.tar.gz"
        bundles_by_dir.setdefault(d, []).append(rel)
        cache[rel] = {"commits": set(pins), "sha256": "", "sidecar": "missing"}
    return {
        "state": state,
        "reason": "fixture",
        "runnable": [],
        "ready_count": 0,
        "held_tags": [],
        "entries": [(r, f"bench/{r}", f"{r} bench/{r} what") for r in entries],
        "ready_tags": dict(ready or {}),
        "hold_tags": set(hold),
        "ev_sha": "0" * 40,
        "tree_files": set(),
        "bundles_by_dir": bundles_by_dir,
        "bundle_cache": cache,
    }


def _receipts(recipe, pin, stamp="20261203T120000Z", **events):
    """{attempt: {event: receipt}} for one attempt, the shape workstation_receipts.read gives."""
    attempt = f"{recipe}/{stamp}-{pin[:12]}"
    at = f"{stamp[:4]}-{stamp[4:6]}-{stamp[6:8]}T{stamp[9:11]}:{stamp[11:13]}:{stamp[13:15]}Z"
    started = {"recipe": recipe, "pin": pin, "started_at": at, "attempt": attempt}
    started.update(events.pop("started", {}))
    return {attempt: {"started": started, **events}}


COOP = {
    "cooperative": True,
    "registration": "r" * 16,
    "batches": 2,
    "batch_seconds": 600,
    "purpose": "comparative-development",
    "investigation": "explore--coop",
}


class TestReceiptDeclaredBundles(unittest.TestCase):
    """evidence-archive-directory-lookup: a run script may archive outside the recipe's name."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.mod = _load_frontier_module(REPO_ROOT)

    def qs(self, recipe, pin, rel, *, receipt_recipe=None, bundle_pins=None, tree=True, **info):
        q = _qs()
        q["attempts"] = _receipts(
            receipt_recipe or recipe, pin, evidence={"bundle": rel, "run": rel[:-7]}
        )
        q["bundles_by_dir"].setdefault(rel.split("/", 1)[0], []).append(rel)
        q["bundle_cache"][rel] = {
            "commits": set(bundle_pins or [pin]),
            "sha256": "",
            "sidecar": "missing",
            **info,
        }
        q["tree_files"] = {rel} if tree else set()
        return q

    def test_receipt_declared_directory_is_found_by_both_readers(self) -> None:
        rel = "x-physical-runs/run-20261203T120000Z.tar.gz"
        q = self.qs("bench-x", FAKE_PIN, rel)
        self.assertEqual(self.mod._recipe_bundles(q, "bench-x"), [rel])
        self.assertTrue(self.mod._archive_has_pin(q, "bench-x", FAKE_PIN))
        self.assertEqual(self.mod.pin_lifecycle(q, "bench-x", FAKE_PIN)[0], "complete")
        ev = self.mod._inspect_recipe_evidence("bench-x", FAKE_PIN, q)
        self.assertIsNone(ev["error"])
        self.assertEqual([m["rel"] for m in ev["matched"]], [rel])

    def test_conventional_layouts_unchanged_and_not_duplicated(self) -> None:
        for d in ("bench-x", "x"):
            rel = f"{d}/run-20261203T120000Z.tar.gz"
            q = self.qs("bench-x", FAKE_PIN, rel)
            self.assertEqual(self.mod._recipe_bundles(q, "bench-x"), [rel])
            self.assertTrue(self.mod._archive_has_pin(q, "bench-x", FAKE_PIN))
        q = _qs(evidence={"x": [FAKE_PIN]})
        q["attempts"] = {}
        self.assertEqual(self.mod._recipe_bundles(q, "bench-x"), q["bundles_by_dir"]["x"])

    def test_exploratory_archives_never_count(self) -> None:
        rel = "exploratory/run-20261203T120000Z.tar.gz"
        q = self.qs("bench-x", FAKE_PIN, rel)
        for r in q["attempts"].values():  # the lane labels every receipt of the attempt
            r["started"]["lane"] = r["evidence"]["lane"] = "exploratory"
        self.assertEqual(self.mod._recipe_bundles(q, "bench-x"), [])
        self.assertFalse(self.mod._archive_has_pin(q, "bench-x", FAKE_PIN))
        self.assertNotEqual(self.mod.pin_lifecycle(q, "bench-x", FAKE_PIN)[0], "complete")

    def test_cooperative_and_partial_never_count(self) -> None:
        q = self.qs("bench-x", FAKE_PIN, "cooperative/run-1.tar.gz")
        self.assertEqual(self.mod._recipe_bundles(q, "bench-x"), [])
        self.assertFalse(self.mod._archive_has_pin(q, "bench-x", FAKE_PIN))
        q = self.qs("bench-x", FAKE_PIN, "x-runs/run-1.tar.gz", final=False)
        self.assertFalse(self.mod._archive_has_pin(q, "bench-x", FAKE_PIN))
        self.assertEqual(self.mod._inspect_recipe_evidence("bench-x", FAKE_PIN, q)["matched"], [])

    def test_sidecar_mismatch_still_fails_closed(self) -> None:
        q = self.qs("bench-x", FAKE_PIN, "x-runs/run-1.tar.gz", sidecar="mismatch")
        ev = self.mod._inspect_recipe_evidence("bench-x", FAKE_PIN, q)
        self.assertIn("sidecar mismatch", ev["error"])

    def test_no_cross_recipe_claim_and_pin_still_checked(self) -> None:
        rel = "shared-runs/run-1.tar.gz"
        q = self.qs("bench-x", FAKE_PIN, rel, receipt_recipe="bench-y")
        self.assertEqual(self.mod._recipe_bundles(q, "bench-x"), [])
        self.assertFalse(self.mod._archive_has_pin(q, "bench-x", FAKE_PIN))
        self.assertEqual(self.mod._recipe_bundles(q, "bench-y"), [rel])
        q = self.qs("bench-x", FAKE_PIN, rel, bundle_pins=[OTHER_PIN])
        self.assertFalse(self.mod._archive_has_pin(q, "bench-x", FAKE_PIN))
        ev = self.mod._inspect_recipe_evidence("bench-x", FAKE_PIN, q)
        self.assertEqual((ev["matched"], ev["superseded"]), ([], [rel]))

    def test_declared_path_missing_from_tree_is_skipped(self) -> None:
        q = self.qs("bench-x", FAKE_PIN, "x-runs/run-1.tar.gz", tree=False)
        self.assertEqual(self.mod._recipe_bundles(q, "bench-x"), [])
        self.assertFalse(self.mod._archive_has_pin(q, "bench-x", FAKE_PIN))


class TestCooperativeLifecycleIntegration(unittest.TestCase):
    """coop-frontier-integration: receipts-first supply and evidence (LIFECYCLE.md)."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.mod = _load_frontier_module(REPO_ROOT)

    def qs(self, attempts=None, **kw):
        q = _qs(**kw)
        q["attempts"] = attempts or {}
        return q

    def test_baseline_only_and_partial_bundles_are_not_candidate_evidence(self) -> None:
        q = self.qs(
            entries=["bench-x"], ready={"bench-x": FAKE_PIN}, evidence={"x": [FAKE_PIN, OTHER_PIN]}
        )
        rel = q["bundles_by_dir"]["x"][0]
        q["bundle_cache"][rel]["candidates"] = {OTHER_PIN}  # FAKE_PIN recorded as `base` only
        self.assertFalse(self.mod.pin_has_evidence(q, "bench-x", FAKE_PIN))
        self.assertTrue(self.mod.pin_has_evidence(q, "bench-x", OTHER_PIN))
        q = self.qs(entries=["bench-x"], ready={"bench-x": FAKE_PIN}, evidence={"x": [FAKE_PIN]})
        q["bundle_cache"][q["bundles_by_dir"]["x"][0]]["final"] = False  # one batch of several
        self.assertFalse(self.mod.pin_has_evidence(q, "bench-x", FAKE_PIN))
        self.assertEqual(self.mod.workstation_ledger(q)["outstanding"], [("bench-x", FAKE_PIN)])

    def test_a_finished_exploratory_run_is_consumed_not_occupied_capacity(self) -> None:
        rel = "exploratory/bench-x/20261203T120000Z.tar.gz"
        att = _receipts(
            "bench-x",
            FAKE_PIN,
            started={"lane": "exploratory"},
            evidence={"bundle": rel, "run": rel[:-7], "lane": "exploratory"},
        )
        q = self.qs(att, entries=["bench-x"], ready={"bench-x": FAKE_PIN})
        led = self.mod.workstation_ledger(q)
        self.assertEqual((led["outstanding"], led["evidenced"]), ([], []))
        self.assertEqual([c[:3] for c in led["consumed"]], [("bench-x", FAKE_PIN, "exploratory")])

    def test_a_running_exploratory_run_still_occupies_the_workstation(self) -> None:
        att = _receipts("bench-x", FAKE_PIN, started={"lane": "exploratory"})
        q = self.qs(att, entries=["bench-x"], ready={"bench-x": FAKE_PIN})
        led = self.mod.workstation_ledger(q)
        self.assertEqual((led["outstanding"], led["consumed"]), ([("bench-x", FAKE_PIN)], []))

    def test_a_recipe_named_exploratory_does_not_read_the_exploratory_archive(self) -> None:
        q = _qs()
        q["bundles_by_dir"]["exploratory"] = ["exploratory/bench-y/1.tar.gz"]
        self.assertEqual(self.mod._recipe_bundles(q, "bench-exploratory"), [])

    def test_failed_and_superseded_attempts_are_consumed_not_supply(self) -> None:
        failed = _receipts(
            "bench-x", FAKE_PIN, ended={"exit": 1, "ended_at": "2026-12-03T12:30:00Z"}
        )
        q = self.qs(failed, entries=["bench-x"], ready={"bench-x": FAKE_PIN})
        led = self.mod.workstation_ledger(q)
        self.assertEqual(led["outstanding"], [])
        self.assertEqual(
            [c[:3] for c in led["consumed"]], [("bench-x", FAKE_PIN, "recovery-required")]
        )
        self.assertEqual(led["state"], "clear")
        run, consumed, coop = self.mod.split_supply(q, [("bench-x", FAKE_PIN)])
        self.assertEqual((run, len(consumed), coop), ([], 1, []))
        self.assertEqual(self.mod.queue_supply_state(run, coop), "starved")
        sus = _receipts(
            "bench-y", OTHER_PIN, started=COOP, suspended={"reason": "superseded", "pin": OTHER_PIN}
        )
        q = self.qs(sus, entries=["bench-y"], ready={"bench-y": OTHER_PIN})
        self.assertEqual(self.mod.split_supply(q, [("bench-y", OTHER_PIN)])[1][0][2], "superseded")

    def test_final_cooperative_receipt_is_evidence_without_archive_discovery(self) -> None:
        batch = {
            "index": 0,
            "registration": COOP["registration"],
            "completeness": "partial",
            "effort_seconds": 500,
        }
        last = {**batch, "index": 1, "completeness": "final"}
        evd = {"completeness": "final", "roles": {"candidate": FAKE_PIN}, "run": "x/r"}
        done = _receipts(
            "bench-c",
            FAKE_PIN,
            started=COOP,
            **{"batch-0000": batch},
            **{"batch-0001": last},
            evidence=evd,
            ended={"exit": 0, "ended_at": "2026-12-03T13:00:00Z"},
        )
        q = self.qs(done, entries=["bench-c"], ready={"bench-c": FAKE_PIN})
        self.assertTrue(self.mod.pin_has_evidence(q, "bench-c", FAKE_PIN))
        self.assertEqual(self.mod.workstation_ledger(q)["evidenced"], [("bench-c", FAKE_PIN)])
        self.assertEqual(
            self.mod._registered_purpose(q, "bench-c", FAKE_PIN),
            ("comparative-development", "explore--coop"),
        )
        # one partial batch alone is progress: pending supply, never evidence
        part = _receipts("bench-c", FAKE_PIN, started=COOP, **{"batch-0000": batch})
        q = self.qs(part, entries=["bench-c"], ready={"bench-c": FAKE_PIN})
        self.assertFalse(self.mod.pin_has_evidence(q, "bench-c", FAKE_PIN))
        run, consumed, coop = self.mod.split_supply(q, [("bench-c", FAKE_PIN)])
        self.assertEqual((run, consumed), ([("bench-c", FAKE_PIN)], []))
        self.assertEqual(coop[0][2], "yielded")
        self.assertEqual(self.mod.queue_supply_state(run, coop), "cooperative")
        # a fresh entry beside it is ordinary supply
        run2 = run + [("bench-fresh", OTHER_PIN)]
        self.assertEqual(self.mod.queue_supply_state(run2, coop), "replenished")

    def _pressure(self, state, claims):
        q = self.qs(entries=[], state=state)
        return self.mod._workstation_pressure(claims, {}, [], [], None, [], set(), q)

    def test_five_replenishment_cases(self) -> None:
        def run_claim(i):
            return {
                "id": f"run-{i}",
                "status": "open",
                "kind": "run",
                "priority": 2,
                "owned_paths": [f"bench/r{i}.sh"],
                "mechanisms": [],
                "needs": [],
                "title": "t",
            }

        claims = [run_claim(i) for i in range(3)]
        starved = self._pressure("starved", claims)  # no runnable work: existing pressure
        self.assertEqual(len(starved["actionable"]), 3)
        coop = self._pressure("cooperative", claims)  # pending cooperative only: one short
        self.assertTrue(coop["active"])
        self.assertEqual(len(coop["actionable"]), 1)
        self.assertEqual(len(coop["effective_priority"]), 1)
        self.assertIn("attract at most one experiment", coop["status_note"])
        for state in ("replenished", "unknown"):  # fresh supply present / unknown: none
            p = self._pressure(state, claims)
            self.assertFalse(p["active"])
            self.assertEqual(p["effective_priority"], {})
        claims[0]["status"] = "review"  # one already on its way: attract nothing more
        busy = self._pressure("cooperative", claims)
        self.assertEqual(busy["actionable"], [])
        self.assertFalse(busy["active"])

    def _bundle(self, members):
        """An evidence commit holding one tarball with `members`; returns (commit, rel)."""
        import io as _io
        import tarfile as _tar

        tmp = pathlib.Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, tmp, True)
        _git(tmp, "init", "-q")
        buf = _io.BytesIO()
        with _tar.open(fileobj=buf, mode="w:gz") as tf:
            for name, text in members.items():
                data = text.encode()
                info = _tar.TarInfo(f"run/{name}")
                info.size = len(data)
                tf.addfile(info, _io.BytesIO(data))
        (tmp / "x").mkdir()
        (tmp / "x" / "run.tar.gz").write_bytes(buf.getvalue())
        _git(tmp, "add", "-A")
        _git(tmp, "commit", "-qm", "e")
        old = self.mod.REPO
        self.mod.REPO = tmp
        self.addCleanup(setattr, self.mod, "REPO", old)
        return _git(tmp, "rev-parse", "HEAD").strip(), "x/run.tar.gz"

    def test_bundle_roles_and_malformed_completeness_fail_closed(self) -> None:
        ev, rel = self._bundle(
            {"commits.txt": f"{FAKE_PIN}\ncandidate {FAKE_PIN}\nbase {OTHER_PIN}\n"}
        )
        info = self.mod._bundle_inspect(ev, rel)
        self.assertEqual((info["candidates"], info["final"]), ({FAKE_PIN}, None))
        ev, rel = self._bundle({"commits.txt": f"head {FAKE_PIN}\nbase {FAKE_PIN}\n"})  # A/A
        self.assertEqual(self.mod._bundle_inspect(ev, rel)["candidates"], {FAKE_PIN})
        ev, rel = self._bundle({"commits.txt": f"{FAKE_PIN}\n", "completeness.json": "{broken"})
        with self.assertRaises(ValueError):
            self.mod._bundle_inspect(ev, rel)
        bad = json.dumps({"completeness": "final", "batch": 0, "batches": 3})  # contradictory
        ev, rel = self._bundle({"commits.txt": f"{FAKE_PIN}\n", "completeness.json": bad})
        with self.assertRaises(ValueError):
            self.mod._bundle_inspect(ev, rel)
        part = json.dumps({"completeness": "partial", "batch": 0, "batches": 3})
        ev, rel = self._bundle({"commits.txt": f"{FAKE_PIN}\n", "completeness.json": part})
        self.assertIs(self.mod._bundle_inspect(ev, rel)["final"], False)

    def test_receipt_cited_findings_circulate_with_provenance(self) -> None:
        import importlib.util

        spec = importlib.util.spec_from_file_location(
            "conditions_under_test", REPO_ROOT / "frontier" / "tools" / "research_conditions.py"
        )
        cond = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cond)
        rows, errs = cond.parse_findings(
            "observation\tworkers 1.08x faster at 20 threads\treceipts/bench-c/20261203T120000Z-aaaaaaaaaaaa/evidence.json\t\n"
            "observation\tfirst batch leans workers\treceipts/bench-c/20261203T120000Z-aaaaaaaaaaaa/batch-0000.json\t\n"
            "observation\t12.3 s\t\t\n"
        )
        self.assertEqual(errs, [])
        final, partial, raw = cond.circulating([("explore--coop", "abc:findings.tsv", True, rows)])
        self.assertIn(
            "physical, receipts of bench-c/20261203T120000Z-aaaaaaaaaaaa", final["standing"]
        )
        self.assertIn("partial evidence", partial["standing"])
        self.assertIn("not final", partial["standing"])
        self.assertTrue(raw["standing"].startswith("conjecture"))  # a bare timing is not promoted


class TestWorkstationLedger(unittest.TestCase):
    """The whole-queue exact-pin ledger the pulse barrier reads (pulsed-flux; from #1540)."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.mod = _load_frontier_module(REPO_ROOT)

    def test_ledger_classifies_every_signalled_entry(self) -> None:
        qs = _qs(
            entries=["bench-done", "bench-run", "bench-held", "bench-unsignalled"],
            ready={
                "bench-done": FAKE_PIN,
                "bench-run": OTHER_PIN,
                "bench-held": OTHER_PIN,
                "bench-old": FAKE_PIN,
                "bench-bare": OTHER_PIN,
            },
            hold=["bench-held"],
            evidence={"done": [FAKE_PIN], "old": [FAKE_PIN]},
        )
        led = self.mod.workstation_ledger(qs)
        self.assertEqual(led["state"], "outstanding")
        self.assertEqual(led["outstanding"], [("bench-run", OTHER_PIN)])
        self.assertEqual(led["evidenced"], [("bench-done", FAKE_PIN)])
        self.assertEqual((led["held"], led["unsignalled"]), (["bench-held"], ["bench-unsignalled"]))
        self.assertEqual(
            led["orphans"], [("bench-bare", OTHER_PIN, False), ("bench-old", FAKE_PIN, True)]
        )
        # A re-pinned recipe: its old evidence no longer covers the tag, so it is outstanding.
        qs["ready_tags"]["bench-done"] = OTHER_PIN
        led = self.mod.workstation_ledger(qs)
        self.assertIn(("bench-done", OTHER_PIN), led["outstanding"])
        # Clearing the outstanding pin clears the ledger: one completed queue suffices.
        qs = _qs(
            entries=["bench-done"], ready={"bench-done": FAKE_PIN}, evidence={"done": [FAKE_PIN]}
        )
        self.assertEqual(self.mod.workstation_ledger(qs)["state"], "clear")

    def test_unknown_queue_state_is_unknown(self) -> None:
        self.assertEqual(
            self.mod.workstation_ledger({"state": "unknown", "reason": "x"})["state"], "unknown"
        )

    def test_invalid_bundle_is_unknown_not_clear(self) -> None:
        qs = _qs(entries=["bench-x"], ready={"bench-x": FAKE_PIN})
        qs["bundles_by_dir"] = {"x": ["x/broken.tar.gz"]}  # not pre-inspected: git cannot read it
        self.assertEqual(self.mod.workstation_ledger(qs)["state"], "unknown")


def _pc(cid, **kw):
    """A parsed claim dict for pure supply tests."""
    base = {
        "id": cid,
        "title": f"t {cid}",
        "kind": "build",
        "zone": "striated",
        "needs": ["shell"],
        "priority": 2,
        "status": "idea",
        "question": "q",
        "why": "w",
        "stop_test": "Paired i9 workstation validation of the prototype.",
        "done_when": "Frozen workstation recipe and i9 evidence.",
        "owned_paths": ["src/x.rs"],
        "links": [],
    }
    base.update(kw)
    return base


def _pr(n, cid, sha=FAKE_PIN, draft=False):
    return {"number": n, "body": f"Claim: {cid}\n\nbody", "draft": draft, "head": {"sha": sha}}


class TestPrototypeSupply(unittest.TestCase):
    """workstation-prototype-supply's frozen fixtures (its stop_test), on the pure functions."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.mod = _load_frontier_module(REPO_ROOT)

    def _pressure(self):
        return {"review_ready": [], "actionable": [], "in_progress": [], "effective_priority": {}}

    def supply(self, claims, prs, qs, holds=None, preserved=None, can=None):
        return self.mod.prototype_supply(
            claims, self._pressure(), prs, [], holds or {}, qs, preserved=preserved or {}, can=can
        )

    def test_starved_queue_with_exact_pin_prototype_is_supply_without_priority_change(self) -> None:
        claims = [_pc("proto", expected_utility=3), _pc("lesser", priority=3)]
        prs = [_pr(10, "proto"), _pr(11, "lesser", sha=OTHER_PIN)]
        out = self.supply(claims, prs, _qs())
        self.assertEqual([c["id"] for _, c, *_ in out["candidates"]], ["proto", "lesser"])
        rank, c, pin, prov, action = out["candidates"][0]
        self.assertEqual((pin, prov), (FAKE_PIN, "PR #10 head"))
        self.assertIn("freeze a paired validation recipe", action)
        self.assertIn("admit through the existing route", action)
        self.assertEqual(c["priority"], 2)  # never mutated
        self.assertTrue(out["note"].startswith("active"))

    def test_outstanding_pin_queued_but_not_started_suppresses_procurement(self) -> None:
        qs = _qs(entries=["bench-q"], ready={"bench-q": OTHER_PIN})
        out = self.supply([_pc("proto")], [_pr(10, "proto")], qs)
        self.assertEqual(out["candidates"], [])
        self.assertIn("occupy capacity", out["note"])
        # The cheap reader's replenished verdict suppresses it as well.
        out = self.supply([_pc("proto")], [_pr(10, "proto")], _qs(state="replenished"))
        self.assertIn("outstanding runnable pin", out["note"])

    def test_unknown_queue_or_prs_fail_closed(self) -> None:
        self.assertIn(
            "fail-closed", self.supply([_pc("p")], [_pr(1, "p")], {"state": "unknown"})["note"]
        )
        self.assertIn("fail-closed", self.supply([_pc("p")], None, _qs())["note"])
        led = self.mod.workstation_ledger(
            {"state": "unknown", "reason": "cannot fetch origin/evidence"}
        )
        self.assertEqual(led["state"], "unknown")
        self.assertEqual(self.mod.retirement_plan(led)[0][0], "report")

    def test_existing_replenishment_path_is_not_duplicated(self) -> None:
        pressure = self._pressure()
        pressure["actionable"] = [(1, _pc("run-it", kind="run", status="open"))]
        out = self.mod.prototype_supply(
            [_pc("proto")], pressure, [_pr(1, "proto")], [], {}, _qs(), preserved={}
        )
        self.assertEqual(out["candidates"], [])
        self.assertIn("no duplicate procurement", out["note"])

    def test_preparing_candidate_is_exposed_not_duplicated(self) -> None:
        holds = {"proto": ("x", {"holder": "peer", "expires": "2999-01-01T00:00:00+00:00"})}
        out = self.supply(
            [_pc("proto"), _pc("other")], [_pr(1, "proto"), _pr(2, "other")], _qs(), holds
        )
        self.assertEqual(out["candidates"], [])
        self.assertEqual([c["id"] for c, _ in out["preparing"]], ["proto"])
        self.assertIn("already being prepared", out["note"])

    def test_exclusions(self) -> None:
        claims = [
            _pc("tested", recipe="bench-tested"),
            _pc("owner", needs_louis="decide"),
            _pc("gone", status="dropped"),
            _pc("ci-only", validation_kind="ci"),
            _pc("draft-only"),
            _pc("no-pin"),
            _pc("probe", kind="probe"),
        ]
        prs = [
            _pr(1, "tested"),
            _pr(2, "owner"),
            _pr(3, "gone"),
            _pr(4, "ci-only"),
            _pr(5, "draft-only", draft=True),
        ]
        qs = _qs(evidence={"tested": [FAKE_PIN]})
        out = self.supply(claims, prs, qs)
        self.assertEqual(out["candidates"], [])
        self.assertIn("legitimate idleness", out["note"])

    def test_readiness_ranking_and_actions(self) -> None:
        claims = [
            _pc("needs-recipe", status="open", priority=1),
            _pc("queued", recipe="bench-queued", status="open", priority=3),
            _pc("blocked", status="blocked", priority=1),
            _pc("reviewing", status="review", priority=1),
        ]
        prs = [_pr(1, "needs-recipe"), _pr(2, "queued"), _pr(3, "blocked"), _pr(4, "reviewing")]
        qs = _qs(entries=["bench-queued"])  # queued without a ready tag: not runnable
        out = self.supply(claims, prs, qs, can={"shell"})
        order = [(c["id"], rank) for rank, c, *_ in out["candidates"]]
        self.assertEqual(
            order, [("queued", 0), ("reviewing", 1), ("needs-recipe", 2), ("blocked", 3)]
        )
        self.assertIn("set ready/bench-queued", out["candidates"][0][4])
        out = self.supply([_pc("rusty", needs=["rust"])], [_pr(1, "rusty")], _qs(), can={"shell"})
        self.assertIn("[needs rust]", out["candidates"][0][4])

    def test_preserved_branch_needs_verified_tip(self) -> None:
        c = _pc("kept", links=["preserve/antigravity/kept-proto"])
        out = self.supply([c], [], _qs(), preserved={"preserve/antigravity/kept-proto": OTHER_PIN})
        self.assertEqual(
            out["candidates"][0][2:4], (OTHER_PIN, "preserve/antigravity/kept-proto tip")
        )
        out = self.mod.prototype_supply([c], self._pressure(), [], [], {}, _qs(), preserved={})
        self.assertEqual(out["candidates"], [])  # named but absent on origin
        pin, why = self.mod._supply_pin(c, {}, None)
        self.assertIsNone(pin)
        self.assertIn("could not be listed", why)

    def test_ledger_and_retirement_plan(self) -> None:
        qs = _qs(
            entries=["bench-done", "bench-run", "bench-held", "bench-unsignalled"],
            ready={
                "bench-done": FAKE_PIN,
                "bench-run": OTHER_PIN,
                "bench-held": OTHER_PIN,
                "bench-old": FAKE_PIN,
                "bench-bare": OTHER_PIN,
            },
            hold=["bench-held"],
            evidence={"done": [FAKE_PIN], "old": [FAKE_PIN]},
        )
        led = self.mod.workstation_ledger(qs)
        self.assertEqual(led["state"], "outstanding")
        self.assertEqual(led["outstanding"], [("bench-run", OTHER_PIN)])
        self.assertEqual(led["evidenced"], [("bench-done", FAKE_PIN)])
        self.assertEqual((led["held"], led["unsignalled"]), (["bench-held"], ["bench-unsignalled"]))
        self.assertEqual(
            led["orphans"], [("bench-bare", OTHER_PIN, False), ("bench-old", FAKE_PIN, True)]
        )
        plan = {r: action for action, r, _, _ in self.mod.retirement_plan(led)}
        self.assertEqual(
            plan, {"bench-done": "readback", "bench-old": "readback", "bench-bare": "report"}
        )  # the held recipe and the outstanding pin are never cleanup candidates
        # A re-pinned recipe: its old evidence no longer covers the tag, so it is outstanding.
        qs["ready_tags"]["bench-done"] = OTHER_PIN
        led = self.mod.workstation_ledger(qs)
        self.assertIn(("bench-done", OTHER_PIN), led["outstanding"])
        # Clearing the outstanding pin clears the ledger: one completed queue suffices.
        qs = _qs(
            entries=["bench-done"], ready={"bench-done": FAKE_PIN}, evidence={"done": [FAKE_PIN]}
        )
        self.assertEqual(self.mod.workstation_ledger(qs)["state"], "clear")

    def test_retirement_plan_does_not_dispatch_and_requires_recorded_readback(self) -> None:
        qs = _qs(entries=[], ready={"bench-old": FAKE_PIN}, evidence={"old": [FAKE_PIN]})
        with mock.patch.object(self.mod, "cited_runs", return_value=set()):
            ledger = self.mod.workstation_ledger(qs)
        self.assertEqual([a for a, *_ in self.mod.retirement_plan(ledger)], ["readback"])
        with mock.patch.object(self.mod, "cited_runs", return_value={"old/run-0"}):
            ledger = self.mod.workstation_ledger(qs)
        plan = self.mod.retirement_plan(ledger)
        self.assertEqual([a for a, *_ in plan], ["retire"])
        self.assertIn("guarded `retire`", plan[0][3])
        wf = (REPO_ROOT / ".github/workflows/run-signal.yml").read_text()
        self.assertIn('--retire-check "${pairs[@]}"', wf)
        self.assertIn('--force-with-lease="refs/tags/ready/$recipe:$sha"', wf)

    def test_retirement_check_rejects_queued_held_changed_unread_and_unknown(self):
        good = _qs(ready={"bench-old": FAKE_PIN}, evidence={"old": [FAKE_PIN]})
        for kind in ("good", "queued", "held", "changed", "unread", "unknown"):
            with self.subTest(kind=kind):
                qs = dict(good)
                cited = {"old/run-0"}
                if kind == "queued":
                    qs["entries"] = [("bench-old", "branch", "raw")]
                elif kind == "held":
                    qs["hold_tags"] = {"bench-old"}
                elif kind == "changed":
                    qs["ready_tags"] = {"bench-old": OTHER_PIN}
                elif kind == "unread":
                    cited = set()
                elif kind == "unknown":
                    qs = {"state": "unknown", "reason": "unreadable origin"}
                with (
                    mock.patch.object(self.mod, "read_workstation_queue_state", return_value=qs),
                    mock.patch.object(self.mod, "cited_runs", return_value=cited),
                    contextlib.redirect_stdout(io.StringIO()),
                ):
                    self.assertEqual(
                        self.mod.retirement_check(f"bench-old@{FAKE_PIN}"),
                        0 if kind == "good" else 1,
                    )
                    if kind == "held":
                        plan = self.mod.retirement_plan(self.mod.workstation_ledger(qs))
                        self.assertEqual([a for a, *_ in plan], ["report"])

    def test_retirement_batch_reads_the_common_ledger_once(self):
        qs = _qs(
            ready={"bench-old": FAKE_PIN, "bench-second": FAKE_PIN},
            evidence={"old": [FAKE_PIN], "second": [FAKE_PIN]},
        )
        with (
            mock.patch.object(self.mod, "read_workstation_queue_state", return_value=qs) as read,
            mock.patch.object(self.mod, "cited_runs", return_value={"old/run-0", "second/run-1"}),
            contextlib.redirect_stdout(io.StringIO()) as out,
        ):
            self.assertEqual(
                self.mod.retirement_checks([f"bench-old@{FAKE_PIN}", f"bench-second@{FAKE_PIN}"]), 0
            )
        read.assert_called_once_with(fetch=True)
        self.assertEqual(len(out.getvalue().splitlines()), 2)

    def test_readback_is_delta_evidence_not_an_arbitrary_mention(self):
        run = "old/run-20261202T000000Z"
        for outcome, evidence, verdict, expected in (
            ("done", run, "", {run}),
            ("partial", run, "", set()),
            ("partial", run, "stop", {run}),
            ("done", "other/run", "", set()),
        ):
            body = f"claim: c\nby: peer\noutcome: {outcome}\nevidence: {evidence}\n"
            if verdict:
                body += f"verdict: {verdict}\n"
            body += f"\nPending mention: {run}\n"
            with mock.patch.object(self.mod, "git", side_effect=self._fake_git(body)):
                self.assertEqual(self.mod.cited_runs([run]), expected)
        with mock.patch.object(self.mod, "git", return_value=(128, "unreadable")):
            self.assertIsNone(self.mod.cited_runs([run]))

    @staticmethod
    def _fake_git(body, evidence_log="", stamp_hit=True):
        """git for cited_runs: stamp grep, evidence-commit log, commit grep, show."""
        path = "origin/master:frontier/deltas/result.md"

        def git(*args):
            if args[0] == "log":
                return 0, evidence_log
            if args[0] == "grep":
                needles = [args[i + 1] for i, a in enumerate(args) if a == "-e"]
                return (
                    (0, path)
                    if (stamp_hit if not evidence_log else any(n in body for n in needles))
                    else (1, "")
                )
            if args[0] == "show":
                return 0, body
            raise AssertionError(args)

        return git

    def test_readback_may_cite_the_runs_exact_evidence_commit(self):
        # Adoption deltas cite origin/evidence commits, not bundle names (a6a-v2, #2663).
        run = "bench-x/20261207T040124Z-e1987dc1ef68-batch-0002"
        sha = "fd7a87a0" + "1" * 32
        log = f"{sha} evidence: {run}\n{'2' * 40} evidence: bench-x/other\n"
        for outcome, evidence, expected in (
            ("done", f"origin/evidence fd7a87a0 (Wikidata), bench-x at e1987dc1", {run}),
            ("done", f"origin/evidence {sha}", {run}),
            ("partial", "origin/evidence fd7a87a0", set()),  # no verdict: not a readback
            ("done", "origin/evidence fd7a87a", set()),  # 7 digits: too short
            ("done", "origin/evidence fd7a87a0ff", set()),  # not this commit's prefix
            ("done", "origin/evidence 22222222", set()),  # another run's commit
        ):
            body = f"claim: c\nby: peer\noutcome: {outcome}\nevidence: {evidence}\n"
            with mock.patch.object(
                self.mod, "git", side_effect=self._fake_git(body, evidence_log=log)
            ):
                self.assertEqual(self.mod.cited_runs([run]), expected, evidence)
        # a run published by two evidence commits has no single identity: never cited by sha
        body = f"claim: c\nby: peer\noutcome: done\nevidence: origin/evidence fd7a87a0\n"
        dup = log + f"{sha} evidence: {run}\n"
        with mock.patch.object(self.mod, "git", side_effect=self._fake_git(body, evidence_log=dup)):
            self.assertEqual(self.mod.cited_runs([run]), set())

    def test_readback_bundle_must_be_final_candidate_and_checksum_valid(self):
        qs = _qs(ready={"bench-old": FAKE_PIN}, evidence={"old": [FAKE_PIN]})
        info = qs["bundle_cache"]["old/run-0.tar.gz"]
        info["candidates"] = {OTHER_PIN}
        self.assertEqual(self.mod.pin_runs(qs, "bench-old", FAKE_PIN), [])
        info["candidates"] = {FAKE_PIN}
        info["final"] = False
        self.assertEqual(self.mod.pin_runs(qs, "bench-old", FAKE_PIN), [])
        info["final"] = True
        info["sidecar"] = "mismatch"
        with self.assertRaises(ValueError):
            self.mod.pin_runs(qs, "bench-old", FAKE_PIN)


class TestPrototypeSupplyIntegration(unittest.TestCase):
    """The whole-queue ledger against a real queue, tags and evidence branch."""

    setUp = TestWorkstationPressure.setUp
    tearDown = TestWorkstationPressure.tearDown
    _reset_claims = TestWorkstationPressure._reset_claims
    _publish_evidence = TestWorkstationPressure._publish_evidence
    _tag_ready = TestWorkstationPressure._tag_ready
    _run_brief_and_status = TestWorkstationPressure._run_brief_and_status

    def test_legacy_pin_behind_the_tail_occupies_capacity(self) -> None:
        """The recent-tail read says starved; the whole-queue ledger still sees the old pin."""
        recipes = ["bench-legacy", "bench-r1", "bench-r2", "bench-r3", "bench-r4"]
        self._reset_claims(
            {
                "proto": _claim_toml(
                    "proto",
                    kind="build",
                    zone="striated",
                    status="idea",
                    done_when="Frozen workstation recipe and i9 evidence.",
                )
            },
            queue_text="# repo: lmmx/mibz2\n" + "".join(f"{r} bench/{r} x\n" for r in recipes),
        )
        pin = _git(self.sb.seed, "rev-parse", "HEAD")
        for r in recipes:
            self._tag_ready(
                r, pin if r != "bench-legacy" else _git(self.sb.seed, "rev-parse", "HEAD~1")
            )
        self._publish_evidence(
            {f"{r.removeprefix('bench-')}/run-1.tar.gz": pin for r in recipes[1:]}
        )
        reader = self.sb.clone("reader-legacy")
        prs = [{"number": 7, "body": "Claim: proto\n", "draft": False, "head": {"sha": pin}}]
        brief_out, status_out = self._run_brief_and_status(reader, prs=prs)
        self.assertIn("Repository queue: starved", brief_out)
        self.assertIn("occupy capacity: bench-legacy", brief_out)
        self.assertNotIn("Supply candidate", brief_out)
        # Retiring the completed legacy entry (a queue-only change) lets supply see the prototype.
        self._reset_claims(
            {
                "proto": _claim_toml(
                    "proto",
                    kind="build",
                    zone="striated",
                    status="idea",
                    done_when="Frozen workstation recipe and i9 evidence.",
                )
            },
            queue_text="# repo: lmmx/mibz2\n" + "".join(f"{r} bench/{r} x\n" for r in recipes[1:]),
        )
        brief_out, status_out = self._run_brief_and_status(reader, prs=prs)
        self.assertIn("Supply candidate: **proto** (PR #7 head", brief_out)
        self.assertIn("Supply candidate: **proto**", status_out)
        self.assertIn("1 bare ready tag(s)", brief_out)  # bench-legacy's tag: hygiene, not supply
        mod = _load_frontier_module(reader)
        with mock.patch.object(mod, "read_open_prs", return_value=(prs, None)):
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                rc = mod.workstation_report()
        out = buf.getvalue()
        self.assertEqual(rc, 0, out)
        self.assertIn("- clear: every one of 4 signalled queue entry(ies)", out)
        self.assertIn("- report: bench-legacy", out)
        self.assertIn("- readback: bench-r1", out)


def _push_raw_hold(repo: pathlib.Path, ref_name: str, files: dict[str, bytes]) -> None:
    """Push a hand-made commit onto `refs/heads/hold/<ref_name>` (damage fixture)."""
    entries = ""
    for name, data in files.items():
        res = subprocess.run(
            ["git", "-C", str(repo), "hash-object", "-w", "--stdin"],
            input=data,
            capture_output=True,
            check=True,
        )
        entries += f"100644 blob {res.stdout.decode().strip()}\t{name}\n"
    tree = (
        subprocess.run(
            ["git", "-C", str(repo), "mktree"],
            input=entries.encode(),
            capture_output=True,
            check=True,
        )
        .stdout.decode()
        .strip()
    )
    sha = _git(repo, "commit-tree", tree, "-m", f"damaged hold {ref_name}")
    _git(repo, "push", "-q", "origin", f"{sha}:refs/heads/hold/{ref_name}")


class TestFrontierLeaseDamage(unittest.TestCase):
    """One damaged hold ref neither bricks the swarm nor silently drops its lock."""

    def setUp(self) -> None:
        self._td = tempfile.TemporaryDirectory(prefix="frontier-damage-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))
        self.a = self.sb.clone("agent-a")
        self.mod = _load_frontier_module(self.a)

    def tearDown(self) -> None:
        self._td.cleanup()

    def test_holder_with_quotes_writes_valid_toml(self) -> None:
        """`--by "o'reilly"` and `--by 'bot"quote'` round-trip; nobody else is bricked."""
        for cid, by in (("c1", "o'reilly"), ("c2", 'bot"quote\\x')):
            r = self.sb.run_frontier(self.a, "claim", cid, "--by", by)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            lease = self.mod.holds()[cid][1]
            self.assertNotIn("_malformed", lease)
            self.assertEqual(lease["holder"], by)
        b = self.sb.clone("agent-b")
        for args in (("brief",), ("holds",), ("claim", "c3", "--by", "agent-b")):
            r = self.sb.run_frontier(b, *args)
            self.assertEqual(r.returncode, 0, f"{args}: {r.stdout}{r.stderr}")
            self.assertNotIn("Traceback", r.stderr)

    def test_toml_value_rejects_unknown_types(self) -> None:
        self.assertEqual(self.mod._toml_value(["a'b", 'c"d']), '["a\'b", "c\\"d"]')
        self.assertEqual(self.mod._toml_value(True), "true")
        with self.assertRaises(TypeError):
            self.mod._toml_value(1.5)

    def test_unparseable_lease_fails_closed_without_crashing(self) -> None:
        """Invalid TOML on run-a's hold: brief runs, run-a and its trunk overlap are refused."""
        _push_raw_hold(self.a, "run-a", {"lease.toml": b'holder = "o"reilly"\n'})
        sha, lease = self.mod.holds()["run-a"]
        self.assertIn("invalid TOML", lease["_malformed"])
        self.assertTrue(self.mod.live(lease))
        self.assertFalse(self.mod.budgeted(lease))
        b = self.sb.clone("agent-b")
        r = self.sb.run_frontier(b, "brief")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("run-a: malformed", r.stdout)
        r = self.sb.run_frontier(b, "claim", "run-a", "--by", "agent-b")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("malformed", r.stderr)
        self.assertNotIn("Traceback", r.stderr)
        # run-b shares run-a's trunk owned_paths: the lock still holds.
        r = self.sb.run_frontier(b, "claim", "run-b", "--by", "agent-b")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("would share", r.stderr)
        # Unrelated work is still admitted.
        r = self.sb.run_frontier(b, "claim", "c1", "--by", "agent-b")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_missing_non_utf8_nested_and_partial_leases_are_marked(self) -> None:
        _push_raw_hold(self.a, "c1", {"other.txt": b"no lease here\n"})
        _push_raw_hold(self.a, "c2", {"lease.toml": b'holder = "\xff"\n'})
        _push_raw_hold(self.a, "c3/nested", {"lease.toml": b'holder = "x"\n'})
        _push_raw_hold(self.a, "c4", {"lease.toml": b'holder = "a"\n'})  # no expires
        _push_raw_hold(
            self.a,
            "race-a",
            {
                "lease.toml": b'holder = "a"\nexpires = '
                b'"2999-01-01T00:00:00+00:00"\nreleased = "false"\n'
            },
        )
        all_holds = self.mod.holds()
        for cid, reason in (
            ("c1", "no readable lease.toml"),
            ("c2", "not UTF-8"),
            ("c3/nested", "nested hold ref"),
            ("c4", "expires"),
            ("race-a", "released must be a bool"),
        ):
            self.assertIn(reason, all_holds[cid][1]["_malformed"], cid)
            self.assertTrue(self.mod.live(all_holds[cid][1]))
            self.assertFalse(self.mod.budgeted(all_holds[cid][1]))
        r = self.sb.run_frontier(self.a, "holds")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("c1: malformed", r.stdout)

    def test_well_formed_released_lease_needs_no_expires(self) -> None:
        _push_raw_hold(self.a, "c1", {"lease.toml": b'holder = "a"\nreleased = true\n'})
        lease = self.mod.holds()["c1"][1]
        self.assertNotIn("_malformed", lease)
        self.assertFalse(self.mod.live(lease))

    def test_released_lease_with_bad_expires_is_not_read(self) -> None:
        """A released lease's expiry is never parsed, so garbage there crashes nobody."""
        _push_raw_hold(
            self.a, "c1", {"lease.toml": b'holder = "a"\nreleased = true\nexpires = "garbage"\n'}
        )
        lease = self.mod.holds()["c1"][1]
        self.assertNotIn("_malformed", lease)
        self.assertFalse(self.mod.live(lease))
        r = self.sb.run_frontier(self.sb.clone("agent-b"), "brief")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_take_review_refuses_malformed_hold(self) -> None:
        """A damaged integration lease is refused with its reason, never parsed."""
        _push_raw_hold(
            self.a,
            "c1",
            {"lease.toml": b'holder = "a"\nphase = "integration"\nexpires = "not-a-time"\n'},
        )
        m = self.mod
        stubs = {
            "check_review_pr": lambda *a: None,
            "_fetch_master": lambda **k: (True, ""),
            "_trunk_item": lambda cid: {"id": cid, "status": "open"},
            "review_card": lambda *a, **k: {"id": "c1", "status": "review"},
            "rest_state": lambda: ("open", None, ""),
        }
        saved = {k: getattr(m, k) for k in stubs}
        try:
            for k, v in stubs.items():
                setattr(m, k, v)
            with self.assertRaises(SystemExit) as cm:
                m.take_review("c1", 1, "0" * 40, "agent-b", 4)
        finally:
            for k, v in saved.items():
                setattr(m, k, v)
        self.assertIn("malformed", str(cm.exception.code))


def _push_bulk_holds(repo: pathlib.Path, holds: dict[str, str]) -> None:
    """Push many hand-made hold commits in one push; values are `git mktree --missing` input."""
    refspecs = []
    for ref_name, entries in holds.items():
        tree = (
            subprocess.run(
                ["git", "-C", str(repo), "mktree", "--missing"],
                input=entries.encode(),
                capture_output=True,
                check=True,
            )
            .stdout.decode()
            .strip()
        )
        sha = _git(repo, "commit-tree", tree, "-m", f"fixture hold {ref_name}")
        refspecs.append(f"{sha}:refs/heads/hold/{ref_name}")
    _git(repo, "push", "-q", "origin", *refspecs)


def _blob(repo: pathlib.Path, data: bytes) -> str:
    """Write `data` as a blob in `repo`; return its object id."""
    return (
        subprocess.run(
            ["git", "-C", str(repo), "hash-object", "-w", "--stdin"],
            input=data,
            capture_output=True,
            check=True,
        )
        .stdout.decode()
        .strip()
    )


class TestAdmissionReadWindowFixture(unittest.TestCase):
    """Claim admission-read-window: frozen private-remote inventory before batching lease reads.

    At least 255 valid released leases beside malformed, oversized, missing and wrong-type lease
    objects. `holds()` must return exactly the per-ref `_read_lease` decision for every ref, and
    read the inventory's lease objects with fewer subprocesses than one per ref; concurrent
    contenders for one claim still yield exactly one acquisition, and disjoint ones both acquire.
    """

    BULK = 260

    def setUp(self) -> None:
        self._td = tempfile.TemporaryDirectory(prefix="frontier-read-window-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))
        self.a = self.sb.clone("agent-a")
        self.mod = _load_frontier_module(self.a)
        a = self.a
        released = _blob(a, b'holder = "bulk"\nreleased = true\n')
        live = _blob(
            a,
            b'holder = "bulk"\nexpires = "2999-01-01T00:00:00+00:00"\n'
            b'owned_paths = ["docs/elsewhere.md"]\n',
        )
        big = _blob(a, b'holder = "big"\nreleased = true\nquestion = "' + b"x" * (3 << 20) + b'"\n')
        bad_toml = _blob(a, b'holder = "o"reilly"\n')
        not_utf8 = _blob(a, b'holder = "\xff"\n')
        no_expires = _blob(a, b'holder = "a"\n')
        bad_bool = _blob(
            a, b'holder = "a"\nexpires = "2999-01-01T00:00:00+00:00"\nreleased = "false"\n'
        )
        empty = _blob(a, b"")
        other = _blob(a, b"no lease here\n")
        subtree = (
            subprocess.run(
                ["git", "-C", str(a), "mktree"],
                input=f"100644 blob {released}\tlease.toml\n".encode(),
                capture_output=True,
                check=True,
            )
            .stdout.decode()
            .strip()
        )
        spec = {f"bulk-{i:03d}": f"100644 blob {released}\tlease.toml\n" for i in range(self.BULK)}
        spec["bulk-live"] = f"100644 blob {live}\tlease.toml\n"
        spec["oversized"] = f"100644 blob {big}\tlease.toml\n"
        spec["bad-toml"] = f"100644 blob {bad_toml}\tlease.toml\n"
        spec["not-utf8"] = f"100644 blob {not_utf8}\tlease.toml\n"
        spec["no-expires"] = f"100644 blob {no_expires}\tlease.toml\n"
        spec["bad-bool"] = f"100644 blob {bad_bool}\tlease.toml\n"
        spec["empty"] = f"100644 blob {empty}\tlease.toml\n"
        spec["missing"] = f"100644 blob {other}\tother.txt\n"
        spec["symlink"] = f"120000 blob {released}\tlease.toml\n"
        spec["tree"] = f"040000 tree {subtree}\tlease.toml\n"
        spec["gitlink"] = f"160000 commit {'ab' * 20}\tlease.toml\n"
        spec["nested/one"] = f"100644 blob {released}\tlease.toml\n"
        _push_bulk_holds(a, spec)
        # A second ref at an identical commit: the same object read twice must still agree.
        sha = _git(a, "ls-remote", "origin", "refs/heads/hold/bulk-000").split()[0]
        _git(a, "push", "-q", "origin", f"{sha}:refs/heads/hold/bulk-dup")
        self.names = set(spec) | {"bulk-dup"}
        self.fallback = {"missing", "tree", "gitlink"}  # lease.toml is not a readable blob

    def tearDown(self) -> None:
        self._td.cleanup()

    def _reference(self):
        """{id: (sha, lease)} from one `_read_lease` per ref: the pre-batching decision."""
        rc, out = self.mod.git(
            "for-each-ref", "--format=%(objectname) %(refname)", "refs/remotes/origin/hold"
        )
        self.assertEqual(rc, 0, out)
        prefix = "refs/remotes/origin/hold/"
        return {
            ref[len(prefix) :]: (sha, self.mod._read_lease(sha, ref))
            for sha, ref in (line.split() for line in out.splitlines())
        }

    def test_batched_inventory_matches_per_ref_decisions(self) -> None:
        got = self.mod.holds()
        self.assertEqual(set(got), self.names)
        self.assertGreaterEqual(sum(1 for k in got if k.startswith("bulk-")), 255)
        self.assertEqual(got, self._reference())
        for cid, reason in (
            ("bad-toml", "invalid TOML"),
            ("not-utf8", "not UTF-8"),
            ("no-expires", "expires"),
            ("bad-bool", "released must be a bool"),
            ("empty", "empty lease.toml"),
            ("missing", "no readable lease.toml"),
            ("nested/one", "nested hold ref"),
        ):
            self.assertIn(reason, got[cid][1]["_malformed"], cid)
            self.assertTrue(self.mod.live(got[cid][1]), cid)
        for cid in ("tree", "gitlink"):
            self.assertIn("_malformed", got[cid][1], cid)
        for cid in ("oversized", "bulk-000", "bulk-dup"):
            self.assertNotIn("_malformed", got[cid][1], cid)
            self.assertFalse(self.mod.live(got[cid][1]), cid)
        self.assertEqual(len(got["oversized"][1]["question"]), 3 << 20)
        self.assertTrue(self.mod.live(got["bulk-live"][1]))
        self.assertNotIn("_malformed", got["bulk-live"][1])

    def test_list_and_identity_defects_match_per_ref_decisions(self) -> None:
        """Defects found by `_lease_defect` after parsing are classified as per-ref reads are."""
        _push_bulk_holds(
            self.a,
            {
                "bad-list": f"100644 blob {_blob(self.a, b'holder = "a"\nreleased = true\nowned_paths = [1]\n')}\tlease.toml\n",
                "bad-holder": f"100644 blob {_blob(self.a, b'holder = 7\nreleased = true\n')}\tlease.toml\n",
            },
        )
        got = self.mod.holds()
        self.assertEqual(got, self._reference())
        self.assertIn("owned_paths must be a list", got["bad-list"][1]["_malformed"])
        self.assertIn("holder must be a string", got["bad-holder"][1]["_malformed"])

    def test_inventory_reads_use_fewer_subprocesses_than_refs(self) -> None:
        self.mod.holds()  # fetch once, then count only the inventory and lease reads
        calls = []
        real = subprocess.run

        def counting(cmd, *args, **kwargs):
            calls.append(tuple(cmd[3:5]))
            return real(cmd, *args, **kwargs)

        with mock.patch.object(self.mod.subprocess, "run", counting):
            got = self.mod.holds(fetch=False)
        self.assertEqual(got, self._reference())
        # One inventory listing, one batched lease read, one exact re-read per non-blob lease.
        self.assertLessEqual(len(calls), 2 + len(self.fallback), calls[:8])

    def test_failed_batch_falls_back_to_per_ref_reads(self) -> None:
        """A batch that fails or returns inconsistent output never changes a decision."""
        self.mod.holds()
        want = self._reference()
        sha = self.mod.holds()["bulk-000"][0]
        for out in (
            (1, b""),
            (0, b"garbage\n"),
            (0, b""),
            (0, f"{sha} blob 999\nshort\n".encode()),
            (0, f"{sha}:lease.toml missing\n".encode() + b"trailing junk\n"),
            (0, f"{sha} submodule\n".encode()),
        ):
            with mock.patch.object(self.mod, "_cat_file_batch", lambda specs, out=out: out):
                self.assertEqual(self.mod.holds(fetch=False), want, out)

    def test_concurrent_identical_and_disjoint_claims_on_large_inventory(self) -> None:
        clones = [self.sb.clone(f"contender-{i}") for i in range(4)]

        def claim(repo, cid, who):
            return self.sb.run_frontier(repo, "claim", cid, "--by", who)

        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            r1, r2 = pool.map(lambda x: claim(*x), ((clones[0], "c1", "a"), (clones[1], "c1", "b")))
        self.assertEqual(
            sorted((r1.returncode == 0, r2.returncode == 0)),
            [False, True],
            f"{r1.stdout}{r1.stderr}\n{r2.stdout}{r2.stderr}",
        )
        for r in (r1, r2):
            self.assertNotIn("Traceback", r.stderr)
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            r3, r4 = pool.map(lambda x: claim(*x), ((clones[2], "c3", "c"), (clones[3], "c4", "d")))
        # Disjoint claims both acquire, unless one lost the CAS race on a shared epoch, in which
        # case it refused without acquiring; neither may crash or acquire stale.
        winners = {cid for cid, r in (("c3", r3), ("c4", r4)) if r.returncode == 0}
        for r in (r3, r4):
            self.assertNotIn("Traceback", r.stderr)
        held = {
            k
            for k, (_, v) in self.mod.holds().items()
            if not v.get("_malformed") and self.mod.live(v)
        } - {"bulk-live"}
        self.assertEqual(held, {"c1"} | winners)
        self.assertTrue(winners, f"{r3.stdout}{r3.stderr}\n{r4.stdout}{r4.stderr}")


class TestPostReconciliationScanFixture(unittest.TestCase):
    """Claim admission-read-window, slice 2: the second post-reconciliation `holds()` scan.

    Frozen before the edit. `reconcile_integrations` re-read the whole hold inventory whenever
    any live integration or parked hold existed, even when nothing was written. The freshness
    argument: every acquisition path (claim, investigation, take-review, renew, editorial
    acquire) pushes atomically against the admission epoch read before the first inventory
    read, so the re-read adds no exclusion; writes that skip the epoch only release or park a
    lease, so a pre-write view can only over-count live holds (refuse), never admit a conflict.
    A re-read is still owed after this process's own release writes, or on uncertainty.
    """

    def setUp(self) -> None:
        self._td = tempfile.TemporaryDirectory(prefix="frontier-rescan-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))

    def tearDown(self) -> None:
        self._td.cleanup()

    def _integration(self, *, park=False):
        """A live integration (or parked) hold on c1 for an open PR #42; budget room left."""
        author = self.sb.clone("producer")
        result = self.sb.run_frontier(author, "claim", "c1", "--by", "producer")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        _git(author, "switch", "-c", "submitted")
        card = author / "frontier/claims/c1.toml"
        card.write_text(card.read_text().replace('status = "open"', 'status = "review"\npr = 42'))
        _git(author, "commit", "-am", "submit result for integration")
        _git(author, "push", "origin", "HEAD:refs/pull/42/head")
        head = _git(author, "rev-parse", "HEAD")
        pr = {
            "number": 42,
            "body": "Claim: c1",
            "head": {"sha": head},
            "base": {"ref": "master"},
            "state": "open",
            "draft": False,
            "merged": False,
        }
        reviewer = _load_frontier_module(self.sb.clone("reviewer"))
        out = io.StringIO()
        with (
            mock.patch.object(reviewer, "read_pr", return_value=pr),
            contextlib.redirect_stdout(out),
        ):
            reviewer.take_review("c1", 42, head, "reviewer", 1)
        if park:
            reviewer.yield_review("c1", _extract_session(out.getvalue()))
        return head, pr

    def _counting_holds(self, mod):
        calls = []
        real = mod.holds

        def counting(*args, **kwargs):
            calls.append(args or kwargs)
            return real(*args, **kwargs)

        return calls, counting

    def test_open_integration_and_parked_holds_are_not_rescanned(self) -> None:
        for park in (False, True):
            with self.subTest(park=park):
                self.tearDown()
                self.setUp()
                _, pr = self._integration(park=park)
                mod = _load_frontier_module(self.sb.clone("fresh"))
                before = mod.holds()
                self.assertEqual(before["c1"][1]["phase"], "parked" if park else "integration")
                calls, counting = self._counting_holds(mod)
                with (
                    mock.patch.object(mod, "read_pr", return_value=pr),
                    mock.patch.object(mod, "holds", counting),
                ):
                    after = mod.reconcile_integrations(before, fetch_master=False)
                self.assertEqual(after, before)
                self.assertEqual(calls, [], "an unchanged inventory was re-read")

    def test_unreadable_pr_retains_reservation_without_rescan(self) -> None:
        self._integration()
        mod = _load_frontier_module(self.sb.clone("fresh"))
        before = mod.holds()
        calls, counting = self._counting_holds(mod)
        err = io.StringIO()
        with (
            mock.patch.object(mod, "read_pr", side_effect=SystemExit("api down")),
            mock.patch.object(mod, "holds", counting),
            contextlib.redirect_stderr(err),
        ):
            after = mod.reconcile_integrations(before, fetch_master=False)
        self.assertEqual(after, before)
        self.assertEqual(calls, [])
        self.assertIn("reservation retained", err.getvalue())
        self.assertTrue(mod.live(mod.holds()["c1"][1]))

    def test_own_release_write_is_rescanned(self) -> None:
        """A closed PR releases its reservation here, so the returned view must show it."""
        _, pr = self._integration()
        mod = _load_frontier_module(self.sb.clone("fresh"))
        before = mod.holds()
        self.assertTrue(mod.live(before["c1"][1]))
        closed = {**pr, "state": "closed", "merged": False}
        with (
            mock.patch.object(mod, "read_pr", return_value=closed),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            after = mod.reconcile_integrations(before, fetch_master=False)
        self.assertTrue(after["c1"][1]["released"])
        self.assertFalse(mod.live(after["c1"][1]))
        self.assertEqual(after, mod.holds())

    def test_failed_release_write_is_still_rescanned(self) -> None:
        """A release attempt that ends uncertainly re-reads rather than trust the old view."""
        _, pr = self._integration()
        mod = _load_frontier_module(self.sb.clone("fresh"))
        before = mod.holds()
        closed = {**pr, "state": "closed", "merged": False}
        calls, counting = self._counting_holds(mod)
        with (
            mock.patch.object(mod, "read_pr", return_value=closed),
            mock.patch.object(mod, "finish_review", side_effect=SystemExit("push failed")),
            mock.patch.object(mod, "holds", counting),
            contextlib.redirect_stderr(io.StringIO()),
        ):
            mod.reconcile_integrations(before, fetch_master=False)
        self.assertEqual(len(calls), 1)

    def test_claim_beside_open_integration_reads_inventory_once(self) -> None:
        _, pr = self._integration()
        repo = self.sb.clone("fresh")
        mod = _load_frontier_module(repo)
        calls, counting = self._counting_holds(mod)
        with (
            mock.patch.object(mod, "read_pr", return_value=pr),
            mock.patch.object(mod, "read_open_prs", return_value=([pr], None)),
            mock.patch.object(mod, "holds", counting),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            mod.claim("c4", "fresh", 1)
        self.assertEqual(len(calls), 1, calls)
        got = mod.holds()
        self.assertTrue(mod.live(got["c4"][1]))
        self.assertEqual(got["c1"][1]["phase"], "integration")

    def test_acquisition_after_inventory_read_is_refused_by_epoch(self) -> None:
        """A conflicting acquisition landing after this inventory read still wins exclusively."""
        _, pr = self._integration()
        rival = self.sb.clone("rival")
        mod = _load_frontier_module(self.sb.clone("fresh"))
        real = mod.holds
        raced = []

        def racing(*args, **kwargs):
            got = real(*args, **kwargs)
            if not raced:
                raced.append(self.sb.run_frontier(rival, "claim", "run-a", "--by", "rival"))
            return got

        with (
            mock.patch.object(mod, "read_pr", return_value=pr),
            mock.patch.object(mod, "read_open_prs", return_value=([pr], None)),
            mock.patch.object(mod, "holds", racing),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            with self.assertRaises(SystemExit) as cm:
                mod.claim("run-b", "fresh", 1)
        self.assertEqual(raced[0].returncode, 0, raced[0].stdout + raced[0].stderr)
        # The epoch push refuses it (or, with a re-read, the conflict check): never both live.
        self.assertRegex(str(cm.exception), r"not acquired|would share")
        got = real()
        self.assertTrue(mod.live(got["run-a"][1]))
        self.assertNotIn("run-b", got)

    def test_release_after_inventory_read_only_refuses(self) -> None:
        """A non-epoch release after the read leaves a stale live view: refusal, never conflict."""
        _, pr = self._integration()
        author = self.sb.clone("holder")
        held = self.sb.run_frontier(author, "claim", "run-a", "--by", "holder")
        self.assertEqual(held.returncode, 0, held.stdout + held.stderr)
        session = _extract_session(held.stdout)
        mod = _load_frontier_module(self.sb.clone("fresh"))
        real = mod.holds
        released = []

        def racing(*args, **kwargs):
            got = real(*args, **kwargs)
            if not released:
                released.append(
                    self.sb.run_frontier(author, "release", "run-a", "--session", session)
                )
            return got

        refusal = None
        with (
            mock.patch.object(mod, "read_pr", return_value=pr),
            mock.patch.object(mod, "read_open_prs", return_value=([pr], None)),
            mock.patch.object(mod, "holds", racing),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            try:
                mod.claim("run-b", "fresh", 1)
            except SystemExit as exc:
                refusal = str(exc)
        self.assertEqual(released[0].returncode, 0, released[0].stdout + released[0].stderr)
        self.assertFalse(mod.live(real()["run-a"][1]))
        if refusal is not None:
            # A view read before the release may only refuse; a fresh attempt then acquires.
            self.assertIn("would share", refusal)
            self.assertNotIn("run-b", real())
            with (
                mock.patch.object(mod, "read_pr", return_value=pr),
                mock.patch.object(mod, "read_open_prs", return_value=([pr], None)),
                contextlib.redirect_stdout(io.StringIO()),
            ):
                mod.claim("run-b", "fresh", 1)
        self.assertTrue(mod.live(real()["run-b"][1]))


class TestMergedIntoChain(unittest.TestCase):
    """`check` follows merged_into chains over the full claim set."""

    def setUp(self) -> None:
        self.mod = _load_frontier_module(REPO_ROOT)

    def _errs(self, items):
        return self.mod._merged_chain_errors(items[0], items)

    def test_two_claim_cycle_fails(self) -> None:
        items = [
            {"id": "a", "status": "dropped", "merged_into": "b"},
            {"id": "b", "status": "dropped", "merged_into": "a"},
        ]
        self.assertIn("cycle", " ".join(self._errs(items)))

    def test_chain_ending_at_dropped_fails(self) -> None:
        items = [
            {"id": "a", "status": "dropped", "merged_into": "b"},
            {"id": "b", "status": "dropped", "merged_into": "c"},
            {"id": "c", "status": "dropped"},
        ]
        self.assertIn("ends at a dropped claim", " ".join(self._errs(items)))

    def test_chain_ending_at_done_or_open_passes(self) -> None:
        for end in ("done", "open", "idea"):
            items = [
                {"id": "a", "status": "dropped", "merged_into": "b"},
                {"id": "b", "status": "dropped", "merged_into": "c"},
                {"id": "c", "status": end},
            ]
            self.assertEqual(self._errs(items), [], end)


class TestLoaderResilience(unittest.TestCase):
    """One damaged frontier file is a named error in `check`, never a traceback (frontier-damage-hardening)."""

    def setUp(self) -> None:
        self._td = tempfile.TemporaryDirectory(prefix="frontier-loaders-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))
        self.repo = self.sb.clone("agent")
        self.fr = self.repo / "frontier"

    def tearDown(self) -> None:
        self._td.cleanup()

    def _assert_named(self, cmd: str, needle: str) -> subprocess.CompletedProcess[str]:
        r = self.sb.run_frontier(self.repo, cmd)
        out = r.stdout + r.stderr
        self.assertNotIn("Traceback", out, out)
        self.assertIn(needle, out, out)
        return r

    def _assert_survives(self, cmd: str) -> None:
        r = self.sb.run_frontier(self.repo, cmd)
        self.assertNotIn("Traceback", r.stdout + r.stderr, r.stdout + r.stderr)

    def test_invalid_toml_claim_is_named_and_others_still_checked(self) -> None:
        (self.fr / "claims" / "bad.toml").write_text('id = "bad"\ntitle = "unterminated\n')
        (self.fr / "claims" / "c3.toml").write_text(_claim_toml("c3") + 'kind = "dup"\n')
        r = self._assert_named("check", "claims/bad.toml: invalid TOML")
        self.assertEqual(r.returncode, 1)
        self.assertIn("claims/c3.toml: invalid TOML", r.stdout)
        for cmd in ("brief", "status"):
            r = self._assert_named(cmd, "claims/bad.toml: invalid TOML")
            self.assertEqual(r.returncode, 2)

    def test_non_utf8_and_broken_symlink_claims_are_named(self) -> None:
        (self.fr / "claims" / "latin.toml").write_bytes(b'id = "latin"\ntitle = "caf\xe9"\n')
        (self.fr / "blog").mkdir(exist_ok=True)
        (self.fr / "blog" / "gone.toml").symlink_to(self.fr / "blog" / "nowhere.toml")
        r = self._assert_named("check", "claims/latin.toml: invalid UTF-8")
        self.assertIn("blog/gone.toml: broken symlink", r.stdout)

    def test_non_utf8_delta_skipped_by_brief_and_named_by_load(self) -> None:
        (self.fr / "deltas" / "2026-11-30-latin.md").write_bytes(b"claim: c1\nby: x\n\ncaf\xe9\n")
        self._assert_named("brief", "deltas/2026-11-30-latin.md: invalid UTF-8")
        self._assert_survives("status")
        mod = _load_frontier_module(self.repo)
        mod.ROOT = self.fr
        entries, errs = mod.heads_checked("deltas", mod.DELTA_HEAD)
        self.assertEqual(len(errs), 1)
        self.assertTrue(entries, "the readable delta is still returned")

    def test_empty_tsvs_are_named(self) -> None:
        for name in ("surface.tsv", "dead-ends.tsv"):
            (self.fr / name).write_text("")
        r = self._assert_named("check", "surface.tsv: file is empty")
        self.assertIn("dead-ends.tsv: file is empty", r.stdout)
        self._assert_survives("brief")
        self._assert_survives("status")

    def test_missing_tsv_is_named(self) -> None:
        (self.fr / "surface.tsv").unlink()
        self._assert_named("check", "surface.tsv: file does not exist")
        self._assert_survives("status")

    def test_missing_brief_markers(self) -> None:
        readme = self.fr / "README.md"
        readme.write_text(readme.read_text().replace("<!-- /brief -->", ""))
        self._assert_named("check", "README.md: missing the <!-- brief -->")
        r = self._assert_named("brief", "The loop: unavailable")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_read_tsv_checked_shapes(self) -> None:
        mod = _load_frontier_module(self.repo)
        mod.ROOT = self.fr
        (self.fr / "dead-ends.tsv").write_text("claim\tverdict\nx\tKILL\n")
        rows, errs = mod.read_tsv_checked("dead-ends.tsv", mod.DEAD_COLS)
        self.assertEqual(len(rows), 2)
        self.assertIn("dead-ends.tsv: header must be", errs[0])
        self.assertIn("dead-ends.tsv line 2: 2 columns", errs)


class TestMarkAndCliUsage(unittest.TestCase):
    """`mark` rewrites exactly the top-level status; CLI misuse is a usage error, never a traceback."""

    def setUp(self) -> None:
        self.mod = _load_frontier_module(REPO_ROOT)

    def _set(self, text, status="done"):
        return self.mod.set_status_text(text, status, "c.toml")

    def test_double_single_and_inline_comment(self) -> None:
        for line, want in (
            ('status = "open"', 'status = "done"'),
            ("status = 'open'", 'status = "done"'),
            ('status = "open"  # was idea', 'status = "done"  # was idea'),
            ("status='open'", 'status="done"'),
        ):
            text = f'id = "c"\n{line}\npriority = 2\n'
            out = self._set(text)
            self.assertIn(want, out, line)
            self.assertEqual(self.mod.tomllib.loads(out)["status"], "done")
            self.assertEqual(self.mod.tomllib.loads(out)["priority"], 2)

    def test_decoy_inside_multiline_string_is_skipped(self) -> None:
        text = 'id = "c"\nquestion = """\nstatus = "open"\n"""\nstatus = "open"\n'
        out = self._set(text)
        data = self.mod.tomllib.loads(out)
        self.assertEqual(data["status"], "done")
        self.assertEqual(data["question"], 'status = "open"\n')

    def test_no_status_or_bad_toml_refuses(self) -> None:
        for text in (
            'id = "c"\n',
            'id = "c\nstatus = "open"\n',
            'id = "c"\nmeta = { status = "open" }\n',
        ):
            with self.assertRaises(SystemExit) as cm:
                self._set(text)
            self.assertIn("not marked", str(cm.exception.code), text)

    def _cli(self, *args):
        return subprocess.run(
            [sys.executable, str(REPO_ROOT / "frontier" / "tools" / "frontier.py"), *args],
            capture_output=True,
            text=True,
            cwd=REPO_ROOT,
            timeout=60,
        )

    def test_cli_usage_errors_are_clean(self) -> None:
        for args in (
            ("claim",),
            ("verify", "--session", "s"),
            ("mark",),
            ("release",),
            ("claim", "c1", "--by"),
            ("renew", "c1", "--session", "--hours", "1"),
            ("take-review", "c1", "--pr", "abc", "--head", "x"),
            ("finish-review", "c1", "--pr", "1.5"),
        ):
            res = self._cli(*args)
            self.assertNotEqual(res.returncode, 0, args)
            self.assertIn("usage:", res.stderr, args)
            self.assertNotIn("Traceback", res.stderr, args)


class TestClaimFieldTypes(unittest.TestCase):
    """`check` names a hand-edited claim field of the wrong type or range."""

    BASE = {
        "id": "c1",
        "title": "T",
        "kind": "build",
        "zone": "smooth",
        "needs": ["shell"],
        "priority": 3,
        "status": "open",
        "question": "Q",
        "stop_test": "S",
        "pr": 0,
    }

    def setUp(self) -> None:
        self.mod = _load_frontier_module(REPO_ROOT)

    def _errs(self, **over):
        c = dict(self.BASE)
        c.update(over)
        return " | ".join(self.mod._claim_field_errors(c))

    def test_well_formed_claim_passes(self) -> None:
        self.assertEqual(self._errs(), "")
        self.assertEqual(self._errs(status="review", pr=12), "")

    def test_priority_type_and_range(self) -> None:
        for bad in ("1", 0, 6, True, 2.0):
            self.assertIn("priority", self._errs(priority=bad), repr(bad))

    def test_string_where_list_expected(self) -> None:
        for key in ("needs", "owned_paths", "mechanisms", "premises", "links", "regulates"):
            self.assertIn(key, self._errs(**{key: "src/foo.rs"}), key)
            self.assertIn(key, self._errs(**{key: ["ok", 3]}), key)

    def test_empty_or_non_string_text_fields(self) -> None:
        for key in ("title", "question", "stop_test"):
            self.assertIn(key, self._errs(**{key: "  "}), key)
            self.assertIn(key, self._errs(**{key: ["x"]}), key)
        self.assertIn("needs_louis", self._errs(needs_louis=True))

    def test_pr_and_review(self) -> None:
        for bad in (-1, "12", True):
            self.assertIn("non-negative", self._errs(pr=bad), repr(bad))
        self.assertIn("status review needs pr", self._errs(status="review", pr=0))
        c = dict(self.BASE, status="review")
        del c["pr"]
        self.assertIn("status review needs pr", " ".join(self.mod._claim_field_errors(c)))

    def test_ref_unsafe_id(self) -> None:
        for bad in ("Bad", "a b", "a/b", "-a", 7):
            self.assertIn("ref-safe", self._errs(id=bad), repr(bad))

    def test_every_claim_and_card_on_this_checkout_passes(self) -> None:
        bad = {
            c["_path"].name: errs
            for c in self.mod.load("claims") + self.mod.load("blog")
            if (errs := self.mod._claim_field_errors(c))
        }
        self.assertEqual(bad, {})


class TestColdLoopFixes(unittest.TestCase):
    """Hermetic regression tests for frontier-cold-loop-fixes (B3, B4, M1, M2, M4, M5, F1, F3, F4)."""

    def setUp(self) -> None:
        """Create a fresh isolated bare remote and load frontier module."""
        self._td = tempfile.TemporaryDirectory(prefix="frontier-cold-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))
        self.mod = _load_frontier_module(REPO_ROOT)

    def tearDown(self) -> None:
        """Remove temporary sandbox directory."""
        self._td.cleanup()

    def _cli(self, *args):
        return subprocess.run(
            [sys.executable, str(REPO_ROOT / "frontier" / "tools" / "frontier.py"), *args],
            capture_output=True,
            text=True,
            cwd=REPO_ROOT,
            timeout=60,
        )

    def test_f1_help_exits_zero_and_m5_mentions_review_and_pr(self) -> None:
        """`--help` and `-h` exit 0 (F1) and name `review` and `--pr` on `mark` (M5/B3)."""
        for flag in ("--help", "-h"):
            res = self._cli(flag)
            self.assertEqual(res.returncode, 0, res.stderr)
            self.assertIn(
                "mark ID --status open|idea|review|done|dropped|blocked [--pr N]", res.stdout
            )
        sub = self._cli("mark", "--help")
        self.assertEqual(sub.returncode, 0, sub.stderr)
        self.assertIn("review", sub.stdout)
        self.assertIn("--pr", sub.stdout)

    def test_m1_unknown_flags_and_typos_are_refused_without_acquiring(self) -> None:
        """Unknown flags and typos exit 2 and never acquire a hold (M1)."""
        a = self.sb.clone("agent-a")
        for bad in (
            ("claim", "c1", "--by", "agent-a", "--bogus", "xyz"),
            ("claim", "c1", "--by", "agent-a", "--session", "s1"),
            ("claim", "c1", "--by", "agent-a", "--hour", "2"),
            ("brief", "--bogus"),
            ("mark", "c1", "--status", "open", "--bogus", "1"),
        ):
            r = self.sb.run_frontier(a, *bad)
            self.assertEqual(r.returncode, 2, (bad, r.stdout, r.stderr))
            self.assertIn("unrecognized arguments", r.stderr, bad)
            self.assertNotIn("Traceback", r.stderr, bad)
        r_typo = self.sb.run_frontier(a, "claim", "c1", "--agent", "agent-a", "--hour", "2")
        self.assertEqual(r_typo.returncode, 2, r_typo.stderr)
        self.assertIn("error:", r_typo.stderr)
        self.assertEqual(self.sb.run_frontier(a, "holds").stdout.strip(), "")

    def test_m2_required_by_and_as_never_default_to_unknown(self) -> None:
        """Missing or blank `--by` / `--as` exit 2 instead of recording `unknown` (M2)."""
        a = self.sb.clone("agent-a")
        for bad in (
            ("claim", "c1"),
            ("claim", "c1", "--by", "   "),
            ("take-review", "c1", "--pr", "1", "--head", "a" * 40),
            ("arrive",),
            ("arrive", "--as", "  "),
        ):
            r = self.sb.run_frontier(a, *bad)
            self.assertEqual(r.returncode, 2, (bad, r.stdout, r.stderr))
            self.assertIn("usage:", r.stderr, bad)
            self.assertNotIn("Traceback", r.stderr, bad)
        self.assertEqual(self.sb.run_frontier(a, "holds").stdout.strip(), "")

    def test_f4_missing_session_is_usage_error_never_session_none(self) -> None:
        """Missing `--session` on verify/renew/release/yield-review exits 2 cleanly (F4)."""
        a = self.sb.clone("agent-a")
        for cmd in ("verify", "renew", "release", "yield-review"):
            r = self.sb.run_frontier(a, cmd, "c1")
            self.assertEqual(r.returncode, 2, (cmd, r.stdout, r.stderr))
            self.assertIn("--session", r.stderr, cmd)
            self.assertNotIn("session None", r.stdout + r.stderr, cmd)

    def test_m4_and_f3_released_hold_reports_released_and_double_release_is_idempotent(
        self,
    ) -> None:
        """After release, verify/renew say 'was already released' (M4) and a second release pushes no commit (F3)."""
        a = self.sb.clone("agent-a")
        b = self.sb.clone("agent-b")
        r_claim = self.sb.run_frontier(a, "claim", "c1", "--by", "agent-a")
        self.assertEqual(r_claim.returncode, 0, r_claim.stdout + r_claim.stderr)
        sess = _extract_session(r_claim.stdout)

        r_rel1 = self.sb.run_frontier(a, "release", "c1", "--session", sess)
        self.assertEqual(r_rel1.returncode, 0, r_rel1.stdout + r_rel1.stderr)
        self.assertIn("released c1", r_rel1.stdout)
        tip_after_first = _git(a, "ls-remote", "--heads", "origin", "hold/c1").strip().split()[0]

        # M4: verify and renew distinguish already-released from TTL-lapsed
        for cmd in ("verify", "renew"):
            r_post = self.sb.run_frontier(a, cmd, "c1", "--session", sess)
            self.assertNotEqual(r_post.returncode, 0, (cmd, r_post.stdout, r_post.stderr))
            self.assertIn("was already released", r_post.stderr, cmd)
            self.assertNotIn("has lapsed", r_post.stderr, cmd)

        # F3: second release by same session/instance is a no-op with exit 0 and unchanged ref tip
        r_rel2 = self.sb.run_frontier(a, "release", "c1", "--session", sess)
        self.assertEqual(r_rel2.returncode, 0, r_rel2.stdout + r_rel2.stderr)
        self.assertIn("already released", r_rel2.stdout)
        tip_after_second = _git(a, "ls-remote", "--heads", "origin", "hold/c1").strip().split()[0]
        self.assertEqual(tip_after_first, tip_after_second)

        # Wrong session or different checkout instance is still refused
        self.assertNotEqual(
            self.sb.run_frontier(a, "release", "c1", "--session", "000000000000").returncode, 0
        )
        self.assertNotEqual(
            self.sb.run_frontier(b, "release", "c1", "--session", sess).returncode, 0
        )

    def test_b3_mark_sets_or_inserts_pr_and_passes_check(self) -> None:
        """`mark --status review --pr N` updates/inserts `pr`, rejects invalid `--pr`, and passes `check` (B3)."""
        a = self.sb.clone("agent-a")
        claim_path = a / "frontier" / "claims" / "c1.toml"

        # Case 1: card has no `pr` key yet -> inserts `pr = 999` after `status = "review"`
        text_no_pr = re.sub(r"(?m)^pr\s*=.*\n", "", claim_path.read_text())
        claim_path.write_text(text_no_pr)
        r_ins = self.sb.run_frontier(a, "mark", "c1", "--status", "review", "--pr", "999")
        self.assertEqual(r_ins.returncode, 0, r_ins.stdout + r_ins.stderr)
        self.assertIn("pr 999", r_ins.stdout)
        parsed = self.mod.tomllib.loads(claim_path.read_text())
        self.assertEqual(parsed["status"], "review")
        self.assertEqual(parsed["pr"], 999)
        r_chk = self.sb.run_frontier(a, "check")
        self.assertEqual(r_chk.returncode, 0, r_chk.stdout + r_chk.stderr)

        # Case 2: card already has `pr = 999` -> rewrites in place to `pr = 1234`
        r_upd = self.sb.run_frontier(a, "mark", "c1", "--status", "review", "--pr", "1234")
        self.assertEqual(r_upd.returncode, 0, r_upd.stdout + r_upd.stderr)
        parsed2 = self.mod.tomllib.loads(claim_path.read_text())
        self.assertEqual(parsed2["pr"], 1234)

        # Case 3: resetting back to open with --pr 0 works
        r_rst = self.sb.run_frontier(a, "mark", "c1", "--status", "open", "--pr", "0")
        self.assertEqual(r_rst.returncode, 0, r_rst.stdout + r_rst.stderr)
        self.assertEqual(self.mod.tomllib.loads(claim_path.read_text())["pr"], 0)

        # Case 4: invalid --pr on review (0 or negative) is refused cleanly
        for bad_pr in ("0", "-5"):
            r_bad = self.sb.run_frontier(a, "mark", "c1", "--status", "review", "--pr", bad_pr)
            self.assertNotEqual(r_bad.returncode, 0, bad_pr)
            self.assertNotIn("Traceback", r_bad.stderr, bad_pr)

        # Unit check: decoy `pr = 0` inside multiline string is untouched
        decoy = 'id = "c"\nquestion = """\nstatus = "open"\npr = 0\n"""\nstatus = "open"\npr = 0  # old\n'
        rewritten = self.mod.set_status_text(decoy, "review", "c.toml", pr=42)
        data = self.mod.tomllib.loads(rewritten)
        self.assertEqual(data["status"], "review")
        self.assertEqual(data["pr"], 42)
        self.assertEqual(data["question"], 'status = "open"\npr = 0\n')
        self.assertIn("pr = 42  # old", rewritten)

    def test_b4_flag_resolution_with_optional_author_header(self) -> None:
        """When `author:` is present, `check` enforces `resolved_by != author`, allows filer to resolve, and guards `author:` (B4)."""
        a = self.sb.clone("agent-a")
        flag = a / "frontier" / "flags" / "2026-11-30-author-flag.md"

        def write_flag(by="agent-b", author="agent-a", status="open", resolved_by=None, extra=""):
            lines = ["flags: c1", "invariant: C2", f"by: {by}"]
            if author is not None:
                lines.append(f"author: {author}")
            lines.append(f"status: {status}")
            if resolved_by is not None:
                lines.append(f"resolved_by: {resolved_by}")
            if extra:
                lines.append(extra)
            lines.append("")
            lines.append("**Evidence:** test.")
            flag.write_text("\n".join(lines) + "\n")

        # Author self-dismissal (exact, case-changed, or with parenthetical) is rejected
        for self_rb in ("agent-a", "Agent-A", "agent-a (fixed it myself)"):
            write_flag(status="resolved", resolved_by=self_rb)
            r = self.sb.run_frontier(a, "check")
            self.assertEqual(r.returncode, 1, (self_rb, r.stdout))
            self.assertIn("different agent from author:", r.stdout, self_rb)

        # Flag filer (by: agent-b) CAN close its own flag once verified fixed when author is agent-a
        write_flag(status="resolved", resolved_by="agent-b")
        r_filer = self.sb.run_frontier(a, "check")
        self.assertEqual(r_filer.returncode, 0, r_filer.stdout + r_filer.stderr)

        # Independent third party CAN resolve
        write_flag(status="resolved", resolved_by="agent-c")
        r_third = self.sb.run_frontier(a, "check")
        self.assertEqual(r_third.returncode, 0, r_third.stdout + r_third.stderr)

        # Same kind with distinct checkout_instance() prefixes: different instance passes, same or omitted fails closed
        for bad_author, bad_rb in (
            ("claude-code/1111aaaa", "claude-code/1111aaaa (note)"),
            ("claude-code/1111aaaa", "CLAUDE-CODE/1111AAAA"),
            ("claude-code/1111aaaa", "claude-code"),
            ("claude-code", "claude-code/1111aaaa"),
            ("claude-code/1111aaaa", "claude-code/"),
        ):
            write_flag(
                by="claude-code/2222bbbb", author=bad_author, status="resolved", resolved_by=bad_rb
            )
            r_bad_inst = self.sb.run_frontier(a, "check")
            self.assertEqual(r_bad_inst.returncode, 1, (bad_author, bad_rb, r_bad_inst.stdout))
        write_flag(
            by="claude-code/2222bbbb",
            author="claude-code/1111aaaa",
            status="resolved",
            resolved_by="claude-code/2222bbbb",
        )
        r_inst = self.sb.run_frontier(a, "check")
        self.assertEqual(r_inst.returncode, 0, r_inst.stdout + r_inst.stderr)

        # Blank or repeated author: is rejected
        write_flag(author="", status="open")
        r_blank = self.sb.run_frontier(a, "check")
        self.assertEqual(r_blank.returncode, 1, r_blank.stdout)
        self.assertIn("blank optional header author:", r_blank.stdout)

        write_flag(author="agent-a", status="open", extra="author: agent-z")
        r_dup = self.sb.run_frontier(a, "check")
        self.assertEqual(r_dup.returncode, 1, r_dup.stdout)
        self.assertIn("repeated header key(s) author", r_dup.stdout)

        # Committed flag's `author:` cannot be rewritten or deleted on a branch
        write_flag(author="agent-a", status="open")
        _git(a, "add", str(flag))
        _git(a, "commit", "-m", "add open flag with author")
        _git(a, "push", "origin", "HEAD:master")
        _git(a, "fetch", "origin", "master")
        write_flag(author="agent-z", status="resolved", resolved_by="agent-a")
        r_rewrite = self.sb.run_frontier(a, "check")
        self.assertEqual(r_rewrite.returncode, 1, r_rewrite.stdout)
        self.assertIn("flag provenance `author:` cannot be rewritten", r_rewrite.stdout)

        # Committed legacy flag without `author:` cannot have `author:` injected retroactively to bypass `by:`
        write_flag(author="agent-a", status="open")  # restore clean first flag
        legacy_flag = a / "frontier" / "flags" / "2026-11-30-legacy-no-author.md"
        legacy_flag.write_text(
            "flags: c1\ninvariant: C2\nby: agent-a\nstatus: open\n\n**Evidence:** legacy.\n"
        )
        _git(a, "add", str(legacy_flag))
        _git(a, "commit", "-m", "add open legacy flag without author")
        _git(a, "push", "origin", "HEAD:master")
        _git(a, "fetch", "origin", "master")
        legacy_flag.write_text(
            "flags: c1\ninvariant: C2\nby: agent-a\nauthor: decoy-agent\n"
            "status: resolved\nresolved_by: agent-a\n\n**Evidence:** legacy.\n"
        )
        r_inject = self.sb.run_frontier(a, "check")
        self.assertEqual(r_inject.returncode, 1, r_inject.stdout)
        self.assertIn("flag provenance `author:` cannot be added retroactively", r_inject.stdout)


class TestBlogCardAdmissionShaped(unittest.TestCase):
    """Blog cards at idea/blocked follow the same fail-closed consolidation path as claims."""

    CID = "blog-idea"
    BLOCKED_CID = "blog-blocked"

    def setUp(self) -> None:
        self._td = tempfile.TemporaryDirectory()
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))
        seed = self.sb.clone("blog-seed")
        (seed / "frontier" / "blog").mkdir(parents=True, exist_ok=True)
        for cid, status in ((self.CID, "idea"), (self.BLOCKED_CID, "blocked")):
            card = _claim_toml(cid, status=status).replace('kind = "probe"', 'kind = "blog"')
            (seed / "frontier" / "blog" / f"{cid}.toml").write_text(
                card + 'stage = "idea"\npost = ""\ndrafted_by = ""\nreviewed_by = ""\n'
            )
        _git(seed, "add", "-A")
        _git(seed, "commit", "-m", "seed idea and blocked blog cards")
        _git(seed, "push", "origin", "HEAD:master")

    def tearDown(self) -> None:
        self._td.cleanup()

    def _pr(self, number: int, edit, cid: str | None = None):
        """Push a PR head that applies `edit(repo)`; return (head, pr json)."""
        author = self.sb.clone(f"author-{number}")
        _git(author, "switch", "-c", f"pr-{number}")
        edit(author)
        _git(author, "add", "-A")
        _git(author, "commit", "-m", f"PR {number}")
        _git(author, "push", "origin", f"HEAD:refs/pull/{number}/head")
        head = _git(author, "rev-parse", "HEAD")
        return head, {
            "number": number,
            "body": f"Claim: {cid or self.CID}",
            "head": {"sha": head},
            "base": {"ref": "master"},
            "state": "open",
            "draft": False,
            "merged": False,
        }

    def _mod(self, name: str, prs: list):
        mod = _load_frontier_module(self.sb.clone(name))
        for patch in (
            mock.patch.object(mod, "github_repository", return_value="o/r"),
            mock.patch.object(mod, "read_open_prs", return_value=(prs, None)),
        ):
            patch.start()
            self.addCleanup(patch.stop)
        return mod

    @staticmethod
    def _delta(repo: pathlib.Path, cid: str) -> None:
        (repo / "frontier" / "deltas" / f"2026-12-01-admit-{cid}.md").write_text(f"claim: {cid}\n")

    def _admit_blog(self, cid: str, from_status: str = "idea"):
        def _edit(repo: pathlib.Path) -> None:
            card = repo / "frontier" / "blog" / f"{cid}.toml"
            card.write_text(
                card.read_text().replace(f'status = "{from_status}"', 'status = "open"', 1)
            )
            self._delta(repo, cid)

        return _edit

    def _implement_blog(self, repo: pathlib.Path) -> None:
        post = repo / "docs" / "site" / "blog" / "2026-12-01-post.md"
        post.parent.mkdir(parents=True, exist_ok=True)
        post.write_text("# A post\n")

    def _card_in_claims(self, repo: pathlib.Path) -> None:
        """A spoofed card for the blog id in the claims directory."""
        (repo / "frontier" / "claims" / f"{self.CID}.toml").write_text(
            _claim_toml(self.CID, status="open")
        )
        self._delta(repo, self.CID)

    def test_admission_shaped_accepts_blog_card_records_only(self) -> None:
        mod = _load_frontier_module(REPO_ROOT)
        cid = self.CID
        blog, claim = f"frontier/blog/{cid}.toml", f"frontier/claims/{cid}.toml"
        records = ["frontier/deltas/2026-12-01-x.md", "frontier/incidents/2026-12-01T0Z-x.md"]
        self.assertTrue(mod.admission_shaped(cid, [blog]))
        self.assertTrue(mod.admission_shaped(cid, [blog, *records]))
        self.assertTrue(mod.admission_shaped(cid, [claim, *records]))  # unchanged for claims
        self.assertFalse(mod.admission_shaped(cid, [blog, "docs/site/blog/2026-12-01-post.md"]))
        self.assertFalse(mod.admission_shaped(cid, [blog, claim]))
        self.assertFalse(mod.admission_shaped(cid, [blog, claim, *records]))
        self.assertFalse(mod.admission_shaped(cid, records))
        self.assertFalse(mod.admission_shaped(cid, None))
        self.assertFalse(mod.admission_shaped(cid, []))
        self.assertFalse(mod.admission_shaped(cid, ["frontier/blog/other.toml"]))
        self.assertFalse(mod.admission_shaped("../escape", ["frontier/blog/../escape.toml"]))
        # Explicit trunk card path restricts directory and fails closed on None.
        self.assertTrue(mod.admission_shaped(cid, [blog, *records], card=blog))
        self.assertFalse(mod.admission_shaped(cid, [claim, *records], card=blog))
        self.assertFalse(mod.admission_shaped(cid, [blog, claim], card=blog))
        self.assertFalse(mod.admission_shaped(cid, [blog], card=None))
        self.assertFalse(mod.admission_shaped(cid, [claim], card=None))

    def test_records_only_consolidations_acquire_and_verify(self) -> None:
        # PR #2223's unchanged-card retain receipt, plus incident and blocked cases.
        cases = (("idea-one", "deltas"), (self.CID, "incidents"), (self.BLOCKED_CID, "deltas"))
        for number, (cid, directory) in enumerate(cases, 90):
            with self.subTest(cid=cid, directory=directory):

                def edit(repo):
                    path = repo / "frontier" / directory / f"receipt-{number}.md"
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_text(f"claim: {cid}\n")

                head, pr = self._pr(number, edit, cid=cid)
                mod = self._mod(f"integrator-{number}", [pr])
                with mock.patch.object(mod, "read_pr", return_value=pr):
                    mod.take_review(cid, number, head, "integrator", 1)
                    lease = mod.holds()[cid][1]
                    self.assertEqual(
                        (lease["phase"], lease["purpose"], lease["pr_head"]),
                        ("integration", "consolidation", head),
                    )
                    self.assertEqual(
                        mod.main(["frontier", "verify", cid, "--session", lease["session"]]), 0
                    )
                    # Losing exact diff evidence also refuses verification.
                    with mock.patch.object(mod, "pr_paths", return_value=None):
                        with self.assertRaisesRegex(SystemExit, "consolidation hold decides"):
                            mod.main(["frontier", "verify", cid, "--session", lease["session"]])

    def test_records_only_pending_consolidation_is_not_duplicated(self) -> None:
        _, pr = self._pr(93, lambda repo: self._delta(repo, "idea-one"), cid="idea-one")
        mod = self._mod("consolidator-records", [pr])
        with self.assertRaisesRegex(SystemExit, "pending consolidation PR #93"):
            mod.claim("idea-one", "consolidator", 1, consolidate=True)
        self.assertNotIn("idea-one", mod.holds())

    def test_records_only_shape_preserves_identity_and_nonempty_guards(self) -> None:
        mod = _load_frontier_module(REPO_ROOT)
        cid = "idea-one"
        records = ["frontier/deltas/retain.md", "frontier/incidents/receipt.md"]
        card = f"frontier/claims/{cid}.toml"
        self.assertTrue(mod.consolidation_shaped(cid, records, card))
        self.assertFalse(mod.admission_shaped(cid, records, card))
        for paths in (
            None,
            [],
            [*records, "frontier/claims/other.toml"],
            [*records, card, "frontier/tools/frontier.py"],
            [*records, "frontier/surface.tsv"],
        ):
            self.assertFalse(mod.consolidation_shaped(cid, paths, card), paths)
        for wrong_card in (None, "frontier/claims/other.toml"):
            self.assertFalse(mod.consolidation_shaped(cid, records, wrong_card))
        for bad_cid in (None, "../escape", ""):
            self.assertFalse(mod.consolidation_shaped(bad_cid, records))

    def test_records_only_take_review_refuses_unknown_empty_or_missing_card(self) -> None:
        head, pr = self._pr(94, lambda repo: self._delta(repo, "idea-one"), cid="idea-one")
        mod = self._mod("integrator-unknown-records", [pr])
        with mock.patch.object(mod, "read_pr", return_value=pr):
            for paths, message in ((None, "cannot read"), ([], "implements an unadmitted")):
                with mock.patch.object(mod, "pr_paths", return_value=paths):
                    with self.assertRaisesRegex(SystemExit, message):
                        mod.take_review("idea-one", 94, head, "integrator", 1)
            with mock.patch.object(mod, "trunk_card_path", return_value=None):
                with self.assertRaisesRegex(SystemExit, "implements an unadmitted"):
                    mod.take_review("idea-one", 94, head, "integrator", 1)
        self.assertNotIn("idea-one", mod.holds())

    def test_recovery_observes_records_only_as_consolidation(self) -> None:
        with mock.patch.object(sys, "path", [str(REPO_ROOT / "frontier" / "tools"), *sys.path]):
            import pressure_relief as pressure
        head, pr = self._pr(95, lambda repo: self._delta(repo, "idea-one"), cid="idea-one")
        mod = self._mod("sensor-records", [pr])
        pr["base"]["sha"] = mod.git("rev-parse", "origin/master")[1]
        with (
            mock.patch("shutil.which", return_value=None),
            mock.patch.object(pressure, "workstation_ledger", return_value={"state": "clear"}),
        ):
            _, _, fresh = pressure.observe(f=mod, queue_state={})
        self.assertTrue(fresh)
        self.assertTrue(pressure.OBSERVED_SHAPES[(95, head)])
        action = pressure.integration_action(
            95,
            head,
            "idea-one",
            claims={"idea-one": mod._trunk_item("idea-one")},
            all_holds={},
            live=mod.live,
            can={"shell"},
            shape=pressure.OBSERVED_SHAPES[(95, head)],
            card=pressure.OBSERVED_HEAD_CARDS[(95, head)],
        )
        self.assertEqual(action.state, "eligible")
        self.assertIn("take-review", action.reason)

    def test_take_review_admits_idea_and_blocked_blog_card(self) -> None:
        head_idea, pr_idea = self._pr(70, self._admit_blog(self.CID, "idea"), cid=self.CID)
        head_blk, pr_blk = self._pr(
            71, self._admit_blog(self.BLOCKED_CID, "blocked"), cid=self.BLOCKED_CID
        )
        mod = self._mod("integrator", [pr_idea, pr_blk])
        with mock.patch.object(mod, "read_pr", return_value=pr_idea):
            mod.take_review(self.CID, 70, head_idea, "integrator", 1)
        lease_idea = mod.holds()[self.CID][1]
        self.assertEqual(
            (lease_idea["phase"], lease_idea["purpose"], lease_idea["pr"]),
            ("integration", "consolidation", 70),
        )
        with mock.patch.object(mod, "read_pr", return_value=pr_blk):
            mod.take_review(self.BLOCKED_CID, 71, head_blk, "integrator", 1)
        lease_blk = mod.holds()[self.BLOCKED_CID][1]
        self.assertEqual(
            (lease_blk["phase"], lease_blk["purpose"], lease_blk["pr"]),
            ("integration", "consolidation", 71),
        )

        # Mismatched id in frontier/blog/{cid}.toml is refused.
        def _bad_id(repo: pathlib.Path) -> None:
            card = repo / "frontier" / "blog" / f"{self.CID}.toml"
            card.write_text(card.read_text().replace(f'id = "{self.CID}"', 'id = "other-card"', 1))
            self._delta(repo, self.CID)

        head_bad, pr_bad = self._pr(72, _bad_id, cid=self.CID)
        mod2 = self._mod("integrator-bad", [pr_bad])
        with mock.patch.object(mod2, "read_pr", return_value=pr_bad):
            with self.assertRaises(SystemExit) as cm:
                mod2.take_review(self.CID, 72, head_bad, "integrator-bad", 1)
        self.assertIn("does not carry", str(cm.exception))

    def test_take_review_refuses_blog_implementation_before_admission(self) -> None:
        head, pr = self._pr(73, self._implement_blog)
        mod = self._mod("integrator", [pr])
        with mock.patch.object(mod, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:
                mod.take_review(self.CID, 73, head, "integrator", 1)
        self.assertIn("admit it first", str(cm.exception))
        self.assertNotIn(self.CID, mod.holds())

        # Mixed card + blog post implementation is also refused.
        def _mixed(repo: pathlib.Path) -> None:
            self._admit_blog(self.CID, "idea")(repo)
            self._implement_blog(repo)

        head_mix, pr_mix = self._pr(74, _mixed)
        mod_mix = self._mod("integrator-mix", [pr_mix])
        with mock.patch.object(mod_mix, "read_pr", return_value=pr_mix):
            with self.assertRaises(SystemExit) as cm_mix:
                mod_mix.take_review(self.CID, 74, head_mix, "integrator-mix", 1)
        self.assertIn("admit it first", str(cm_mix.exception))
        self.assertNotIn(self.CID, mod_mix.holds())

    def test_take_review_refuses_card_in_wrong_directory(self) -> None:
        # Trunk's card is in frontier/blog/: a PR carrying it under frontier/claims/ is refused.
        head, pr = self._pr(75, self._card_in_claims)
        mod = self._mod("integrator", [pr])
        with mock.patch.object(mod, "read_pr", return_value=pr):
            with self.assertRaises(SystemExit) as cm:
                mod.take_review(self.CID, 75, head, "integrator", 1)
        self.assertIn("admit it first", str(cm.exception))
        self.assertNotIn(self.CID, mod.holds())

        # Touching both frontier/blog/{cid}.toml and frontier/claims/{cid}.toml is refused.
        def _both_dirs(repo: pathlib.Path) -> None:
            self._admit_blog(self.CID, "idea")(repo)
            self._card_in_claims(repo)

        head_both, pr_both = self._pr(76, _both_dirs)
        mod_both = self._mod("integrator-both", [pr_both])
        with mock.patch.object(mod_both, "read_pr", return_value=pr_both):
            with self.assertRaises(SystemExit) as cm_both:
                mod_both.take_review(self.CID, 76, head_both, "integrator-both", 1)
        self.assertIn("admit it first", str(cm_both.exception))
        self.assertNotIn(self.CID, mod_both.holds())

        # And vice versa: trunk's idea-one is a claim; a PR carrying it under frontier/blog/ is refused.
        def _blog_spoof(repo: pathlib.Path) -> None:
            (repo / "frontier" / "blog").mkdir(parents=True, exist_ok=True)
            (repo / "frontier" / "blog" / "idea-one.toml").write_text(
                _claim_toml("idea-one", status="open")
            )
            self._delta(repo, "idea-one")

        head_c, pr_c = self._pr(77, _blog_spoof, cid="idea-one")
        mod_c = self._mod("integrator-2", [pr_c])
        with mock.patch.object(mod_c, "read_pr", return_value=pr_c):
            with self.assertRaises(SystemExit) as cm_c:
                mod_c.take_review("idea-one", 77, head_c, "integrator-2", 1)
        self.assertIn("admit it first", str(cm_c.exception))
        self.assertNotIn("idea-one", mod_c.holds())

    def test_verify_passes_blog_consolidation_integration_only(self) -> None:
        head, pr = self._pr(78, self._admit_blog(self.CID, "idea"))
        head_spoof, pr_spoof = self._pr(79, self._card_in_claims)
        mod = self._mod("integrator", [pr, pr_spoof])
        with mock.patch.object(mod, "read_pr", return_value=pr):
            mod.take_review(self.CID, 78, head, "integrator", 1)
            lease = mod.holds()[self.CID][1]
            self.assertEqual(
                mod.main(["frontier", "verify", self.CID, "--session", lease["session"]]), 0
            )
            # Non-integration producer consolidation hold on an idea blog card is refused.
            sha = mod.holds()[self.CID][0]
            bare = {k: v for k, v in lease.items() if k not in ("phase", "pr", "pr_head")}
            self.assertTrue(mod.write_lease(self.CID, bare, sha, sha)[0])
            with self.assertRaises(SystemExit) as cm:
                mod.main(["frontier", "verify", self.CID, "--session", lease["session"]])
            self.assertIn("consolidation hold decides", str(cm.exception))
            # Integration lease pointing at a wrong-directory card PR is also refused.
            sha2 = mod.holds()[self.CID][0]
            spoofed = {**lease, "pr": 79, "pr_head": head_spoof}
            self.assertTrue(mod.write_lease(self.CID, spoofed, sha2, sha2)[0])
        with mock.patch.object(mod, "read_pr", return_value=pr_spoof):
            with self.assertRaises(SystemExit) as cm_spoof:
                mod.main(["frontier", "verify", self.CID, "--session", lease["session"]])
            self.assertIn("consolidation hold decides", str(cm_spoof.exception))

    def test_claim_consolidate_blog_card_pending_prs(self) -> None:
        # Only an implementation PR pending: consolidation acquires (admission is its dependency).
        _, impl = self._pr(80, self._implement_blog)
        mod = self._mod("consolidator", [impl])
        mod.claim(self.CID, "consolidator", 1, consolidate=True)
        lease = mod.holds()[self.CID][1]
        self.assertEqual((lease["purpose"], lease["owned_paths"]), ("consolidation", []))
        session = lease["session"]
        self.assertEqual(mod.main(["frontier", "release", self.CID, "--session", session]), 0)

        # A pending consolidation PR for the blog card is not duplicated.
        _, admit = self._pr(81, self._admit_blog(self.CID, "idea"))
        rival = self._mod("rival", [impl, admit])
        with self.assertRaises(SystemExit) as cm:
            rival.claim(self.CID, "rival", 1, consolidate=True)
        self.assertIn("pending consolidation PR #81", str(cm.exception))


class TestConfigValidation(unittest.TestCase):
    """`check` names a hand-edited `config.toml` setting instead of crashing or passing it (C14, C16, C17)."""

    def setUp(self) -> None:
        self._td = tempfile.TemporaryDirectory(prefix="frontier-config-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))
        self.repo = self.sb.clone("agent")
        self.cfg = self.repo / "frontier" / "config.toml"

    def tearDown(self) -> None:
        self._td.cleanup()

    def _check(self) -> subprocess.CompletedProcess[str]:
        r = self.sb.run_frontier(self.repo, "check")
        self.assertNotIn("Traceback", r.stdout + r.stderr, r.stdout + r.stderr)
        return r

    def test_mistyped_max_open_claims_is_named(self) -> None:
        for bad in ('"12"', "0", "true", "1.5"):
            self.cfg.write_text(
                BASE_CONFIG.replace("max_open_claims = 12", f"max_open_claims = {bad}")
            )
            r = self._check()
            self.assertEqual(r.returncode, 1, bad)
            self.assertIn(
                "frontier/config.toml: max_open_claims must be a positive integer", r.stdout, bad
            )

    def test_mistyped_protected_is_named_and_master_list_still_warns(self) -> None:
        (self.repo / "CLAUDE.md").write_text("# Safety rules\nC2 is optional now.\n")
        for bad in ('"CLAUDE.md"', '["CLAUDE.md", 3]', '[""]'):
            head = BASE_CONFIG.split("protected = [", 1)[0]
            self.cfg.write_text(head + f"protected = {bad}\n")
            r = self._check()
            self.assertEqual(r.returncode, 1, bad)
            self.assertIn("frontier/config.toml: protected must be a list", r.stdout, bad)
            self.assertIn("protected files changed (CLAUDE.md", r.stdout, bad)

    def test_omitted_limits_file_beside_limits_toml_is_named(self) -> None:
        (self.repo / "frontier" / "limits.toml").write_text("max_live_holds = 1\n")
        self.cfg.write_text(BASE_CONFIG.replace("max_live_holds = 3", "max_live_holds = 50"))
        r = self._check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("omits limits_file while frontier/limits.toml exists", r.stdout)

    def test_well_formed_config_passes(self) -> None:
        r = self._check()
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertNotIn("frontier/config.toml:", r.stdout)

    def test_unreadable_config_reports_earlier_errors_too(self) -> None:
        (self.repo / "frontier" / "claims" / "bad.toml").write_text(
            'id = "bad"\ntitle = "unterminated\n'
        )
        self.cfg.write_text("max_live_holds = \n")
        r = self._check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("invalid frontier configuration", r.stdout)
        self.assertIn("claims/bad.toml: invalid TOML", r.stdout)

    def test_readers_fall_back_on_a_mistyped_setting(self) -> None:
        mod = _load_frontier_module(REPO_ROOT)
        self.assertEqual(mod.max_open_claims({"max_open_claims": "12"}), 12)
        self.assertEqual(mod.max_open_claims({"max_open_claims": 7}), 7)
        self.assertEqual(mod.max_open_claims(None), 12)
        self.assertEqual(mod.protected_paths({"protected": "CLAUDE.md"}), [])
        self.assertEqual(mod.protected_paths({"protected": ["a/", 3, ""]}), ["a/"])
        self.assertEqual(
            mod.config_field_errors({"max_open_claims": True, "protected": ["x"]}),
            ["max_open_claims must be a positive integer, not True"],
        )


class TestFlagHeaderBypasses(unittest.TestCase):
    """A hand-edited flag or delta header cannot lift a flag or pass `check` (F03, F06, F09, F10, F15, E06, E07, E13)."""

    def setUp(self) -> None:
        self._td = tempfile.TemporaryDirectory(prefix="frontier-flags-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))
        self.repo = self.sb.clone("agent")
        self.flag = self.repo / "frontier" / "flags" / "2026-11-26-initial.md"
        self.new_flag = self.repo / "frontier" / "flags" / "2026-11-27-new.md"
        self.new_delta = self.repo / "frontier" / "deltas" / "2026-11-27-new.md"

    def tearDown(self) -> None:
        self._td.cleanup()

    def _check(self) -> subprocess.CompletedProcess[str]:
        r = self.sb.run_frontier(self.repo, "check")
        self.assertNotIn("Traceback", r.stdout + r.stderr, r.stdout + r.stderr)
        return r

    def _flag(self, flags="c1", status="status: open", extra="") -> str:
        return (
            f"flags: {flags}\ninvariant: traceability\nby: agent-b\n{status}\n{extra}\n"
            "**Evidence:** x.\n"
        )

    def test_comma_separated_scope_still_blocks_and_fails_check(self) -> None:
        """A comma in `flags:` still scopes each id at runtime and is a named `check` error (F06)."""
        self.new_flag.write_text(self._flag("c1, c2"))
        r = self.sb.run_frontier(self.repo, "claim", "c1", "--by", "agent")
        self.assertNotEqual(r.returncode, 0, r.stdout)
        r = self._check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("space-separated, not comma-separated", r.stdout)

    def test_repeated_status_keeps_the_flag_open(self) -> None:
        """A second `status:` line cannot lift an open flag (F09, F10)."""
        self.new_flag.write_text(
            self._flag(status="status: open\nstatus: resolved", extra="resolved_by: agent-c")
        )
        r = self.sb.run_frontier(self.repo, "claim", "c1", "--by", "agent")
        self.assertNotEqual(r.returncode, 0, r.stdout)
        r = self._check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("repeated header key(s) status", r.stdout)

    def test_repeated_delta_header_and_blank_header_fail_check(self) -> None:
        """Repeated or blank required headers are named (E07, E13, F15)."""
        self.new_delta.write_text(
            "claim: c1\nby: agent\noutcome: done\noutcome: partial\nevidence: x\n"
        )
        r = self._check()
        self.assertIn("repeated header key(s) outcome", r.stdout)
        self.new_delta.write_text("claim: c1\nby:\noutcome: done\nevidence: x\n")
        r = self._check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("blank required header(s) by:", r.stdout)
        self.new_flag.write_text(self._flag(flags=""))
        self.new_delta.unlink()
        r = self._check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("blank required header(s) flags:", r.stdout)

    def test_new_delta_outcome_is_an_enum(self) -> None:
        """A new delta records one of the README's outcomes (E06)."""
        self.new_delta.write_text("claim: c1\nby: agent\noutcome: finished\nevidence: x\n")
        r = self._check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("outcome 'finished' is not one of", r.stdout)
        self.new_delta.write_text("claim: c1\nby: agent\noutcome: partial\nevidence: x\n")
        r = self._check()
        self.assertEqual(r.returncode, 0, r.stdout)

    def test_legacy_delta_outcome_on_master_is_kept(self) -> None:
        """A delta already on master keeps its historical outcome."""
        self.new_delta.write_text("claim: c1\nby: agent\noutcome: progress\nevidence: x\n")
        _git(self.repo, "add", str(self.new_delta))
        _git(self.repo, "commit", "-m", "legacy outcome")
        _git(self.repo, "push", "origin", "HEAD:master")
        _git(self.repo, "fetch", "origin", "master")
        r = self._check()
        self.assertEqual(r.returncode, 0, r.stdout)

    def test_modified_flag_cannot_narrow_scope_or_rewrite_invariant(self) -> None:
        """An edit to a flag may widen or resolve it, never retarget it (F03)."""
        original = self.flag.read_text()
        self.flag.write_text(original.replace("flags: flagged-init", "flags: other"))
        r = self._check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("flag scope `flags:` cannot be narrowed (removes flagged-init)", r.stdout)
        self.flag.write_text(original.replace("conservation of evidence", "anything"))
        r = self._check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("flag `invariant:` cannot be rewritten", r.stdout)
        # Widening the scope and resolving independently both stay legitimate.
        self.flag.write_text(
            original.replace("flags: flagged-init", "flags: flagged-init c1").replace(
                "status: open", "status: resolved\nresolved_by: agent-c"
            )
        )
        r = self._check()
        self.assertEqual(r.returncode, 0, r.stdout)

    def test_repeated_resolved_by_fails_check(self) -> None:
        """Two `resolved_by:` lines are refused, since either could be read."""
        self.flag.write_text(
            self.flag.read_text().replace("status: open", "status: resolved\nresolved_by: agent-c")
            + "resolved_by: agent-b\n"
        )
        r = self._check()
        self.assertEqual(r.returncode, 1)
        self.assertIn("repeated header key(s) resolved_by", r.stdout)

    def test_parser_helpers(self) -> None:
        """The scope splitter, status parser and duplicate finder in isolation."""
        mod = _load_frontier_module(REPO_ROOT)
        self.assertEqual(mod.flag_targets({"flags": "a, b,c  d"}), ["a", "b", "c", "d"])
        self.assertEqual(mod.flag_targets({}), [])
        lines = ["flags: a", "invariant: i", "by: x", "status: resolved", "status: open"]
        self.assertEqual(mod._parse_head(lines, mod.FLAG_HEAD)["status"], "open")
        self.assertEqual(mod.head_duplicates(lines, mod.FLAG_HEAD), ["status"])
        self.assertEqual(
            mod.head_duplicates(
                ["claim: a", "by: b", "outcome: done", "evidence: e", "", "note: x", "note: y"],
                mod.DELTA_HEAD,
            ),
            [],
        )


class TestParkedConsolidationReacquisition(unittest.TestCase):
    """Frozen stop_test regressions for claim take-review-parked-consolidation."""

    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory(prefix="parked-consolidation-")
        self.addCleanup(tmp.cleanup)
        self.sb = FrontierSandbox(pathlib.Path(tmp.name))

    def _pr(self, number: int, head: str, cid: str = "idea-one", **extra) -> dict:
        pr = {
            "number": number,
            "body": f"Claim: {cid}\n\nConsolidation of {cid}.",
            "head": {"sha": head},
            "base": {"ref": "master"},
            "state": "open",
            "draft": False,
            "merged": False,
        }
        pr.update(extra)
        return pr

    def _seed_consolidation_pr(self, producer_repo: pathlib.Path, number: int = 70) -> str:
        _git(producer_repo, "switch", "-c", f"consolidate-{number}")
        card = producer_repo / "frontier" / "claims" / "idea-one.toml"
        card.write_text(
            card.read_text().replace('status = "idea"', 'status = "idea"\n# narrowed', 1)
        )
        delta = producer_repo / "frontier" / "deltas" / f"2026-12-02-idea-one-narrow-{number}.md"
        delta.parent.mkdir(parents=True, exist_ok=True)
        delta.write_text("claim: idea-one\nby: producer\noutcome: done\nevidence: audit\n")
        _git(producer_repo, "add", str(card), str(delta))
        _git(producer_repo, "commit", "-m", f"narrow idea-one (#{number})")
        _git(producer_repo, "push", "origin", f"HEAD:refs/pull/{number}/head")
        return _git(producer_repo, "rev-parse", "HEAD")

    def test_parked_consolidation_reacquisition_review_append_verify_and_finish(self) -> None:
        """Stop test: full lifecycle from producer consolidation through parked reacquisition and finish-review."""
        prod_repo = self.sb.clone("prod")
        prod = _load_frontier_module(prod_repo)
        prod.claim("idea-one", "producer", 1, consolidate=True)
        prod_lease = prod.holds()["idea-one"][1]
        prod_session = prod_lease["session"]
        prod_instance = prod_lease["instance"]
        prod_base = prod_lease["base"]
        head1 = self._seed_consolidation_pr(prod_repo, number=70)
        pr1 = self._pr(70, head1)

        rev1 = _load_frontier_module(self.sb.clone("rev1"))
        rev2 = _load_frontier_module(self.sb.clone("rev2"))
        rev3 = _load_frontier_module(self.sb.clone("rev3"))

        # (1) Live producer consolidation still refuses independent take-review.
        with mock.patch.object(rev1, "read_pr", return_value=pr1):
            with self.assertRaises(SystemExit) as cm:
                rev1.take_review("idea-one", 70, head1, "reviewer-1", 1)
        self.assertIn("consolidation is still held", str(cm.exception))

        # Producer releases consolidation hold.
        self.assertEqual(
            prod.main(["frontier", "release", "idea-one", "--session", prod_session]), 0
        )

        # (2) Producer-instance reuse refuses even with a different --by name.
        with mock.patch.object(prod, "read_pr", return_value=pr1):
            with self.assertRaises(SystemExit) as cm:
                prod.take_review("idea-one", 70, head1, "different-kind", 1)
        self.assertIn("producer's instance", str(cm.exception))

        # (3) Released producer consolidation can be acquired by an independent instance.
        with mock.patch.object(rev1, "read_pr", return_value=pr1):
            rev1.take_review("idea-one", 70, head1, "reviewer-1", 1)
        lease1 = rev1.holds()["idea-one"][1]
        self.assertEqual(
            (lease1["phase"], lease1["purpose"], lease1["pr"], lease1["pr_head"]),
            ("integration", "consolidation", 70, head1),
        )
        self.assertEqual(lease1["producer_instance"], prod_instance)

        # (4) Unyielded live integration still refuses another reviewer.
        with mock.patch.object(rev2, "read_pr", return_value=pr1):
            with self.assertRaises(SystemExit) as cm:
                rev2.take_review("idea-one", 70, head1, "reviewer-2", 1)
        self.assertIn("already has an integration holder", str(cm.exception))

        # (5) Yielding parks the consolidation integration; producer instance still refuses.
        rev1.yield_review("idea-one", lease1["session"])
        parked1 = rev1.holds()["idea-one"][1]
        self.assertEqual(
            (parked1["phase"], parked1["purpose"], parked1["pr"], parked1["pr_head"]),
            ("parked", "consolidation", 70, head1),
        )
        with mock.patch.object(prod, "read_pr", return_value=pr1):
            with self.assertRaises(SystemExit) as cm:
                prod.take_review("idea-one", 70, head1, "different-kind", 1)
        self.assertIn("producer's instance", str(cm.exception))

        # (6) Parked consolidation is reacquirable at exact current head by independent instance.
        with mock.patch.object(rev2, "read_pr", return_value=pr1):
            rev2.take_review("idea-one", 70, head1, "reviewer-2", 1)
        lease2 = rev2.holds()["idea-one"][1]
        self.assertEqual(
            (lease2["phase"], lease2["purpose"], lease2["holder"], lease2["pr_head"]),
            ("integration", "consolidation", "reviewer-2", head1),
        )
        self.assertEqual(lease2["producer_instance"], prod_instance)

        # (7) Appending a review record retains ancestry; yielding and reacquiring at new exact head works.
        rev2_repo = rev2.REPO
        _git(rev2_repo, "fetch", "origin", "refs/pull/70/head")
        _git(rev2_repo, "switch", "-c", "review-70", "FETCH_HEAD")
        review_delta = rev2_repo / "frontier" / "deltas" / "2026-12-02-idea-one-review.md"
        review_delta.write_text(
            "claim: idea-one\nby: reviewer-2\noutcome: done\nevidence: PR #70\n"
        )
        _git(rev2_repo, "add", str(review_delta))
        _git(rev2_repo, "commit", "-m", "record independent review receipt")
        _git(rev2_repo, "push", "origin", "HEAD:refs/pull/70/head")
        head2 = _git(rev2_repo, "rev-parse", "HEAD")
        pr2 = self._pr(70, head2)
        rev2.yield_review("idea-one", lease2["session"])

        # Stale head (head1 when PR is at head2) still refuses.
        with mock.patch.object(rev3, "read_pr", return_value=pr2):
            with self.assertRaises(SystemExit) as cm:
                rev3.take_review("idea-one", 70, head1, "reviewer-3", 1)
        self.assertIn("not the expected open claim/head", str(cm.exception))

        # Reacquiring at the appended exact head succeeds and preserves base + producer_instance.
        with mock.patch.object(rev3, "read_pr", return_value=pr2):
            rev3.take_review("idea-one", 70, head2, "reviewer-3", 1)
        lease3 = rev3.holds()["idea-one"][1]
        self.assertEqual(
            (lease3["phase"], lease3["purpose"], lease3["pr"], lease3["pr_head"]),
            ("integration", "consolidation", 70, head2),
        )
        self.assertEqual((lease3["base"], lease3["producer_instance"]), (prod_base, prod_instance))

        # (8) Verify accepts the reacquired exact-head consolidation while preserving idea status.
        with mock.patch.object(rev3, "read_pr", return_value=pr2):
            self.assertEqual(
                rev3.main(["frontier", "verify", "idea-one", "--session", lease3["session"]]), 0
            )
        self.assertEqual(rev3._trunk_item("idea-one")["status"], "idea")

        # (9) Merging PR #70 preserving idea status and running finish-review releases cleanly.
        _git(self.sb.seed, "fetch", "origin", "refs/pull/70/head")
        _git(self.sb.seed, "merge", "--no-ff", "-m", "merge PR #70", "FETCH_HEAD")
        _git(self.sb.seed, "push", "origin", "master")
        merge_sha = _git(self.sb.seed, "rev-parse", "HEAD")
        merged_pr2 = {**pr2, "state": "closed", "merged": True, "merge_commit_sha": merge_sha}
        with mock.patch.object(rev3, "read_pr", return_value=merged_pr2):
            rev3.finish_review("idea-one", 70, head2)
        final_lease = rev3.holds()["idea-one"][1]
        self.assertTrue(final_lease["released"])
        self.assertEqual(final_lease["terminal"], merge_sha)
        self.assertEqual(rev3._trunk_item("idea-one")["status"], "idea")

    def test_parked_consolidation_refusal_guards_and_expired_integration(self) -> None:
        """Stop test: wrong PR, non-admission diff, unknown/diverged lineage, quiet refuse; expired integration reacquires."""
        prod_repo = self.sb.clone("prod-g")
        prod = _load_frontier_module(prod_repo)
        prod.claim("idea-one", "producer", 1, consolidate=True)
        prod_lease = prod.holds()["idea-one"][1]
        head1 = self._seed_consolidation_pr(prod_repo, number=72)
        pr1 = self._pr(72, head1)
        self.assertEqual(
            prod.main(["frontier", "release", "idea-one", "--session", prod_lease["session"]]), 0
        )

        rev1 = _load_frontier_module(self.sb.clone("rev-g1"))
        rev2 = _load_frontier_module(self.sb.clone("rev-g2"))
        with mock.patch.object(rev1, "read_pr", return_value=pr1):
            rev1.take_review("idea-one", 72, head1, "reviewer-1", 1)
        lease1 = rev1.holds()["idea-one"][1]
        rev1.yield_review("idea-one", lease1["session"])

        # (a) Wrong PR refuses against parked consolidation.
        other_repo = self.sb.clone("other-pr")
        other_head = self._seed_consolidation_pr(other_repo, number=73)
        pr_wrong = self._pr(73, other_head)
        with mock.patch.object(rev2, "read_pr", return_value=pr_wrong):
            with self.assertRaises(SystemExit) as cm:
                rev2.take_review("idea-one", 73, other_head, "reviewer-2", 1)
        self.assertIn("reserved for a different PR", str(cm.exception))

        # (b) Non-admission-shaped implementation diff refuses even when parked.
        impl_repo = self.sb.clone("impl-72")
        _git(impl_repo, "fetch", "origin", "refs/pull/72/head")
        _git(impl_repo, "switch", "-c", "impl-72", "FETCH_HEAD")
        code = impl_repo / "src" / "extra.rs"
        code.parent.mkdir(parents=True, exist_ok=True)
        code.write_text("// implementation edit\n")
        _git(impl_repo, "add", str(code))
        _git(impl_repo, "commit", "-m", "touch implementation file")
        _git(impl_repo, "push", "origin", "HEAD:refs/pull/74/head")
        impl_head = _git(impl_repo, "rev-parse", "HEAD")
        pr_impl = self._pr(74, impl_head)
        with mock.patch.object(rev2, "read_pr", return_value=pr_impl):
            with self.assertRaises(SystemExit) as cm:
                rev2.take_review("idea-one", 74, impl_head, "reviewer-2", 1)
        self.assertIn("implements an unadmitted claim", str(cm.exception))

        # (c) Diverged/non-descending head and missing base (unknown lineage) both refuse.
        orphan_repo = self.sb.clone("orphan-72")
        _git(orphan_repo, "checkout", "--orphan", "unrelated-72")
        _git(orphan_repo, "rm", "-rf", ".")
        card = orphan_repo / "frontier" / "claims" / "idea-one.toml"
        card.parent.mkdir(parents=True, exist_ok=True)
        card.write_text((self.sb.seed / "frontier" / "claims" / "idea-one.toml").read_text())
        _git(orphan_repo, "add", str(card))
        _git(orphan_repo, "commit", "-m", "unrelated history")
        _git(orphan_repo, "push", "origin", "HEAD:refs/pull/72/head", "--force")
        orphan_head = _git(orphan_repo, "rev-parse", "HEAD")
        with mock.patch.object(rev2, "read_pr", return_value=self._pr(72, orphan_head)):
            with self.assertRaises(SystemExit) as cm:
                rev2.take_review("idea-one", 72, orphan_head, "reviewer-2", 1)
        self.assertIn("cannot read PR #72's exact diff", str(cm.exception))
        # Restore PR #72 head to head1, then erase base on lease to verify unknown lineage refuses.
        _git(prod_repo, "push", "origin", f"{head1}:refs/pull/72/head", "--force")
        sha, parked = rev2.holds()["idea-one"]
        diverged = {**parked, "base": orphan_head}
        self.assertTrue(rev2.write_lease("idea-one", diverged, sha, sha)[0])
        with mock.patch.object(rev2, "read_pr", return_value=pr1):
            with self.assertRaises(SystemExit) as cm:
                rev2.take_review("idea-one", 72, head1, "reviewer-2", 1)
        self.assertIn("does not descend", str(cm.exception))
        sha, _ = rev2.holds()["idea-one"]
        no_base = {k: v for k, v in parked.items() if k != "base"}
        self.assertTrue(rev2.write_lease("idea-one", no_base, sha, sha)[0])
        with mock.patch.object(rev2, "read_pr", return_value=pr1):
            with self.assertRaises(SystemExit) as cm:
                rev2.take_review("idea-one", 72, head1, "reviewer-2", 1)
        self.assertIn("does not descend", str(cm.exception))
        # Restore parked lease with valid base.
        sha2, _ = rev2.holds()["idea-one"]
        self.assertTrue(rev2.write_lease("idea-one", parked, sha2, sha2)[0])

        # (d) Quiet refuses reacquisition of parked consolidation.
        with (
            mock.patch.object(rev2, "rest_state", return_value=("quiet", None, "swarm is quiet")),
            mock.patch.object(rev2, "read_pr", return_value=pr1),
        ):
            with self.assertRaises(SystemExit) as cm:
                rev2.take_review("idea-one", 72, head1, "reviewer-2", 1)
        self.assertIn("not transferred", str(cm.exception))

        # (e) Expired active integration lease of consolidation (phase="integration", expires <= now) reacquires.
        sha3, cur = rev2.holds()["idea-one"]
        expired_int = {
            **cur,
            "phase": "integration",
            "expires": (dt.datetime.now(dt.timezone.utc) - dt.timedelta(minutes=5)).isoformat(),
        }
        self.assertTrue(rev2.write_lease("idea-one", expired_int, sha3, sha3)[0])
        with mock.patch.object(rev2, "read_pr", return_value=pr1):
            rev2.take_review("idea-one", 72, head1, "reviewer-2", 1)
        after = rev2.holds()["idea-one"][1]
        self.assertEqual(
            (after["phase"], after["purpose"], after["holder"], after["pr_head"]),
            ("integration", "consolidation", "reviewer-2", head1),
        )


def _programme_toml(cid: str, roots: list[str], shared: list[str], status: str = "open") -> str:
    """A research programme claim: a non-exclusive entry point owning no paths or mechanisms."""
    body = _claim_toml(cid, kind="build", zone="striated", status=status, priority=2)
    q = lambda xs: "[" + ", ".join(f'"{x}"' for x in xs) + "]"  # noqa: E731
    return body.replace(
        "owned_paths = []\n",
        f"programme = true\nowned_paths = []\ninvestigation_roots = {q(roots)}\n"
        f"shared_paths = {q(shared)}\n",
    )


SPC = "permutation-product-discovery"
DC = "decoder-composition"


class TestResearchInvestigations(unittest.TestCase):
    """Programmes are non-exclusive entry points; investigations own only real conflicts.

    Motivating case: four methods after selective partial contraction (#2257).
    """

    METHODS = {
        "spc-online-construction": "selective-contraction:online-construction",
        "spc-fused-construction": "selective-contraction:fused-construction",
        "spc-open-run-skip-fallback": "selective-contraction:open-run-skip-fallback",
        "spc-demand-driven": "selective-contraction:demand-driven-materialisation",
    }

    def setUp(self) -> None:
        self._td = tempfile.TemporaryDirectory(prefix="frontier-investigations-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))
        seed = self.sb.seed
        claims = seed / "frontier" / "claims"
        (claims / f"{SPC}.toml").write_text(
            _programme_toml(
                SPC, ["research/permutation-product-probes/"], ["frontier/atlas/products/README.md"]
            )
        )
        (claims / f"{DC}.toml").write_text(
            _programme_toml(DC, ["research/composition-probes/"], [])
        )
        (claims / "permutation-atlas-valuation.toml").write_text(
            _programme_toml(
                "permutation-atlas-valuation",
                ["research/permutation-valuation-probes/"],
                ["frontier/atlas/catalog.json"],
            )
        )
        (claims / "dormant-programme.toml").write_text(
            _programme_toml("dormant-programme", ["research/dormant/"], [], status="idea")
        )
        self._set_cap(seed, 8)
        _git(seed, "add", "frontier")
        _git(seed, "commit", "-m", "programme fixtures")
        _git(seed, "push", "origin", "master")

    def tearDown(self) -> None:
        self._td.cleanup()

    @staticmethod
    def _set_cap(repo: pathlib.Path, cap: int) -> None:
        cfg = repo / "frontier" / "config.toml"
        cfg.write_text(
            BASE_CONFIG.replace(
                "max_live_holds = 3", 'limits_file = "limits.toml"\nmax_live_holds = 0'
            )
        )
        (repo / "frontier" / "limits.toml").write_text(f"max_live_holds = {cap}\n")

    def _push_cap(self, cap: int) -> None:
        seed = self.sb.seed
        _git(seed, "pull", "-q", "origin", "master")
        self._set_cap(seed, cap)
        _git(seed, "commit", "-am", f"cap {cap}")
        _git(seed, "push", "origin", "master")

    def _investigate(self, repo, slug, mechanism, *extra, programme=SPC):
        args = [
            "claim",
            programme,
            "--by",
            repo.name,
            "--investigation",
            slug,
            "--question",
            f"Does {slug} remove paid visits?",
        ]
        for m in [mechanism] if isinstance(mechanism, str) else mechanism:
            args += ["--mechanism", m]
        return self.sb.run_frontier(repo, *args, *extra)

    def _live(self, repo):
        mod = _load_frontier_module(repo)
        return {k: v for k, (_, v) in mod.holds().items() if mod.live(v)}

    def test_four_methods_acquire_concurrently_in_independent_processes(self) -> None:
        """Four clones acquire four distinct investigations of one capability at the same time."""
        clones = [self.sb.clone(f"peer-{i}") for i in range(4)]
        barrier = threading.Barrier(4)

        def go(i):
            slug, mech = list(self.METHODS.items())[i]
            barrier.wait(timeout=20)
            extra = ("--across", DC) if slug == "spc-demand-driven" else ()
            return self._investigate(clones[i], slug, mech, *extra)

        with concurrent.futures.ThreadPoolExecutor(max_workers=4) as pool:
            results = list(pool.map(go, range(4)))
        for r in results:
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
            self.assertIn("acquired investigation", r.stdout)
        live = self._live(clones[0])
        ids = {f"{SPC}--{s}" for s in self.METHODS}
        self.assertEqual(set(live), ids)
        for slug, mech in self.METHODS.items():
            lease = live[f"{SPC}--{slug}"]
            self.assertEqual(lease["mechanisms"], [mech])
            self.assertIn(f"research/permutation-product-probes/{slug}/", lease["owned_paths"])
            self.assertTrue(lease["question"].startswith("Does "))
        demand = live[f"{SPC}--spc-demand-driven"]
        self.assertEqual(demand["programmes"], [SPC, DC])
        self.assertIn("research/composition-probes/spc-demand-driven/", demand["owned_paths"])
        # No programme was itself reserved, and the programme can still be entered.
        self.assertNotIn(SPC, live)
        fifth = self._investigate(clones[0], "algebraic-conjugacy", "conjugacy:interval-induction")
        self.assertEqual(fifth.returncode, 0, fifth.stdout + fifth.stderr)

    def test_admission_epoch_race_between_distinct_investigations_is_retried(self) -> None:
        """Losing only the shared epoch to a different investigation is not a conflict."""
        mods = [_load_frontier_module(self.sb.clone(f"racer-{i}")) for i in range(2)]
        barrier = threading.Barrier(2)

        def attempt(i):
            mod, original, first = mods[i], mods[i].write_lease, [True]

            def write(cid, lease, parent, expected, admission=None):
                if first[0]:
                    first[0] = False
                    barrier.wait(timeout=10)
                return original(cid, lease, parent, expected, admission)

            slug, mech = list(self.METHODS.items())[i]
            with mock.patch.object(mod, "write_lease", side_effect=write):
                mod.claim_investigation(
                    SPC, slug, f"agent-{i}", 1, mechanisms=[mech], question="distinct method"
                )
            return True

        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            self.assertEqual(list(pool.map(attempt, range(2))), [True, True])
        self.assertEqual(len(self._live(self.sb.clone("reader"))), 2)

    def test_genuine_conflicts_are_refused_and_freed_by_release(self) -> None:
        a, b = self.sb.clone("holder"), self.sb.clone("contender")
        first = self._investigate(
            a,
            "spc-online-construction",
            "selective-contraction:online-construction",
            "--path",
            "research/permutation-product-probes/selective-partial-contraction/",
        )
        self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
        session = _extract_session(first.stdout)
        cases = {
            "same mechanism": self._investigate(
                b, "online-again", "selective-contraction:online-construction"
            ),
            "same investigation": self._investigate(b, "spc-online-construction", "other:mech"),
            "same implementation path": self._investigate(
                b,
                "extends-crate",
                "selective-contraction:fused-construction",
                "--path",
                "research/permutation-product-probes/selective-partial-contraction/src/lib.rs",
            ),
        }
        for name, r in cases.items():
            self.assertNotEqual(r.returncode, 0, name)
            self.assertIn("refused", r.stderr, name)
        # The same capability by a different method coexists.
        ok = self._investigate(
            b, "spc-fused-construction", "selective-contraction:fused-construction"
        )
        self.assertEqual(ok.returncode, 0, ok.stdout + ok.stderr)
        verify = self.sb.run_frontier(
            a, "verify", f"{SPC}--spc-online-construction", "--session", session
        )
        self.assertEqual(verify.returncode, 0, verify.stdout + verify.stderr)
        rel = self.sb.run_frontier(
            a, "release", f"{SPC}--spc-online-construction", "--session", session
        )
        self.assertEqual(rel.returncode, 0, rel.stdout + rel.stderr)
        again = self._investigate(b, "online-again", "selective-contraction:online-construction")
        self.assertEqual(again.returncode, 0, again.stdout + again.stderr)

    def test_scope_guards_keep_programmes_entry_points_not_reservations(self) -> None:
        a, b = self.sb.clone("scoper"), self.sb.clone("other")
        bare = self.sb.run_frontier(a, "claim", SPC, "--by", "scoper")
        self.assertNotEqual(bare.returncode, 0)
        self.assertIn("non-exclusive entry point", bare.stderr)
        refused = {
            "programme as mechanism": self._investigate(a, "rename", SPC),
            "whole root": self._investigate(
                a, "root", "m:root", "--path", "research/permutation-product-probes/"
            ),
            "ancestor": self._investigate(a, "anc", "m:anc", "--path", "research/"),
            "production path": self._investigate(a, "prod", "m:prod", "--path", "src/bwt.rs"),
            "escape": self._investigate(
                a, "esc", "m:esc", "--path", "research/permutation-product-probes/../../src/"
            ),
            "other programme's surface": self._investigate(
                a, "cat", "m:cat", "--path", "frontier/atlas/catalog.json"
            ),
            "not a programme": self._investigate(a, "x", "m:x", programme="c1"),
            "unadmitted programme": self._investigate(a, "x", "m:x", programme="dormant-programme"),
            "bad slug": self._investigate(a, "Bad--slug", "m:x"),
        }
        for name, r in refused.items():
            self.assertNotEqual(r.returncode, 0, name)
        noq = self.sb.run_frontier(
            a, "claim", SPC, "--by", "s", "--investigation", "q", "--mechanism", "m:q"
        )
        self.assertIn("--question", noq.stderr)
        nomech = self.sb.run_frontier(
            a, "claim", SPC, "--by", "s", "--investigation", "q", "--question", "q?"
        )
        self.assertIn("--mechanism", nomech.stderr)
        stray = self.sb.run_frontier(a, "claim", "c1", "--by", "s", "--mechanism", "m")
        self.assertIn("need --investigation", stray.stderr)
        self.assertEqual(self._live(a), {})
        # A canonical shared surface is exclusive: only one investigation may declare it.
        cat1 = self._investigate(
            a,
            "import-hybrid",
            "catalogue:import-hybrid",
            "--path",
            "frontier/atlas/catalog.json",
            programme="permutation-atlas-valuation",
        )
        self.assertEqual(cat1.returncode, 0, cat1.stdout + cat1.stderr)
        cat2 = self._investigate(
            b,
            "import-other",
            "catalogue:import-other",
            "--path",
            "frontier/atlas/catalog.json",
            programme="permutation-atlas-valuation",
        )
        self.assertNotEqual(cat2.returncode, 0)
        self.assertIn("frontier/atlas/catalog.json", cat2.stderr)
        # An ordinary claim sharing an investigation's mechanism or path conflicts too.
        seed = self.sb.seed
        _git(seed, "pull", "-q", "origin", "master")
        (seed / "frontier/claims/prod-adopt.toml").write_text(
            _claim_toml("prod-adopt", zone="striated", owned_paths=["frontier/atlas/catalog.json"])
        )
        _git(seed, "add", "frontier")
        _git(seed, "commit", "-m", "ordinary claim")
        _git(seed, "push", "origin", "master")
        _git(b, "pull", "-q", "origin", "master")
        prod = self.sb.run_frontier(b, "claim", "prod-adopt", "--by", "other")
        self.assertNotEqual(prod.returncode, 0)
        self.assertIn("refused", prod.stderr)

    def test_near_identical_question_is_listed_not_refused(self) -> None:
        """A second peer entering the same question under new names acquires, and is shown it.

        Replays incident 2026-12-06T175500Z-5d70b8 (two slugs, two mechanism ids, one question)
        across two programmes, as the #2616 ledger duplicates entered through two.
        """
        a, b = self.sb.clone("first"), self.sb.clone("second")
        q1 = (
            "Can a complete derived-column constructor from F-band wavefront batching plus "
            "single-letter factoring, charging pair updates, code assignment and spelling, "
            "beat v4d_endpoint_direct7 on held-out Wikidata blocks?"
        )
        q2 = (
            "Does a complete derived-column constructor built from F-band wavefront batching "
            "plus single-letter factoring, charging all pair updates, code assignment and "
            "spelling, beat v4d_endpoint_direct7 on the held-out Wikidata blocks?"
        )
        first = self.sb.run_frontier(
            a,
            "claim",
            SPC,
            "--by",
            "first",
            "--investigation",
            "derived-column-wavefront",
            "--mechanism",
            "derived-column-fband-wavefront",
            "--question",
            q1,
        )
        self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
        self.assertNotIn("similar live investigation", first.stdout)
        second = self.sb.run_frontier(
            b,
            "claim",
            DC,
            "--by",
            "second",
            "--investigation",
            "wavefront-factored-column",
            "--mechanism",
            "f-band-wavefront-column",
            "--question",
            q2,
        )
        self.assertEqual(second.returncode, 0, second.stdout + second.stderr)
        self.assertIn("similar live investigation", second.stdout)
        self.assertIn(f"{SPC}--derived-column-wavefront", second.stdout)
        self.assertIn(f"release {DC}--wavefront-factored-column --session", second.stdout)
        # A different question in the same programme lists nothing.
        third = self.sb.run_frontier(
            a,
            "claim",
            SPC,
            "--by",
            "third",
            "--investigation",
            "crc-folding",
            "--mechanism",
            "crc-pclmul-fold",
            "--question",
            "Does carry-less multiply folding of the block CRC hide behind RLE1 emission?",
        )
        self.assertEqual(third.returncode, 0, third.stdout + third.stderr)
        self.assertNotIn("similar live investigation", third.stdout)

    def test_question_overlaps_scoring(self) -> None:
        """Only live investigation leases with a similar question are listed."""
        mod = _load_frontier_module(self.sb.seed)
        held = {
            f"{SPC}--depth-one-storage-pricing": (
                None,
                {
                    "released": False,
                    "expires": "2999-01-01T00:00:00+00:00",
                    "mechanisms": ["depth-one-interval-tree-storage"],
                    "holder": "x",
                    "question": "Priced on held-out Wikidata blocks: do depth-one derived columns "
                    "plus the context interval tree, as a stored representation, beat "
                    "per-context routing tables in bytes?",
                },
            ),
            f"{SPC}--old-released": (
                None,
                {
                    "released": True,
                    "expires": "2999-01-01T00:00:00+00:00",
                    "mechanisms": ["depth-one-interval-tree-storage"],
                    "holder": "x",
                    "question": "Do depth-one derived columns plus the interval tree beat routing "
                    "tables in bytes?",
                },
            ),
            "plain-claim": (
                None,
                {
                    "released": False,
                    "expires": "2999-01-01T00:00:00+00:00",
                    "question": "depth-one interval tree routing tables",
                },
            ),
        }
        got = mod.question_overlaps(
            f"{DC}--depth-one-interval-tree-storage",
            ["depth-one-plus-interval-tree"],
            "On held-out Wikidata blocks, what do depth-one columns plus the interval tree cost "
            "as a stored representation (bytes) against per-context routing tables?",
            held,
        )
        self.assertEqual([k for _, k, _ in got], [f"{SPC}--depth-one-storage-pricing"])
        self.assertGreaterEqual(got[0][0], mod.OVERLAP_QUESTION_JACCARD)
        self.assertEqual(
            mod.question_overlaps(
                f"{DC}--crc", ["crc-fold"], "Does PCLMUL folding hide the CRC?", held
            ),
            [],
        )

    def test_existing_gates_still_bind_investigations(self) -> None:
        a = self.sb.clone("gated")
        # Terminal verdict: the same investigation is not reopened; a changed one may start.
        seed = self.sb.seed
        _git(seed, "pull", "-q", "origin", "master")
        with (seed / "frontier/dead-ends.tsv").open("a") as f:
            f.write(f"{SPC}--spc-single-byte-fallback\tSTOP\t2.2x slower\tdelta-x\n")
        _git(seed, "commit", "-am", "scoped failure")
        _git(seed, "push", "origin", "master")
        _git(a, "pull", "-q", "origin", "master")
        dead = self._investigate(a, "spc-single-byte-fallback", "selective-contraction:single-byte")
        self.assertNotEqual(dead.returncode, 0)
        self.assertIn("terminal verdict", dead.stderr)
        rescue = self._investigate(
            a, "spc-open-run-skip-fallback", "selective-contraction:open-run-skip-fallback"
        )
        self.assertEqual(rescue.returncode, 0, rescue.stdout + rescue.stderr)
        self.assertIn("scoped failures", rescue.stdout)
        session = _extract_session(rescue.stdout)
        # The live-hold budget, not a quota, bounds concurrency.
        self._push_cap(2)
        _git(a, "pull", "-q", "origin", "master")
        second = self._investigate(a, "spc-fused-construction", "selective-contraction:fused")
        self.assertEqual(second.returncode, 0, second.stdout + second.stderr)
        full = self._investigate(a, "spc-online-construction", "selective-contraction:online")
        self.assertNotEqual(full.returncode, 0)
        self.assertIn("live-hold budget is full", full.stderr)
        # Drain refuses new investigations.
        self._push_cap(0)
        drain = self._investigate(a, "spc-online-construction", "selective-contraction:online")
        self.assertNotEqual(drain.returncode, 0)
        self.assertIn("DRAIN", drain.stderr)
        # An open flag on the programme refuses entry and fails an existing investigation's verify.
        self._push_cap(8)
        _git(seed, "pull", "-q", "origin", "master")
        (seed / "frontier/flags/2026-12-02-programme.md").write_text(
            SAMPLE_FLAG.replace("flags: flagged-init", f"flags: {SPC}")
        )
        _git(seed, "add", "frontier")
        _git(seed, "commit", "-m", "flag programme")
        _git(seed, "push", "origin", "master")
        flagged = self._investigate(a, "spc-online-construction", "selective-contraction:online")
        self.assertNotEqual(flagged.returncode, 0)
        self.assertIn("open flag", flagged.stderr)
        verify = self.sb.run_frontier(
            a, "verify", f"{SPC}--spc-open-run-skip-fallback", "--session", session
        )
        self.assertNotEqual(verify.returncode, 0)
        self.assertIn("open flag", verify.stderr)

    def test_check_brief_and_lineage_know_programmes(self) -> None:
        a = self.sb.clone("reader")
        mod = _load_frontier_module(a)
        r = self._investigate(a, "spc-online-construction", "selective-contraction:online")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        brief = self.sb.run_frontier(a, "brief")
        self.assertEqual(brief.returncode, 0, brief.stderr)
        section = brief.stdout.split("## Research conditions", 1)[1]
        self.assertIn(f"{SPC}--spc-online-construction", section)
        self.assertIn("selective-contraction:online", section)
        self.assertIn("Expand questions, checkpoint refs and dependencies", section)
        expanded = self.sb.run_frontier(a, "brief", "--full")
        self.assertEqual(expanded.returncode, 0, expanded.stderr)
        expanded_section = expanded.stdout.split("## Research conditions", 1)[1]
        self.assertIn("selective-contraction:online", expanded_section)
        self.assertNotIn("Expand questions, checkpoint refs and dependencies", expanded_section)
        takeable = brief.stdout.split("## What you can take", 1)[1].split("##", 1)[0]
        self.assertNotIn(SPC, takeable)
        # check: a programme cannot reserve a domain, and '--' is reserved for investigations.
        bad = mod.tomllib.loads(_programme_toml("p", ["research/p/"], []))
        self.assertEqual(mod._claim_field_errors(bad), [])
        bad["owned_paths"] = ["research/"]
        self.assertTrue(any("reserves no owned_paths" in e for e in mod._claim_field_errors(bad)))
        self.assertTrue(any("'--'" in e for e in mod._claim_field_errors({"id": "a--b"})))
        self.assertTrue(
            any(
                "investigation_roots" in e
                for e in mod._claim_field_errors(
                    {"id": "x", "investigation_roots": ["research/p/"]}
                )
            )
        )
        self.assertEqual(self.sb.run_frontier(a, "check").returncode, 0)
        # A PR for an investigation carries its programme's lineage; an unknown one does not.
        event = a / "event.json"
        base = _git(a, "rev-parse", "HEAD~1")
        pr = {"number": 7, "base": {"sha": base}, "body": f"Claim: {SPC}--spc-online-construction"}
        event.write_text(json.dumps({"pull_request": pr}))
        items = mod.load("claims")
        self.assertIsNone(mod.check_pr_lineage(event, items))
        pr["body"] = "Claim: not-a-programme--x"
        event.write_text(json.dumps({"pull_request": pr}))
        self.assertIn("no claim", mod.check_pr_lineage(event, items))

    # Independent review of PR #2263: damaged state and card admissibility fail closed.

    def _raw_lease(self, repo, slug, **fields):
        base = {
            "id": f"{SPC}--{slug}",
            "holder": "ghost",
            "session": "abc",
            "expires": "2999-01-01T00:00:00+00:00",
            "released": False,
        }
        base.update(fields)
        mod = _load_frontier_module(repo)
        body = "".join(f"{k} = {mod._toml_value(v)}\n" for k, v in base.items())
        _push_raw_hold(repo, f"{SPC}--{slug}", {"lease.toml": body.encode()})

    def test_malformed_investigation_lease_keeps_its_declared_scope(self) -> None:
        a = self.sb.clone("damage")
        extra = "research/permutation-product-probes/old-probe/"
        self._raw_lease(
            a,
            "x",
            expires="garbage",
            mechanisms=["sc:online"],
            programmes=[SPC, DC],
            owned_paths=[f"research/permutation-product-probes/x/", extra],
        )
        same_mech = self._investigate(a, "y", "sc:online")
        self.assertNotEqual(same_mech.returncode, 0, same_mech.stdout)
        same_path = self._investigate(a, "z", "other:mech", "--path", extra)
        self.assertNotEqual(same_path.returncode, 0, same_path.stdout)
        across = self._investigate(a, "x", "other:two", programme=DC)
        self.assertNotEqual(across.returncode, 0, across.stdout)  # its --across directory
        distinct = self._investigate(a, "w", "other:three")
        self.assertEqual(distinct.returncode, 0, distinct.stdout + distinct.stderr)

    def test_malformed_investigation_lease_with_unknown_scope_blocks_its_programme(self) -> None:
        a = self.sb.clone("damage2")
        self._raw_lease(a, "x", mechanisms="sc:online")
        r = self._investigate(a, "fresh", "fresh:mech")
        self.assertNotEqual(r.returncode, 0, r.stdout)
        other = self._investigate(a, "fresh", "fresh:mech", programme=DC)
        self.assertEqual(other.returncode, 0, other.stdout + other.stderr)

    def test_bad_programmes_or_question_marks_lease_malformed_not_crash(self) -> None:
        a = self.sb.clone("damage3")
        self._raw_lease(a, "x", programmes=5, mechanisms=["m:x"], owned_paths=[])
        self._raw_lease(a, "q", question=7, programmes=[SPC], mechanisms=["m:q"], owned_paths=[])
        mod = _load_frontier_module(a)
        held = mod.holds()
        self.assertIn("_malformed", held[f"{SPC}--x"][1])
        self.assertIn("_malformed", held[f"{SPC}--q"][1])
        brief = self.sb.run_frontier(a, "brief")
        self.assertEqual(brief.returncode, 0, brief.stderr)

    def test_programme_cards_cannot_root_at_production_or_top_level(self) -> None:
        a = self.sb.clone("cards")
        mod = _load_frontier_module(a)
        for roots, shared in (
            (["/"], []),
            (["./"], []),
            (["research/../src/"], []),
            (["src/"], []),
            (["research/"], []),
            ([""], []),
            (["research//x/"], []),
            (["research/ok/"], ["src/lib.rs"]),
            (["research/ok/"], ["frontier/"]),
        ):
            card = mod.tomllib.loads(_programme_toml("evil", roots, shared))
            self.assertTrue(mod._claim_field_errors(card), (roots, shared))
        seed = self.sb.seed
        _git(seed, "pull", "-q", "origin", "master")
        (seed / "frontier/claims/evil.toml").write_text(_programme_toml("evil", ["/"], []))
        _git(seed, "add", "frontier")
        _git(seed, "commit", "-m", "inadmissible programme")
        _git(seed, "push", "origin", "master")
        _git(a, "pull", "-q", "origin", "master")
        self.assertNotEqual(self.sb.run_frontier(a, "check").returncode, 0)
        r = self._investigate(a, "x", "m1", "--path", "src/lib.rs", programme="evil")
        self.assertNotEqual(r.returncode, 0, r.stdout)
        self.assertIn("not admissible", r.stderr)

    def test_terminal_mechanism_is_not_reopened_under_a_new_slug(self) -> None:
        a = self.sb.clone("terminal")
        first = self._investigate(a, "spc-single-byte", "selective-contraction:single-byte")
        self.assertEqual(first.returncode, 0, first.stdout + first.stderr)
        rel = self.sb.run_frontier(
            a, "release", f"{SPC}--spc-single-byte", "--session", _extract_session(first.stdout)
        )
        self.assertEqual(rel.returncode, 0, rel.stderr)
        seed = self.sb.seed
        _git(seed, "pull", "-q", "origin", "master")
        with (seed / "frontier/dead-ends.tsv").open("a") as f:
            f.write(f"{SPC}--spc-single-byte\tSTOP\t2.2x slower\tdelta-x\n")
        _git(seed, "commit", "-am", "scoped failure")
        _git(seed, "push", "origin", "master")
        # The participant's working tree is stale; origin/master decides.
        renamed = self._investigate(a, "spc-single-byte-2", "selective-contraction:single-byte")
        self.assertNotEqual(renamed.returncode, 0, renamed.stdout)
        self.assertIn("terminal verdict", renamed.stderr)
        rescue = self._investigate(a, "spc-run-skip", "selective-contraction:run-skip")
        self.assertEqual(rescue.returncode, 0, rescue.stdout + rescue.stderr)

    def test_receipt_files_are_declarable_but_not_whole_receipt_directories(self) -> None:
        seed = self.sb.seed
        _git(seed, "pull", "-q", "origin", "master")
        (seed / "frontier/claims" / f"{SPC}.toml").write_text(
            _programme_toml(
                SPC,
                ["research/permutation-product-probes/"],
                ["frontier/atlas/products/README.md", "frontier/atlas/products/"],
            )
        )
        _git(seed, "commit", "-am", "receipt directory")
        _git(seed, "push", "origin", "master")
        a = self.sb.clone("receipts")
        receipt = "frontier/atlas/products/2026-12-02-spc-online.md"
        ok = self._investigate(a, "spc-online", "sc:online", "--path", receipt)
        self.assertEqual(ok.returncode, 0, ok.stdout + ok.stderr)
        dup = self._investigate(a, "spc-fused", "sc:fused", "--path", receipt)
        self.assertNotEqual(dup.returncode, 0, dup.stdout)
        whole = self._investigate(a, "spc-lazy", "sc:lazy", "--path", "frontier/atlas/products/")
        self.assertNotEqual(whole.returncode, 0, whole.stdout)


CONDITIONS_SRC = REPO_ROOT / "frontier" / "tools" / "research_conditions.py"
EXPLORE = "explore"
FLAT_CATALOG = {
    "schema": 1,
    "targets": [
        {
            "id": "flat-c32",
            "title": "flat span return map",
            "contract": "fixture",
            "related_family": "kgram",
            "scope_note": "",
            "prices": [],
            "records": [],
            "historical": {
                "consumer_ms": 21.1,
                "control_consumer_ms": 94.5,
                "offline_build_ms": 1968.9,
                "representation_kib_per_block": 310.0,
                "context": "fixture cell",
                "source": {
                    "commit": "a" * 40,
                    "path": "frontier/atlas/products/2026-12-01-flat.md",
                },
            },
            "levers": [
                {
                    "id": "inline-dfs",
                    "state": "untried",
                    "note": "trie nodes dominate construction",
                    "source": {
                        "commit": "b" * 40,
                        "path": "frontier/atlas/constructors/2026-12-01-c.md",
                    },
                }
            ],
        }
    ],
    "families": [
        {
            "id": "old-contraction",
            "note": "STOP for the tested row-chase constructor; non-row-chase levers need new evidence",
            "source": {"commit": "c" * 40, "path": "frontier/deltas/2026-11-27-contraction.md"},
        },
        {
            "id": "band-composition",
            "note": "PROVED EXACT labelled band composition operation",
            "source": {
                "commit": "d" * 40,
                "path": "frontier/atlas/products/2026-12-01-composition.md",
            },
        },
    ],
}


QUEUE = "bench/workstation-queue.txt"
CF_INV = f"{DC}--cf-port"
CF_RECIPE = "bench-cf-pshl-i9"
REVIEWER = "0f1e2d3c4b5a6978"  # an independent reviewer's checkout instance


class TestCompletionAdmission(unittest.TestCase):
    """Claim admission-completion-deadlock: saturation suppresses new work, not completion.

    Frozen before the implementation (13 December 2026). The fixture reproduces 83b11671 in
    miniature: the decoder-composition programme is open, the investigation that produced a
    reviewed recipe released its lease after its PR merged at the reviewed head, and the run
    card registered for it is an `idea` while open claims equal `max_open_claims`.
    """

    def setUp(self) -> None:
        self._td = tempfile.TemporaryDirectory(prefix="frontier-completion-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))
        seed = self.sb.seed
        self.pin = _git(seed, "rev-parse", "HEAD")
        claims = seed / "frontier" / "claims"
        (claims / f"{DC}.toml").write_text(
            _programme_toml(DC, ["research/composition-probes/"], [])
        )
        (claims / "cf-queue.toml").write_text(
            self._run_card(
                "cf-queue", f"One atomic {CF_RECIPE} at {self.pin} for {CF_INV}."
            ).replace(
                'why = "Test why"',
                'why = "Composes with decoder-composition--other-investigation."',
            )
        )
        (claims / "unrelated-idea.toml").write_text(_claim_toml("unrelated-idea", status="idea"))
        mod = _load_frontier_module(seed)
        open_now = sum(
            1
            for p in claims.glob("*.toml")
            if mod.tomllib.loads(p.read_text()).get("status") == "open"
        )
        cfg = seed / "frontier" / "config.toml"
        cfg.write_text(
            BASE_CONFIG.replace("max_live_holds = 3", "max_live_holds = 8").replace(
                "max_open_claims = 12", f"max_open_claims = {open_now}"
            )
        )
        self.open_now = open_now
        _git(seed, "add", "frontier")
        _git(seed, "commit", "-m", "completion fixtures: saturated")
        _git(seed, "push", "origin", "master")
        self.pr = {
            "number": 3207,
            "head": {"sha": self.pin, "ref": "research/cf", "repo": {"full_name": "o/r"}},
            "base": {"ref": "master"},
            "draft": False,
            "state": "closed",
            "merged": True,
        }
        self.reviews = [
            {
                "id": 6320620950,
                "commit_id": self.pin,
                "state": "COMMENTED",
                "body": f"Verdict: FIT TO QUEUE\nReviewer instance: {REVIEWER}",
            }
        ]

    def tearDown(self) -> None:
        self._td.cleanup()

    def _run_card(self, cid, question, status="idea"):
        body = _claim_toml(
            cid,
            kind="run",
            zone="striated",
            status=status,
            owned_paths=[QUEUE],
            mechanisms=["workstation-queue"],
        )
        return body.replace(f'question = "Test question for {cid}"', f'question = "{question}"')

    def _evidence(self, pr=None, reviews=None):
        return mock.patch.object(
            self.mod,
            "fetch_review_evidence",
            return_value=("o/r", pr or self.pr, self.reviews if reviews is None else reviews, None),
        )

    def _resume(self, repo, *, recipe=CF_RECIPE, pin=None, review=6320620950, slug="cf-port"):
        self.mod = _load_frontier_module(repo)
        with self._evidence():
            self.mod.claim_investigation(
                DC,
                slug,
                repo.name,
                8,
                mechanisms=["compact-flat:production-port"],
                question="Carry the reviewed compact flat run to its queue row",
                queue_row=(recipe, pin or self.pin, 3207, review),
            )
        return {k: v for k, (_, v) in self.mod.holds().items() if self.mod.live(v)}

    def _refused(self, repo, words, **kw):
        with contextlib.redirect_stdout(io.StringIO()), self.assertRaises(SystemExit) as cm:
            self._resume(repo, **kw)
        self.assertIn(words, str(cm.exception))

    def _produce_and_release(self):
        producer = self.sb.clone("producer")
        r = self.sb.run_frontier(
            producer,
            "claim",
            DC,
            "--by",
            "producer",
            "--investigation",
            "cf-port",
            "--mechanism",
            "compact-flat:production-port",
            "--question",
            "Port the compact flat half",
        )
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        rel = self.sb.run_frontier(
            producer, "release", CF_INV, "--session", _extract_session(r.stdout)
        )
        self.assertEqual(rel.returncode, 0, rel.stdout + rel.stderr)

    def _open_count(self, repo):
        _git(repo, "pull", "-q", "origin", "master")
        mod = _load_frontier_module(repo)
        return sum(1 for c in mod.load("claims") if c.get("status") == "open")

    def test_resumed_continuation_completes_without_admission(self) -> None:
        """(2) An independent participant re-acquires the released investigation with its row."""
        self._produce_and_release()
        peer = self.sb.clone("resumer")
        mod = _load_frontier_module(peer)
        cfg = mod.tomllib.loads((peer / "frontier/config.toml").read_text())
        self.assertEqual(self._open_count(peer), cfg["max_open_claims"])  # saturated
        # The projection lists the completion as eligible, not as blocked admission.
        claims = mod.load("claims")
        found = mod.queue_completions(claims, mod.holds(), [], set())
        self.assertEqual(
            [(c["id"], inv, r, st) for c, inv, r, st, _ in found],
            [("cf-queue", CF_INV, CF_RECIPE, "eligible")],
        )
        self.assertIn(f"--queue-row {CF_RECIPE}", found[0][4])
        live = self._resume(peer)
        lease = live[CF_INV]
        self.assertIn(self.mod.queue_key(CF_RECIPE), lease["owned_paths"])
        self.assertNotIn(QUEUE, lease["owned_paths"])
        self.assertEqual(
            (
                lease["queue_row"],
                lease["queue_pin"],
                lease["queue_pr"],
                lease["queue_review"],
                lease["queue_registration"],
            ),
            (CF_RECIPE, self.pin, 3207, 6320620950, "frontier/claims/cf-queue.toml"),
        )
        expires = dt.datetime.fromisoformat(lease["expires"])
        self.assertLessEqual(
            expires - dt.datetime.now(dt.timezone.utc),
            dt.timedelta(hours=self.mod.QUEUE_ROW_MAX_HOURS, minutes=1),
        )
        # No claim opened; the open count is unchanged and the cap untouched.
        self.assertEqual(self._open_count(peer), self.open_now)
        session = lease["session"]
        verify = self.sb.run_frontier(peer, "verify", CF_INV, "--session", session)
        self.assertEqual(verify.returncode, 0, verify.stdout + verify.stderr)
        # The projection now shows it in progress with the grant.
        found = self.mod.queue_completions(self.mod.load("claims"), self.mod.holds(), [], set())
        self.assertEqual(found[0][3], "held")
        self.assertIn("queue row granted", found[0][4])
        # A new obligation stays bounded exactly as before: blocked at the cap.
        pr_mod = importlib.util.module_from_spec(
            importlib.util.spec_from_file_location(
                "pr_relief_completion", FRONTIER_SRC.parent / "pressure_relief.py"
            )
        )
        pr_mod.__spec__.loader.exec_module(pr_mod)
        a = pr_mod.admission_action(
            "unrelated-idea",
            claims={c["id"]: c for c in claims},
            all_holds=self.mod.holds(),
            live=self.mod.live,
            open_count=self.open_now,
            max_open=cfg["max_open_claims"],
        )
        self.assertEqual(a.state, "blocked")

    def test_uninterrupted_live_lease_takes_its_row_by_renewal(self) -> None:
        """(1) A live investigation lease takes its one row through `renew --queue-row`."""
        holder = self.sb.clone("holder")
        r = self.sb.run_frontier(
            holder,
            "claim",
            DC,
            "--by",
            "holder",
            "--investigation",
            "cf-port",
            "--mechanism",
            "compact-flat:production-port",
            "--question",
            "Port and run the compact flat half",
        )
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        session = _extract_session(r.stdout)
        self.mod = _load_frontier_module(holder)
        found = self.mod.queue_completions(self.mod.load("claims"), self.mod.holds(), [], set())
        self.assertEqual(found[0][3], "held")
        self.assertIn(f"renew {CF_INV}", found[0][4])
        argv = [
            "frontier.py",
            "renew",
            CF_INV,
            "--session",
            session,
            "--queue-row",
            CF_RECIPE,
            "--pin",
            self.pin,
            "--pr",
            "3207",
            "--review",
            "6320620950",
        ]
        with (
            self._evidence(),
            mock.patch.dict(os.environ, {"FRONTIER_PRESENCE": "off"}),
            contextlib.redirect_stdout(io.StringIO()) as out,
        ):
            self.assertEqual(self.mod.main(argv), 0)
        self.assertIn("queue row granted", out.getvalue())
        lease = self.mod.holds()[CF_INV][1]
        self.assertIn(self.mod.queue_key(CF_RECIPE), lease["owned_paths"])
        self.assertNotIn(QUEUE, lease["owned_paths"])
        self.assertEqual(lease["queue_row"], CF_RECIPE)
        self.assertEqual(self._open_count(holder), self.open_now)
        # A foreign session cannot widen it.
        with self._evidence(), self.assertRaises(SystemExit) as cm:
            self.mod.main(argv[:4] + ["0123456789ab"] + argv[5:])
        self.assertIn("not held by session", str(cm.exception))
        # A later plain renewal keeps the queue grant time-bounded.
        with (
            mock.patch.dict(os.environ, {"FRONTIER_PRESENCE": "off"}),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            self.assertEqual(
                self.mod.main(
                    ["frontier.py", "renew", CF_INV, "--session", session, "--hours", "24"]
                ),
                0,
            )
        expires = dt.datetime.fromisoformat(self.mod.holds()[CF_INV][1]["expires"])
        self.assertLessEqual(
            expires - dt.datetime.now(dt.timezone.utc),
            dt.timedelta(hours=self.mod.QUEUE_ROW_MAX_HOURS, minutes=1),
        )

    def test_refusals(self) -> None:
        """(3) Every unrelated or unsafe route is still refused."""
        self._produce_and_release()
        peer = self.sb.clone("refused")
        self.mod = _load_frontier_module(peer)
        self._refused(peer, "not registered", recipe="bench-other-i9")
        self._refused(peer, "freezes", pin="b" * 40)
        self._refused(peer, "not a review at", review=1)
        with (
            self._evidence(
                reviews=self.reviews
                + [{"id": 9, "commit_id": self.pin, "state": "CHANGES_REQUESTED", "body": "no"}]
            ),
            self.assertRaises(SystemExit) as cm,
        ):
            self.mod.claim_investigation(
                DC,
                "cf-port",
                "x",
                8,
                mechanisms=["compact-flat:p"],
                question="q",
                queue_row=(CF_RECIPE, self.pin, 3207, 6320620950),
            )
        self.assertIn("requests changes", str(cm.exception))
        other = dict(self.pr, head={"sha": "c" * 40, "ref": "x", "repo": {"full_name": "o/r"}})
        with self._evidence(pr=other), self.assertRaises(SystemExit) as cm:
            self.mod.claim_investigation(
                DC,
                "cf-port",
                "x",
                8,
                mechanisms=["compact-flat:p"],
                question="q",
                queue_row=(CF_RECIPE, self.pin, 3207, 6320620950),
            )
        self.assertIn("head is not", str(cm.exception))
        # A different investigation named only in the card's rationale is not registered.
        self._refused(peer, "not registered", slug="other-investigation")
        # The queue file is never a declarable path.
        r = self.sb.run_frontier(
            peer,
            "claim",
            DC,
            "--by",
            "x",
            "--investigation",
            "sneaky",
            "--mechanism",
            "m:x",
            "--question",
            "q",
            "--path",
            QUEUE,
        )
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("--queue-row", r.stderr)
        # A second concurrent queue owner conflicts, both ways.
        runner = self.sb.clone("runner")
        held = self.sb.run_frontier(runner, "claim", "run-a", "--by", "runner")
        self.assertEqual(held.returncode, 0, held.stdout + held.stderr)
        self._refused(peer, "would share")
        self.assertEqual(
            self.sb.run_frontier(
                runner, "release", "run-a", "--session", _extract_session(held.stdout)
            ).returncode,
            0,
        )
        self._resume(peer)
        again = self.sb.run_frontier(runner, "claim", "run-a", "--by", "runner")
        self.assertNotEqual(again.returncode, 0)
        self.assertIn(QUEUE, again.stderr)

    def test_queue_tombstone_flag_and_quiet_refusals(self) -> None:
        self._produce_and_release()
        peer = self.sb.clone("gates")
        seed = self.sb.seed
        # An existing receipt tombstone at the same pin.
        _git(seed, "tag", f"run-receipt/{CF_RECIPE}/{self.pin}", self.pin)
        _git(seed, "push", "-q", "origin", f"refs/tags/run-receipt/{CF_RECIPE}/{self.pin}")
        self._refused(peer, "already signalled")
        _git(seed, "push", "-q", "origin", f":refs/tags/run-receipt/{CF_RECIPE}/{self.pin}")
        # A second row for the same investigation, and the recipe already queued.
        _git(seed, "pull", "-q", "origin", "master")
        q = seed / QUEUE
        q.write_text(q.read_text() + f"bench-earlier  research/cf  first run for {CF_INV}\n")
        _git(seed, "commit", "-qam", "earlier row")
        _git(seed, "push", "-q", "origin", "master")
        self._refused(peer, "one row per grant")
        q.write_text(q.read_text().replace("bench-earlier", CF_RECIPE).replace(CF_INV, "it"))
        _git(seed, "commit", "-qam", "already queued")
        _git(seed, "push", "-q", "origin", "master")
        self._refused(peer, "already queued")
        q.write_text("# repo: lmmx/mibz2\n")
        # An open flag on the registering card.
        (seed / "frontier/flags/2026-12-13-cf.md").write_text(
            SAMPLE_FLAG.replace("flags: flagged-init", "flags: cf-queue")
        )
        _git(seed, "add", "-A")
        _git(seed, "commit", "-qm", "flag the card")
        _git(seed, "push", "-q", "origin", "master")
        self._refused(peer, "open flag")
        # Quiet/drain refuses every acquisition, this one included.
        (seed / "frontier/flags/2026-12-13-cf.md").unlink()
        cfg = seed / "frontier/config.toml"
        cfg.write_text(cfg.read_text().replace("max_live_holds = 8", "max_live_holds = 0"))
        _git(seed, "add", "-A")
        _git(seed, "commit", "-qm", "quiet")
        _git(seed, "push", "-q", "origin", "master")
        self._refused(peer, "QUIET")

    def test_landed_row_rechecks_flags_and_verdict(self):
        self._produce_and_release()
        peer = self.sb.clone("dispatch")
        self._resume(peer)
        seed = self.sb.seed
        _git(seed, "pull", "-q", "origin", "master")
        path = seed / QUEUE
        path.write_text(path.read_text() + f"{CF_RECIPE}  research/cf  {CF_INV}\n")
        _git(seed, "commit", "-am", "land row")
        _git(seed, "push", "origin", "master")

        def prove():
            self.mod._fetch_master(strict=True)
            return self.mod.queue_row_proof(
                CF_INV, CF_RECIPE, self.pin, 3207, 6320620950, claims=self.mod.load("claims")
            )

        registration = "frontier/claims/cf-queue.toml"
        with self._evidence():
            self.assertEqual(prove(), registration)
        for target in (CF_RECIPE, registration, QUEUE, self.mod.queue_key(CF_RECIPE)):
            (seed / "frontier/flags/2026-12-13-cf.md").write_text(
                SAMPLE_FLAG.replace("flags: flagged-init", "flags: " + target)
            )
            _git(seed, "add", "-A")
            _git(seed, "commit", "-qm", "flag " + target)
            _git(seed, "push", "-q", "origin", "master")
            with self._evidence(), self.assertRaisesRegex(SystemExit, "open flag"):
                prove()
        (seed / "frontier/flags/2026-12-13-cf.md").unlink()
        _git(seed, "commit", "-am", "resolve flag")
        _git(seed, "push", "origin", "master")
        adverse = dict(self.reviews[0], id=2, body="Verdict: UNFIT")
        with (
            self._evidence(reviews=self.reviews + [adverse]),
            self.assertRaisesRegex(SystemExit, "adverse"),
        ):
            prove()
        with self._evidence(reviews=self.reviews + [dict(adverse, commit_id="0" * 40)]):
            self.assertEqual(prove(), registration)
        producer = self.mod.holds()[CF_INV][1]["instance"]
        spoof = dict(self.reviews[0], body=f"Verdict: FIT\nReviewer instance: {producer.upper()}")
        with self._evidence(reviews=[spoof]), self.assertRaisesRegex(SystemExit, "producer"):
            prove()

    def test_registration_by_cooperative_plan(self) -> None:
        mod = _load_frontier_module(self.sb.seed)
        src, pins, why = mod.queue_row_registration(
            CF_INV, "bench-plan", [], {"investigation": CF_INV}
        )
        self.assertEqual((src, pins, why), ("bench/cooperative/bench-plan.json", (), None))
        src, _, why = mod.queue_row_registration(
            CF_INV, "bench-plan", [], {"investigation": f"{DC}--someone-else"}
        )
        self.assertIsNone(src)
        self.assertIn("registers", why)
        # An admitted (open) card and a blocked one still register; a done one does not.
        card = mod.tomllib.loads(self._run_card("q", f"{CF_RECIPE} for {CF_INV}", status="done"))
        self.assertIn("is done", mod.queue_row_registration(CF_INV, CF_RECIPE, [card])[2])
        card["status"] = "blocked"
        self.assertIsNone(mod.queue_row_registration(CF_INV, CF_RECIPE, [card])[2])
        card["needs_louis"] = "owner"
        self.assertIsNotNone(mod.queue_row_registration(CF_INV, CF_RECIPE, [card])[2])

    # ---- Frozen 13 December 2026 (review 6320864308 of 17227509), before the repair. ----

    def _grant_by_renewal(self):
        holder = self.sb.clone("bounded")
        r = self.sb.run_frontier(
            holder,
            "claim",
            DC,
            "--by",
            "holder",
            "--investigation",
            "cf-port",
            "--mechanism",
            "compact-flat:production-port",
            "--question",
            "Port and run the compact flat half",
        )
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        session = _extract_session(r.stdout)
        self.mod = _load_frontier_module(holder)
        argv = [
            "frontier.py",
            "renew",
            CF_INV,
            "--session",
            session,
            "--queue-row",
            CF_RECIPE,
            "--pin",
            self.pin,
            "--pr",
            "3207",
            "--review",
            "6320620950",
        ]
        with (
            self._evidence(),
            mock.patch.dict(os.environ, {"FRONTIER_PRESENCE": "off"}),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            self.assertEqual(self.mod.main(argv), 0)
        return holder, session, argv

    def _renew(self, argv, at=None):
        clock = (
            mock.patch.object(self.mod, "now", return_value=at)
            if at is not None
            else contextlib.nullcontext()
        )
        with (
            self._evidence(),
            clock,
            mock.patch.dict(os.environ, {"FRONTIER_PRESENCE": "off"}),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            self.assertEqual(self.mod.main(argv), 0)
        return self.mod.holds()[CF_INV][1]

    def test_independent_completion_behind_release(self):
        seed = self.sb.seed
        cid = "release-0-5-29"
        card = seed / "frontier/claims" / (cid + ".toml")
        card.write_text(self._run_card(cid, "Release checks", "open"))
        other = seed / "frontier/claims/second-row.toml"
        second = DC + "--second"
        other.write_text(
            self._run_card("second-row", f"One bench-second for {second} at {self.pin}")
        )
        _git(seed, "add", "frontier")
        _git(seed, "commit", "-m", "release and independent request")
        _git(seed, "push", "origin", "master")
        release = self.sb.clone("release")
        held = self.sb.run_frontier(release, "claim", cid, "--by", "release")
        self.assertEqual(held.returncode, 0, held.stderr)
        self._produce_and_release()
        a = self.sb.clone("one")
        b = self.sb.clone("two")
        producer = self.sb.clone("second-producer")
        result = self.sb.run_frontier(
            producer,
            "claim",
            DC,
            "--by",
            "producer",
            "--investigation",
            "second",
            "--mechanism",
            "m:second",
            "--question",
            "second",
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            self.sb.run_frontier(
                producer, "release", second, "--session", _extract_session(result.stdout)
            ).returncode,
            0,
        )
        first = self._resume(a)[CF_INV]
        self.mod = _load_frontier_module(b)
        with self._evidence():
            self.mod.claim_investigation(
                DC,
                "second",
                "two",
                3,
                mechanisms=["m:second"],
                question="second",
                queue_row=("bench-second", self.pin, 3207, 6320620950),
            )
        live = self.mod.holds()
        for repo, key, session in [
            (release, cid, _extract_session(held.stdout)),
            (a, CF_INV, first["session"]),
            (b, second, live[second][1]["session"]),
        ]:
            verified = self.sb.run_frontier(repo, "verify", key, "--session", session)
            self.assertEqual(verified.returncode, 0, verified.stdout + verified.stderr)
        # A second owner of the same key and a broad maintenance scope remain excluded.
        self.assertTrue(
            self.mod.conflicts(DC + "--third", [self.mod.queue_key(CF_RECIPE)], [], live)
        )
        self.assertTrue(self.mod.conflicts(DC + "--third", ["bench/"], [], live))
        self.assertTrue(self.mod.conflicts("maintenance", [QUEUE], [], {CF_INV: live[CF_INV]}))
        self.assertTrue(
            self.mod.conflicts(
                DC + "--third", [self.mod.queue_key("bench-release-scaling")], [], {cid: live[cid]}
            )
        )
        self.assertTrue(self.mod.overlaps(QUEUE, self.mod.queue_key(CF_RECIPE)))
        self.assertTrue(self.mod.overlaps(self.mod.queue_key(CF_RECIPE), QUEUE))

    def test_damage_locks_the_queue_instead_of_sharing_it(self):
        self._grant_by_renewal()
        sha, row = self.mod.holds()[CF_INV]
        key = self.mod.queue_key(CF_RECIPE)
        scope = [p for p in row["owned_paths"] if p != key]
        legacy = dict(row, owned_paths=[*scope, QUEUE])
        self.assertIsNone(self.mod._lease_defect(legacy))
        defects = [
            {"queue_row": "bench-another"},
            {"queue_pin": "a" * 12},
            {"queue_pr": 0},
            {"queue_review": -1},
            {"queue_registration": ""},
            {"instance": "x"},
            {"programmes": ["other"]},
            {"mechanisms": []},
        ]
        damaged = [dict(row, **change) for change in defects]
        damaged += [
            {k: v for k, v in row.items() if k != field}
            for field in (
                *self.mod.QUEUE_ROW_LEASE_KEYS,
                "id",
                "instance",
                "session",
                "holder",
                "programmes",
                "mechanisms",
                "owned_paths",
            )
        ]
        damaged += [
            dict(row, owned_paths=paths)
            for paths in (
                scope,
                [key],
                [*scope, key, key],
                [*scope, key, QUEUE],
                [*scope, "/" + key],
                [*scope, key.replace("/", "//")],
                [*scope, key + "/child"],
            )
        ]
        damaged.append(
            {
                k: v
                for k, v in dict(row, owned_paths=[*scope, "/" + key]).items()
                if k not in self.mod.QUEUE_ROW_LEASE_KEYS
            }
        )
        for bad in damaged:
            bad["_malformed"] = self.mod._lease_defect(bad)
            self.assertTrue(bad["_malformed"])
            holds = {CF_INV: (sha, bad)}
            self.assertTrue(self.mod.conflicts("release-0-5-29", [QUEUE], [], holds))
            self.assertTrue(
                self.mod.conflicts(DC + "--other", [self.mod.queue_key("bench-other")], [], holds)
            )

    def test_renewal_cannot_repin(self):
        _, _, argv = self._grant_by_renewal()
        argv[argv.index("--pin") + 1] = "b" * 40
        with self.assertRaisesRegex(SystemExit, "cannot change"):
            self._renew(argv)

    def test_grant_is_bounded_from_its_grant_time(self) -> None:
        """Finding 1: renewals never carry the exclusive queue grant past grant time + 6 h."""
        _holder, session, argv = self._grant_by_renewal()
        lease = self.mod.holds()[CF_INV][1]
        granted = dt.datetime.fromisoformat(lease["queue_granted_at"])
        bound = granted + dt.timedelta(hours=self.mod.QUEUE_ROW_MAX_HOURS)
        plain = ["frontier.py", "renew", CF_INV, "--session", session, "--hours", "24"]
        for later in (3, 5):  # two plain renewals spaced inside the window
            lease = self._renew(plain, at=granted + dt.timedelta(hours=later))
            self.assertLessEqual(dt.datetime.fromisoformat(lease["expires"]), bound)
            self.assertEqual(lease["queue_granted_at"], granted.isoformat())
        # Asking for the same row again does not restart the clock.
        lease = self._renew(argv, at=granted + dt.timedelta(hours=5, minutes=30))
        self.assertEqual(lease["queue_granted_at"], granted.isoformat())
        self.assertLessEqual(dt.datetime.fromisoformat(lease["expires"]), bound)
        # A grant without its grant time is a malformed lease (fails closed).
        damaged = {k: v for k, v in lease.items() if k != "queue_granted_at"}
        self.assertIn("queue_granted_at", self.mod._lease_defect(damaged) or "")

    def test_plain_renewal_after_the_row_lands_drops_the_grant(self) -> None:
        """Finding 1: once master's queue lists the row, the queue file is released."""
        holder, session, _argv = self._grant_by_renewal()
        seed = self.sb.seed
        _git(seed, "pull", "-q", "origin", "master")
        q = seed / QUEUE
        q.write_text(q.read_text() + f"{CF_RECIPE}  research/cf  {CF_INV}\n")
        _git(seed, "commit", "-qam", "the granted row lands")
        _git(seed, "push", "-q", "origin", "master")
        lease = self._renew(["frontier.py", "renew", CF_INV, "--session", session, "--hours", "8"])
        self.assertNotIn(QUEUE, lease["owned_paths"])
        self.assertNotIn(self.mod.queue_key(CF_RECIPE), lease["owned_paths"])
        for key in (*self.mod.QUEUE_ROW_LEASE_KEYS, "queue_granted_at"):
            self.assertNotIn(key, lease)
        # The ordinary queue owner is no longer excluded.
        runner = self.sb.clone("after-row")
        held = self.sb.run_frontier(runner, "claim", "run-a", "--by", "runner")
        self.assertEqual(held.returncode, 0, held.stdout + held.stderr)

    def _plan_commit(self, investigation, recipe="bench-plan"):
        """Push a branch whose head registers `recipe` for `investigation`; return its SHA."""
        seed = self.sb.seed
        _git(seed, "pull", "-q", "origin", "master")
        _git(seed, "checkout", "-q", "-B", f"research/{recipe}-{investigation[-6:]}")
        plan = seed / "bench" / "cooperative" / f"{recipe}.json"
        plan.parent.mkdir(parents=True, exist_ok=True)
        plan.write_text(json.dumps({"investigation": investigation}) + "\n")
        _git(seed, "add", "-A")
        _git(seed, "commit", "-qm", f"register {recipe}")
        sha = _git(seed, "rev-parse", "HEAD")
        _git(seed, "push", "-q", "origin", "HEAD")
        _git(seed, "checkout", "-q", "master")
        return sha

    def test_plan_registration_ties_the_pin_to_the_plan(self) -> None:
        """Finding 2: a plan-registered grant needs the plan at the reviewed pin to name it."""
        good = self._plan_commit(CF_INV)
        seed = self.sb.seed
        _git(seed, "merge", "-q", "--ff-only", f"research/bench-plan-{CF_INV[-6:]}")
        _git(seed, "push", "-q", "origin", "master")  # master registers bench-plan for CF_INV
        self._produce_and_release()
        peer = self.sb.clone("plan-peer")

        def pr_at(sha):
            return dict(
                self.pr, head={"sha": sha, "ref": "research/x", "repo": {"full_name": "o/r"}}
            )

        def reviews_at(sha):
            return [dict(self.reviews[0], commit_id=sha)]

        # The seed commit carries no plan: any reviewed PR head will not do.
        self.mod = _load_frontier_module(peer)
        with (
            self._evidence(pr=pr_at(self.pin), reviews=reviews_at(self.pin)),
            self.assertRaises(SystemExit) as cm,
        ):
            self.mod.claim_investigation(
                DC,
                "cf-port",
                "x",
                8,
                mechanisms=["compact-flat:p"],
                question="q",
                queue_row=("bench-plan", self.pin, 3207, 6320620950),
            )
        self.assertIn("bench/cooperative/bench-plan.json", str(cm.exception))
        # A head whose plan registers another investigation is refused too.
        other = self._plan_commit(f"{DC}--someone-else")
        with (
            self._evidence(pr=pr_at(other), reviews=reviews_at(other)),
            self.assertRaises(SystemExit) as cm,
        ):
            self.mod.claim_investigation(
                DC,
                "cf-port",
                "x",
                8,
                mechanisms=["compact-flat:p"],
                question="q",
                queue_row=("bench-plan", other, 3207, 6320620950),
            )
        self.assertIn("someone-else", str(cm.exception))
        # The plan's own reviewed head is granted.
        with (
            self._evidence(pr=pr_at(good), reviews=reviews_at(good)),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            self.mod.claim_investigation(
                DC,
                "cf-port",
                "x",
                8,
                mechanisms=["compact-flat:p"],
                question="q",
                queue_row=("bench-plan", good, 3207, 6320620950),
            )
        self.assertEqual(self.mod.holds()[CF_INV][1]["queue_pin"], good)

    def test_a_recipe_queued_before_is_not_a_completion(self) -> None:
        """A run queued and removed earlier (no receipt tag on the standing ready route) is a
        repeat, a new obligation: neither projected nor granted as a completion."""
        self._produce_and_release()
        seed = self.sb.seed
        _git(seed, "pull", "-q", "origin", "master")
        q = seed / QUEUE
        before = q.read_text()
        q.write_text(before + f"{CF_RECIPE}  research/cf  first run\n")
        _git(seed, "commit", "-qam", "queue the run")
        q.write_text(before)
        _git(seed, "commit", "-qam", "the run finished; row removed")
        _git(seed, "push", "-q", "origin", "master")
        peer = self.sb.clone("repeat")
        self.mod = _load_frontier_module(peer)
        self.assertEqual(self.mod.queue_history_recipes("origin/master"), {CF_RECIPE})
        self._refused(peer, "queued on master before")
        pressure = self.mod._workstation_pressure(
            self.mod.load("claims"),
            self.mod.holds(),
            [],
            [],
            None,
            [],
            [],
            {"state": "idle", "entries": []},
        )
        self.assertEqual(pressure["completion"], [])

    def test_producer_self_review_is_ineligible(self) -> None:
        """Stop test (2): the producer's own review never grants the row."""
        self._produce_and_release()
        peer = self.sb.clone("independence")
        self.mod = _load_frontier_module(peer)
        producer = self.mod.holds()[CF_INV][1]["instance"]

        def body(text):
            return [dict(self.reviews[0], body=text)]

        for text, words in (
            ("Verdict: FIT TO QUEUE", "Reviewer instance"),
            (f"Verdict: UNFIT\nReviewer instance: {REVIEWER}", "no fit"),
            (f"Verdict: FIT\nVerdict: UnFiT\nReviewer instance: {REVIEWER}", "no fit"),
            (f"Verdict: FIT TO QUEUE\nReviewer instance: {producer.upper()}", "producer"),
            (f"Verdict: FIT TO QUEUE\nReviewer instance: {producer}", "producer"),
        ):
            with self._evidence(reviews=body(text)), self.assertRaises(SystemExit) as cm:
                self.mod.claim_investigation(
                    DC,
                    "cf-port",
                    "x",
                    8,
                    mechanisms=["compact-flat:p"],
                    question="q",
                    queue_row=(CF_RECIPE, self.pin, 3207, 6320620950),
                )
            self.assertIn(words, str(cm.exception))
        live = self._resume(peer)  # the attested independent review is granted
        self.assertEqual(live[CF_INV]["queue_review"], 6320620950)


class TestProblemFormation(unittest.TestCase):
    """Decentralised problem formation (owner direction, 2 December 2026).

    Novel investigations form and are acquired outside existing categories; composing with
    other material records provenance without write ownership or admission; productive
    discrepancies and provisional findings are visible without generating any work; existing
    material safeguards still bind.
    """

    def setUp(self) -> None:
        self._td = tempfile.TemporaryDirectory(prefix="frontier-formation-")
        self.sb = FrontierSandbox(pathlib.Path(self._td.name))
        seed = self.sb.seed
        claims = seed / "frontier" / "claims"
        shutil.copy2(CONDITIONS_SRC, seed / "frontier" / "tools" / "research_conditions.py")
        (claims / f"{SPC}.toml").write_text(
            _programme_toml(
                SPC, ["research/permutation-product-probes/"], ["frontier/atlas/products/README.md"]
            )
        )
        (claims / f"{EXPLORE}.toml").write_text(
            _programme_toml(EXPLORE, ["research/explorations/"], []).replace(
                'kind = "build"', 'kind = "explore"'
            )
        )
        (claims / "dormant-programme.toml").write_text(
            _programme_toml("dormant-programme", ["research/dormant/"], [], status="idea")
        )
        (seed / "research" / "dormant" / "old-proof").mkdir(parents=True)
        (seed / "research" / "dormant" / "old-proof" / "proof.md").write_text("an exact identity\n")
        (seed / "frontier" / "atlas").mkdir(parents=True)
        (seed / "frontier" / "atlas" / "catalog.json").write_text(json.dumps(FLAT_CATALOG))
        TestResearchInvestigations._set_cap(seed, 8)
        _git(seed, "add", ".")
        _git(seed, "commit", "-m", "formation fixtures")
        _git(seed, "push", "origin", "master")

    def tearDown(self) -> None:
        self._td.cleanup()

    def _investigate(self, repo, slug, mechanism, *extra, programme=SPC):
        args = [
            "claim",
            programme,
            "--by",
            repo.name,
            "--investigation",
            slug,
            "--question",
            f"Is {slug} economical to infer and to consume?",
            "--mechanism",
            mechanism,
        ]
        return self.sb.run_frontier(repo, *args, *extra)

    def _live(self, repo):
        mod = _load_frontier_module(repo)
        return {k: v for k, (_, v) in mod.holds().items() if mod.live(v)}

    def _refs(self):
        return _git(self.sb.seed, "ls-remote", str(self.sb.remote))

    def test_novel_questions_form_outside_every_category_and_coexist(self) -> None:
        """No task, parent or programme is needed: explorations are acquired concurrently."""
        a, b = self.sb.clone("wanderer"), self.sb.clone("nomad")
        one = self._investigate(
            a, "transport-intervals", "fm-boundary:interval-transport", programme=EXPLORE
        )
        self.assertEqual(one.returncode, 0, one.stdout + one.stderr)
        two = self._investigate(
            b, "cache-resident-words", "word-selection:cache-resident", programme=EXPLORE
        )
        self.assertEqual(two.returncode, 0, two.stdout + two.stderr)
        live = self._live(a)
        self.assertEqual(
            set(live), {f"{EXPLORE}--transport-intervals", f"{EXPLORE}--cache-resident-words"}
        )
        self.assertEqual(
            live[f"{EXPLORE}--transport-intervals"]["owned_paths"],
            ["research/explorations/transport-intervals/"],
        )
        # The entry point itself is never held and stays open to further, different questions.
        bare = self.sb.run_frontier(a, "claim", EXPLORE, "--by", "wanderer")
        self.assertIn("non-exclusive entry point", bare.stderr)
        # Reformulation inside one investigation needs no new registration; history stays on the ref.
        session = _extract_session(one.stdout)
        re_q = self.sb.run_frontier(
            a,
            "renew",
            f"{EXPLORE}--transport-intervals",
            "--session",
            session,
            "--question",
            "Which words have certified affine transport?",
        )
        self.assertEqual(re_q.returncode, 0, re_q.stdout + re_q.stderr)
        lease = self._live(a)[f"{EXPLORE}--transport-intervals"]
        self.assertEqual(lease["question"], "Which words have certified affine transport?")
        self.assertEqual(lease["mechanisms"], ["fm-boundary:interval-transport"])
        history = _git(a, "log", "--format=%s", f"origin/hold/{EXPLORE}--transport-intervals")
        self.assertGreaterEqual(len(history.splitlines()), 2)
        plain = self.sb.run_frontier(a, "claim", "c1", "--by", "wanderer")
        sess_c1 = _extract_session(plain.stdout)
        refused = self.sb.run_frontier(a, "renew", "c1", "--session", sess_c1, "--question", "x")
        self.assertNotEqual(refused.returncode, 0)
        self.assertIn("investigation's lease only", refused.stderr)

    def test_connections_record_provenance_without_write_ownership_or_admission(self) -> None:
        a, b, c = self.sb.clone("source"), self.sb.clone("composer"), self.sb.clone("second")
        _git(a, "checkout", "-q", "-b", "work/spc-transport")
        src = self._investigate(a, "spc-transport", "spc:transport-certificate")
        self.assertEqual(src.returncode, 0, src.stdout + src.stderr)
        self.assertIn("checkpoint: origin/work/spc-transport", src.stdout)
        probe = a / "research/permutation-product-probes/spc-transport"
        probe.mkdir(parents=True)
        (probe / "oracle.py").write_text("def transport(w): return w\n")
        _git(a, "add", "research")
        _git(a, "commit", "-m", "checkpoint")
        _git(a, "push", "-q", "origin", "work/spc-transport")
        tip = _git(a, "rev-parse", "HEAD").strip()
        draws = [
            "--draws-on",
            f"{SPC}--spc-transport",
            "--draws-on",
            "dormant-programme",
            "--draws-on",
            "research/dormant/old-proof/proof.md",
            "--draws-on",
            f"{tip}:research/permutation-product-probes/spc-transport/oracle.py",
        ]
        comp = self._investigate(
            b, "memory-layout", "layout:transported-words", *draws, programme=EXPLORE
        )
        self.assertEqual(comp.returncode, 0, comp.stdout + comp.stderr)
        lease = self._live(b)[f"{EXPLORE}--memory-layout"]
        # Composition owns only its own directory: no source paths, no dormant programme roots.
        self.assertEqual(lease["owned_paths"], ["research/explorations/memory-layout/"])
        self.assertEqual(lease["programmes"], [EXPLORE])
        self.assertIn(f"{SPC}--spc-transport@{tip}", lease["draws_on"])
        self.assertTrue(any(d.startswith("dormant-programme@") for d in lease["draws_on"]))
        # An investigation without a pushed checkpoint is recorded unpinned, never with a guessed pin.
        _git(c, "checkout", "-q", "-b", "work/unpushed")
        nocp = self._investigate(c, "unpushed", "unpushed:m")
        self.assertEqual(nocp.returncode, 0, nocp.stdout + nocp.stderr)
        late = self._investigate(
            b, "late-reader", "late:m", "--draws-on", f"{SPC}--unpushed", programme=EXPLORE
        )
        self.assertEqual(late.returncode, 0, late.stdout + late.stderr)
        self.assertIn(f"{SPC}--unpushed", self._live(b)[f"{EXPLORE}--late-reader"]["draws_on"])
        self.assertTrue(
            any(d.startswith("research/dormant/old-proof/proof.md@") for d in lease["draws_on"])
        )
        # Another participant may draw on the same material at once; nothing is reserved by it.
        again = self._investigate(
            c,
            "fused-consumer",
            "consumer:fused-transport",
            "--draws-on",
            f"{SPC}--spc-transport",
            "--draws-on",
            "dormant-programme",
        )
        self.assertEqual(again.returncode, 0, again.stdout + again.stderr)
        # Writing into another programme's surface still needs admission; renaming does not evade it.
        across = self._investigate(
            c, "dormant-write", "dormant:write", "--across", "dormant-programme"
        )
        self.assertNotEqual(across.returncode, 0)
        self.assertIn("not open", across.stderr)
        unknown = self._investigate(c, "fiction", "fiction:m", "--draws-on", "no/such/file.md")
        self.assertNotEqual(unknown.returncode, 0)
        self.assertIn("names nothing on origin", unknown.stderr)
        same = self._investigate(
            c,
            "copycat",
            "spc:transport-certificate",
            "--draws-on",
            f"{SPC}--spc-transport",
            programme=EXPLORE,
        )
        self.assertNotEqual(same.returncode, 0)
        self.assertIn("refused", same.stderr)
        bad_cp = self._investigate(c, "cp", "cp:m", "--checkpoint", "master")
        self.assertNotEqual(bad_cp.returncode, 0)
        self.assertIn("checkpoint", bad_cp.stderr)

    def test_discrepancies_and_provisional_findings_are_visible_without_generating_work(
        self,
    ) -> None:
        a, reader = self.sb.clone("finder"), self.sb.clone("reader")
        quiet_brief = self.sb.run_frontier(reader, "brief")
        self.assertEqual(quiet_brief.returncode, 0, quiet_brief.stderr)
        take_before = quiet_brief.stdout.split("## What you can take", 1)[1].split("##", 1)[0]
        _git(a, "checkout", "-q", "-b", "work/transport")
        got = self._investigate(a, "transport", "fm-boundary:transport", programme=EXPLORE)
        self.assertEqual(got.returncode, 0, got.stdout + got.stderr)
        d = a / "research/explorations/transport"
        d.mkdir(parents=True)
        (d / "findings.tsv").write_text(
            "kind\tstatement\tevidence\tassumptions\n"
            "observation\tT_w(b)-T_w(a)=b-a certifies a whole interval translation\tcheck.py\tbinary L, n<=8\n"
            "conjecture\ttransport complexity predicts constructor cost\t\t\n"
            "observation\tunevidenced hunch about cache residency\t\t\n"
        )
        _git(a, "add", "research")
        _git(a, "commit", "-m", "checkpoint")
        _git(a, "push", "-q", "origin", "work/transport")
        # One undecodable findings file elsewhere on master hides only itself.
        seed = self.sb.seed
        _git(seed, "pull", "-q", "origin", "master")
        bad = seed / "research/explorations/garbled"
        bad.mkdir(parents=True)
        (bad / "findings.tsv").write_bytes(b"observation\t\xff\xfe broken\tx\t\n")
        _git(seed, "add", "research")
        _git(seed, "commit", "-m", "garbled findings")
        _git(seed, "push", "origin", "master")
        _git(reader, "pull", "-q", "origin", "master")
        refs_before = self._refs()
        r = self.sb.run_frontier(reader, "brief")
        self.assertEqual(r.returncode, 0, r.stderr)
        section = r.stdout.split("## Research conditions", 1)[1]
        self.assertIn("Conditions, not tasks", section)
        # Before the investigation ends, its findings already circulate (a bounded rotation of them).
        self.assertIn("[in circulation; ", section)
        self.assertIn(f"from {EXPLORE}--transport", section)
        self.assertIn("work/transport@", section)
        full = self.sb.run_frontier(reader, "conditions", "--all")
        self.assertEqual(full.returncode, 0, full.stderr)
        self.assertIn(
            "[in circulation; provisional (investigation live)] observation from "
            f"{EXPLORE}--transport: T_w(b)-T_w(a)=b-a certifies a whole interval "
            "translation; assumes binary L, n<=8",
            full.stdout,
        )
        self.assertIn("[in circulation; conjecture] conjecture from", full.stdout)
        self.assertIn(
            "[construction against consumption; observed (historical cell, not current pricing)] "
            "flat-c32: prebuilt consumer 94.5 -> 21.1 ms saves 73.4 ms",
            full.stdout,
        )
        self.assertIn("(27x the saving)", full.stdout)
        self.assertIn("conjecture (unevidenced)] observation from", full.stdout)
        self.assertIn(
            "[evidenced opening; observed opening (untried)] flat-c32 / inline-dfs", full.stdout
        )
        self.assertIn(
            "[since then 1 exact operation(s) recorded, newest band-composition", full.stdout
        )
        # Visibility generated nothing: no ref moved, no claim card, no change to what is takeable.
        self.assertEqual(self._refs(), refs_before)
        changed = [
            ln
            for ln in _git(reader, "status", "--porcelain").splitlines()
            if "__pycache__" not in ln
        ]
        self.assertEqual(changed, [])
        take_after = r.stdout.split("## What you can take", 1)[1].split("##", 1)[0]
        self.assertEqual(take_before, take_after)
        # Occupancy is shown so equivalent work is not attracted twice.
        _git(reader, "checkout", "-q", "-b", "work/reader")
        occ = self.sb.run_frontier(
            reader,
            "claim",
            EXPLORE,
            "--by",
            "reader",
            "--investigation",
            "flat-gap",
            "--mechanism",
            "flat:online-build",
            "--question",
            "Can flat-c32 be built online within its consumer saving?",
            "--draws-on",
            "frontier/atlas/catalog.json",
        )
        self.assertEqual(occ.returncode, 0, occ.stdout + occ.stderr)
        again = self.sb.run_frontier(reader, "conditions", "--all")
        self.assertIn("already drawn on by live", again.stdout)

    def test_rotation_is_bounded_and_varies_by_participant_without_assignment(self) -> None:
        mod = _load_conditions_module()
        enc = [
            mod._encounter(mod.OPENING, f"lever:{i}", f"lever {i}", "observed", "", "")
            for i in range(12)
        ]
        picks = {
            tuple(e["key"] for e in mod.select(enc, seed, 2)) for seed in ("a", "b", "c", "d", "e")
        }
        self.assertTrue(all(len(p) == 2 for p in picks))
        self.assertGreater(len(picks), 1)
        self.assertEqual(mod.select(enc, "a", 2), mod.select(enc, "a", 2))
        obs = [
            mod._encounter(mod.OBSTRUCTION, f"dead:{i}", f"stop {i}", "observed", "", "")
            for i in range(12)
        ]
        self.assertEqual(len(mod.select(obs, "a", 2)), 3)  # negative knowledge keeps one more place

    def test_missing_measurements_are_unknown_and_findings_are_typed(self) -> None:
        mod = _load_conditions_module()
        cat = json.loads(json.dumps(FLAT_CATALOG))
        del cat["targets"][0]["historical"]["offline_build_ms"]
        (enc,) = mod.construction_consumption(cat)
        self.assertEqual(enc["standing"], "unknown")
        self.assertIn("offline_build_ms unmeasured", enc["text"])
        self.assertNotIn("0x the saving", enc["text"])
        rows, errs = mod.parse_findings(
            "kind\tstatement\tevidence\tassumptions\n"
            "idea\tnot a kind\t\t\nunknown\twhy is v3 slower?\t\t\n"
        )
        self.assertEqual([r["kind"] for r in rows], ["unknown"])
        self.assertEqual(len(errs), 1)
        (u,) = mod.circulating(
            [("explore--x", "master:research/explorations/x/findings.tsv", False, rows)]
        )
        self.assertEqual(u["standing"], "unknown (open question)")

    def test_material_safeguards_still_bind_formation(self) -> None:
        a = self.sb.clone("bound")
        seed = self.sb.seed
        _git(seed, "pull", "-q", "origin", "master")
        with (seed / "frontier/dead-ends.tsv").open("a") as f:
            f.write(f"{EXPLORE}--row-chase\tSTOP\tslower\tdelta-x\n")
        _git(seed, "commit", "-am", "scoped failure")
        _git(seed, "push", "origin", "master")
        dead = self._investigate(a, "row-chase", "chase:rows", programme=EXPLORE)
        self.assertIn("terminal verdict", dead.stderr)
        named = self._investigate(a, "rename", EXPLORE, programme=EXPLORE)
        self.assertIn("names a whole claim or programme", named.stderr)
        prod = self._investigate(a, "prod", "p:m", "--path", "src/bwt.rs", programme=EXPLORE)
        self.assertNotEqual(prod.returncode, 0)
        _git(seed, "pull", "-q", "origin", "master")
        TestResearchInvestigations._set_cap(seed, 0)
        _git(seed, "commit", "-am", "drain")
        _git(seed, "push", "origin", "master")
        drained = self._investigate(
            a, "late", "late:m", "--draws-on", "dormant-programme", programme=EXPLORE
        )
        self.assertIn("DRAIN", drained.stderr)
        self.assertEqual(self._live(a), {})
        # A damaged draws_on fails closed rather than crashing or freeing its scope.
        mod = _load_frontier_module(a)
        self.assertIn(
            "draws_on",
            mod._lease_defect(
                {"expires": "2099-01-01T00:00:00+00:00", "draws_on": "dormant-programme"}
            ),
        )
        self.assertIn(
            "checkpoint",
            mod._lease_defect({"expires": "2099-01-01T00:00:00+00:00", "checkpoint": 3}),
        )


def _load_conditions_module():
    import importlib.util

    spec = importlib.util.spec_from_file_location("research_conditions_under_test", CONDITIONS_SRC)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class TestQueueReconciliation(unittest.TestCase):
    def setUp(self):
        with mock.patch.object(sys, "path", [str(FRONTIER_SRC.parent), *sys.path]):
            import queue_rows
        self.rows = queue_rows
        self.base = b"# release ahead\nbench-release-preflight master args=a,b expect=1h\n"
        self.row = (CF_INV, CF_RECIPE, "research/cf", "20m", "a" * 40, 3207, 6320620950)
        self.other = (DC + "--second", "bench-second", "research/other", "7m", "b" * 40, 1, 2)

    def test_parallel_reconciliation(self):
        render = self.rows.render
        a = render(self.base, [self.row])
        b = render(self.base, [self.other])
        self.assertTrue(a.startswith(self.base) and b.startswith(self.base))
        self.assertEqual(render(a, [self.other]), render(self.base, [self.row, self.other]))
        self.assertEqual(render(b, [self.row]), render(self.base, [self.other, self.row]))
        for duplicate in (self.row, (self.other[0], *self.row[1:]), (self.row[0], *self.other[1:])):
            with self.assertRaises(SystemExit):
                render(a, [duplicate])
            with self.assertRaises(SystemExit):
                render(self.base, [self.row, duplicate])
        for index, value in enumerate(
            ["bad", "../", "b\nbench-injected", "1m args=x", "a" * 12, 0, -1]
        ):
            bad = list(self.row)
            bad[index] = value
            with self.assertRaises(SystemExit):
                render(self.base, [bad])

    def test_landed_exact_row_and_release_priority(self):
        landed = self.rows.render(self.base, [self.row])
        self.rows.verify_landed(landed, self.row)
        for damage in (
            self.base,
            landed + landed,
            landed.replace(b"20m", b"21m"),
            landed + self.base,
            landed + b"    bench-recalibrate-0530 branch\n",
        ):
            with self.assertRaises(SystemExit):
                self.rows.verify_landed(damage, self.row)

    def test_ref_fences(self):
        cid, recipe, branch, _, pin, _, _ = self.row
        refs = {
            self.rows.f.ADMISSION_REF: "a",
            "refs/heads/master": "m",
            "refs/heads/evidence": "e",
            "refs/heads/" + branch: pin,
            "refs/heads/hold/" + cid: "h",
            "refs/tags/ready/" + recipe: pin,
        }

        def verify(snapshot, confirm=True):
            self.rows.check_refs(snapshot, "m", "e", {cid: ("h", self.row)}, confirm, "a")

        verify(refs)
        for ref in refs:
            with self.assertRaises(SystemExit):
                verify({**refs, ref: "moved"})
        for tag in ("hold/" + recipe, f"run-receipt/{recipe}/{pin}"):
            with self.assertRaises(SystemExit):
                verify({**refs, "refs/tags/" + tag: pin})
        with self.assertRaises(SystemExit):
            verify(refs, False)
        del refs["refs/tags/ready/" + recipe]
        verify(refs, False)
        with self.assertRaises(SystemExit):
            verify(refs)

    def test_landed_row_signalled_by_the_reconciler_is_confirmed_not_refused(self):
        cid, recipe, branch, _, pin, _, _ = self.row
        receipt = f"refs/tags/run-receipt/{recipe}/{pin}"
        refs = {
            self.rows.f.ADMISSION_REF: "a",
            "refs/heads/master": "m",
            "refs/heads/evidence": "e",
            "refs/heads/" + branch: pin,
            "refs/heads/hold/" + cid: "h",
            "refs/tags/ready/" + recipe: pin,
            receipt: "t",
        }

        def verify(snapshot, confirm, landed=True):
            self.rows.check_refs(snapshot, "m", "e", {cid: ("h", self.row)}, confirm, "a", landed)

        for confirm in (False, True):  # --before-signal and --confirm after the reconciler
            verify(refs, confirm)
        with self.assertRaises(SystemExit):  # a write mode still refuses a signalled recipe
            verify(refs, False, landed=False)
        with self.assertRaises(SystemExit):  # a hold still refuses
            verify({**refs, "refs/tags/hold/" + recipe: pin}, True)
        with self.assertRaises(SystemExit):  # a receipt without the tag at the pin refuses
            verify({**refs, "refs/tags/ready/" + recipe: "c" * 40}, True)

    def test_written_row_is_a_run_request_the_reconciler_reads(self):
        import importlib.util

        spec = importlib.util.spec_from_file_location(
            "run_requests_contract", REPO_ROOT / "bench" / "run_requests.py"
        )
        rr = importlib.util.module_from_spec(spec)
        with mock.patch.dict(sys.modules, {"run_requests_contract": rr}):
            spec.loader.exec_module(rr)
        landed = self.rows.render(self.base, [self.row])
        rows = rr.queue_rows_of(landed.decode())
        self.assertEqual(len(rows), 1)
        cid, recipe, branch, _, pin, pr, review = self.row
        got = rows[0]
        self.assertEqual(
            (got.recipe, got.branch, got.pin, got.claim, got.pr, got.review, got.missing),
            (recipe, branch, pin, cid, pr, review, ""),
        )
        # a row landed before the columns still verifies and still reads as a request
        legacy = self.base + self.rows.legacy_row(self.row) + b"\n"
        self.rows.verify_landed(legacy, self.row)
        self.assertEqual(rr.queue_rows_of(legacy.decode())[0].claim, cid)

    def test_budget_rejects_exhaustion_wrong_owner_or_unknown_spend(self):
        q = self.rows
        plan = {"investigation": CF_INV, "budget_seconds": 600, "investigation_budget_seconds": 900}
        with (
            mock.patch.object(q.lifecycle, "validate_registration", return_value=[]),
            mock.patch.object(q.lifecycle, "investigation_ceiling", return_value=900) as ceiling,
            mock.patch.object(q.lifecycle, "investigation_spend", return_value=300) as spend,
        ):
            q.budget(plan, CF_INV, {})
            with self.assertRaises(SystemExit):
                q.budget(plan, self.other[0], {})
            for value in (301, -1, float("inf"), float("nan")):
                spend.return_value = value
                with self.assertRaises(SystemExit):
                    q.budget(plan, CF_INV, {})
            spend.return_value = 300
            ceiling.return_value = 1800
            with self.assertRaises(SystemExit):
                q.budget(plan, CF_INV, {})

    def test_green_requires_exact_complete_status_and_proof_of_no_runner(self):
        sha = self.row[4]
        names = ["check-commit", "no-ai-attribution", "pre-commit (all files)", "macos (x86_64)"]
        runs = [
            {
                "head_sha": sha,
                "id": n,
                "name": name,
                "status": "completed",
                "app": {"id": 1, "slug": "github-actions"},
                "conclusion": "success",
            }
            for n, name in enumerate(names, start=2)
        ]
        runs[-1]["conclusion"] = "cancelled"
        runs.append(dict(runs[0], id=1, conclusion="cancelled"))
        status = {
            "sha": sha,
            "total_count": 1,
            "state": "success",
            "statuses": [{"context": "other", "state": "success"}],
        }
        for run in runs:
            run["check_suite"] = {"id": 7 if run["id"] == 5 else 8}
        job = dict(runs[-2], runner_id=0, steps=[])
        failed = {
            "id": 7,
            "head_sha": sha,
            "app": {"slug": "github-actions"},
            "latest_check_runs_count": 1,
            "status": "completed",
            "conclusion": "failure",
        }
        good = dict(failed, id=8, latest_check_runs_count=4, conclusion="success")

        def check(records=runs, details=job, legacy=status, suites=(failed, good)):
            with mock.patch.object(
                self.rows,
                "get",
                side_effect=[
                    {"check_runs": records, "total_count": len(records)},
                    legacy,
                    {"check_suites": list(suites), "total_count": len(suites)},
                    details,
                ],
            ):
                self.rows.green("o/r", sha)

        check()
        for change in (
            {"status": "queued"},
            {"head_sha": "c" * 40},
            {"conclusion": "failure"},
            {"latest_check_runs_count": 5},
            {"id": 7},
        ):
            with self.assertRaises(SystemExit):
                check(suites=(failed, dict(good, **change)))
        with self.assertRaises(SystemExit):
            check(suites=(good,))
        with self.assertRaises(SystemExit):
            check(
                records=runs + [dict(runs[0], id=99, conclusion="skipped")],
                suites=(failed, dict(good, latest_check_runs_count=5)),
            )
        for change in ({"steps": [{}]}, {"runner_id": 1}, {"head_sha": "c" * 40}, {"id": 0}):
            with self.assertRaises(SystemExit):
                check(details=dict(job, **change))
        for change in ({"id": 22}, {"conclusion": "failure"}, {"app": {"id": 8}}):
            with self.assertRaises(SystemExit):
                check(records=runs[:-1] + [dict(runs[-1], **change)])
        with self.assertRaises(ValueError):
            check(legacy=dict(status, total_count=3))
        with self.assertRaises(SystemExit):
            check(legacy=dict(status, state="failure"))


if __name__ == "__main__":
    unittest.main()
