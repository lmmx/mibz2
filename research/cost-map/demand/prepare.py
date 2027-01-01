#!/usr/bin/env python3
"""Prepare exact release examples and data outside the monitored interval. No checkout edits."""
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

from freeze import HERE, HELD, freeze, measure
from release_account import Account, COMMIT, ROOT, TAG, check_source

WORK = Path(os.environ.get("MIBZ2_DEMAND_WORK", ROOT / "target/demand-0542")).resolve()
TREE = WORK / "tree"
BIN = TREE / "target/release/examples"
BENCH = "21f17ee6f953542e4b5af5fb3642739f47c90245"
DEVELOPMENT = ("c02", "c05")
FROZEN = "f026c793a3f1761f112e7cd1c0e822200d0c21965b1711f8b6a274a9eb270c67"


def extract(ref, folder, paths):
    folder.mkdir(parents=True, exist_ok=True)
    with subprocess.Popen(["git", "archive", ref, *paths], cwd=ROOT, stdout=subprocess.PIPE) as git:
        subprocess.run(["tar", "-x", "-C", folder], stdin=git.stdout, check=True)
    if git.returncode:
        raise ValueError(f"cannot extract {ref}")


def binaries():
    if measure.commit_of(TAG) != COMMIT:
        raise ValueError("wrong tag")
    check_source(TAG)
    TREE.mkdir(parents=True, exist_ok=False)
    extract(COMMIT, TREE, ["src", "Cargo.toml", "Cargo.lock", ".cargo", "rust-toolchain.toml",
                           "README.md", "tests", "benches", "examples"])
    examples = TREE / "examples"
    shutil.copyfile(measure.HERE / "driver.rs", examples / "recal_driver.rs")
    shutil.copyfile(HERE / "kernel.rs", examples / "kernel.rs")
    # Same existing clock helper, private to the probe. No new unsafe implementation.
    driver = (examples / "recal_driver.rs").read_text()
    clock = driver[driver.index("use std::time::Duration;"):driver.index("/// FNV-1a")]
    (examples / "clock.rs").write_text(clock.replace("fn now()", "pub fn now()"))
    env = {k: v for k, v in os.environ.items()
           if not k.startswith(("CARGO_PROFILE_", "CARGO_TARGET_", "CARGO_BUILD_", "RUSTC_"))
           and k not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC")}
    env["RUSTUP_TOOLCHAIN"] = measure.TOOLCHAIN
    if measure.sh("rustc", "-V", cwd=TREE, env=env).strip() != Account().identity["rustc"]:
        raise ValueError("wrong compiler")
    subprocess.run(["cargo", "build", "--locked", "--release", "--example", "recal_driver",
                    "--example", "kernel", "--example", "windows"], check=True, cwd=TREE, env=env)


def inputs():
    spec = json.loads((ROOT / "bench/wikidata.json").read_text())
    other = json.loads((ROOT / "bench/wikidata-distinct.json").read_text())
    windows = spec["windows_dir"]
    chunks = [f"{other['chunks_dir']}/{k}.bin" for k in (*HELD, *DEVELOPMENT)]
    extract(BENCH, WORK, [windows, *chunks])
    subprocess.run([sys.executable, ROOT / "bench/wikidata.py", "build", ROOT / "bench/wikidata.json",
                    WORK / windows, BIN / "windows", WORK / "x1.bz2"], check=True)
    (WORK / "x4.bz2").write_bytes((WORK / "x1.bz2").read_bytes() * 4)
    subprocess.run([BIN / "windows", WORK, *(WORK / path for path in chunks)], check=True)
    if freeze(WORK) != json.loads((HERE / "frozen.json").read_text()):
        raise ValueError("counts or frozen predictions changed")


def recipe():
    scripts = sorted(HERE.glob("*.py")) + [
        HERE / "run.sh", HERE / "RULE.md", HERE / "kernel.rs", HERE.parent / "release_account.py",
        *(measure.HERE / s for s in ("attribute.py", "measure.py", "model.py", "stages.py", "driver.rs", "counts.rs")),
        ROOT / "bench/wikidata.py", ROOT / "bench/wikidata.json", ROOT / "bench/wikidata-distinct.json"]
    return {p.name: measure.sha256(p) for p in scripts}


def manifest():
    account = Account()
    if measure.sha256(HERE / "frozen.json") != FROZEN:
        raise ValueError("predictions changed")
    files = json.loads((HERE / "frozen.json").read_text())["files"]
    for key in ("x1", "x4", *HELD, *DEVELOPMENT):
        path = WORK / (key + (".blocks.bz2" if key in (*HELD, *DEVELOPMENT) else ".bz2"))
        expected = (files if key in HELD else account.plan["files"])[key]["sha256"]
        if measure.sha256(path) != expected:
            raise ValueError(f"{key}: input changed")
    return dict(source=COMMIT, data=BENCH, predictions=FROZEN, rustc=account.identity["rustc"],
                cargo=measure.sh("cargo", "-V", cwd=TREE).strip(), build="--release --locked default",
                binaries={k: measure.sha256(BIN / k) for k in ("recal_driver", "kernel", "windows")},
                inputs={k: v["sha256"] for k, v in {**account.plan["files"], **files}.items()
                        if k in ("x1", "x4", *HELD, *DEVELOPMENT)}, scripts=recipe())


if __name__ == "__main__":
    Account()
    binaries()
    inputs()
    (WORK / "manifest.json").write_text(json.dumps(manifest(), indent=2) + "\n")
