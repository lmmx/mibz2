#!/usr/bin/env python3
"""bench/exploratory.py: the exploratory lane's admission rule, queue lane, fast check and reset.

Hermetic: scratch git repositories and a stub `just`; nothing is fetched or dispatched.

    python3 bench/test_exploratory.py
"""

import os
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import exploratory as ex  # noqa: E402

RECIPE = "bench-probe"
JUSTFILE = f"{RECIPE}:\n    echo run\n\nvalidate-{RECIPE}:\n    echo validate\n"
ENV = dict(
    os.environ,
    GIT_AUTHOR_NAME="t",
    GIT_AUTHOR_EMAIL="t@t",
    GIT_COMMITTER_NAME="t",
    GIT_COMMITTER_EMAIL="t@t",
    GIT_CONFIG_GLOBAL="/dev/null",
    GIT_CONFIG_SYSTEM="/dev/null",
)


def git(cwd, *args):
    return subprocess.run(
        ["git", *args], cwd=cwd, env=ENV, check=True, capture_output=True, text=True
    ).stdout.strip()


def commit(repo, message="c"):
    git(repo, "add", "-A")
    git(repo, "commit", "-qm", message)
    return git(repo, "rev-parse", "HEAD")


def write(repo, path, text="x\n"):
    p = Path(repo) / path
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text)


class Repo(unittest.TestCase):
    """master with the decoder's files, and a branch helper that edits and returns the head."""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.repo = self.tmp / "repo"
        self.repo.mkdir()
        git(self.repo, "init", "-q", "-b", "master")
        write(self.repo, "src/lib.rs", "pub fn f() {}\n")
        write(self.repo, "src/deep/mod.rs")
        write(self.repo, "Cargo.toml", "[package]\n")
        write(self.repo, "Cargo.lock", "# lock\n")
        write(self.repo, "research/lab/Cargo.toml", "[package]\n")
        write(self.repo, "Justfile", JUSTFILE)
        write(self.repo, "bench/notes.txt")
        write(self.repo, ".gitignore", "target/\ncorpora/\njunk/\n")
        self.master = commit(self.repo, "master")

    def branch(self, name, edit, parent="master"):
        git(self.repo, "checkout", "-q", "-b", name, parent)
        edit(self.repo)
        head = commit(self.repo, name)
        git(self.repo, "checkout", "-q", "master")
        return head

    def refusal(self, pin, recipe=RECIPE):
        return ex.admission_refusal(self.repo, pin, recipe, "master")


class Forbidden(unittest.TestCase):
    def test_what_the_owner_named_and_what_builds_it(self):
        for path in (
            "src/lib.rs",
            "src/a/b/c.rs",
            "Cargo.toml",
            "Cargo.lock",
            "research/lab/Cargo.toml",
            "fuzz/Cargo.lock",
            "build.rs",
            "rust-toolchain.toml",
            ".cargo/config.toml",
            "src",
            "bench/build.rs",
            "research/lab/rust-toolchain.toml",
            "research/lab/.cargo/config.toml",
            "bench/rust-toolchain",
        ):
            self.assertTrue(ex.forbidden(path), path)

    def test_research_and_bench_paths_are_not(self):
        for path in (
            "bench/run_requests.py",
            "Justfile",
            "research/lab/notes.md",
            "research/lab/src/x.rs",
            "docs/src/a.md",
            "frontier/deltas/x.md",
            "bench/cooperative/x.json",
            "srcs/a.rs",
            "mysrc/a.rs",
            "Cargo.toml.bak",
            "CARGO.TOML",
            "tests/a.rs",
            "build.rs.md",
            "docs/cargo/a.md",
            "bench/.cargo.md",
        ):
            self.assertFalse(ex.forbidden(path), path)


