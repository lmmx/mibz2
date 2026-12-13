#![forbid(unsafe_code)]
//! CLI driver for `subblock-interior-entropy-packets`:
//! `verify`, `census`, `substage`, `bench-bitclock`, `bench-gated`, and `callgrind-target`.

mod bitclock;
mod huff_dissect;
mod malformed;
mod quotient;

use std::path::Path;
use std::time::Instant;

use mibz2::bits::Bits;
use mibz2::block::{self, Item, ScanScratch};

use bitclock::{parallel_reduce_fb8, parallel_reduce_zc8, Fb8Table, Fn4Table, Zc8Table};
use huff_dissect::{
    decode_certified_slice, parse_block_header, scan_item, BuildPolicy, CertifiedRun, DissectItem,
    DissectScratch, HuffTable, SubStageTimes, GROUP, MAX_GROUPS,
};
use quotient::HuffQuotient;

const CORPORA: &[&str] = &["wikidata", "text", "runs", "records", "random"];

/// Exact location of a valid block inside a multi-stream `.bz2` slice.
#[derive(Clone)]
struct BlockLoc {
    stream_idx: usize,
    block_idx: usize,
    bit: u64,
    end_bit: u64,
    level: u32,
    syms_len: usize,
}

/// Walk a `.bz2` file using `mibz2::block::read_item_with_scratch` as ground truth to collect
/// all block start/end bit offsets and stream levels (plus verify exactness).
fn index_blocks(data: &[u8]) -> Result<Vec<BlockLoc>, String> {
    let mut blocks = Vec::new();
    let mut scratch = ScanScratch::default();
    let mut syms = Vec::new();
    let mut byte_pos = 0usize;
    let mut stream_idx = 0usize;
    let mut block_idx = 0usize;

    while byte_pos < data.len() {
        if byte_pos + 4 > data.len()
            || &data[byte_pos..byte_pos + 3] != b"BZh"
            || !(b'1'..=b'9').contains(&data[byte_pos + 3])
        {
            return Err(format!("bad stream header at byte {}", byte_pos));
        }
        let level = (data[byte_pos + 3] - b'0') as u32;
        let mut bit = ((byte_pos + 4) as u64) * 8;
        loop {
            let mut br = Bits::at(data, bit);
            match block::read_item_with_scratch(&mut br, level, std::mem::take(&mut syms), &mut scratch) {
                Ok(Item::Block(b)) => {
                    let end_bit = br.bit_pos();
                    let slen = b.syms.len();
                    syms = b.syms;
                    blocks.push(BlockLoc {
                        stream_idx,
                        block_idx,
                        bit,
                        end_bit,
                        level,
                        syms_len: slen,
                    });
                    block_idx += 1;
                    bit = end_bit;
                }
                Ok(Item::End(_)) => {
                    byte_pos = br.bit_pos().div_ceil(8) as usize;
                    stream_idx += 1;
                    break;
                }
                Err((k, _)) => return Err(format!("ref read_item error {:?} at bit {}", k, bit)),
            }
        }
    }
    Ok(blocks)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClockKind {
    Zc8,
    Fn4,
    Fb8,
}

#[derive(Default, Clone, Copy, Debug)]
struct ClockBreakdown {
    header_ns: u64,
    quotient_ns: u64,
    clock_build_ns: u64,
    locate_ns: u64,
    huff_build_ns: u64,
    interior_decode_ns: u64,
    blocks_certified: usize,
    blocks_fallback: usize,
    runs_certified: usize,
    syms_decoded: usize,
}

/// Fully paid bit-clock certification + optional interior Huff decode for one block.
/// If `decode_threads == 0`, runs clock boundary certification ONLY (stops after certifying all
/// selector-run bit intervals). If `decode_threads >= 1`, also builds `HuffTable`s and decodes
/// all certified selector intervals across `decode_threads` threads into `out_syms`.
#[allow(clippy::too_many_arguments)]
fn run_clock_block(
    data: &[u8],
    loc: &BlockLoc,
    kind: ClockKind,
    decode_threads: usize,
    out_syms: &mut Vec<u16>,
    scratch: &mut DissectScratch,
    stats: &mut ClockBreakdown,
    time_parts: bool,
) -> Result<u64, String> {
    let th0 = time_parts.then(Instant::now);
    let hdr = match parse_block_header(data, loc.bit, loc.level) {
        Ok(Ok(h)) => h,
        other => return Err(format!("header parse failed on block {}: {:?}", loc.block_idx, other)),
    };
    if let Some(t) = th0 {
        stats.header_ns += t.elapsed().as_nanos() as u64;
    }

    let tq0 = time_parts.then(Instant::now);
    let mut quots: [Option<HuffQuotient>; MAX_GROUPS] = Default::default();
    let mut fits = true;
    for g in 0..hdr.n_groups {
        if hdr.group_sel[g] == 0 {
            continue;
        }
        let Some(q) = HuffQuotient::build(&hdr.code_lens[g]) else {
            fits = false;
            break;
        };
        let ok = match kind {
            ClockKind::Zc8 | ClockKind::Fn4 => q.z_states.len() <= 15,
            ClockKind::Fb8 => q.q_len <= 31,
        };
        if !ok {
            fits = false;
            break;
        }
        quots[g] = Some(q);
    }
    if let Some(t) = tq0 {
        stats.quotient_ns += t.elapsed().as_nanos() as u64;
    }

    if !fits {
        stats.blocks_fallback += 1;
        if decode_threads > 0 {
            match scan_item(data, loc.bit, loc.level, BuildPolicy::Shipped, out_syms, scratch, None) {
                Ok(DissectItem::Block { end_bit, syms_len, .. }) => {
                    stats.syms_decoded += syms_len;
                    return Ok(end_bit);
                }
                _ => return Err(format!("fallback failed on block {}", loc.block_idx)),
            }
        }
        return Ok(loc.end_bit);
    }

    let tb0 = time_parts.then(Instant::now);
    let mut zc8_tbls: [Option<Zc8Table>; MAX_GROUPS] = Default::default();
    let mut fn4_tbls: [Option<Fn4Table>; MAX_GROUPS] = Default::default();
    let mut fb8_tbls: [Option<Fb8Table>; MAX_GROUPS] = Default::default();
    for g in 0..hdr.n_groups {
        if let Some(q) = quots[g].as_ref() {
            match kind {
                ClockKind::Zc8 => zc8_tbls[g] = Zc8Table::build(q),
                ClockKind::Fn4 => fn4_tbls[g] = Fn4Table::build(q),
                ClockKind::Fb8 => fb8_tbls[g] = Fb8Table::build(q),
            }
        }
    }
    if let Some(t) = tb0 {
        stats.clock_build_ns += t.elapsed().as_nanos() as u64;
    }

    let tl0 = time_parts.then(Instant::now);
    let max_bit = (data.len() as u64) * 8;
    let mut certified: Vec<CertifiedRun> = Vec::with_capacity(hdr.runs.len());
    let mut cur_bit = hdr.payload_start_bit;
    let mut final_bit = cur_bit;
    for &(g, n) in &hdr.runs {
        let target = (n as u32) * (GROUP as u32);
        let q = quots[g as usize].as_ref().unwrap();
        let res = match kind {
            ClockKind::Zc8 => zc8_tbls[g as usize]
                .as_ref()
                .unwrap()
                .locate_run_end(q, data, cur_bit, max_bit, target),
            ClockKind::Fn4 => fn4_tbls[g as usize]
                .as_ref()
                .unwrap()
                .locate_run_end(q, data, cur_bit, max_bit, target),
            ClockKind::Fb8 => fb8_tbls[g as usize]
                .as_ref()
                .unwrap()
                .locate_run_end(q, data, cur_bit, max_bit, target),
        };
        match res {
            Ok(next_bit) => {
                certified.push(CertifiedRun {
                    group: g,
                    start_bit: cur_bit,
                    target_syms: target as usize,
                    is_terminal: false,
                });
                cur_bit = next_bit;
                final_bit = next_bit;
            }
            Err(term_bit) => {
                certified.push(CertifiedRun {
                    group: g,
                    start_bit: cur_bit,
                    target_syms: target as usize,
                    is_terminal: true,
                });
                final_bit = term_bit;
                break;
            }
        }
    }
    if let Some(t) = tl0 {
        stats.locate_ns += t.elapsed().as_nanos() as u64;
    }
    stats.blocks_certified += 1;
    stats.runs_certified += certified.len();

    if decode_threads == 0 {
        return Ok(final_bit);
    }

    // Build Huffman decode tables (same shipped gating policy).
    let thb0 = time_parts.then(Instant::now);
    let bp = hdr.n_sel >= 64;
    let bt = hdr.n_sel >= 1024;
    for g in 0..hdr.n_groups {
        if hdr.group_sel[g] > 0 {
            scratch.tables[g].build_into(&hdr.code_lens[g], bp, bt, true);
        }
    }
    if let Some(t) = thb0 {
        stats.huff_build_ns += t.elapsed().as_nanos() as u64;
    }

    let td0 = time_parts.then(Instant::now);
    let end_bit = if decode_threads == 1 || certified.len() < 4 {
        let (eb, hit_eob) = decode_certified_slice(&scratch.tables, data, &certified, out_syms)
            .map_err(|e| format!("decode_certified_slice err {:?} on blk {}", e, loc.block_idx))?;
        if !hit_eob {
            return Err(format!("certified slice did not hit EOB on blk {}", loc.block_idx));
        }
        eb
    } else {
        // Split certified runs evenly by symbol weight across `decode_threads` threads!
        let total_w: usize = certified.iter().map(|c| c.target_syms).sum();
        let mut splits = Vec::with_capacity(decode_threads + 1);
        splits.push(0usize);
        let mut acc_w = 0usize;
        let mut next_t = 1usize;
        for (i, cr) in certified.iter().enumerate() {
            acc_w += cr.target_syms;
            if next_t < decode_threads && acc_w * decode_threads >= total_w * next_t {
                if i + 1 < certified.len() && i + 1 > *splits.last().unwrap() {
                    splits.push(i + 1);
                    next_t += 1;
                }
            }
        }
        splits.push(certified.len());
        let tables_ref: &[HuffTable; MAX_GROUPS] = &scratch.tables;
        let cert_ref: &[CertifiedRun] = &certified;
        let parts: Vec<Result<(Vec<u16>, u64, bool), mibz2::ErrorKind>> = std::thread::scope(|s| {
            let handles: Vec<_> = splits
                .windows(2)
                .map(|w| {
                    let slice = &cert_ref[w[0]..w[1]];
                    s.spawn(move || {
                        let est: usize = slice.iter().map(|c| c.target_syms).sum();
                        let mut v = Vec::with_capacity(est);
                        let (eb, eob) = decode_certified_slice(tables_ref, data, slice, &mut v)?;
                        Ok((v, eb, eob))
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        out_syms.clear();
        let mut last_eb = 0u64;
        let mut saw_eob = false;
        for p in parts {
            let (v, eb, eob) =
                p.map_err(|e| format!("parallel decode_certified_slice err {:?}", e))?;
            out_syms.extend_from_slice(&v);
            last_eb = eb;
            if eob {
                saw_eob = true;
                break;
            }
        }
        if !saw_eob {
            return Err(format!("parallel certified slice missed EOB on blk {}", loc.block_idx));
        }
        last_eb
    };
    if let Some(t) = td0 {
        stats.interior_decode_ns += t.elapsed().as_nanos() as u64;
    }
    stats.syms_decoded += out_syms.len();
    Ok(end_bit)
}

fn flush_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    std::hint::black_box(acc);
}

fn percentile_usize(sorted: &[usize], p: f64) -> usize {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

fn median_f64(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.total_cmp(b));
    let n = vals.len();
    if n % 2 == 1 {
        vals[n / 2]
    } else {
        0.5 * (vals[n / 2 - 1] + vals[n / 2])
    }
}

fn cmd_verify(dir: &Path) -> Result<(), String> {
    println!("corpus\tblocks\tsyms\tshipped_ok\tgated_ok\tzc8_cert\tzc8_ok\tfn4_cert\tfn4_ok\tfb8_cert\tfb8_ok\tpar_reduce_ok");
    let mut ref_scratch = ScanScratch::default();
    let mut d_scratch = DissectScratch::default();
    let gated_policy = BuildPolicy::GroupGated {
        pair_sel: 16,
        triple_sel: 128,
        sublut_sel: 8,
    };

    let mut wikidata_bytes = Vec::new();

    for &name in CORPORA {
        let path = dir.join(format!("{}.bz2", name));
        let data = std::fs::read(&path).map_err(|e| format!("read {}: {}", path.display(), e))?;
        if name == "wikidata" {
            wikidata_bytes = data.clone();
        }
        let blocks = index_blocks(&data)?;
        let mut total_syms = 0usize;
        let mut zc8_cert = 0usize;
        let mut fn4_cert = 0usize;
        let mut fb8_cert = 0usize;
        let mut par_reduce_checks = 0usize;

        for loc in &blocks {
            // Ground truth via mibz2::block::read_item_with_scratch.
            let mut br = Bits::at(&data, loc.bit);
            let ref_syms = match block::read_item_with_scratch(
                &mut br,
                loc.level,
                Vec::new(),
                &mut ref_scratch,
            ) {
                Ok(Item::Block(b)) => b.syms,
                _ => return Err(format!("{}: ref failed blk {}", name, loc.block_idx)),
            };
            let ref_end = br.bit_pos();
            total_syms += ref_syms.len();

            // 1. BuildPolicy::Shipped
            let mut s_syms = Vec::new();
            let s_end = match scan_item(
                &data,
                loc.bit,
                loc.level,
                BuildPolicy::Shipped,
                &mut s_syms,
                &mut d_scratch,
                None,
            ) {
                Ok(DissectItem::Block { end_bit, .. }) => end_bit,
                Err(e) => return Err(format!("{}: Shipped err {:?} blk {}", name, e, loc.block_idx)),
                _ => return Err(format!("{}: Shipped unexpected End blk {}", name, loc.block_idx)),
            };
            if s_end != ref_end || s_syms != ref_syms {
                return Err(format!(
                    "{}: Shipped mismatch blk {} (end {} vs {}, len {} vs {})",
                    name,
                    loc.block_idx,
                    s_end,
                    ref_end,
                    s_syms.len(),
                    ref_syms.len()
                ));
            }

            // 2. BuildPolicy::GroupGated
            let mut g_syms = Vec::new();
            let g_end = match scan_item(
                &data,
                loc.bit,
                loc.level,
                gated_policy,
                &mut g_syms,
                &mut d_scratch,
                None,
            ) {
                Ok(DissectItem::Block { end_bit, .. }) => end_bit,
                Err(e) => return Err(format!("{}: GroupGated err {:?} blk {}", name, e, loc.block_idx)),
                _ => return Err(format!("{}: GroupGated unexpected End", name)),
            };
            if g_end != ref_end || g_syms != ref_syms {
                return Err(format!("{}: GroupGated mismatch blk {}", name, loc.block_idx));
            }

            // 3. ZC8 (2T parallel interior decode)
            let mut c_syms = Vec::new();
            let mut st = ClockBreakdown::default();
            let c_end = run_clock_block(
                &data,
                loc,
                ClockKind::Zc8,
                2,
                &mut c_syms,
                &mut d_scratch,
                &mut st,
                false,
            )?;
            if c_end != ref_end || c_syms != ref_syms {
                return Err(format!(
                    "{}: ZC8(2T) mismatch blk {} (end {} vs {}, len {} vs {})",
                    name,
                    loc.block_idx,
                    c_end,
                    ref_end,
                    c_syms.len(),
                    ref_syms.len()
                ));
            }
            zc8_cert += st.blocks_certified;

            // 4. FN4 (2T parallel interior decode)
            let mut st4 = ClockBreakdown::default();
            let c4_end = run_clock_block(
                &data,
                loc,
                ClockKind::Fn4,
                2,
                &mut c_syms,
                &mut d_scratch,
                &mut st4,
                false,
            )?;
            if c4_end != ref_end || c_syms != ref_syms {
                return Err(format!("{}: FN4(2T) mismatch blk {}", name, loc.block_idx));
            }
            fn4_cert += st4.blocks_certified;

            // 5. FB8 (2T parallel interior decode)
            let mut st8 = ClockBreakdown::default();
            let c8_end = run_clock_block(
                &data,
                loc,
                ClockKind::Fb8,
                2,
                &mut c_syms,
                &mut d_scratch,
                &mut st8,
                false,
            )?;
            if c8_end != ref_end || c_syms != ref_syms {
                return Err(format!("{}: FB8(2T) mismatch blk {}", name, loc.block_idx));
            }
            fb8_cert += st8.blocks_certified;

            // 6. Verify associative parallel prefix-scan (2T == 1T) on first 5 large blocks per corpus
            if par_reduce_checks < 5 && loc.end_bit - loc.bit > 16384 {
                if let Ok(Ok(hdr)) = parse_block_header(&data, loc.bit, loc.level) {
                    let g0 = hdr.runs[0].0 as usize;
                    if let Some(q) = HuffQuotient::build(&hdr.code_lens[g0]) {
                        if let Some(z) = Zc8Table::build(&q) {
                            let s_bit = hdr.payload_start_bit;
                            let e_bit = (s_bit + 8192).min(loc.end_bit);
                            let (_a1, p1) = parallel_reduce_zc8(&z, &data, s_bit, e_bit, 1);
                            let (a2, p2) = parallel_reduce_zc8(&z, &data, s_bit, e_bit, 2);
                            // Both end on zero-cut; check exact agreement up to p2 via direct 1T up to p2
                            let (a1_exact, p1_exact) = parallel_reduce_zc8(&z, &data, s_bit, p2, 1);
                            if p1_exact != p2 || a1_exact.next != a2.next || a1_exact.cnt != a2.cnt {
                                return Err(format!(
                                    "{}: ZC8 parallel_reduce 2T != 1T on blk {} (p1={}, p1e={}, p2={})",
                                    name, loc.block_idx, p1, p1_exact, p2
                                ));
                            }
                        }
                        if let Some(fb) = Fb8Table::build(&q) {
                            let sb = hdr.payload_start_bit.div_ceil(8) as usize;
                            let eb = (sb + 2048).min((loc.end_bit / 8) as usize);
                            if eb > sb + 256 {
                                let a1 = fb.reduce_bytes(&data[sb..eb]);
                                let a2 = parallel_reduce_fb8(&fb, &data[sb..eb], 2);
                                if a1.next != a2.next || a1.cnt != a2.cnt {
                                    return Err(format!(
                                        "{}: FB8 parallel_reduce 2T != 1T on blk {}",
                                        name, loc.block_idx
                                    ));
                                }
                            }
                        }
                        par_reduce_checks += 1;
                    }
                }
            }
        }

        println!(
            "{}\t{}\t{}\tPASS\tPASS\t{}/{}\tPASS\t{}/{}\tPASS\t{}/{}\tPASS\tPASS({})",
            name,
            blocks.len(),
            total_syms,
            zc8_cert,
            blocks.len(),
            fn4_cert,
            blocks.len(),
            fb8_cert,
            blocks.len(),
            par_reduce_checks
        );
    }

    let n_mal = malformed::verify_malformed_parity(&wikidata_bytes)?;
    println!("malformed_parity\t{}\tPASS", n_mal);
    Ok(())
}

fn cmd_census(dir: &Path) -> Result<(), String> {
    println!(
        "corpus\tblocks\tactive_tables\tcomplete_pct\traw_nodes_med\tq_med\tq_p95\tq_max\tq_le31_pct\tz_med\tz_p95\tz_max\tz_le15_pct\tcoalesced_runs\tmean_run_syms\tgsel_lt16_pct\tgsel_lt64_pct\tgsel_lt128_pct\tgsel_lt1024_pct"
    );
    for &name in CORPORA {
        let data = std::fs::read(dir.join(format!("{}.bz2", name)))
            .map_err(|e| format!("read {}: {}", name, e))?;
        let blocks = index_blocks(&data)?;

        let mut raw_nodes = Vec::new();
        let mut q_sizes = Vec::new();
        let mut z_sizes = Vec::new();
        let mut complete = 0usize;
        let mut q_le31 = 0usize;
        let mut z_le15 = 0usize;
        let mut total_runs = 0usize;
        let mut total_sel_syms = 0usize;
        let mut gsel_lt16 = 0usize;
        let mut gsel_lt64 = 0usize;
        let mut gsel_lt128 = 0usize;
        let mut gsel_lt1024 = 0usize;

        for loc in &blocks {
            let hdr = match parse_block_header(&data, loc.bit, loc.level) {
                Ok(Ok(h)) => h,
                _ => return Err(format!("{}: header parse fail blk {}", name, loc.block_idx)),
            };
            total_runs += hdr.runs.len();
            for &(_, n) in &hdr.runs {
                total_sel_syms += (n as usize) * GROUP;
            }
            for g in 0..hdr.n_groups {
                let gs = hdr.group_sel[g];
                if gs == 0 {
                    continue;
                }
                if gs < 16 {
                    gsel_lt16 += 1;
                }
                if gs < 64 {
                    gsel_lt64 += 1;
                }
                if gs < 128 {
                    gsel_lt128 += 1;
                }
                if gs < 1024 {
                    gsel_lt1024 += 1;
                }
                let q = HuffQuotient::build(&hdr.code_lens[g])
                    .ok_or_else(|| format!("{}: invalid code blk {} g {}", name, loc.block_idx, g))?;
                raw_nodes.push(q.raw_internal_nodes);
                q_sizes.push(q.q_len);
                z_sizes.push(q.z_states.len());
                if q.is_complete {
                    complete += 1;
                }
                if q.q_len <= 31 {
                    q_le31 += 1;
                }
                if q.z_states.len() <= 15 {
                    z_le15 += 1;
                }
            }
        }
        raw_nodes.sort_unstable();
        q_sizes.sort_unstable();
        z_sizes.sort_unstable();
        let nt = q_sizes.len().max(1);
        println!(
            "{}\t{}\t{}\t{:.2}\t{}\t{}\t{}\t{}\t{:.2}\t{}\t{}\t{}\t{:.2}\t{}\t{:.1}\t{:.2}\t{:.2}\t{:.2}\t{:.2}",
            name,
            blocks.len(),
            q_sizes.len(),
            100.0 * complete as f64 / nt as f64,
            percentile_usize(&raw_nodes, 0.50),
            percentile_usize(&q_sizes, 0.50),
            percentile_usize(&q_sizes, 0.95),
            *q_sizes.last().unwrap_or(&0),
            100.0 * q_le31 as f64 / nt as f64,
            percentile_usize(&z_sizes, 0.50),
            percentile_usize(&z_sizes, 0.95),
            *z_sizes.last().unwrap_or(&0),
            100.0 * z_le15 as f64 / nt as f64,
            total_runs,
            total_sel_syms as f64 / total_runs.max(1) as f64,
            100.0 * gsel_lt16 as f64 / nt as f64,
            100.0 * gsel_lt64 as f64 / nt as f64,
            100.0 * gsel_lt128 as f64 / nt as f64,
            100.0 * gsel_lt1024 as f64 / nt as f64,
        );
    }
    Ok(())
}

fn cmd_substage(dir: &Path) -> Result<(), String> {
    println!(
        "corpus\tblocks\tsyms\ttotal_ms\theader_sel_ms\theader_sel_pct\tcode_lens_ms\tcode_lens_pct\tbuild_lut_ms\tbuild_lut_pct\tdecode_run_ms\tdecode_run_pct\tflush_u16_ms\tflush_u16_pct"
    );
    let mut scratch = DissectScratch::default();
    let mut syms = Vec::new();

    for &name in CORPORA {
        let data = std::fs::read(dir.join(format!("{}.bz2", name)))
            .map_err(|e| format!("read {}: {}", name, e))?;
        let blocks = index_blocks(&data)?;
        // Warmup once
        for loc in &blocks {
            let _ = scan_item(&data, loc.bit, loc.level, BuildPolicy::Shipped, &mut syms, &mut scratch, None);
        }
        // Average over 5 runs for stable stage shares
        let reps = 5u64;
        let mut acc = SubStageTimes::default();
        let mut total_syms = 0usize;
        for _ in 0..reps {
            total_syms = 0;
            for loc in &blocks {
                scan_item(
                    &data,
                    loc.bit,
                    loc.level,
                    BuildPolicy::Shipped,
                    &mut syms,
                    &mut scratch,
                    Some(&mut acc),
                )
                .map_err(|e| format!("{:?}", e))?;
                total_syms += syms.len();
            }
        }
        let h = acc.header_sel_ns as f64 / (reps as f64 * 1e6);
        let c = acc.code_lens_ns as f64 / (reps as f64 * 1e6);
        let b = acc.build_lut_ns as f64 / (reps as f64 * 1e6);
        let d = acc.decode_run_ns as f64 / (reps as f64 * 1e6);
        let f = acc.flush_u16_ns as f64 / (reps as f64 * 1e6);
        let tot = h + c + b + d + f;
        println!(
            "{}\t{}\t{}\t{:.3}\t{:.3}\t{:.2}\t{:.3}\t{:.2}\t{:.3}\t{:.2}\t{:.3}\t{:.2}\t{:.3}\t{:.2}",
            name,
            blocks.len(),
            total_syms,
            tot,
            h,
            100.0 * h / tot,
            c,
            100.0 * c / tot,
            b,
            100.0 * b / tot,
            d,
            100.0 * d / tot,
            f,
            100.0 * f / tot,
        );
    }
    Ok(())
}

fn cmd_bench_bitclock(dir: &Path, rounds: usize, build_tag: &str) -> Result<(), String> {
    let data = std::fs::read(dir.join("wikidata.bz2"))
        .map_err(|e| format!("read wikidata.bz2: {}", e))?;
    let all_blocks = index_blocks(&data)?;
    // Test on ALL 431 Wikidata blocks AND also specifically on the 233 large blocks (>= 1000 syms)
    let large_blocks: Vec<BlockLoc> = all_blocks.iter().filter(|b| b.syms_len >= 1000).cloned().collect();

    println!(
        "build\tcache\tslice\tarm\trounds\tmed_ms\tci_lo_ms\tci_hi_ms\tratio_vs_s0\theader_ms\tquot_ms\tclk_build_ms\tlocate_ms\thuff_build_ms\tdecode_ms\tcert_blks\tfallback_blks"
    );

    let mut scratch = DissectScratch::default();
    let mut syms = Vec::new();
    let mut flush_buf = vec![0u8; 64 * 1024 * 1024];

    let arms: &[(&str, Option<(ClockKind, usize)>)] = &[
        ("S0_shipped_1T", None),
        ("ZC8_clock_only_1T", Some((ClockKind::Zc8, 0))),
        ("ZC8_full_1T", Some((ClockKind::Zc8, 1))),
        ("ZC8_full_2T", Some((ClockKind::Zc8, 2))),
        ("FN4_clock_only_1T", Some((ClockKind::Fn4, 0))),
        ("FN4_full_1T", Some((ClockKind::Fn4, 1))),
        ("FN4_full_2T", Some((ClockKind::Fn4, 2))),
        ("FB8_clock_only_1T", Some((ClockKind::Fb8, 0))),
        ("FB8_full_1T", Some((ClockKind::Fb8, 1))),
        ("FB8_full_2T", Some((ClockKind::Fb8, 2))),
    ];

    for &(cache_tag, cold) in &[("warm", false), ("cold64", true)] {
        for &(slice_tag, blks) in &[("all431", &all_blocks[..]), ("large233", &large_blocks[..])] {
            let mut times_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
            let mut last_bd: Vec<ClockBreakdown> = vec![ClockBreakdown::default(); arms.len()];

            for r in 0..rounds {
                for slot in 0..arms.len() {
                    let ai = if r % 2 == 0 {
                        (slot + r) % arms.len()
                    } else {
                        arms.len() - 1 - ((slot + r) % arms.len())
                    };
                    if cold {
                        flush_l3(&mut flush_buf);
                    }
                    let (_, spec) = arms[ai];
                    let time_parts = r + 1 == rounds;
                    let mut bd = ClockBreakdown::default();
                    let t0 = Instant::now();
                    match spec {
                        None => {
                            let mut checksum = 0usize;
                            for loc in blks {
                                scan_item(
                                    &data,
                                    loc.bit,
                                    loc.level,
                                    BuildPolicy::Shipped,
                                    &mut syms,
                                    &mut scratch,
                                    None,
                                )
                                .map_err(|e| format!("{:?}", e))?;
                                checksum = checksum.wrapping_add(syms.len());
                            }
                            std::hint::black_box(checksum);
                            bd.syms_decoded = checksum;
                        }
                        Some((kind, dec_t)) => {
                            let mut checksum = 0u64;
                            for loc in blks {
                                let eb = run_clock_block(
                                    &data,
                                    loc,
                                    kind,
                                    dec_t,
                                    &mut syms,
                                    &mut scratch,
                                    &mut bd,
                                    time_parts,
                                )?;
                                checksum = checksum.wrapping_add(eb);
                            }
                            std::hint::black_box(checksum);
                        }
                    }
                    let ms = t0.elapsed().as_secs_f64() * 1000.0;
                    times_ms[ai].push(ms);
                    if time_parts {
                        last_bd[ai] = bd;
                    }
                }
            }

            let mut s0_sorted = times_ms[0].clone();
            let s0_med = median_f64(&mut s0_sorted);
            for (ai, &(arm_name, _)) in arms.iter().enumerate() {
                let mut v = times_ms[ai].clone();
                let med = median_f64(&mut v);
                let lo = v[v.len() / 5];
                let hi = v[(v.len() * 4) / 5];
                let bd = last_bd[ai];
                println!(
                    "{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}",
                    build_tag,
                    cache_tag,
                    slice_tag,
                    arm_name,
                    rounds,
                    med,
                    lo,
                    hi,
                    med / s0_med,
                    bd.header_ns as f64 / 1e6,
                    bd.quotient_ns as f64 / 1e6,
                    bd.clock_build_ns as f64 / 1e6,
                    bd.locate_ns as f64 / 1e6,
                    bd.huff_build_ns as f64 / 1e6,
                    bd.interior_decode_ns as f64 / 1e6,
                    bd.blocks_certified,
                    bd.blocks_fallback,
                );
            }
        }
    }

    // Pure associative prefix-scan micro-benchmark (1T vs 2T) on the full 11.85 MB compressed payload
    // using a real Wikidata Huffman table (group 0 of block 0) to isolate raw SIMD pshufb throughput!
    let hdr0 = match parse_block_header(&data, all_blocks[0].bit, all_blocks[0].level) {
        Ok(Ok(h)) => h,
        _ => return Err("hdr0 parse fail".into()),
    };
    let q0 = HuffQuotient::build(&hdr0.code_lens[0]).ok_or("q0 fail")?;
    let zc8_0 = Zc8Table::build(&q0).ok_or("zc8_0 fail")?;
    let fn4_0 = Fn4Table::build(&q0).ok_or("fn4_0 fail")?;
    let fb8_0 = Fb8Table::build(&q0).ok_or("fb8_0 fail")?;
    let payload_slice = &data[4..data.len().min(4 + 4 * 1024 * 1024)]; // 4 MiB slice
    let n_bits = (payload_slice.len() as u64) * 8;
    println!("=== RAW_PREFIX_SCAN_4MIB (build={}) ===", build_tag);
    println!("kernel\tthreads\tmed_ms\tgb_per_s\tns_per_byte");
    for &(kname, t) in &[
        ("ZC8_reduce", 1usize),
        ("ZC8_reduce", 2),
        ("FN4_reduce", 1),
        ("FB8_reduce", 1),
        ("FB8_reduce", 2),
    ] {
        let mut samples = Vec::with_capacity(rounds);
        for _ in 0..rounds {
            let t0 = Instant::now();
            match kname {
                "ZC8_reduce" => {
                    let r = parallel_reduce_zc8(&zc8_0, payload_slice, 0, n_bits, t);
                    std::hint::black_box(r);
                }
                "FN4_reduce" => {
                    let r = fn4_0.reduce_range(payload_slice, 0, n_bits);
                    std::hint::black_box(r);
                }
                "FB8_reduce" => {
                    let r = parallel_reduce_fb8(&fb8_0, payload_slice, t);
                    std::hint::black_box(r);
                }
                _ => unreachable!(),
            }
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        let med = median_f64(&mut samples);
        let gbps = (payload_slice.len() as f64 / 1e9) / (med / 1000.0);
        let ns_b = (med * 1e6) / payload_slice.len() as f64;
        println!("{}\t{}\t{:.3}\t{:.3}\t{:.2}", kname, t, med, gbps, ns_b);
    }

    Ok(())
}

fn cmd_bench_gated(dir: &Path, rounds: usize, build_tag: &str) -> Result<(), String> {
    println!(
        "build\tcache\tcorpus\tarm\trounds\tmed_ms\tratio_vs_s0\tpaired_ci_lo\tpaired_ci_hi\twins"
    );
    let mut ref_scratch = ScanScratch::default();
    let mut d_scratch = DissectScratch::default();
    let mut syms = Vec::new();
    let mut flush_buf = vec![0u8; 64 * 1024 * 1024];

    let arms: &[(&str, Option<BuildPolicy>)] = &[
        ("M0_lib_shipped", None),
        ("S0_shipped", Some(BuildPolicy::Shipped)),
        (
            "G1_p16_t128_s8",
            Some(BuildPolicy::GroupGated {
                pair_sel: 16,
                triple_sel: 128,
                sublut_sel: 8,
            }),
        ),
        (
            "G2_p32_t256_s16",
            Some(BuildPolicy::GroupGated {
                pair_sel: 32,
                triple_sel: 256,
                sublut_sel: 16,
            }),
        ),
        (
            "G3_p64_t512_s32",
            Some(BuildPolicy::GroupGated {
                pair_sel: 64,
                triple_sel: 512,
                sublut_sel: 32,
            }),
        ),
    ];

    for &cname in CORPORA {
        let data = std::fs::read(dir.join(format!("{}.bz2", cname)))
            .map_err(|e| format!("read {}: {}", cname, e))?;
        let blocks = index_blocks(&data)?;

        for &(cache_tag, cold) in &[("warm", false), ("cold64", true)] {
            let mut times: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
            for r in 0..rounds {
                for slot in 0..arms.len() {
                    let ai = if r % 2 == 0 {
                        (slot + r) % arms.len()
                    } else {
                        arms.len() - 1 - ((slot + r) % arms.len())
                    };
                    if cold {
                        flush_l3(&mut flush_buf);
                    }
                    let t0 = Instant::now();
                    let mut checksum = 0usize;
                    match arms[ai].1 {
                        None => {
                            for loc in &blocks {
                                let mut br = Bits::at(&data, loc.bit);
                                match block::read_item_with_scratch(
                                    &mut br,
                                    loc.level,
                                    std::mem::take(&mut syms),
                                    &mut ref_scratch,
                                ) {
                                    Ok(Item::Block(b)) => {
                                        checksum = checksum.wrapping_add(b.syms.len());
                                        syms = b.syms;
                                    }
                                    _ => return Err("M0_lib err".into()),
                                }
                            }
                        }
                        Some(pol) => {
                            for loc in &blocks {
                                scan_item(
                                    &data,
                                    loc.bit,
                                    loc.level,
                                    pol,
                                    &mut syms,
                                    &mut d_scratch,
                                    None,
                                )
                                .map_err(|e| format!("{:?}", e))?;
                                checksum = checksum.wrapping_add(syms.len());
                            }
                        }
                    }
                    std::hint::black_box(checksum);
                    times[ai].push(t0.elapsed().as_secs_f64() * 1000.0);
                }
            }

            // Paired ratios vs S0_shipped (index 1)
            for (ai, &(arm_name, _)) in arms.iter().enumerate() {
                let mut v = times[ai].clone();
                let med = median_f64(&mut v);
                let mut ratios: Vec<f64> = times[ai]
                    .iter()
                    .zip(&times[1])
                    .map(|(&a, &b)| a / b)
                    .collect();
                let wins = ratios.iter().filter(|&&x| x < 1.0).count();
                let r_med = median_f64(&mut ratios);
                let lo = ratios[ratios.len() / 5];
                let hi = ratios[(ratios.len() * 4) / 5];
                println!(
                    "{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{}/{}",
                    build_tag, cache_tag, cname, arm_name, rounds, med, r_med, lo, hi, wins, rounds
                );
            }
        }
    }
    Ok(())
}

fn cmd_callgrind_target(dir: &Path, arm: &str) -> Result<(), String> {
    let data = std::fs::read(dir.join("wikidata.bz2"))
        .map_err(|e| format!("read wikidata.bz2: {}", e))?;
    let blocks = index_blocks(&data)?;
    // Deterministic 20-block slice (first 20 large Wikidata blocks: ~2.3M symbols, ~1.1 MB compressed)
    let slice: Vec<BlockLoc> = blocks
        .into_iter()
        .filter(|b| b.syms_len >= 1000)
        .take(20)
        .collect();
    let mut scratch = DissectScratch::default();
    let mut syms = Vec::new();
    let mut bd = ClockBreakdown::default();
    let gated = BuildPolicy::GroupGated {
        pair_sel: 16,
        triple_sel: 128,
        sublut_sel: 8,
    };

    let mut checksum = 0u64;
    for loc in &slice {
        match arm {
            "s0" => {
                if let Ok(DissectItem::Block { end_bit, .. }) =
                    scan_item(&data, loc.bit, loc.level, BuildPolicy::Shipped, &mut syms, &mut scratch, None)
                {
                    checksum = checksum.wrapping_add(end_bit);
                }
            }
            "sgated" => {
                if let Ok(DissectItem::Block { end_bit, .. }) =
                    scan_item(&data, loc.bit, loc.level, gated, &mut syms, &mut scratch, None)
                {
                    checksum = checksum.wrapping_add(end_bit);
                }
            }
            "zc8_clock" => {
                checksum = checksum.wrapping_add(run_clock_block(
                    &data,
                    loc,
                    ClockKind::Zc8,
                    0,
                    &mut syms,
                    &mut scratch,
                    &mut bd,
                    false,
                )?);
            }
            "zc8_full" => {
                checksum = checksum.wrapping_add(run_clock_block(
                    &data,
                    loc,
                    ClockKind::Zc8,
                    1,
                    &mut syms,
                    &mut scratch,
                    &mut bd,
                    false,
                )?);
            }
            "fn4_clock" => {
                checksum = checksum.wrapping_add(run_clock_block(
                    &data,
                    loc,
                    ClockKind::Fn4,
                    0,
                    &mut syms,
                    &mut scratch,
                    &mut bd,
                    false,
                )?);
            }
            "fn4_full" => {
                checksum = checksum.wrapping_add(run_clock_block(
                    &data,
                    loc,
                    ClockKind::Fn4,
                    1,
                    &mut syms,
                    &mut scratch,
                    &mut bd,
                    false,
                )?);
            }
            "fb8_clock" => {
                checksum = checksum.wrapping_add(run_clock_block(
                    &data,
                    loc,
                    ClockKind::Fb8,
                    0,
                    &mut syms,
                    &mut scratch,
                    &mut bd,
                    false,
                )?);
            }
            "fb8_full" => {
                checksum = checksum.wrapping_add(run_clock_block(
                    &data,
                    loc,
                    ClockKind::Fb8,
                    1,
                    &mut syms,
                    &mut scratch,
                    &mut bd,
                    false,
                )?);
            }
            other => return Err(format!("unknown callgrind arm: {}", other)),
        }
    }
    println!("arm={} blocks={} checksum={}", arm, slice.len(), checksum);
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "Usage:\n  {} verify <corpus_dir>\n  {} census <corpus_dir>\n  {} substage <corpus_dir>\n  {} bench-bitclock <corpus_dir> <rounds> <build_tag>\n  {} bench-gated <corpus_dir> <rounds> <build_tag>\n  {} callgrind-target <corpus_dir> <arm>",
            args[0], args[0], args[0], args[0], args[0], args[0]
        );
        std::process::exit(2);
    }
    let cmd = args[1].as_str();
    let dir = Path::new(&args[2]);
    let res = match cmd {
        "verify" => cmd_verify(dir),
        "census" => cmd_census(dir),
        "substage" => cmd_substage(dir),
        "bench-bitclock" => {
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(11);
            let tag = args.get(4).map(|s| s.as_str()).unwrap_or("default");
            cmd_bench_bitclock(dir, rounds, tag)
        }
        "bench-gated" => {
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(11);
            let tag = args.get(4).map(|s| s.as_str()).unwrap_or("default");
            cmd_bench_gated(dir, rounds, tag)
        }
        "callgrind-target" => {
            let arm = args.get(3).map(|s| s.as_str()).unwrap_or("s0");
            cmd_callgrind_target(dir, arm)
        }
        _ => Err(format!("unknown command: {}", cmd)),
    };
    if let Err(e) = res {
        eprintln!("ERROR: {}", e);
        std::process::exit(1);
    }
}
