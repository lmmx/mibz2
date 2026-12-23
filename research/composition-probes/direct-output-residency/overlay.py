#!/usr/bin/env python3
"""Stage the research arms on a throwaway copy of the shipped source (never on `src/`).

    overlay.py TREE     TREE is a worktree or copy at v0.5.35's src

Adds `mibz2::retire` (the arm switch and the line retirement), calls it from `Program::emit` after
each tile's CRC, and exposes the direct route at a chosen worker count.
"""
import sys
from pathlib import Path

T = Path(sys.argv[1])


def sub(path: str, old: str, new: str, count: int = 1) -> None:
    p = T / path
    s = p.read_text()
    assert s.count(old) == count, (path, old, s.count(old))
    p.write_text(s.replace(old, new))


(T / "src/retire.rs").write_text('''//! Research only: finished output leaves the caches once nothing in the decoder reads it again.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// 0: shipped. 1: retire each tile straight after its CRC. 2: one tile later. 3: walk the same
/// lines and issue nothing (the loop's own price).
pub static ARM: AtomicU32 = AtomicU32::new(0);

/// Write back and drop every whole line of `b`.
#[inline(never)]
pub fn lines(b: &[u8], arm: u32) {
    let p = b.as_ptr() as usize;
    let (mut a, end) = (p.next_multiple_of(64), (p + b.len()) & !63);
    while a < end {
        // SAFETY (B5): `a` is a line wholly inside `b`, which is live and borrowed for the call.
        // CLFLUSHOPT changes where the line is held, never its bytes; the caller has checked the
        // CPU has it. No fence is needed: nothing orders against another agent's non-coherent read.
        unsafe {
            if arm == 3 {
                core::arch::asm!("/* {0} */", in(reg) a, options(nostack, preserves_flags));
            } else {
                core::arch::asm!("clflushopt [{0}]", in(reg) a, options(nostack, preserves_flags));
            }
        }
        a += 64;
    }
}

#[inline]
pub(crate) fn arm() -> u32 {
    ARM.load(Relaxed)
}
''')
sub("src/lib.rs", "mod demand_zero;", "mod demand_zero;\npub mod retire;\n\n/// Research: the direct route at `workers`, whatever the machine.\npub fn decode_direct(data: &[u8], workers: usize) -> Option<Vec<u8>> {\n    placed::contiguous::budget::attempt_budget(data, workers, placed::contiguous::MAX_OUTPUT).map(|r| r.0)\n}")
P = "src/open/out_tail_tour/program.rs"
sub(P, "        let mut sum = !0;\n        for &(first, last, count)", "        let mut sum = !0;\n        let arm = crate::retire::arm();\n        let mut back = 0;\n        for &(first, last, count)")
sub(P, "                    sum = crc::update_with(sum, &dst[at..d], k);\n                    at = d;\n", """                    sum = crc::update_with(sum, &dst[at..d], k);
                    if arm == 1 || arm == 3 {
                        crate::retire::lines(&dst[at..d], arm);
                    } else if arm == 2 {
                        crate::retire::lines(&dst[back..at], arm);
                        back = at;
                    }
                    at = d;
""")
sub(P, "        sum = crc::update_with(sum, &dst[at..d], k);\n        (d == self.len)", "        sum = crc::update_with(sum, &dst[at..d], k);\n        if arm != 0 {\n            crate::retire::lines(&dst[if arm == 2 { back } else { at }..d], arm);\n        }\n        (d == self.len)")
print("staged", T)
