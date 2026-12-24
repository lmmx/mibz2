"""Dry run of bench-low-thread-worker-only-i9 (ADOPTION.md, the frozen registration), untimed.

Checks the cooperative plan, that this checkout's decoder and harness are the registered
candidate's, and the scorer's tests. Then builds the pin's `ab` as the workstation would
(`measure.prepare`) and asks `ab validate run` to accept every registered arm, thread count and
file: that calls `child.sh validate` for each arm, which builds both source trees. Only the
90 MB distinct-block corpus is left out (LOW_THREAD_WORKER_ONLY_DRY=1).
"""

import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
RECIPE = "bench-low-thread-worker-only-i9"
MEASURED = ("src", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "examples/ab.rs")
sys.path.insert(0, str(ROOT / "bench"))
import coop_measure  # noqa: E402
import cooperative  # noqa: E402


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT).returncode


def main():
    os.chdir(ROOT)
    plan = json.loads((ROOT / "bench/cooperative" / f"{RECIPE}.json").read_text())
    cooperative.validate(plan)
    for role, commit in plan["roles"].items():
        if git("cat-file", "-e", f"{commit}^{{commit}}"):
            subprocess.run(
                ["git", "fetch", "-q", "--no-tags", "--depth=1", "origin", commit], check=True
            )
        print(f"{role} {commit}")
    if git("diff", "--quiet", plan["roles"]["candidate"], "HEAD", "--", *MEASURED):
        raise SystemExit("this checkout's decoder or harness is not the registered candidate's")
    subprocess.run([sys.executable, "-B", str(HERE / "test_score.py")], check=True)
    coop_measure.prepare_batch(plan)
    m = plan["measure"]
    argv = [m["ab"], "validate", "run", "target/low-thread-worker-only-validation.jsonl"]
    argv += ["--arms", ",".join(m["arms"]), "--threads", ",".join(map(str, m["threads"]))]
    argv += ["--rounds", str(plan["rounds_per_batch"]), "--round-start", "0"]
    argv += [*m["args"], *m["files"]]
    subprocess.run(argv, check=True, env={**os.environ, "LOW_THREAD_WORKER_ONLY_DRY": "1"})
    print(f"validate-{RECIPE}: plan, pins, scorer and arms valid")


if __name__ == "__main__":
    main()
