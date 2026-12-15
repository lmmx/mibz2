"""Add only direct Rust tests to a fresh copy of the masked reader."""

import argparse
import subprocess as sp
from pathlib import Path

from complete import build
from stage import HERE

if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("base", type=Path)
    a = p.parse_args()
    build(a.base, "mask")
    dest = a.base / "mask"
    with (dest / "src/huff.rs").open("a") as f:
        f.write("\n#[cfg(test)] mod spans {\n" + (HERE / "tests.rs").read_text() + "\n}\n")
    sp.run(
        [
            "cargo",
            "test",
            "--locked",
            "--offline",
            "--release",
            "--lib",
            "--jobs",
            "1",
            "--",
            "--test-threads=1",
            "--nocapture",
            "huff::spans::",
        ],
        cwd=dest,
        check=True,
    )
