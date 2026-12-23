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
    checks = (physical.HERE / "data/reader/identity.jsonl").read_text().splitlines()
    seen = set()
    for line in checks:
        row = json.loads(line)
        name = row["input"] if row["input"] != "wiki" else "wikidata"
        key = name, row["threads"], row["arm"]
        if key in seen:
            raise ValueError(f"duplicate reference {key}")
        seen.add(key)
        if row["hash"] != physical.EXPECT[name] or row["out"] != physical.SIZES[name]:
            raise ValueError(f"wrong reference {name}")
        if name == "wikidata":
            digest = m["files"]["corpora/wikidata.bz2"]
        else:
            path = physical.HERE / (name + ".ab16")
            ref = path.relative_to(physical.ROOT).as_posix()
            if hashlib.sha256(path.read_bytes()).hexdigest() != m["files"][ref]:
                raise ValueError(f"wrong descriptor {name}")
            digest = path.read_text().split()[0]
        if digest != row["compressed"]:
            raise ValueError(f"wrong input {name}")
    if seen != {
        (n, t, a) for n in physical.EXPECT for t in (1, 4) for a in ("stock", "test")
    }:
        raise ValueError("incomplete references")
    physical.cm.prepare_batch(plan)
    for batch in range(plan["batches"]):
        rounds = physical.cm.batch_rounds(plan, batch)
        argv = [
            m["ab"],
            "validate",
            "run",
            "target/distance-validation.jsonl",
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
    subprocess.run(
        [sys.executable, "-B", physical.HERE / "test_physical.py"], check=True
    )


if __name__ == "__main__":
    main()
