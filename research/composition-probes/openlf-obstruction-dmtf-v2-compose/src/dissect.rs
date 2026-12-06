#![forbid(unsafe_code)]
//! Stage 1 real-Wikidata causal dissection of `#2391` (`C2`, `V2`) and `#2392` (`C1`, `C3`, `V1`, `V4`).
//!
//! Measures exact per-block routing, thin-run width histograms (`w == 1`, `2..=4`, `5..=8`, `9..=16`),
//! band crossings (`wire_cross_rv`), `LONG` word share, `dual_fast%`, `m/n`, `ns`, and stage-by-stage
//! time breakdown on real pinned Wikidata blocks.

use std::time::Instant;

use denser_anchor_quadspell_cycle_pool::pipeline::{
    decode_seq_sink as da_decode_seq, BlockEngine as DaEngine,
};
use direct_mtf_openlf_reverse_simd::direct_mtf::{
    DirectLfFinished, DirectMtfScratch, DirectOpenLfSink,
};
use direct_mtf_openlf_reverse_simd::open_core::{
    open_cap, CycleSpec, DirectLfPass, LfBackend, OpenLfKernel,
};
use direct_mtf_openlf_reverse_simd::pipeline::{
    decode_seq_sink as dm_decode_seq, peek_orig_ptr, BlockEngine as DmEngine,
};
use fused_scan_mtf::fused_huff::{read_item_fused, FusedItem, FusedScanScratch};
use mibz2::bits::Bits;
use mibz2::block::{BLOCK_MAGIC, END_MAGIC};
use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::{crc, rle, ErrorKind, Kernels};

#[derive(Default, Debug)]
pub struct OpenLfCensus {
    pub total_blocks: u64,
    pub open_blocks: u64,
    pub col_initial_blocks: u64,
    pub col_chimeric_chunk_blocks: u64,
    pub col_chimeric_final_blocks: u64,
    pub total_rows_open: u64,
    pub total_m_open: u64,
    pub total_ns_open: u64,
    pub thin_runs_total: u64,
    pub thin_w1: u64,
    pub thin_w2_4: u64,
    pub thin_w5_8: u64,
    pub thin_w9_16: u64,
    pub thin_rows_w5_16: u64,
    pub wire_cross_calls: u64,
    pub wire_wide_blocks: u64,
    pub words_total: u64,
    pub words_long: u64,
    pub tape_codes_total: u64,
    pub tape_codes_long: u64,
    pub tape_pairs_total: u64,
    pub tape_pairs_dual_fast: u64,
    pub ns_open_scan_mtf: u64,
    pub ns_open_finish_total: u64,
    pub ns_col_initial_scan: u64,
    pub ns_col_initial_seg: u64,
    pub ns_col_chimeric_scan: u64,
    pub ns_col_chimeric_reconstruct: u64,
    pub ns_col_chimeric_seg: u64,
}

fn parse_stream_header(data: &[u8], bit: u64) -> Result<u32, ErrorKind> {
    let byte_pos = (bit / 8) as usize;
    let err = if byte_pos == 0 {
        ErrorKind::NotBz2
    } else {
        ErrorKind::TrailingData
    };
    if byte_pos + 4 > data.len() || &data[byte_pos..byte_pos + 3] != b"BZh" {
        return Err(err);
    }
    let b = data[byte_pos + 3];
    if !(b'1'..=b'9').contains(&b) {
        return Err(err);
    }
    Ok(u32::from(b - b'0'))
}

fn check_magic(data: &[u8], bit: u64) -> Result<u64, ErrorKind> {
    let mut br = Bits::at(data, bit);
    let hi = u64::from(br.bits(24));
    let lo = u64::from(br.bits(24));
    Ok((hi << 24) | lo)
}

