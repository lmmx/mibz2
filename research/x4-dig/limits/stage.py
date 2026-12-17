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
    '"alloc_zeroed", "valid_tail", "c_resize", "c_pass1", "c_finish", "try_program", "chase_floor", "cap_edlen",')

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
    pub const FRONTREC: u32 = 32;  // record each program block's front output (warm-up only)
    pub const FRONTCACHE: u32 = 64; // oracle F*: program blocks skip Huffman + MTF/RLE2 (records copied in)
    pub const CHASEFLOOR: u32 = 128; // measurement: time an 8-lane pure walk over the real links in capture (extra work)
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

FRONT_MOD = r"""
/// Research only (x4-dig limits): per-block cache of the Huffman + MTF/RLE2 front's output
#[doc(hidden)]
pub mod limits_front {
    use std::collections::HashMap;
    use std::sync::{Arc, RwLock};
    pub struct Entry {
        pub(crate) recs: Vec<u16>, pub(crate) counts: [u32; 256], pub(crate) trusted: bool,
        pub(crate) len: usize, pub(crate) injective: bool,
        pub(crate) n: usize, pub(crate) ptr: u32, pub(crate) crc: u32, pub(crate) end: u64,
        pub(crate) syms: usize,
    }
    pub static FRONT: RwLock<Option<HashMap<u64, Arc<Entry>>>> = RwLock::new(None);
    pub fn get(bit: u64) -> Option<Arc<Entry>> {
        FRONT.read().unwrap().as_ref()?.get(&bit).cloned()
    }
    pub fn put(bit: u64, e: Entry) {
        FRONT.write().unwrap().get_or_insert_with(HashMap::new).insert(bit, Arc::new(e));
    }
    pub fn stats() -> (usize, usize, usize) {
        let g = FRONT.read().unwrap();
        let Some(m) = g.as_ref() else { return (0, 0, 0) };
        (m.len(), m.values().map(|e| e.recs.len()).sum(), m.values().map(|e| e.syms).sum())
    }
}
"""

FRONT = [
    ("src/lib.rs", "pub mod placed;\n", "pub mod placed;\n" + FRONT_MOD),
    ("src/runs.rs", "impl Runs {\n    /// Whether the records are guaranteed injective",
     "impl Runs {\n    pub(crate) fn limits_save(&self) -> (Vec<u16>, [u32; 256], bool, usize, bool) {\n        (self.runs.clone(), self.counts, self.trusted, self.len, self.injective)\n    }\n    pub(crate) fn limits_restore(&mut self, recs: &[u16], counts: &[u32; 256], trusted: bool, len: usize, injective: bool) {\n        self.runs.clear();\n        self.runs.extend_from_slice(recs);\n        self.counts = *counts;\n        self.trusted = trusted;\n        self.len = len;\n        self.injective = injective;\n    }\n}\n\nimpl Runs {\n    /// Whether the records are guaranteed injective"),
    ("src/placed/contiguous.rs",
     "    ) -> Option<Plan> {\n        let mut br = Bits::at(item_window(data, bit), bit);",
     "    ) -> Option<Plan> {\n        #[cfg(feature = \"out-scratch-flat\")]\n        if crate::limits::on(crate::limits::FRONTCACHE) {\n            if let Some(e) = crate::limits_front::get(bit) {\n                let s = &mut self.scratch;\n                if let Some(prog) = buf.program.as_mut() { prog.reset(); }\n                buf.settled_crc = None;\n                s.runs.limits_restore(&e.recs, &e.counts, e.trusted, e.len, e.injective);\n                let program = buf.program.get_or_insert_with(Box::default);\n                let len = s.inverse.try_program(&s.runs, e.n, e.ptr, &mut s.rle, &mut buf.pre, program, k)?;\n                return Some(Plan { end: e.end, level, len, crc: e.crc });\n            }\n        }\n        let mut br = Bits::at(item_window(data, bit), bit);"),
    ("src/placed/contiguous.rs",
     "                    self.syms = b.syms;\n                    return Some(Plan {",
     "                    if crate::limits::on(crate::limits::FRONTREC) {\n                        let (recs, counts, trusted, rl, injective) = s.runs.limits_save();\n                        crate::limits_front::put(bit, crate::limits_front::Entry { recs, counts, trusted, len: rl, injective, n, ptr, crc: b.crc, end: br.bit_pos(), syms: b.syms.bytes.len() });\n                    }\n                    self.syms = b.syms;\n                    return Some(Plan {"),
]
PATCHES += FRONT

CHASE = [
    ("src/open/out_tail_tour/program.rs",
     "        let (codes, spelled) = (o.lens.len(), o.spelling.len());\n        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {",
     "        let (codes, spelled) = (o.lens.len(), o.spelling.len());\n        if crate::limits::on(crate::limits::CHASEFLOOR) {\n            // floor proxy: N independent lanes walk the real link array, m steps in total\n            let sp = crate::ledger::start(18);\n            let links = &o.edges[..m];\n            let mask = (1u32 << bits) - 1;\n            const L: usize = 8;\n            let mut x: [u32; L] = std::array::from_fn(|i| ((root as usize + i * m / L) % m) as u32);\n            let mut acc = 0u32;\n            for _ in 0..m / L {\n                for l in 0..L {\n                    let e = links[x[l] as usize];\n                    acc = acc.wrapping_add(e >> bits);\n                    x[l] = e & mask;\n                }\n            }\n            std::hint::black_box(acc);\n            sp.stop(m);\n        }\n        let sp_ed = crate::ledger::start(19);\n        let edl = interval_rle::edited_length(o, n, m, root, bits);\n        sp_ed.stop(m);\n        let Some(end) = edl else {"),
]
PATCHES += CHASE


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
