#!/usr/bin/env python3
"""Validate one queued historical release comparison before the workstation spends time on it.

    release_plan_validate.py RECIPE ARM NEW OLD [--queue FILE] [--ab-new EXE --ab-old EXE]

`bench-release-scaling` and `bench-release-decode-parallel` take the two releases as queue
arguments (`args=NEW,OLD`) and run the compiled `ab` harness of each. Their plan is therefore
not a default one: it is these exact arguments, so the validator takes them too
(`validate-<recipe> NEW OLD`) and `bench/ab_recipe_ci.py` runs it for every queue row of the
recipe at the commit under test, and the workstation admits a ready pin only for an argument
set that is such a row. The validator

  1. finds the queue row whose args are exactly NEW,OLD and requires its `refs=` to pin both
     releases, then requires each tag to resolve to the pinned commit (an unpinned or moved
     release is refused, never silently built);
  2. builds each release's own `ab` example from that exact commit;
  3. runs `bench/legacy_ab.py plan` for the recipe's arm, the code the recipe itself runs. A
     pair of harness generations that speak `ab validate/1` plans as `current`; an older
     pre-protocol release plans as `legacy` only after the older driver's own probe run decodes
     one input with both builds to the same bytes, and every unsupported arm is refused.
     `bench-release-decode-parallel` also needs the whole-output arm in both executables.

It exits non-zero, and prints why, on anything else. Fail closed: no row, an unpinned
release, a moved tag, a failed build and an unplannable pair are all refusals.
"""

import argparse
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import legacy_ab  # noqa: E402

REPO = Path(__file__).resolve().parents[1]
WHOLE = {
    "bench-release-decode-parallel": b"mibz2-whole",
    "bench-release-decode-parallel-x4": b"mibz2-whole",
    "bench-release-decode-parallel-guards": b"mibz2-whole",
}
ARMS = {
    "bench-release-scaling": "mibz2",
    "bench-release-decode-parallel": "mibz2-whole",
    "bench-release-decode-parallel-x4": "mibz2-whole",
    "bench-release-decode-parallel-guards": "mibz2-whole",
}


class Refused(Exception):
    pass


def queue_rows(text: str, recipe: str):
    """Yield (args, refs) for each queue row of the recipe: refs is {tag: commit}."""
    for line in text.splitlines():
        fields = line.split()
        if len(fields) < 2 or fields[0] != recipe or line.lstrip().startswith("#"):
            continue
        args, refs = "", {}
        for field in fields[2:5]:
            if field.startswith("args="):
                args = field[5:]
            elif field.startswith("refs="):
                for pair in field[5:].split(","):
                    tag, _, commit = pair.partition("@")
                    refs[tag] = commit
        yield args, refs


def pinned_row(queue: Path, recipe: str, new: str, old: str) -> dict:
    rows = [refs for args, refs in queue_rows(queue.read_text(), recipe) if args == f"{new},{old}"]
    if not rows:
        raise Refused(f"{recipe} has no queue row with args={new},{old}")
    if len(rows) > 1:
        raise Refused(f"{recipe} has {len(rows)} queue rows with args={new},{old}")
    refs = rows[0]
    for tag in (new, old):
        if len(refs.get(tag, "")) != 40:
            raise Refused(f"{recipe} row does not pin {tag} to a full commit (refs=)")
    return refs


