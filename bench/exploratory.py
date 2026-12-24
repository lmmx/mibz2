#!/usr/bin/env python3
"""The exploratory workstation lane (owner sign-off, Louis, 21 December 2026).

Production-grade gating (independent review, full CI, ab-recipe-validation, a merge to master)
cost about 75 minutes per research-only experiment. A recipe whose diff touches nothing the
decoder is built from may instead be signalled ready straight from its pushed branch head, once
a fast check passes: the recipe builds and its own validate-bench-* recipe passes, nothing else.

What makes the lane safe to add is what it can never be used for. Every record of an exploratory
run (the queue row, the ready receipt, the started, evidence and ended receipts, the archive's
path on the evidence branch) carries the label `exploratory`, and an exploratory run is never
acceptance or adoption evidence: that stays the existing full gate (frontier/OPERATIONS.md,
"The exploratory lane").

This module is the one definition of the lane, stdlib only, read from the default branch by every
trusted caller (the reconciler, the run-signal workflow, the exploratory-check workflow, the
queue runner and the waiter) and never from the candidate being judged. It never executes
anything from a candidate except `validate`, which the exploratory-check workflow runs in a
read-only job with no credentials.

    exploratory.py admit    --pin P --recipe R --base REF [--cwd D]
        The admission rule: refuse a pin whose diff against its merge-base with REF touches
        src/, Cargo.toml or Cargo.lock (and what builds them), has a cooperative plan, or whose
        recipe has no validate-<recipe> recipe.
    exploratory.py lane     --recipe R --queue FILE
        "exploratory" when every queue row of the recipe carries lane=exploratory, "production"
        when none does, an error when they are mixed or the lane is not one this module knows.
    exploratory.py validate --root D --recipe R --queue FILE
        The fast check: `just --show R` and `just validate-R [args of each queue row]` in D.
    exploratory.py reset    --pin P [--cwd D]
        A clean checkout of the pin: reset tracked files, discard untracked ones.
"""

from __future__ import annotations

import argparse
import re
from pathlib import Path
import subprocess
import sys

LANE = "exploratory"
LANES = {LANE}  # a queue row's lane= column; no lane= column is the production lane
PRODUCTION = "production"
SHA = re.compile(r"^[0-9a-f]{40}$")
RECIPE = re.compile(r"^bench-[a-z0-9-]{1,59}$")
ROW_COLUMN = re.compile(r"^([a-z]+)=(\S*)$")
# a recipe's validator, as bench/ab_recipe_ci.py reads it: `validate-bench-x` or with parameters
VALIDATOR = r"^validate-({recipe})((?: [A-Za-z_][A-Za-z0-9_-]*)*):"
JUSTFILES = ("Justfile", ".just")

# What the lane may never carry. The owner named src/, Cargo.toml and Cargo.lock. The rest of
# this list is what cargo reads to decide how those sources compile, so a diff in it is a diff
# in the decoder as built (stricter than the sign-off, never looser; a pin refused here takes
# the production lane as before).
# (cargo reads `.cargo/` config, `rust-toolchain*` and `build.rs` from the working directory and
# its ancestors, so those are refused at any depth.)
FORBIDDEN_ROOT_DIRS = ("src/",)
FORBIDDEN_ROOT_FILES = {"src"}
FORBIDDEN_ANYWHERE = {
    "Cargo.toml",
    "Cargo.lock",
    "build.rs",
    "rust-toolchain.toml",
    "rust-toolchain",
}
FORBIDDEN_COMPONENTS = {".cargo"}

