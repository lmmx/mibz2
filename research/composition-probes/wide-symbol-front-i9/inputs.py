#!/usr/bin/env python3
"""Make one input of the i9 comparison: `inputs.py exe|lib|source OUT.bz2` (README.md).

`exe` and `lib` come from the Rust toolchain that rust-toolchain.toml pins, `source` from this
repository at v0.5.35, so any checkout makes the same bytes. The SHA-256 of the data and of the
compressed file are fixed below; a file that differs is refused and not written.
"""

import bz2
import hashlib
import io
import os
import subprocess
import sys
import tarfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
V0535 = "de62367f42d7912b58bc93cbffe32e556aa2a11a"
LIMIT = 36_000_000
# name: (SHA-256 of the data, SHA-256 of `bzip2 -9` of it)
PINS = {
    "exe": (
        "a670e02cfa39ac2e53f77a2d911ca1fc9e2c479b0603ec956625be1daf24e3af",
        "d1cfb3400155fb1d816f107d9693014c33f5c8c53befa19b945a3dc4578ff1bf",
    ),
    "lib": (
        "02ebec8bc4a0de8d4ff2e7a9795e2c795d12d3b13e8ecc9cb67726f4b7e72099",
        "33227acef9d86f829927ef0ff187fdecf27643aca8022656341bc8deaec7d8f3",
    ),
    "source": (
        "fd9baab1b9c9e58bc56e9788da9cee3356deecb2a6db4bc5f33e4a88175b6ba3",
        "aac939fd07394bbc99d180df70f85052afe3dc17e54066e77b76839132c46ac3",
    ),
}


def run(*argv):
    return subprocess.run(argv, cwd=HERE, check=True, capture_output=True).stdout


def data(name):
    if name == "source":
        tar = run("git", "-C", run("git", "rev-parse", "--show-toplevel").decode().strip(),
                  "archive", "--format=tar", V0535)
        with tarfile.open(fileobj=io.BytesIO(tar)) as t:
            return b"".join(t.extractfile(m).read() for m in t if m.isfile() and m.name.endswith(".rs"))[:LIMIT]
    root = Path(run("rustc", "--print", "sysroot").decode().strip())
    if name == "exe":
        return (root / "bin/cargo").read_bytes()
    (lib,) = (root / "lib").glob("librustc_driver-*.so")
    with open(lib, "rb") as f:
        return f.read(LIMIT)


def main(name, out):
    d = data(name)
    z = bz2.compress(d, 9)
    got = (hashlib.sha256(d).hexdigest(), hashlib.sha256(z).hexdigest())
    if got != PINS[name]:
        sys.exit(f"inputs.py: {name} is {len(d)} bytes, {got}, not the registered {PINS[name]}")
    part = f"{out}.part.{os.getpid()}"
    Path(part).write_bytes(z)
    os.replace(part, out)


if __name__ == "__main__":
    main(*sys.argv[1:])
