#!/usr/bin/env python3
"""Apply and deterministically resolve PR #4109 (A2), PR #4111 (H81/b2v9/LB64),
and a292752b (TILE=16K) compositions onto a clean git worktree at 29ce1ebc82.

Usage:
  python3 scripts/compose_patches.py WORKTREE VARIANT
Variants: stock, a2, tile16k, h81, b2v9, lb64,
          a2_b2v9, a2_h81, a2_b2v9_tile16k, a2_h81_tile16k, a2_lb64_tile16k
"""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path

PATCH_DIR = Path(__file__).resolve().parent.parent / "patches"


def run(cmd: list[str], cwd: Path, check: bool = True) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, cwd=cwd, text=True, capture_output=True, check=check)


def resolve_open_rs(path: Path) -> None:
    s = path.read_text()
    old1 = """<<<<<<< ours
        let captured =
            plan.capture::<false>(&mut self.open, n, stats.retained, root, bits, scratch, None);
=======
        let captured = plan.capture(&mut self.open, n, stats.retained, root, bits);
>>>>>>> theirs"""
    new1 = """        let captured =
            plan.capture::<false>(&mut self.open, n, stats.retained, root, bits, None);"""
    old2 = """<<<<<<< ours
        let heads = ranks.queues.heads.as_ref()?;
        let queues = outq::PrefixQueues {
            out: &work[..heads.free_offset(STRIDE)],
            spill: &ranks.queues.spill,
            heads,
            thin: &ranks.thin.0,
        };
        let captured = plan.capture::<true>(
            &mut self.open,
            n,
            stats.retained,
            root,
            bits,
            scratch,
            Some(queues),
        );
=======
        let captured = plan.capture(&mut self.open, n, stats.retained, root, bits);
>>>>>>> theirs"""
    new2 = """        let heads = ranks.queues.heads.as_ref()?;
        let queues = outq::PrefixQueues {
            out: &work[..heads.free_offset(STRIDE)],
            spill: &ranks.queues.spill,
            heads,
            thin: &ranks.thin.0,
        };
        let captured =
            plan.capture::<true>(&mut self.open, n, stats.retained, root, bits, Some(queues));"""
    assert old1 in s, "open.rs conflict hunk 1 mismatch"
    assert old2 in s, "open.rs conflict hunk 2 mismatch"
    s = s.replace(old1, new1, 1).replace(old2, new2, 1)
    assert "<<<<<<<" not in s, "unresolved conflict in open.rs"
    path.write_text(s)


def resolve_program_rs(path: Path, is_lb64: bool) -> None:
    s = path.read_text()
    if is_lb64:
        old_struct = """<<<<<<< ours
    sq_ready: bool,
    sq_first: usize,
    sq_raw_end: usize,
    sq_high: usize,
    sq_packed: Vec<u8>,
    sq_heads: Vec<settled::Front>,
=======
    /// The page tape of the last capture. It is the program's own, not the buffer that other
    /// blocks swap with their decoder's: a swapped-in shorter one had to be zeroed to length again.
    tape: Vec<u8>,
>>>>>>> theirs"""
        new_struct = """    /// The page tape of the last capture. It is the program's own, not the buffer that other
    /// blocks swap with their decoder's: a swapped-in shorter one had to be zeroed to length again.
    tape: Vec<u8>,
    sq_ready: bool,
    sq_first: usize,
    sq_raw_end: usize,
    sq_high: usize,
    sq_packed: Vec<u8>,
    sq_heads: Vec<settled::Front>,"""
        assert old_struct in s, "program.rs lb64 struct conflict mismatch"
        s = s.replace(old_struct, new_struct, 1)

        old_fin = """<<<<<<< ours
        if self.sq_ready {
            if let Some(v) = Vectors::of(kernels) {
                return sq_moment::spell(v, self, scratch, dst, kernels);
            }
        }
        self.emit(scratch, dst, kernels)
=======
        self.emit(dst, kernels)
>>>>>>> theirs"""
        new_fin = """        if self.sq_ready {
            if let Some(v) = Vectors::of(kernels) {
                return sq_moment::spell(v, self, &self.tape, dst, kernels);
            }
        }
        self.emit(dst, kernels)"""
        assert old_fin in s, "program.rs lb64 finish conflict mismatch"
        s = s.replace(old_fin, new_fin, 1)

    old_sig = """<<<<<<< ours
        scratch: &mut Vec<u8>,
        queues: Option<super::super::outq::PrefixQueues<'_>>,
=======
>>>>>>> theirs"""
    new_sig = """        queues: Option<super::super::outq::PrefixQueues<'_>>,"""
    assert old_sig in s, "program.rs capture sig conflict mismatch"
    s = s.replace(old_sig, new_sig, 1)
    assert "<<<<<<<" not in s, "unresolved conflict in program.rs"
    path.write_text(s)


def apply_variant(wt: Path, variant: str) -> None:
    run(["git", "reset", "--hard", "-q", "29ce1ebc82"], wt)
    run(["git", "clean", "-fdq"], wt)
    if variant == "stock":
        return
    if variant in ("a2", "tile16k", "h81", "b2v9", "lb64"):
        run(["git", "apply", str(PATCH_DIR / f"{variant}.patch")], wt)
        return

    parts = variant.split("_")
    base = next(p for p in ("b2v9", "h81", "lb64") if p in parts)
    run(["git", "apply", "--3way", str(PATCH_DIR / f"{base}.patch")], wt)
    if "a2" in parts:
        r = run(["git", "apply", "--3way", str(PATCH_DIR / "a2.patch")], wt, check=False)
        if r.returncode != 0:
            resolve_open_rs(wt / "src/open.rs")
            resolve_program_rs(wt / "src/open/out_tail_tour/program.rs", is_lb64=(base == "lb64"))
            run(["git", "add", "src/open.rs", "src/open/out_tail_tour/program.rs"], wt)
    if "tile16k" in parts:
        r = run(["git", "apply", str(PATCH_DIR / "tile16k.patch")], wt, check=False)
        if r.returncode != 0:
            prog = wt / "src/open/out_tail_tour/program.rs"
            t = prog.read_text()
            assert "const TILE: usize = 32 << 10;" in t
            prog.write_text(t.replace("const TILE: usize = 32 << 10;", "const TILE: usize = 16 << 10;", 1))


def main() -> None:
    wt = Path(sys.argv[1]).resolve()
    variant = sys.argv[2]
    apply_variant(wt, variant)
    print(f"OK: {variant} applied to {wt}")


if __name__ == "__main__":
    main()
