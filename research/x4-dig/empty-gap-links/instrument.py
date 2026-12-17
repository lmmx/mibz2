"""instrument.py DIR: add thread-CPU stage timers (research only, `mibz2::dig`) to a staged
v0.5.33 tree. Every patch wraps an existing call; no decoder logic changes."""
import sys
from pathlib import Path
d = Path(sys.argv[1])
MOD = r'''
#[doc(hidden)]
pub mod dig {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    pub const NAMES: [&str; 12] = ["item", "front", "pass1", "fixup", "induce", "wire",
        "edited", "chase", "emit", "try_program", "plan_other", "spare"];
    pub static CPU: [AtomicU64; 12] = [const { AtomicU64::new(0) }; 12];
    #[repr(C)] struct Ts { s: i64, ns: i64 }
    extern "C" { fn clock_gettime(c: i32, t: *mut Ts) -> i32; }
    #[inline(always)] pub fn now() -> u64 { let mut t = Ts { s: 0, ns: 0 }; unsafe { clock_gettime(3, &mut t) }; t.s as u64 * 1_000_000_000 + t.ns as u64 }
    pub struct Span(usize, u64);
    #[inline(always)] pub fn start(i: usize) -> Span { Span(i, now()) }
    impl Span { #[inline(always)] pub fn stop(self) { CPU[self.0].fetch_add(now() - self.1, Relaxed); } }
    pub fn take() -> Vec<(&'static str, f64)> { NAMES.iter().enumerate().map(|(i, n)| (*n, CPU[i].swap(0, Relaxed) as f64 / 1e6)).collect() }
}
'''
def sub(path, old, new, count=1):
    p = d / path; s = p.read_text()
    assert s.count(old) == count, (path, old[:60], s.count(old))
    p.write_text(s.replace(old, new))
p = d / "src/lib.rs"; p.write_text(p.read_text() + MOD)
sub("src/placed/contiguous.rs", "let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(\n            &mut br,\n            level,\n            mem::take(&mut self.syms),\n            &mut self.scan,\n        )\n        .ok()?",
    "let __t = crate::dig::start(0);\n        let __r = block::read_item_compact_with_scratch(\n            &mut br,\n            level,\n            mem::take(&mut self.syms),\n            &mut self.scan,\n        );\n        __t.stop();\n        let (CompactItem::Block(b), _) = __r\n        .ok()?")
sub("src/placed/contiguous.rs", "let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n            if ptr",
    "let __t = crate::dig::start(1);\n            let __r = runs::front_compact(&b, &mut s.runs, k);\n            __t.stop();\n            let n = __r.ok()?;\n            if ptr")
sub("src/placed/contiguous.rs", "if let Some(len) =\n                    s.inverse\n                        .try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k)\n                {",
    "let __t = crate::dig::start(9);\n                let __r = s.inverse\n                        .try_program(&s.runs, n, ptr, &mut s.rle, &mut buf.pre, program, k);\n                __t.stop();\n                if let Some(len) = __r\n                {")
sub("src/placed/contiguous.rs", "return prog.finish(&self.pre, dst, k);",
    "let __t = crate::dig::start(8); let __r = prog.finish(&self.pre, dst, k); __t.stop(); return __r;")
# open.rs
sub("src/open.rs", "let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {\n            self.construct_first_slot8(records, p, cap, &mut out[..], avx2)",
    "let __t = crate::dig::start(2);\n        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {\n            self.construct_first_slot8(records, p, cap, &mut out[..], avx2)")
sub("src/open.rs", "        if over || f.m > cap.m || ns > cap.strips {\n            return None;\n        }\n        #[cfg(feature = \"trace\")]",
    "        __t.stop();\n        if over || f.m > cap.m || ns > cap.strips {\n            return None;\n        }\n        #[cfg(feature = \"trace\")]")
sub("src/open.rs", "        self.tiles.clear();\n        if !use_redesign {", "        let __t = crate::dig::start(3);\n        self.tiles.clear();\n        if !use_redesign {")
sub("src/open.rs", "        let mut cursors = if INDUCE {\n            #[cfg(feature = \"a6b-endpoint-redesign\")]",
    "        __t.stop();\n        let __t = crate::dig::start(4);\n        let mut cursors = if INDUCE {\n            #[cfg(feature = \"a6b-endpoint-redesign\")]")
sub("src/open.rs", "        stats.bands = self.bands.len();\n        // the image order", "        __t.stop();\n        let __t = crate::dig::start(5);\n        stats.bands = self.bands.len();\n        // the image order")
sub("src/open.rs", "        (stats, mark, bits)\n    }\n\n    #[cfg(test)]\n    pub fn run<", "        __t.stop();\n        (stats, mark, bits)\n    }\n\n    #[cfg(test)]\n    pub fn run<")
sub("src/open/out_tail_tour/program.rs", "let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {",
    "let __t = crate::dig::start(6);\n        let __r = interval_rle::edited_length(o, n, m, root, bits);\n        __t.stop();\n        let Some(end) = __r else {")
sub("src/open/out_tail_tour/program.rs", "        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;",
    "        let __t = crate::dig::start(7);\n        let __r = self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch);\n        __t.stop();\n        __r?;")
sub("src/open/out_tail_tour/program.rs", "#![forbid(unsafe_code)]\n", "")
sub("src/open/out_tail_tour/program.rs", "fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {", "fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {")
# driver: print dig after each round
sub("examples/x4dig.rs", "        drop(out);\n", "        drop(out);\n        if std::env::var(\"DIG\").is_ok() { let v = mibz2::dig::take(); eprintln!(\"DIG {}\", v.iter().map(|(n, x)| format!(\"{n}={x:.1}\")).collect::<Vec<_>>().join(\" \")); }\n")
print("instrumented", d)
