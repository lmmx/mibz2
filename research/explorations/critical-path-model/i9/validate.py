#!/usr/bin/env python3
"""The dry run of `bench-critical-path-i9` (bench/ab_recipe_ci.py): no timing decides anything here.

The tests pass; `frozen.json` is what the code and the published receipts give; the release and the patched build both
build from the pinned commit; and every contract, worker count and change decodes a file made here to one hash, the
release's `decode`'s. The run's own files need lbzip2 to be made, which a runner lacks: the run checks their digests."""
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import critical_path as measure  # noqa: E402
import predict  # noqa: E402


def main() -> None:
    subprocess.run([sys.executable, "-B", str(HERE.parent / "test_critical_path.py")], check=True)
    subprocess.run([sys.executable, "-B", str(HERE.parent / "predict.py"), "check"], check=True)
    tag = measure.shared.sh("git", "-C", measure.ROOT, "ls-remote", "origin", f"refs/tags/{measure.PLAN['release']}^{{}}").split()
    if tag and tag[0] != measure.PLAN["commit"]:
        raise SystemExit(f"{measure.PLAN['release']} is {tag[0]}, plan.json pins {measure.PLAN['commit']}")
    subprocess.run(["git", "-C", str(measure.ROOT), "fetch", "-q", "origin", measure.PLAN["commit"]], check=True)
    sys.path.insert(0, str(measure.ROOT / "research/cost-map/recalibration"))
    import validate as shared_validate  # (the recalibration's: a file of made-up words)
    (measure.ROOT / "target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=measure.ROOT / "target") as t:
        work = Path(t)
        try:
            path, measure.FILES["trial"] = shared_validate.trial(work)
            exe = {k: measure.build(work, k) for k in (False, True)}
            c = measure.Calls(work, {"trial": path}, "perf")
            c.run(exe[False], "one", 1, "trial", 1)
            for contract in predict.CONTRACTS:
                for threads in predict.THREADS:
                    c.run(exe[False], contract, threads, "trial", 1)
                for i in measure.CHANGES.values():
                    c.run(exe[True], contract, 10, "trial", 1, i["change"])
                print(f"{contract}: one output from every build, worker count and change", flush=True)
        finally:
            for k in ("release", "held"):
                subprocess.run(["git", "-C", str(measure.ROOT), "worktree", "remove", "--force", str(work / k)], capture_output=True)
    print("bench-critical-path-i9: valid")


if __name__ == "__main__":
    main()
