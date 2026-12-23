#!/usr/bin/env python3
"""Stage and run Experiment 1: exact structural census + stage timing of stock OSF on Wikidata."""
from pathlib import Path
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
STAGE = ROOT / "target" / "regword-stage" / "census"

INPUTS = [
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "README.md",
    "src",
]

CENSUS_MOD = r"""
use std::sync::atomic::{AtomicU64, Ordering};

pub struct Stats {
    pub blocks: AtomicU64,
    pub put_calls: AtomicU64,
    pub put_empty_arg: AtomicU64,
    pub put_le3: AtomicU64,
    pub put_4_7: AtomicU64,
    pub put_8_15: AtomicU64,
    pub put_ge16: AtomicU64,
    pub flat_tape_bytes: AtomicU64,
    pub flat_tape_bytes_after_u32: AtomicU64,
    pub flat_tape_bytes_after_u64: AtomicU64,
    pub seal_bands: AtomicU64,
    pub seal_lit: AtomicU64,
    pub seal_2_3: AtomicU64,
    pub seal_4_7: AtomicU64,
    pub seal_8_16: AtomicU64,
    pub seal_long: AtomicU64,
    pub seal_inline_entries: AtomicU64,
    pub seal_inline_unique_2_7: AtomicU64,
    pub seal_inline_unique_8_16: AtomicU64,
    pub seal_max_inline_kb: AtomicU64,
    pub tour_steps: AtomicU64,
    pub tour_quanta: AtomicU64,
    pub tour_pure_lit_quanta: AtomicU64,
    pub tour_pure_word_quanta: AtomicU64,
    pub tour_step_lit: AtomicU64,
    pub tour_step_2_3: AtomicU64,
    pub tour_step_4_7: AtomicU64,
    pub tour_step_8_16: AtomicU64,
    pub tour_step_long: AtomicU64,
    pub stock_tape_bytes: AtomicU64,
    pub split_tape_bytes: AtomicU64,
    pub stock_evac_codes: AtomicU64,
    pub split_evac_bytes_est: AtomicU64,
    pub stock_pages: AtomicU64,
    pub split_pages: AtomicU64,
    pub lit_runs_total: AtomicU64,
    pub lit_runs_bytes: AtomicU64,
    pub lit_runs_ge8: AtomicU64,
    pub lit_runs_ge16: AtomicU64,
    pub t_pass1_ns: AtomicU64,
    pub t_induce_ns: AtomicU64,
    pub t_wire_ns: AtomicU64,
    pub t_phase1_ns: AtomicU64,
    pub t_phase2_ns: AtomicU64,
    pub t_evac_ns: AtomicU64,
}

impl Stats {
    const fn new() -> Self {
        Self {
            blocks: AtomicU64::new(0),
            put_calls: AtomicU64::new(0),
            put_empty_arg: AtomicU64::new(0),
            put_le3: AtomicU64::new(0),
            put_4_7: AtomicU64::new(0),
            put_8_15: AtomicU64::new(0),
            put_ge16: AtomicU64::new(0),
            flat_tape_bytes: AtomicU64::new(0),
            flat_tape_bytes_after_u32: AtomicU64::new(0),
            flat_tape_bytes_after_u64: AtomicU64::new(0),
            seal_bands: AtomicU64::new(0),
            seal_lit: AtomicU64::new(0),
            seal_2_3: AtomicU64::new(0),
            seal_4_7: AtomicU64::new(0),
            seal_8_16: AtomicU64::new(0),
            seal_long: AtomicU64::new(0),
            seal_inline_entries: AtomicU64::new(0),
            seal_inline_unique_2_7: AtomicU64::new(0),
            seal_inline_unique_8_16: AtomicU64::new(0),
            seal_max_inline_kb: AtomicU64::new(0),
            tour_steps: AtomicU64::new(0),
            tour_quanta: AtomicU64::new(0),
            tour_pure_lit_quanta: AtomicU64::new(0),
            tour_pure_word_quanta: AtomicU64::new(0),
            tour_step_lit: AtomicU64::new(0),
            tour_step_2_3: AtomicU64::new(0),
            tour_step_4_7: AtomicU64::new(0),
            tour_step_8_16: AtomicU64::new(0),
            tour_step_long: AtomicU64::new(0),
            stock_tape_bytes: AtomicU64::new(0),
            split_tape_bytes: AtomicU64::new(0),
            stock_evac_codes: AtomicU64::new(0),
            split_evac_bytes_est: AtomicU64::new(0),
            stock_pages: AtomicU64::new(0),
            split_pages: AtomicU64::new(0),
            lit_runs_total: AtomicU64::new(0),
            lit_runs_bytes: AtomicU64::new(0),
            lit_runs_ge8: AtomicU64::new(0),
            lit_runs_ge16: AtomicU64::new(0),
            t_pass1_ns: AtomicU64::new(0),
            t_induce_ns: AtomicU64::new(0),
            t_wire_ns: AtomicU64::new(0),
            t_phase1_ns: AtomicU64::new(0),
            t_phase2_ns: AtomicU64::new(0),
            t_evac_ns: AtomicU64::new(0),
        }
    }
}

pub static STATS: Stats = Stats::new();

pub fn add(a: &AtomicU64, v: u64) {
    a.fetch_add(v, Ordering::Relaxed);
}
pub fn max(a: &AtomicU64, v: u64) {
    a.fetch_max(v, Ordering::Relaxed);
}
"""

