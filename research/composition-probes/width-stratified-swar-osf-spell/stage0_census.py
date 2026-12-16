"""Stage 0: Structural census & stage-level timing attribution of unmodified Stock OSF.

Builds an isolated instrumented copy of `src/` in `target/ws-osf-spell/stage0/` (never edits
repository `src/`) and collects:
1. Exact per-stage timings across 233 Open blocks on pinned `wikidata.bz2` (5 passes, median).
2. Exact structural census of word widths, tour visits, 2/4/8-code collective eligibility,
   page-OR purity certificates, `slot8` raw vs 4 KiB `u64`-dedup footprint, and evacuation
   fraction under static vs dynamic free-page watermark `safe_top`.
"""

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = ROOT / "target" / "ws-osf-spell" / "stage0"

FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-A",
    "dead_code",
    "--cfg",
    'feature="out-scratch-flat"',
    "--cfg",
    'feature="pooled-division"',
]

DRIVER_RS = r"""
#![forbid(unsafe_code)]
use mibz2::{
    bwt::OpenCells,
    decode_block,
    stream::{Event, Scanner, SliceSource},
    Kernels, Scratch,
};
use std::{fs, time::Instant};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bz2_path = &args[1];
    let passes: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(5);
    let data = fs::read(bz2_path).expect("read wikidata.bz2");
    let k = Kernels::detect();

    // First pass: collect structural census + verify bytes & fold
    mibz2::ws_stage0_reset(true);
    let mut scratch = Scratch::<OpenCells>::default();
    let mut out = Vec::new();
    let mut syms = Vec::new();
    let mut total_bytes = 0usize;
    let mut total_blocks = 0usize;
    let mut fold = 0u64;
    let mut sc = Scanner::new(SliceSource(&data));
    while let Event::Block { symbols, .. } = sc.next(syms).expect("scan") {
        out.clear();
        decode_block(&symbols, k, &mut scratch, &mut out).expect("decode");
        total_blocks += 1;
        total_bytes += out.len();
        let mut w = out.chunks_exact(8);
        for c in &mut w {
            fold = fold.wrapping_add(u64::from_le_bytes(c.try_into().unwrap()));
        }
        for &b in w.remainder() {
            fold = fold.wrapping_add(u64::from(b));
        }
        syms = symbols.syms;
    }
    println!("VERIFY blocks={} bytes={} fold={}", total_blocks, total_bytes, fold);
    mibz2::ws_stage0_print_census();

    // Timed stage-attribution passes (census disabled so no extra work in hot path)
    let mut per_pass = Vec::new();
    for pass in 0..passes {
        mibz2::ws_stage0_reset(false);
        let t0 = Instant::now();
        let mut sc = Scanner::new(SliceSource(&data));
        let mut s = Scratch::<OpenCells>::default();
        let mut buf = Vec::new();
        let mut syms = Vec::new();
        while let Event::Block { symbols, .. } = sc.next(syms).expect("scan") {
            buf.clear();
            decode_block(&symbols, k, &mut s, &mut buf).expect("decode");
            syms = symbols.syms;
        }
        let wall_ns = t0.elapsed().as_nanos() as u64;
        let timers = mibz2::ws_stage0_timers();
        if pass > 0 {
            per_pass.push((wall_ns, timers));
        }
    }
    mibz2::ws_stage0_print_timers(&per_pass);
}
"""

