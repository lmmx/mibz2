"""Stage the #3481 qbase tree (or stock) and add the core-ms ledger instrumentation.

Usage: python3 -B stage.py CANDIDATE_CHECKOUT DEST ARM [--plain]

CANDIDATE_CHECKOUT is a checkout of 34f82d25ac29caa6ae7a80836998d27161677b6f (the #3604
candidate role). Its own i9 stage.py builds the exact `stock` or `qbase` tree; this script then
adds `mibz2::ledger` (thread-CPU timers per stage, research only) and copies `driver.rs` in as
`examples/ledger.rs`. With --plain the timers compile to nothing (`cfg(ledger_off)`), so the same
tree gives an uninstrumented control for the timer overhead.

Nothing here changes decoder logic: every patch wraps an existing call in a timer.
"""
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CAND_PIN = "34f82d25ac29caa6ae7a80836998d27161677b6f"

LEDGER = r'''
/// Research only (x4-core-ms-ledger): summed thread-CPU and wall nanoseconds per stage.
#[doc(hidden)]
pub mod ledger {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    pub const NAMES: [&str; 17] = [
        "candidates", "huff", "front_runs", "front_mtf", "construct", "capture",
        "invert_other", "rle_plan", "finish_prog", "finish_lit", "take", "worker_total",
        "alloc_zeroed", "valid_tail", "c_resize", "c_pass1", "c_finish",
    ];
    pub static CPU: [AtomicU64; 17] = [const { AtomicU64::new(0) }; 17];
    pub static WALL: [AtomicU64; 17] = [const { AtomicU64::new(0) }; 17];
    pub static COUNT: [AtomicU64; 17] = [const { AtomicU64::new(0) }; 17];
    pub static BYTES: [AtomicU64; 17] = [const { AtomicU64::new(0) }; 17];
    #[repr(C)]
    struct Ts { s: i64, ns: i64 }
    extern "C" { fn clock_gettime(c: i32, t: *mut Ts) -> i32; }
    #[inline(always)]
    fn now(c: i32) -> u64 {
        let mut t = Ts { s: 0, ns: 0 };
        // SAFETY: research instrumentation; the kernel writes one timespec
        unsafe { clock_gettime(c, &mut t) };
        t.s as u64 * 1_000_000_000 + t.ns as u64
    }
    pub struct Span(usize, u64, u64);
    #[inline(always)]
    pub fn start(i: usize) -> Span {
        if cfg!(ledger_off) { return Span(i, 0, 0); }
        Span(i, now(3), now(1))
    }
    impl Span {
        #[inline(always)]
        pub fn stop(self, bytes: usize) {
            if cfg!(ledger_off) { return; }
            CPU[self.0].fetch_add(now(3) - self.1, Relaxed);
            WALL[self.0].fetch_add(now(1) - self.2, Relaxed);
            COUNT[self.0].fetch_add(1, Relaxed);
            BYTES[self.0].fetch_add(bytes as u64, Relaxed);
        }
    }
    pub fn reset() {
        for a in CPU.iter().chain(WALL.iter()).chain(COUNT.iter()).chain(BYTES.iter()) {
            a.store(0, Relaxed);
        }
    }
    pub fn snapshot() -> Vec<(&'static str, u64, u64, u64, u64)> {
        (0..NAMES.len())
            .map(|i| (NAMES[i], CPU[i].load(Relaxed), WALL[i].load(Relaxed),
                      COUNT[i].load(Relaxed), BYTES[i].load(Relaxed)))
            .collect()
    }
    /// The #3481 direct placement attempt, without the i9-only admission
    pub fn attempt(data: &[u8], workers: usize) -> Option<(Vec<u8>, usize)> {
        crate::placed::contiguous::budget::attempt_budget(
            data, workers, crate::placed::contiguous::MAX_OUTPUT)
    }
}
'''