BIN_MAIN = r"""
use std::collections::HashSet;
use std::time::Instant;
use std::sync::atomic::Ordering;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = &args[1];
    let raw_path = &args[2];
    let data = std::fs::read(path).expect("read bz2");
    let expected = std::fs::read(raw_path).expect("read raw");

    let t0 = Instant::now();
    let mut got = Vec::with_capacity(expected.len());
    mibz2::pooled::decode_pooled_with(&data, 2, 1, |chunk| got.extend_from_slice(chunk))
        .expect("decode");
    let dt = t0.elapsed();
    assert_eq!(got.len(), expected.len(), "len mismatch");
    assert_eq!(got, expected, "byte mismatch");

    let s = &mibz2::probe_census::STATS;
    let g = |a: &std::sync::atomic::AtomicU64| a.load(Ordering::Relaxed);
    println!("=== EXPERIMENT 1 CENSUS (1W pooled OSF, byte-exact) ===");
    println!("wall_ms: {:.3}", dt.as_secs_f64() * 1e3);
    println!("open_blocks: {}", g(&s.blocks));
    println!("\n--- FlatSlice::put (Endpoint Reduction Word Algebra) ---");
    let pc = g(&s.put_calls);
    let pe = g(&s.put_empty_arg);
    let p3 = g(&s.put_le3);
    let p7 = g(&s.put_4_7);
    let p15 = g(&s.put_8_15);
    let p16 = g(&s.put_ge16);
    println!("put_calls:     {:>12}", pc);
    println!("  empty_arg:   {:>12} ({:.2}%)", pe, 100.0 * pe as f64 / pc.max(1) as f64);
    println!("  nonempty<=3: {:>12} ({:.2}%)", p3, 100.0 * p3 as f64 / pc.max(1) as f64);
    println!("  nonempty 4..7:{:>11} ({:.2}%)", p7, 100.0 * p7 as f64 / pc.max(1) as f64);
    println!("  nonempty 8..15:{:>10} ({:.2}%)", p15, 100.0 * p15 as f64 / pc.max(1) as f64);
    println!("  nonempty>=16:{:>12} ({:.2}%)", p16, 100.0 * p16 as f64 / pc.max(1) as f64);
    println!("  <=3 cum (incl empty): {:.2}%", 100.0 * (pe + p3) as f64 / pc.max(1) as f64);
    println!("  <=7 cum (incl empty): {:.2}%", 100.0 * (pe + p3 + p7) as f64 / pc.max(1) as f64);
    let fb = g(&s.flat_tape_bytes);
    let fu32 = g(&s.flat_tape_bytes_after_u32);
    let fu64 = g(&s.flat_tape_bytes_after_u64);
    println!("flat_tape_bytes_stock:     {:>12} B ({:.2} MB)", fb, fb as f64 / 1e6);
    println!("flat_tape_bytes_after_u32: {:>12} B ({:.2} MB, -{:.1}%)", fu32, fu32 as f64 / 1e6, 100.0 * (1.0 - fu32 as f64 / fb.max(1) as f64));
    println!("flat_tape_bytes_after_u64: {:>12} B ({:.2} MB, -{:.1}%)", fu64, fu64 as f64 / 1e6, 100.0 * (1.0 - fu64 as f64 / fb.max(1) as f64));

    println!("\n--- seal_compact (Dictionary) ---");
    let sb = g(&s.seal_bands);
    println!("seal_bands:      {:>12}", sb);
    println!("  lit (len=1):   {:>12} ({:.2}%)", g(&s.seal_lit), 100.0 * g(&s.seal_lit) as f64 / sb.max(1) as f64);
    println!("  len 2..3:      {:>12} ({:.2}%)", g(&s.seal_2_3), 100.0 * g(&s.seal_2_3) as f64 / sb.max(1) as f64);
    println!("  len 4..7:      {:>12} ({:.2}%)", g(&s.seal_4_7), 100.0 * g(&s.seal_4_7) as f64 / sb.max(1) as f64);
    println!("  len 8..16:     {:>12} ({:.2}%)", g(&s.seal_8_16), 100.0 * g(&s.seal_8_16) as f64 / sb.max(1) as f64);
    println!("  LONG (>16):    {:>12} ({:.2}%)", g(&s.seal_long), 100.0 * g(&s.seal_long) as f64 / sb.max(1) as f64);
    println!("inline16 total entries (incl 256 lit/blk): {}, avg/blk: {:.1} ({:.1} KiB/blk), max_blk_KiB: {}",
        g(&s.seal_inline_entries),
        g(&s.seal_inline_entries) as f64 / g(&s.blocks).max(1) as f64,
        g(&s.seal_inline_entries) as f64 * 16.0 / 1024.0 / g(&s.blocks).max(1) as f64,
        g(&s.seal_max_inline_kb));
    println!("unique len 2..7 entries:  {} (vs {} total = {:.1}% dedup)",
        g(&s.seal_inline_unique_2_7), g(&s.seal_2_3) + g(&s.seal_4_7),
        100.0 * (1.0 - g(&s.seal_inline_unique_2_7) as f64 / (g(&s.seal_2_3) + g(&s.seal_4_7)).max(1) as f64));
    println!("unique len 8..16 entries: {} (vs {} total = {:.1}% dedup)",
        g(&s.seal_inline_unique_8_16), g(&s.seal_8_16),
        100.0 * (1.0 - g(&s.seal_inline_unique_8_16) as f64 / g(&s.seal_8_16).max(1) as f64));

    println!("\n--- OSF Tour & SplitLiteralTape ---");
    let ts = g(&s.tour_steps);
    let tq = g(&s.tour_quanta);
    println!("tour_steps:           {:>12}", ts);
    println!("  step len=1 (lit):   {:>12} ({:.2}%)", g(&s.tour_step_lit), 100.0 * g(&s.tour_step_lit) as f64 / ts.max(1) as f64);
    println!("  step len 2..3:      {:>12} ({:.2}%)", g(&s.tour_step_2_3), 100.0 * g(&s.tour_step_2_3) as f64 / ts.max(1) as f64);
    println!("  step len 4..7:      {:>12} ({:.2}%)", g(&s.tour_step_4_7), 100.0 * g(&s.tour_step_4_7) as f64 / ts.max(1) as f64);
    println!("  step len 8..16:     {:>12} ({:.2}%)", g(&s.tour_step_8_16), 100.0 * g(&s.tour_step_8_16) as f64 / ts.max(1) as f64);
    println!("  step LONG (>16):    {:>12} ({:.2}%)", g(&s.tour_step_long), 100.0 * g(&s.tour_step_long) as f64 / ts.max(1) as f64);
    println!("tour_quanta (<=32):   {:>12}", tq);
    println!("  pure_lit (mask==0): {:>12} ({:.2}%)", g(&s.tour_pure_lit_quanta), 100.0 * g(&s.tour_pure_lit_quanta) as f64 / tq.max(1) as f64);
    println!("  pure_word (all>=256):{:>11} ({:.2}%)", g(&s.tour_pure_word_quanta), 100.0 * g(&s.tour_pure_word_quanta) as f64 / tq.max(1) as f64);
    println!("lit_runs: count={}, total_bytes={}, avg_len={:.2}, runs>=8={}, runs>=16={}",
        g(&s.lit_runs_total), g(&s.lit_runs_bytes),
        g(&s.lit_runs_bytes) as f64 / g(&s.lit_runs_total).max(1) as f64,
        g(&s.lit_runs_ge8), g(&s.lit_runs_ge16));
    let stb = g(&s.stock_tape_bytes);
    let spb = g(&s.split_tape_bytes);
    println!("stock_tape_bytes (pages*512): {:>12} B ({:.2} MB, {} pages)", stb, stb as f64 / 1e6, g(&s.stock_pages));
    println!("split_tape_bytes (exact):     {:>12} B ({:.2} MB, -{:.1}%)", spb, spb as f64 / 1e6, 100.0 * (1.0 - spb as f64 / stb.max(1) as f64));
    println!("stock_evac_codes:             {:>12} ({:.2}% of steps; u32 evac = {:.2} MB)",
        g(&s.stock_evac_codes), 100.0 * g(&s.stock_evac_codes) as f64 / ts.max(1) as f64,
        g(&s.stock_evac_codes) as f64 * 4.0 / 1e6);

    println!("\n--- Stage Timings (instrumented, ms) ---");
    println!("  pass1:  {:>8.2} ms", g(&s.t_pass1_ns) as f64 / 1e6);
    println!("  induce: {:>8.2} ms", g(&s.t_induce_ns) as f64 / 1e6);
    println!("  wire:   {:>8.2} ms", g(&s.t_wire_ns) as f64 / 1e6);
    println!("  phase1: {:>8.2} ms", g(&s.t_phase1_ns) as f64 / 1e6);
    println!("  phase2: {:>8.2} ms (incl evac {:>6.2} ms)", g(&s.t_phase2_ns) as f64 / 1e6, g(&s.t_evac_ns) as f64 / 1e6);
    let _ = HashSet::<u64>::new();
}
"""

