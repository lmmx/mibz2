"""Measure exact per-stage CPU breakdown of unmodified 0.5.33 Qbase (`BASE`) on our VM
(Wikidata x4, W=4 and W=1, fresh + prefaulted) to guide Angle 1 v2 & Angle 4."""
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DEST = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/tmp/ten-gbs-profile")

PROF_MOD = r'''
#[doc(hidden)]
pub mod prof {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    pub const N: usize = 12;
    pub const NAMES: [&str; N] = [
        "candidates", "huff", "front_mtf", "pass1_outq",
        "ind_nodes", "ind_elim", "ind_seal", "wire_fwd",
        "chase", "interval_rle", "emit_crc", "other_rle",
    ];
    pub static NS: [AtomicU64; N] = [const { AtomicU64::new(0) }; N];
    pub static BLOCKS_OPEN: AtomicU64 = AtomicU64::new(0);
    pub static BLOCKS_OTHER: AtomicU64 = AtomicU64::new(0);
    pub static SUM_M: AtomicU64 = AtomicU64::new(0);
    pub static SUM_NS: AtomicU64 = AtomicU64::new(0);
    pub static SUM_BANDS: AtomicU64 = AtomicU64::new(0);
    pub static SUM_STEPS: AtomicU64 = AtomicU64::new(0);
    pub static SUM_RECS: AtomicU64 = AtomicU64::new(0);
    pub static SUM_SYMS: AtomicU64 = AtomicU64::new(0);
    pub static SUM_WORDS: AtomicU64 = AtomicU64::new(0);

    #[repr(C)]
    struct Ts { s: i64, ns: i64 }
    extern "C" { fn clock_gettime(c: i32, t: *mut Ts) -> i32; }
    #[inline(always)]
    pub fn now() -> u64 {
        let mut t = Ts { s: 0, ns: 0 };
        unsafe { clock_gettime(3, &mut t) };
        t.s as u64 * 1_000_000_000 + t.ns as u64
    }
    #[inline(always)]
    pub fn add(i: usize, t0: u64) {
        NS[i].fetch_add(now().saturating_sub(t0), Relaxed);
    }
    pub fn reset() {
        for x in &NS { x.store(0, Relaxed); }
        BLOCKS_OPEN.store(0, Relaxed);
        BLOCKS_OTHER.store(0, Relaxed);
        SUM_M.store(0, Relaxed);
        SUM_NS.store(0, Relaxed);
        SUM_BANDS.store(0, Relaxed);
        SUM_STEPS.store(0, Relaxed);
        SUM_RECS.store(0, Relaxed);
        SUM_SYMS.store(0, Relaxed);
        SUM_WORDS.store(0, Relaxed);
    }
    pub fn attempt(data: &[u8], w: usize) -> Option<(Vec<u8>, usize)> {
        crate::placed::contiguous::budget::attempt_budget(data, w, crate::placed::contiguous::MAX_OUTPUT)
    }
    pub fn attempt_into(data: &[u8], dst: &mut [u8], w: usize) -> Option<usize> {
        crate::placed::contiguous::try_decode_into(data, dst, w)
    }
}
'''

