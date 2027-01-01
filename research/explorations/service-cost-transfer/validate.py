#!/usr/bin/env python3
"""The dry run of `bench-service-cost-i9` (bench/ab_recipe_ci.py): no timing decides anything here.

The tests pass, the release builds from the pinned commit, and every contract and thread count decodes a file made here
to one hash, the release's `decode`'s, with processor time beside each wall. The run's own files need lbzip2 to be made,
which a runner lacks: the run checks their digests."""
import importlib.util
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE)]
import run  # noqa: E402
import transfer as T  # noqa: E402

spec = importlib.util.spec_from_file_location("recalibration_validate", T.ROOT / "research/cost-map/recalibration/validate.py")
shared_validate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(shared_validate)


def main() -> None:
    subprocess.run([sys.executable, "-B", str(HERE / "test_transfer.py")], check=True)
    plan, sh = T.PLAN, run.shared.sh
    missing = [f for f in (*plan["known"], *plan["held_out"], *plan["apart"]) if not {"sha256", "out"} <= set(run.FILES.get(f, {}))]
    if missing:
        raise SystemExit(f"no digest or length for {missing}")
    tag = sh("git", "-C", T.ROOT, "ls-remote", "origin", f"refs/tags/{plan['release']}^{{}}").split()
    if tag and tag[0] != plan["commit"]:
        raise SystemExit(f"{plan['release']} is {tag[0]}, plan.json pins {plan['commit']}")
    subprocess.run(["git", "-C", str(T.ROOT), "fetch", "-q", "origin", plan["commit"]], check=True)
    (T.ROOT / "target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=T.ROOT / "target") as t:
        work = Path(t)
        try:
            path, run.FILES["trial"] = shared_validate.trial(work)
            c = run.Calls(work, run.build(work), {"trial": path}, "perf")
            for contract, threads in T.CELLS:
                row = c.timed(contract, threads, "trial", 1)
                if not row["cpu"][0] > 0.5 * row["ms"][0]:
                    raise SystemExit(f"{contract} {threads}: processor time {row['cpu']} beside {row['ms']}")
                print(f"{contract} {threads}: the same output", flush=True)
        finally:
            subprocess.run(["git", "-C", str(T.ROOT), "worktree", "remove", "--force", str(work / "release")], capture_output=True)
    print("bench-service-cost-i9: valid")


if __name__ == "__main__":
    main()
