"""Build a private copy of the pinned default Rust decoder from the repository root."""

import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PIN = "36f630fede3cc69cb7c5995becd1f69a59a372b8"
WORK = Path("target/overlap").resolve()


def replace(path: Path, before: str, after: str) -> None:
    source = path.read_text()
    if source.count(before) != 1:
        raise ValueError(f"{path}: expected one occurrence of {before!r}")
    path.write_text(source.replace(before, after))


def append(path: Path, addition: str) -> None:
    with path.open("a") as f:
        f.write("\n" + addition + "\n")


def build(arm: str) -> None:
    work = WORK / arm
    work.mkdir(parents=True, exist_ok=True)
    archive = subprocess.check_output(["git", "archive", PIN, "src", "README.md"])
    subprocess.run(["tar", "xf", "-", "-C", work], input=archive, check=True)
    src = work / "src"
    huff = src / "huff.rs"
    if arm == "oracle":
        replace(huff, "    multi: bool,", "    pub(crate) multi: bool,")
        name = "    pub(crate) fn decode(&self,"
        replace(huff, "    #[cfg(test)]\n" + name, name)
        append(src / "block.rs", (HERE / "oracle.rs").read_text())
        append(src / "lib.rs", "fn main() { block::census(); }")
        flags = ["-Copt-level=2", "-Cdebug-assertions=yes"]
    else:
        raise ValueError(arm)
    command = [
        "rustc", "--edition=2021", "--cfg", 'feature="out-scratch-flat"',
        *flags, "--crate-name", "mibz2", "src/lib.rs", "-o", "probe",
    ]
    subprocess.run(
        command, cwd=work, check=True, env={**os.environ, "CARGO_PKG_VERSION": "0.5.31"}
    )


if __name__ == "__main__":
    for requested in sys.argv[1:]:
        build(requested)
