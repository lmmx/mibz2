"""Reproduce and fingerprint the complete staged Rust trees without a compile."""

import hashlib
import tempfile
from pathlib import Path

from build import here, stage


def fingerprint(folder):
    paths = [folder / "driver.rs", *sorted((folder / "src").rglob("*.rs"))]
    digest = hashlib.sha256()
    for path in paths:
        digest.update(path.relative_to(folder).as_posix().encode() + b"\0")
        digest.update(hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


if __name__ == "__main__":
    entries = (here / "data/staged.sha256").read_text().splitlines()
    with tempfile.TemporaryDirectory() as tmp:
        for line in entries:
            wanted, arm = line.split()
            folder = Path(tmp) / arm
            stage(arm, folder)
            assert fingerprint(folder) == wanted, arm
    print(len(entries), "matching overlay trees, including serial drivers")
