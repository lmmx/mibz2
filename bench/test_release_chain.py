"""bench/release_chain.py: the declaration, the sweep's mechanical verdict, the CI gate, the
receipt it writes and the plan's order of decisions (fail closed at each)."""

import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_chain as rc  # noqa: E402
import release_preflight as rp  # noqa: E402

CAND = "c" * 40
DECL = f"""version = "0.5.34"
claim = "release-0-5-34"
candidate = "{CAND}"
base_tag = "v0.5.33"
bump = "patch"
sweep = "bench-recalibrate-0534"
paired_bench_run = 7
"""
NO_ADOPT = b"""VERDICT for mibz2-occ-2-8 at 4 threads: NOT ADOPTED. No gain established (Holm does not reject)

THE CHOICE at 4 threads: none; the reference stays
"""


class Declaration(unittest.TestCase):
    def test_parses_and_empty_means_unarmed(self):
        d = rc.parse_declaration(DECL)
        self.assertEqual((d.version, d.bump, d.sweep, d.paired_bench_run), ("0.5.34", "patch", "bench-recalibrate-0534", 7))
        self.assertIsNone(rc.parse_declaration('version = ""\n'))
        self.assertIsNone(rc.parse_declaration(None))

    def test_committed_declaration_is_unarmed_or_valid(self):
        # RELEASING §3.6: the release holder arms the chain by filling this file in a PR of its own,
        # so master holds either the unarmed form or one consistent declaration (parse refuses others).
        d = rc.parse_declaration((Path(__file__).parent / "release-chain.toml").read_text())
        if d is not None:
            self.assertRegex(d.candidate, r"^[0-9a-f]{40}$")
            self.assertTrue(d.base_tag.startswith("v"))

    def test_refuses_inconsistent_declarations(self):
        for old, new in (
            ('version = "0.5.34"', 'version = "0.5.35"'),  # not base + bump
            ('claim = "release-0-5-34"', 'claim = "release-0-5-33"'),
            (CAND, "c" * 12),
            ('bump = "patch"', 'bump = "huge"'),
            ("paired_bench_run = 7", "paired_bench_run = 0"),
            ('sweep = "bench-recalibrate-0534"', 'sweep = "rm -rf"'),
        ):
            with self.assertRaises(rc.ChainError, msg=new):
                rc.parse_declaration(DECL.replace(old, new))


class SweepVerdict(unittest.TestCase):
    def test_plain_no_adoption_passes(self):
        files = {"finished.txt": b"x", "pinned-verdict.txt": NO_ADOPT, "unpinned-verdict.txt": NO_ADOPT}
        self.assertEqual(rc.sweep_verdict(files), [])

    def test_an_adoption_a_void_or_an_unfinished_sweep_stops_the_chain(self):
        adopt = NO_ADOPT.replace(b"none; the reference stays", b"mibz2-occ-3-12 is adopted")
        self.assertTrue(rc.sweep_verdict({"finished.txt": b"", "p-verdict.txt": adopt}))
        adopted = NO_ADOPT.replace(b"NOT ADOPTED", b"ADOPTED")
        self.assertTrue(rc.sweep_verdict({"finished.txt": b"", "p-verdict.txt": adopted}))
        void = NO_ADOPT + b"family VOID: too few rounds\n"
        self.assertTrue(rc.sweep_verdict({"finished.txt": b"", "p-verdict.txt": void}))
        self.assertTrue(rc.sweep_verdict({"p-verdict.txt": NO_ADOPT}))
        self.assertTrue(rc.sweep_verdict({"finished.txt": b""}))
        self.assertTrue(rc.sweep_verdict({"finished.txt": b"", "p-verdict.txt": b"no choice here\n"}))

    def test_a_shipped_crossover_must_be_retested(self):
        files = {"finished.txt": b"", "pinned-verdict.txt": NO_ADOPT}
        self.assertEqual(len(rc.sweep_verdict(files, crossover=True)), 4)
        files |= {n: NO_ADOPT for n in rc.FALLBACK_VERDICTS}
        self.assertEqual(rc.sweep_verdict(files, crossover=True), [])
        # losing to never using the table is a problem even where the other corpus gains
        head = b"VERDICT for mibz2+crossover-%s at 3 threads: A FINDING, NOT ADOPTED. A gain (Holm), but SLOWER\n"
        name = rc.FALLBACK_VERDICTS[1]
        self.assertTrue(rc.sweep_verdict(files | {name: head % b"never" + NO_ADOPT}, crossover=True))
        self.assertEqual(rc.sweep_verdict(files | {name: head % b"3150000" + NO_ADOPT}, crossover=True), [])

    def test_which_builds_ship_a_crossover(self):
        toml = '[features]\ndefault = ["a"]\na = [%s]\nforward-fallback = []\n'
        self.assertTrue(rc.ships_crossover(toml % '"forward-fallback"'))
        self.assertFalse(rc.ships_crossover(toml % ""))
        self.assertFalse(rc.ships_crossover(None))

    def test_what_moves_the_crossover_makes_a_sweep_stale(self):
        # scheduling, cache footprint, construction, and the switch itself
        for path in ("src/parallel.rs", "src/bwt.rs", "src/bwt/forward.rs", "src/bwt/forward/load.rs", "src/runs.rs",
                     "Cargo.toml"):
            self.assertTrue((Path(__file__).resolve().parents[1] / path).exists(), path)
            self.assertEqual(rp.classify_paths([path])["worker_cost"], [path])

    def test_later_sweeps_retest_a_shipped_crossover(self):
        root = Path(__file__).resolve().parents[1]
        if not rc.ships_crossover((root / "Cargo.toml").read_text()):
            return
        text = "".join(p.read_text() for p in sorted((root / ".just").glob("*.just")))
        for m in re.finditer(r"^bench-recalibrate-(\d{4})[^\n]*:\n(.*?)(?=^\S)", text, re.M | re.S):
            if int(m.group(1)) > 538:
                self.assertIn("fallback_crossover.sh", m.group(2), f"bench-recalibrate-{m.group(1)}")


