#!/usr/bin/env python3
"""The dry run of `bench-busy-neighbours-i9` (bench/ab_recipe_ci.py): no timing decides anything here. The tests pass, the release
builds from the pinned commit, and every contract and arm gives one output for a file made here, with its neighbours alive."""
import importlib.util
import os
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE)]
import run  # noqa: E402

spec = importlib.util.spec_from_file_location("recalibration_validate", run.ROOT / "research/cost-map/recalibration/validate.py")
shared_validate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(shared_validate)


def main() -> None:
    subprocess.run([sys.executable, "-B", str(HERE / "test_score.py")], check=True)
    if missing := [f for f in run.PLAN["files"] if not {"sha256", "out"} <= set(run.FILES.get(f, {}))]:
        raise SystemExit(f"no digest or length for {missing}")
    subprocess.run(["git", "-C", str(run.ROOT), "fetch", "-q", "--no-tags", "origin", run.PLAN["commit"]], check=True)
    if (os.cpu_count() or 1) < 4:
        raise SystemExit("four processors are needed to keep the neighbours apart")
    run.small_machine()
    (run.ROOT / "target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=run.ROOT / "target") as t:
        work, hashes = Path(t), {}
        try:
            path, run.FILES["trial"] = shared_validate.trial(work)
            exe = run.build(work)
            for contract, arms in run.PLAN["cells"].items():
                for arm in arms:
                    row = run.cell(exe, {"trial": path}, contract, arm, "trial", hashes, work / "beside.log")
                    if run.PLAN["arms"][arm]["beside"] and not row["beside_alive"]:
                        raise SystemExit(f"{contract} {arm}: a neighbour ended")
                    print(f"{contract}, {arm}: the same output", flush=True)
        finally:
            subprocess.run(["git", "-C", str(run.ROOT), "worktree", "remove", "--force", str(work / "release")], capture_output=True)
    print("bench-busy-neighbours-i9: valid")


if __name__ == "__main__":
    main()
