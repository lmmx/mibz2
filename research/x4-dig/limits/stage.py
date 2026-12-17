"""Stage v0.5.33 with per-stage thread-CPU timers (research only, x4-dig limits lens).

Usage: python3 -B stage.py SRC_TREE DEST [--off] [--oracle NAME ...]

SRC_TREE is `git archive v0.5.33` (3271d52f) extracted. Reuses the x4-core-ms-ledger timer
module and patches, adapted to v0.5.33's plan()/finish()/try_program shape. `--off` builds
the same tree with timers compiled out (cfg ledger_off via RUSTFLAGS, not here).
Oracles are applied by oracles.py on top.
"""
import importlib.util, shutil, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
LED = HERE.parents[1] / "composition-probes/x4-core-ms-ledger/stage.py"
spec = importlib.util.spec_from_file_location("ledger_stage", LED)
st = importlib.util.module_from_spec(spec); spec.loader.exec_module(st)

LEDGER = st.LEDGER.replace("[&str; 17]", "[&str; 20]").replace("; 17]", "; 20]").replace(
    '"alloc_zeroed", "valid_tail", "c_resize", "c_pass1", "c_finish",',
    '"alloc_zeroed", "valid_tail", "c_resize", "c_pass1", "c_finish", "try_program", "prog_spell", "prog_crc",')

KEEP = {1, 2, 3, 4, 5, 6, 7, 11, 12, 13, 14}  # indices into st.PATCHES that still apply
PATCHES = [("src/lib.rs", "pub mod placed;\n", "pub mod placed;\n" + LEDGER)]
PATCHES += [p for i, p in enumerate(st.PATCHES) if i in KEEP and i != 0]
PATCHES += [
    ("src/placed/contiguous.rs",
     "                if let Some(len) =\n                    s.inverse\n                        .try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k)\n                {",
     "                let _sp = crate::ledger::start(17);\n                let r = s.inverse.try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k);\n                _sp.stop(n);\n                if let Some(len) = r\n                {"),
    ("src/placed/contiguous.rs",
     "            if prog.len != 0 {\n                return prog.finish(&self.pre, dst, k);\n            }",
     "            if prog.len != 0 {\n                let _sp = crate::ledger::start(8);\n                let r = prog.finish(&self.pre, dst, k);\n                _sp.stop(dst.len());\n                return r;\n            }"),
    ("src/open.rs",
     "        let built = self.open.construct_capped::<true, true>(",
     "        let _sp = crate::ledger::start(4);\n        let built = self.open.construct_capped::<true, true>("),
    ("src/open.rs",
     "        self.open.rle_meta.enabled = false;\n        let (stats, root, bits) = built?;\n        plan.capture(&mut self.open, n, stats.retained, root, bits, scratch)",
     "        _sp.stop(n);\n        self.open.rle_meta.enabled = false;\n        let (stats, root, bits) = built?;\n        let _sp = crate::ledger::start(5);\n        let r = plan.capture(&mut self.open, n, stats.retained, root, bits, scratch);\n        _sp.stop(n);\n        r"),
]
PATCHES += st.THP_PATCHES + st.CONSTRUCT_PATCHES


# ---- limits-lens oracle and mechanism arms, all toggled at run time (one binary per build) ----
ORACLE_MOD = r'''
/// Research only (x4-dig limits): run-time arm switches and oracle inputs.
#[doc(hidden)]
pub mod limits {
    use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
    use std::sync::{Mutex, OnceLock};
    pub const PREPROV: u32 = 1;   // oracle: destination provisioned before the call
    pub const POP: u32 = 2;       // mechanism: MADV_POPULATE_WRITE each block's interval before finish
    pub const SPELLCOPY: u32 = 4; // oracle: program finish = memcpy of the reference bytes + tile CRC
    pub const NOCRC: u32 = 8;     // oracle: program finish skips CRC (check skipped)
    pub const POPALL: u32 = 16;   // mechanism: one MADV_POPULATE_WRITE of the whole destination at allocation
    pub static MODE: AtomicU32 = AtomicU32::new(0);
    pub static BASE: AtomicUsize = AtomicUsize::new(0);
    pub static CAP: AtomicUsize = AtomicUsize::new(0);
    pub static READY: Mutex<Option<Vec<u8>>> = Mutex::new(None);
    pub static REF: OnceLock<Vec<u8>> = OnceLock::new();
    #[inline(always)]
    pub fn on(f: u32) -> bool { MODE.load(Relaxed) & f != 0 }
    extern "C" { fn madvise(a: *mut u8, n: usize, advice: i32) -> i32; }
    /// MADV_POPULATE_WRITE over the pages that cover `s` (content is preserved)
    pub fn populate(s: &mut [u8]) {
        if s.is_empty() { return; }
        let lo = s.as_ptr() as usize & !4095;
        let hi = (s.as_ptr() as usize + s.len()).next_multiple_of(4096);
        // SAFETY: research only; the pages lie inside the live destination allocation,
        // POPULATE_WRITE only prefaults them writable and never changes their bytes
        unsafe { madvise(lo as *mut u8, hi - lo, 23) };
    }
    /// A provisioned all-zero vector of `n` bytes for the next call (oracle PREPROV)
    pub fn ready(n: usize) {
        let mut v = crate::demand_zero::try_zeroed(n).unwrap();
        for i in (0..n).step_by(4096) { v[i] = 0; }
        *READY.lock().unwrap() = Some(v);
    }
}
'''