class CiGate(unittest.TestCase):
    def api(self, checks, run):
        return lambda path: {"check_runs": checks} if "check-runs" in path else run

    def test_green_checks_and_a_successful_benchmark(self):
        d = rc.parse_declaration(DECL)
        ok = {"head_sha": CAND, "conclusion": "success", "path": ".github/workflows/bench.yml"}
        self.assertEqual(rc.ci_problems(d, "o/r", self.api([{"name": "Test", "status": "completed", "conclusion": "success"}], ok)), [])
        bad = rc.ci_problems(d, "o/r", self.api([{"name": "Test", "status": "in_progress"},
                                                 {"name": "Miri", "status": "completed", "conclusion": "failure"}],
                                                {**ok, "head_sha": "d" * 40}))
        self.assertEqual(len(bad), 3, bad)
        self.assertTrue(rc.ci_problems(d, "o/r", self.api([], ok)))
        self.assertTrue(rc.ci_problems(d, "o/r", self.api([{"name": "T", "status": "completed", "conclusion": "success"}],
                                                          {**ok, "path": ".github/workflows/site.yml", "name": "Site"})))


class Receipt(unittest.TestCase):
    def test_the_receipt_carries_every_field_verify_reads(self):
        d = rc.parse_declaration(DECL)
        ev = {"evidence_commit": "e" * 40, "bundle": "release-preflight/x.tar.gz", "sha256": "f" * 64}
        sweep = {"commit": "a" * 40, "evidence_commit": "b" * 40, "bundle": "recalibrate-0534/r.tar.gz", "sha256": "9" * 64}
        f = rp._parse_receipt_fields(rc.receipt_text(d, "1" * 40, ev, sweep, "bench-release-preflight/x"))
        self.assertEqual(f["preflight_candidate"], CAND)
        self.assertEqual(f["preflight_base"], "1" * 40)
        self.assertEqual(f["preflight_sha256"], "f" * 64)
        self.assertEqual(f["preflight_recalibration"], "completed")
        self.assertEqual(f["preflight_recalibration_commit"], "a" * 40)
        f = rp._parse_receipt_fields(rc.receipt_text(d, "1" * 40, ev, None, "x"))
        self.assertEqual(f["preflight_recalibration"], "not required")
        self.assertLessEqual(len(rc.receipt_text(d, "1" * 40, ev, sweep, "x").splitlines()), 40)