# What the trusted runner executes or labels from the pin's own checkout (`just submit` is the pin's
# `.just/submit.just` and bench/submit.sh, natively). A pin must carry the default branch's copy of
# each, so an unreviewed branch can neither write the evidence branch its own way nor, being stale,
# archive without the label. A branch behind the default branch on any of them rebases first.
TRUSTED_PATHS = (
    ".just/submit.just",
    "bench/submit.sh",
    "bench/receipt.sh",
    "bench/bundle.sh",
    "bench/await-submit.sh",
    "bench/run-queue.sh",
    "bench/ab_recipe_ci.py",
    "bench/exploratory.py",
    "bench/run_requests.py",
)
# Files an exploratory checkout reset never removes: the workstation's data inputs and its build
# cache, all ignored by the repository. Everything else untracked, ignored or not, is discarded.
# (`target/` also holds a bundle `just submit` kept for a retry after a failed archive.)
# Data inputs only (kept as a directory or as a symlink to one on another disk). `target/` is not
# kept: an unreviewed recipe can write there what a later production run would consume. Only the
# bundles `just submit` keeps for a retry survive (target/<recipe>/<stamp>.tar.gz), and a `target`
# that is itself a symlink is left alone, as the workstation's own arrangement.
DATA = ("corpora", "windows", "prefix")
BUNDLES = "/target/*/*.tar.gz"


def preserve(cwd) -> list[str]:
    """The `git clean -e` patterns, both forms of each name (a `name/` pattern matches only a
    directory, so a symlinked `corpora` would otherwise be removed)."""
    keep = [f"/{n}{suffix}" for n in DATA for suffix in ("", "/")]
    target = Path(cwd) / "target"
    keep += ["/target"] if target.is_symlink() else [BUNDLES]
    return keep


def kept_pathspecs(cwd) -> list[str]:
    names = list(DATA) + (["target"] if (Path(cwd) / "target").is_symlink() else [])
    return [f":(exclude){n}" for n in names]


class Refusal(Exception):
    """The lane refuses: the message names the rule."""


def git(cwd, *args, check=True, input=None):
    p = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True, input=input)
    if check and p.returncode:
        raise Refusal(f"git {' '.join(args[:2])}: {p.stderr.strip()[:300]}")
    return p


# ----------------------------------------------------------------------- admission


def forbidden(path: str) -> bool:
    """Whether a repository path (as git prints it, relative to the root) is off limits."""
    if path in FORBIDDEN_ROOT_FILES or path.startswith(FORBIDDEN_ROOT_DIRS):
        return True
    parts = path.split("/")
    return parts[-1] in FORBIDDEN_ANYWHERE or bool(FORBIDDEN_COMPONENTS & set(parts[:-1]))


def inadmissible(paths) -> list[str]:
    """The paths of a diff the lane refuses, in the order given."""
    return [p for p in paths if forbidden(p)]


def changed_paths(cwd, base: str, pin: str) -> list[str]:
    """Every path the pin changes against its merge-base with `base`, both sides of a rename.

    The merge-base, not `base` itself: a branch that has fallen behind the default branch has not
    changed what the default branch gained since. A branch with no common history is refused."""
    mb = git(cwd, "merge-base", base, pin, check=False)
    if mb.returncode or not mb.stdout.strip():
        raise Refusal(f"{pin[:12]} has no merge-base with {base}: it shares no history with it")
    out = git(
        cwd,
        "diff",
        "--name-only",
        "-z",
        "--no-renames",
        "--no-ext-diff",
        mb.stdout.strip(),
        pin,
        "--",
    ).stdout
    return [p for p in out.split("\0") if p]


def _validators(cwd, pin, recipe):
    """{parameter count} of `validate-<recipe>` at the pin, read as Git data (never executed)."""
    g = git(
        cwd,
        "grep",
        "-h",
        "-E",
        f"^validate-{re.escape(recipe)}[ :]",
        pin,
        "--",
        *JUSTFILES,
        check=False,
    )
    if g.returncode not in (0, 1):
        raise Refusal(f"cannot read the recipe definitions at {pin[:12]}: {g.stderr.strip()[:200]}")
    found = re.findall(VALIDATOR.format(recipe=re.escape(recipe)), g.stdout, re.MULTILINE)
    return sorted({len(params.split()) for _, params in found})