# (file, old, new): each old must occur exactly once
PATCHES = [
    ("src/lib.rs", "pub mod placed;\n", "pub mod placed;\n" + LEDGER),
    # candidate search: each scanning thread, including the caller
    ("src/placed/contiguous.rs",
     "    let scan = |i: usize| {\n        let mut v = Vec::new();",
     "    let scan = |i: usize| {\n        let _sp = crate::ledger::start(0);\n        let mut v = Vec::new();"),
    ("src/placed/contiguous.rs",
     "            start = end;\n        }\n        Some(v)\n    };",
     "            start = end;\n        }\n        _sp.stop(0);\n        Some(v)\n    };"),
    # Huffman read
    ("src/placed/contiguous.rs",
     "        let mut br = Bits::at(item_window(data, bit), bit);\n",
     "        let mut br = Bits::at(item_window(data, bit), bit);\n        let _sp = crate::ledger::start(1);\n"),
    ("src/placed/contiguous.rs",
     "        if br.overran() {\n            return None;\n        }\n        let s = &mut self.scratch;",
     "        _sp.stop(0);\n        if br.overran() {\n            return None;\n        }\n        let s = &mut self.scratch;"),
    # front: runs
    ("src/placed/contiguous.rs",
     "            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;",
     "            let _sp = crate::ledger::start(2);\n            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n            _sp.stop(n);"),
    # front: column MTF and its inversion
    ("src/placed/contiguous.rs",
     "            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;",
     "            let _sp = crate::ledger::start(3);\n            let n = mtf::mtf_compact(&b, &mut s.ll, &mut s.counts, k).ok()?;\n            _sp.stop(n);\n            let _sp = crate::ledger::start(6);"),
    ("src/placed/contiguous.rs",
     "                s.inverse.invert(&s.ll, &s.counts, ptr, &mut buf.pre);\n            }\n",
     "                s.inverse.invert(&s.ll, &s.counts, ptr, &mut buf.pre);\n            }\n            _sp.stop(n);\n"),
    # Open runs fallback inversion
    ("src/placed/contiguous.rs",
     "            if !s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k) || buf.pre.len() != n {",
     "            let _sp = crate::ledger::start(6);\n            let ok = s.inverse.invert_runs(&s.runs, n, ptr, &mut buf.pre, k);\n            _sp.stop(n);\n            if !ok || buf.pre.len() != n {"),
    # RLE1 plan
    ("src/placed/contiguous.rs",
     "        let len = rle::plan(&buf.pre, &mut buf.runs, k).ok()?;\n        Some(Plan {",
     "        let _sp = crate::ledger::start(7);\n        let len = rle::plan(&buf.pre, &mut buf.runs, k).ok()?;\n        _sp.stop(len);\n        Some(Plan {"),
    # finish
    ("src/placed/contiguous.rs",
     "    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {\n        if let Some(prog) = &self.program {\n            if prog.len != 0 {\n                return prog.finish(&self.pre, dst, k);\n            }\n        }",
     "    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {\n        if let Some(prog) = &self.program {\n            if prog.len != 0 {\n                let _sp = crate::ledger::start(8);\n                let r = prog.finish(&self.pre, dst, k);\n                _sp.stop(dst.len());\n                return r;\n            }\n        }\n        let _sp = crate::ledger::start(9);\n        let r = self.finish_lit(dst, k);\n        _sp.stop(dst.len());\n        r\n    }\n\n    fn finish_lit(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {"),
    # take (lock + condvar waits)
    ("src/placed/contiguous.rs",
     "        while let Some(job) = self.take() {",
     "        let _all = crate::ledger::start(11);\n        loop {\n            let _sp = crate::ledger::start(10);\n            let job = self.take();\n            _sp.stop(0);\n            let Some(job) = job else { break };"),
    ("src/placed/contiguous.rs",
     "                    self.state.lock().unwrap().free.push(buf);\n                }\n            }\n        }\n        Some(())",
     "                    self.state.lock().unwrap().free.push(buf);\n                }\n            }\n        }\n        _all.stop(0);\n        Some(())"),
    # the destination
    ("src/placed/contiguous/budget.rs",
     "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;",
     "    let _sp = crate::ledger::start(12);\n    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n    if std::env::var_os(\"LEDGER_PREFAULT\").is_some() {\n        // oracle only: provision every destination page before the timed epoch\n        for i in (0..dst.len()).step_by(4096) {\n            dst[i] = 0;\n        }\n    }\n    _sp.stop(shape.capacity);"),
    ("src/placed/contiguous/budget.rs",
     "    let len = shape.capacity - state.tail.len();\n    drop(state);\n    dst.truncate(len);\n    dst.shrink_to_fit();",
     "    let len = shape.capacity - state.tail.len();\n    drop(state);\n    let _sp = crate::ledger::start(13);\n    dst.truncate(len);\n    dst.shrink_to_fit();\n    _sp.stop(len);"),
]

