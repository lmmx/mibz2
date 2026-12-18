"""Stage a separate size-aware build with the same consumer and profile."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))

import build

TARGET = build.ROOT / "target/pool-reuse"
BINS = {kind: TARGET / kind / "target/release/pool-study" for kind in ("control", "size")}


def identity():
    """Return decoder, patch and executable identities for the two paid builds."""
    return {
        "base": build.BASE,
        "patch": build.sha(HERE / "size.patch"),
        "driver": build.sha(HERE.parent / "main.rs"),
        "binaries": {kind: build.sha(path) for kind, path in BINS.items()},
    }


def stage() -> None:
    """Use the control manifest and consumer for both builds, patching only a copy."""
    build.validate_inputs()
    build.TARGET = TARGET
    build.build("control")
    root = TARGET / "control"
    work = TARGET / "size"
    work.mkdir(exist_ok=True)
    with TemporaryDirectory(dir=work) as temp:
        copy = Path(temp)
        shutil.copytree(root / "decoder", copy / "decoder")
        subprocess.run(
            ["git", "apply", "--whitespace=error-all", str(HERE / "size.patch")],
            cwd=copy / "decoder",
            check=True,
            env={"PATH": os.environ["PATH"], "GIT_CEILING_DIRECTORIES": str(work)},
        )
        for name in ("Cargo.toml", "Cargo.lock", "src/main.rs"):
            build.write_if_changed(work / name, (root / name).read_bytes())
        for path in copy.rglob("*"):
            if path.is_file():
                build.write_if_changed(work / path.relative_to(copy), path.read_bytes())
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in {"CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"}
    }
    subprocess.run(
        ["cargo", "build", "--locked", "--offline", "--release"], cwd=work, env=env, check=True
    )
    (TARGET / "build.json").write_text(json.dumps(identity(), indent=2) + "\n")


if __name__ == "__main__":
    stage()