class PlanOrder(unittest.TestCase):
    """The plan's decisions with the repository reads stubbed: each gate stops the chain."""

    def run_plan(self, *, tagged=False, claim=(), ci=(), sweep=({"commit": "a" * 40, "evidence_commit": "b" * 40,
                 "bundle": "s.tar.gz", "sha256": "9" * 64}, [], False), row=True, started=(), markers=(),
                 ready=None, deploy_runs=()):
        def tag(repo, name):
            if name == "v0.5.33":
                return "1" * 40
            if name in ("v0.5.34", "py-0.5.34"):
                return "2" * 40 if tagged else None
            if name == "ready/bench-release-preflight":
                return ready
            return "3" * 40 if name in markers else None

        def api(path):
            assert "deploy.yml/runs" in path, path
            return {"workflow_runs": list(deploy_runs)}

        def git(repo, *args, **kw):
            r = mock.Mock(returncode=0, stdout="4" * 40 + "\n")
            return r

        with mock.patch.object(rc, "git", git), \
             mock.patch.object(rc, "show", lambda repo, ref, path, binary=False: DECL), \
             mock.patch.object(rc, "remote_tag", tag), \
             mock.patch.object(rp, "_release_inventory", lambda repo: ([((0, 5, 33), "v0.5.33", "1" * 40)], set())), \
             mock.patch.object(rp, "_pinned_release_claim", lambda *a: list(claim)), \
             mock.patch.object(rc, "ci_problems", lambda d, s, api: list(ci)), \
             mock.patch.object(rc, "sweep_evidence", lambda repo, d: sweep), \
             mock.patch.object(rc, "queue_row", lambda repo, ref, d: row), \
             mock.patch.object(rc, "preflight_attempts", lambda repo, d: list(started)):
            return rc.plan(Path("."), "o/r", api=api)

    def test_each_gate_in_turn(self):
        self.assertEqual(self.run_plan(tagged=True).action, "none")
        self.assertEqual(self.run_plan(claim=["has needs_louis"]).action, "blocked")
        self.assertEqual(self.run_plan(ci=["check 'Test' is queued"]).action, "wait")
        self.assertEqual(self.run_plan(sweep=(None, ["no evidence yet"], False)).action, "wait")
        # an adopting, VOID, stale or unreadable sweep stops the chain loudly (C3)
        self.assertEqual(self.run_plan(sweep=(None, ["THE CHOICE at 10 threads: 8"], True)).action, "blocked")
        with mock.patch.object(rc, "parse_declaration", lambda t: rc.Declaration("0.5.34", "release-0-5-34", CAND, "v0.5.33", "patch", "", 7)), \
             mock.patch.object(rp, "_changed_paths", lambda *a: ["src/cells.rs"]):
            self.assertEqual(self.run_plan().action, "blocked")
        self.assertEqual(self.run_plan(row=False).action, "blocked")
        self.assertEqual(self.run_plan().action, "ready-preflight")
        # signalled: the ready tag is at the marker's commit
        self.assertEqual(self.run_plan(markers=("chain/0.5.34/preflight",), ready="3" * 40).action, "wait")
        # the marker went up but the signal did not land: stop, never wait in silence (C3)
        stuck = self.run_plan(markers=("chain/0.5.34/preflight",), ready="9" * 40)
        self.assertEqual(stuck.action, "blocked")
        self.assertIn("the signal failed", stuck.reasons[0])
        running = rc.Attempt("receipts/bench-release-preflight/x", {"args": f"{CAND} v0.5.33"}, None, None)
        self.assertEqual(self.run_plan(started=[running]).action, "wait")
        done = rc.Attempt("receipts/bench-release-preflight/x", {"args": f"{CAND} v0.5.33", "started_at": "2026-12-18T01:00:00Z"},
                          {"evidence_commit": "e" * 40, "bundle": "b.tar.gz", "sha256": "f" * 64, "outcome": "VALID PASS"}, {})
        p = self.run_plan(started=[done])
        self.assertEqual(p.action, "release")
        self.assertEqual(p.receipt_path, "frontier/deltas/2026-12-18-release-0-5-34-chain-receipt.md")
        deploy = ("chain/0.5.34/deploy",)
        running = [{"id": 5, "status": "in_progress", "conclusion": None}]
        self.assertEqual(self.run_plan(started=[done], markers=deploy, deploy_runs=running).action, "wait")
        for runs in ([{"id": 5, "status": "completed", "conclusion": "failure"}], []):
            p = self.run_plan(started=[done], markers=deploy, deploy_runs=runs)
            self.assertEqual(p.action, "blocked", runs)
            self.assertIn("not tagged", p.reasons[0])
        undated = rc.Attempt(done.path, {"args": f"{CAND} v0.5.33"}, done.evidence, {})
        self.assertEqual(self.run_plan(started=[undated]).action, "blocked")



