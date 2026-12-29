"""Build independent byte references, including concatenated bzip2 streams."""

import bz2
import hashlib
import json
import sys
from pathlib import Path


def sha(path):
    """Hash a file without materializing another output."""
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def make(root, name):
    """Decode with libbzip2 and record both digests and logical length."""
    src = root / (name + ".bz2")
    out = root / (name + ".raw")
    with bz2.open(src, "rb") as f, out.open("wb") as dst:
        for block in iter(lambda: f.read(1 << 20), b""):
            dst.write(block)
    return [sha(src), sha(out), out.stat().st_size]


if __name__ == "__main__":
    root = Path(sys.argv[1])
    print(json.dumps({name: make(root, name) for name in sys.argv[2:]}, indent=2))