class Admission(Repo):
    def test_a_recipe_only_diff_is_admitted(self):
        pin = self.branch(
            "ok",
            lambda r: (write(r, "bench/probe.py"), write(r, "Justfile", JUSTFILE + "\n# edit\n")),
        )
        self.assertIsNone(self.refusal(pin))

    def test_a_diff_touching_src_is_refused(self):
        for name, edit in {
            "edit": lambda r: write(r, "src/lib.rs", "changed\n"),
            "add": lambda r: write(r, "src/new.rs"),
            "nested": lambda r: write(r, "src/deep/mod.rs", "changed\n"),
            "delete": lambda r: (r / "src/deep/mod.rs").unlink(),
        }.items():
            pin = self.branch(f"src-{name}", edit)
            why = self.refusal(pin)
            self.assertIn("src/", why or "", name)

    def test_a_diff_touching_cargo_files_is_refused(self):
        for name, edit in {
            "toml": lambda r: write(r, "Cargo.toml", "[package]\nname='x'\n"),
            "lock": lambda r: write(r, "Cargo.lock", "# changed\n"),
            "nested-toml": lambda r: write(r, "research/lab/Cargo.toml", "[package]\nname='y'\n"),
            "new-crate": lambda r: write(r, "research/new/Cargo.toml"),
            "build-rs": lambda r: write(r, "build.rs"),
            "toolchain": lambda r: write(r, "rust-toolchain.toml"),
            "cargo-config": lambda r: write(r, ".cargo/config.toml"),
            "nested-cargo-config": lambda r: write(r, "research/lab/.cargo/config.toml"),
            "nested-build-rs": lambda r: write(r, "research/lab/build.rs"),
            "nested-toolchain": lambda r: write(r, "bench/rust-toolchain.toml"),
        }.items():
            pin = self.branch(f"cargo-{name}", edit)
            self.assertIsNotNone(self.refusal(pin), name)

    def test_a_pin_carrying_its_own_runner_files_is_refused(self):
        for path in ex.TRUSTED_PATHS:
            pin = self.branch(
                "own-" + path.replace("/", "-"),
                lambda r, path=path: write(r, path, "# the branch's own\n"),
            )
            why = self.refusal(pin)
            self.assertIn(path, why or "", path)
            self.assertIn("rebase", why)

    def test_a_pin_stale_on_a_runner_file_is_refused_until_it_matches(self):
        stale = self.branch("stale", lambda r: write(r, "bench/notes2.txt"))
        git(self.repo, "checkout", "-q", "master")
        write(self.repo, "bench/submit.sh", "# newer on master\n")
        commit(self.repo, "master moves")
        self.assertIn("bench/submit.sh", self.refusal(stale) or "")
        git(self.repo, "checkout", "-q", "-b", "rebased", stale)
        git(self.repo, "merge", "-q", "--no-edit", "master")
        self.assertIsNone(self.refusal(git(self.repo, "rev-parse", "HEAD")))
        git(self.repo, "checkout", "-q", "master")

    def test_one_forbidden_path_among_many_allowed_ones_refuses(self):
        pin = self.branch(
            "mixed",
            lambda r: (
                write(r, "bench/a.py"),
                write(r, "research/b.md"),
                write(r, "src/lib.rs", "x\n"),
            ),
        )
        self.assertIn("src/lib.rs", self.refusal(pin))

    def test_moving_a_file_out_of_src_still_touches_src(self):
        def mv(r):
            git(r, "mv", "src/lib.rs", "research/lab/lib.rs")

        pin = self.branch("moved", mv)
        self.assertIn("src/lib.rs", self.refusal(pin))

    def test_a_symlink_replacing_src_is_refused(self):
        def swap(r):
            git(r, "rm", "-rq", "src")
            (r / "src").symlink_to("research")

        pin = self.branch("symlink", swap)
        self.assertIsNotNone(self.refusal(pin))

    def test_the_net_diff_decides_not_the_history(self):
        def there_and_back(r):
            write(r, "src/lib.rs", "temporary\n")
            commit(r, "touch src")
            write(r, "src/lib.rs", "pub fn f() {}\n")
            write(r, "bench/probe.py")

        pin = self.branch("net-zero", there_and_back)
        self.assertIsNone(self.refusal(pin))

    def test_master_moving_on_is_not_the_branchs_diff(self):
        pin = self.branch("old", lambda r: write(r, "bench/probe.py"))
        write(self.repo, "src/lib.rs", "master moved\n")
        write(self.repo, "Cargo.lock", "# master moved\n")
        commit(self.repo, "master moves on")
        self.assertIsNone(self.refusal(pin))

    def test_a_branch_that_merged_master_after_it_moved_is_still_admitted(self):
        pin = self.branch("old2", lambda r: write(r, "bench/probe.py"))
        write(self.repo, "src/lib.rs", "master moved\n")
        commit(self.repo, "master moves on")
        git(self.repo, "checkout", "-q", "old2")
        git(self.repo, "merge", "-q", "--no-edit", "master")
        merged = git(self.repo, "rev-parse", "HEAD")
        git(self.repo, "checkout", "-q", "master")
        self.assertIsNone(self.refusal(merged))

    def test_history_unrelated_to_the_default_branch_is_refused(self):
        git(self.repo, "checkout", "-q", "--orphan", "island")
        git(self.repo, "rm", "-rqf", ".")
        write(self.repo, "Justfile", JUSTFILE)
        pin = commit(self.repo, "island")
        git(self.repo, "checkout", "-q", "master")
        self.assertIn("shares no history", self.refusal(pin))

    def test_a_cooperative_plan_is_refused(self):
        pin = self.branch("coop", lambda r: write(r, f"bench/cooperative/{RECIPE}.json", "{}\n"))
        self.assertIn("cooperative plan", self.refusal(pin))

    def test_a_recipe_without_its_validator_is_refused(self):
        pin = self.branch("bare", lambda r: write(r, "Justfile", f"{RECIPE}:\n    echo run\n"))
        self.assertIn(f"validate-{RECIPE} is not defined", self.refusal(pin))

    def test_a_parameterised_validator_counts(self):
        pin = self.branch(
            "param",
            lambda r: write(
                r, "Justfile", f"{RECIPE} a b:\n    echo\n\nvalidate-{RECIPE} a b:\n    echo\n"
            ),
        )
        self.assertIsNone(self.refusal(pin))

    def test_only_bench_recipes_and_full_commits(self):
        pin = self.branch("ok2", lambda r: write(r, "bench/probe.py"))
        self.assertIn("not a bench-* recipe", self.refusal(pin, "deploy"))
        self.assertIn("40-character", self.refusal(pin[:12]))
        self.assertIn("not a commit", self.refusal("0" * 40))

    def test_the_command_line_exits_nonzero_with_the_reason(self):
        bad = self.branch("cli-bad", lambda r: write(r, "src/x.rs"))
        ok = self.branch("cli-ok", lambda r: write(r, "bench/x.py"))

        def run(pin):
            return subprocess.run(
                [
                    sys.executable,
                    "-I",
                    str(HERE / "exploratory.py"),
                    "admit",
                    "--pin",
                    pin,
                    "--recipe",
                    RECIPE,
                    "--base",
                    "master",
                    "--cwd",
                    str(self.repo),
                ],
                capture_output=True,
                text=True,
            )

        self.assertEqual(run(ok).returncode, 0)
        refused = run(bad)
        self.assertEqual(refused.returncode, 1)
        self.assertIn("src/x.rs", refused.stderr)


