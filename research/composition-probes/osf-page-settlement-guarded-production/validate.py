#!/usr/bin/env python3
"""Validate batch plans, compiled arms, and scorer tests for bench-osf-settled-guarded-i9."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import score  # noqa: E402


def main() -> None:
    plan = json.loads(score.REG.read_bytes())
    score.coop.validate(plan)
    problems = score.cm.validate_measure(plan)
    if problems:
        raise ValueError(problems)
    m = plan["measure"]
    for path, digest in m["builds"].items():
        if hashlib.sha256((score.ROOT / path).read_bytes()).hexdigest() != digest:
            raise ValueError(f"stale external executable {path}")
    score.cm.prepare_batch(plan)
    for batch in range(plan["batches"]):
        rounds = score.cm.batch_rounds(plan, batch)
        argv = [
            m["ab"],
            "validate",
            "run",
            "target/osf-settled-guarded-validation.jsonl",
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
    subprocess.run([sys.executable, "-B", str(HERE / "test_score.py")], cwd=score.ROOT, check=True)


if __name__ == "__main__":
    main()
