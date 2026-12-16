"""Discover compiled-harness dry runs from the recipe definitions at a pinned commit."""

import json
import os
from pathlib import Path
import re
import subprocess
import sys


CHECK = "ab-recipe-validation"
VALIDATOR = r"^validate-(bench-[a-z0-9-]+)((?: [A-Za-z_][A-Za-z0-9_-]*)*):"
GIT_VALIDATOR = r"^validate-bench-[a-z0-9-]+( [A-Za-z_][A-Za-z0-9_-]*)*:"
QUEUE = "bench/workstation-queue.txt"
JUSTFILES = ("Justfile", ".just")
# Existing recipe definitions, including the release drivers which accept historical
# harnesses. Carry these exact definitions forward until their plans change.
LEGACY_RECIPES = "4d9f74d8508caa282f78a20bf35868e036936a99"


def _git(cwd, *args):
    return subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True)


def _just_definitions(cwd, pin, recipe):
    header = rf"^{re.escape(recipe)}[ :]"
    files = _git(cwd, "grep", "-l", "-E", header, pin, "--", *JUSTFILES)
    if files.returncode not in (0, 1):
        raise ValueError(f"cannot locate {recipe} at {pin}: {files.stderr.strip()}")
    definitions = []
    for path in files.stdout.splitlines():
        source = _git(cwd, "show", path)
        if source.returncode:
            raise ValueError(f"cannot read {path}: {source.stderr.strip()}")
        definitions.extend(
            re.findall(
                rf"{header}[^\n]*\n(?:[ \t][^\n]*(?:\n|$)|\n)*",
                source.stdout,
                re.MULTILINE,
            )
        )
    return definitions


def _legacy_pin(cwd):
    if _git(cwd, "cat-file", "-e", f"{LEGACY_RECIPES}^{{commit}}").returncode:
        subprocess.run(
            ["git", "fetch", "-q", "--no-tags", "origin", LEGACY_RECIPES],
            cwd=cwd,
            capture_output=True,
            timeout=30,
            check=True,
        )
    return LEGACY_RECIPES


def _requires_declaration(cwd, pin, recipe):
    if _git(cwd, "cat-file", "-e", f"{pin}:bench/ab_recipe_ci.py").returncode:
        return False
    plan_path = f"bench/cooperative/{recipe}.json"
    plan = _git(cwd, "show", f"{pin}:{plan_path}")
    if plan.returncode == 0 and isinstance(json.loads(plan.stdout).get("measure"), dict):
        prior = _git(cwd, "show", f"{_legacy_pin(cwd)}:{plan_path}")
        return plan.stdout != prior.stdout
    definitions = _just_definitions(cwd, pin, recipe)
    for definition in definitions:
        body = definition.replace("\\\n", " ")
        # The direct Just recipes name the ab executable or its AB variable.
        # Delegated drivers can declare their own validation recipe.
        if re.search(r"\bab\b", body, re.IGNORECASE) and re.search(
            r"\brun\b[^\n]*\s--arms\b", body
        ):
            return definitions != _just_definitions(cwd, _legacy_pin(cwd), recipe)
    return False


def recipes(cwd, pin):
    """Only inspect the pin's Justfiles. The admission readers never execute them."""
    result = _git(cwd, "grep", "-h", "-E", GIT_VALIDATOR, pin, "--", *JUSTFILES)
    if result.returncode not in (0, 1):
        raise ValueError(
            f"cannot read benchmark dry-run definitions at {pin}: {result.stderr.strip()}"
        )
    return sorted({name for name, _ in re.findall(VALIDATOR, result.stdout, re.MULTILINE)})


def parameterised(cwd, pin):
    """Validators that take the queue's arguments: {recipe: number of parameters}."""
    result = _git(cwd, "grep", "-h", "-E", GIT_VALIDATOR, pin, "--", *JUSTFILES)
    if result.returncode not in (0, 1):
        raise ValueError(f"cannot read benchmark dry-run definitions at {pin}: {result.stderr.strip()}")
    found = re.findall(VALIDATOR, result.stdout, re.MULTILINE)
    return {name: len(params.split()) for name, params in found if params.strip()}


def queue_args(cwd, pin, recipe):
    """The `args=` of every queue row of the recipe at the pin, each as a list."""
    queue = _git(cwd, "show", f"{pin}:{QUEUE}")
    if queue.returncode:
        raise ValueError(f"cannot read {QUEUE} at {pin}: {queue.stderr.strip()}")
    rows = []
    for line in queue.stdout.splitlines():
        fields = line.split()
        if len(fields) < 2 or fields[0] != recipe or line.lstrip().startswith("#"):
            continue
        given = [f[5:] for f in fields[2:5] if f.startswith("args=")]
        if given and given[0]:
            rows.append(given[0].split(","))
    return rows