STAGE0_MOD = r"""
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub static WS_DO_CENSUS: AtomicBool = AtomicBool::new(false);
// Timers:
// 0: out_resize, 1: pass1_slot8, 2: induce_elim, 3: seal, 4: wire,
// 5: tour_phase1, 6: spell_pre_evac, 7: evac_copy, 8: spell_post_evac, 9: runs_front, 10: rle1_crc
pub static WS_TIMERS: [AtomicU64; 11] = [const { AtomicU64::new(0) }; 11];

// Census counters:
pub static WS_CENSUS: [AtomicU64; 48] = [const { AtomicU64::new(0) }; 48];
// 0: tour_blocks
// 1: total_steps (m)
// 2: total_n
// 3: steps_len1 (lit)
// 4: steps_len2_7
// 5: steps_len8
// 6: steps_len9_15
// 7: steps_len16
// 8: steps_long (>=17)
// 9: total_codes (sum lens.len())
// 10: max_codes
// 11: codes_len2_7_raw
// 12: max_codes_len2_7_raw
// 13: codes_len2_7_dedup4k
// 14: max_codes_len2_7_dedup4k
// 15: codes_len8_15
// 16: codes_len16
// 17: codes_long
// 18: total_pages
// 19: pages_pure_lit
// 20: pages_pure_slot8 (all <= 7)
// 21: pages_pure_slot16 (no LONG)
// 22: total_pairs
// 23: pairs_both_lit
// 24: pairs_both_slot8 (<=7)
// 25: total_quads
// 26: quads_all_lit
// 27: quads_all_slot8 (<=7)
// 28: quads_slot8_sum_le16
// 29: total_octets
// 30: octets_all_lit
// 31: evac_codes_static (stock safe_top)
// 32: evac_codes_dyn_water (dynamic max_live_page watermark)
// 33: evac_codes_dyn_slot8 (dynamic watermark + cnt*7 bound on pure-slot8 pages)
// 34: total_bytes_len1
// 35: total_bytes_len2_7
// 36: total_bytes_len8_15
// 37: total_bytes_len16
// 38: total_bytes_long
// 39: evac_blocks_static
// 40: evac_blocks_dyn_water
// 41: max_pages_in_block
// 42: sum_flat_tape_bytes

pub fn ws_add_timer(idx: usize, ns: u64) {
    WS_TIMERS[idx].fetch_add(ns, Ordering::Relaxed);
}
pub fn ws_add_c(idx: usize, v: u64) {
    WS_CENSUS[idx].fetch_add(v, Ordering::Relaxed);
}
pub fn ws_max_c(idx: usize, v: u64) {
    WS_CENSUS[idx].fetch_max(v, Ordering::Relaxed);
}

pub fn ws_stage0_reset(do_census: bool) {
    WS_DO_CENSUS.store(do_census, Ordering::Relaxed);
    for t in &WS_TIMERS {
        t.store(0, Ordering::Relaxed);
    }
    if do_census {
        for c in &WS_CENSUS {
            c.store(0, Ordering::Relaxed);
        }
    }
}

pub fn ws_stage0_timers() -> [u64; 11] {
    std::array::from_fn(|i| WS_TIMERS[i].load(Ordering::Relaxed))
}

pub fn ws_stage0_print_census() {
    let g = |i: usize| WS_CENSUS[i].load(Ordering::Relaxed);
    let steps = g(1).max(1) as f64;
    let blks = g(0).max(1) as f64;
    let pages = g(18).max(1) as f64;
    let pairs = g(22).max(1) as f64;
    let quads = g(25).max(1) as f64;
    let octs = g(29).max(1) as f64;
    let tot_b = (g(34) + g(35) + g(36) + g(37) + g(38)).max(1) as f64;
    println!("=== STAGE 0 STRUCTURAL CENSUS ({} Open OSF tour blocks) ===", g(0));
    println!("total_steps (m) = {} (avg {:.1}/blk), total_n = {} (avg {:.1} B/step)", g(1), steps / blks, g(2), g(2) as f64 / steps);
    println!("VISIT WIDTH DISTRIBUTION:");
    println!("  len == 1 (lit)  : {:10} ({:5.2}% visits, {:5.2}% bytes)", g(3), 100.0 * g(3) as f64 / steps, 100.0 * g(34) as f64 / tot_b);
    println!("  len 2..=7       : {:10} ({:5.2}% visits, {:5.2}% bytes)", g(4), 100.0 * g(4) as f64 / steps, 100.0 * g(35) as f64 / tot_b);
    println!("  len == 8        : {:10} ({:5.2}% visits)", g(5), 100.0 * g(5) as f64 / steps);
    println!("  len 8..=15      : {:10} ({:5.2}% visits, {:5.2}% bytes)", g(5) + g(6), 100.0 * (g(5) + g(6)) as f64 / steps, 100.0 * g(36) as f64 / tot_b);
    println!("  len == 16       : {:10} ({:5.2}% visits, {:5.2}% bytes)", g(7), 100.0 * g(7) as f64 / steps, 100.0 * g(37) as f64 / tot_b);
    println!("  len >= 17 (LONG): {:10} ({:5.2}% visits, {:5.2}% bytes)", g(8), 100.0 * g(8) as f64 / steps, 100.0 * g(38) as f64 / tot_b);
    println!("  CUMULATIVE <= 7 : {:10} ({:5.2}% visits)", g(3) + g(4), 100.0 * (g(3) + g(4)) as f64 / steps);
    println!("DICTIONARY CODE COUNTS (per block avg / max):");
    println!("  total codes     : avg {:6.1}, max {:5} (inline16 avg {:.1} KiB, max {:.1} KiB)", g(9) as f64 / blks, g(10), (g(9) as f64 / blks) * 16.0 / 1024.0, g(10) as f64 * 16.0 / 1024.0);
    println!("  slot8 (2..=7) raw    : avg {:6.1}, max {:5} (with 256 lit: avg {:.1} KiB, max {:.1} KiB)", g(11) as f64 / blks, g(12), (g(11) as f64 / blks + 256.0) * 8.0 / 1024.0, (g(12) as f64 + 256.0) * 8.0 / 1024.0);
    println!("  slot8 (2..=7) dedup4k: avg {:6.1}, max {:5} (with 256 lit: avg {:.1} KiB, max {:.1} KiB)", g(13) as f64 / blks, g(14), (g(13) as f64 / blks + 256.0) * 8.0 / 1024.0, (g(14) as f64 + 256.0) * 8.0 / 1024.0);
    println!("  slot16 (8..=15) : avg {:6.1}", g(15) as f64 / blks);
    println!("  len16           : avg {:6.1}", g(16) as f64 / blks);
    println!("  LONG (>=17)     : avg {:6.1}", g(17) as f64 / blks);
    println!("COLLECTIVE GROUPING ON ACTUAL TOUR TAPE:");
    println!("  pairs both lit      : {:10} / {:10} ({:5.2}%)", g(23), g(22), 100.0 * g(23) as f64 / pairs);
    println!("  pairs both <=7      : {:10} / {:10} ({:5.2}%)", g(24), g(22), 100.0 * g(24) as f64 / pairs);
    println!("  quads all lit       : {:10} / {:10} ({:5.2}%)", g(26), g(25), 100.0 * g(26) as f64 / quads);
    println!("  quads all <=7       : {:10} / {:10} ({:5.2}%)", g(27), g(25), 100.0 * g(27) as f64 / quads);
    println!("  quads <=7 & sum<=16 : {:10} / {:10} ({:5.2}%)", g(28), g(25), 100.0 * g(28) as f64 / quads);
    println!("  octets all lit      : {:10} / {:10} ({:5.2}%)", g(30), g(29), 100.0 * g(30) as f64 / octs);
    println!("PAGE-OR CERTIFICATES (256-code pages, total = {}, max/blk = {}):", g(18), g(41));
    println!("  pure-literal pages  : {:10} ({:5.2}%)", g(19), 100.0 * g(19) as f64 / pages);
    println!("  pure-slot8 (<=7)    : {:10} ({:5.2}%)", g(20), 100.0 * g(20) as f64 / pages);
    println!("  pure-short (no LONG): {:10} ({:5.2}%)", g(21), 100.0 * g(21) as f64 / pages);
    println!("EVACUATION TAX (codes evacuated / total steps):");
    println!("  stock static safe_top  : {:10} ({:5.2}% of steps, {} blocks)", g(31), 100.0 * g(31) as f64 / steps, g(39));
    println!("  dynamic live watermark : {:10} ({:5.2}% of steps, {} blocks)", g(32), 100.0 * g(32) as f64 / steps, g(40));
    println!("  dynamic + pure-slot8*7 : {:10} ({:5.2}% of steps)", g(33), 100.0 * g(33) as f64 / steps);
}

pub fn ws_stage0_print_timers(passes: &[(u64, [u64; 11])]) {
    let names = [
        "out_resize", "pass1_slot8", "induce_elim", "seal", "wire",
        "tour_phase1", "spell_pre_evac", "evac_copy", "spell_post_evac",
        "runs_front", "rle1_crc",
    ];
    let mut walls: Vec<u64> = passes.iter().map(|p| p.0).collect();
    walls.sort();
    let med_wall = walls[walls.len() / 2] as f64 / 1e6;
    println!("\n=== STAGE 0 STOCK OSF TIMING ATTRIBUTION (seq Wikidata x1, median of {} warm passes) ===", passes.len());
    println!("Total seq wall (incl. scan): {:.2} ms", med_wall);
    let mut sum_spell = 0.0;
    for (i, name) in names.iter().enumerate() {
        let mut vals: Vec<u64> = passes.iter().map(|p| p.1[i]).collect();
        vals.sort();
        let ms = vals[vals.len() / 2] as f64 / 1e6;
        if i == 6 || i == 7 || i == 8 {
            sum_spell += ms;
        }
        println!("  {:16}: {:7.2} ms ({:5.2}% of wall)", name, ms, 100.0 * ms / med_wall);
    }
    println!("  {:16}: {:7.2} ms ({:5.2}% of wall)", "SPELL+EVAC TOTAL", sum_spell, 100.0 * sum_spell / med_wall);
}
"""


