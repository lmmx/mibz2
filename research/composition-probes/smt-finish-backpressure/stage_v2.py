#!/usr/bin/env python3
"""Stage candidate_smt_v1 (0d055ac5) and candidate_smt_v2 onto a clean git archive copy."""
import argparse
import io
import shutil
import subprocess
import tarfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
V1_REV = "0d055ac5798d815749a3bc34a2e9dde37f2a84e8"


def replace_once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    n = text.count(old)
    if n != 1:
        raise RuntimeError(f"{path}: expected 1 match for anchor, found {n}:\n{old[:120]}")
    path.write_text(text.replace(old, new, 1))


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("dest", type=Path)
    ap.add_argument("--rev", default="29ce1ebc829a26a770188988df7dc0b1af9ec30c")
    args = ap.parse_args()

    dest: Path = args.dest
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)

    tar_bytes = subprocess.check_output(["git", "-C", str(REPO), "archive", args.rev])
    with tarfile.open(fileobj=io.BytesIO(tar_bytes), mode="r:") as tf:
        tf.extractall(dest)

    # 1. Expose Program::footprint (read-only telemetry helper, zero behavior change).
    prog_rs = dest / "src/open/out_tail_tour/program.rs"
    replace_once(
        prog_rs,
        "    pub(crate) fn reset(&mut self) {\n        self.len = 0;\n    }",
        """    pub(crate) fn reset(&mut self) {
        self.len = 0;
    }

    pub(crate) fn footprint(&self) -> (usize, usize, usize, usize, usize) {
        let slots = self.slots.len() * std::mem::size_of::<[u8; INLINE]>();
        let widths = self.widths.len();
        let long = self.long.len();
        let segs = self.segments.len() * std::mem::size_of::<(u16, u16, u16)>();
        let arena = self.arena.next_page_bytes();
        (slots, widths, long, segs, arena)
    }""",
    )

    ott_rs = dest / "src/open/out_tail_tour.rs"
    replace_once(
        ott_rs,
        "pub(super) struct Arena {\n    next_page: Vec<u16>,\n}",
        """pub(super) struct Arena {
    next_page: Vec<u16>,
}

impl Arena {
    pub(super) fn next_page_bytes(&self) -> usize {
        self.next_page.len() * std::mem::size_of::<u16>()
    }
}""",
    )

    # 2. Expose budget_pub for research candidates.
    bud_rs = dest / "src/placed/contiguous/budget.rs"
    replace_once(
        bud_rs,
        "#[derive(Debug, Eq, PartialEq)]\nstruct Budget {\n    capacity: usize,\n    workers: usize,\n}",
        """#[derive(Debug, Eq, PartialEq)]
pub(super) struct Budget {
    pub(super) capacity: usize,
    pub(super) workers: usize,
}

pub(super) fn budget_pub(data: &[u8], bits: &[u64], levels: &[u32], workers: usize) -> Option<Budget> {
    budget(data, bits, levels, workers)
}""",
    )

    # 3. Add Buffer::total_footprint and expose smt_v1 + smt_v2 modules.
    ctg_rs = dest / "src/placed/contiguous.rs"
    replace_once(
        ctg_rs,
        "impl Buffer {\n    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {",
        """impl Buffer {
    fn total_footprint(&self) -> usize {
        let mut bytes = self.pre.len() + self.runs.len() * std::mem::size_of::<Run>();
        #[cfg(feature = "out-scratch-flat")]
        if let Some(prog) = &self.program {
            if prog.len != 0 {
                let (s, w, l, g, a) = prog.footprint();
                bytes += s + w + l + g + a;
            }
        }
        bytes
    }

    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {""",
    )
    with ctg_rs.open("a") as f:
        f.write("\n#[doc(hidden)]\npub mod smt_v1;\n#[doc(hidden)]\npub mod smt_v2;\n")

    # Copy exact v1 candidate from 0d055ac5 and v2 candidate from this dir
    v1_src = subprocess.check_output(
        ["git", "-C", str(REPO), "show", f"{V1_REV}:research/composition-probes/direct-plan-finish-split/candidate_smt.rs"]
    )
    (dest / "src/placed/contiguous/smt_v1.rs").write_bytes(v1_src)
    shutil.copy2(HERE / "candidate_smt_v2.rs", dest / "src/placed/contiguous/smt_v2.rs")

    # 4. Re-export from lib.rs.
    lib_rs = dest / "src/lib.rs"
    with lib_rs.open("a") as f:
        f.write("\n#[doc(hidden)]\npub use placed::contiguous::{smt_v1, smt_v2};\n")

    # 5. Copy driver example.
    shutil.copy2(HERE / "driver_v2.rs", dest / "examples/smt_v2_driver.rs")
    print(f"staged smt_v1 ({V1_REV[:8]}) + smt_v2 onto {args.rev[:8]} in {dest}")


if __name__ == "__main__":
    main()