class Lane(unittest.TestCase):
    ROWS = (
        "# comment lane=exploratory\n"
        "bench-a master expect=5m pin={p} claim=c lane=exploratory about it\n"
        "bench-b master expect=5m pin={p} claim=c pr=1 review=2 plain\n"
        "bench-c master lane=exploratory\n"
        "bench-c other lane=exploratory\n"
        "bench-d master pin={p} claim=c lane=exploratory\n"
        "bench-d other pin={p} claim=c\n"
        "bench-e master pin={p} lane=wild\n"
        "bench-f master what lane=exploratory is in the description only\n"
    ).format(p="0" * 40)

    def test_lanes_of_recipes(self):
        self.assertEqual(ex.lane_of(self.ROWS, "bench-a"), "exploratory")
        self.assertEqual(ex.lane_of(self.ROWS, "bench-b"), "production")
        self.assertEqual(ex.lane_of(self.ROWS, "bench-c"), "exploratory")
        self.assertEqual(ex.lane_of(self.ROWS, "bench-missing"), "production")

    def test_a_label_in_the_description_is_not_a_lane(self):
        self.assertEqual(ex.lane_of(self.ROWS, "bench-f"), "production")

    def test_mixed_and_unknown_lanes_are_errors(self):
        with self.assertRaises(ex.Refusal):
            ex.lane_of(self.ROWS, "bench-d")
        with self.assertRaises(ex.Refusal):
            ex.lane_of(self.ROWS, "bench-e")

    def test_the_attestation_tag_names_recipe_and_pin(self):
        self.assertEqual(
            ex.attestation_tag("bench-a", "a" * 40), f"exploratory-ok/bench-a/{'a' * 40}"
        )


