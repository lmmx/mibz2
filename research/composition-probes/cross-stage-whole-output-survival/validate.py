"""Validate all four compiled external arms against the registered cooperative grid (no timing)."""

import hashlib
import json
import subprocess
import sys
from pathlib import Path

import score


def main():
    plan = json.loads(score.REG.read_bytes())
    score.coop.validate(plan)
    problems = score.cm.validate_measure(plan)
    if problems:
        raise ValueError(problems)
    m = plan["measure"]
    for path, digest in m["builds"].items():
        got = hashlib.sha256((score.ROOT / path).read_bytes()).hexdigest()
        if got != digest:
            raise ValueError(f"stale external executable {path}: {got} != {digest}")
    score.cm.prepare_batch(plan)
    for batch in range(plan["batches"]):
        rounds = score.cm.batch_rounds(plan, batch)
        argv = [
            m["ab"],
            "validate",
            "run",
            "target/cross-stage-spell-direct-validation.jsonl",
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
        subprocess.run(argv, cwd=score.ROOT, check=True)
    subprocess.run([sys.executable, "-B", str(score.HERE / "test_score.py")], check=True)


if __name__ == "__main__":
    main()