def refusal(cwd, pin, recipe, args, read_checks):
    """Return the mechanical reason a compiled-harness recipe cannot be admitted."""
    if not re.fullmatch(r"bench-[a-z0-9-]+", recipe):
        return None
    if recipe not in recipes(cwd, pin):
        if _requires_declaration(cwd, pin, recipe):
            return f"{recipe} at {pin[:12]} needs validate-{recipe} for its compiled A/B plan"
        return None
    taken = parameterised(cwd, pin).get(recipe)
    if taken is None:
        if args:
            return f"{recipe} at {pin[:12]} has queue arguments outside the validated default plan"
    elif list(args) not in queue_args(cwd, pin, recipe) or len(args) != taken:
        # a parameterised validator covers exactly the queue rows the commit carries
        return f"{recipe} at {pin[:12]} has queue arguments {','.join(args) or '(none)'} that no validated queue row carries"
    runs = read_checks()
    checks = runs.get("check_runs", [])
    if runs.get("total_count", 0) > len(checks):
        return f"cannot read every check on {pin[:12]}"
    matching = [
        check
        for check in checks
        if check.get("name") == CHECK
        and check.get("head_sha") == pin
        and (check.get("app") or {}).get("slug") == "github-actions"
    ]
    latest = max(matching, key=lambda check: check["id"], default={})
    if (latest.get("status"), latest.get("conclusion")) != ("completed", "success"):
        return f"{CHECK} must succeed for {recipe} at {pin[:12]}"
    return None


def signal_refusal(cwd, pin, recipe, read_checks, queue_at="HEAD"):
    """Refuse a ready signal whose pin does not carry the queue rows the workstation will run.

    The runner takes a recipe's arguments from the default branch's queue but admits the pin only
    for the rows its own commit carries, so a release's rows merged after the tag commit exist
    only at later commits. Check every row of the default branch's queue (`queue_at`) at the pin.
    """
    rows = queue_args(cwd, queue_at, recipe) or [[]]
    for args in rows:
        problem = refusal(cwd, pin, recipe, args, read_checks)
        if problem:
            return f"{problem}; signal a commit that carries the queue rows (the queue-row merge, not the tag commit)"
    return None


def _checks(repo, pin):
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repo):
        raise ValueError("workstation queue does not name a GitHub repository")
    result = subprocess.run(
        [os.environ.get("GH", "gh"), "api", f"repos/{repo}/commits/{pin}/check-runs?per_page=100"],
        capture_output=True,
        text=True,
        timeout=30,
        check=True,
    )
    checks = json.loads(result.stdout)
    if not isinstance(checks, dict) or not isinstance(checks.get("check_runs"), list):
        raise ValueError("unreadable GitHub check results")
    return checks


def admit(pin, recipe, repo, args):
    """Check the exact ready pin without reading or executing anything from its checkout."""
    if not re.fullmatch(r"[0-9a-f]{40}", pin):
        raise SystemExit("benchmark admission needs the exact ready commit")
    try:
        problem = refusal(Path.cwd(), pin, recipe, args, lambda: _checks(repo, pin))
    except (ValueError, OSError, subprocess.SubprocessError) as e:
        raise SystemExit(f"cannot verify benchmark validation: {e}") from None
    if problem:
        raise SystemExit(problem)


def signal(pin, recipe, repo):
    """Run at signal time, before the ready tag moves, against the default branch's queue."""
    if not re.fullmatch(r"[0-9a-f]{40}", pin):
        raise SystemExit("a ready signal needs the exact commit")
    try:
        problem = signal_refusal(Path.cwd(), pin, recipe, lambda: _checks(repo, pin))
    except (ValueError, OSError, subprocess.SubprocessError) as e:
        raise SystemExit(f"cannot verify benchmark validation: {e}") from None
    if problem:
        raise SystemExit(problem)


def run_validators(root):
    """Run each declared dry run with the recipe checkout and its own build."""
    taken = parameterised(root, "HEAD")
    for recipe in recipes(root, "HEAD"):
        if recipe not in taken:
            subprocess.run(["just", f"validate-{recipe}"], cwd=root, check=True)
            continue
        for args in queue_args(root, "HEAD", recipe):
            if len(args) != taken[recipe]:
                raise SystemExit(f"{recipe}: queue args {args} do not fit its validator")
            subprocess.run(["just", f"validate-{recipe}", *args], cwd=root, check=True)


if __name__ == "__main__":
    match sys.argv[1:]:
        case []:
            run_validators(Path(__file__).resolve().parents[1])
        case ["admit", pin, recipe, repo, *args]:
            admit(pin, recipe, repo, args)
        case ["signal", pin, recipe, repo]:
            signal(pin, recipe, repo)
        case _:
            raise SystemExit(
                "usage: ab_recipe_ci.py [admit PIN RECIPE REPO [ARGS...] | signal PIN RECIPE REPO]"
            )