class FastCheck(unittest.TestCase):
    """validate(): `just --show R`, then `just validate-R args` for each queue row; nothing else."""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.bin, self.root, self.log = self.tmp / "bin", self.tmp / "root", self.tmp / "log"
        self.bin.mkdir()
        self.root.mkdir()
        just = self.bin / "just"
        just.write_text(
            '#!/usr/bin/env bash\necho "$*" >> "$JUST_LOG"\n'
            '[[ "$*" == *"$JUST_FAIL"* && -n "$JUST_FAIL" ]] && exit 3\nexit 0\n'
        )
        just.chmod(just.stat().st_mode | stat.S_IXUSR)
        self.old = dict(os.environ)
        os.environ.update(
            PATH=f"{self.bin}:{os.environ['PATH']}", JUST_LOG=str(self.log), JUST_FAIL=""
        )

    def tearDown(self):
        os.environ.clear()
        os.environ.update(self.old)

    def calls(self):
        return self.log.read_text().splitlines() if self.log.exists() else []

    def test_resolves_then_validates_each_row_with_its_arguments(self):
        queue = (
            f"{RECIPE} master args=v1,v0 expect=1m lane=exploratory a\n"
            f"{RECIPE} master args=v2,v1 expect=1m lane=exploratory b\n"
            "bench-other master lane=exploratory c\n"
        )
        ex.validate(self.root, RECIPE, queue)
        self.assertEqual(
            self.calls(),
            [f"--show {RECIPE}", f"validate-{RECIPE} v1 v0", f"validate-{RECIPE} v2 v1"],
        )

    def test_a_failing_validator_refuses(self):
        os.environ["JUST_FAIL"] = f"validate-{RECIPE}"
        with self.assertRaises(ex.Refusal):
            ex.validate(self.root, RECIPE, f"{RECIPE} master lane=exploratory x\n")

    def test_a_recipe_that_does_not_resolve_refuses_before_validating(self):
        os.environ["JUST_FAIL"] = "--show"
        with self.assertRaises(ex.Refusal):
            ex.validate(self.root, RECIPE, f"{RECIPE} master lane=exploratory x\n")
        self.assertEqual(self.calls(), [f"--show {RECIPE}"])

    def test_no_queue_row_refuses(self):
        with self.assertRaises(ex.Refusal):
            ex.validate(self.root, RECIPE, "bench-other master lane=exploratory x\n")


