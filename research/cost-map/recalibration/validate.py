#!/usr/bin/env python3
"""The dry run of `bench-recalibrate-model-i9 TARGET REFERENCE MODES` (bench/ab_recipe_ci.py).

The queue row must pin both releases to their tags' commits. Both are built as the run builds them,
every mode decodes the calibration file's one copy to the pinned output, and the file's counts are
plan.json's. The target's ledger must be there, for its commit and under these stage rules: it says
that the rules know the code of this release. The recalibration's own tests run too. `perf` itself is not tried: a runner has no counters."""

from __future__ import annotations

import json
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path[:0] = [str(HERE), str(ROOT / "bench")]
import measure  # noqa: E402
import release_plan_validate as rows  # noqa: E402

RECIPE = "bench-recalibrate-model-i9"


def main() -> None:
    target, reference, modes = sys.argv[1:4]
    names = list(measure.PLAN["modes"]) if modes == "all" else modes.split("+")
    if set(names) - set(measure.PLAN["modes"]):
        raise SystemExit(f"{RECIPE}: no such mode in {modes}")
    found = [refs for args, refs in rows.queue_rows((ROOT / "bench/workstation-queue.txt").read_text(), RECIPE) if args == f"{target},{reference},{modes}"]
    if len(found) != 1:
        raise SystemExit(f"{RECIPE}: {len(found)} queue rows with args={target},{reference},{modes}")
    for tag in (target, reference):
        pin, got = found[0].get(tag, ""), rows.resolve(ROOT, tag)
        if pin != got:
            raise SystemExit(f"{RECIPE}: {tag} is {got}, the queue row pins {pin or 'nothing'}")
    ledger = json.loads((HERE.parent / "calibrations" / target / "ledger.json").read_text())
    if ledger["commit"] != found[0][target] or ledger["stages_sha256"] != measure.sha256(HERE / "stages.py"):
        raise SystemExit(f"{RECIPE}: {target}'s ledger is of another commit or other stage rules: just recalibrate-ledger {target}")
    measure.subprocess.run([sys.executable, "-B", str(HERE / "test_recalibration.py")], check=True)
    (ROOT / "target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=measure.ROOT / "target") as t:
        work = Path(t)
        try:
            files = measure.corpora(work / "corpora", ["x1"])
            if measure.count(work, files)["x1"] != measure.PLAN["files"]["x1"]["counts"]:
                raise SystemExit(f"{RECIPE}: x1's counts are not plan.json's")
            for tag in (target, reference):
                tree = measure.build(tag, work / "trees")
                run = measure.Runner(work, files, None, 0)
                for m in names if tag == target else [m for m in names if m in measure.PLAN["reference_modes"]]:
                    run.check(measure.sh(*run.command(tree, m, "x1")), "x1")
                    print(f"{tag} {m}: the pinned output", flush=True)
        finally:
            for tag in (target, reference):
                measure.subprocess.run(["git", "-C", str(ROOT), "worktree", "remove", "--force", str(work / "trees" / tag)], capture_output=True)
    print(f"{RECIPE}: {target} against {reference}, {'+'.join(names)}: valid")


if __name__ == "__main__":
    main()
