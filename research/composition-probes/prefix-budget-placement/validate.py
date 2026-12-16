"""Validate both compiled children against the registered grid, without timing."""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

import physical


def main():
    plan = json.loads(physical.REG.read_bytes())
    physical.coop.validate(plan)
    problems = physical.cm.validate_measure(plan)
    if problems:
        raise ValueError(problems)
    m = plan["measure"]
    for path, digest in m["builds"].items():
        if hashlib.sha256(Path(path).read_bytes()).hexdigest() != digest:
            raise ValueError(f"stale external executable {path}")
    physical.cm.prepare_batch(plan)
    for batch in range(plan["batches"]):
        rounds = physical.cm.batch_rounds(plan, batch)
        argv = [
            m["ab"], "validate", "run", "target/placement-validation.jsonl",
            "--arms", ",".join(m["arms"]),
            "--threads", ",".join(map(str, m["threads"])),
            "--rounds", str(len(rounds)), "--round-start", str(rounds.start),
            *m["args"], *m["files"],
        ]
        subprocess.run(argv, check=True)
    subprocess.run([sys.executable, "-B", physical.HERE / "test_physical.py"], check=True)


if __name__ == "__main__":
    main()
