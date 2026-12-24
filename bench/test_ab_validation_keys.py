#!/usr/bin/env python3
"""Content-addressed recipe validation: keys, reuse, live-only, manifests and the stale-key catch."""

import json
from pathlib import Path
import shutil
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

    def test_another_recipes_variable_or_recipe_moves_no_key(self):
        """A recipe added elsewhere in the Justfiles, with a variable of its own, is no input here."""
        before = self.keys()
        self.put("Justfile", JUST + "OTHER := 'x'\nunrelated:\n    echo {{OTHER}}\n")
        self.commit("an unrelated recipe and variable")
        self.assertEqual(self.keys(), before)
        # but a variable the validator's own definition references is an input
        self.put("Justfile", JUST.replace("research/a/validate.py", "{{DIR}}/validate.py") + "DIR := 'research/a'\n")
        self.commit("a referenced variable")
        referenced = self.keys()
        self.assertNotEqual(referenced["bench-a"], before["bench-a"])
        self.put("Justfile", JUST.replace("research/a/validate.py", "{{DIR}}/validate.py") + "DIR := 'research/other'\n")
        self.commit("the variable changes")
        self.assertNotEqual(self.keys()["bench-a"], referenced["bench-a"])
        self.assertEqual(self.keys()["bench-b"], referenced["bench-b"])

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


if __name__ == "__main__":
    unittest.main()
