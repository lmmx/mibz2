#!/usr/bin/env python3
"""Release selection regression tests, using actual lightweight and annotated Git tags."""

import contextlib
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from release_scaling import release_label, select_releases


class ReleaseSelection(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.directory = contextlib.chdir(self.tmp.name)
        self.directory.__enter__()
        self.addCleanup(self.directory.__exit__, None, None, None)
        self.git("init", "-q")
        self.git("config", "user.name", "Fixture")
        self.git("config", "user.email", "fixture@example.invalid")
        self.git("commit", "-q", "--allow-empty", "-m", "first")
        self.first = self.git("rev-parse", "HEAD")
        self.git("commit", "-q", "--allow-empty", "-m", "second")
        self.second = self.git("rev-parse", "HEAD")

    def git(self, *args):
        return subprocess.run(
            ["git", *args],
            check=True,
            capture_output=True,
            text=True,
            env={**os.environ, "GIT_CONFIG_NOSYSTEM": "1"},
        ).stdout.strip()

    def tag(self, name, commit=None):
        self.git("tag", name, commit or self.first)

    def test_python_only_latest_and_labels(self):
        self.tag("v0.5.22")
        self.tag("v0.5.23")
        self.tag("py-0.5.24", self.second)
        self.assertEqual(select_releases(), ("py-0.5.24", "v0.5.23"))
        self.assertEqual(release_label("py-0.5.24"), "0.5.24")
        self.assertEqual(release_label("v0.5.23"), "0.5.23")

    def test_matching_annotated_alias_is_one_release(self):
        self.tag("v0.5.23")
        self.tag("py-0.5.23")
        self.git("tag", "-a", "v0.5.24", self.second, "-m", "release")
        self.tag("py-0.5.24", self.second)
        self.assertEqual(select_releases(), ("v0.5.24", "v0.5.23"))
        self.assertEqual(select_releases("py-0.5.24"), ("py-0.5.24", "v0.5.23"))

    def test_numeric_order_and_prerelease_exclusion(self):
        for name in ("v0.5.9", "py-0.5.10", "v0.6.0-rc1", "py-2.0.0rc1", "v-next"):
            self.tag(name)
        self.assertEqual(select_releases(), ("py-0.5.10", "v0.5.9"))

    def test_conflicting_aliases_refuse_automatic_selection(self):
        self.tag("v0.5.23")
        self.tag("v0.5.24")
        self.tag("py-0.5.24", self.second)
        with self.assertRaisesRegex(ValueError, "conflicting"):
            select_releases()

    def test_conflicting_predecessor_refuses_automatic_selection(self):
        self.tag("v0.5.24")
        self.tag("py-0.5.24", self.second)
        self.tag("v0.5.25", self.second)
        with self.assertRaisesRegex(ValueError, "conflicting"):
            select_releases()
        with self.assertRaisesRegex(ValueError, "conflicting"):
            select_releases("v0.5.25")

    def test_unrelated_historical_conflict_does_not_block_newer_releases(self):
        self.tag("v0.5.24")
        self.tag("py-0.5.24", self.second)
        self.tag("v0.5.25")
        self.tag("v0.5.26", self.second)
        self.assertEqual(select_releases(), ("v0.5.26", "v0.5.25"))

    def test_explicit_disambiguated_new_allows_clean_predecessor(self):
        self.tag("v0.5.23")
        self.tag("v0.5.24")
        self.tag("py-0.5.24", self.second)
        self.assertEqual(select_releases("py-0.5.24"), ("py-0.5.24", "v0.5.23"))

    def test_explicit_revisions_preserved_even_with_ambiguous_inventory(self):
        self.tag("v0.5.24")
        self.tag("py-0.5.24", self.second)
        self.assertEqual(select_releases(self.second, self.first), (self.second, self.first))
        self.assertEqual(release_label(self.second), self.second)

    def test_explicit_old_preserved(self):
        self.tag("py-0.5.24", self.second)
        self.assertEqual(select_releases(old=self.first), ("py-0.5.24", self.first))

    def test_no_predecessor_and_missing_inventory_fail(self):
        with self.assertRaisesRegex(ValueError, "no stable"):
            select_releases()
        self.tag("py-0.5.24")
        with self.assertRaisesRegex(ValueError, "no release before"):
            select_releases()
        with self.assertRaisesRegex(ValueError, "provide both revisions"):
            select_releases(self.second)

    def test_cli_error_exits_without_selection(self):
        script = Path(__file__).with_name("release_scaling.py")
        result = subprocess.run(
            ["python3", str(script), "select"],
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(result.stdout, "")
        self.assertIn("no stable", result.stderr)


class Routes(unittest.TestCase):
    def test_pool_and_direct_cells_are_told_apart_by_the_observed_threads(self):
        import json
        import tempfile

        import release_scaling

        pool = "ab ab mibz2-0 mibz2-1 mibz2-scan sampler"
        direct = "ab ab ab ab sampler"
        runs = [
            {
                "corpus": "wikidata-x4",
                "threads": 10,
                "arm": "mibz2-whole",
                "observed_threads": direct,
            },
            {
                "corpus": "wikidata-x4",
                "threads": 10,
                "arm": "mibz2-whole@/old/ab",
                "observed_threads": pool,
            },
            {
                "corpus": "wikidata-x4",
                "threads": 10,
                "arm": "mibz2-whole@/old/ab",
                "observed_threads": pool,
            },
        ]
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl") as f:
            f.write("\n".join(json.dumps(r) for r in runs))
            f.flush()
            text = "\n".join(release_scaling.routes(Path(f.name)))
        self.assertIn("newer release (mibz2-whole): direct, 1 run(s)", text)
        self.assertIn("older release (mibz2-whole): pool, 2 run(s)", text)


if __name__ == "__main__":
    unittest.main()
