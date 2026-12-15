"""Discover compiled-harness dry runs from the recipe definitions at a pinned commit."""

from pathlib import Path
import re
import subprocess


CHECK = "ab-recipe-validation"
VALIDATOR = r"^validate-(bench-[a-z0-9-]+):"


def recipes(cwd, pin):
    """Only inspect the pin's Justfiles. The admission readers never execute them."""
    result = subprocess.run(
        ["git", "grep", "-h", "-E", VALIDATOR, pin, "--", "Justfile", ".just"],
        cwd=cwd,
        capture_output=True,
        text=True,
    )
    if result.returncode not in (0, 1):
        raise ValueError(
            f"cannot read benchmark dry-run definitions at {pin}: {result.stderr.strip()}"
        )
    return sorted({name for name in re.findall(VALIDATOR, result.stdout, re.MULTILINE)})


def refusal(cwd, pin, recipe, args, read_checks):
    """Return the mechanical reason a compiled-harness recipe cannot be admitted."""
    if recipe not in recipes(cwd, pin):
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


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[1]
    for recipe in recipes(root, "HEAD"):
        subprocess.run(["just", f"validate-{recipe}"], cwd=root, check=True)
