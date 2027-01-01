#!/usr/bin/env python3
"""The dry run of `bench-busy-neighbours-i9` (bench/ab_recipe_ci.py): no timing decides anything here. The tests pass, the release
builds from the pinned commit, the release's dispatch gives each
arm the decoder the plan names on the i9, and every arm gives one output for a file made here, with its neighbours alive."""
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
    # (processors 0-9 of the i9-10900K are one a core, and 10-19 their second threads)
    size = {"0-4": "5:5", "0-9": "10:10", None: "20:10"}
    want = {f"{how['threads']}:{size[how['cpus']]}": how["route"] for how in run.PLAN["arms"].values()} | {f"{run.PLAN['beside_threads']}:{len(run.PLAN['beside_cpus'])}:{len(run.PLAN['beside_cpus'])}": run.PLAN["beside_route"]}
    run.small_machine()
    (run.ROOT / "target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=run.ROOT / "target") as t:
        work, hashes = Path(t), {}
        try:
            path, run.FILES["trial"] = shared_validate.trial(work)
            exe = run.build(work)
            for spec, route in want.items():
                got = run.shared.sh(exe, "routes", spec).strip()
                if got != f"{spec} {route}":
                    raise SystemExit(f"on the i9 the dispatch gives {got}, and the plan says {route}")
                print(f"threads:processors:cores {got}", flush=True)
            for arm, how in run.PLAN["arms"].items():
                row = run.cell(exe, {"trial": path}, arm, "trial", hashes, work / "beside.log")
                if row["route"] != how["route"] or how["beside"] and not row["beside_alive"]:
                    raise SystemExit(f"{arm}: {row}")
                print(f"{arm}: the same output", flush=True)
        finally:
            subprocess.run(["git", "-C", str(run.ROOT), "worktree", "remove", "--force", str(work / "release")], capture_output=True)
    print("bench-busy-neighbours-i9: valid")


if __name__ == "__main__":
    main()