def stage():
    if STAGE.exists():
        shutil.rmtree(STAGE)
    STAGE.mkdir(parents=True)
    for item in INPUTS:
        src = ROOT / item
        dst = STAGE / item
        if src.is_dir():
            shutil.copytree(src, dst)
        else:
            shutil.copy2(src, dst)

    # Trim Cargo.toml [[example]] / [[bench]] / [[test]] sections so only lib + our bin build
    cargo_toml = (STAGE / "Cargo.toml").read_text()
    cut = cargo_toml.find("\n[[bench]]")
    if cut == -1:
        cut = cargo_toml.find("\n[[example]]")
    if cut != -1:
        cargo_toml = cargo_toml[:cut]
    cargo_toml += '\n[[bin]]\nname = "census_run"\npath = "src/bin/census_run.rs"\n'
    (STAGE / "Cargo.toml").write_text(cargo_toml)

    (STAGE / "src" / "probe_census.rs").write_text(CENSUS_MOD)
    (STAGE / "src" / "bin").mkdir(exist_ok=True)
    (STAGE / "src" / "bin" / "census_run.rs").write_text(BIN_MAIN)

    lib_rs = (STAGE / "src" / "lib.rs").read_text()
    lib_rs = lib_rs.replace("pub mod bits;\n", "pub mod bits;\npub mod probe_census;\n", 1)
    (STAGE / "src" / "lib.rs").write_text(lib_rs)

    # Instrument out_scratch_flat.rs
    osf = (STAGE / "src" / "open" / "endpoint" / "out_scratch_flat.rs").read_text()
    old_put = """    fn put(&mut self, x: u32, y: u32) -> u32 {
        if x == 0 {
            return y;
        }
        if y == 0 {
            return x;
        }
        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        let len = m + n;"""
    new_put = """    fn put(&mut self, x: u32, y: u32) -> u32 {
        crate::probe_census::add(&crate::probe_census::STATS.put_calls, 1);
        if x == 0 || y == 0 {
            crate::probe_census::add(&crate::probe_census::STATS.put_empty_arg, 1);
            return if x == 0 { y } else { x };
        }
        let (a, m) = self.get(x);
        let (b, n) = self.get(y);
        let len = m + n;
        if len <= 3 {
            crate::probe_census::add(&crate::probe_census::STATS.put_le3, 1);
        } else if len <= 7 {
            crate::probe_census::add(&crate::probe_census::STATS.put_4_7, 1);
        } else if len <= 15 {
            crate::probe_census::add(&crate::probe_census::STATS.put_8_15, 1);
        } else {
            crate::probe_census::add(&crate::probe_census::STATS.put_ge16, 1);
        }
        crate::probe_census::add(&crate::probe_census::STATS.flat_tape_bytes, len as u64);
        if len > 3 {
            crate::probe_census::add(&crate::probe_census::STATS.flat_tape_bytes_after_u32, len as u64);
        }
        if len > 7 {
            crate::probe_census::add(&crate::probe_census::STATS.flat_tape_bytes_after_u64, len as u64);
        }"""
    assert old_put in osf, "old_put not found"
    osf = osf.replace(old_put, new_put, 1)

    split_pos = osf.index("fn induced_out_scratch_flat_with")
    osf_head, osf_tail = osf[:split_pos], osf[split_pos:]

    old_seal = """        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0; 256];"""
    new_seal = """        crate::probe_census::add(&crate::probe_census::STATS.blocks, 1);
        let mut uniq_2_7: std::collections::HashSet<u64> = std::collections::HashSet::new();
        let mut uniq_8_16: std::collections::HashSet<([u8; INLINE], u8)> = std::collections::HashSet::new();
        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);
        let mut cursors = [0; 256];"""
    assert old_seal in osf_tail, "old_seal not found"
    osf_tail = osf_tail.replace(old_seal, new_seal, 1)

    old_band = """                bands.push(Band::new(k + width, dst, code));"""
    new_band = """                crate::probe_census::add(&crate::probe_census::STATS.seal_bands, 1);
                let final_len = wlen + 1;
                if final_len == 1 {
                    crate::probe_census::add(&crate::probe_census::STATS.seal_lit, 1);
                } else if final_len <= 3 {
                    crate::probe_census::add(&crate::probe_census::STATS.seal_2_3, 1);
                    let arr = inline16[code as usize];
                    let mut b8 = [0u8; 8];
                    b8[..final_len].copy_from_slice(&arr[..final_len]);
                    b8[7] = final_len as u8;
                    uniq_2_7.insert(u64::from_le_bytes(b8));
                } else if final_len <= 7 {
                    crate::probe_census::add(&crate::probe_census::STATS.seal_4_7, 1);
                    let arr = inline16[code as usize];
                    let mut b8 = [0u8; 8];
                    b8[..final_len].copy_from_slice(&arr[..final_len]);
                    b8[7] = final_len as u8;
                    uniq_2_7.insert(u64::from_le_bytes(b8));
                } else if final_len <= INLINE {
                    crate::probe_census::add(&crate::probe_census::STATS.seal_8_16, 1);
                    let mut arr = inline16[code as usize];
                    for z in final_len..INLINE { arr[z] = 0; }
                    uniq_8_16.insert((arr, final_len as u8));
                } else {
                    crate::probe_census::add(&crate::probe_census::STATS.seal_long, 1);
                }
                bands.push(Band::new(k + width, dst, code));"""
    assert old_band in osf_tail, "old_band not found"
    osf_tail = osf_tail.replace(old_band, new_band, 1)

    old_ret = """        assert_eq!(id, 0);

        Some(cursors)"""
    new_ret = """        assert_eq!(id, 0);
        crate::probe_census::add(&crate::probe_census::STATS.seal_inline_entries, inline16.len() as u64);
        crate::probe_census::max(&crate::probe_census::STATS.seal_max_inline_kb, (inline16.len() * INLINE / 1024) as u64);
        crate::probe_census::add(&crate::probe_census::STATS.seal_inline_unique_2_7, uniq_2_7.len() as u64);
        crate::probe_census::add(&crate::probe_census::STATS.seal_inline_unique_8_16, uniq_8_16.len() as u64);

        Some(cursors)"""
    assert old_ret in osf_tail, "old_ret not found"
    osf_tail = osf_tail.replace(old_ret, new_ret, 1)
    (STAGE / "src" / "open" / "endpoint" / "out_scratch_flat.rs").write_text(osf_head + osf_tail)

    # Instrument out_tail_tour.rs
    ott = (STAGE / "src" / "open" / "out_tail_tour.rs").read_text()
    old_p1 = """        let phase1 = self.run_out_u16_v2("""
    new_p1 = """        let _t_p1 = std::time::Instant::now();
        let phase1 = self.run_out_u16_v2("""
    assert old_p1 in ott
    ott = ott.replace(old_p1, new_p1, 1)

    old_p1_end = """        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }"""
    new_p1_end = """        crate::probe_census::add(&crate::probe_census::STATS.t_phase1_ns, _t_p1.elapsed().as_nanos() as u64);
        for (a, e) in at.into_iter().zip(initial) {
            links[a] = e;
        }"""
    assert old_p1_end in ott
    ott = ott.replace(old_p1_end, new_p1_end, 1)

    old_p2 = """        let ok = self.spell_out_u16_v2::<FLAT_LONG>("""
    new_p2 = """        crate::probe_census::add(&crate::probe_census::STATS.stock_pages, num_pages as u64);
        crate::probe_census::add(&crate::probe_census::STATS.stock_tape_bytes, (num_pages * U16_PAGE_BYTES) as u64);
        // Walk segments to compute exact SplitLiteralTape & code-length stats (outside phase2 timer)
        {
            let mut cur = [0u16; PAGE_CODES];
            let mut split_bytes = 0u64;
            for &seg in &path {
                let mut p = seg_head[seg];
                let mut lit_run = 0u64;
                while p != NONE_PAGE {
                    let cnt = if p == seg_tail[seg] { usize::from(seg_tail_len[seg]) } else { PAGE_CODES };
                    let base = page_start(n, p, U16_PAGE_BYTES);
                    read_u16_slice_le(&out[base..base + cnt * 2], &mut cur[..cnt]);
                    for q in cur[..cnt].chunks(QUANTUM) {
                        crate::probe_census::add(&crate::probe_census::STATS.tour_quanta, 1);
                        let mut wc = 0u64;
                        for &c in q {
                            crate::probe_census::add(&crate::probe_census::STATS.tour_steps, 1);
                            let len = widths[c as usize];
                            if c < 256 {
                                crate::probe_census::add(&crate::probe_census::STATS.tour_step_lit, 1);
                                lit_run += 1;
                            } else {
                                wc += 1;
                                if lit_run > 0 {
                                    crate::probe_census::add(&crate::probe_census::STATS.lit_runs_total, 1);
                                    crate::probe_census::add(&crate::probe_census::STATS.lit_runs_bytes, lit_run);
                                    if lit_run >= 8 { crate::probe_census::add(&crate::probe_census::STATS.lit_runs_ge8, 1); }
                                    if lit_run >= 16 { crate::probe_census::add(&crate::probe_census::STATS.lit_runs_ge16, 1); }
                                    lit_run = 0;
                                }
                                if len == LONG {
                                    crate::probe_census::add(&crate::probe_census::STATS.tour_step_long, 1);
                                } else if len <= 3 {
                                    crate::probe_census::add(&crate::probe_census::STATS.tour_step_2_3, 1);
                                } else if len <= 7 {
                                    crate::probe_census::add(&crate::probe_census::STATS.tour_step_4_7, 1);
                                } else {
                                    crate::probe_census::add(&crate::probe_census::STATS.tour_step_8_16, 1);
                                }
                            }
                        }
                        if q.len() == QUANTUM && wc == 0 {
                            crate::probe_census::add(&crate::probe_census::STATS.tour_pure_lit_quanta, 1);
                            split_bytes += 1 + 32;
                        } else if q.len() == QUANTUM && wc == QUANTUM as u64 {
                            crate::probe_census::add(&crate::probe_census::STATS.tour_pure_word_quanta, 1);
                            split_bytes += 1 + 64;
                        } else {
                            split_bytes += 1 + 4 + (q.len() as u64 - wc) + 2 * wc;
                        }
                    }
                    p = self.next_page[usize::from(p)];
                }
                if lit_run > 0 {
                    crate::probe_census::add(&crate::probe_census::STATS.lit_runs_total, 1);
                    crate::probe_census::add(&crate::probe_census::STATS.lit_runs_bytes, lit_run);
                    if lit_run >= 8 { crate::probe_census::add(&crate::probe_census::STATS.lit_runs_ge8, 1); }
                    if lit_run >= 16 { crate::probe_census::add(&crate::probe_census::STATS.lit_runs_ge16, 1); }
                }
            }
            crate::probe_census::add(&crate::probe_census::STATS.split_tape_bytes, split_bytes);
        }
        let _t_p2 = std::time::Instant::now();
        let ok = self.spell_out_u16_v2::<FLAT_LONG>("""
    assert old_p2 in ott
    ott = ott.replace(old_p2, new_p2, 1)

    old_p2_end = """        if !ok {
            return false;
        }"""
    new_p2_end = """        crate::probe_census::add(&crate::probe_census::STATS.t_phase2_ns, _t_p2.elapsed().as_nanos() as u64);
        if !ok {
            return false;
        }"""
    assert old_p2_end in ott
    ott = ott.replace(old_p2_end, new_p2_end, 1)

    old_evac = """        let mut pos = 0usize;"""
    new_evac = """        let _t_ev = std::time::Instant::now();
        let mut pos = 0usize;"""
    assert old_evac in ott
    ott = ott.replace(old_evac, new_evac, 1)

    old_evac_end = """        pos
    }"""
    new_evac_end = """        crate::probe_census::add(&crate::probe_census::STATS.stock_evac_codes, pos as u64);
        crate::probe_census::add(&crate::probe_census::STATS.t_evac_ns, _t_ev.elapsed().as_nanos() as u64);
        pos
    }"""
    assert old_evac_end in ott
    ott = ott.replace(old_evac_end, new_evac_end, 1)
    (STAGE / "src" / "open" / "out_tail_tour.rs").write_text(ott)

    # Instrument open.rs pass1 / induce / wire timers
    open_rs = (STAGE / "src" / "open.rs").read_text()
    old_o1 = """        out.resize(n as usize + INLINE, 0);"""
    new_o1 = """        let _t_o1 = std::time::Instant::now();
        out.resize(n as usize + INLINE, 0);"""
    assert old_o1 in open_rs
    open_rs = open_rs.replace(old_o1, new_o1, 1)

    old_o1_end = """        if over || f.m > cap.m || ns > cap.strips {
            return None;
        }"""
    new_o1_end = """        crate::probe_census::add(&crate::probe_census::STATS.t_pass1_ns, _t_o1.elapsed().as_nanos() as u64);
        if over || f.m > cap.m || ns > cap.strips {
            return None;
        }"""
    assert old_o1_end in open_rs
    open_rs = open_rs.replace(old_o1_end, new_o1_end, 1)

    old_ind = """        let mut cursors = if INDUCE {"""
    new_ind = """        let _t_ind = std::time::Instant::now();
        let mut cursors = if INDUCE {"""
    assert old_ind in open_rs
    open_rs = open_rs.replace(old_ind, new_ind, 1)

    old_ind_end = """        stats.bands = self.bands.len();"""
    new_ind_end = """        crate::probe_census::add(&crate::probe_census::STATS.t_induce_ns, _t_ind.elapsed().as_nanos() as u64);
        stats.bands = self.bands.len();"""
    assert old_ind_end in open_rs
    open_rs = open_rs.replace(old_ind_end, new_ind_end, 1)

    old_wire = """        } else if QUEUE {
            wire_fwd_edges::<CHUNK, STRIDE>("""
    new_wire = """        } else if QUEUE {
            let _t_w = std::time::Instant::now();
            wire_fwd_edges::<CHUNK, STRIDE>("""
    assert old_wire in open_rs
    open_rs = open_rs.replace(old_wire, new_wire, 1)

    old_wire_end = """                &mut self.extra,
            );
        } else {"""
    new_wire_end = """                &mut self.extra,
            );
            crate::probe_census::add(&crate::probe_census::STATS.t_wire_ns, _t_w.elapsed().as_nanos() as u64);
        } else {"""
    assert old_wire_end in open_rs
    open_rs = open_rs.replace(old_wire_end, new_wire_end, 1)
    (STAGE / "src" / "open.rs").write_text(open_rs)

    print("Staged census into", STAGE)

if __name__ == "__main__":
    stage()