/// Dissect every block in `data` through `DirectOpenLfSink` + `OpenLfKernel`, recording exact
/// OpenLF vs ColumnDirect routing, thin-run width histogram, band-crossing frequency, and timing.
pub fn dissect_openlf_corpus(data: &[u8]) -> Result<OpenLfCensus, ErrorKind> {
    let mut c = OpenLfCensus::default();
    let mut scan = FusedScanScratch::default();
    let mut dmtf = DirectMtfScratch::default();
    let mut lf = OpenLfKernel::default();
    let mut seg = Segmented::default();
    let mut bwt_out = Vec::new();
    let mut out = Vec::new();
    let kernels = Kernels::detect();

    let total_bits = (data.len() as u64) * 8;
    let mut bit = 0u64;
    while bit + 32 <= total_bits {
        let level = parse_stream_header(data, bit)?;
        bit += 32;
        loop {
            let magic = check_magic(data, bit)?;
            if magic == END_MAGIC {
                bit += 48 + 32;
                bit = (bit + 7) & !7;
                break;
            }
            if magic != BLOCK_MAGIC {
                return Err(ErrorKind::BadBlockMagic);
            }
            c.total_blocks += 1;
            let peek_p = peek_orig_ptr(data, bit);

            let t0 = Instant::now();
            let (meta, finished) = {
                let mut sink = DirectOpenLfSink::new(&mut dmtf, &mut lf, peek_p);
                let item = read_item_fused(data, bit, level, &mut scan, &mut sink)?;
                let meta = match item {
                    FusedItem::Block(m) => m,
                    FusedItem::End { .. } => return Err(ErrorKind::BadBlockMagic),
                };
                (meta, sink.finish())
            };
            let dt_scan = t0.elapsed().as_nanos() as u64;

            match finished {
                DirectLfFinished::OpenLfReady {
                    pass,
                    total_rows,
                    cap_127_recs,
                } => {
                    let is_open = total_rows > 0
                        && (meta.orig_ptr as usize) < total_rows
                        && open_cap(cap_127_recs, total_rows, meta.orig_ptr).is_some_and(|cap| {
                            pass.m > 0 && pass.m <= cap.m && pass.ns <= cap.strips
                        });

                    if is_open {
                        c.open_blocks += 1;
                        c.ns_open_scan_mtf += dt_scan;
                        c.total_rows_open += total_rows as u64;
                        c.total_m_open += u64::from(pass.m);
                        c.total_ns_open += pass.ns as u64;

                        // Histogram thin_runs BEFORE finish_and_decode reuses u16_buf as tape!
                        for &rec in &lf.u16_buf {
                            let w = u32::from(rec & 0xFF);
                            c.thin_runs_total += 1;
                            match w {
                                1 => c.thin_w1 += 1,
                                2..=4 => c.thin_w2_4 += 1,
                                5..=8 => {
                                    c.thin_w5_8 += 1;
                                    c.thin_rows_w5_16 += u64::from(w);
                                }
                                _ => {
                                    c.thin_w9_16 += 1;
                                    c.thin_rows_w5_16 += u64::from(w);
                                }
                            }
                        }

                        // Save a copy of thin_runs to count band crossings after endpoint induction
                        let thin_copy = lf.u16_buf.clone();

                        let t1 = Instant::now();
                        let crc_val = lf.finish_and_decode(
                            &pass,
                            total_rows as u32,
                            LfBackend::CycleReverse(CycleSpec::K12_S32_16K),
                            &mut bwt_out,
                            &mut out,
                            kernels,
                        )?;
                        let dt_fin = t1.elapsed().as_nanos() as u64;
                        c.ns_open_finish_total += dt_fin;
                        assert_eq!(crc_val, meta.crc);

                        let m = pass.m;
                        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
                        let wide = lf.lens.len() - 1 > (u32::MAX >> bits) as usize;
                        if wide {
                            c.wire_wide_blocks += 1;
                        }
                        c.words_total += lf.lens.len() as u64;
                        c.words_long += lf.lens.iter().filter(|&&l| l == 255).count() as u64;

                        // Measure tape LONG% and dual_fast% from reused lf.u16_buf (Phase-A tape!)
                        if !wide && lf.u16_buf.len() == m as usize {
                            let tape = &lf.u16_buf;
                            let nw = lf.lens.len();
                            if tape.iter().all(|&code| usize::from(code) < nw) {
                                c.tape_codes_total += tape.len() as u64;
                                for &code in tape {
                                    if lf.lens[usize::from(code)] == 255 {
                                        c.tape_codes_long += 1;
                                    }
                                }
                                for &[u0, u1] in tape.as_chunks::<2>().0 {
                                    c.tape_pairs_total += 1;
                                    let l0 = lf.lens[usize::from(u0)];
                                    let l1 = lf.lens[usize::from(u1)];
                                    if (l0 | l1) < 32 {
                                        c.tape_pairs_dual_fast += 1;
                                    }
                                }
                            }
                        }

                        // Count exact wire_cross_rv events using induced bands + thin_copy
                        c.wire_cross_calls += count_wire_crossings(&thin_copy, &lf.bands, &pass);
                    } else {
                        c.col_chimeric_final_blocks += 1;
                        c.ns_col_chimeric_scan += dt_scan;
                        let t1 = Instant::now();
                        OpenLfKernel::reconstruct_ll_prefix(
                            &pass,
                            &lf.u16_buf,
                            &lf.edges,
                            &mut dmtf.ll,
                            &mut dmtf.counts,
                        );
                        c.ns_col_chimeric_reconstruct += t1.elapsed().as_nanos() as u64;
                        let t2 = Instant::now();
                        out.clear();
                        if seg.invert_in_place(&mut dmtf.ll, &dmtf.counts, meta.orig_ptr) {
                            rle::unrle(&dmtf.ll, &mut out, kernels)?;
                        } else {
                            bwt_out.clear();
                            seg.invert(&dmtf.ll, &dmtf.counts, meta.orig_ptr, &mut bwt_out);
                            rle::unrle(&bwt_out, &mut out, kernels)?;
                        }
                        let crc_val = crc::crc32(&out, kernels);
                        c.ns_col_chimeric_seg += t2.elapsed().as_nanos() as u64;
                        assert_eq!(crc_val, meta.crc);
                    }
                }
                DirectLfFinished::ColumnReady {
                    total_rows: _,
                    bailed_chimeric,
                } => {
                    if bailed_chimeric {
                        c.col_chimeric_chunk_blocks += 1;
                        c.ns_col_chimeric_scan += dt_scan;
                    } else {
                        c.col_initial_blocks += 1;
                        c.ns_col_initial_scan += dt_scan;
                    }
                    let t2 = Instant::now();
                    out.clear();
                    if seg.invert_in_place(&mut dmtf.ll, &dmtf.counts, meta.orig_ptr) {
                        rle::unrle(&dmtf.ll, &mut out, kernels)?;
                    } else {
                        bwt_out.clear();
                        seg.invert(&dmtf.ll, &dmtf.counts, meta.orig_ptr, &mut bwt_out);
                        rle::unrle(&bwt_out, &mut out, kernels)?;
                    }
                    let crc_val = crc::crc32(&out, kernels);
                    let dt_seg = t2.elapsed().as_nanos() as u64;
                    if bailed_chimeric {
                        c.ns_col_chimeric_seg += dt_seg;
                    } else {
                        c.ns_col_initial_seg += dt_seg;
                    }
                    assert_eq!(crc_val, meta.crc);
                }
            }
            bit = meta.end_bit;
        }
    }
    Ok(c)
}

