#!/usr/bin/env python3
"""Stage candidate_bp.rs (and unmodified candidate_smt.rs from 0d055ac5) onto a clean git archive copy."""
import argparse
import io
import shutil
import subprocess
import tarfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ORIG_REF = "0d055ac5798d815749a3bc34a2e9dde37f2a84e8"
ORIG_CAND = "research/composition-probes/direct-plan-finish-split/candidate_smt.rs"


def replace_once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    n = text.count(old)
    if n != 1:
        raise RuntimeError(f"{path}: expected 1 match for anchor, found {n}:\n{old[:140]}")
    path.write_text(text.replace(old, new, 1))


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("dest", type=Path)
    ap.add_argument("--rev", default="bfa29cfd1ed54bc47b1376b6f72c2fbd9b8522b0")
    args = ap.parse_args()

    dest: Path = args.dest
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)

    tar_bytes = subprocess.check_output(["git", "-C", str(REPO), "archive", args.rev])
    with tarfile.open(fileobj=io.BytesIO(tar_bytes), mode="r:") as tf:
        tf.extractall(dest)

    # 1. Read-only Program footprint helper (no behavior change).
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

    # 2. Read-only budget() visibility for research module.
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

    # 3. Declare research submodules inside contiguous.rs.
    ctg_rs = dest / "src/placed/contiguous.rs"
    with ctg_rs.open("a") as f:
        f.write("\n#[doc(hidden)]\npub mod candidate_bp;\n#[doc(hidden)]\npub mod candidate_smt;\n")

    shutil.copy2(HERE / "candidate_bp.rs", dest / "src/placed/contiguous/candidate_bp.rs")

    # Fetch unmodified candidate_smt.rs from 0d055ac5 for direct deadlock comparison.
    orig_src = subprocess.check_output(["git", "-C", str(REPO), "show", f"{ORIG_REF}:{ORIG_CAND}"], text=True)
    (dest / "src/placed/contiguous/candidate_smt.rs").write_text(orig_src)

    # 4. Re-export research modules from lib.rs.
    lib_rs = dest / "src/lib.rs"
    with lib_rs.open("a") as f:
        f.write("\n#[doc(hidden)]\npub use placed::contiguous::candidate_bp;\n#[doc(hidden)]\npub use placed::contiguous::candidate_smt;\n")

    # 5. Copy driver example.
    shutil.copy2(HERE / "bp_driver.rs", dest / "examples/bp_driver.rs")
    print(f"staged candidate_bp.rs + candidate_smt.rs ({ORIG_REF[:8]}) into {dest} from {args.rev[:8]}")


if __name__ == "__main__":
    main()
