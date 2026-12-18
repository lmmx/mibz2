"""Stage three independent executables under target, never patch the checkout."""

from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
TARGET = ROOT / "target/pool-ideal-delivery"
BASE = "a17830b731fa80436a289085ddf49e9849e1b2a2"
PERFORMANCE = "2ca16de8d33dfbafb61ec78b039b2ecbc605774e88b06822e8e24ee460f48232"
# Resolve identities from the current tree so a depth-one checkout works too.
PINS = {
    "src": "9747fed2cff1fe6110ac5ec6b416f1c0be1de68d",
    "Cargo.toml": "0cacdfa6fadb1018c83af71e115d5b48b1071d3d",
    "Cargo.lock": "21ee1e3003c661245426c154e776a87c2dfa6f09",
    "bench/ideal_screen.py": "9d1b1ee27e7a04f2805fa7449ea04fcb9eea98ef",
    "bench/wikidata.py": "1e4898462209873f03c78b1d6233635f4d5b768c",
    "bench/wikidata.json": "8360bb5a60cb1b18da5c42b6c06822dd766c8b97",
    "rust-toolchain.toml": "9ee8d3dc265028f3c048b0e8688e2032c3b06aa7",
    "research/ideal-screen/runner.py": "38be41c784343c417fceaf5a481fc47001698e53",
    "frontier/tools/model_pressure.py": "0d427e8459f7ba20c38080accce7c476e7a51421",
}
VARIANTS = ("control", "wake", "instrument")
MANIFEST = """[package]
name = "pool-study"
version = "0.1.0"
edition = "2021"
publish = false

[dependencies]
mibz2 = { path = "decoder" }

[features]
instrument = ["mibz2/scan-oracle", "mibz2/ideal-construction", "mibz2/ideal-mtf", "mibz2/ideal-rle1"]
wake = []

[profile.release]
codegen-units = 1
debug = "line-tables-only"
lto = "fat"
"""


def command(*args: str) -> str:
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def sha(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def validate_inputs() -> None:
    for name, expected in PINS.items():
        if command("git", "rev-parse", "HEAD:" + name) != expected:
            raise ValueError(f"{name} differs from the registered baseline {BASE}")
    if command("git", "status", "--porcelain", "--", *PINS):
        raise ValueError("uncommitted baseline or harness inputs")
    if not command("rustc", "--version").startswith("rustc 1.99.1 "):
        raise ValueError("wrong compiler")
    for key in os.environ:
        if os.environ[key] and ("RUSTFLAGS" in key or key.startswith("CARGO_PROFILE_RELEASE_")):
            raise ValueError(f"unexpected codegen override {key}")


def write_if_changed(dest: Path, content: bytes) -> None:
    if not dest.exists() or dest.read_bytes() != content:
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(content)


def stage(variant: str) -> Path:
    work = TARGET / variant
    decoder = work / "decoder"
    if variant not in VARIANTS:
        raise ValueError(variant)
    # Inputs copied from the verified Git tree. Only the temporary copy is patched.
    from tempfile import TemporaryDirectory

    work.mkdir(exist_ok=True, parents=True)
    with TemporaryDirectory(dir=work) as temp:
        copy = Path(temp)
        shutil.copytree(ROOT / "src", copy / "src")
        shutil.copyfile(ROOT / "Cargo.toml", copy / "Cargo.toml")
        if variant != "control":
            # The housed workstation image has Git but no patch(1). Keep
            # discovery out of the parent checkout, even inside target/.
            subprocess.run(
                ["git", "apply", "--whitespace=error-all", str(HERE / f"{variant}.patch")],
                cwd=copy,
                check=True,
                env={"PATH": os.environ["PATH"], "GIT_CEILING_DIRECTORIES": str(work)},
            )
        if variant == "instrument":
            shutil.copyfile(HERE / "probe.rs", copy / "src/probe.rs")
            with (copy / "src/lib.rs").open("a") as lib:
                lib.write("\npub mod probe;\n")
        for path in copy.rglob("*"):
            if path.is_file():
                write_if_changed(decoder / path.relative_to(copy), path.read_bytes())
    write_if_changed(work / "Cargo.toml", MANIFEST.encode())
    write_if_changed(work / "src/main.rs", (HERE / "main.rs").read_bytes())
    return work


def build(variant: str, *, check: bool = False) -> Path:
    work = stage(variant)
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in {"CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"}
    }
    # No registry dependencies. Reject a change in this property.
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=work, env=env, check=True)
    packages = tomllib.loads((work / "Cargo.lock").read_text())["package"]
    if sorted((p["name"], p["version"]) for p in packages) != [
        ("mibz2", "0.5.28"),
        ("pool-study", "0.1.0"),
    ]:
        raise ValueError(f"unexpected packages {packages}")
    args = ["cargo", "check" if check else "build", "--locked", "--offline", "--release"]
    if variant != "control":
        args += ["--features", variant]
    subprocess.run(args, cwd=work, env=env, check=True)
    return work / "target/release/pool-study"


def inputs() -> dict[str, str]:
    return {p.name: sha(p) for p in HERE.iterdir() if p.suffix in {".rs", ".py", ".patch", ".sh"}}


def executables() -> dict[str, str]:
    return {k: sha(TARGET / k / "target/release/pool-study") for k in VARIANTS}


def build_all(*, check: bool = False) -> None:
    validate_inputs()
    for variant in VARIANTS:
        build(variant, check=check)
    if check:
        return
    # The inherited paired runner passes FILE THREADS HASH for its real control
    # and FILE THREADS ARM HASH for the other process arms.
    wrapper = TARGET / "dispatch"
    wrapper.write_text("""#!/bin/sh
set -eu
case "$3" in
    wake-*) kind=wake ;;
    paid-*) kind=control ;;
    *) kind=instrument ;;
esac
exec "${0%/*}/$kind/target/release/pool-study" "$@"
""")
    wrapper.chmod(0o755)
    record = {"base": BASE, "inputs": inputs(), "binaries": executables(), "dispatch": sha(wrapper)}
    (TARGET / "build.json").write_text(json.dumps(record, indent=2) + "\n")


if __name__ == "__main__":
    build_all(check="--check" in sys.argv)
