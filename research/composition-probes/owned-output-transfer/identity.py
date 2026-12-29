"""Digest every compiler input in each standalone qualification tree."""

import hashlib
import json
from pathlib import Path

from fixtures import sha
from score import ARMS, require

SOURCES = (
    "Cargo.toml",
    "Cargo.lock",
    "README.md",
    "rust-toolchain.toml",
    "src",
    "benches",
    "examples",
    "tests",
)


def identity(root):
    """Hash names and bytes, independent of the staging path."""
    h = hashlib.sha256()
    for path in sorted(
        p for d in SOURCES for p in [root / d, *(root / d).rglob("*")] if p.is_file()
    ):
        h.update(path.relative_to(root).as_posix().encode() + b"\0" + bytes.fromhex(sha(path)))
    return h.hexdigest()


def verify(root):
    """Refuse a source mismatch before using any executable."""
    wanted = json.loads(Path(__file__).with_name("sources.json").read_text())
    for a in ARMS:
        require(identity(root / a) == wanted[a], "changed source: " + a)


if __name__ == "__main__":
    import sys

    verify(Path(sys.argv[1]))
