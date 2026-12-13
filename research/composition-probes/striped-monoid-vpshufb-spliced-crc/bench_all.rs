//! Complete reproducible verification benchmark and structural analysis for
//! `decoder-composition--striped-monoid-vpshufb-spliced-crc`.
//!
//! Uses actual decoder-derived pieces from pinned `corpora/wikidata.bz2` (431 blocks,
//! 209,700,196 expanded bytes):
//!   Part 1 (W1): #3103 Priority-N (3,992,660 pieces) across Natural, Stable, and Row layouts
//!   Part 2 (Crossover): Controlled piece-length sweep (L = 1..127) for AVX2 vpshufb vs CLMUL vs table
//!   Part 3 (W2): #3102 Deferred-placement (12,068 pieces, 233 changed blocks, Original + Alternate orders)
//!   Part 4 (W3 + Q.III): Persistent III untrimmed weighted-vertex algebraic CRC + header-only selector co-design

#[path = "../island-loans-i9/cursor.rs"]
mod cursor;
#[path = "../deferred-placement/fold.rs"]
mod fold;
#[path = "../island-loans-i9/lap.rs"]
mod lap;
#[path = "../deferred-placement/layout.rs"]
mod layout;
#[path = "../deferred-placement/price.rs"]
mod price;
#[path = "../deferred-placement/priority.rs"]
mod priority;
#[path = "../island-loans-i9/tape.rs"]
mod tape;

mod crc_kernels;

use crc_kernels::*;
use fold::Fold;
use mibz2::{bits::Bits, block::Symbols, crc, Kernels};
use std::time::Instant;

/// Expand a single trimmed piece `raw_slice` under bzip2 RLE1 (no 5-byte edit crosses boundaries).
fn expand_rle1_piece(raw_slice: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    let n = raw_slice.len();
    while i < n {
        if i + 4 < n
            && raw_slice[i] == raw_slice[i + 1]
            && raw_slice[i] == raw_slice[i + 2]
            && raw_slice[i] == raw_slice[i + 3]
        {
            let ch = raw_slice[i];
            let cnt = raw_slice[i + 4] as usize;
            out.extend_from_slice(&[ch, ch, ch, ch]);
            out.resize(out.len() + cnt, ch);
            i += 5;
        } else {
            out.push(raw_slice[i]);
            i += 1;
        }
    }
}

/// Persistent III exact weighted-vertex chain acceptance (`2026-12-12-1652-inverse-relocation.md`):
/// D = Psi^4 union I(aaaa) cyclic candidates; ignore first 4 raw bytes; link each remaining
/// candidate to nearest remaining actual candidate within <= 4 LF steps behind (disjoint chains);
/// start each chain with acceptance and accept again whenever distance from last acceptance >= 5.
fn persistent_iii_accepted_counts(raw: &[u8]) -> (Vec<usize>, usize, usize) {
    let n = raw.len();
    if n < 5 {
        return (Vec::new(), 0, 0);
    }
    // Cyclic candidate set D: raw[(t-4)..t] all equal, ignoring t < 4.
    let mut is_cand = vec![false; n];
    let mut cands = Vec::new();
    for t in 4..n {
        let a = raw[t - 4];
        if raw[t - 3] == a && raw[t - 2] == a && raw[t - 1] == a {
            is_cand[t] = true;
            cands.push(t);
        }
    }
    // Disjoint chains: look at most 4 steps behind each candidate; link to nearest candidate.
    // Because we scan in increasing raw index t, each chain's root has no candidate in (t-4..t).
    let mut accepted = Vec::new();
    let mut last_acc: Option<usize> = None;
    let mut chains = 0usize;
    for &t in &cands {
        let linked = (1..=4).any(|d| t >= 4 + d && is_cand[t - d]);
        if !linked {
            chains += 1;
            accepted.push(t);
            last_acc = Some(t);
        } else if let Some(la) = last_acc {
            if t - la >= 5 {
                accepted.push(t);
                last_acc = Some(t);
            }
        }
    }
    (accepted, cands.len(), chains)
}

struct RenderedBlock {
    crc: u32,
    buf: Vec<u8>,
    offsets: Vec<usize>,
    order: Vec<u16>,
    order_alt: Vec<u16>,
}

struct RawBlockInfo {
    crc: u32,
    raw: Vec<u8>,
    selected_links: Vec<bool>, // selected_links[t] = incoming link to text pos t bought by active selectors
    row_at_text: Vec<u32>,
    edits: Vec<usize>,
    // For header-only selector policy experiments:
    table_h: Vec<u32>,
    sel_which: Vec<u8>,
    run_sel_idx: Vec<u16>, // selector index (j / 50) for each raw row in L order, mapped to text order
}

/// Re-extract header selector tables and per-text-step selector indices for Q.III co-design.
fn extract_header_and_link_selectors(
    data: &[u8],
    block_bit_base: u64,
    b: &Symbols,
    raw: &[u8],
) -> (Vec<u32>, Vec<u8>, Vec<u16>, Vec<u32>) {
    let mut br = Bits::at(data, block_bit_base);
    assert_eq!(br.bits(24), 0x314159);
    assert_eq!(br.bits(24), 0x265359);
    assert_eq!(br.bits(32), b.crc);
    assert!(!br.bit());
    assert_eq!(br.bits(24), b.orig_ptr);
    let flags = br.bits(16);
    let mut alphabet = 0;
    for _ in 0..flags.count_ones() {
        alphabet += br.bits(16).count_ones();
    }
    let tables = br.bits(3) as usize;
    let n_sel = br.bits(15) as usize;
    let mut front: Vec<u8> = (0..tables as u8).collect();
    let mut which = Vec::with_capacity(n_sel);
    for _ in 0..n_sel {
        let mut i = 0;
        while br.bit() {
            i += 1;
        }
        front[..=i].rotate_right(1);
        which.push(front[0]);
    }
    let mut h = vec![0u32; tables];
    for weight in &mut h {
        let mut len = br.bits(5);
        for j in 0..alphabet + 2 {
            while br.bit() {
                if br.bit() {
                    len -= 1;
                } else {
                    len += 1;
                }
            }
            if j < 2 {
                *weight += 1u32 << (20 - len);
            }
        }
    }
    // Map each L-row to its selector index j / 50, then walk Psi to text order.
    let mut l = Vec::new();
    let mut counts = [0u32; 256];
    mibz2::mtf::mtf(b, &mut l, &mut counts, Kernels::detect()).unwrap();
    let mut sel_of_row = Vec::with_capacity(l.len());
    let mut factor = 1usize;
    for (j, &s) in b.syms[..b.syms.len() - 1].iter().enumerate() {
        let width = if s < 2 { (s as usize + 1) * factor } else { 1 };
        sel_of_row.resize(sel_of_row.len() + width, (j / 50) as u16);
        factor = if s < 2 { factor * 2 } else { 1 };
    }
    let mut head = 0u32;
    for c in &mut counts {
        let prev = *c;
        *c = head;
        head += prev;
    }
    let mut psi = vec![0u32; l.len()];
    for (i, &a) in l.iter().enumerate() {
        let v = &mut counts[a as usize];
        psi[*v as usize] = i as u32;
        *v += 1;
    }
    let mut x = b.orig_ptr as usize;
    let mut sel_of_text = Vec::with_capacity(l.len());
    let mut row_at_text = Vec::with_capacity(l.len());
    for (i, &letter) in raw.iter().enumerate() {
        row_at_text.push(x as u32);
        sel_of_text.push(if i == 0 { u16::MAX } else { sel_of_row[x] });
        x = psi[x] as usize;
        assert_eq!(l[x], letter);
    }
    (h, which, sel_of_text, row_at_text)
}

