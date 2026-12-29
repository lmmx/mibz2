"""Check the archived VM receipts offline. Does not compile or perform a timing run."""

import argparse
import hashlib
import json
import subprocess as sp
import sys
import tempfile
from pathlib import Path

from score import ARMS, INPUTS, LAYOUTS, MANIFEST, SOURCES, require

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"
PIN = "286bccb0cac00885364116ba5eacf096dee65d7b"


def checks(command, records):
    """Compare executable summaries to their archived text, byte for byte."""
    actual = sp.check_output([sys.executable, "-B", *command], cwd=HERE)
    require(
        actual == b"".join((RESULTS / p).read_bytes() for p in records), "mismatch " + command[0]
    )
    print(command[0], "matches", *records, flush=True)


def trace_hash(tree):
    """Hash the actual compiler inputs for the traced transfer example."""
    files = sorted(p for p in (tree / "src").rglob("*") if p.is_file())
    files.extend(
        tree / n
        for n in (
            "Cargo.toml",
            "Cargo.lock",
            "README.md",
            "rust-toolchain.toml",
            "examples/transfer.rs",
        )
    )
    h = hashlib.sha256()
    for path in files:
        h.update(
            path.relative_to(tree).as_posix().encode()
            + b"\0"
            + hashlib.sha256(path.read_bytes()).digest()
        )
    return h.hexdigest()


def traces():
    """Regenerate even the rejected arms and verify against the archived build trees."""
    hashes = json.loads((RESULTS / "traced-sources.json").read_text())
    require(
        set(hashes)
        == {
            line.split()[1]
            for line in (RESULTS / "screen-binaries.sha256").read_text().splitlines()
        },
        "traced set",
    )
    with tempfile.TemporaryDirectory() as td:
        for arm, digest in hashes.items():
            tree = Path(td) / arm
            sp.run(
                [sys.executable, "-B", "stage.py", str(tree), arm, "--trace"], cwd=HERE, check=True
            )
            require(trace_hash(tree) == digest, "traced source " + arm)
    print(len(hashes), "regenerated screen source trees match", flush=True)


def methods(directory):
    """Check the method inventory against the exact rehearsal commit in a Git checkout."""
    root = HERE.parents[2]
    prefix = HERE.relative_to(root).as_posix()
    for line in (directory / "method.sha256").read_text().splitlines():
        sig, name = line.split()
        data = sp.check_output(["git", "show", PIN + ":" + prefix + "/" + name], cwd=root)
        require(hashlib.sha256(data).hexdigest() == sig, "method mismatch " + name)


def rehearsal(directory):
    """Read every rehearsal key, subprocess identity, worker count and length."""
    require((directory / "commit.txt").read_text().strip() == PIN, "wrong rehearsal pin")
    run = directory / "run"
    require(json.loads((run / "machine.json").read_text()) == {"mode": "rehearsal"}, "wrong mode")
    require(
        not (run / "score.json").exists() and not (run / "rows.jsonl").exists(), "physical data"
    )
    log = [
        item
        for a in ARMS
        for l in LAYOUTS
        for item in (f"{a} {l}", "233 cases, 220 errors, 13 direct successes")
    ]
    require((run / "audit.txt").read_text().splitlines() == log, "audit mismatch")
    files = {
        name: sig
        for sig, name in (
            line.split() for line in (directory / "binaries.sha256").read_text().splitlines()
        )
    }
    require(len(set(files.values())) == len(files) == 16, "alias")
    shape = {}
    for line in (RESULTS / "forced-shapes.txt").read_text().splitlines():
        n, workers, length, capacity = line.split()
        require(int(length) == int(capacity) == INPUTS[n][2], n)
        shape[n] = int(workers)
    plan = [(layout, arm, name) for layout in LAYOUTS for arm in ARMS for name in INPUTS]
    rows = list(map(json.loads, (run / "rehearsal.jsonl").read_text().splitlines()))
    for row, (layout, arm, name) in zip(rows, plan, strict=True):
        require(row["key"] == ["forced", layout, name, 0, arm], "order")
        require(row["binary"] == files[f"{arm}/{layout}/transfer"], "binary")
        require(
            row["verified"] is True and row["sha"] == INPUTS[name][0] and row["major"] == 0,
            "verification",
        )
        require(
            row["workers"] == shape[name] and row["len"] == row["cap"] == INPUTS[name][2], "result"
        )
    print(len(rows), "forced rehearsal calls, 8 audits. No i9 score.", flush=True)


def snapshots():
    """Check the live result's page intersection against the fixture length."""
    rows = (RESULTS / "residency.txt").read_text().splitlines()[1:]
    cases = {(a, n) for a in ARMS for n in ("x4", "d1200", "trail", "decoy")}
    for line in rows:
        a, n, *values = line.split()
        cases.remove((a, n))
        length, cap, k, minor, major, maps, span, extra, lo, hi, thp, swap = map(int, values)
        require(length == cap == INPUTS[n][2] and k == 4 and minor > 0 and maps == 1, n)
        require(span == lo == hi == 4096 * ((length + 4095) // 4096), n)
        require(extra == major == thp == swap == 0, n)
    require(not cases, "incomplete memory snapshots")
    print(len(rows), "snapshots, all result pages private dirty", flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument(
        "--git",
        action="store_true",
        help="also check all historic records and methods at their pins",
    )
    p.add_argument("--builds", type=Path, help="check a staged optimized build directory")
    p.add_argument("--rehearsal", type=Path, default=RESULTS / "rehearsal")
    a = p.parse_args()
    for name, want in [("manifest.json", MANIFEST), ("sources.json", SOURCES)]:
        require(hashlib.sha256((HERE / name).read_bytes()).hexdigest() == want, name)
    checks(["ledger_check.py"], ["ledger-check.txt", "paired.txt"])
    checks(["confirm.py", "results/held.jsonl"], ["held.txt"])
    checks(["ownership.py"], ["model.txt"])
    snapshots()
    rehearsal(a.rehearsal)
    if a.git:
        methods(a.rehearsal)
        traces()
        sp.run([sys.executable, "-B", "recover.py"], cwd=HERE, check=True)
    if a.builds:
        root = str(a.builds.resolve())
        sp.run([sys.executable, "-B", "identity.py", root, "--built"], cwd=HERE, check=True)
        checks(["review.py", root, "results/held.jsonl"], ["crosscheck.txt"])
    sp.run([sys.executable, "-B", "test_score.py"], cwd=HERE, check=True)
