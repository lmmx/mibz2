#!/usr/bin/env python3
"""Build isolated overlay binaries in target/diag-counts-anchor-islands/ without modifying src/."""

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SCRATCH = ROOT / "target" / "diag-counts-anchor-islands"
SRC = SCRATCH / "src"
BIN = SCRATCH / "bin"

RUSTC_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cdebuginfo=line-tables-only",
]


def run(cmd):
    print("+", " ".join(map(str, cmd)), flush=True)
    subprocess.run(cmd, check=True)


def prepare_overlay():
    if SRC.exists():
        shutil.rmtree(SRC)
    shutil.copytree(ROOT / "src", SRC)
    BIN.mkdir(parents=True, exist_ok=True)

    # Copy our two safe research modules into scratch src/open/
    shutil.copy(HERE / "diag_counts.rs", SRC / "open" / "diag_counts.rs")
    shutil.copy(HERE / "anchor_islands.rs", SRC / "open" / "anchor_islands.rs")

    # Expose `pub mod open;` in scratch src/lib.rs
    lib_rs = SRC / "lib.rs"
    text = lib_rs.read_text(encoding="utf-8")
    old_mod = "mod open;"
    if text.count(old_mod) != 1:
        raise RuntimeError(f"Expected 1 occurrence of {old_mod!r} in src/lib.rs")
    lib_rs.write_text(text.replace(old_mod, "pub mod open;"), encoding="utf-8")

    # Expose `pub mod diag_counts; pub mod anchor_islands;` and `pub fn run_stock_open` in scratch src/open.rs
    open_rs = SRC / "open.rs"
    otext = open_rs.read_text(encoding="utf-8")
    addition = """
pub mod diag_counts;
pub mod anchor_islands;

impl Kernel {
    /// Expose exact shipped Open (LIMIT=16, lanes::walk) for apples-to-apples Stock timing.
    pub fn run_stock_open(
        &mut self,
        records: &[u16],
        injective: bool,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
    ) -> Counts {
        self.try_run_with::<true, true>(records, injective, n, p, LIMIT, Cap::NONE, out)
            .expect("admitted open block")
    }
}
"""
    open_rs.write_text(otext + addition, encoding="utf-8")

    # Expose `pub fn records_slice` and `pub fn counts_arr` on Runs in scratch src/runs.rs
    runs_rs = SRC / "runs.rs"
    rtext = runs_rs.read_text(encoding="utf-8")
    radd = """
impl Runs {
    pub fn probe_records(&self) -> &[u16] {
        self.records()
    }
    pub fn probe_counts(&self) -> &[u32; 256] {
        &self.counts
    }
}
"""
    runs_rs.write_text(rtext + radd, encoding="utf-8")


def build_lib():
    rlib = BIN / "libmibz2.rlib"
    cmd = [
        "rustc",
        *RUSTC_FLAGS,
        "--crate-name=mibz2",
        "--crate-type=lib",
        str(SRC / "lib.rs"),
        "-o",
        str(rlib),
    ]
    run(cmd)
    return rlib


def build_bin(name: str, src_path: Path, rlib: Path):
    out = BIN / name
    cmd = [
        "rustc",
        *RUSTC_FLAGS,
        str(src_path),
        "--extern",
        f"mibz2={rlib}",
        "-o",
        str(out),
    ]
    run(cmd)
    return out


def main():
    targets = set(sys.argv[1:]) or {"test_exact", "driver"}
    prepare_overlay()
    rlib = build_lib()
    if "test_exact" in targets:
        build_bin("test_exact", HERE / "test_exact.rs", rlib)
    if "driver" in targets and (HERE / "driver.rs").exists():
        build_bin("driver", HERE / "driver.rs", rlib)


if __name__ == "__main__":
    main()