def admission_refusal(cwd, pin: str, recipe: str, base: str):
    """The mechanical reason the pin cannot take the exploratory lane, or None."""
    if not SHA.fullmatch(pin):
        return "the exploratory lane needs the exact 40-character commit"
    if not RECIPE.fullmatch(recipe):
        return f"{recipe} is not a bench-* recipe, so it has no validate-bench-* recipe to check"
    if git(cwd, "cat-file", "-e", f"{pin}^{{commit}}", check=False).returncode:
        return f"{pin[:12]} is not a commit this checkout has"
    try:
        touched = inadmissible(changed_paths(cwd, base, pin))
    except Refusal as e:
        return str(e)
    if touched:
        shown = ", ".join(touched[:5]) + (
            f" and {len(touched) - 5} more" if len(touched) > 5 else ""
        )
        return (
            f"{pin[:12]} touches {shown}: the exploratory lane is for a diff that leaves src/, "
            "Cargo.toml and Cargo.lock (and what builds them) alone; take the production lane"
        )
    drift = git(
        cwd, "diff", "--name-only", "--no-renames", base, pin, "--", *TRUSTED_PATHS, check=False
    )
    if drift.returncode:
        return f"cannot compare the runner's files at {pin[:12]} with {base}: {drift.stderr.strip()[:200]}"
    if drift.stdout.strip():
        return (
            f"{pin[:12]} carries its own copy of {', '.join(drift.stdout.split())}, which the run "
            f"executes from the checkout: rebase onto {base} so they match it"
        )
    if (
        git(cwd, "cat-file", "-e", f"{pin}:bench/cooperative/{recipe}.json", check=False).returncode
        == 0
    ):
        return (
            f"{recipe} has a cooperative plan at {pin[:12]}: its batched, budgeted evidence is "
            "not part of the exploratory lane; take the production lane"
        )
    try:
        taken = _validators(cwd, pin, recipe)
    except Refusal as e:
        return str(e)
    if not taken:
        return f"validate-{recipe} is not defined at {pin[:12]}: the fast check has nothing to run"
    return None


# ----------------------------------------------------------------------- queue rows


def row_columns(line: str):
    """(recipe, branch, {column: value}) of a queue line, columns read as the reconciler reads
    them (leading key=value fields until the free description); None for a comment or blank."""
    if line.lstrip().startswith("#"):
        return None
    parts = line.split()
    if len(parts) < 2:
        return None
    cols = {}
    for part in parts[2:]:
        m = ROW_COLUMN.match(part)
        if not m:
            break
        cols.setdefault(m.group(1), m.group(2))
    return parts[0], parts[1], cols


def queue_rows(text: str, recipe: str):
    rows = []
    for line in text.splitlines():
        got = row_columns(line)
        if got and got[0] == recipe:
            rows.append(got)
    return rows


def lane_of(text: str, recipe: str) -> str:
    """The lane a recipe's queue rows put it in; raises Refusal for mixed or unknown lanes."""
    lanes = set()
    for _, _, cols in queue_rows(text, recipe):
        lane = cols.get("lane", PRODUCTION)
        if lane not in LANES | {PRODUCTION}:
            raise Refusal(f"{recipe} has a queue row with the unknown lane={lane}")
        lanes.add(lane)
    if len(lanes) > 1:
        raise Refusal(f"{recipe} has queue rows in more than one lane")
    return lanes.pop() if lanes else PRODUCTION


def attestation_tag(recipe: str, sha: str) -> str:
    """The tag the exploratory-check workflow sets once the fast check has passed at a pin."""
    return f"exploratory-ok/{recipe}/{sha}"


# ----------------------------------------------------------------------- the fast check


def validate(root, recipe: str, queue_text: str):
    """The fast check, run in a checkout of the candidate: the recipe resolves and its own
    validate-<recipe> passes for each of the queue's rows (the queue is the trusted default
    branch's, never the candidate's copy). Nothing else is checked."""
    if not RECIPE.fullmatch(recipe):
        raise Refusal(f"{recipe} is not a bench-* recipe")
    shown = subprocess.run(["just", "--show", recipe], cwd=root)
    if shown.returncode:
        raise Refusal(f"just cannot resolve {recipe} in the candidate")
    rows = queue_rows(queue_text, recipe)
    if not rows:
        raise Refusal(f"{recipe} has no queue row on the default branch")
    for _, _, cols in rows:
        args = [a for a in cols.get("args", "").split(",") if a]
        run = subprocess.run(["just", f"validate-{recipe}", *args], cwd=root)
        if run.returncode:
            raise Refusal(f"just validate-{recipe} {' '.join(args)} failed (exit {run.returncode})")


