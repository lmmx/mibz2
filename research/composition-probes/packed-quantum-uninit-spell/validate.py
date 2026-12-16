"""Validate all four compiled children against the registered grid, without timing."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

import score


def main():
    plan = json.loads(score.REG.read_bytes())
    score.coop.validate(plan)
    problems = score.cm.validate_measure(plan)
    if problems:
        raise ValueError(problems)
    m = plan["measure"]
    for path, digest in m["builds"].items():
        if hashlib.sha256(Path(path).read_bytes()).hexdigest() != digest:
            raise ValueError(f"stale external executable {path}")
    score.cm.prepare_batch(plan)
    for batch in range(plan["batches"]):
        rounds = score.cm.batch_rounds(plan, batch)
        argv = [
            m["ab"],
            "validate",
            "run",
            "target/pq-uninit-spell-validation.jsonl",
            "--arms",
            ",".join(m["arms"]),
            "--threads",
            ",".join(map(str, m["threads"])),
            "--rounds",
            str(len(rounds)),
            "--round-start",
            str(rounds.start),
            *m["args"],
            *m["files"],
        ]
        subprocess.run(argv, check=True)
    bad = subprocess.run(
        [
            str(score.HERE / "child.sh"),
            "validate",
            "--arms",
            "unknown_arm",
        ],
        capture_output=True,
    )
    if bad.returncode != 2:
        raise ValueError(f"expected unknown arm rejection with exit 2, got {bad.returncode}")
    env = dict(os.environ)
    env["PYTHONPATH"] = str(score.HERE)
    subprocess.run(
        [sys.executable, "-B", "-m", "unittest", str(score.HERE / "test_score.py")],
        check=True,
        env=env,
    )


if __name__ == "__main__":
    main()
