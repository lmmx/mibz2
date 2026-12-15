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


def stage(target, reference):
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
    if reference:
        return
    # Keep the overlay isolated. Do not apply even to a clean working tree.
    # git apply must run outside the enclosing repository.
    subprocess.run(["git", "apply", "--no-index", "--whitespace=error",
                    str(HERE / "linear.patch")], cwd=target, check=True,
                   env={**os.environ, "GIT_CEILING_DIRECTORIES": str(target.parent)})
    if sha256((target / "src/placed/contiguous.rs").read_bytes()).hexdigest() != (
        "87619af97bfccec67e20b7e7d791ec229edd419a838d4ac1df48700f16c55962"
    ):
        raise SystemExit("unexpected patched consumer")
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
    args = parser.parse_args()
    stage(args.directory.resolve(), args.reference)