# ----------------------------------------------------------------------- the reset


def reset(cwd, pin: str):
    """A clean checkout of the pin, whatever the last run (or the last lane) left behind.

    Tracked files go back to the pin's (a half-finished merge or rebase is abandoned), and every
    untracked file goes, ignored or not, except PRESERVE. Refuses anything but a repository's own
    top level, so a stray working directory is never cleaned. Verified at the end: HEAD is the
    pin and `git status --porcelain` is empty, or this raises."""
    if not SHA.fullmatch(pin):
        raise Refusal("a reset needs the exact 40-character commit")
    top = git(cwd, "rev-parse", "--show-toplevel").stdout.strip()
    here = subprocess.run(["pwd", "-P"], cwd=cwd, capture_output=True, text=True).stdout.strip()
    if not top or top != here:
        raise Refusal(f"{cwd} is not the top level of a git checkout; nothing was reset")
    if git(cwd, "cat-file", "-e", f"{pin}^{{commit}}", check=False).returncode:
        raise Refusal(f"{pin[:12]} is not a commit this checkout has; nothing was reset")
    kept = kept_pathspecs(cwd)
    before = git(cwd, "status", "--porcelain", "--", ".", *kept).stdout.splitlines()
    if before:
        print(f"exploratory reset: discarding {len(before)} change(s):", file=sys.stderr)
        for line in before[:40]:
            print(f"  {line}", file=sys.stderr)
        if len(before) > 40:
            print(f"  ... and {len(before) - 40} more", file=sys.stderr)
    for op in ("merge", "rebase", "cherry-pick", "revert"):
        git(cwd, op, "--abort", check=False)
    git(cwd, "checkout", "--quiet", "--force", "--detach", pin)
    git(cwd, "reset", "--quiet", "--hard", pin)
    excludes = [x for p in preserve(cwd) for x in ("-e", p)]
    git(cwd, "clean", "--quiet", "-ffdx", *excludes)
    head = git(cwd, "rev-parse", "HEAD").stdout.strip()
    left = git(cwd, "status", "--porcelain", "--", ".", *kept).stdout.strip()
    if head != pin or left:
        raise Refusal(f"the reset left HEAD at {head[:12]} with:\n{left[:500]}")


# ----------------------------------------------------------------------- command line


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("admit")
    a.add_argument("--pin", required=True)
    a.add_argument("--recipe", required=True)
    a.add_argument("--base", required=True)
    a.add_argument("--cwd", default=".")
    ln = sub.add_parser("lane")
    ln.add_argument("--recipe", required=True)
    ln.add_argument("--queue", required=True, help="a queue file, '-' for standard input")
    v = sub.add_parser("validate")
    v.add_argument("--root", required=True)
    v.add_argument("--recipe", required=True)
    v.add_argument("--queue", required=True)
    r = sub.add_parser("reset")
    r.add_argument("--pin", required=True)
    r.add_argument("--cwd", default=".")
    args = ap.parse_args(argv)
    try:
        if args.cmd == "admit":
            why = admission_refusal(args.cwd, args.pin, args.recipe, args.base)
            if why:
                print(f"exploratory lane refused: {why}", file=sys.stderr)
                return 1
        elif args.cmd == "lane":
            text = sys.stdin.read() if args.queue == "-" else open(args.queue).read()
            print(lane_of(text, args.recipe))
        elif args.cmd == "validate":
            validate(args.root, args.recipe, open(args.queue).read())
        elif args.cmd == "reset":
            reset(args.cwd, args.pin)
    except Refusal as e:
        print(f"exploratory lane refused: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
