"""Stage v0.5.33 with the joint-reading oracles (research only).

Usage: python3 -B stage.py SRC_TREE DEST

SRC_TREE is `git archive v0.5.33` (3271d52f) extracted. DEST receives a copy with:
- `mibz2::jr`: thread-CPU timers for candidates (0), Huffman read (1), MTF/RLE2 front (2),
  and a per-block record/replay oracle keyed by the block's start bit;
- `Decoder::plan` split into a wrapper that swaps pre-decoded symbols (H) and/or run records
  (F) into the worker's scratch, and the original body (`plan_inner`) which then skips the
  Huffman read and/or `runs::front_compact`;
- the candidate search cached (C);
- examples/jr.rs (driver.rs).
Oracle arms are chosen at run time by JR_ORACLE (none|H|F|HF|HFC|C). Replays are exact by
construction (the recorded symbols and records of the same block); the driver still checks
every timed round's output byte for byte against `mibz2::decode_parallel`.
Swaps are zero-copy (mem::swap with the recorded buffers), so an oracle arm pays one
uncontended mutex lock and a hash lookup per block, and nothing per symbol.
"""
import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent

JR = r'''
/// Research only (x4-dig joint-reading): stage timers and the record/replay oracle.
#[doc(hidden)]
pub mod jr {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
    use std::sync::{Arc, Mutex, OnceLock};
    pub const NAMES: [&str; 3] = ["candidates", "huff", "front"];
    pub static CPU: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    pub static COUNT: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    #[repr(C)]
    struct Ts { s: i64, ns: i64 }
    extern "C" { fn clock_gettime(c: i32, t: *mut Ts) -> i32; }
    #[inline(always)]
    fn now() -> u64 {
        let mut t = Ts { s: 0, ns: 0 };
        // SAFETY: research instrumentation; the kernel writes one timespec
        unsafe { clock_gettime(3, &mut t) };
        t.s as u64 * 1_000_000_000 + t.ns as u64
    }
    pub struct Span(usize, u64);
    #[inline(always)]
    pub fn start(i: usize) -> Span {
        if cfg!(jr_off) { return Span(i, 0); }
        Span(i, now())
    }
    impl Span {
        #[inline(always)]
        pub fn stop(self) {
            if cfg!(jr_off) { return; }
            CPU[self.0].fetch_add(now() - self.1, Relaxed);
            COUNT[self.0].fetch_add(1, Relaxed);
        }
    }
    pub fn reset() {
        for a in CPU.iter().chain(COUNT.iter()) { a.store(0, Relaxed); }
    }
    pub fn snapshot() -> Vec<(&'static str, u64, u64)> {
        (0..NAMES.len()).map(|i| (NAMES[i], CPU[i].load(Relaxed), COUNT[i].load(Relaxed))).collect()
    }

    /// 1: recording; flags (replay): 1 Huffman free, 2 front free, 4 candidates free
    static RECORDING: AtomicU32 = AtomicU32::new(0);
    static FLAGS: AtomicU32 = AtomicU32::new(0);
    #[inline(always)]
    pub fn recording() -> bool { RECORDING.load(Relaxed) != 0 }
    #[inline(always)]
    pub fn huff_free() -> bool { FLAGS.load(Relaxed) & 1 != 0 }
    #[inline(always)]
    pub fn front_free() -> bool { FLAGS.load(Relaxed) & 2 != 0 }
    #[inline(always)]
    pub fn cand_free() -> bool { FLAGS.load(Relaxed) & 4 != 0 }

    pub struct Entry {
        pub crc: u32,
        pub orig_ptr: u32,
        pub s2u: [u8; 256],
        pub eob: u16,
        pub max_len: usize,
        pub end: u64,
        pub takes: bool,
        pub n: usize,
        pub(crate) syms: Mutex<crate::block::SymBuf>,
        pub(crate) runs: Mutex<crate::runs::Runs>,
    }
    static REC: Mutex<Option<HashMap<u64, Entry>>> = Mutex::new(None);
    static MAP: OnceLock<HashMap<u64, Arc<Entry>>> = OnceLock::new();
    static CANDS: Mutex<Option<(usize, Vec<u64>)>> = Mutex::new(None);

    pub fn start_recording() {
        *REC.lock().unwrap() = Some(HashMap::new());
        RECORDING.store(1, Relaxed);
    }
    /// End the recording and arm the replay flags (parsed from `arm`: H, F, C)
    pub fn freeze(arm: &str) -> usize {
        RECORDING.store(0, Relaxed);
        let rec = REC.lock().unwrap().take().unwrap_or_default();
        let n = rec.len();
        let _ = MAP.set(rec.into_iter().map(|(k, v)| (k, Arc::new(v))).collect());
        let mut f = 0;
        if arm.contains('H') { f |= 1; }
        if arm.contains('F') { f |= 2; }
        if arm.contains('C') { f |= 4; }
        FLAGS.store(f, Relaxed);
        n
    }
    pub(crate) fn record_head(bit: u64, b: &crate::block::CompactSymbols, end: u64) {
        let e = Entry {
            crc: b.crc, orig_ptr: b.orig_ptr, s2u: b.seq_to_unseq, eob: b.eob,
            max_len: b.max_len, end, takes: false, n: 0,
            syms: Mutex::new(b.syms.clone()), runs: Mutex::new(Default::default()),
        };
        REC.lock().unwrap().as_mut().unwrap().insert(bit, e);
    }
    pub(crate) fn record_runs(bit: u64, r: &crate::runs::Runs, n: usize) {
        let mut g = REC.lock().unwrap();
        let e = g.as_mut().unwrap().get_mut(&bit).unwrap();
        e.takes = true;
        e.n = n;
        *e.runs.get_mut().unwrap() = r.clone();
    }
    #[inline]
    pub(crate) fn lookup(bit: u64) -> Option<Arc<Entry>> {
        if FLAGS.load(Relaxed) & 3 == 0 { return None; }
        MAP.get()?.get(&bit).cloned()
    }
    pub(crate) fn cands(len: usize, f: impl FnOnce() -> Option<Vec<u64>>) -> Option<Vec<u64>> {
        if cand_free() {
            if let Some((l, v)) = CANDS.lock().unwrap().as_ref() {
                if *l == len { return Some(v.clone()); }
            }
        }
        let _sp = start(0);
        let v = f();
        _sp.stop();
        if recording() {
            if let Some(v) = &v { *CANDS.lock().unwrap() = Some((len, v.clone())); }
        }
        v
    }
    /// The #3481 direct placement attempt (as decode_parallel's i9 cell runs it), without
    /// the i9-only admission, which declines on the VM
    pub fn attempt(data: &[u8], workers: usize) -> Option<(Vec<u8>, usize)> {
        crate::placed::contiguous::budget::attempt_budget(
            data, workers, crate::placed::contiguous::MAX_OUTPUT)
    }
}
'''

