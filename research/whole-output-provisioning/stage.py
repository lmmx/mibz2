#!/usr/bin/env python3
"""Stage an isolated copy of a baseline pin with whole-output-provisioning probe arms.

Never modifies production src/ in the working tree. Extracts the exact pin via
`git archive`, wires `src/placed/contiguous/provisioning_probe.rs` and
`examples/wop_probe.rs`, and exports `provisioning_probe` under `#[doc(hidden)]`.
"""

from __future__ import annotations

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
INPUTS = (
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "README.md",
    "src",
    "examples",
    "tests",
    "benches",
)


def patch_once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    count = text.count(old)
    assert count == 1, f"{path}: expected 1 match for {old[:60]!r}, found {count}"
    path.write_text(text.replace(old, new, 1))


def stage(dest: Path, pin: str = "HEAD") -> None:
    root = Path(
        subprocess.check_output(
            ["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True
        ).strip()
    )
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    archive = subprocess.check_output(["git", "archive", pin, *INPUTS], cwd=root)
    subprocess.run(["tar", "-x", "-C", str(dest)], input=archive, check=True)

    # 1. Copy probe modules and example
    shutil.copy2(HERE / "wop_os.rs", dest / "src" / "wop_os.rs")
    shutil.copy2(
        HERE / "provisioning_probe.rs",
        dest / "src" / "placed" / "contiguous" / "provisioning_probe.rs",
    )
    shutil.copy2(HERE / "wop_probe.rs", dest / "examples" / "wop_probe.rs")

    # 2. Expose budget() to sibling provisioning_probe module
    patch_once(
        dest / "src" / "placed" / "contiguous" / "budget.rs",
        "#[derive(Debug, Eq, PartialEq)]\n"
        "struct Budget {\n"
        "    capacity: usize,\n"
        "    workers: usize,\n"
        "}\n\n"
        "fn budget(data: &[u8], bits: &[u64], levels: &[u32], workers: usize) -> Option<Budget> {",
        "#[derive(Debug, Eq, PartialEq)]\n"
        "pub(crate) struct Budget {\n"
        "    pub(crate) capacity: usize,\n"
        "    pub(crate) workers: usize,\n"
        "}\n\n"
        "pub(crate) fn budget(data: &[u8], bits: &[u64], levels: &[u32], workers: usize) -> Option<Budget> {",
    )

    # 3. Declare provisioning_probe submodule in src/placed/contiguous.rs
    patch_once(
        dest / "src" / "placed" / "contiguous.rs",
        "pub(crate) mod budget;\n",
        "pub(crate) mod budget;\npub mod provisioning_probe;\n",
    )

    # 4. Declare mod wop_os and re-export provisioning_probe (doc(hidden)) in staged src/lib.rs
    lib_rs = dest / "src" / "lib.rs"
    lib_text = lib_rs.read_text()
    lib_rs.write_text(
        lib_text
        + "\nmod wop_os;\n#[doc(hidden)]\npub use placed::contiguous::provisioning_probe;\n"
    )


def main() -> None:
    if len(sys.argv) < 2:
        sys.exit("usage: stage.py DEST [PIN]")
    dest = Path(sys.argv[1])
    pin = sys.argv[2] if len(sys.argv) > 2 else "HEAD"
    stage(dest, pin)
    print(f"staged {pin} -> {dest}")


if __name__ == "__main__":
    main()
