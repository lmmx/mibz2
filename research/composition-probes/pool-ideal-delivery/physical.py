"""The registered atomic attempt, with a single cumulative deadline."""

from __future__ import annotations

import argparse
import json
import subprocess
import time
from pathlib import Path

import analyse
import build
import study


def attempt(out: Path, smoke: bool) -> None:
    started = time.monotonic()
    cell = "smoke" if smoke else "i9"
    # A release measurement never runs in this recipe. The smoke flag changes
    # the host, workload, worker dispatch, round count and reported purpose.
    if not smoke:
        study.ideal_screen.check_host(out, require_i9=True, require_perf=True)
        study.ideal_screen.check_checkout(expected_fingerprint=build.PERFORMANCE)
        subprocess.run(
            ["perf", "stat", "-e", study.runner.PERF_EVENTS, "--", "true"], timeout=10, check=True
        )
    build.build_all()
    study.run(cell, None, out / "cell", deadline=started + 1770)
    evidence = analyse.score(out / "cell", cell, build.command("git", "rev-parse", "HEAD"))
    elapsed = time.monotonic() - started
    if elapsed >= 1790:
        raise TimeoutError("attempt exceeded time budget")
    study.ideal_screen.save_json(out / "score.json", evidence)
    study.ideal_screen.save_json(out / "attempt.json", {"seconds": elapsed, "cell": cell})
    if smoke:
        result = "SMOKE ONLY"
    else:
        result = "VALID DIAGNOSTIC " + json.dumps(
            {
                "direct": evidence["direct"],
                "complementary": evidence["complementary"],
                "priority": evidence["prioritise"],
                "compare_wake": evidence["advance_wake_to_production_comparison"],
            },
            sort_keys=True,
        )
    (out / "outcome.txt").write_text(result + "\n")
    print(result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args()
    try:
        attempt(args.output, args.smoke)
    except (ValueError, KeyError, TypeError, AssertionError) as exc:
        (args.output / "outcome.txt").write_text(f"VOID {exc}\n")
        raise