def replace_once(text: str, old: str, new: str, label: str) -> str:
    cnt = text.count(old)
    assert cnt == 1, f"{label}: expected 1 occurrence, found {cnt}"
    return text.replace(old, new, 1)


def patch_src(src: Path) -> None:
    # 1. lib.rs: expose ws_stage0 module and instrument runs_front + rle1_crc
    lib = (src / "lib.rs").read_text()
    lib += "\nmod ws_stage0;\npub use ws_stage0::*;\n"
    lib = replace_once(
        lib,
        "Some(runs::front_compact(b, &mut s.runs, k)?)",
        "{ let __t = std::time::Instant::now(); let __r = runs::front_compact(b, &mut s.runs, k)?; crate::ws_add_timer(9, __t.elapsed().as_nanos() as u64); Some(__r) }",
        "lib.rs front_compact",
    )
    assert lib.count("let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);") >= 1
    lib = lib.replace(
        "let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k);",
        "let __t = std::time::Instant::now(); let computed = rle::unrle_in_place(&mut out, &mut s.rle_runs, &mut s.ll, k); crate::ws_add_timer(10, __t.elapsed().as_nanos() as u64);",
    )
    (src / "lib.rs").write_text(lib)
    (src / "ws_stage0.rs").write_text(STAGE0_MOD)

    # 2. open.rs: out_resize (0), pass1_slot8 (1), wire (4)
    op = (src / "open.rs").read_text()
    op = replace_once(
        op,
        "        out.resize(n as usize + INLINE, 0);",
        "        let __t_res = std::time::Instant::now();\n        out.resize(n as usize + INLINE, 0);\n        crate::ws_add_timer(0, __t_res.elapsed().as_nanos() as u64);",
        "open.rs out.resize",
    )
    op = replace_once(
        op,
        "        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {",
        "        let __t_p1 = std::time::Instant::now();\n        let (f, ns, heads, over) = if QUEUE && injective && limit == LIMIT {",
        "open.rs p1 start",
    )
    op = replace_once(
        op,
        "        if over || f.m > cap.m || ns > cap.strips {",
        "        crate::ws_add_timer(1, __t_p1.elapsed().as_nanos() as u64);\n        if over || f.m > cap.m || ns > cap.strips {",
        "open.rs p1 end",
    )
    op = replace_once(
        op,
        "            wire_fwd_edges::<CHUNK, STRIDE>(",
        "            let __t_wire = std::time::Instant::now();\n            wire_fwd_edges::<CHUNK, STRIDE>(",
        "open.rs wire start",
    )
    op = replace_once(
        op,
        "                &mut self.extra,\n            );\n        } else {",
        "                &mut self.extra,\n            );\n            crate::ws_add_timer(4, __t_wire.elapsed().as_nanos() as u64);\n        } else {",
        "open.rs wire end",
    )
    (src / "open.rs").write_text(op)

    # 3. out_scratch_flat.rs: induce_elim (2), seal (3)
    osf = (src / "open" / "endpoint" / "out_scratch_flat.rs").read_text()
    osf = replace_once(
        osf,
        "        let tape = FlatSlice::create(scratch_out)?;",
        "        let __t_elim = std::time::Instant::now();\n        let tape = FlatSlice::create(scratch_out)?;",
        "osf elim start",
    )
    osf = replace_once(
        osf,
        "        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);\n        let mut cursors = [0; 256];\n        let mut id = L::next(live, 0, 0);",
        "        crate::ws_add_timer(2, __t_elim.elapsed().as_nanos() as u64);\n        let __t_seal = std::time::Instant::now();\n        begin_inline_reset(if n >= 65_536 { 2048 } else { 0 }, inline16, lens);\n        let mut cursors = [0; 256];\n        let mut id = L::next(live, 0, 0);",
        "osf seal start",
    )
    osf = replace_once(
        osf,
        "        assert_eq!(id, 0);\n\n        Some(cursors)",
        "        assert_eq!(id, 0);\n        crate::ws_add_timer(3, __t_seal.elapsed().as_nanos() as u64);\n\n        Some(cursors)",
        "osf seal end",
    )
    (src / "open" / "endpoint" / "out_scratch_flat.rs").write_text(osf)

    # 4. out_tail_tour.rs: tour_phase1 (5), spell_pre_evac (6), evac_copy (7), spell_post_evac (8) + census
    ott = (src / "open" / "out_tail_tour.rs").read_text()
    ott = replace_once(
        ott,
        "        let phase1 = self.run_out_u16_v2(",
        "        let __t_ph1 = std::time::Instant::now();\n        let phase1 = self.run_out_u16_v2(",
        "ott ph1 start",
    )
    ott = replace_once(
        ott,
        "        for (a, e) in at.into_iter().zip(initial) {",
        "        crate::ws_add_timer(5, __t_ph1.elapsed().as_nanos() as u64);\n        for (a, e) in at.into_iter().zip(initial) {",
        "ott ph1 end",
    )
    census_fn = r"""
        if crate::WS_DO_CENSUS.load(std::sync::atomic::Ordering::Relaxed) {
            self.record_census(&path, &seg_head, &seg_tail, &seg_tail_len, num_pages, slots, widths, long, n, out);
        }
"""
    ott = replace_once(
        ott,
        "        let ok = self.spell_out_u16_v2::<FLAT_LONG>(",
        census_fn + "        let ok = self.spell_out_u16_v2::<FLAT_LONG>(",
        "ott census call",
    )
    ott = replace_once(
        ott,
        "        let mut d = 0usize;\n        let mut cur_buf = [0u16; PAGE_CODES];",
        "        let __t_pre = std::time::Instant::now();\n        let mut d = 0usize;\n        let mut cur_buf = [0u16; PAGE_CODES];",
        "ott spell pre start",
    )
    ott = replace_once(
        ott,
        "                if d + cnt * INLINE > safe_top {\n                    let evac_len = self.evacuate_to_edges(",
        "                if d + cnt * INLINE > safe_top {\n                    crate::ws_add_timer(6, __t_pre.elapsed().as_nanos() as u64);\n                    let __t_ev = std::time::Instant::now();\n                    let evac_len = self.evacuate_to_edges(",
        "ott evac1 start",
    )
    ott = replace_once(
        ott,
        "                    return spell_evac_u32::<FLAT_LONG>(\n                        &links[..evac_len],\n                        d,",
        "                    crate::ws_add_timer(7, __t_ev.elapsed().as_nanos() as u64);\n                    let __t_post = std::time::Instant::now();\n                    let __r = spell_evac_u32::<FLAT_LONG>(\n                        &links[..evac_len],\n                        d,",
        "ott evac1 post start",
    )
    ott = replace_once(
        ott,
        "                        out,\n                    );\n                }\n                for (wi, &word)",
        "                        out,\n                    );\n                    crate::ws_add_timer(8, __t_post.elapsed().as_nanos() as u64);\n                    return __r;\n                }\n                for (wi, &word)",
        "ott evac1 post end",
    )
    ott = replace_once(
        ott,
        "                        if end + (cnt - wi - 1) * INLINE > safe_top {\n                            let evac_len = self.evacuate_to_edges(",
        "                        if end + (cnt - wi - 1) * INLINE > safe_top {\n                            crate::ws_add_timer(6, __t_pre.elapsed().as_nanos() as u64);\n                            let __t_ev = std::time::Instant::now();\n                            let evac_len = self.evacuate_to_edges(",
        "ott evac2 start",
    )
    ott = replace_once(
        ott,
        "                            out[d..d + value.len()].copy_from_slice(value);\n                            if FLAT_LONG {\n                                out[d + value.len()] = slots[w][8];\n                            }\n                            return spell_evac_u32::<FLAT_LONG>(",
        "                            crate::ws_add_timer(7, __t_ev.elapsed().as_nanos() as u64);\n                            let __t_post = std::time::Instant::now();\n                            out[d..d + value.len()].copy_from_slice(value);\n                            if FLAT_LONG {\n                                out[d + value.len()] = slots[w][8];\n                            }\n                            let __r = spell_evac_u32::<FLAT_LONG>(",
        "ott evac2 post start",
    )
    ott = replace_once(
        ott,
        "                                out,\n                            );\n                        }\n                        out[d..d + value.len()]",
        "                                out,\n                            );\n                            crate::ws_add_timer(8, __t_post.elapsed().as_nanos() as u64);\n                            return __r;\n                        }\n                        out[d..d + value.len()]",
        "ott evac2 post end",
    )
    ott = replace_once(
        ott,
        "        finish(d, n, out)\n    }",
        "        let __r = finish(d, n, out);\n        crate::ws_add_timer(6, __t_pre.elapsed().as_nanos() as u64);\n        __r\n    }",
        "ott pre finish",
    )
    record_census_impl = r"""
    #[allow(clippy::too_many_arguments)]
    fn record_census(
        &self,
        path: &[usize; N],
        seg_head: &[u16; N],
        seg_tail: &[u16; N],
        seg_tail_len: &[u16; N],
        num_pages: usize,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        n: usize,
        out: &[u8],
    ) {
        crate::ws_add_c(0, 1);
        crate::ws_add_c(2, n as u64);
        crate::ws_add_c(18, num_pages as u64);
        crate::ws_max_c(41, num_pages as u64);
        let nc = widths.len();
        crate::ws_add_c(9, nc as u64);
        crate::ws_max_c(10, nc as u64);

        // Count code classes & 4 KiB 1-probe u64 dedup for len 2..=7
        let mut c27 = 0u64;
        let mut c27_dedup = 0u64;
        let mut c815 = 0u64;
        let mut c16 = 0u64;
        let mut clong = 0u64;
        let mut htab = [0u64; 2048];
        let mut actual_len = vec![0usize; nc];
        for w in 0..nc {
            let l = widths[w];
            if l == LONG {
                let v = long_word(&slots[w], long);
                actual_len[w] = v.len();
                clong += 1;
            } else {
                actual_len[w] = l as usize;
                if w >= 256 {
                    if l <= 7 {
                        c27 += 1;
                        let mut b = [0u8; 8];
                        b[..l as usize].copy_from_slice(&slots[w][..l as usize]);
                        b[7] = l;
                        let key = u64::from_le_bytes(b);
                        let h = ((key.wrapping_mul(0x9E37_79B9_7F4A_7C15)) >> 53) as usize & 2047;
                        if htab[h] != key {
                            htab[h] = key;
                            c27_dedup += 1;
                        }
                    } else if l <= 15 {
                        c815 += 1;
                    } else {
                        c16 += 1;
                    }
                }
            }
        }
        crate::ws_add_c(11, c27);
        crate::ws_max_c(12, c27);
        crate::ws_add_c(13, c27_dedup);
        crate::ws_max_c(14, c27_dedup);
        crate::ws_add_c(15, c815);
        crate::ws_add_c(16, c16);
        crate::ws_add_c(17, clong);

        // Simulate pages in cycle order
        let mut live = vec![true; num_pages];
        let mut max_live: isize = num_pages as isize - 1;
        let static_safe = n - num_pages * U16_PAGE_BYTES;
        let mut d_sim = 0usize;
        let mut evac_static = false;
        let mut evac_dyn = false;
        let mut evac_dyn7 = false;
        let mut cur_buf = [0u16; PAGE_CODES];

        for &seg in path {
            let mut p = seg_head[seg];
            while p != NONE_PAGE {
                let cnt = if p == seg_tail[seg] {
                    usize::from(seg_tail_len[seg])
                } else {
                    PAGE_CODES
                };
                let base = page_start(n, p, U16_PAGE_BYTES);
                read_u16_slice_le(&out[base..base + cnt * 2], &mut cur_buf[..cnt]);

                let mut pure_lit = true;
                let mut pure_s8 = true;
                let mut pure_s16 = true;
                for &code in &cur_buf[..cnt] {
                    let w = code as usize;
                    let al = actual_len[w];
                    let wl = widths[w];
                    crate::ws_add_c(1, 1);
                    if w < 256 {
                        crate::ws_add_c(3, 1);
                        crate::ws_add_c(34, 1);
                    } else {
                        pure_lit = false;
                        if wl == LONG {
                            pure_s8 = false;
                            pure_s16 = false;
                            crate::ws_add_c(8, 1);
                            crate::ws_add_c(38, al as u64);
                        } else if wl <= 7 {
                            crate::ws_add_c(4, 1);
                            crate::ws_add_c(35, al as u64);
                        } else if wl <= 15 {
                            pure_s8 = false;
                            if wl == 8 {
                                crate::ws_add_c(5, 1);
                            } else {
                                crate::ws_add_c(6, 1);
                            }
                            crate::ws_add_c(36, al as u64);
                        } else {
                            pure_s8 = false;
                            crate::ws_add_c(7, 1);
                            crate::ws_add_c(37, al as u64);
                        }
                    }
                }
                if pure_lit { crate::ws_add_c(19, 1); }
                if pure_s8 { crate::ws_add_c(20, 1); }
                if pure_s16 { crate::ws_add_c(21, 1); }

                // Pairs / quads / octets
                for pair in cur_buf[..cnt].chunks_exact(2) {
                    crate::ws_add_c(22, 1);
                    let (a, b) = (pair[0] as usize, pair[1] as usize);
                    if a < 256 && b < 256 { crate::ws_add_c(23, 1); }
                    if widths[a] <= 7 && widths[b] <= 7 { crate::ws_add_c(24, 1); }
                }
                for quad in cur_buf[..cnt].chunks_exact(4) {
                    crate::ws_add_c(25, 1);
                    let (a, b, c, dd) = (quad[0] as usize, quad[1] as usize, quad[2] as usize, quad[3] as usize);
                    if (a | b | c | dd) < 256 { crate::ws_add_c(26, 1); }
                    if widths[a] <= 7 && widths[b] <= 7 && widths[c] <= 7 && widths[dd] <= 7 {
                        crate::ws_add_c(27, 1);
                        let sum = actual_len[a] + actual_len[b] + actual_len[c] + actual_len[dd];
                        if sum <= 16 { crate::ws_add_c(28, 1); }
                    }
                }
                for oct in cur_buf[..cnt].chunks_exact(8) {
                    crate::ws_add_c(29, 1);
                    let or_all = oct.iter().fold(0u16, |acc, &x| acc | x);
                    if or_all < 256 { crate::ws_add_c(30, 1); }
                }

                // Mark page p consumed BEFORE checking dynamic watermark (since p is already in cur_buf)
                live[p as usize] = false;
                while max_live >= 0 && !live[max_live as usize] {
                    max_live -= 1;
                }
                let dyn_safe = if max_live < 0 { n } else { n - (max_live as usize + 1) * U16_PAGE_BYTES };

                if !evac_static && d_sim + cnt * INLINE > static_safe {
                    evac_static = true;
                    crate::ws_add_c(39, 1);
                }
                if !evac_dyn && d_sim + cnt * INLINE > dyn_safe {
                    evac_dyn = true;
                    crate::ws_add_c(40, 1);
                }
                let margin7 = if pure_lit { cnt } else if pure_s8 { cnt * 7 + 1 } else { cnt * INLINE };
                if !evac_dyn7 && d_sim + margin7 > dyn_safe {
                    evac_dyn7 = true;
                }
                if evac_static { crate::ws_add_c(31, cnt as u64); }
                if evac_dyn { crate::ws_add_c(32, cnt as u64); }
                if evac_dyn7 { crate::ws_add_c(33, cnt as u64); }

                for &code in &cur_buf[..cnt] {
                    d_sim += actual_len[code as usize];
                }
                p = self.next_page[usize::from(p)];
            }
        }
    }
"""
    ott = replace_once(
        ott,
        "    // -------------------------------------------------------------------------\n    // 6. PoolU16:",
        record_census_impl + "\n    // -------------------------------------------------------------------------\n    // 6. PoolU16:",
        "ott record_census",
    )
    (src / "open" / "out_tail_tour.rs").write_text(ott)


def main() -> None:
    bz2_path = sys.argv[1]
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    src = OUT / "src"
    shutil.copytree(ROOT / "src", src)
    patch_src(src)
    (OUT / "driver.rs").write_text(DRIVER_RS)
    rlib = OUT / "libmibz2.rlib"
    exe = OUT / "stage0"
    subprocess.run(
        ["rustc", "--crate-name", "mibz2", "--crate-type", "rlib", *FLAGS, "-o", str(rlib), str(src / "lib.rs")],
        check=True,
    )
    subprocess.run(
        ["rustc", "--edition=2021", "-Copt-level=3", "-Ccodegen-units=1", "-Clto=fat", "--extern", f"mibz2={rlib}", "-o", str(exe), str(OUT / "driver.rs")],
        check=True,
    )
    subprocess.run(["taskset", "-c", "0", str(exe), bz2_path, "5"], check=True)


if __name__ == "__main__":
    main()
