#!/usr/bin/env python3
"""The changelog is opt-in: only commits carrying a `Changelog-<Category>:` trailer appear.

The product changelog records what improved for users of mibz2 (performance and resource use,
public API and features, user-visible fixes, compatibility and distribution), never the
development activity behind it. release-plz writes it, and the GitHub release notes (both
release-plz's and `.github/workflows/release-notes.yml`'s) are its version section, so one
config decides both. These tests check that config statically and, when the release-plz binary
is available (CI installs the pinned version), run it on a sandbox history of typical internal
commits, asserting that only the opted-in notes come out.
"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import tempfile
import tomllib
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CONFIG = ROOT / "release-plz.toml"
CATEGORIES = ("Performance", "Feature", "Fix", "Compatibility")

# Subjects in the shape the swarm writes them, every conventional prefix included: none may
# reach the changelog without a trailer.
INTERNAL = [
    "feat(frontier): swarm health observatory (#3236)",
    "fix(frontier): full clone for the health observation (#3241)",
    "docs: record the owner's release direction (#3251)",
    "research(open): OSF out-scratch flat in src behind out-scratch-flat (#3237)",
    "queue: run the CompactFlat src port once at 35f2ffb7 (#3245)",
    "perf(open): an experimental kernel behind a research feature (#3000)",
    "bench(release): 0.5.25 worker recalibration re-pinned (#3256)",
    "ci: cache the moonshot build (#3001)",
    "build: taplo-format the exclude list (#3002)",
    "refactor(frontier): split the brief renderer (#3003)",
    "feat!: a breaking change to frontier tooling (#3004)",
    "frontier(release-0-5-24-a6a): queue §5c and §3.5 (#3283)",
    "journal: record what the swarm measured (#3238)",
]
NOTES = {
    "Performance": "Faster multi-threaded decompression on Wikidata-like data (probe note A).",
    "Compatibility": "The published crate is about 1.9 MB again (probe note B).",
}


def release_plz() -> str | None:
    return os.environ.get("RELEASE_PLZ") or shutil.which("release-plz")


class Static(unittest.TestCase):
    def setUp(self) -> None:
        self.cfg = tomllib.loads(CONFIG.read_text())["changelog"]

    def test_every_parser_is_a_trailer_opt_in_then_skip_everything(self) -> None:
        parsers = self.cfg["commit_parsers"]
        *groups, last = parsers
        self.assertEqual(last, {"message": ".*", "skip": True}, "the last parser skips the rest")
        # Matching on a trailer only: a parser keyed on the subject would let conventional
        # prefixes (feat, fix, docs, perf) through again. (taplo sorts the array; the trailer
        # parsers are disjoint, so only the final skip-everything position matters.)
        for parser in groups:
            self.assertEqual(set(parser), {"footer", "group"}, parser)
        self.assertEqual(
            sorted(p["footer"] for p in groups), sorted(f"^Changelog-{c}" for c in CATEGORIES)
        )

    def test_entries_are_the_note_not_the_subject(self) -> None:
        body = self.cfg["body"]
        self.assertIn('footer.token is starting_with("Changelog-")', body)
        self.assertIn("footer.value", body)
        self.assertNotIn("commit.message | upper_first", body)


@unittest.skipUnless(release_plz(), "release-plz not installed (CI installs the pinned version)")
class Behaviour(unittest.TestCase):
    def test_only_opted_in_notes_reach_the_changelog(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            repo = Path(td)
            env = {
                **os.environ,
                "GIT_AUTHOR_NAME": "t",
                "GIT_AUTHOR_EMAIL": "t@example.invalid",
                "GIT_COMMITTER_NAME": "t",
                "GIT_COMMITTER_EMAIL": "t@example.invalid",
            }

            def git(*args: str) -> None:
                subprocess.run(["git", *args], cwd=repo, env=env, check=True, capture_output=True)

            git("init", "-q", "-b", "master")
            (repo / "src").mkdir()
            (repo / "Cargo.toml").write_text(
                '[package]\nname = "mibz2-changelog-policy-probe"\nversion = "0.2.0"\n'
                'edition = "2021"\ndescription = "probe"\nlicense = "MIT"\n'
            )
            (repo / "CHANGELOG.md").write_text("# Changelog\n")
            shutil.copy(CONFIG, repo / "release-plz.toml")
            lib = repo / "src" / "lib.rs"
            lib.write_text("pub fn f() {}\n")
            git("add", "-A")
            git("commit", "-q", "-m", "chore: initial")

            def commit(message: str) -> None:
                with lib.open("a") as f:
                    f.write("// x\n")
                git("add", "-A")
                git("commit", "-q", "-m", message)

            for subject in INTERNAL[:6]:
                commit(subject)
            commit(
                "perf(open): out-scratch-flat in the default decoder (#3253)\n\n"
                "A long squash body about adoption evidence.\n\n"
                f"Changelog-Performance: {NOTES['Performance']}"
            )
            for subject in INTERNAL[6:]:
                commit(subject)
            commit(
                "build(crate): exclude research/ and frontier/ from the package (#3252)\n\n"
                f"Changelog-Compatibility: {NOTES['Compatibility']}"
            )

            proc = subprocess.run(
                [release_plz(), "update", "--allow-dirty"],
                cwd=repo,
                env=env,
                capture_output=True,
                text=True,
                timeout=600,
            )
            self.assertEqual(proc.returncode, 0, proc.stderr)
            text = (repo / "CHANGELOG.md").read_text()
            section = text[text.index("## [0.2.0]") :]
            entries = re.findall(r"^- (.*)$", section, re.M)
            self.assertEqual(
                entries,
                [
                    f"{NOTES['Performance']} ([#3253](https://github.com/lmmx/mibz2/pull/3253))",
                    f"{NOTES['Compatibility']} ([#3252](https://github.com/lmmx/mibz2/pull/3252))",
                ],
                section,
            )
            for subject in INTERNAL:
                self.assertNotIn(subject.split(": ", 1)[1].split(" (#")[0], section, subject)
            self.assertIn("### Performance", section)
            self.assertIn("### Compatibility and distribution", section)
            self.assertNotIn("Other", section)


if __name__ == "__main__":
    unittest.main()