ORACLES = [
    ("src/lib.rs", "pub mod placed;\n", "pub mod placed;\n" + ORACLE_MOD),
    ("src/demand_zero.rs",
     "    if n == 0 {\n        return Some(Vec::new());\n    }\n    let layout",
     "    if n == 0 {\n        return Some(Vec::new());\n    }\n    crate::limits::CAP.store(n, std::sync::atomic::Ordering::Relaxed);\n    if crate::limits::on(crate::limits::PREPROV) {\n        if let Some(v) = crate::limits::READY.lock().unwrap().take() {\n            if v.len() == n { return Some(v); }\n        }\n    }\n    let layout"),
    ("src/placed/contiguous/budget.rs",
     "    decode.decoders.resize_with(shape.workers, Decoder::default);",
     "    crate::limits::BASE.store(dst.as_ptr() as usize, std::sync::atomic::Ordering::Relaxed);\n    if crate::limits::on(crate::limits::POPALL) { crate::limits::populate(&mut dst); }\n    decode.decoders.resize_with(shape.workers, Decoder::default);"),
    ("src/placed/contiguous.rs",
     "                Work::Finish(buf, dst, stored) => {\n                    if buf.finish(dst, k)? != stored {",
     "                Work::Finish(buf, dst, stored) => {\n                    if crate::limits::on(crate::limits::POP) { crate::limits::populate(dst); }\n                    let got = buf.finish(dst, k)?;\n                    if got != stored && !crate::limits::on(crate::limits::NOCRC) {"),
    ("src/placed/contiguous.rs",
     "            if prog.len != 0 {\n                let _sp = crate::ledger::start(8);",
     "            if prog.len != 0 && crate::limits::on(crate::limits::SPELLCOPY) {\n                let _sp = crate::ledger::start(8);\n                if prog.len != dst.len() { return None; }\n                let off = dst.as_ptr() as usize - crate::limits::BASE.load(std::sync::atomic::Ordering::Relaxed);\n                let src = &crate::limits::REF.get()?[off..off + dst.len()];\n                let mut sum = !0;\n                for (d, s) in dst.chunks_mut(32 << 10).zip(src.chunks(32 << 10)) {\n                    d.copy_from_slice(s);\n                    if !crate::limits::on(crate::limits::NOCRC) { sum = crc::update_with(sum, d, k); }\n                }\n                _sp.stop(dst.len());\n                return Some(!sum);\n            }\n            if prog.len != 0 {\n                let _sp = crate::ledger::start(8);"),
    ("src/open/out_tail_tour/program.rs",
     "                if d - at >= TILE {\n                    sum = crc::update_with(sum, &dst[at..d], k);",
     "                if d - at >= TILE {\n                    if !crate::limits::on(crate::limits::NOCRC) { sum = crc::update_with(sum, &dst[at..d], k); }"),
    ("src/open/out_tail_tour/program.rs",
     "        sum = crc::update_with(sum, &dst[at..d], k);\n        (d == self.len)",
     "        if !crate::limits::on(crate::limits::NOCRC) { sum = crc::update_with(sum, &dst[at..d], k); }\n        (d == self.len)"),
]
PATCHES += ORACLES

def main():
    src, dest = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(src, dest)
    st.patch(dest, PATCHES)
    shutil.copy(HERE / "driver.rs", dest / "examples/ledger.rs")
    print(f"staged {dest}")


if __name__ == "__main__":
    main()
