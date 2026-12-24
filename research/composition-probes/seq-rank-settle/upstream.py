"""Reproduce the externally changed producer without modifying the frozen overlay."""

import bz2
import hashlib
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
PIN = "c92ce3b1f27f572753a54b6eeae244112be843b9"
UPDATE = "3e28f5dbf0f0127ffd45c5b5cc27a22079e0b9ad"
B2 = "aa55dcfa36b98b5da4269893e512a9b86e1fba398a851a784490657435371f6a"


def files(folder):
    """Verify the two pinned inputs and one deterministic recompression."""
    pins = {
        n: sha
        for sha, n in (
            line.split() for line in (HERE / "results/inputs.sha256").read_text().splitlines()
        )
    }
    for name in ("wikidata.bz2", "text.bz2", "b2.bz2"):
        path = folder / name
        if name == "b2.bz2":
            if not path.exists():
                plain = bz2.decompress((folder / "wikidata.bz2").read_bytes())
                path.write_bytes(bz2.compress(plain, compresslevel=2))
            pins[name] = B2
        if hashlib.sha256(path.read_bytes()).hexdigest() != pins[name]:
            raise ValueError(name)


def populate(dest):
    """Read the same imported sources as overlay.py, substituting exactly one file."""
    subprocess.run([sys.executable, HERE / "overlay.py", dest, "lazy"], check=True)
    # Cargo changed its package version in the meantime. Keep the measured
    # manifest and require the rest of the import to match.
    paths = ["src/open", "src/open.rs", "src/runs", "src/runs.rs"]
    changed = subprocess.check_output(
        ["git", "diff", "--name-only", PIN, UPDATE, "--", *paths], cwd=REPO
    ).splitlines()
    if changed != [b"src/runs/ranks.rs"]:
        raise ValueError(changed)
    path = dest / "src/runs/ranks.rs"
    new = subprocess.check_output(["git", "show", UPDATE + ":src/runs/ranks.rs"], cwd=REPO)
    if (
        hashlib.sha256(new).hexdigest()
        != "99fd435f67ab9687f9bfa531641fc003ef2b5451834873986415081f4c2e80bc"
    ):
        raise ValueError("upstream writer")
    if path.read_bytes() != subprocess.check_output(
        ["git", "show", PIN + ":src/runs/ranks.rs"], cwd=REPO
    ):
        raise ValueError("original writer")
    path.write_bytes(new)


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--reader":
        populate(Path(sys.argv[2]).resolve())
    elif len(sys.argv) == 2:
        root = Path(sys.argv[1]).resolve()
        files(root / "input")
        populate(root / "upstream")
    else:
        sys.exit("upstream.py WORK | --reader DEST")