fn count_wire_crossings(
    thin_runs: &[u16],
    bands: &[direct_mtf_openlf_reverse_simd::open_core::endpoint_overlay::Band],
    pass: &DirectLfPass,
) -> u64 {
    // Reconstruct per-byte cursor starts from bands + pass.thin (same cumulative layout as endpoint_overlay)
    let mut total_thin_by_a = [0u32; 256];
    let mut rem_a = [0u32; 256];
    let mut band_idx = [0usize; 256];
    // Find first band for each byte a using cumulative thin counts
    let mut b_i = 0usize;
    let mut cum = 0u32;
    for a in 0..256 {
        let t = pass.thin[a];
        if t == 0 {
            continue;
        }
        let target = cum;
        while b_i < bands.len() && bands[b_i].end() <= target {
            b_i += 1;
        }
        if b_i < bands.len() {
            band_idx[a] = b_i;
            rem_a[a] = bands[b_i].end() - target;
            total_thin_by_a[a] = target;
        }
        cum += t;
    }
    let mut cross = 0u64;
    for &rec in thin_runs {
        let mut w = u32::from(rec & 0xFF);
        let a = usize::from(rec >> 8);
        if rem_a[a] < w {
            cross += 1;
            while w > 0 {
                if rem_a[a] == 0 {
                    band_idx[a] += 1;
                    let ci = band_idx[a];
                    let bstart = bands[ci - 1].end();
                    rem_a[a] = bands[ci].end() - bstart;
                }
                let take = w.min(rem_a[a]);
                rem_a[a] -= take;
                w -= take;
            }
        } else {
            rem_a[a] -= w;
        }
    }
    cross
}