class Reset(Repo):
    def pinned(self):
        return self.branch("pin", lambda r: write(r, "bench/probe.py", "pinned\n"))

    def status(self):
        return git(self.repo, "status", "--porcelain")

    def test_a_dirty_checkout_is_made_clean_at_the_pin(self):
        pin = self.pinned()
        git(self.repo, "checkout", "-q", "master")
        write(self.repo, "src/lib.rs", "edited tracked file\n")  # tracked, modified
        write(self.repo, "stray.txt")  # untracked
        write(self.repo, "deep/er/stray.bin")  # untracked, nested
        write(self.repo, "junk/out.dat")  # ignored, not preserved
        (self.repo / "empty-dir").mkdir()
        git(self.repo, "rm", "-q", "--cached", "Cargo.lock")  # staged deletion
        ex.reset(self.repo, pin)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), pin)
        self.assertEqual(self.status(), "")
        self.assertEqual((self.repo / "src/lib.rs").read_text(), "pub fn f() {}\n")
        self.assertTrue((self.repo / "Cargo.lock").exists())
        self.assertEqual((self.repo / "bench/probe.py").read_text(), "pinned\n")
        for gone in ("stray.txt", "deep", "junk", "empty-dir"):
            self.assertFalse((self.repo / gone).exists(), gone)

    def test_untracked_files_are_discarded_even_when_the_pin_ignores_them(self):
        pin = self.branch("hides", lambda r: write(r, ".gitignore", "*\n!.gitignore\n!*/\n"))
        git(self.repo, "checkout", "-q", pin)
        write(self.repo, "hidden.txt")
        write(self.repo, "bench/hidden-too.txt")
        self.assertEqual(self.status(), "")  # git cannot see them
        ex.reset(self.repo, pin)
        self.assertFalse((self.repo / "hidden.txt").exists())
        self.assertFalse((self.repo / "bench/hidden-too.txt").exists())

    def test_data_inputs_and_the_build_cache_survive(self):
        pin = self.pinned()
        for keep in (
            "corpora/wikidata.bz2",
            "windows/w0",
            "prefix/p0",
            "target/probe/20261221.tar.gz",
        ):
            write(self.repo, keep)
        write(
            self.repo, "target/release/bench"
        )  # build cache: an unreviewed recipe may have written it
        write(self.repo, "target/probe/scratch.bin")
        ex.reset(self.repo, pin)
        for keep in (
            "corpora/wikidata.bz2",
            "windows/w0",
            "prefix/p0",
            "target/probe/20261221.tar.gz",
        ):
            self.assertTrue((self.repo / keep).exists(), keep)
        for gone in ("target/release/bench", "target/probe/scratch.bin"):
            self.assertFalse((self.repo / gone).exists(), gone)
        # (windows/ and prefix/ are not ignored in this fixture: kept, and not the reset's leftovers)
        self.assertEqual(
            git(
                self.repo,
                "status",
                "--porcelain",
                "--",
                ".",
                ":(exclude)windows",
                ":(exclude)prefix",
            ),
            "",
        )

    def test_symlinked_data_directories_survive(self):
        pin = self.pinned()
        disk = self.tmp / "other-disk"
        for name in ("corpora", "windows", "prefix", "target"):
            (disk / name).mkdir(parents=True)
            (disk / name / "data").write_text("x\n")
            (self.repo / name).symlink_to(disk / name)
        ex.reset(self.repo, pin)
        for name in ("corpora", "windows", "prefix", "target"):
            self.assertTrue((self.repo / name).is_symlink(), name)
            self.assertTrue((disk / name / "data").exists(), name)

    def test_a_checkout_left_at_another_commit_moves_to_the_pin(self):
        pin = self.pinned()
        git(self.repo, "checkout", "-q", "--detach", self.master)
        ex.reset(self.repo, pin)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), pin)

    def test_an_unfinished_merge_is_abandoned(self):
        pin = self.pinned()
        git(self.repo, "checkout", "-q", "-b", "left", "master")
        write(self.repo, "clash.txt", "left\n")
        commit(self.repo, "left")
        git(self.repo, "checkout", "-q", "-b", "right", "master")
        write(self.repo, "clash.txt", "right\n")
        commit(self.repo, "right")
        merge = subprocess.run(
            ["git", "merge", "left"], cwd=self.repo, env=ENV, capture_output=True
        )
        self.assertNotEqual(merge.returncode, 0)  # conflicted: MERGE_HEAD is set
        ex.reset(self.repo, pin)
        self.assertEqual(self.status(), "")
        self.assertFalse((self.repo / ".git/MERGE_HEAD").exists())
        self.assertFalse((self.repo / "clash.txt").exists())

    def test_a_nested_repository_left_behind_is_removed(self):
        pin = self.pinned()
        nested = self.repo / "scratch-clone"
        nested.mkdir()
        git(nested, "init", "-q")
        write(nested, "f")
        ex.reset(self.repo, pin)
        self.assertFalse(nested.exists())

    def test_a_second_reset_changes_nothing(self):
        pin = self.pinned()
        write(self.repo, "stray.txt")
        ex.reset(self.repo, pin)
        ex.reset(self.repo, pin)
        self.assertEqual(self.status(), "")

    def test_only_a_checkout_top_level_with_a_known_commit_is_reset(self):
        pin = self.pinned()
        write(self.repo, "stray.txt")
        sub = self.repo / "bench"
        with self.assertRaises(ex.Refusal):
            ex.reset(sub, pin)
        with self.assertRaises(ex.Refusal):
            ex.reset(self.repo, "0" * 40)
        with self.assertRaises(ex.Refusal):
            ex.reset(self.repo, pin[:12])
        with self.assertRaises(ex.Refusal):
            ex.reset(self.tmp, pin)  # not a repository
        self.assertTrue((self.repo / "stray.txt").exists())  # every refusal left the files alone


if __name__ == "__main__":
    unittest.main()
