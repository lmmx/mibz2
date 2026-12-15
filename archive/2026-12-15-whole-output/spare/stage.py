#!/usr/bin/env python3
"""Materialize the linear reference, or its spare-capacity variant, in an empty directory."""
import argparse
from hashlib import sha256
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile


BASE = "39bc105bb927e1b77f5f3afe54dcfa71df0b08bb"
HERE = Path(__file__).resolve().parent
PINS = {
    "src/placed/contiguous.rs": "628ec062586de83d2efe658157dcd08768bc4ae801cc69582ead11283558e31a",
    "src/placed.rs": "e53e180643f10eac2304c7184dc0ccc4700d1926b2bdf48a35c4ef07f112f86d",
    "src/whole.rs": "a42b5d2948423915600129cf6ab0ecb7d8a06ca0323b7947cc19567d2e6d7c43",
}


def apply_checked(target, patch, expected):
    # Only operate on the new, disposable copy made by stage().
    env = dict(os.environ, GIT_CEILING_DIRECTORIES=str(target.parent))
    for key in ("GIT_DIR", "GIT_INDEX_FILE", "GIT_WORK_TREE"):
        env.pop(key, None)
    subprocess.run(["git", "apply", "--no-index", "--whitespace=error",
                    str(HERE / patch)], cwd=target, check=True, env=env)
    if sha256((target / "src/placed/contiguous.rs").read_bytes()).hexdigest() != expected:
        raise SystemExit(f"unexpected staged consumer after {patch}")


def stage(target, reference, adaptive):
    if subprocess.check_output(["git", "rev-parse", "--verify", BASE + "^{commit}"],
                               text=True).strip() != BASE:
        raise SystemExit("linear reference missing")
    target.mkdir(parents=True, exist_ok=False)
    with tempfile.TemporaryFile() as raw:
        subprocess.run(["git", "archive", BASE, "--", "Cargo.toml", "Cargo.lock",
                        "rust-toolchain.toml", "src", "tests", "examples", "benches",
                        "README.md", ".cargo", "research/composition-probes/cycle-tape-emitter-i9/src"],
                       stdout=raw, check=True)
        raw.seek(0)
        with tarfile.open(fileobj=raw) as archive:
            archive.extractall(target, filter="data")
    for path, expected in PINS.items():
        if sha256((target / path).read_bytes()).hexdigest() != expected:
            raise SystemExit(f"unexpected reference source {path}")
    if not reference:
        apply_checked(target, "linear.patch",
                      "87619af97bfccec67e20b7e7d791ec229edd419a838d4ac1df48700f16c55962")
    if adaptive:
        expected = ("c2d586aac482e23098576d9ed177f65ba774bc141e67d7ceaa7cb4e6be6a7a23"
                    if reference else
                    "21a3ded6be17e8be0419a71b8c318b339d54d1de6b1db23687ddb0a1f9599117")
        apply_checked(target, "worker-count.patch", expected)
    if reference:
        return
    mod = target / "src/whole.rs"
    with mod.open("a") as handle:
        handle.write('\n#[cfg(feature = "pooled-division")]\npub(crate) mod spare;\n')
    child = target / "src/whole/spare.rs"
    child.parent.mkdir(exist_ok=True)
    with child.open("xb") as out:
        out.write((HERE / "spare.rs").read_bytes())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--reference", action="store_true")
    parser.add_argument("--adaptive", action="store_true", help="opt in to the worker count draft")
    args = parser.parse_args()
    stage(args.directory.resolve(), args.reference, args.adaptive)
