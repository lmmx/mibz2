#!/usr/bin/env python3
"""Emit the immutable schema-2 comparison or check its exact inputs. Never launch it."""

import argparse
import json
import sys

from prepare import HERE, ROOT, ARMS, RUST, digest, require
import stage

NAME = "bench-direct-handoff-volume-i9"
OWNER = "decoder-composition--direct-handoff-volume"
PLAN = ROOT / "bench" / "cooperative" / f"{NAME}.json"
BASE = stage.BASE
CANDIDATE = "fd3c78d9746592e93568ec7188e05777545a8e43"
RULE_PIN = "a8e6880debb4f5bea6214f017ad4e38c0d4120b7"
BATCH_PIN = "a316978e42c6c63a720cdce1dfb6890cb05a016b"
DIR = str(HERE.relative_to(ROOT))
CHILD = DIR + "/child.sh"
FILES = ["wikidata-x4", "wikidata-distinct", "wikidata", "text"]
WIDTHS = [1, 8, 10, 20]
REGIME = [
    "env.cpus_allowed",
    "env.cores",
    "env.core_cpus",
    "env.cpu_quota.state",
    "env.cpu_quota.cpus",
    "env.machine.cpufreq_driver",
    "env.machine.governor",
    "env.machine.epp",
    "env.machine.turbo",
]


def paths():
    overlay = [
        "s.patch",
        "sparse.rs",
        "stage.py",
        "local.py",
        "inputs.py",
        "codegen.py",
        "results-S/manifest.txt",
    ]
    bench = [
        "RULE.md",
        "BATCHES.md",
        "expected.txt",
        "reference.rs",
        "child.sh",
        "materialize.py",
        "meter.rs",
        "resource.rs",
        "meter_stage.py",
        "prepare.py",
        "registration.py",
        "score.py",
        "test_score.py",
        "validate.py",
        "keep-raw.patch",
    ]
    return [HERE.parent / n for n in overlay] + [HERE / n for n in bench]


def registration():
    return {
        "schema": 2,
        "investigation": OWNER,
        "purpose": "comparative-development",
        "roles": {"baseline": BASE, "candidate": CANDIDATE},
        "question": "On Wikidata x4 can the public 10-thread call return sooner by recovering the exact RLE1 list from completed ordered rank queues? What remains outside plan and finish?",
        "decision_rule": f"{DIR}/RULE.md at {RULE_PIN} with the pre-submission budget correction in {DIR}/BATCHES.md at {BATCH_PIN}. One attempt. Only unmetered paired api_s decides. Verify complete identity and coverage. No adoption.",
        "note": "The candidate is the exact overlay (s.patch and sparse.rs) on the verified base. Four public cells per input per round at each thread count, plus default-layout diagnostic copies. The latter force direct at 1 and 8. Retain raw diagnostic and disassembly records under the batch checksum. No retries.",
        "compiler": RUST,
        "measure_module_sha256": "9dddfbc23c72f70da3b74e639ba57c6ea07b371fbe43f07891c9a4cae155a1b1",
        "sources": {str(p.relative_to(ROOT)): digest(p) for p in paths()},
        "batches": 4,
        "rounds_per_batch": 3,
        "warmups": 1,
        "batch_seconds": 1800,
        "budget_seconds": 6000,
        "investigation_budget_seconds": 7200,
        "measure": {
            "ab": "target/release/examples/ab",
            "prepare": ["cargo", "build", "--release", "--example", "ab", "--locked"],
            "arms": [f"{a}@{CHILD}" for a in ARMS],
            "threads": WIDTHS,
            "files": {f"{DIR}/{name}.json": digest(HERE / f"{name}.json") for name in FILES},
            "args": ["--settle", "2", "--unpinned", "--prespin-ms", "100", "--machine-state"],
            "settle": {"seconds": 45, "interval": 1},
            "telemetry": True,
            "archive_raw": True,
            "regime": {"equal": REGIME},
            "builds": {CHILD: digest(HERE / "child.sh")},
        },
    }


def verify(path=PLAN):
    actual = json.loads(path.read_text())
    expected = registration()
    require(actual == expected, "registration inputs changed")
    # Dictionary equality does not bind a list of files in iteration order.
    require(
        list(actual["measure"]["files"]) == list(expected["measure"]["files"]), "file order changed"
    )
    return actual


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--check", action="store_true")
    if p.parse_args().check:
        verify()
        print("registered inputs match")
    else:
        json.dump(registration(), sys.stdout, indent=2)
        print()