def resolve(repo: Path, tag: str) -> str:
    if len(tag) == 40 and all(c in "0123456789abcdef" for c in tag):
        # an untagged release candidate, named by its own full commit: it must be on master.
        # A shallow CI checkout cannot answer ancestry (the history is cut), so there it needs
        # only the commit itself; the ready gate (run_requests.check_release_refs, full depth)
        # is where the ancestry is enforced before any run.
        def present():
            return (
                subprocess.run(
                    ["git", "cat-file", "-e", f"{tag}^{{commit}}"], cwd=repo, capture_output=True
                ).returncode
                == 0
            )

        shallow = (
            subprocess.run(
                ["git", "rev-parse", "--is-shallow-repository"],
                cwd=repo,
                capture_output=True,
                text=True,
            ).stdout.strip()
            == "true"
        )
        if shallow:
            if not present():
                subprocess.run(
                    ["git", "fetch", "-q", "--no-tags", "--depth=1", "origin", tag],
                    cwd=repo,
                    capture_output=True,
                )
            if not present():
                raise Refused(f"candidate {tag[:12]} is not available")
            return tag
        subprocess.run(
            ["git", "fetch", "-q", "--no-tags", "origin", "master"], cwd=repo, capture_output=True
        )
        done = subprocess.run(
            ["git", "merge-base", "--is-ancestor", tag, "origin/master"],
            cwd=repo,
            capture_output=True,
        )
        if done.returncode:
            raise Refused(f"candidate {tag[:12]} is not on master")
        return tag
    done = subprocess.run(
        ["git", "rev-parse", "--verify", f"refs/tags/{tag}^{{commit}}"],
        cwd=repo,
        capture_output=True,
        text=True,
    )
    if done.returncode:
        subprocess.run(
            ["git", "fetch", "-q", "--no-tags", "origin", f"+refs/tags/{tag}:refs/tags/{tag}"],
            cwd=repo,
            capture_output=True,
        )
        done = subprocess.run(
            ["git", "rev-parse", "--verify", f"refs/tags/{tag}^{{commit}}"],
            cwd=repo,
            capture_output=True,
            text=True,
        )
    if done.returncode:
        raise Refused(f"release tag {tag} does not resolve")
    return done.stdout.strip()


def build(repo: Path, tag: str, commit: str, work: Path) -> str:
    tree = work / f"build-{tag}"
    for argv in (
        ["git", "worktree", "add", "-q", "--detach", str(tree), commit],
        ["cargo", "build", "-q", "--release", "--example", "ab"],
    ):
        done = subprocess.run(argv, cwd=repo if argv[0] == "git" else tree)
        if done.returncode:
            raise Refused(f"{' '.join(argv[:3])} failed for {tag}")
    return str(tree / "target/release/examples/ab")


def validate(recipe, new, old, queue, work, ab_new=None, ab_old=None, repo=REPO):
    if recipe not in ARMS:
        raise Refused(f"{recipe} is not a release comparison recipe")
    refs = pinned_row(queue, recipe, new, old)
    commits = {}
    for tag in (new, old):
        commits[tag] = resolve(repo, tag)
        if commits[tag] != refs[tag]:
            raise Refused(f"{tag} is {commits[tag]}, the queue row pins {refs[tag]}")
    if ab_new is None:
        ab_new = build(repo, new, commits[new], work)
        ab_old = build(repo, old, commits[old], work)
    needle = WHOLE.get(recipe)
    for exe in (ab_new, ab_old):
        if needle and needle not in Path(exe).read_bytes():
            raise Refused(f"{exe} has no {needle.decode()} arm")
    try:
        mode, driver, arms, relabel = legacy_ab.plan(ab_new, ab_old, ARMS[recipe], work)
    except legacy_ab.Refused as e:
        raise Refused(str(e)) from e
    return mode, driver, arms, relabel


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("recipe")
    ap.add_argument("arm")
    ap.add_argument("new")
    ap.add_argument("old")
    ap.add_argument("--queue", type=Path, default=REPO / "bench/workstation-queue.txt")
    ap.add_argument("--ab-new")
    ap.add_argument("--ab-old")
    a = ap.parse_args(argv)
    if ARMS.get(a.recipe) != a.arm:
        print(
            f"refused: {a.recipe} compares arm {ARMS.get(a.recipe)}, not {a.arm}", file=sys.stderr
        )
        return 1
    work = Path(tempfile.mkdtemp(prefix="release-plan-"))
    try:
        mode, driver, arms, relabel = validate(
            a.recipe, a.new, a.old, a.queue, work, a.ab_new, a.ab_old
        )
    except Refused as e:
        print(f"refused: {e}", file=sys.stderr)
        return 1
    finally:
        if not (a.ab_new and a.ab_old):
            for tree in work.glob("build-*"):
                subprocess.run(
                    ["git", "worktree", "remove", "--force", str(tree)],
                    cwd=REPO,
                    capture_output=True,
                )
        shutil.rmtree(work, ignore_errors=True)
    print(f"{a.recipe} {a.new} against {a.old}: {mode} plan, arms {arms}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