DRIVER = r'''use mibz2::prof;
use std::sync::atomic::Ordering::Relaxed;

fn run_one(label: &str, data: &[u8], pf: Option<&mut [u8]>, w: usize) {
    prof::reset();
    let t0 = std::time::Instant::now();
    if let Some(buf) = pf {
        let n = prof::attempt_into(data, buf, w).unwrap();
        std::hint::black_box(n);
    } else {
        let (out, _) = prof::attempt(data, w).unwrap();
        std::hint::black_box(out.len());
    }
    let wall = t0.elapsed().as_secs_f64() * 1e3;
    let total: f64 = (0..prof::N).map(|i| prof::NS[i].load(Relaxed) as f64 / 1e6).sum();
    println!("\n=== {label} (W={w}, wall={wall:.1} ms, sum_stages={total:.1} ms) ===");
    println!("blocks: open={} other={} | recs={} syms={} m={} ns={} bands={} steps={} words={}",
        prof::BLOCKS_OPEN.load(Relaxed), prof::BLOCKS_OTHER.load(Relaxed),
        prof::SUM_RECS.load(Relaxed), prof::SUM_SYMS.load(Relaxed),
        prof::SUM_M.load(Relaxed), prof::SUM_NS.load(Relaxed),
        prof::SUM_BANDS.load(Relaxed), prof::SUM_STEPS.load(Relaxed),
        prof::SUM_WORDS.load(Relaxed));
    for i in 0..prof::N {
        let ms = prof::NS[i].load(Relaxed) as f64 / 1e6;
        println!("  {:<14} {:>7.1} ms  ({:>5.1}%)", prof::NAMES[i], ms, ms / total * 100.0);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let one = std::fs::read(&args[1]).unwrap();
    let rep: usize = args[2].parse().unwrap();
    let data: Vec<u8> = (0..rep).flat_map(|_| one.iter().copied()).collect();
    // warm
    let (out, _) = prof::attempt(&data, 4).unwrap();
    let mut pf = vec![0u8; out.len()];
    drop(out);
    run_one("FRESH W=4", &data, None, 4);
    run_one("PREFAULT W=4", &data, Some(&mut pf), 4);
    run_one("FRESH W=1", &data, None, 1);
    run_one("PREFAULT W=1", &data, Some(&mut pf), 1);
}
'''

def patch(path: Path, old: str, new: str):
    txt = path.read_text()
    if txt.count(old) != 1:
        raise RuntimeError(f"{path}: expected 1 match, got {txt.count(old)} for {old[:100]}")
    path.write_text(txt.replace(old, new, 1))

