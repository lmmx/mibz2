"""Check the small differential oracle against errors in the grouped emitter."""

import subprocess as sp
import tempfile
from pathlib import Path

from overlay import late_source
from stage import BASE, HERE, git, replace

# Every variant keeps initialized storage, checked indexing and the CPU gate.
CHANGES = {
    "clean": None,
    "patch": ("q.shift(&mut data, 255)", "q.shift(&mut data, 254)"),
    "head": ("*dst = code;", "*dst = head;"),
    "live": ("= live ^ one;", "= live;"),
    "digit": ("*target = v;", "*target = v ^ 1;"),
    "spill": ("+ v as u32 + 1;", "+ v as u32 + 2;"),
    "tail": ("(1u64 << (end & 63)) - 1;", "u64::MAX;"),
    "rank": ("s.wrapping_add(127)", "s.wrapping_add(126)"),
    "pack": ("let mut at = 1;", "let mut at = 0;"),
    "count": ("current[sym] = row;", "current[sym] = row+1;"),
    "boundary": ("q.next = 256;", "q.next = 257;"),
}

HEADER = """
#![allow(dead_code,unused_imports)]
#[derive(Debug,PartialEq)]
enum ErrorKind {BlockTooLong,RunTooLong,Internal(String)}
mod block {
 #[derive(Default)] pub struct SymBuf {pub bytes:Vec<u8>,pub pos256:Vec<u32>}
 pub struct CompactSymbols {
 pub syms:SymBuf,pub eob:u16,pub crc:u32,pub orig_ptr:u32,
 pub seq_to_unseq:[u8;256],pub max_len:usize
 }
}
"""


def main():
    assert __debug__
    scalar = git("show", BASE + ":src/mtf.rs").decode()
    start = scalar.index("pub(crate) fn mtf_scalar_compact_with_syms(")
    scalar = scalar[start : scalar.index("\n}", start) + 2]
    checks = (HERE / "late_checks.rs").read_text()
    checks = checks[checks.index("fn supported()") : checks.index("#[derive(Default)]")]
    checks = checks[: checks.index("fn oracle(")] + checks[checks.index("#[test]") :]
    s = late_source()
    carry = s[s.index("mod carry {") + len("mod carry {") : s.index("\nmod dated {")]
    carry = (
        carry[: carry.index("impl Pages {")] + carry[carry.index("// A span stays") :]
    )
    carry = replace(
        carry,
        "use super::{Input, Pages, BASES, PAGES, TILE, WORDS};",
        "use super::{PAGES,TILE};",
    )
    text = (
        HEADER
        + "mod mtf { use crate::ErrorKind; const MAX_RUN_WEIGHT:u32=2*1024*1024;"
        + scalar
        + "}\n"
    )
    text += "mod bwt {pub mod pages {const PAGES:usize=512; const TILE:usize=32768;\n"
    for name, change in CHANGES.items():
        v = carry if not change else replace(carry, *change)
        v = v[: v.rindex("}")]
        text += (
            "mod "
            + name
            + " {"
            + v
            + "\nmod checks {use super::{emit,GAP}; use crate::{block::{CompactSymbols,SymBuf},mtf::mtf_scalar_compact_with_syms}; use super::PAGES;"
            + checks
            + "} }\n"
        )
    with tempfile.TemporaryDirectory() as tmp:
        f = Path(tmp) / "negative.rs"
        f.write_text(text + "}}")
        binary = f.with_suffix("")
        sp.run(
            [
                "rustc",
                "--test",
                "--edition=2021",
                "-Copt-level=1",
                "-Cdebug-assertions=yes",
                f,
                "-o",
                binary,
            ],
            check=True,
        )
        for name in CHANGES:
            test = f"bwt::pages::{name}::checks::small"
            r = sp.run(
                [binary, "--exact", test],
                check=False,
                text=True,
                capture_output=True,
                timeout=10,
            )
            if name == "clean":
                assert r.returncode == 0 and "1 passed" in r.stdout, r
            else:
                assert (
                    r.returncode == 101
                    and "1 failed" in r.stdout
                    and "panicked at" in r.stdout
                ), r
            print(name, "matched" if name == "clean" else "detected")


if __name__ == "__main__":
    main()
