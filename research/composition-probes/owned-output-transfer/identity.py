"""Digest every compiler input in each standalone qualification tree."""

import hashlib
import json
from pathlib import Path

from fixtures import sha
from score import ARMS, LAYOUTS, require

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


COMPILER = """rustc 1.99.1 (58cf8f9c3 2026-10-13)
binary: rustc
commit-hash: 58cf8f9c35b355199727627d07ae34a4e2846d67
commit-date: 2026-10-13
host: x86_64-unknown-linux-gnu
release: 1.99.1
LLVM version: 23.1.1
"""


def binaries(root):
    """Reject accidental artifact reuse before rehearsal or physical execution."""
    require((root / "compiler").read_text() == COMPILER, "compiler identity")
    seen = set()
    for a in ARMS:
        for layout in LAYOUTS:
            home = root / a / layout
            wanted = []
            for name in ("transfer", "transfer_audit"):
                digest = sha(home / name)
                require(digest not in seen, "aliased executable " + a + "/" + layout + "/" + name)
                seen.add(digest)
                wanted.append(digest + "  " + layout + "/" + name)
            require((home / "SHA256SUMS").read_text().splitlines() == wanted, "binary identity")


if __name__ == "__main__":
    import argparse

    p = argparse.ArgumentParser()
    p.add_argument("root", type=Path)
    p.add_argument("--built", action="store_true")
    args = p.parse_args()
    verify(args.root)
    if args.built:
        binaries(args.root)