WRAPPER = r'''    fn plan(
        &mut self,
        data: &[u8],
        bit: u64,
        level: u32,
        buf: &mut Buffer,
        k: Kernels,
    ) -> Option<Plan> {
        let Some(e) = crate::jr::lookup(bit) else {
            return self.plan_inner(data, bit, level, buf, k, None);
        };
        let mut gs = e.syms.lock().unwrap();
        let mut gr = e.runs.lock().unwrap();
        let (hf, ff) = (crate::jr::huff_free(), crate::jr::front_free() && e.takes);
        if hf { mem::swap(&mut self.syms, &mut *gs); }
        if ff { mem::swap(&mut self.scratch.runs, &mut *gr); }
        let r = self.plan_inner(data, bit, level, buf, k, Some(&e));
        if hf { mem::swap(&mut self.syms, &mut *gs); }
        if ff { mem::swap(&mut self.scratch.runs, &mut *gr); }
        r
    }

    fn plan_inner(
        &mut self,
        data: &[u8],
        bit: u64,
        level: u32,
        buf: &mut Buffer,
        k: Kernels,
        pre: Option<&crate::jr::Entry>,
    ) -> Option<Plan> {
        let _sp = crate::jr::start(1);
        let (b, end_bit) = if let Some(e) = pre.filter(|_| crate::jr::huff_free()) {
            (block::CompactSymbols {
                crc: e.crc, orig_ptr: e.orig_ptr, seq_to_unseq: e.s2u,
                syms: mem::take(&mut self.syms), eob: e.eob, max_len: e.max_len,
            }, e.end)
        } else {
        let mut br = Bits::at(item_window(data, bit), bit);
'''

PATCHES = [
    ("src/lib.rs", "pub mod placed;\n", "pub mod placed;\n" + JR),
    ("src/runs.rs", "pub struct Runs {", "#[derive(Clone)]\npub struct Runs {"),
    ("src/placed/contiguous/budget.rs",
     "    let bits = candidates(data, workers)?;",
     "    let bits = crate::jr::cands(data.len(), || candidates(data, workers))?;"),
    ("src/placed/contiguous.rs",
     """    fn plan(
        &mut self,
        data: &[u8],
        bit: u64,
        level: u32,
        buf: &mut Buffer,
        k: Kernels,
    ) -> Option<Plan> {
        let mut br = Bits::at(item_window(data, bit), bit);
""", WRAPPER),
    ("src/placed/contiguous.rs",
     """        if br.overran() {
            return None;
        }
        let s = &mut self.scratch;""",
     """        if br.overran() {
            return None;
        }
        let end_bit = br.bit_pos();
        (b, end_bit)
        };
        _sp.stop();
        if crate::jr::recording() {
            crate::jr::record_head(bit, &b, end_bit);
        }
        let s = &mut self.scratch;"""),
    ("src/placed/contiguous.rs",
     """        let len = if s.inverse.reads_runs() && runs::takes_runs_compact(&b) {
            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;""",
     """        let ffree = pre.is_some_and(|e| e.takes) && crate::jr::front_free();
        let takes = if ffree { true } else { s.inverse.reads_runs() && runs::takes_runs_compact(&b) };
        let len = if takes {
            let _sp = crate::jr::start(2);
            let n = if ffree { pre.unwrap().n } else { runs::front_compact(&b, &mut s.runs, k).ok()? };
            _sp.stop();
            if crate::jr::recording() {
                crate::jr::record_runs(bit, &s.runs, n);
            }"""),
]


def patch(root, patches):
    for rel, old, new in patches:
        p = root / rel
        text = p.read_text()
        n = text.count(old)
        if n != 1:
            raise SystemExit(f"{rel}: expected 1 match, found {n}: {old[:70]!r}")
        p.write_text(text.replace(old, new, 1))
    p = root / "src/placed/contiguous.rs"
    t = p.read_text()
    assert t.count("end: br.bit_pos(),") == 2
    p.write_text(t.replace("end: br.bit_pos(),", "end: end_bit,"))


def main():
    src, dest = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(src, dest, ignore=shutil.ignore_patterns("target"))
    patch(dest, PATCHES)
    shutil.copy(HERE / "driver.rs", dest / "examples/jr.rs")
    print(f"staged at {dest}")


if __name__ == "__main__":
    main()