def main():
    if DEST.exists():
        shutil.rmtree(DEST)
    DEST.mkdir(parents=True)
    for item in ["Cargo.toml", "Cargo.lock", "src", "examples", "tests", "benches", "rust-toolchain.toml"]:
        s, d = ROOT / item, DEST / item
        if s.is_dir(): shutil.copytree(s, d)
        elif s.exists(): shutil.copy2(s, d)
    (DEST / "examples" / "base_prof.rs").write_text(DRIVER)
    patch(DEST / "src/lib.rs", "pub mod placed;\n", "pub mod placed;\n" + PROF_MOD)

    # candidates
    patch(DEST / "src/placed/contiguous.rs",
        "    let scan = |i: usize| {",
        "    let scan = |i: usize| {\n        let t_c = crate::prof::now();")
    patch(DEST / "src/placed/contiguous.rs",
        "        Some(v)\n    };",
        "        crate::prof::add(0, t_c);\n        Some(v)\n    };")

    # huff + front_mtf
    patch(DEST / "src/placed/contiguous.rs",
        "        let mut br = Bits::at(item_window(data, bit), bit);\n        let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(",
        "        let t_h = crate::prof::now();\n        let mut br = Bits::at(item_window(data, bit), bit);\n        let (CompactItem::Block(b), _) = block::read_item_compact_with_scratch(")
    patch(DEST / "src/placed/contiguous.rs",
        "        if br.overran() {\n            return None;\n        }",
        "        crate::prof::add(1, t_h);\n        crate::prof::SUM_SYMS.fetch_add(b.syms.bytes.len() as u64, std::sync::atomic::Ordering::Relaxed);\n        if br.overran() {\n            return None;\n        }")
    patch(DEST / "src/placed/contiguous.rs",
        "            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;",
        "            let t_m = crate::prof::now();\n            let n = runs::front_compact(&b, &mut s.runs, k).ok()?;\n            crate::prof::add(2, t_m);\n            crate::prof::SUM_RECS.fetch_add(s.runs.records().len() as u64, std::sync::atomic::Ordering::Relaxed);")
    patch(DEST / "src/placed/contiguous.rs",
        "                    self.syms = b.syms;\n                    return Some(Plan {",
        "                    crate::prof::BLOCKS_OPEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);\n                    self.syms = b.syms;\n                    return Some(Plan {")
    patch(DEST / "src/placed/contiguous.rs",
        "        self.syms = b.syms;\n        Some(Plan {",
        "        crate::prof::BLOCKS_OTHER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);\n        self.syms = b.syms;\n        Some(Plan {")

    # Open pass1, wire_fwd
    patch(DEST / "src/open.rs",
        "        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {",
        "        let t_p1 = crate::prof::now();\n        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {")
    patch(DEST / "src/open.rs",
        "        if over || f.m > cap.m || ns > cap.strips {",
        "        crate::prof::add(3, t_p1);\n        if over || f.m > cap.m || ns > cap.strips {")
    patch(DEST / "src/open.rs",
        "        } else if QUEUE {\n            wire_fwd_edges::<CHUNK, STRIDE>(",
        "        } else if QUEUE {\n            let t_w = crate::prof::now();\n            wire_fwd_edges::<CHUNK, STRIDE>(")
    patch(DEST / "src/open.rs",
        "                &mut self.rle_meta,\n            );",
        "                &mut self.rle_meta,\n            );\n            crate::prof::add(7, t_w);\n            crate::prof::SUM_M.fetch_add(m as u64, std::sync::atomic::Ordering::Relaxed);\n            crate::prof::SUM_NS.fetch_add(ns as u64, std::sync::atomic::Ordering::Relaxed);\n            crate::prof::SUM_BANDS.fetch_add(self.bands.len() as u64, std::sync::atomic::Ordering::Relaxed);\n            crate::prof::SUM_STEPS.fetch_add(stats.steps as u64, std::sync::atomic::Ordering::Relaxed);\n            crate::prof::SUM_WORDS.fetch_add(self.lens.len() as u64, std::sync::atomic::Ordering::Relaxed);")

    # induced_out_scratch_flat split: nodes / elim / seal
    osf = DEST / "src/open/endpoint/out_scratch_flat.rs"
    patch(osf,
        "        let mut e = FlatSliceElim::<L> {",
        "        let t_n = crate::prof::now();\n        let mut e = FlatSliceElim::<L> {")
    patch(osf,
        "        let (mut remaining, mut steps) = (n, 0);\n        let spirals = widest > CERTIFIED_WIDTH;\n        stats.spirals = spirals;\n        if spirals {\n            e.eliminate::<true>(&mut remaining, &mut steps);",
        "        crate::prof::add(4, t_n);\n        let t_e = crate::prof::now();\n        let (mut remaining, mut steps) = (n, 0);\n        let spirals = widest > CERTIFIED_WIDTH;\n        stats.spirals = spirals;\n        if spirals {\n            e.eliminate::<true>(&mut remaining, &mut steps);")
    patch(osf,
        "        e.assign_bottom(stats.retained as u32);\n        let live_nodes_words = L::STRIDE * e.nodes as usize;\n        let tape = e.tape;",
        "        crate::prof::add(5, t_e);\n        let t_s = crate::prof::now();\n        e.assign_bottom(stats.retained as u32);\n        let live_nodes_words = L::STRIDE * e.nodes as usize;\n        let tape = e.tape;")
    patch(osf,
        "        assert_eq!(id, 0);\n        if collect_meta {",
        "        crate::prof::add(6, t_s);\n        assert_eq!(id, 0);\n        if collect_meta {")

    # chase + interval_rle + emit_crc
    prog = DEST / "src/open/out_tail_tour/program.rs"
    patch(prog,
        "        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {",
        "        let t_ir = crate::prof::now();\n        let Some(end) = interval_rle::edited_length(o, n, m, root, bits) else {")
    patch(prog,
        "        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {",
        "        crate::prof::add(9, t_ir);\n        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {")
    patch(prog,
        "        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;",
        "        let t_ch = crate::prof::now();\n        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;\n        crate::prof::add(8, t_ch);")
    patch(prog,
        "        self.emit(scratch, dst, kernels)",
        "        let t_em = crate::prof::now();\n        let r = self.emit(scratch, dst, kernels);\n        crate::prof::add(10, t_em);\n        r")

    print(f"Staged profiler at {DEST}")

if __name__ == "__main__":
    main()