OPEN_PATCHES = [
    ("src/open.rs",
     "        let (stats, root, bits) = self.open.construct_capped::<true,true>(\n            recs, records_injective(recs), n as u32, p, LIMIT, cap, build)?;\n        plan.capture(&mut self.open, n, stats.retained, root, bits, scratch, k)",
     "        let _sp = crate::ledger::start(4);\n        let (stats, root, bits) = self.open.construct_capped::<true,true>(\n            recs, records_injective(recs), n as u32, p, LIMIT, cap, build)?;\n        _sp.stop(n);\n        let _sp = crate::ledger::start(5);\n        let r = plan.capture(&mut self.open, n, stats.retained, root, bits, scratch, k);\n        _sp.stop(n);\n        r"),
]

CONSTRUCT_PATCHES = [
    # construct's parts: the walk buffer's zero-fill, the first pass, and the rest
    ("src/open.rs",
     "        out.resize(n as usize + INLINE, 0);\n        #[cfg(feature = \"ideal-construction\")]",
     "        let _sp = crate::ledger::start(14);\n        out.resize(n as usize + INLINE, 0);\n        _sp.stop(n as usize);\n        let _sp1 = crate::ledger::start(15);\n        #[cfg(feature = \"ideal-construction\")]"),
    ("src/open.rs",
     "        if over || f.m > cap.m || ns > cap.strips {\n            return None;\n        }\n        #[cfg(feature = \"trace\")]\n        crate::trace::mark(crate::trace::Kind::OpenPass1End, crate::trace::NONE);",
     "        _sp1.stop(n as usize);\n        if over || f.m > cap.m || ns > cap.strips {\n            return None;\n        }\n        #[cfg(feature = \"trace\")]\n        crate::trace::mark(crate::trace::Kind::OpenPass1End, crate::trace::NONE);"),
    ("src/open.rs",
     "        Some(self.finish::<INDUCE, QUEUE>(&f, ns, records, n, p, limit, queues, &heads))\n    }\n\n    /// Research only (`ideal-construction`",
     "        let _sp2 = crate::ledger::start(16);\n        let r = self.finish::<INDUCE, QUEUE>(&f, ns, records, n, p, limit, queues, &heads);\n        _sp2.stop(n as usize);\n        Some(r)\n    }\n\n    /// Research only (`ideal-construction`"),
]

THP_PATCHES = [
    ("src/demand_zero.rs",
     "    if p.is_null() {\n        return None;\n    }\n",
     "    if p.is_null() {\n        return None;\n    }\n    if std::env::var_os(\"LEDGER_THP\").is_some() {\n        // research arm H: advise the fresh destination's whole 2 MiB-aligned interior\n        extern \"C\" { fn madvise(a: *mut u8, n: usize, advice: i32) -> i32; }\n        let lo = (p as usize).next_multiple_of(2 << 20);\n        let hi = (p as usize + n) / (2 << 20) * (2 << 20);\n        if hi > lo {\n            // SAFETY: research only; advice on pages inside this allocation\n            unsafe { madvise(lo as *mut u8, hi - lo, 14) };\n        }\n    }\n"),
]


def patch(root, patches):
    for rel, old, new in patches:
        p = root / rel
        text = p.read_text()
        n = text.count(old)
        if n != 1:
            raise SystemExit(f"{rel}: expected 1 match, found {n}: {old[:60]!r}")
        p.write_text(text.replace(old, new, 1))


def main():
    cand, dest, arm = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), sys.argv[3]
    head = subprocess.check_output(["git", "-C", str(cand), "rev-parse", "HEAD"], text=True).strip()
    if head != CAND_PIN:
        raise SystemExit(f"candidate checkout at {head}, want {CAND_PIN}")
    if dest.exists():
        shutil.rmtree(dest)
    subprocess.run([sys.executable, "-B", str(cand / "research/composition-probes/bwt-interval-rle1-tilecrc-spell/i9/stage.py"), str(dest), arm], check=True)
    patch(dest, PATCHES)
    patch(dest, THP_PATCHES)
    if arm != "stock":
        patch(dest, OPEN_PATCHES)
        patch(dest, CONSTRUCT_PATCHES)
    shutil.copy(HERE / "driver.rs", dest / "examples/ledger.rs")
    print(f"staged {arm} at {dest}")


if __name__ == "__main__":
    main()
