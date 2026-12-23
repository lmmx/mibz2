#!/usr/bin/env python3
"""Build an isolated test tree from the shipping sources at HEAD.

Factor the part of Pool::new that accepts an ordered list of candidates, then
cap the worker view at the scanner limit and add a child module and two ab arms. No installed source file is changed.
"""

from pathlib import Path
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
INPUTS = (
    "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md",
    "src", "examples", "tests", "benches", "research/composition-probes/cycle-tape-emitter-i9/src",
)
NEW = """        let mut last = None;
        let levels: Vec<u32> = cands"""
FACTOR = """        Self::from_candidates(data, workers, affinity, cands)
    }

    fn from_candidates(data: D, workers: usize, affinity: bool, cands: Vec<u64>) -> Self {
        let bytes = data.as_ref();
""" + NEW
MATCH = '        "mibz2-whole" => whole(path, h, last, |d| {'
ARMS = """        "wp-pool" | "wp-stream" => whole(path, h, last, |d| {
            let (out, pooled) =
                mibz2::pooled::parallel_copy::decode(d, threads).map_err(|e| e.to_string())?;
            if pooled != (arm == "wp-pool") {
                return Err("unexpected whole-output route".to_owned());
            }
            Ok(out)
        }),
""" + MATCH


def rewrite(path, needle, replacement, extra=""):
    body = path.read_text()
    if body.count(needle) != 1:
        raise ValueError(f"expected exactly one insertion point in {path}")
    path.write_text(body.replace(needle, replacement) + extra)


def stage(dest):
    dest = dest.resolve()
    if ROOT / "target" not in dest.parents:
        raise ValueError("stage inside this checkout's target/ only")
    dest.mkdir(parents=True)
    probe = HERE.relative_to(ROOT)
    inputs = [*INPUTS, probe / "parallel_copy.rs", probe / "tests.rs"]
    archive = subprocess.check_output(["git", "archive", "HEAD", *inputs], cwd=ROOT)
    subprocess.run(["tar", "-x", "-C", dest], check=True, input=archive)
    rewrite(dest / "src/pooled.rs", NEW, FACTOR, '\n#[doc(hidden)]\npub mod parallel_copy;\n')
    # Use the canonical scanner bound. In this staged executable the control
    # is the shipped stream path and only the candidate uses block workers.
    rewrite(dest / "src/stream.rs", "const MAX_ITEM: usize =", "pub(crate) const MAX_ITEM: usize =")
    rewrite(dest / "src/pooled.rs", "Bits::at(self.data.as_ref(), bit);",
            "parallel_copy::item_bits(self.data.as_ref(), bit);")
    rewrite(dest / "examples/ab.rs", MATCH, ARMS)
    module = dest / "src/pooled/parallel_copy"
    module.mkdir(parents=True)
    shutil.copyfile(dest / probe / "parallel_copy.rs", module.with_suffix(".rs"))
    shutil.copyfile(dest / probe / "tests.rs", module / "tests.rs")


if __name__ == "__main__":
    stage(Path(sys.argv[1]))
