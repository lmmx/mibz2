#!/usr/bin/env python3
"""The dry run of `bench-cache-or-traffic-i9` (bench/ab_recipe_ci.py): no timing decides anything here. The tests pass, the release builds
from the pinned commit, its counters count threads started later, and every arm gives one output for a file made here, with its neighbour
alive. Counts that a virtual machine does not give are made up."""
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
    run.rehearse()
    (run.ROOT / "target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=run.ROOT / "target") as t:
        work, hashes = Path(t), {}
        try:
            path, run.FILES["trial"] = shared_validate.trial(work)
            exe = run.build(work)
            share = run.shared.sh(exe, "inherits").strip()
            print(f"threads started later are counted: {share}", flush=True)
            if share != "null" and not 0.9 < float(share) < 1.1:
                raise SystemExit("the counters miss the decoder's threads")
            run.cover(exe, work / "beside.log")
            for arm, how in run.PLAN["arms"].items():
                row = run.cell(exe, {"trial": path}, arm, "trial", hashes, work / "beside.log")
                if how["kind"] and not row["beside_alive"]:
                    raise SystemExit(f"{arm}: its neighbour ended")
                print(f"{arm}: the same output", flush=True)
        finally:
            subprocess.run(["git", "-C", str(run.ROOT), "worktree", "remove", "--force", str(work / "release")], capture_output=True)
    print("bench-cache-or-traffic-i9: valid")


if __name__ == "__main__":
    main()