/// Compare exact route counts across `#2391` (`C2`, `V2`) and `#2392` (`C1`, `C2`, `C3`, `V1`, `V4`).
pub fn print_route_comparison(name: &str, data: &[u8]) -> Result<(), ErrorKind> {
    let mut out = Vec::new();
    println!(
        "=== Route & 1T Dissection on {name} ({} bytes bz2) ===",
        data.len()
    );

    // #2391 arms
    for arm_name in ["C2_co16_k12", "V2_a32_k12_inllong", "V2_a32_k12_dual2inl"] {
        let cfg = denser_anchor_quadspell_cycle_pool::find_arm(arm_name).unwrap();
        out.clear();
        let t0 = Instant::now();
        let st = da_decode_seq(data, DaEngine::FusedStream(cfg), |c| {
            out.extend_from_slice(c)
        })?;
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        println!(
            "  #2391 {arm_name:<22}: {ms:7.2} ms | blocks={} open_str={} open_max={} col_init={} col_bail={} col_chim={}",
            st.real_blocks,
            st.routes.blocks_open_streamed,
            st.routes.blocks_open_maxruns,
            st.routes.blocks_col_initial,
            st.routes.blocks_col_early_bailout,
            st.routes.blocks_chimeric_fallback,
        );
    }

    // #2392 arms
    for arm_name in [
        "C1_fwd_v2b",
        "C2_fwd_col1rc",
        "C3_fwd_dmtf_col1rc",
        "V0_lf_v2_backra",
        "V1_lf_dmtf_backra",
        "V4_lf_dmtf_co_k12_s32",
    ] {
        let eng = direct_mtf_openlf_reverse_simd::find_arm(arm_name).unwrap();
        out.clear();
        let t0 = Instant::now();
        let st = dm_decode_seq(data, eng, |c| out.extend_from_slice(c))?;
        let ms = t0.elapsed().as_secs_f64() * 1e3;
        println!(
            "  #2392 {arm_name:<22}: {ms:7.2} ms | blocks={} open_dir={} open_max={} col_init={} col_chim={} col_rep={} | eff_K={:.2}",
            st.real_blocks,
            st.routes.blocks_open_direct,
            st.routes.blocks_open_maxruns,
            st.routes.blocks_col_initial,
            st.routes.blocks_col_chimeric_merge,
            st.routes.blocks_col_replay,
            st.cycle_tel.eff_k(),
        );
    }

    let c = dissect_openlf_corpus(data)?;
    let tr = c.thin_runs_total.max(1) as f64;
    println!("\n=== Deep OpenLF Block Anatomy on {name} ===");
    println!(
        "  blocks: total={} open={} ({:.1}%) col_init={} col_chim_chunk={} col_chim_final={}",
        c.total_blocks,
        c.open_blocks,
        100.0 * c.open_blocks as f64 / c.total_blocks.max(1) as f64,
        c.col_initial_blocks,
        c.col_chimeric_chunk_blocks,
        c.col_chimeric_final_blocks,
    );
    println!(
        "  open_geometry: rows={} m={} (m/n={:.3}) ns={} (avg_ns={:.0}) wide_blocks={}",
        c.total_rows_open,
        c.total_m_open,
        c.total_m_open as f64 / c.total_rows_open.max(1) as f64,
        c.total_ns_open,
        c.total_ns_open as f64 / c.open_blocks.max(1) as f64,
        c.wire_wide_blocks,
    );
    println!(
        "  thin_runs: total={} | w=1: {} ({:.1}%) | w=2..4: {} ({:.1}%) | w=5..8: {} ({:.1}%) | w=9..16: {} ({:.1}%) | w>4_total: {:.1}% ({} rows = {:.1}% of m)",
        c.thin_runs_total,
        c.thin_w1,
        100.0 * c.thin_w1 as f64 / tr,
        c.thin_w2_4,
        100.0 * c.thin_w2_4 as f64 / tr,
        c.thin_w5_8,
        100.0 * c.thin_w5_8 as f64 / tr,
        c.thin_w9_16,
        100.0 * c.thin_w9_16 as f64 / tr,
        100.0 * (c.thin_w5_8 + c.thin_w9_16) as f64 / tr,
        c.thin_rows_w5_16,
        100.0 * c.thin_rows_w5_16 as f64 / c.total_m_open.max(1) as f64,
    );
    println!(
        "  wire_cross_rv: {} calls ({:.2}% of thin_runs, {:.0}/open_block)",
        c.wire_cross_calls,
        100.0 * c.wire_cross_calls as f64 / tr,
        c.wire_cross_calls as f64 / c.open_blocks.max(1) as f64,
    );
    println!(
        "  words/tape: dict_words={} dict_long={} ({:.1}%) | tape_codes={} tape_long={} ({:.1}%) | dual_fast={:.1}%",
        c.words_total,
        c.words_long,
        100.0 * c.words_long as f64 / c.words_total.max(1) as f64,
        c.tape_codes_total,
        c.tape_codes_long,
        100.0 * c.tape_codes_long as f64 / c.tape_codes_total.max(1) as f64,
        100.0 * c.tape_pairs_dual_fast as f64 / c.tape_pairs_total.max(1) as f64,
    );
    println!(
        "  stage_wall_ms: open_scan={:.2} open_finish={:.2} | col_init_scan={:.2} col_init_seg={:.2} | col_chim_scan={:.2} col_chim_recon={:.2} col_chim_seg={:.2}",
        c.ns_open_scan_mtf as f64 / 1e6,
        c.ns_open_finish_total as f64 / 1e6,
        c.ns_col_initial_scan as f64 / 1e6,
        c.ns_col_initial_seg as f64 / 1e6,
        c.ns_col_chimeric_scan as f64 / 1e6,
        c.ns_col_chimeric_reconstruct as f64 / 1e6,
        c.ns_col_chimeric_seg as f64 / 1e6,
    );
    let _ = DmEngine::UnfusedOpen;
    Ok(())
}
