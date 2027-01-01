#!/usr/bin/env python3
"""Check the fallback proxy on development inputs only. No simulated price or L3 timing."""
import concurrent.futures
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "demand"))
from prepare import DEVELOPMENT, WORK, extract, measure
from release_account import Account, COMMIT, ROOT
import ledger


def count(job):
    # The published ledger has one module-level input key. Give each
    # invocation its own process so both the size and hash checks stay active.
    tree, key, path = job
    ledger.FILE = key
    if measure.sha256(path) != measure.PLAN["files"][key]["sha256"]:
        raise ValueError("wrong input")
    totals, _ = ledger.profile(tree, path, "whole", tree / (key + ".cg"))
    return totals


def run(tree, development):
    Account()
    extract(COMMIT, tree, ["src", "Cargo.toml", "Cargo.lock", ".cargo", "rust-toolchain.toml",
                           "README.md", "tests", "benches", "examples"])
    shutil.copyfile(measure.HERE / "driver.rs", tree / "examples/recal_driver.rs")
    env = {k: v for k, v in os.environ.items() if k not in ("CARGO_ENCODED_RUSTFLAGS", "CARGO_TARGET_DIR")}
    env.update(RUSTUP_TOOLCHAIN=measure.TOOLCHAIN, RUSTFLAGS="--cfg recal_machine")
    subprocess.run(["cargo", "build", "--locked", "--release", "--example", "recal_driver"],
                   cwd=tree, env=env, check=True)
    paths = {"x1": WORK / "x1.bz2", **{k: development / f"{k}.blocks.bz2" for k in DEVELOPMENT}}

    with concurrent.futures.ProcessPoolExecutor(3) as pool:
        jobs = [(tree, key, path) for key, path in paths.items()]
        cells = dict(zip(paths, pool.map(count, jobs), strict=True))
    return dict(kind="simulation_only", source=COMMIT, mode="whole", dispatch="recal_machine 10",
                binary_sha256=measure.sha256(measure.exe(tree)), tool=measure.sh("valgrind", "--version").strip(),
                stages_sha256=measure.sha256(measure.HERE / "stages.py"), files=cells)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as temp:
        print(json.dumps(run(Path(temp), Path(sys.argv[1]) if len(sys.argv) > 1 else WORK), indent=2))