class VerifyWithReceipt(unittest.TestCase):
    """The chain's own receipt, committed locally on master, satisfies Deploy Release's
    verifier exactly as an agent's does; master on origin is untouched until the push."""

    def test_the_chain_receipt_is_what_verify_reads(self):
        import shutil
        import tempfile
        import test_release_preflight as trp

        tmp = Path(tempfile.mkdtemp(prefix="mibz2-chain-test-"))
        try:
            repo = trp.ScratchRepo(tmp)
            repo.write("src/open/dense.rs", "// fixed open dense\n")
            cand = repo.commit("perf(open): remove dense prescan")
            rows = trp.make_paired_rows(wall_ratios={("wikidata", 8): 0.975})
            tar_bytes, digest = trp.build_tarball_bytes(rows=rows, candidate_sha=cand, base_sha=repo.v0517_sha)
            ev_commit, _ = repo.publish_evidence("release-preflight/20261218T010000Z.tar.gz", tar_bytes)
            trp.git(repo.work, "fetch", "-q", "origin", "+refs/heads/*:refs/remotes/origin/*", "+refs/tags/*:refs/tags/*")
            master = trp.git(repo.work, "rev-parse", "origin/master").strip()
            decl = rc.parse_declaration(DECL.replace(CAND, cand).replace("0.5.34", "0.5.18").replace("0-5-34", "0-5-18")
                                        .replace("v0.5.33", "v0.5.17").replace('sweep = "bench-recalibrate-0534"', 'sweep = ""'))
            ev = {"evidence_commit": ev_commit, "bundle": "release-preflight/20261218T010000Z.tar.gz", "sha256": digest}
            sweep = {"commit": cand, "evidence_commit": ev_commit, "bundle": "recalibrate/x.tar.gz", "sha256": "9" * 64}
            p = rc.Plan("release", [], decl, master,
                        rc.receipt_text(decl, repo.v0517_sha, ev, sweep, "x"),
                        "frontier/deltas/2026-12-18-release-0-5-18-chain-receipt.md")
            res = rc.verify_with_receipt(repo.work, p)
            self.assertTrue(res["allowed"], res)
            self.assertEqual(res["candidate_sha"], cand)
            self.assertEqual(trp.git(repo.origin, "rev-parse", "master").strip(), master)
            # a failed preflight earns no release
            bad_rows = trp.make_paired_rows(wall_ratios={("wikidata", 8): 1.08})
            tar2, dig2 = trp.build_tarball_bytes(rows=bad_rows, candidate_sha=cand, base_sha=repo.v0517_sha)
            ev2, _ = repo.publish_evidence("release-preflight/20261218T020000Z.tar.gz", tar2)
            trp.git(repo.work, "fetch", "-q", "origin", "+refs/heads/*:refs/remotes/origin/*")
            ev = {"evidence_commit": ev2, "bundle": "release-preflight/20261218T020000Z.tar.gz", "sha256": dig2}
            p.receipt = rc.receipt_text(decl, repo.v0517_sha, ev, sweep, "y")
            p.receipt_path = "frontier/deltas/2026-12-18-release-0-5-18-chain-receipt-2.md"
            self.assertFalse(rc.verify_with_receipt(repo.work, p)["allowed"])
        finally:
            shutil.rmtree(tmp, ignore_errors=True)


class CreateOnlyMarker(unittest.TestCase):
    """A plain push of a tag already at the same commit succeeds; the marker must not (C2)."""

    def test_the_marker_is_created_once_and_never_again(self):
        with tempfile.TemporaryDirectory() as t:
            root = Path(t)
            subprocess.run(["git", "init", "-q", "--bare", str(root / "o.git")], check=True)
            subprocess.run(["git", "init", "-q", str(root / "c")], check=True)
            c = root / "c"
            for k, v in (("user.name", "T"), ("user.email", "t@example.com")):
                subprocess.run(["git", "config", k, v], cwd=c, check=True)
            subprocess.run(["git", "remote", "add", "origin", str(root / "o.git")], cwd=c, check=True)
            for n in ("one", "two"):
                subprocess.run(["git", "commit", "-q", "--allow-empty", "-m", n], cwd=c, check=True)
            one = subprocess.check_output(["git", "rev-parse", "HEAD~1"], cwd=c, text=True).strip()
            two = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=c, text=True).strip()
            rc.create_marker(c, "chain/0.5.34/deploy", one)
            with self.assertRaisesRegex(rc.ChainError, "was not created"):
                rc.create_marker(c, "chain/0.5.34/deploy", one)  # same commit: up to date, refused
            with self.assertRaisesRegex(rc.ChainError, "was not created"):
                rc.create_marker(c, "chain/0.5.34/deploy", two)  # another commit: rejected
            got = subprocess.check_output(["git", "ls-remote", "origin", "refs/tags/chain/0.5.34/deploy"], cwd=c, text=True)
            self.assertTrue(got.startswith(one))


if __name__ == "__main__":
    unittest.main()
