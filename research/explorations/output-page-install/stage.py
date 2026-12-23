#!/usr/bin/env python3
"""Stage the shipped decoder at PIN with the research arms, outside the repository's src/.
Every patch must match exactly once. Usage: stage.py OUT"""
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PIN = "0164e72d0a"
INPUTS = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md", "src", "examples", "tests", "benches"]


def once(path, old, new):
    text = path.read_text()
    if text.count(old) != 1:
        sys.exit(f"{path}: {text.count(old)} matches for {old[:80]!r}")
    path.write_text(text.replace(old, new))


out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
tar = subprocess.run(["git", "archive", PIN, *INPUTS], cwd=HERE.parents[2], check=True, stdout=subprocess.PIPE).stdout
subprocess.run(["tar", "x", "-C", out], input=tar, check=True)
src = out / "src"
(src / "install.rs").write_text((HERE / "install.rs").read_text())
(out / "examples" / "page_install.rs").write_text((HERE / "page_install.rs").read_text())
once(src / "lib.rs", "mod demand_zero;\n", """mod demand_zero;
#[doc(hidden)]
pub mod install;
#[doc(hidden)]
pub fn direct_at(data: &[u8], workers: usize) -> Option<Vec<u8>> {
    placed::contiguous::budget::attempt_budget(data, workers, placed::contiguous::MAX_OUTPUT).map(|x| x.0)
}
""")
b = src / "placed" / "contiguous" / "budget.rs"
once(b, "    decode.decoders.resize_with(shape.workers",
     "    let region = crate::install::Region::new(&mut dst);\n    decode.decoders.resize_with(shape.workers")
once(b, "    let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?;\n    if state.need != 0 {",
     "    let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?;\n    drop(region);\n    if state.need != 0 {")
c = src / "placed" / "contiguous.rs"
once(c, "            if n >= 65_536 {", "            if n >= 65_536 && !crate::install::settles() {")
once(c, """            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        #[cfg(feature = "out-scratch-flat")]""", """            crate::install::place(dst, &self.pre)?;
            return Some(sum);
        }
        #[cfg(feature = "out-scratch-flat")]""")
once(c, """        // A literal block is already contiguous.""", """        if crate::install::arm() != crate::install::PLAIN {
            let mut s = crate::install::Sink::new(dst, k);
            let mut src = 0;
            for &(offset, byte, extra) in &self.runs {
                let from = offset as usize;
                crate::install::put(&mut s, self.pre.get(src..from)?)?;
                crate::install::fill(&mut s, byte, 4 + extra as usize)?;
                src = from + 5;
            }
            crate::install::put(&mut s, self.pre.get(src..)?)?;
            return s.finish();
        }
        // A literal block is already contiguous.""")
p = src / "open" / "out_tail_tour" / "program.rs"
once(p, "        self.emit(scratch, dst, kernels)\n    }\n", """        if crate::install::tiles() {
            return self.emit_tiles(scratch, dst, kernels);
        }
        self.emit(scratch, dst, kernels)
    }

    #[inline(never)]
    fn emit_tiles(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let mut s = crate::install::Sink::new(dst, k);
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last { count as usize } else { PAGE_CODES };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                s.with(|room| {
                    super::spell_program_page(raw, room, &self.slots, &self.widths, &self.long, k.avx2)
                })?;
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        s.finish()
    }
""")
