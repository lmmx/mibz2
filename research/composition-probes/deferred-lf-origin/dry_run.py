"""Validate all four reader sources and their common CLI against the registered grid, without timing."""

import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path

import physical
from inputs import references
from stage import BASE
from transfer import ROLES, source_commit, stage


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
    if tuple(a.split("@")[0] for a in m["arms"]) != ROLES:
        raise ValueError("unexpected reader order")
    for name, (compressed, size, streaming, _) in references().items():
        if size != physical.SIZES[name] or streaming != physical.EXPECT[name]:
            raise ValueError(f"wrong output {name}")
        if name == "wikidata":
            digest = m["files"]["corpora/wikidata.bz2"]
        else:
            desc = physical.HERE / (name + ".ab16")
            ref = desc.relative_to(physical.ROOT).as_posix()
            if hashlib.sha256(desc.read_bytes()).hexdigest() != m["files"][ref]:
                raise ValueError(f"wrong descriptor {name}")
            digest = desc.read_text().split()[0]
        if digest != compressed:
            raise ValueError(f"wrong input {name}")
    (physical.ROOT / "target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=physical.ROOT / "target") as scratch:
        # The run declines any ready tree whose sources differ from the VM build, so
        # it is pinned off master (#3527's head). The dry run checks the same locked
        # sources from their 0.5.30 base, so master's drift cannot fail it.
        base = source_commit(BASE)
        for role in ROLES:
            stage(Path(scratch) / role, role, base)
    physical.cm.prepare_batch(plan)
    for batch in range(plan["batches"]):
        rounds = physical.cm.batch_rounds(plan, batch)
        argv = [
            m["ab"],
            "validate",
            "run",
            "target/deferred-validation.jsonl",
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
