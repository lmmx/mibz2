"""Private stock and paired-gap binaries against one source tree."""

import os
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

import overlay

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PARENT = HERE.parent / "pool-ideal-delivery"
_path = sys.path[:]
sys.path.insert(0, str(PARENT))
import build
import study

sys.path[:] = _path

ideal = study.ideal_screen
runner = study.runner
BASE = "1978a841070407749ab7eeab43c9fc9c46dffaf5"
PINS = {
    **build.PINS,
    "research/composition-probes/pool-ideal-delivery/main.rs": "ddb1c1c5bf926b06f6222ea7d177ffe49fb8f7f8",
    "research/composition-probes/pool-ideal-delivery/build.py": "5e146d01b75b7a708f9b49d98743da34ff7d5086",
    "research/composition-probes/pool-ideal-delivery/study.py": "e2408205c1f40b2a3052bea6e305b955c2366030",
}
ARMS = (("clock-stock-lend", "clock-gap-lend"), ("paid-stock-lend", "paid-gap-lend"))
ALL = ARMS[0] + ARMS[1]
TARGET = ROOT / "target/paired-gap-endpoint"


def inputs():
    """Verify the registered baseline, supporting sources and toolchain."""
    build.validate_inputs()
    ideal.check_baseline_env()
    for name, blob in PINS.items():
        if build.command("git", "rev-parse", "HEAD:" + name) != blob:
            raise ValueError(f"changed {name}")
    if build.command("git", "status", "--porcelain", "--", *PINS):
        raise ValueError("dirty harness")
    return dict(
        source=BASE,
        dependencies=PINS,
        rustc=build.command("rustc", "-Vv"),
        cargo=build.command("cargo", "-V"),
    )


def binary(tmp: Path, arm: str):
    """Compile one driver and decoder together in an isolated directory."""
    work = tmp / arm
    work.mkdir()
    src = work / "decoder/src"
    shutil.copytree(ROOT / "src", src)
    shutil.copyfile(ROOT / "Cargo.toml", work / "decoder/Cargo.toml")
    timed = arm in ARMS[0]
    overlay.patch(src, "-gap-" in arm, timed)
    (work / "Cargo.toml").write_text(build.MANIFEST)
    (work / "src").mkdir()
    (work / "src/main.rs").write_text(overlay.driver((PARENT / "main.rs").read_text(), arm, timed))
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR")
    }
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=work, env=env, check=True)
    pkgs = tomllib.loads((work / "Cargo.lock").read_text())["package"]
    if sorted((pkg["name"], pkg["version"]) for pkg in pkgs) != [
        ("mibz2", "0.5.28"),
        ("pool-study", "0.1.0"),
    ]:
        raise ValueError("changed dependency resolution")
    subprocess.run(
        ["cargo", "build", "--locked", "--offline", "--release", "--target-dir", "target"],
        cwd=work,
        env=env,
        check=True,
    )
    return work / "target/release/pool-study"


def compile_all(tmp: Path):
    """Stage four disjoint binaries with a label-checking dispatcher."""
    stamp = inputs()
    for arm in ALL:
        binary(tmp, arm)
    dispatch = tmp / "dispatch"
    dispatch.write_text("""#!/bin/sh
set -eu
case "$3" in
    clock-stock-lend|clock-gap-lend|paid-stock-lend|paid-gap-lend) ;;
    *) exit 64 ;;
esac
exec "${0%/*}/$3/target/release/pool-study" "$@"
""")
    dispatch.chmod(0o755)
    return {**stamp, "executables": digests(tmp)}


def digests(tmp):
    """Hash every executable the paired runner will call."""
    return {
        **{arm: build.sha(tmp / arm / "target/release/pool-study") for arm in ALL},
        "dispatch": build.sha(tmp / "dispatch"),
    }


def stress(tmp, out):
    """Reuse the pinned mixed-reader and malformed fixture harness locally."""
    error_dir = tmp / "errors"
    error_dir.mkdir()
    original = build.TARGET
    try:
        build.TARGET = tmp
        study.stress(error_dir, out, ALL)
    finally:
        build.TARGET = original


NAMES = ("single", "transfer")


def plan(i, physical, source, cores):
    """Register the pair order seed, placement and exact input for one cell."""
    mask = [c[0] for c in cores[:2]] if i == 0 else None
    return {
        "label": "i9" if physical else "rehearsal",
        "cell": NAMES[i],
        "include_real_control": False,
        "corpus_path": str(source),
        "input_sha256": study.INPUTS[("vm", "i9")[i]][1],
        "expected_output_sha256": study.INPUTS[("vm", "i9")[i]][3],
        "requested_threads": 2 if i == 0 else (10 if physical else 3),
        "settle_s": 0.0,
        "placement": {"taskset_cpus": mask},
        "prespin_ms": 0,
        "arms": list(ARMS[i]),
        "rounds": 24 if physical else 2,
        "seed": 15122026 + i,
    }
