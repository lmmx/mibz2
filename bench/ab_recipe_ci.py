"""Discover compiled-harness dry runs from the recipe definitions at a pinned commit."""

import json
import os
from pathlib import Path
import re
import subprocess
import sys


CHECK = "ab-recipe-validation"
VALIDATOR = r"^validate-(bench-[a-z0-9-]+):"
JUSTFILES = ("Justfile", ".just")


def _git(cwd, *args):
    return subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True)


def _requires_declaration(cwd, pin, recipe):
    # Older pinned recipes predate this contract. Validate every declared dry run
    # regardless of the age of its harness, but require declarations prospectively.
    if _git(cwd, "cat-file", "-e", f"{pin}:bench/ab_recipe_ci.py").returncode:
        return False
    plan = _git(cwd, "show", f"{pin}:bench/cooperative/{recipe}.json")
    if plan.returncode == 0 and isinstance(json.loads(plan.stdout).get("measure"), dict):
        return True
    header = rf"^{re.escape(recipe)}([ :])"
    files = _git(cwd, "grep", "-l", "-E", header, pin, "--", *JUSTFILES)
    if files.returncode not in (0, 1):
        raise ValueError(f"cannot locate {recipe} at {pin}: {files.stderr.strip()}")
    for path in files.stdout.splitlines():
        source = _git(cwd, "show", path)
        if source.returncode:
            raise ValueError(f"cannot read {path}: {source.stderr.strip()}")
        definition = re.search(
            rf"{header}[^\n]*\n((?:[ \t][^\n]*(?:\n|$)|\n)*)",
            source.stdout,
            re.MULTILINE,
        )
        if definition:
            body = definition[2].replace("\\\n", " ")
            # Direct Just recipes name the ab executable or its AB variable.
            # Delegating recipes can declare the dry run for their own driver.
            if re.search(r"\bab\b", body, re.IGNORECASE) and re.search(
                r"\brun\b[^\n]*\s--arms\b", body
            ):
                return True
    return False


def recipes(cwd, pin):
    """Only inspect the pin's Justfiles. The admission readers never execute them."""
    result = _git(cwd, "grep", "-h", "-E", VALIDATOR, pin, "--", *JUSTFILES)
    if result.returncode not in (0, 1):
        raise ValueError(
            f"cannot read benchmark dry-run definitions at {pin}: {result.stderr.strip()}"
        )
    return sorted({name for name in re.findall(VALIDATOR, result.stdout, re.MULTILINE)})


def refusal(cwd, pin, recipe, args, read_checks):
    """Return the mechanical reason a compiled-harness recipe cannot be admitted."""
    if not re.fullmatch(r"bench-[a-z0-9-]+", recipe):
        return None
    if recipe not in recipes(cwd, pin):
        if _requires_declaration(cwd, pin, recipe):
            return f"{recipe} at {pin[:12]} needs validate-{recipe} for its compiled A/B plan"
        return None
    if args:
        return f"{recipe} at {pin[:12]} has queue arguments outside the validated default plan"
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


def run_validators(root):
    """Run each declared dry run with the recipe checkout and its own build."""
    for recipe in recipes(root, "HEAD"):
        subprocess.run(["just", f"validate-{recipe}"], cwd=root, check=True)


if __name__ == "__main__":
    match sys.argv[1:]:
        case []:
            run_validators(Path(__file__).resolve().parents[1])
        case ["admit", pin, recipe, repo, *args]:
            admit(pin, recipe, repo, args)
        case _:
            raise SystemExit("usage: ab_recipe_ci.py [admit PIN RECIPE REPO [ARGS...]]")
