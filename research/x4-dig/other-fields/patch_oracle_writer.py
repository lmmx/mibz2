"""Writer oracle on a staged v0.5.33 tree (research only). With ORACLE_WRITER set in the
environment the driver publishes the exact output (from mibz2::decode, computed before the timed
calls) and:
  mode 1 (ORACLE_WRITER=copy): Program::finish copies the block's bytes from that answer
         into its destination slice and folds the tile CRC over them as before (spelling free);
  hold (ORACLE_WRITER=hold): the answer is only held resident (the oracles' memory, no oracle);
  mode 2 (ORACLE_WRITER=tour): as copy, and capture also skips the page chase that writes the
         code tape (the whole deferred tour free; edited_length still runs).
The block CRC check downstream still compares against the stream's stored CRC."""
import sys
from pathlib import Path
root = Path(sys.argv[1])
def rep(rel, old, new):
    p = root / rel; t = p.read_text()
    assert t.count(old) == 1, (rel, old[:60]); p.write_text(t.replace(old, new, 1))
lib = root / "src/lib.rs"
lib.write_text(lib.read_text() + r'''
#[doc(hidden)]
pub mod research_oracle {
    use std::sync::atomic::{AtomicUsize, Ordering};
    pub static ANSWER: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    pub static BASE: AtomicUsize = AtomicUsize::new(0);
    pub static MODE: AtomicUsize = AtomicUsize::new(0);
    pub fn mode() -> usize { MODE.load(Ordering::Relaxed) }
    pub fn set(answer: Vec<u8>, mode: usize) { let _ = ANSWER.set(answer); MODE.store(mode, Ordering::Relaxed); }
}
''')
rep("src/placed/contiguous/budget.rs", "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n",
    "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n    crate::research_oracle::BASE.store(dst.as_ptr() as usize, std::sync::atomic::Ordering::Relaxed);\n")
rep("src/open/out_tail_tour/program.rs", "#![forbid(unsafe_code)]\n", "")
rep("src/open/out_tail_tour/program.rs",
    "        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;",
    "        if crate::research_oracle::mode() != 2 {\n            self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;\n        }")
rep("src/open/out_tail_tour/program.rs",
    "        if self.len != dst.len() {\n            return None;\n        }\n        self.emit(scratch, dst, kernels)",
    "        if self.len != dst.len() {\n            return None;\n        }\n        if crate::research_oracle::mode() != 0 {\n            let at = dst.as_ptr() as usize - crate::research_oracle::BASE.load(std::sync::atomic::Ordering::Relaxed);\n            let a = crate::research_oracle::ANSWER.get()?;\n            dst.copy_from_slice(a.get(at..at + dst.len())?);\n            let mut sum = !0;\n            for t in dst.chunks(TILE) {\n                sum = crc::update_with(sum, t, kernels);\n            }\n            return Some(!sum);\n        }\n        self.emit(scratch, dst, kernels)")
d = root / "examples/x4.rs"
t = d.read_text()
old = "    drop((out, reference));\n"
assert t.count(old) == 1
t = t.replace(old, """    drop(out);
    match std::env::var("ORACLE_WRITER").as_deref() {
        Ok("copy") => mibz2::research_oracle::set(reference, 1),
        Ok("tour") => mibz2::research_oracle::set(reference, 2),
        Ok("hold") => mibz2::research_oracle::set(reference, 0),
        _ => drop(reference),
    }
""")
d.write_text(t)