fn stats_ms(mut times: Vec<f64>) -> (f64, f64, f64) {
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = times.len();
    let med = times[n / 2];
    let q1 = times[n / 4];
    let q3 = times[(3 * n) / 4];
    (med, q3 - q1, times[0])
}

fn time_rounds<F: FnMut()>(warmup: usize, rounds: usize, mut f: F) -> Vec<f64> {
    for _ in 0..warmup {
        f();
    }
    let mut out = Vec::with_capacity(rounds);
    for _ in 0..rounds {
        let t0 = Instant::now();
        f();
        out.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    out
}

fn build_rendered_blocks_from_spans(
    raw_blocks: &[RawBlockInfo],
    spans_per_block: &[Vec<(std::ops::Range<usize>, Option<u32>)>],
    storage: priority::Storage,
) -> Vec<RenderedBlock> {
    let mut out_blocks = Vec::with_capacity(raw_blocks.len());
    for (rb, entries) in raw_blocks.iter().zip(spans_per_block.iter()) {
        let mut ids: Vec<usize> = (0..entries.len()).collect();
        match storage {
            priority::Storage::Natural => {}
            priority::Storage::Stable => ids.sort_by_key(|&i| entries[i].1.is_none()),
            priority::Storage::Row => ids.sort_by_key(|&i| entries[i].1.unwrap_or(u32::MAX)),
        }
        let mut order = vec![0u16; ids.len()];
        let mut buf = Vec::with_capacity(rb.raw.len() + 4096);
        let mut offsets = Vec::with_capacity(ids.len() + 1);
        offsets.push(0);
        for (phys, &orig) in ids.iter().enumerate() {
            order[orig] = phys as u16;
            expand_rle1_piece(&rb.raw[entries[orig].0.clone()], &mut buf);
            offsets.push(buf.len());
        }
        out_blocks.push(RenderedBlock {
            crc: rb.crc,
            buf,
            offsets,
            order,
            order_alt: Vec::new(),
        });
    }
    out_blocks
}

fn select_spans_from_active(
    raw: &[u8],
    edits: &[usize],
    sel_of_text: &[u16],
    row_at_text: &[u32],
    active: &[bool],
    min_raw: usize,
    trim_edits: bool,
    snap_64: bool,
) -> (Vec<(std::ops::Range<usize>, Option<u32>)>, Vec<(usize, bool)>) {
    let mut entries = Vec::new();
    let (mut start, mut unpaid) = (0usize, 0usize);
    let n = raw.len();
    for stop in 1..=n {
        if stop < n && sel_of_text[stop] != u16::MAX && active[sel_of_text[stop] as usize] {
            continue;
        }
        if stop - start >= min_raw {
            let (mut lo, mut hi) = if trim_edits {
                let crossing = |k: usize| {
                    edits
                        .get(edits.partition_point(|&c| c < k))
                        .copied()
                        .filter(|&c| c - 4 < k)
                };
                let lo = crossing(start).map_or(start, |c| c + 1);
                let hi = crossing(stop).map_or(stop, |c| c - 4);
                (lo, hi)
            } else {
                (start, stop)
            };
            if snap_64 && hi > lo {
                // Snap early piece expanded length down to a multiple of 64 bytes by trimming raw end
                // (avoiding crossing any edit at the new `hi`).
                let mut exp = hi - lo;
                let mut ei = edits.partition_point(|&c| c < lo);
                while ei < edits.len() && edits[ei] < hi {
                    exp = (exp as isize + raw[edits[ei]] as isize - 1) as usize;
                    ei += 1;
                }
                let excess = exp % 64;
                if exp >= 64 && excess > 0 && hi - lo > excess {
                    // Only snap when no count edit lies in the trimmed suffix [hi - excess .. hi]
                    let cand_hi = hi - excess;
                    let has_edit_in_tail = edits
                        .get(edits.partition_point(|&c| c < cand_hi.saturating_sub(4)))
                        .copied()
                        .map_or(false, |c| c < hi && c >= cand_hi.saturating_sub(4));
                    if !has_edit_in_tail && cand_hi - lo >= min_raw {
                        hi = cand_hi;
                    }
                }
            }
            if hi > lo && hi - lo >= min_raw {
                if lo > unpaid {
                    entries.push((unpaid..lo, None));
                }
                entries.push((lo..hi, Some(row_at_text[lo])));
                unpaid = hi;
            }
        }
        start = stop;
    }
    if unpaid < n {
        entries.push((unpaid..n, None));
    }
    let mut count = 0usize;
    let mut expanded = Vec::with_capacity(entries.len());
    for (span, key) in &entries {
        let mut size = span.len() as isize;
        while count < edits.len() && edits[count] < span.end {
            size += raw[edits[count]] as isize - 1;
            count += 1;
        }
        expanded.push((size as usize, key.is_some()));
    }
    (entries, expanded)
}

fn main() {
    let data = std::fs::read("corpora/wikidata.bz2").expect("corpora/wikidata.bz2 missing");
    let k_detect = Kernels::detect();
    let mut raw_blocks: Vec<RawBlockInfo> = Vec::with_capacity(431);
    let mut stream_ends: Vec<(usize, u32)> = Vec::new();
    let mut p_totals = priority::Totals::default();
    let mut w1_spans_per_block: Vec<Vec<(std::ops::Range<usize>, Option<u32>)>> =
        Vec::with_capacity(431);

    // Scan wikidata.bz2 once to extract all 431 blocks, Priority-N partitions, and header data
    let mut pos = 0usize;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 4], b"BZh9");
        let mut br = Bits::at(&data, 8 * (pos as u64 + 4));
        let mut syms = Vec::new();
        loop {
            let base = br.bit_pos();
            match mibz2::block::read_item(&mut br, 9, syms).unwrap() {
                mibz2::block::Item::Block(b) => {
                    let l = lap::Lap::new(&b);
                    let edits = cursor::Cursor::classify(&l.bytes);
                    let (table_h, sel_which, sel_of_text, row_at_text) =
                        extract_header_and_link_selectors(&data, base, &b, &l.bytes);

                    // Compute Priority-N active mask (exact match to priority.rs)
                    let n_sel = sel_which.len();
                    let mut order: Vec<usize> = (0..n_sel).collect();
                    order.sort_by_key(|&i| {
                        let score = 3 * table_h[sel_which[i] as usize]
                            + table_h[sel_which[i.saturating_sub(1)] as usize]
                            + table_h[sel_which[(i + 1).min(n_sel - 1)] as usize];
                        (std::cmp::Reverse(score), i)
                    });
                    let mut active = vec![false; n_sel];
                    for &i in &order[..n_sel / 2] {
                        active[i] = true;
                    }
                    let d = priority::Partition::select(&b, &active, &l.bytes, &mut p_totals);
                    let (entries, expanded) = select_spans_from_active(
                        &l.bytes,
                        &edits,
                        &sel_of_text,
                        &row_at_text,
                        &active,
                        32,
                        true,
                        false,
                    );
                    assert_eq!(expanded, d.expanded, "exact Priority-N reproduction");
                    let selected_links: Vec<bool> = sel_of_text
                        .iter()
                        .map(|&s| s != u16::MAX && active[s as usize])
                        .collect();
                    w1_spans_per_block.push(entries);
                    raw_blocks.push(RawBlockInfo {
                        crc: b.crc,
                        raw: l.bytes,
                        selected_links,
                        row_at_text,
                        edits,
                        table_h,
                        sel_which,
                        run_sel_idx: sel_of_text,
                    });
                    syms = b.syms;
                    syms.clear();
                }
                mibz2::block::Item::End(crc) => {
                    stream_ends.push((raw_blocks.len(), crc));
                    break;
                }
            }
        }
        pos = br.bit_pos().div_ceil(8) as usize;
    }

    assert_eq!(raw_blocks.len(), 431);
    assert_eq!(
        (
            p_totals.selectors,
            p_totals.picked,
            p_totals.links,
            p_totals.mass,
            p_totals.spans,
            p_totals.kept,
            p_totals.pieces,
        ),
        (501448, 250613, 185062748, 125153425, 2162434, 2162394, 3992660)
    );
    println!("=== CORPUS & PRIORITY-N CENSUS VERIFIED (EXACT MATCH TO #3103) ===");
    println!(
        "blocks={} selectors={} picked={} links={} raw_spans={} kept_early={} total_pieces={} trimmed={} crc_short(<128)={} short_bytes={}",
        raw_blocks.len(),
        p_totals.selectors,
        p_totals.picked,
        p_totals.links,
        p_totals.spans,
        p_totals.kept,
        p_totals.pieces,
        p_totals.trimmed,
        p_totals.crc_short,
        p_totals.short_bytes
    );

    // =========================================================================
    // PART 1: Workload W1 (#3103 Priority-N, 3,992,660 pieces)
    // =========================================================================
    println!("\n=== PART 1: WORKLOAD W1 (#3103 PRIORITY-N, 3,992,660 PIECES) ===");

    // Piece length histogram
    {
        let mut bins = [(0usize, 0usize); 8]; // (count, bytes)
        let labels = [
            "0 B",
            "1..12 B",
            "13..16 B",
            "17..31 B",
            "32..63 B",
            "64..127 B",
            "128..255 B",
            ">=256 B",
        ];
        let mut max_pieces_in_blk = 0usize;
        let mut total_bytes = 0usize;
        for (rb, entries) in raw_blocks.iter().zip(w1_spans_per_block.iter()) {
            max_pieces_in_blk = max_pieces_in_blk.max(entries.len());
            let mut ei = 0usize;
            for (span, _) in entries {
                let mut sz = span.len() as isize;
                while ei < rb.edits.len() && rb.edits[ei] < span.end {
                    sz += rb.raw[rb.edits[ei]] as isize - 1;
                    ei += 1;
                }
                let l = sz as usize;
                total_bytes += l;
                let b = match l {
                    0 => 0,
                    1..=12 => 1,
                    13..=16 => 2,
                    17..=31 => 3,
                    32..=63 => 4,
                    64..=127 => 5,
                    128..=255 => 6,
                    _ => 7,
                };
                bins[b].0 += 1;
                bins[b].1 += l;
            }
        }
        assert_eq!(total_bytes, 209_700_196);
        println!("max_pieces_per_block={max_pieces_in_blk} total_expanded_bytes={total_bytes}");
        println!("length_bin\tpieces\tpct_pieces\tbytes\tpct_bytes");
        for (lbl, &(cnt, by)) in labels.iter().zip(bins.iter()) {
            println!(
                "{lbl}\t{cnt}\t{:.2}%\t{by}\t{:.2}%",
                100.0 * cnt as f64 / p_totals.pieces as f64,
                100.0 * by as f64 / total_bytes as f64
            );
        }
    }

    let check_stream_crcs = |got: &[u32]| {
        let mut prev = 0usize;
        for &(end_blk, want_combined) in &stream_ends {
            let mut comb = 0u32;
            for &c in &got[prev..end_blk] {
                comb = comb.rotate_left(1) ^ c;
            }
            assert_eq!(comb, want_combined, "stream combined CRC mismatch");
            prev = end_blk;
        }
    };

    let rounds = 7usize;
    let warmup = 1usize;

    // Benchmark B0 whole-block floor + Natural, Stable, Row layouts one at a time (low peak RSS)
    let mut b0_med_ms = 0.0f64;
    let mut ref_folds_w1: Vec<u64> = Vec::new();
    for &(layout_name, storage) in &[
        ("Natural", priority::Storage::Natural),
        ("Stable", priority::Storage::Stable),
        ("Row", priority::Storage::Row),
    ] {
        let blocks = build_rendered_blocks_from_spans(&raw_blocks, &w1_spans_per_block, storage);
        println!("\n--- W1 Layout: {layout_name} (431 blocks, 3,992,660 pieces, 209.70 MB) ---");

        // Compute reference whole-block CRC + Fold on Natural
        if matches!(storage, priority::Storage::Natural) {
            ref_folds_w1 = blocks
                .iter()
                .map(|blk| {
                    let mut f = Fold::default();
                    f.feed(&blk.buf);
                    f.finish()
                })
                .collect();
            let mut got = vec![0u32; blocks.len()];
            let t_b0 = time_rounds(warmup, rounds, || {
                for (i, blk) in blocks.iter().enumerate() {
                    got[i] = crc::crc32(&blk.buf, k_detect);
                    assert_eq!(got[i], blk.crc);
                }
            });
            check_stream_crcs(&got);
            let (med, iqr, min) = stats_ms(t_b0);
            b0_med_ms = med;
            println!(
                "ARM\tmedian_ms\tiqr_ms\tmin_ms\tvs_B0\tns_per_B\tGB_per_s"
            );
            println!(
                "B0_whole_block_clmul\t{med:.3}\t{iqr:.3}\t{min:.3}\t1.000x\t{:.4}\t{:.2}",
                med * 1e6 / 209_700_196.0,
                209_700_196.0 / (med * 1e6)
            );
        } else {
            println!("ARM\tmedian_ms\tiqr_ms\tmin_ms\tvs_B0\tvs_B1\tns_per_B\tGB_per_s");
        }

        // B1: per-piece update_with (#3103 baseline)
        let mut got = vec![0u32; blocks.len()];
        let t_b1 = time_rounds(warmup, rounds, || {
            for (i, blk) in blocks.iter().enumerate() {
                got[i] = verify_b1_per_piece(&blk.buf, &blk.offsets, &blk.order, k_detect);
                assert_eq!(got[i], blk.crc);
            }
        });
        check_stream_crcs(&got);
        let (b1_med, b1_iqr, b1_min) = stats_ms(t_b1);
        println!(
            "B1_per_piece_update_with\t{b1_med:.3}\t{b1_iqr:.3}\t{b1_min:.3}\t{:.3}x\t1.000x\t{:.4}\t{:.2}",
            b1_med / b0_med_ms,
            b1_med * 1e6 / 209_700_196.0,
            209_700_196.0 / (b1_med * 1e6)
        );

        // B2: serial clmul + Barrett combine (dead-end #120 baseline)
        let mut d32 = Vec::with_capacity(65536);
        let t_b2 = time_rounds(warmup, rounds, || {
            for (i, blk) in blocks.iter().enumerate() {
                got[i] = verify_b2_serial(&blk.buf, &blk.offsets, &blk.order, &mut d32);
                assert_eq!(got[i], blk.crc);
            }
        });
        check_stream_crcs(&got);
        let (b2_med, b2_iqr, b2_min) = stats_ms(t_b2);
        println!(
            "B2_serial_clmul_barrett\t{b2_med:.3}\t{b2_iqr:.3}\t{b2_min:.3}\t{:.3}x\t{:.3}x\t{:.4}\t{:.2}",
            b2_med / b0_med_ms,
            b2_med / b1_med,
            b2_med * 1e6 / 209_700_196.0,
            209_700_196.0 / (b2_med * 1e6)
        );

        // M1a: closed-96bit-striped-horner-monoid (2-stage physical -> logical) + stage breakdown
        let mut d96 = Vec::with_capacity(65536);
        let mut s1_times = Vec::with_capacity(rounds);
        let mut s2_times = Vec::with_capacity(rounds);
        let mut m1a_times = Vec::with_capacity(rounds);
        for r in 0..(warmup + rounds) {
            let mut s1_ns = 0.0f64;
            let mut s2_ns = 0.0f64;
            let t0 = Instant::now();
            for (i, blk) in blocks.iter().enumerate() {
                let ta = Instant::now();
                unsafe {
                    m1_extract_physical_digests(&blk.buf, &blk.offsets, &mut d96);
                }
                let tb = Instant::now();
                got[i] = unsafe { m1_compose_striped_96(&d96, &blk.order, false) };
                let tc = Instant::now();
                assert_eq!(got[i], blk.crc);
                s1_ns += tb.duration_since(ta).as_secs_f64() * 1e3;
                s2_ns += tc.duration_since(tb).as_secs_f64() * 1e3;
            }
            let tot = t0.elapsed().as_secs_f64() * 1e3;
            if r >= warmup {
                m1a_times.push(tot);
                s1_times.push(s1_ns);
                s2_times.push(s2_ns);
            }
        }
        check_stream_crcs(&got);
        let (m1a_med, m1a_iqr, m1a_min) = stats_ms(m1a_times);
        let (s1_med, _, _) = stats_ms(s1_times);
        let (s2_med, _, _) = stats_ms(s2_times);
        println!(
            "M1a_closed96_striped8\t{m1a_med:.3}\t{m1a_iqr:.3}\t{m1a_min:.3}\t{:.3}x\t{:.3}x\t{:.4}\t{:.2}\t(stage1_phys={s1_med:.2}ms stage2_compose={s2_med:.2}ms)",
            m1a_med / b0_med_ms,
            m1a_med / b1_med,
            m1a_med * 1e6 / 209_700_196.0,
            209_700_196.0 / (m1a_med * 1e6)
        );

        // M1b: 1-stage fused natural-order 8-way striped Horner
        if matches!(storage, priority::Storage::Natural) {
            let t_m1b = time_rounds(warmup, rounds, || {
                for (i, blk) in blocks.iter().enumerate() {
                    got[i] = verify_m1b_natural(&blk.buf, &blk.offsets);
                    assert_eq!(got[i], blk.crc);
                }
            });
            check_stream_crcs(&got);
            let (med, iqr, min) = stats_ms(t_m1b);
            println!(
                "M1b_closed96_natural_1pass\t{med:.3}\t{iqr:.3}\t{min:.3}\t{:.3}x\t{:.3}x\t{:.4}\t{:.2}",
                med / b0_med_ms,
                med / b1_med,
                med * 1e6 / 209_700_196.0,
                209_700_196.0 / (med * 1e6)
            );
        }

        // M2: pure-AVX2 32-way byte-transposed vpshufb (on Row layout at cutoffs 32, 64, 128)
        if matches!(storage, priority::Storage::Row) {
            let mut sids = Vec::with_capacity(65536);
            for &cutoff in &[32usize, 64, 128] {
                let t_m2 = time_rounds(warmup, rounds, || {
                    for (i, blk) in blocks.iter().enumerate() {
                        got[i] = verify_m2_vpshufb(
                            &blk.buf,
                            &blk.offsets,
                            &blk.order,
                            cutoff,
                            &mut d96,
                            &mut sids,
                        );
                        assert_eq!(got[i], blk.crc);
                    }
                });
                check_stream_crcs(&got);
                let (med, iqr, min) = stats_ms(t_m2);
                println!(
                    "M2_avx2_32way_vpshufb_c{cutoff}\t{med:.3}\t{iqr:.3}\t{min:.3}\t{:.3}x\t{:.3}x\t{:.4}\t{:.2}",
                    med / b0_med_ms,
                    med / b1_med,
                    med * 1e6 / 209_700_196.0,
                    209_700_196.0 / (med * 1e6)
                );
            }
        }

        // M3: register-spliced zero-copy 4-lane 64B PCLMULQDQ
        let t_m3 = time_rounds(warmup, rounds, || {
            for (i, blk) in blocks.iter().enumerate() {
                let (c, _) = verify_m3_spliced::<false>(&blk.buf, &blk.offsets, &blk.order);
                got[i] = c;
                assert_eq!(got[i], blk.crc);
            }
        });
        check_stream_crcs(&got);
        let (m3_med, m3_iqr, m3_min) = stats_ms(t_m3);
        println!(
            "M3_reg_spliced_4lane\t{m3_med:.3}\t{m3_iqr:.3}\t{m3_min:.3}\t{:.3}x\t{:.3}x\t{:.4}\t{:.2}",
            m3_med / b0_med_ms,
            m3_med / b1_med,
            m3_med * 1e6 / 209_700_196.0,
            209_700_196.0 / (m3_med * 1e6)
        );

        // B3 (separate update_with + Fold) vs M3-Fused (spliced 4-lane CRC + Fold in one pass)
        let t_b3 = time_rounds(warmup, rounds, || {
            for (i, blk) in blocks.iter().enumerate() {
                let mut s = !0u32;
                let mut f = Fold::default();
                for &idx in &blk.order {
                    let p = idx as usize;
                    let slice = &blk.buf[blk.offsets[p]..blk.offsets[p + 1]];
                    s = crc::update_with(s, slice, k_detect);
                    f.feed(slice);
                }
                assert_eq!(!s, blk.crc);
                assert_eq!(f.finish(), ref_folds_w1[i]);
            }
        });
        let (b3_med, b3_iqr, b3_min) = stats_ms(t_b3);
        let t_m3f = time_rounds(warmup, rounds, || {
            for (i, blk) in blocks.iter().enumerate() {
                let (c, fv) = verify_m3_spliced::<true>(&blk.buf, &blk.offsets, &blk.order);
                assert_eq!(c, blk.crc);
                assert_eq!(fv, ref_folds_w1[i]);
            }
        });
        let (m3f_med, m3f_iqr, m3f_min) = stats_ms(t_m3f);
        println!(
            "B3_update_with_plus_Fold\t{b3_med:.3}\t{b3_iqr:.3}\t{b3_min:.3}\t{:.3}x\t1.000x\t{:.4}\t{:.2}",
            b3_med / b0_med_ms,
            b3_med * 1e6 / 209_700_196.0,
            209_700_196.0 / (b3_med * 1e6)
        );
        println!(
            "M3_fused_spliced_crc_Fold\t{m3f_med:.3}\t{m3f_iqr:.3}\t{m3f_min:.3}\t{:.3}x\t{:.3}x(vsB3)\t{:.4}\t{:.2}",
            m3f_med / b0_med_ms,
            m3f_med / b3_med,
            m3f_med * 1e6 / 209_700_196.0,
            209_700_196.0 / (m3f_med * 1e6)
        );
    }

    // =========================================================================
    // PART 2: Controlled Piece-Length Crossover Sweep (L = 1..127)
    // =========================================================================
    println!("\n=== PART 2: PIECE-LENGTH CROSSOVER SWEEP (32,768 PIECES PER LENGTH L) ===");
    println!("len_B\ttable_ns_per_B\tclmul96_ns_per_B\tvpshufb32_ns_per_B\tvpshufb_vs_table\tvpshufb_vs_clmul");
    {
        let n_pcs = 32768usize;
        let max_len = 128usize;
        let mut x = 0x1234_5678_9abc_def1u64;
        let payload: Vec<u8> = (0..(n_pcs * max_len + 64))
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x as u8
            })
            .collect();
        let mut ptrs = [std::ptr::null::<u8>(); 32];
        let mut crcs = [0u32; 32];
        for &len in &[1usize, 2, 4, 8, 12, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 127] {
            let total_b = (n_pcs * len) as f64;
            let mut sink_t = 0u32;
            let t_tbl = stats_ms(time_rounds(1, 5, || {
                let mut acc = 0u32;
                for i in 0..n_pcs {
                    acc ^= crc::update(0, &payload[i * len..(i + 1) * len]);
                }
                sink_t = acc;
            }))
            .0;
            let mut sink_c = 0u32;
            let t_clm = stats_ms(time_rounds(1, 5, || {
                let mut acc = 0u32;
                unsafe {
                    for i in 0..n_pcs {
                        let p = fold_piece_in_buf_96(&payload, i * len, (i + 1) * len);
                        acc ^= reduce_128_with_x32(p);
                    }
                }
                sink_c = acc;
            }))
            .0;
            let mut sink_v = 0u32;
            let t_vps = stats_ms(time_rounds(1, 5, || {
                let mut acc = 0u32;
                unsafe {
                    let base = payload.as_ptr();
                    for b in (0..n_pcs).step_by(32) {
                        for j in 0..32 {
                            ptrs[j] = base.add((b + j) * len);
                        }
                        avx2_32way_vpshufb_uniform(&ptrs, len, &mut crcs);
                        for j in 0..32 {
                            acc ^= crcs[j];
                        }
                    }
                }
                sink_v = acc;
            }))
            .0;
            assert_eq!(sink_t, sink_c, "crossover clmul exact len={len}");
            assert_eq!(sink_t, sink_v, "crossover vpshufb exact len={len}");
            let r_tbl = t_tbl * 1e6 / total_b;
            let r_clm = t_clm * 1e6 / total_b;
            let r_vps = t_vps * 1e6 / total_b;
            println!(
                "{len}\t{r_tbl:.4}\t{r_clm:.4}\t{r_vps:.4}\t{:.3}x\t{:.3}x",
                r_vps / r_tbl,
                r_vps / r_clm
            );
        }
    }

    // =========================================================================
    // PART 3: Workload W2 (#3102 Deferred Placement, 233 changed blocks, 2 orders)
    // =========================================================================
    println!("\n=== PART 3: WORKLOAD W2 (#3102 DEFERRED PLACEMENT, 12,068 PIECES, TWO ORDERS) ===");
    {
        let choices = layout::selections();
        let mut w2_blocks: Vec<RenderedBlock> = Vec::with_capacity(431);
        let mut id = 0usize;
        let mut w2_pieces = 0usize;
        lap::scan(
            &data,
            |b| {
                let (l, partition) = layout::Pieces::from(b, &choices[id]);
                let spelling = partition.spelling(&l, b.crc);
                let mut out = Vec::new();
                let mut offsets = Vec::new();
                spelling.render(&mut out, &mut offsets);
                let count = offsets.len() - 1;
                if count > 1 {
                    w2_pieces += count;
                }
                w2_blocks.push(RenderedBlock {
                    crc: b.crc,
                    buf: out,
                    offsets,
                    order: partition.order[0],
                    order_alt: partition.order[1],
                });
                id += 1;
            },
            |_| {},
        );
        assert_eq!((id, w2_pieces), (431, 12068));

        // Verify exact Fold parity for both Original and Alternate orders
        let mut ref_folds = [[0u64; 2]; 431];
        let mut total_folds = [0u64; 2];
        let mut distinct_folds = 0usize;
        for (i, blk) in w2_blocks.iter().enumerate() {
            for side in 0..2 {
                let ord = if side == 0 { &blk.order } else { &blk.order_alt };
                let mut f = Fold::default();
                let mut s = !0u32;
                for &idx in ord {
                    let p = idx as usize;
                    let sl = &blk.buf[blk.offsets[p]..blk.offsets[p + 1]];
                    s = crc::update_with(s, sl, k_detect);
                    f.feed(sl);
                }
                assert_eq!(!s, blk.crc);
                let fv = f.finish();
                ref_folds[i][side] = fv;
                total_folds[side] = total_folds[side].wrapping_add(fv);
            }
            if ref_folds[i][0] != ref_folds[i][1] {
                distinct_folds += 1;
            }
        }
        assert_eq!(total_folds[0].wrapping_mul(4), 2207528678264994632);
        assert_eq!(distinct_folds, 233);
        println!(
            "W2 verified: 431 blocks, {w2_pieces} pieces in 233 changed blocks, distinct_folds={distinct_folds}, fold0*4={}",
            total_folds[0].wrapping_mul(4)
        );
        println!("ARM\tmedian_ms\tiqr_ms\tmin_ms\tvs_B0_1order\tnotes");

        // B1 (both orders)
        let t_b1_2 = time_rounds(warmup, rounds, || {
            for blk in &w2_blocks {
                assert_eq!(verify_b1_per_piece(&blk.buf, &blk.offsets, &blk.order, k_detect), blk.crc);
                assert_eq!(verify_b1_per_piece(&blk.buf, &blk.offsets, &blk.order_alt, k_detect), blk.crc);
            }
        });
        let (b1_2, b1_2_iqr, b1_2_min) = stats_ms(t_b1_2);
        println!(
            "B1_per_piece_2orders\t{b1_2:.3}\t{b1_2_iqr:.3}\t{b1_2_min:.3}\t{:.3}x\t2 full scans via update_with",
            b1_2 / b0_med_ms
        );

        // M1c: pre-placement 1 physical digest pass + 2 striped Horner compositions!
        let mut d96 = Vec::with_capacity(256);
        let mut s1_t = Vec::with_capacity(rounds);
        let mut o0_t = Vec::with_capacity(rounds);
        let mut o1_t = Vec::with_capacity(rounds);
        let mut tot_t = Vec::with_capacity(rounds);
        for r in 0..(warmup + rounds) {
            let (mut a_ms, mut b_ms, mut c_ms) = (0.0, 0.0, 0.0);
            let t_all = Instant::now();
            for blk in &w2_blocks {
                let t0 = Instant::now();
                unsafe {
                    m1_extract_physical_digests(&blk.buf, &blk.offsets, &mut d96);
                }
                let t1 = Instant::now();
                let c0 = unsafe { m1_compose_striped_96(&d96, &blk.order, false) };
                let t2 = Instant::now();
                let c1 = unsafe { m1_compose_striped_96(&d96, &blk.order_alt, false) };
                let t3 = Instant::now();
                assert_eq!(c0, blk.crc);
                assert_eq!(c1, blk.crc);
                a_ms += t1.duration_since(t0).as_secs_f64() * 1e3;
                b_ms += t2.duration_since(t1).as_secs_f64() * 1e3;
                c_ms += t3.duration_since(t2).as_secs_f64() * 1e3;
            }
            let tot = t_all.elapsed().as_secs_f64() * 1e3;
            if r >= warmup {
                tot_t.push(tot);
                s1_t.push(a_ms);
                o0_t.push(b_ms);
                o1_t.push(c_ms);
            }
        }
        let (m1c_med, m1c_iqr, m1c_min) = stats_ms(tot_t);
        let (m1c_s1, _, _) = stats_ms(s1_t);
        let (m1c_o0, _, _) = stats_ms(o0_t);
        let (m1c_o1, _, _) = stats_ms(o1_t);
        println!(
            "M1c_preplacement_2orders\t{m1c_med:.3}\t{m1c_iqr:.3}\t{m1c_min:.3}\t{:.3}x\tphys={m1c_s1:.2}ms orig_compose={m1c_o0:.3}ms alt_compose={m1c_o1:.3}ms (2nd_order={:.4}x B0)",
            m1c_med / b0_med_ms,
            m1c_o1 / b0_med_ms
        );

        // B3 (update_with + Fold, both orders) vs M3-Fused (both orders)
        let t_b3_2 = time_rounds(warmup, rounds, || {
            for (i, blk) in w2_blocks.iter().enumerate() {
                for side in 0..2 {
                    let ord = if side == 0 { &blk.order } else { &blk.order_alt };
                    let mut s = !0u32;
                    let mut f = Fold::default();
                    for &idx in ord {
                        let p = idx as usize;
                        let sl = &blk.buf[blk.offsets[p]..blk.offsets[p + 1]];
                        s = crc::update_with(s, sl, k_detect);
                        f.feed(sl);
                    }
                    assert_eq!(!s, blk.crc);
                    assert_eq!(f.finish(), ref_folds[i][side]);
                }
            }
        });
        let (b3_2, b3_2_iqr, b3_2_min) = stats_ms(t_b3_2);
        let t_m3f_2 = time_rounds(warmup, rounds, || {
            for (i, blk) in w2_blocks.iter().enumerate() {
                let (c0, f0) = verify_m3_spliced::<true>(&blk.buf, &blk.offsets, &blk.order);
                let (c1, f1) = verify_m3_spliced::<true>(&blk.buf, &blk.offsets, &blk.order_alt);
                assert_eq!((c0, c1), (blk.crc, blk.crc));
                assert_eq!((f0, f1), (ref_folds[i][0], ref_folds[i][1]));
            }
        });
        let (m3f_2, m3f_2_iqr, m3f_2_min) = stats_ms(t_m3f_2);
        println!(
            "B3_update_with_Fold_2orders\t{b3_2:.3}\t{b3_2_iqr:.3}\t{b3_2_min:.3}\t{:.3}x\tseparate update_with + Fold x2",
            b3_2 / b0_med_ms
        );
        println!(
            "M3_fused_crc_Fold_2orders\t{m3f_2:.3}\t{m3f_2_iqr:.3}\t{m3f_2_min:.3}\t{:.3}x\t{:.3}x vs B3 (fused CRC+Fold x2)",
            m3f_2 / b0_med_ms,
            m3f_2 / b3_2
        );
    }

    // =========================================================================
    // PART 4A: Workload W3 (Persistent III Untrimmed Weighted Vertices)
    // =========================================================================
    println!("\n=== PART 4A: WORKLOAD W3 (PERSISTENT III UNTRIMMED WEIGHTED VERTICES) ===");
    {
        let mut total_counts = 0usize;
        let mut total_cands = 0usize;
        let mut total_chains = 0usize;
        let mut untrimmed_spans_per_block = Vec::with_capacity(431);
        let mut counts_per_piece_block: Vec<Vec<(usize, usize, Vec<usize>)>> =
            Vec::with_capacity(431);
        let mut order_per_block: Vec<Vec<u16>> = Vec::with_capacity(431);

        let mut total_early_untrimmed = 0usize;
        let mut total_pieces_untrimmed = 0usize;
        let mut pieces_with_counts = 0usize;
        let mut count_at_piece_start = 0usize;
        let mut zero_net_delta_counts = 0usize;
        let mut total_raw_early_bytes = 0usize;

        for rb in &raw_blocks {
            let (acc, n_cands, n_chains) = persistent_iii_accepted_counts(&rb.raw);
            assert_eq!(acc, rb.edits, "Persistent III chain rule must match RLE1 edits");
            total_counts += acc.len();
            total_cands += n_cands;
            total_chains += n_chains;

            // Untrimmed Priority-N spans >= 32 raw bytes (trim_edits = false!)
            let mut active_dummy = Vec::new();
            // Build entries directly from rb.selected_links without trimming!
            let mut entries = Vec::new();
            let (mut start, mut unpaid) = (0usize, 0usize);
            let n = rb.raw.len();
            for stop in 1..=n {
                if stop < n && rb.selected_links[stop] {
                    continue;
                }
                if stop - start >= 32 {
                    if start > unpaid {
                        entries.push((unpaid..start, None));
                    }
                    entries.push((start..stop, Some(rb.row_at_text[start])));
                    total_early_untrimmed += 1;
                    total_raw_early_bytes += stop - start;
                    unpaid = stop;
                }
                start = stop;
            }
            if unpaid < n {
                entries.push((unpaid..n, None));
            }
            let _ = &mut active_dummy;
            total_pieces_untrimmed += entries.len();

            // Sort into physical Row order (same as Storage::Row)
            let mut ids: Vec<usize> = (0..entries.len()).collect();
            ids.sort_by_key(|&i| entries[i].1.unwrap_or(u32::MAX));
            let mut order = vec![0u16; ids.len()];
            let mut phys_pieces = Vec::with_capacity(ids.len());
            for (phys, &orig) in ids.iter().enumerate() {
                order[orig] = phys as u16;
                let span = &entries[orig].0;
                let lo = acc.partition_point(|&c| c < span.start);
                let hi = acc.partition_point(|&c| c < span.end);
                let p_counts: Vec<usize> = acc[lo..hi].to_vec();
                if !p_counts.is_empty() {
                    pieces_with_counts += 1;
                    if p_counts[0] == span.start {
                        count_at_piece_start += 1;
                    }
                    for &c in &p_counts {
                        if rb.raw[c] == 1 {
                            zero_net_delta_counts += 1;
                        }
                    }
                }
                phys_pieces.push((span.start, span.end, p_counts));
            }
            untrimmed_spans_per_block.push(entries);
            counts_per_piece_block.push(phys_pieces);
            order_per_block.push(order);
        }
        assert_eq!(total_early_untrimmed, 2_162_434);
        assert_eq!(total_raw_early_bytes, 125_153_425);
        println!(
            "W3 Persistent III exact: accepted_counts={total_counts} cands={total_cands} chains={total_chains} untrimmed_early_spans={total_early_untrimmed} (0 dropped, 0 trimmed bytes vs #3103's 40 dropped / 1,863 B lost!)"
        );
        println!(
            "W3 pieces={total_pieces_untrimmed} pieces_with_counts={pieces_with_counts} count_at_piece_start={count_at_piece_start} zero_net_delta_counts={zero_net_delta_counts}"
        );

        // Time M4: direct pre-expansion algebraic CRC from RAW untrimmed pieces + sparse count vertices!
        let mut d96 = Vec::with_capacity(65536);
        let mut got = vec![0u32; 431];
        let t_m4 = time_rounds(warmup, rounds, || {
            for i in 0..431 {
                let raw = &raw_blocks[i].raw;
                let phys_pieces = &counts_per_piece_block[i];
                d96.clear();
                unsafe {
                    for (s, e, pc) in phys_pieces {
                        d96.push(fold_weighted_raw_piece_96(raw, *s, *e, pc));
                    }
                    got[i] = m1_compose_striped_96(&d96, &order_per_block[i], false);
                }
                assert_eq!(got[i], raw_blocks[i].crc);
            }
        });
        check_stream_crcs(&got);
        let (m4_med, m4_iqr, m4_min) = stats_ms(t_m4);
        println!(
            "M4_weighted_raw_run_poly\t{m4_med:.3} ms (iqr={m4_iqr:.3}, min={m4_min:.3}) = {:.3}x B0 ({:.4} ns/B, {:.2} GB/s) -- ZERO expansion buffer, ZERO trimmed bytes!",
            m4_med / b0_med_ms,
            m4_med * 1e6 / 209_700_196.0,
            209_700_196.0 / (m4_med * 1e6)
        );
    }

    // =========================================================================
    // PART 4B: #3103 Question III Header-Only Selector & Cut-Boundary Co-Design
    // =========================================================================
    println!("\n=== PART 4B: #3103 Q.III HEADER-ONLY SELECTOR & CUT CO-DESIGN (50% SELECTOR BUDGET) ===");
    println!("policy\tearly_B\tearly_pct\ttotal_pieces\tlt128_pieces\tlt128_pct\t#3103_lookups\thindsight_50pct_lb\tB1_row_ms\tM1a_row_ms\tM3_row_ms");

    #[derive(Clone, Copy)]
    enum Policy {
        PriorityN,
        ContiguousFirstHalf,
        BestContiguousWindow,
        Chunked(usize),
        PriorityNSnap64,
        PriorityNMin128,
    }
    let policies = [
        ("Priority-N (baseline)", Policy::PriorityN),
        ("Contiguous-First-Half", Policy::ContiguousFirstHalf),
        ("Best-Contiguous-Window", Policy::BestContiguousWindow),
        ("Chunked-16-by-H", Policy::Chunked(16)),
        ("Chunked-64-by-H", Policy::Chunked(64)),
        ("Chunked-256-by-H", Policy::Chunked(256)),
        ("Priority-N + 64B-Snap", Policy::PriorityNSnap64),
        ("Priority-N + Min128", Policy::PriorityNMin128),
    ];

    for &(name, pol) in &policies {
        let mut policy_spans = Vec::with_capacity(431);
        let mut early_b = 0usize;
        let mut total_pcs = 0usize;
        let mut lt128_pcs = 0usize;
        let mut tbl_lookups = 0usize;
        let mut best_p1q2 = 0i64;
        for rb in &raw_blocks {
            let n_sel = rb.sel_which.len();
            let budget = n_sel / 2;
            let mut active = vec![false; n_sel];
            let (min_raw, snap64) = match pol {
                Policy::PriorityN | Policy::PriorityNSnap64 | Policy::PriorityNMin128 => {
                    let mut ord: Vec<usize> = (0..n_sel).collect();
                    ord.sort_by_key(|&i| {
                        let s = 3 * rb.table_h[rb.sel_which[i] as usize]
                            + rb.table_h[rb.sel_which[i.saturating_sub(1)] as usize]
                            + rb.table_h[rb.sel_which[(i + 1).min(n_sel - 1)] as usize];
                        (std::cmp::Reverse(s), i)
                    });
                    for &i in &ord[..budget] {
                        active[i] = true;
                    }
                    match pol {
                        Policy::PriorityNSnap64 => (32, true),
                        Policy::PriorityNMin128 => (128, false),
                        _ => (32, false),
                    }
                }
                Policy::ContiguousFirstHalf => {
                    for i in 0..budget {
                        active[i] = true;
                    }
                    (32, false)
                }
                Policy::BestContiguousWindow => {
                    if budget > 0 {
                        let mut cur: u64 = (0..budget)
                            .map(|i| rb.table_h[rb.sel_which[i] as usize] as u64)
                            .sum();
                        let mut best_sum = cur;
                        let mut best_start = 0usize;
                        for s in 1..=(n_sel - budget) {
                            cur += rb.table_h[rb.sel_which[s + budget - 1] as usize] as u64;
                            cur -= rb.table_h[rb.sel_which[s - 1] as usize] as u64;
                            if cur > best_sum {
                                best_sum = cur;
                                best_start = s;
                            }
                        }
                        for i in best_start..best_start + budget {
                            active[i] = true;
                        }
                    }
                    (32, false)
                }
                Policy::Chunked(c_sz) => {
                    let n_chunks = n_sel.div_ceil(c_sz);
                    let mut chunks: Vec<(u64, usize)> = (0..n_chunks)
                        .map(|ci| {
                            let s = ci * c_sz;
                            let e = (s + c_sz).min(n_sel);
                            let sum: u64 = (s..e)
                                .map(|i| rb.table_h[rb.sel_which[i] as usize] as u64)
                                .sum();
                            (sum, ci)
                        })
                        .collect();
                    chunks.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
                    let mut left = budget;
                    for &(_, ci) in &chunks {
                        if left == 0 {
                            break;
                        }
                        let s = ci * c_sz;
                        let e = (s + c_sz).min(n_sel);
                        let take = (e - s).min(left);
                        for i in s..s + take {
                            active[i] = true;
                        }
                        left -= take;
                    }
                    (32, false)
                }
            };
            let (entries, expanded) = select_spans_from_active(
                &rb.raw,
                &rb.edits,
                &rb.run_sel_idx,
                &rb.row_at_text,
                &active,
                min_raw,
                true,
                snap64,
            );
            for &(sz, is_early) in &expanded {
                if is_early {
                    early_b += sz;
                }
                if sz < 128 {
                    lt128_pcs += 1;
                }
                tbl_lookups += price::table(sz);
            }
            total_pcs += expanded.len();
            best_p1q2 += price::best(&expanded, 1, 2);
            policy_spans.push(entries);
        }
        let lb_50 = 2 * 104_850_098i64 - best_p1q2;

        // Measure actual Row-layout verification wall time under B1, M1a, and M3 (3 rounds after 1 warmup)
        let blocks =
            build_rendered_blocks_from_spans(&raw_blocks, &policy_spans, priority::Storage::Row);
        let b1_ms = stats_ms(time_rounds(1, 3, || {
            for blk in &blocks {
                assert_eq!(
                    verify_b1_per_piece(&blk.buf, &blk.offsets, &blk.order, k_detect),
                    blk.crc
                );
            }
        }))
        .0;
        let mut d96 = Vec::with_capacity(65536);
        let m1_ms = stats_ms(time_rounds(1, 3, || {
            for blk in &blocks {
                assert_eq!(
                    verify_m1_physical(&blk.buf, &blk.offsets, &blk.order, &mut d96),
                    blk.crc
                );
            }
        }))
        .0;
        let m3_ms = stats_ms(time_rounds(1, 3, || {
            for blk in &blocks {
                let (c, _) = verify_m3_spliced::<false>(&blk.buf, &blk.offsets, &blk.order);
                assert_eq!(c, blk.crc);
            }
        }))
        .0;
        println!(
            "{name}\t{early_b}\t{:.2}%\t{total_pcs}\t{lt128_pcs}\t{:.1}%\t{tbl_lookups}\t{lb_50}\t{b1_ms:.2}\t{m1_ms:.2}\t{m3_ms:.2}",
            100.0 * early_b as f64 / 209_700_196.0,
            100.0 * lt128_pcs as f64 / total_pcs as f64
        );
    }
}
