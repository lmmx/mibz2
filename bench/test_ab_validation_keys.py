#!/usr/bin/env python3
"""Content-addressed recipe validation: keys, reuse, live-only, manifests and the stale-key catch."""

import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import tempfile
import unittest
from unittest import mock

import ab_recipe_ci as ci

JUST = (
    "validate-bench-a:\n    python3 -B research/a/validate.py\n"
    "validate-bench-b:\n    just helper\n"
    "validate-bench-dead:\n    python3 -B research/dead/validate.py\n"
    "helper:\n    python3 -B research/b/validate.py\n"
)
QUEUE = "bench-a    master    expect=1m\nbench-b    master    expect=1m\n# bench-dead    master\n"
SPEC = {
    "version": 1,
    "shared": ["examples/ab.rs", "Cargo.lock"],
    "recipes": {
        "bench-a": {"paths": ["research/a"], "builds": False},
        "bench-b": {"paths": ["research/b"], "builds": True},
        "bench-dead": {"paths": ["research/dead"], "builds": False},
    },
}


class Keys(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.root = Path(t.name, "repo")
        self.root.mkdir()
        self.tmp = Path(t.name)
        self.git("init", "-q", "-b", "master")
        self.git("config", "user.name", "T")
        self.git("config", "user.email", "t@example.com")
        self.put("Justfile", JUST)
        self.put("bench/workstation-queue.txt", QUEUE)
        self.put("bench/ab-validation-inputs.json", json.dumps(SPEC))
        for path in ("research/a/validate.py", "research/b/validate.py", "research/dead/validate.py",
                     "examples/ab.rs", "Cargo.lock", "src/lib.rs", "docs/index.md", "research/other/x.md"):
            self.put(path, path + "\n")
        self.commit("base")

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root, text=True).strip()

    def put(self, path, text):
        target = self.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)

    def commit(self, message):
        self.git("add", "-A")
        self.git("commit", "-qm", message)
        return self.git("rev-parse", "HEAD")

    def keys(self, pin="HEAD"):
        return {n: ci.validation_key(self.root, pin, n)[0] for n in ("bench-a", "bench-b", "bench-dead")}

    def changed(self, **edits):
        before = self.keys()
        for path, text in edits.items():
            self.put(path.replace("__", "/"), text)
        self.commit("edit")
        after = self.keys()
        return {n for n in before if before[n] != after[n]}

    def test_only_recipes_with_a_live_row_are_validated(self):
        self.assertEqual(ci.live_validators(self.root, "HEAD"), ["bench-a", "bench-b"])

    def test_docs_only_change_moves_no_key(self):
        self.assertEqual(self.changed(docs__index_md="new\n"), set())
        self.assertEqual(self.changed(research__other__x_md="new\n"), set())

    def test_declared_inputs_move_only_their_recipe(self):
        before = self.keys()
        self.put("research/a/validate.py", "changed\n")
        self.commit("a")
        after = self.keys()
        self.assertEqual({n for n in before if before[n] != after[n]}, {"bench-a"})

    def test_shared_tooling_moves_every_recipe(self):
        before = self.keys()
        self.put("examples/ab.rs", "changed\n")
        self.commit("ab")
        after = self.keys()
        self.assertEqual({n for n in before if before[n] != after[n]}, set(before))

    def test_src_moves_only_recipes_that_build(self):
        before = self.keys()
        self.put("src/lib.rs", "changed\n")
        self.commit("src")
        after = self.keys()
        self.assertEqual({n for n in before if before[n] != after[n]}, {"bench-b"})

    def test_a_queue_row_moves_only_its_recipe(self):
        before = self.keys()
        self.put("bench/workstation-queue.txt", QUEUE + "bench-a    master    args=x\n")
        self.commit("row")
        after = self.keys()
        self.assertEqual({n for n in before if before[n] != after[n]}, {"bench-a"})

    def test_a_called_recipe_is_part_of_the_definition(self):
        before = self.keys()
        self.put("Justfile", JUST.replace("python3 -B research/b/validate.py", "python3 -B research/b/validate.py --strict"))
        self.commit("helper")
        after = self.keys()
        self.assertEqual({n for n in before if before[n] != after[n]}, {"bench-b"})

    def test_a_recipe_without_an_entry_gets_the_conservative_static_key(self):
        self.put("bench/ab-validation-inputs.json", json.dumps(dict(SPEC, recipes={})))
        self.commit("no entries")
        before = self.keys()
        for path, moved in (("docs/index.md", False), ("src/lib.rs", True), ("bench/other.py", True),
                            ("research/a/validate.py", True), ("Cargo.lock", True)):
            self.put(path, "changed\n")
            self.commit(path)
            after = self.keys()
            self.assertEqual(after["bench-a"] != before["bench-a"], moved, path)
            before = after
        self.put("bench/workstation-queue.txt", QUEUE + "bench-b    master    args=x\n")
        self.commit("row")
        after = self.keys()
        self.assertEqual(after["bench-a"], before["bench-a"])
        self.assertNotEqual(after["bench-b"], before["bench-b"])

    def test_a_squash_merge_of_an_up_to_date_pr_is_all_cache_hits(self):
        """The squash commit has the PR head's tree and a different sha, parent and message: every key
        matches, so the default-branch run plans nothing and the manifest records only reuse."""
        self.git("checkout", "-q", "-b", "pr")
        self.put("research/a/validate.py", "pr change\n")
        self.put("bench/workstation-queue.txt", QUEUE + "bench-a    master    args=x\n")
        head = self.commit("pr head")
        store, legs = self.tmp / "store", self.tmp / "legs"
        legs.mkdir()
        for name in ("bench-a", "bench-b"):
            (legs / f"{name}.json").write_text(json.dumps(self.leg(name)))
        self.assertTrue(ci.aggregate(self.root, store, legs, False, "o/r"))
        self.git("checkout", "-q", "master")
        self.git("merge", "--squash", "pr")
        self.git("commit", "-qm", "squash of the PR (#1)")
        squash = self.git("rev-parse", "HEAD")
        self.assertNotEqual(squash, head)
        self.assertEqual(self.git("rev-parse", f"{squash}^{{tree}}"), self.git("rev-parse", f"{head}^{{tree}}"))
        self.assertEqual(self.keys(squash), self.keys(head))
        planned = ci.plan(self.root, store, False)
        self.assertEqual((planned["todo"], planned["reused"]), ([], ["bench-a", "bench-b"]))
        self.assertTrue(ci.aggregate(self.root, store, legs.parent / "none", False, "o/r"))
        manifest = json.loads((store / "manifests" / f"{squash}.json").read_text())
        self.assertTrue(all(r["reused"] for r in manifest["recipes"].values()))
        self.assertIsNone(ci.manifest_refusal(self.root, squash, "bench-a", lambda: manifest))

    def test_manifest_gate(self):
        pin = self.git("rev-parse", "HEAD")
        key = ci.validation_key(self.root, pin, "bench-a")[0]
        manifest = {"commit": pin, "recipes": {"bench-a": {"key": key, "status": "passed"}}}
        gate = lambda m, recipe="bench-a", at=pin: ci.manifest_refusal(self.root, at, recipe, lambda: m)
        self.assertIsNone(gate(manifest))
        self.assertIn("wrote no manifest", gate(None))
        self.assertIn("wrote no manifest", gate(dict(manifest, commit="0" * 40)))
        self.assertIn("not the key", gate({"commit": pin, "recipes": {"bench-a": {"key": "x" * 64, "status": "passed"}}}))
        self.assertIn("does not show", gate({"commit": pin, "recipes": {"bench-a": {"key": key, "status": "failed"}}}))
        self.assertIn("no live row", gate(manifest, "bench-dead"))
        # a commit that predates the inputs file keeps the check-run gate alone
        self.git("rm", "-q", "bench/ab-validation-inputs.json")
        self.git("commit", "-qm", "no inputs")
        self.assertIsNone(ci.manifest_refusal(self.root, "HEAD", "bench-dead", lambda: None))

    def test_plan_reuses_a_stored_pass_and_a_full_run_does_not(self):
        store = self.tmp / "store"
        key = ci.validation_key(self.root, "HEAD", "bench-a")[0]
        self.assertEqual(ci.plan(self.root, store, False)["todo"], ["bench-a", "bench-b"])
        (store / "passed" / "bench-a").mkdir(parents=True)
        (store / "passed" / "bench-a" / f"{key}.json").write_text(json.dumps({"recipe": "bench-a", "key": key}))
        planned = ci.plan(self.root, store, False)
        self.assertEqual((planned["todo"], planned["reused"]), (["bench-b"], ["bench-a"]))
        self.assertEqual(ci.plan(self.root, store, True)["todo"], ["bench-a", "bench-b"])

    def leg(self, name, status="passed", **more):
        pin = self.git("rev-parse", "HEAD")
        return dict(recipe=name, key=ci.validation_key(self.root, pin, name)[0], commit=pin, status=status,
                    uncovered=[], tail="", run_id="7", run_url="https://example/run/7", **more)

    def test_aggregate_writes_keys_and_the_manifest_and_records_reuse(self):
        store, legs = self.tmp / "store", self.tmp / "legs"
        legs.mkdir()
        (legs / "a.json").write_text(json.dumps(self.leg("bench-a")))
        (legs / "b.json").write_text(json.dumps(self.leg("bench-b")))
        self.assertTrue(ci.aggregate(self.root, store, legs, False, "o/r"))
        pin = self.git("rev-parse", "HEAD")
        manifest = json.loads((store / "manifests" / f"{pin}.json").read_text())
        self.assertEqual(sorted(manifest["recipes"]), ["bench-a", "bench-b"])
        self.assertEqual(manifest["skipped"], ["bench-dead"])
        self.assertFalse(manifest["recipes"]["bench-a"]["reused"])
        # the next commit changes only a: b is reused, with the run that validated its key
        self.put("research/a/validate.py", "changed\n")
        self.commit("a")
        pin2 = self.git("rev-parse", "HEAD")
        planned = ci.plan(self.root, store, False)
        self.assertEqual((planned["todo"], planned["reused"]), (["bench-a"], ["bench-b"]))
        (legs / "a.json").write_text(json.dumps(self.leg("bench-a")))
        (legs / "b.json").unlink()
        self.assertTrue(ci.aggregate(self.root, store, legs, False, "o/r"))
        manifest = json.loads((store / "manifests" / f"{pin2}.json").read_text())
        self.assertTrue(manifest["recipes"]["bench-b"]["reused"])
        self.assertEqual(manifest["recipes"]["bench-b"]["validated_by"], "https://example/run/7")
        # a leg that failed leaves no manifest
        self.put("research/a/validate.py", "changed again\n")
        pin3 = self.commit("a again")
        (legs / "a.json").write_text(json.dumps(self.leg("bench-a", "failed")))
        self.assertFalse(ci.aggregate(self.root, store, legs, False, "o/r"))
        self.assertFalse((store / "manifests" / f"{pin3}.json").exists())

    def test_the_daily_run_catches_a_stale_key_and_names_the_input(self):
        """A validator read research/shared/data.txt, which no entry declared; it changed, the key
        did not move, the stored pass was reused, and the full run fails and names it."""
        store, legs = self.tmp / "store", self.tmp / "legs"
        legs.mkdir()
        key = ci.validation_key(self.root, "HEAD", "bench-a")[0]
        (store / "passed" / "bench-a").mkdir(parents=True)
        (store / "passed" / "bench-a" / f"{key}.json").write_text(json.dumps({"recipe": "bench-a", "key": key, "run_url": "https://example/run/1"}))
        (legs / "a.json").write_text(json.dumps(dict(self.leg("bench-a", "uncovered"), uncovered=["research/shared/data.txt"])))
        (legs / "b.json").write_text(json.dumps(self.leg("bench-b")))
        issues = []
        with mock.patch.object(ci, "open_issue", lambda repo, title, body: issues.append((title, body))):
            self.assertFalse(ci.aggregate(self.root, store, legs, True, "o/r"))
        self.assertEqual(len(issues), 1)  # one issue per run, however many recipes
        self.assertIn("bench-a", issues[0][0])
        self.assertIn("research/shared/data.txt", issues[0][1])
        self.assertIn("https://example/run/1", issues[0][1])

    @unittest.skipUnless(shutil.which("strace") and shutil.which("just"), "needs strace and just")
    def test_trace_sees_an_undeclared_read(self):
        self.put("research/a/validate.py", "from pathlib import Path\nPath('research/shared/data.txt').read_text()\n")
        self.put("research/shared/data.txt", "x\n")
        self.commit("reads shared")
        status, reads, builds, _ = ci.run_traced(self.root, "bench-a")
        self.assertEqual(status, "passed")
        self.assertIn("research/shared/data.txt", reads)
        spec = ci.inputs_spec(self.root, "HEAD")
        self.assertEqual(ci.uncovered_reads(reads, builds, spec, spec["recipes"]["bench-a"]), ["research/shared/data.txt"])

    # ---- paths that INPUTS lists as unread --------------------------------------------------------

    UNREAD = ["bench/chain.toml", "bench/records", "research/other/page.json"]

    def with_unread(self, unread=UNREAD, **recipes):
        self.put("bench/ab-validation-inputs.json", json.dumps(
            dict(SPEC, unread=list(unread), recipes={**SPEC["recipes"], **recipes})))
        self.put("bench/chain.toml", "armed = 1\n")
        self.put("bench/records/0.1/meta.json", "{}\n")
        self.put("bench/records.py", "\n")
        return self.commit("unread paths")

    def moved(self, path, text):
        before = self.keys()
        if text is None:
            self.git("rm", "-q", path)
        else:
            self.put(path, text)
        self.commit(path)
        after = self.keys()
        return {n for n in before if before[n] != after[n]}

    def test_an_unread_path_moves_no_key_and_everything_else_in_bench_moves_all(self):
        self.with_unread()
        everything = {"bench-a", "bench-b", "bench-dead"}
        self.assertEqual(self.moved("bench/chain.toml", "armed = 2\n"), set())  # #3999's diff
        self.assertEqual(self.moved("bench/records/0.2/runs.jsonl", "{}\n"), set())  # a History record
        for path in ("bench/records.py", "bench/chain.toml.bak", "bench/records-x4/meta.json", "bench/new.toml",
                     "bench/sub/chain.toml", "bench/ab-validation-inputs.json"):
            text = json.dumps(dict(SPEC, unread=self.UNREAD[:2])) if path == ci.INPUTS else "changed\n"
            self.assertEqual(self.moved(path, text), everything, path)
        # its name shows in a listing of bench/, which no run is refused for
        self.assertEqual(self.moved("bench/chain.toml", None), everything)

    def test_a_pin_from_before_the_list_keeps_the_key_of_its_manifest(self):
        old = {n: ci.validation_key(self.root, "HEAD", n)[1] for n in self.keys()}
        for parts in old.values():
            self.assertNotIn("listed", parts)
            listing = self.git("ls-tree", "-r", "HEAD", "--", "bench").splitlines()
            self.assertEqual(parts["bench"], ci._sha("\n".join(l for l in listing if not l.endswith("\t" + ci.QUEUE))))
        self.put("bench/chain.toml", "x\n")
        self.commit("chain")
        self.assertEqual(self.moved("bench/chain.toml", "y\n"), {"bench-a", "bench-b", "bench-dead"})

    def test_a_listed_directory_moves_every_key_by_its_names_alone(self):
        self.put("tools/x.py", "\n")
        self.put("bench/ab-validation-inputs.json", json.dumps(dict(SPEC, listed=["tools"])))
        self.commit("listed")
        self.assertEqual(self.moved("tools/x.py", "changed\n"), set())
        self.assertEqual(self.moved("tools/y.py", "\n"), {"bench-a", "bench-b", "bench-dead"})
        spec, entry = ci.inputs_spec(self.root, "HEAD"), SPEC["recipes"]["bench-a"]
        self.assertEqual(ci.uncovered_reads({"tools", "tools/x.py"}, False, spec, entry), ["tools/x.py"])

    def leg_of(self, script, commit=True):
        """bench-a's leg in CI (not the daily run), its validator running this shell script."""
        self.put("research/a/validate.py", f"import subprocess\nsubprocess.run(['bash', '-c', {script!r}])\n")
        self.commit("validator")
        out = self.tmp / "leg.json"
        with mock.patch.dict(os.environ, {"FULL": "false", "AB_REQUIRE_TRACE": "1"}):
            ok = ci.validate_one(self.root, "bench-a", out)
        leg = json.loads(out.read_text())
        self.assertEqual(ok, leg["status"] == "passed")
        return leg

    @unittest.skipUnless(shutil.which("strace") and shutil.which("just"), "needs strace and just")
    def test_a_run_that_touches_an_unread_path_is_refused(self):
        self.with_unread()
        pin = self.git("rev-parse", "HEAD")
        copy = self.tmp / "copy"
        for script, wrong in (
            ("cat bench/chain.toml", ["bench/chain.toml"]),
            ("cd bench && cat chain.toml", ["bench/chain.toml"]),
            ("ln -s ../bench/chain.toml research/link; cat research/link; rm research/link", ["bench/chain.toml"]),
            ("ls bench/records", ["bench/records"]),
            ("find bench -name nothing", ["bench/records"]),
            ("test -e bench/records/9.9/meta.json", ["bench/records"]),  # a record that is not there yet
            (f"cp -r bench {copy}1", self.UNREAD[:2]),  # as bench-worker-kernel-stack-i9 copied the checkout
            ("git show HEAD:bench/chain.toml", ["bench/chain.toml"]),
            ("git grep -q armed HEAD", self.UNREAD),
            ("git grep -q armed HEAD -- bench", self.UNREAD[:2]),
            (f"git worktree add -q --detach {copy}2; cat {copy}2/Justfile", self.UNREAD),  # which commit, unsaid
            (f"git worktree add -q --detach {copy}3 $(git rev-parse HEAD); cd {copy}3/bench; cat chain.toml", ["bench/chain.toml"]),
            (f"cd .. && git -C repo worktree add -q --detach copy4 HEAD", self.UNREAD),  # where, unsaid
            ("git archive HEAD | cat > /dev/null", self.UNREAD),
            ("git config -f bench/chain.toml -l", ["bench/chain.toml"]),
            ("printf -- '--- a/bench/chain.toml\\n+++ b/bench/chain.toml\\n@@ -1 +1 @@\\n-armed = 1\\n+x\\n' | git apply --check",
             ["bench/chain.toml"]),
            ("git -c alias.x='!cat bench/chain.toml' x", self.UNREAD),
            # found in review: each passed, and stored a pass, where the next commit's run would fail
            ("! git rev-parse -q --verify HEAD:bench/records/0.2/meta.json", ["bench/records"]),
            (f'test "$(git rev-parse HEAD:bench/chain.toml)" = "$(git rev-parse {pin}:bench/chain.toml)"', ["bench/chain.toml"]),
            ("! git cat-file -e HEAD:bench/records/0.2/meta.json", ["bench/records"]),
            (f"git -C bench diff --quiet {pin} HEAD -- records/0.1/meta.json", ["bench/records"]),
            ("cd bench && python3 -c \"import os; os.access('records/0.2/meta.json', 0)\"", ["bench/records"]),
            ('ln -s "$PWD/bench" L; stat L/chain.toml; rm L', self.UNREAD[:2]),
            ("ln -s ../bench research/L; stat research/L/chain.toml; rm research/L", self.UNREAD[:2]),
            ("cd research && ln -s .. L && cat L/bench/chain.toml; rm L", self.UNREAD),
            ("mv bench b; cat b/chain.toml; mv b bench", self.UNREAD[:2]),
            ("git grep -q -f bench/chain.toml HEAD -- src", self.UNREAD),
            (f'git -C "$PWD/bench/records" diff --quiet {pin} HEAD -- 0.1/meta.json', ["bench/records"]),
            ("git -C bench/records status", ["bench/records"]),
            ("GIT_EXTERNAL_DIFF='cat bench/chain.toml #' git diff HEAD~1 -- research/a", ["bench/chain.toml"]),
        ):
            with self.subTest(script=script):
                leg = self.leg_of(script)
                self.assertEqual((leg["status"], [u for u in leg["uncovered"] if u in self.UNREAD]), ("uncovered", wrong))
        for script in (
            "ls bench", "cat bench/records.py", "git status --porcelain", "git rev-parse HEAD:src HEAD",
            "ln -s ../src research/L; ls research/L; rm research/L", "touch x; mv x y; rm y", "git show HEAD:bench/records.py",
            f"git worktree add -q --detach {copy}5 {pin}; cat {copy}5/bench/chain.toml",  # another, fixed commit
            f"git worktree add -q --detach {copy}6 $(git rev-parse HEAD); cat {copy}6/bench/records.py",
            f"git archive {pin} bench | tar -t > /dev/null",
            f"git diff --quiet {pin} HEAD -- src Cargo.lock",
        ):
            with self.subTest(script=script):
                self.assertEqual(self.leg_of(script)["status"], "passed")

    @unittest.skipUnless(shutil.which("strace") and shutil.which("just"), "needs strace and just")
    def test_a_release_row_that_names_its_candidate_by_commit_is_not_refused(self):
        """The History recipes' own code: today's rows name tags, which take another way through it."""
        self.with_unread()
        pin = self.git("rev-parse", "HEAD")
        self.git("tag", "v0.5.36")
        self.git("update-ref", "refs/remotes/origin/master", pin)
        for name in (pin, "v0.5.36"):
            leg = self.leg_of("python3 -c \"import sys; from pathlib import Path; sys.path.insert(0, sys.argv[1]); "
                              "import release_plan_validate as r; assert r.resolve(Path('.'), sys.argv[2]) == sys.argv[3]\" "
                              f"'{Path(__file__).resolve().parent}' {name} {pin} && touch {self.tmp}/{name}")
            self.assertEqual((leg["status"], leg["uncovered"]), ("passed", []))
            self.assertTrue((self.tmp / name).exists(), "resolve() answered")

    @unittest.skipUnless(shutil.which("strace") and shutil.which("just"), "needs strace and just")
    def test_a_recipes_own_entry_can_take_an_unread_path_as_its_input(self):
        self.with_unread(**{"bench-a": {"paths": ["research/a", "bench/chain.toml"], "builds": False}})
        self.assertEqual(self.moved("bench/chain.toml", "armed = 2\n"), {"bench-a"})
        self.assertEqual(self.leg_of("cat bench/chain.toml")["status"], "passed")
        self.assertEqual(self.leg_of("ls bench/records")["uncovered"], ["bench/records"])

    def test_a_git_command_reads_every_unread_path_unless_its_arguments_say_otherwise(self):
        head, other, every = "a" * 40, "b" * 40, set(self.UNREAD)
        for command, touched in (
            (f"cat-file -e {head}^{{commit}}", set()), ("rev-parse HEAD", set()), ("fetch -q origin master", set()),
            (f"diff --quiet {other} HEAD -- src bench/records.py", set()),
            (f"diff --quiet {other} HEAD", every), (f"diff --quiet {other}", every),
            ("diff --quiet HEAD -- bench", {"bench/chain.toml", "bench/records"}),
            ("diff --quiet HEAD -- .", every), ("diff --quiet HEAD -- :/", every), ("diff HEAD -- ben*", every),
            ("diff --quiet HEAD -- bench/records/0.1/meta.json", {"bench/records"}),
            ("-C bench show HEAD:chain.toml", {"bench/chain.toml"}), ("show HEAD:./chain.toml", every),
            (f"show {head}:examples/ab.rs", set()), ("show HEAD", every), ("show HEAD:", every),
            (f"-C /x checkout -q {other} -- examples/ab.rs", set()), ("checkout master", every),
            (f"worktree add -q --detach /x {other}", set()), ("worktree add -q /x v0.5.35", set()),
            (f"worktree add -q --detach /x {head}", every), ("worktree add /x HEAD", every),
            ("worktree remove --force /x", set()), ("ls-files", every),
            (f"archive {other} src bench", set()), (f"archive {head} src", every), ("archive master", every),
            (f"show {other} {head}", every), (f"log {other}", every), (f"ls-tree -r {other}", set()),
            # an object's name, or whether it exists, tells of the content
            ("rev-parse HEAD:bench/chain.toml", {"bench/chain.toml"}), ("rev-parse HEAD:src", set()),
            ("rev-parse HEAD^{tree}", every), ("rev-parse HEAD:", every), ("rev-parse HEAD:bench", {"bench/chain.toml", "bench/records"}),
            ("rev-parse -q --verify refs/tags/v0.5.36^{commit}", set()), ("rev-parse --stdin", every),
            ("cat-file -e HEAD:bench/records/0.2/x", {"bench/records"}), (f"cat-file -e {other}", every),
            ("cat-file -p HEAD:src/lib.rs", set()), ("cat-file -p HEAD", every), ("cat-file --batch-check", every),
            ("rev-list -1 HEAD -- bench/chain.toml", {"bench/chain.toml"}), ("rev-list -1 HEAD bench/chain.toml", {"bench/chain.toml"}),
            ("rev-list -1 HEAD ben*", every), ("rev-list --objects HEAD", every), ("rev-list --count HEAD", set()),
            ("merge-base --is-ancestor HEAD origin/master", set()),
            ("config --blob=HEAD:bench/chain.toml -l", every), ("config --blob HEAD:bench/chain.toml -l", every),
            ("apply --cached --check /p", every), ("apply --check /p", set()), ("update-index --add bench/x", every),
            # names that are not in their shortest form, or start below the root
            ("diff --quiet HEAD -- bench/.", {"bench/chain.toml", "bench/records"}),
            ("diff --quiet HEAD -- bench//chain.toml", {"bench/chain.toml"}), ("diff --quiet HEAD -- bench/./chain.toml", {"bench/chain.toml"}),
            ("-C bench diff --quiet HEAD -- records/0.1/meta.json", {"bench/records"}),
            ("-C research diff --quiet HEAD -- other", {"research/other/page.json"}),
            ("archive --prefix v0.5.36 HEAD", every), ("archive --prefix=x/ v0.5.36", set()), ("archive --prefix=v0.5.36 HEAD", every),
            # what the validators ask, in rows of other kinds than today's
            ("rev-parse --is-shallow-repository", set()), ("fetch -q --no-tags --depth=1 origin " + other, set()),
            ("rev-list -n 1 v0.5.36", set()), ("log -1 --format=%T HEAD", every),
            ("symbolic-ref --quiet --short HEAD", set()), ("tag -l v*", set()), ("tag v1", set()),
            ("grep -f bench/chain.toml HEAD -- src", every), ("grep -q armed HEAD -- src", set()),
            ("-c diff.external=x diff HEAD -- src", every), ("-c user.name=x diff HEAD -- src", set()), ("--exec-path=/x status", every),
            ("archive -o v1.2 HEAD", every), ("archive --format=tar v1.2.3 bench", set()), ("clone . /x", every), ("stash", every), ("unheard-of", every),
        ):
            self.assertEqual(ci._git_touches(command.split(), head, self.UNREAD), touched, command)

    def test_the_real_list_names_existing_paths_that_only_bench_or_research_hold(self):
        root = Path(__file__).resolve().parents[1]
        spec = json.loads((root / ci.INPUTS).read_text())
        for path in spec["unread"]:
            self.assertTrue((root / path).exists(), path)
            self.assertRegex(path, r"^(bench|research)/")
            self.assertFalse(ci._within(path, spec["shared"]) or any(ci._within(s, [path]) for s in spec["shared"]), path)

    def test_the_daily_issue_is_filed_however_many_files_a_validator_read(self):
        """The daily runs of 22 to 24 December 2026 failed here on one long argument, and filed nothing."""
        gh, said = self.tmp / "gh", self.tmp / "said"
        gh.write_text(f"#!/bin/sh\necho \"$@\" > {said}\ncat >> {said}\n")
        gh.chmod(gh.stat().st_mode | stat.S_IXUSR)
        result = {"uncovered": [f"docs/{n:05}/a-file-with-a-long-name.md" for n in range(9000)], "tail": "t", "run_url": "u"}
        with mock.patch.dict(os.environ, {"GH": str(gh)}):
            os.environ.pop("AB_ISSUE_DRY", None)
            ci.open_issue("o/r", *ci.stale_report([("bench-a", "k", None, result)]))
        text = said.read_text()
        self.assertIn("docs/00000/a-file", text)
        self.assertIn("and 8960 more", text)
        self.assertLess(len(text), 65536)  # GitHub's limit


if __name__ == "__main__":
    unittest.main()
