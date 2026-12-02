#!/usr/bin/env python3
"""Reproduce the frozen local three-build diagnostic; no adoption verdict."""

import bz2
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]


def call(args, **kwargs):
    """Run a command and retain failures."""
    return subprocess.run([str(a) for a in args], check=True, **kwargs)


def main():
    """Capture identities, validate parity, and run six paired rounds."""
    out = Path(sys.argv[1]).resolve()
    out.mkdir()  # Never overwrite earlier evidence.
    bins = ROOT / "target/worker-rescue/bin"
    corpora = ROOT / "target/worker-rescue/corpora"
    names = ("wikidata", "text", "records", "random", "pattern", "onebyte", "runs")
    paths = [corpora / f"{name}.bz2" for name in names]
    state = {
        "head": subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
        "platform": platform.platform(),
        "affinity": sorted(os.sched_getaffinity(0)),
        "cpu_max": Path("/sys/fs/cgroup/cpu.max").read_text().strip(),
        "cpuinfo": Path("/proc/cpuinfo").read_text(),
        "binaries": {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in bins.iterdir()},
        "inputs": {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in paths},
        "code_diff": subprocess.check_output(
            ["git", "diff", "4506ffb56623d8329729e1c764a0b01cf3031473", "--", "src"], text=True
        ),
    }
    if len({state["binaries"][f"ab-{arm}"] for arm in ("base", "full", "candidate")}) != 3:
        raise RuntimeError("builds must have distinct binary hashes")
    (out / "inputs.json").write_text(json.dumps(state, indent=2) + "\n")
    parity = []
    for path in paths:
        plain = bz2.decompress(path.read_bytes())
        sha = hashlib.sha256(plain).hexdigest()
        for arm in ("base", "full", "candidate"):
            for threads in (1, 2, 3):
                row = json.loads(
                    call(
                        [bins / f"ab-{arm}", "child", "mibz2", threads, path],
                        env={**os.environ, "AB_SHA256": "1"},
                        capture_output=True,
                        text=True,
                    ).stdout
                )
                row.update(build=arm, corpus=path.stem, requested_threads=threads)
                if row.get("err") or row["sha256"] != sha or row["out"] != len(plain):
                    raise RuntimeError(f"parity failed: {row}")
                parity.append(row)
    (out / "parity.json").write_text(json.dumps(parity, indent=2) + "\n")
    args = [
        bins / "ab-candidate",
        "run",
        out / "timed.jsonl",
        "--arms",
        ",".join(f"mibz2@{bins / ('ab-' + arm)}" for arm in ("base", "full", "candidate")),
        "--threads",
        "1,2,3",
        "--rounds",
        "6",
        "--spread",
        "--settle",
        "0",
        *paths,
    ]
    (out / "command.json").write_text(json.dumps([str(a) for a in args], indent=2) + "\n")
    with (out / "console.log").open("w") as log:
        call(args, stdout=log, stderr=subprocess.STDOUT)


if __name__ == "__main__":
    main()
