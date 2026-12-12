"""Reapply the reviewed tour overlay to a scratch tree, with diagnostic hooks."""

import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OLD = HERE.parent / "sentinel-tour-paid"
BASE = ROOT / "target" / "tour-release"
SRC = BASE / "src"


def edit(file, a, b):
    """Replace exactly one hook or reject a changed tree."""
    s = file.read_text()
    if s.count(a) != 1:
        raise ValueError(f"{file}: expected one {a}")
    file.write_text(s.replace(a, b))


def build():
    """Compile only the scratch library and its driver."""
    shutil.copytree(ROOT / "src", SRC, dirs_exist_ok=True)
    op = SRC / "open.rs"
    edit(op, "    lanes: lanes::Arena,", "    lanes: lanes::Arena,\n    tour: sentinel::Arena,")
    site = "        let use_lanes = self.predecessor.is_none()"
    edit(
        op,
        site,
        """        if self.tour.try_walk(
            &mut self.edges[..m],self.predecessor.is_none() && self.extra.is_empty(),mark,bits,
            &self.inline16,&self.lens,&self.spelling,n,out){return;}
"""
        + site,
    )
    with op.open("a") as f:
        f.write("\npub mod sentinel;\n")
    shutil.copy(OLD / "sentinel.rs", SRC / "open" / "sentinel.rs")
    with (SRC / "lib.rs").open("a") as f:
        f.write("\npub use open::sentinel::{configure,stats};\n")

    # Observe publication before releasing the ready lock. A post-unlock
    # timestamp could follow the caller's take. Keep per-job clocks off.
    edit(
        SRC / "parallel.rs",
        "        drop(st);\n        mark!(Ready, place, ready_bytes, 0);",
        "        mark!(Ready, place, ready_bytes, 0);\n        drop(st);",
    )
    edit(
        SRC / "trace.rs",
        "let clocks = matches!(kind, Kind::DecodeStart | Kind::DecodeEnd);",
        "let clocks = false;",
    )
    edit(
        SRC / "trace.rs",
        "pub enum Kind {",
        "pub enum Kind {\n    Request, FoldStart, FoldEnd, Return,",
    )
    flags = [
        "rustc",
        "--edition=2021",
        "-Copt-level=3",
        "-Ccodegen-units=1",
        "-Cembed-bitcode=yes",
        "-Cdebuginfo=line-tables-only",
    ]
    lib = BASE / "libpaired.rlib"
    subprocess.run(
        [
            *flags,
            "--crate-type=rlib",
            "--crate-name=mibz2",
            "--cfg",
            'feature="scan-oracle"',
            "--cfg",
            'feature="trace"',
            SRC / "lib.rs",
            "-o",
            lib,
        ],
        check=True,
    )
    subprocess.run(
        [
            *flags,
            "-Clto=fat",
            "--extern",
            "mibz2=" + str(lib),
            HERE / "driver.rs",
            "-o",
            BASE / "driver",
        ],
        check=True,
    )


if __name__ == "__main__":
    build()
