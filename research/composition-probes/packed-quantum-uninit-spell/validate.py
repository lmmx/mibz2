"""Validate all four compiled children against the registered grid and scorer timing contract."""

import bz2
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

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

    # End-to-end compiled child -> scorer contract check: execute all 4 real compiled children
    # via `smoke` on a multi-block synthetic bz2 fixture and verify emitted JSONL parses, matches
    # exact identical hash across all 4 arms, and satisfies `score.validate_sample_timing`.
    with tempfile.TemporaryDirectory() as td:
        fixture = Path(td) / "smoke.bz2"
        payload = (b'{"id":"Q42","type":"item","k":"0123456789abcdef"}\n' * 6000) + (b"Z" * 5000)
        compressed = bz2.compress(payload) * 4
        fixture.write_bytes(compressed)
        hashes = set()
        for arm in score.ARMS:
            proc = subprocess.run(
                [str(score.HERE / "child.sh"), "smoke", arm, "10", str(fixture)],
                capture_output=True,
                text=True,
                check=True,
            )
            sample = json.loads(proc.stdout.strip().splitlines()[-1])
            if sample.get("err") or sample.get("err_kind") is not None or sample.get("out") != len(payload) * 4:
                raise ValueError(f"{arm} smoke failed: {sample}")
            score.validate_sample_timing(sample)
            if "last_byte_s" in sample:
                raise ValueError(f"{arm} unexpectedly emitted streaming-only last_byte_s")
            hashes.add(sample["hash"])
        if len(hashes) != 1:
            raise ValueError(f"smoke hash mismatch across arms: {hashes}")

    env = dict(os.environ)
    env["PYTHONPATH"] = str(score.HERE)
    subprocess.run(
        [sys.executable, "-B", "-m", "unittest", str(score.HERE / "test_score.py")],
        check=True,
        env=env,
    )


if __name__ == "__main__":
    main()
