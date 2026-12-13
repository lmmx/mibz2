//! Full exactness verification, census, and paired timing benchmark for collective
//! verification of fragmented decompression on all 431 blocks of pinned `corpora/wikidata.bz2`.
//!
//! Uses actual decoder-derived partitions from #3103 (`priority.rs`) and #3102 (`layout.rs`),
//! charging all suffix-distance acquisition, digest/bucket traffic, and composition work.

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
mod collect;

use collect::{
    compose_digests_horner, compute_early_digests, compute_piece_digests,
    crc_early_digest_late_direct, crc_l1_stitch_4k, crc_live_lane_64b, crc_phys_bdr,
    crc_phys_bdr_batch4, fused_l1_stitch_4k_fold_crc, fused_live_lane_fold_crc,
    fused_phys_bdr_fold_crc, piece_digest_padded, BdrScratch, ShiftTables,
};
use cursor::Cursor;
use fold::Fold;
use mibz2::{crc, Kernels};
use std::time::Instant;
use tape::Tape;

fn thread_cpu_ns() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") {
        if let Some(first) = s.split_whitespace().next() {
            if let Ok(ns) = first.parse::<u64>() {
                return ns;
            }
        }
    }
    0
}

/// Expand raw BWT-inverted bytes `raw` via bzip2 RLE1 (exact match to Cursor::classify + direct).
fn expand_rle1_piece(raw: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    while i < raw.len() {
        let a = raw[i];
        out.push(a);
        if i + 3 < raw.len() && raw[i + 1] == a && raw[i + 2] == a && raw[i + 3] == a {
            out.push(a);
            out.push(a);
            out.push(a);
            let cnt = raw[i + 4] as usize;
            out.resize(out.len() + cnt, a);
            i += 5;
        } else {
            i += 1;
        }
    }
}

struct FragBlock {
    crc: u32,
    total_len: usize,
    /// Physical buffer with 16 bytes of zero padding at the end (safe SIMD tail reads).
    buf_padded: Vec<u8>,
    /// Physical piece boundaries (`offsets.len() == m + 1`, `offsets[m] == total_len`).
    offsets: Vec<usize>,
    /// Logical traversal order(s): `order[0]` is original; `order[1]` (if non-empty) is alternate.
    order: [Vec<u16>; 2],
    /// True for early pieces in Priority-N (indexed by physical piece id).
    is_early: Vec<bool>,
    /// Logical whole-block contiguous reference buffer (only populated for C0 / F0).
    logical: Vec<u8>,
    /// Exact whole-block Fold checksum(s) for each logical order.
    expected_fold: [u64; 2],
}

fn reference_fold(x: &[u8]) -> u64 {
    let mut sum = 0u64;
    for w in x.chunks(8) {
        let value = if w.len() == 8 {
            u64::from_le_bytes(w.try_into().unwrap())
        } else {
            w.iter().map(|&b| u64::from(b)).sum()
        };
        sum = sum.wrapping_add(value);
    }
    sum
}

/// Build Priority-N fragmented blocks for a given physical storage layout (`Natural`, `Stable`, `Row`).
fn build_priority_blocks(
    data: &[u8],
    storage: priority::Storage,
    keep_logical: bool,
) -> (Vec<FragBlock>, Vec<u32>, priority::Totals) {
    let mut blocks = Vec::with_capacity(431);
    let mut stream_crcs = Vec::new();
    let mut totals = priority::Totals::default();
    let k = Kernels::detect();
    priority::scan(
        data,
        |b, active| {
            let l = lap::Lap::new(b);
            let part = priority::Partition::select(b, active, &l.bytes, &mut totals);
            let pieces = part.layout(storage);
            let m = pieces.spans.len();
            let order0 = pieces.order[0].clone();
            // Map logical early flag (`part.expanded[log_i].1`) to physical piece index.
            let mut is_early = vec![false; m];
            for (log_i, &phys_u16) in order0.iter().enumerate() {
                is_early[phys_u16 as usize] = part.expanded[log_i].1;
            }
            let mut buf = Vec::with_capacity(l.bytes.len() + 64);
            let mut offsets = Vec::with_capacity(m + 1);
            offsets.push(0);
            for span in &pieces.spans {
                expand_rle1_piece(&l.bytes[span.clone()], &mut buf);
                offsets.push(buf.len());
            }
            let total_len = buf.len();
            // Build contiguous logical output for verification & C0 control
            let mut logical = Vec::with_capacity(total_len);
            for &idx in &order0 {
                let i = idx as usize;
                logical.extend_from_slice(&buf[offsets[i]..offsets[i + 1]]);
            }
            assert_eq!(logical.len(), total_len);
            assert_eq!(crc::crc32(&logical, k), b.crc);
            let expected_fold0 = reference_fold(&logical);
            // Append 16-byte non-zero sentinel padding to verify no out-of-piece reads leak!
            buf.resize(total_len + 16, 0xA5);
            blocks.push(FragBlock {
                crc: b.crc,
                total_len,
                buf_padded: buf,
                offsets,
                order: [order0, Vec::new()],
                is_early,
                logical: if keep_logical { logical } else { Vec::new() },
                expected_fold: [expected_fold0, 0],
            });
        },
        |end_crc| stream_crcs.push(end_crc),
    );
    (blocks, stream_crcs, totals)
}

/// Real `Spelling::render` program with accessible `raw_counts` and `ends` for render-fused timing.
struct RenderProgram {
    crc: u32,
    tape: Tape,
    cursor: Cursor,
    raw_counts: Vec<u32>,
    ends: Vec<u32>,
    order: [Vec<u16>; 2],
    expected_fold: [u64; 2],
}

impl RenderProgram {
    fn from_pieces(pieces: &layout::Pieces, lap: &lap::Lap, crc_val: u32) -> Self {
        let mut supply = lap::Lap {
            bytes: Vec::with_capacity(lap.bytes.len()),
            widths: Vec::with_capacity(lap.widths.len()),
        };
        let mut stops = Vec::new();
        let mut ends = Vec::new();
        for span in &pieces.spans {
            let chunk = &lap.bytes[span.clone()];
            let base = supply.bytes.len();
            stops.extend(Cursor::classify(chunk).into_iter().map(|i| base + i));
            supply.bytes.extend_from_slice(chunk);
            supply.widths.extend_from_slice(&lap.widths[span.clone()]);
            ends.push(supply.bytes.len() as u32);
        }
        let mut tape = Tape::from(&supply, 2, crc_val);
        let cursor = Cursor::attach(&mut tape, &stops);
        let raw_counts = stops.into_iter().map(|n| n as u32).collect();
        Self {
            crc: crc_val,
            tape,
            cursor,
            raw_counts,
            ends,
            order: pieces.order.clone(),
            expected_fold: [0, 0],
        }
    }

    /// Standard unfused render (identical to `Spelling::render` in #3102 `layout.rs`),
    /// preserving the 16+ byte trailing red zone for SIMD tail reads.
    fn render_unfused(&self, out: &mut Vec<u8>, offsets: &mut Vec<usize>) -> usize {
        self.cursor.direct(&self.tape, out);
        let total = out.len();
        offsets.clear();
        offsets.push(0);
        let mut count = 0;
        let mut delta = 0isize;
        for &end in &self.ends {
            while count < self.raw_counts.len() && self.raw_counts[count] < end {
                let (_, i) = self.cursor.stops[count];
                delta += isize::from(self.tape.pool[i as usize]) - 1;
                count += 1;
            }
            offsets.push((end as isize + delta).try_into().unwrap());
        }
        debug_assert_eq!(offsets.last().copied(), Some(total));
        out.resize(total + 16, 0);
        total
    }

    /// Render-Fused piece digesting: executes the exact same `Cursor::direct` emission,
    /// digesting completed pieces in ~16 KiB L1-hot windows as they are written to `out`,
    /// BEFORE they are evicted from L1d!
    fn render_fused_digests(
        &self,
        out: &mut Vec<u8>,
        offsets: &mut Vec<usize>,
        digests: &mut Vec<u32>,
    ) -> usize {
        // Compute expanded piece offsets upfront (tiny O(m + stops) sweep over metadata only)
        offsets.clear();
        offsets.push(0);
        let mut count = 0;
        let mut delta = 0isize;
        for &end in &self.ends {
            while count < self.raw_counts.len() && self.raw_counts[count] < end {
                let (_, i) = self.cursor.stops[count];
                delta += isize::from(self.tape.pool[i as usize]) - 1;
                count += 1;
            }
            offsets.push((end as isize + delta).try_into().unwrap());
        }
        let total = *offsets.last().unwrap();
        let m = self.ends.len();
        digests.resize(m, 0);
        out.resize(total + 32, 0);

        // Execute Cursor::direct emission while digesting newly completed pieces in L1-hot batches
        const L1_TILE: usize = 16 * 1024;
        let ops = &self.tape.ops;
        let pool = &self.tape.pool;
        let mut x = 0usize;
        let mut op_i = 0usize;
        let mut stop_i = 0usize;
        let mut next_piece = 0usize;
        let mut tile_end = L1_TILE;

        let flush_ready = |written: usize,
                           next_p: &mut usize,
                           out_buf: &[u8],
                           offs: &[usize],
                           digs: &mut [u32]| {
            while *next_p < m && offs[*next_p + 1] <= written {
                let st = offs[*next_p];
                let ln = offs[*next_p + 1] - st;
                digs[*next_p] = piece_digest_padded(out_buf, st, ln);
                *next_p += 1;
            }
        };

        while op_i < ops.len() || stop_i < self.cursor.stops.len() {
            let stop_op = if stop_i < self.cursor.stops.len() {
                self.cursor.stops[stop_i].0 as usize
            } else {
                ops.len()
            };
            while op_i < stop_op {
                let op = ops[op_i];
                let p = (op >> 6) as usize;
                out[x..x + 32].copy_from_slice(&pool[p..p + 32]);
                x += (op & 63) as usize;
                op_i += 1;
                if x >= tile_end {
                    flush_ready(x, &mut next_piece, out, offsets, digests);
                    tile_end = x + L1_TILE;
                }
            }
            if stop_i < self.cursor.stops.len() {
                let (_, offset) = self.cursor.stops[stop_i];
                let byte = out[x - 1];
                let n = pool[offset as usize] as usize;
                out[x..x + n].fill(byte);
                x += n;
                stop_i += 1;
                if x >= tile_end {
                    flush_ready(x, &mut next_piece, out, offsets, digests);
                    tile_end = x + L1_TILE;
                }
            }
        }
        debug_assert_eq!(x, total);
        flush_ready(total, &mut next_piece, out, offsets, digests);
        debug_assert_eq!(next_piece, m);
        total
    }
}

fn build_witness_blocks(data: &[u8]) -> (Vec<FragBlock>, Vec<RenderProgram>, Vec<u32>) {
    let choices = layout::selections();
    let mut blocks = Vec::with_capacity(431);
    let mut programs = Vec::with_capacity(431);
    let mut stream_crcs = Vec::new();
    let k = Kernels::detect();
    let mut id = 0usize;
    lap::scan(
        data,
        |b| {
            let (l, part) = layout::Pieces::from(b, &choices[id]);
            let mut prog = RenderProgram::from_pieces(&part, &l, b.crc);
            let mut out = Vec::new();
            let mut offsets = Vec::new();
            let total_len = prog.render_unfused(&mut out, &mut offsets);
            let mut logical0 = Vec::with_capacity(total_len);
            let mut logical1 = Vec::with_capacity(total_len);
            for &idx in &part.order[0] {
                let i = idx as usize;
                logical0.extend_from_slice(&out[offsets[i]..offsets[i + 1]]);
            }
            for &idx in &part.order[1] {
                let i = idx as usize;
                logical1.extend_from_slice(&out[offsets[i]..offsets[i + 1]]);
            }
            assert_eq!(crc::crc32(&logical0, k), b.crc);
            assert_eq!(crc::crc32(&logical1, k), b.crc);
            let f0 = reference_fold(&logical0);
            let f1 = reference_fold(&logical1);
            prog.expected_fold = [f0, f1];
            let m = offsets.len() - 1;
            blocks.push(FragBlock {
                crc: b.crc,
                total_len,
                buf_padded: out,
                offsets,
                order: part.order.clone(),
                is_early: vec![true; m],
                logical: logical0,
                expected_fold: [f0, f1],
            });
            programs.push(prog);
            id += 1;
        },
        |end_crc| stream_crcs.push(end_crc),
    );
    (blocks, programs, stream_crcs)
}

fn print_census(label: &str, blocks: &[FragBlock]) {
    let mut hist_cnt = [0usize; 7];
    let mut hist_bytes = [0usize; 7];
    let mut adj = 0usize;
    let mut total_pieces = 0usize;
    let mut total_bytes = 0usize;
    let mut table_lookups = 0usize;
    let mut whole_lookups = 0usize;
    let mut early_pieces = 0usize;
    let mut early_bytes = 0usize;
    let mut max_block_bytes = 0usize;
    let mut max_block_pieces = 0usize;

    for blk in blocks {
        let m = blk.order[0].len();
        total_pieces += m;
        total_bytes += blk.total_len;
        whole_lookups += price::table(blk.total_len);
        max_block_bytes = max_block_bytes.max(blk.total_len);
        max_block_pieces = max_block_pieces.max(m);
        let mut prev: Option<usize> = None;
        for &idx in &blk.order[0] {
            let i = idx as usize;
            if prev == Some(i) {
                adj += 1;
            }
            prev = Some(i + 1);
            let n = blk.offsets[i + 1] - blk.offsets[i];
            if blk.is_early[i] {
                early_pieces += 1;
                early_bytes += n;
            }
            table_lookups += price::table(n);
            let b = match n {
                0..=16 => 0,
                17..=32 => 1,
                33..=64 => 2,
                65..=127 => 3,
                128..=255 => 4,
                256..=1023 => 5,
                _ => 6,
            };
            hist_cnt[b] += 1;
            hist_bytes[b] += n;
        }
    }
    println!("=== CENSUS: {label} ===");
    println!(
        "blocks={} total_bytes={} total_pieces={} mean_len={:.2}B max_blk_bytes={} max_blk_pieces={}",
        blocks.len(),
        total_bytes,
        total_pieces,
        total_bytes as f64 / total_pieces as f64,
        max_block_bytes,
        max_block_pieces
    );
    println!(
        "early_pieces={} early_bytes={} physical_adjacent_joins={}/{} ({:.2}%)",
        early_pieces,
        early_bytes,
        adj,
        total_pieces.saturating_sub(blocks.len()),
        100.0 * adj as f64 / total_pieces.saturating_sub(blocks.len()).max(1) as f64
    );
    println!(
        "stock_per_piece_table_lookups={} vs whole_block_table_lookups={} (ratio={:.1}x) vs collective=0",
        table_lookups,
        whole_lookups,
        table_lookups as f64 / whole_lookups as f64
    );
    let labels = ["0..16", "17..32", "33..64", "65..127", "128..255", "256..1023", ">=1024"];
    for i in 0..7 {
        println!(
            "  len {:>9}: {:>9} pieces ({:5.2}%), {:>11} bytes ({:5.2}%)",
            labels[i],
            hist_cnt[i],
            100.0 * hist_cnt[i] as f64 / total_pieces as f64,
            hist_bytes[i],
            100.0 * hist_bytes[i] as f64 / total_bytes as f64
        );
    }
}

fn median(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = vals.len();
    if n % 2 == 1 {
        vals[n / 2]
    } else {
        0.5 * (vals[n / 2 - 1] + vals[n / 2])
    }
}

fn iqr(vals: &mut [f64]) -> (f64, f64, f64) {
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = vals.len();
    (vals[n / 4], median(vals), vals[(3 * n) / 4])
}

/// Time a list of named arms in `rounds` interleaved paired rounds (rotating arm order each round).
fn run_paired_bench(title: &str, rounds: usize, mut arms: Vec<(&str, Box<dyn FnMut() -> u64 + '_>)>) {
    let na = arms.len();
    // Warmup + exactness check pass
    let mut ref_check = Vec::with_capacity(na);
    for (name, f) in &mut arms {
        let out = f();
        ref_check.push((*name, out));
    }
    let mut wall_ms = vec![Vec::with_capacity(rounds); na];
    let mut cpu_ms = vec![Vec::with_capacity(rounds); na];
    for r in 0..rounds {
        for step in 0..na {
            let idx = (step + r) % na;
            let c0 = thread_cpu_ns();
            let t0 = Instant::now();
            let res = (arms[idx].1)();
            let dt_wall = t0.elapsed().as_secs_f64() * 1e3;
            let dt_cpu = (thread_cpu_ns().saturating_sub(c0)) as f64 * 1e-6;
            assert_eq!(res, ref_check[idx].1, "non-deterministic arm {}", arms[idx].0);
            wall_ms[idx].push(dt_wall);
            cpu_ms[idx].push(dt_cpu);
        }
    }
    println!("\n=== BENCH: {title} (n={rounds} interleaved rounds) ===");
    println!(
        "{:<34} {:>10} {:>18} {:>10} {:>10}",
        "Arm", "Wall med", "Wall [Q1, Q3]", "CPU med", "GB/s (wall)"
    );
    let bytes_gb = 209_700_196.0 / 1e9;
    for i in 0..na {
        let (wq1, wmed, wq3) = iqr(&mut wall_ms[i]);
        let (_, cmed, _) = iqr(&mut cpu_ms[i]);
        let gbs = bytes_gb / (wmed / 1e3);
        println!(
            "{:<34} {:>8.2}ms [{:>6.2}, {:>6.2}] {:>8.2}ms {:>9.2}",
            arms[i].0, wmed, wq1, wq3, cmed, gbs
        );
    }
}

fn verify_stream_crcs(blocks: &[FragBlock], expected_streams: &[u32], stream_lengths: &[usize]) {
    let mut idx = 0;
    for (&want, &count) in expected_streams.iter().zip(stream_lengths) {
        let mut combined = 0u32;
        for _ in 0..count {
            combined = combined.rotate_left(1) ^ blocks[idx].crc;
            idx += 1;
        }
        assert_eq!(combined, want);
    }
    assert_eq!(idx, blocks.len());
}

fn main() {
    let data = std::fs::read("corpora/wikidata.bz2").expect("corpora/wikidata.bz2 missing");
    let k = Kernels::detect();
    let tables = ShiftTables::global();
    println!(
        "Kernels: clmul={} avx2={} | collect::has_clmul={}",
        k.clmul(),
        k.avx2(),
        collect::has_clmul()
    );

    // Count blocks per stream for combined-CRC check across all 12 streams
    let mut stream_lengths = Vec::new();
    let cur_stream_blocks = std::cell::Cell::new(0usize);
    priority::scan(
        &data,
        |_, _| cur_stream_blocks.set(cur_stream_blocks.get() + 1),
        |_| {
            stream_lengths.push(cur_stream_blocks.replace(0));
        },
    );
    assert_eq!(stream_lengths.len(), 12);
    assert_eq!(stream_lengths.iter().sum::<usize>(), 431);

    // Build Priority-N blocks under Row, Stable, and Natural storage
    println!("\nBuilding Priority-N (#3103) fragmented blocks across all 431 Wikidata blocks...");
    let (prio_row, stream_crcs, totals) = build_priority_blocks(&data, priority::Storage::Row, true);
    assert_eq!(
        (
            prio_row.len(),
            totals.selectors,
            totals.picked,
            totals.links,
            totals.mass,
            totals.spans,
            totals.kept,
            totals.pieces,
        ),
        (431, 501448, 250613, 185062748, 125153425, 2162434, 2162394, 3992660)
    );
    verify_stream_crcs(&prio_row, &stream_crcs, &stream_lengths);
    print_census("Priority-N (#3103) Storage::Row", &prio_row);

    let (prio_stable, _, _) = build_priority_blocks(&data, priority::Storage::Stable, false);
    print_census("Priority-N (#3103) Storage::Stable", &prio_stable);

    let (prio_nat, _, _) = build_priority_blocks(&data, priority::Storage::Natural, false);
    print_census("Priority-N (#3103) Storage::Natural", &prio_nat);

    // Exactness check for ALL mechanisms across ALL 431 blocks in Row, Stable, Natural!
    println!("\nVerifying 100% exact CRC-32 and Fold on all 431 blocks x 3 layouts x all mechanisms...");
    for (name, blks) in [
        ("Row", &prio_row),
        ("Stable", &prio_stable),
        ("Natural", &prio_nat),
    ] {
        let mut scratch = BdrScratch::default();
        let mut dig = Vec::new();
        let mut edig = Vec::new();
        let mut fold_sum = 0u64;
        for (bi, blk) in blks.iter().enumerate() {
            let mut s = !0u32;
            for &idx in &blk.order[0] {
                let i = idx as usize;
                s = crc::update_with(s, &blk.buf_padded[blk.offsets[i]..blk.offsets[i + 1]], k);
            }
            assert_eq!(!s, blk.crc, "{name} C1 blk {bi}");
            assert_eq!(crc_live_lane_64b(&blk.buf_padded, &blk.offsets, &blk.order[0]), blk.crc, "{name} M1 blk {bi}");
            assert_eq!(crc_l1_stitch_4k(&blk.buf_padded, &blk.offsets, &blk.order[0]), blk.crc, "{name} M2 blk {bi}");
            assert_eq!(crc_phys_bdr(&blk.buf_padded, &blk.offsets, &blk.order[0], tables, &mut scratch), blk.crc, "{name} M3 blk {bi}");
            assert_eq!(crc_phys_bdr_batch4(&blk.buf_padded, &blk.offsets, &blk.order[0], tables, &mut scratch), blk.crc, "{name} M4 blk {bi}");
            compute_piece_digests(&blk.buf_padded, &blk.offsets, &mut dig);
            assert_eq!(compose_digests_horner(&dig, &blk.offsets, &blk.order[0], tables), blk.crc, "{name} M5 blk {bi}");
            compute_early_digests(&blk.buf_padded, &blk.offsets, &blk.is_early, &mut edig);
            assert_eq!(crc_early_digest_late_direct(&blk.buf_padded, &blk.offsets, &blk.order[0], &blk.is_early, &edig, tables), blk.crc, "{name} M6 blk {bi}");
            let want = (blk.crc, blk.expected_fold[0]);
            assert_eq!(fused_live_lane_fold_crc(&blk.buf_padded, &blk.offsets, &blk.order[0]), want, "{name} F2 blk {bi}");
            assert_eq!(fused_l1_stitch_4k_fold_crc(&blk.buf_padded, &blk.offsets, &blk.order[0]), want, "{name} F3 blk {bi}");
            assert_eq!(fused_phys_bdr_fold_crc(&blk.buf_padded, &blk.offsets, &blk.order[0], tables, &mut scratch), want, "{name} F4 blk {bi}");
            fold_sum = fold_sum.wrapping_add(blk.expected_fold[0]);
        }
        assert_eq!(fold_sum.wrapping_mul(4), 2207528678264994632);
        println!("  Priority-N {name}: 431/431 blocks exact across all 10 arms, fold*4={}", fold_sum.wrapping_mul(4));
    }

    let rounds = 9usize;

    // Precompute Phase-1 digests for Phase-2-only marginal timing (M5_phase2, M6_phase2)
    let prio_row_digests: Vec<Vec<u32>> = prio_row
        .iter()
        .map(|blk| {
            let mut d = Vec::new();
            compute_piece_digests(&blk.buf_padded, &blk.offsets, &mut d);
            d
        })
        .collect();
    let prio_row_early_digests: Vec<Vec<u32>> = prio_row
        .iter()
        .map(|blk| {
            let mut d = Vec::new();
            compute_early_digests(&blk.buf_padded, &blk.offsets, &blk.is_early, &mut d);
            d
        })
        .collect();

    // =========================================================================
    // EXPERIMENT 1A: Priority-N (#3103) Storage::Row — CRC-only full-corpus streaming (LLC-cold)
    // =========================================================================
    {
        let blks = &prio_row;
        let digs = &prio_row_digests;
        let edigs = &prio_row_early_digests;
        let arms: Vec<(&str, Box<dyn FnMut() -> u64 + '_>)> = vec![
            (
                "C0_whole_contiguous",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        let c = crc::crc32(&blk.logical, k);
                        debug_assert_eq!(c, blk.crc);
                        acc ^= u64::from(c);
                    }
                    acc
                }),
            ),
            (
                "C1_piece_stock_update_with",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        let mut s = !0u32;
                        for &idx in &blk.order[0] {
                            let i = idx as usize;
                            s = crc::update_with(s, &blk.buf_padded[blk.offsets[i]..blk.offsets[i + 1]], k);
                        }
                        debug_assert_eq!(!s, blk.crc);
                        acc ^= u64::from(!s);
                    }
                    acc
                }),
            ),
            (
                "M1_live_lane_64b_logical",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        let c = crc_live_lane_64b(&blk.buf_padded, &blk.offsets, &blk.order[0]);
                        debug_assert_eq!(c, blk.crc);
                        acc ^= u64::from(c);
                    }
                    acc
                }),
            ),
            (
                "M2_l1_stitch_4k_logical",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        let c = crc_l1_stitch_4k(&blk.buf_padded, &blk.offsets, &blk.order[0]);
                        debug_assert_eq!(c, blk.crc);
                        acc ^= u64::from(c);
                    }
                    acc
                }),
            ),
            (
                "M3_phys_bdr_full_paid",
                Box::new(move || {
                    let mut scratch = BdrScratch::default();
                    let mut acc = 0u64;
                    for blk in blks {
                        let c = crc_phys_bdr(&blk.buf_padded, &blk.offsets, &blk.order[0], tables, &mut scratch);
                        debug_assert_eq!(c, blk.crc);
                        acc ^= u64::from(c);
                    }
                    acc
                }),
            ),
            (
                "M4_phys_bdr_batch4_full_paid",
                Box::new(move || {
                    let mut scratch = BdrScratch::default();
                    let mut acc = 0u64;
                    for blk in blks {
                        let c = crc_phys_bdr_batch4(&blk.buf_padded, &blk.offsets, &blk.order[0], tables, &mut scratch);
                        debug_assert_eq!(c, blk.crc);
                        acc ^= u64::from(c);
                    }
                    acc
                }),
            ),
            (
                "M5_digest_plus_horner_total",
                Box::new(move || {
                    let mut d = Vec::new();
                    let mut acc = 0u64;
                    for blk in blks {
                        compute_piece_digests(&blk.buf_padded, &blk.offsets, &mut d);
                        let c = compose_digests_horner(&d, &blk.offsets, &blk.order[0], tables);
                        debug_assert_eq!(c, blk.crc);
                        acc ^= u64::from(c);
                    }
                    acc
                }),
            ),
            (
                "M5_phase2_horner_only_0buf_read",
                Box::new(move || {
                    let mut acc = 0u64;
                    for (blk, d) in blks.iter().zip(digs.iter()) {
                        let c = compose_digests_horner(d, &blk.offsets, &blk.order[0], tables);
                        debug_assert_eq!(c, blk.crc);
                        acc ^= u64::from(c);
                    }
                    acc
                }),
            ),
            (
                "M6_early_late_hybrid_total",
                Box::new(move || {
                    let mut ed = Vec::new();
                    let mut acc = 0u64;
                    for blk in blks {
                        compute_early_digests(&blk.buf_padded, &blk.offsets, &blk.is_early, &mut ed);
                        let c = crc_early_digest_late_direct(&blk.buf_padded, &blk.offsets, &blk.order[0], &blk.is_early, &ed, tables);
                        debug_assert_eq!(c, blk.crc);
                        acc ^= u64::from(c);
                    }
                    acc
                }),
            ),
            (
                "M6_phase2_late_only_no_early_rd",
                Box::new(move || {
                    let mut acc = 0u64;
                    for (blk, ed) in blks.iter().zip(edigs.iter()) {
                        let c = crc_early_digest_late_direct(&blk.buf_padded, &blk.offsets, &blk.order[0], &blk.is_early, ed, tables);
                        debug_assert_eq!(c, blk.crc);
                        acc ^= u64::from(c);
                    }
                    acc
                }),
            ),
        ];
        run_paired_bench("Exp 1A: Priority-N (#3103, 3.99M pcs) Storage::Row — CRC-only (209.7 MB LLC-cold)", rounds, arms);
    }

    // =========================================================================
    // EXPERIMENT 1B: Priority-N (#3103) Storage::Stable & Storage::Natural — Layout sensitivity
    // =========================================================================
    for (lname, blks) in [("Stable", &prio_stable), ("Natural", &prio_nat)] {
        let arms: Vec<(&str, Box<dyn FnMut() -> u64 + '_>)> = vec![
            (
                "C1_piece_stock_update_with",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        let mut s = !0u32;
                        for &idx in &blk.order[0] {
                            let i = idx as usize;
                            s = crc::update_with(s, &blk.buf_padded[blk.offsets[i]..blk.offsets[i + 1]], k);
                        }
                        acc ^= u64::from(!s);
                    }
                    acc
                }),
            ),
            (
                "M1_live_lane_64b_logical",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        acc ^= u64::from(crc_live_lane_64b(&blk.buf_padded, &blk.offsets, &blk.order[0]));
                    }
                    acc
                }),
            ),
            (
                "M2_l1_stitch_4k_logical",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        acc ^= u64::from(crc_l1_stitch_4k(&blk.buf_padded, &blk.offsets, &blk.order[0]));
                    }
                    acc
                }),
            ),
            (
                "M3_phys_bdr_full_paid",
                Box::new(move || {
                    let mut scratch = BdrScratch::default();
                    let mut acc = 0u64;
                    for blk in blks {
                        acc ^= u64::from(crc_phys_bdr(&blk.buf_padded, &blk.offsets, &blk.order[0], tables, &mut scratch));
                    }
                    acc
                }),
            ),
            (
                "M4_phys_bdr_batch4_full_paid",
                Box::new(move || {
                    let mut scratch = BdrScratch::default();
                    let mut acc = 0u64;
                    for blk in blks {
                        acc ^= u64::from(crc_phys_bdr_batch4(&blk.buf_padded, &blk.offsets, &blk.order[0], tables, &mut scratch));
                    }
                    acc
                }),
            ),
        ];
        run_paired_bench(
            &format!("Exp 1B: Priority-N (#3103, 3.99M pcs) Storage::{lname} — CRC-only"),
            rounds,
            arms,
        );
    }

    // =========================================================================
    // EXPERIMENT 1C: Priority-N (#3103) Storage::Row — Joint Verification + Fold Consumption
    // =========================================================================
    {
        let blks = &prio_row;
        let arms: Vec<(&str, Box<dyn FnMut() -> u64 + '_>)> = vec![
            (
                "F0_whole_unfused_crc_plus_fold",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        let c = crc::crc32(&blk.logical, k);
                        let mut f = Fold::default();
                        f.feed(&blk.logical);
                        let fv = f.finish();
                        debug_assert_eq!((c, fv), (blk.crc, blk.expected_fold[0]));
                        acc = acc.wrapping_add(fv ^ u64::from(c));
                    }
                    acc
                }),
            ),
            (
                "F1_piece_unfused_stock_crc_fold",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        let mut s = !0u32;
                        for &idx in &blk.order[0] {
                            let i = idx as usize;
                            s = crc::update_with(s, &blk.buf_padded[blk.offsets[i]..blk.offsets[i + 1]], k);
                        }
                        let mut f = Fold::default();
                        for &idx in &blk.order[0] {
                            let i = idx as usize;
                            f.feed(&blk.buf_padded[blk.offsets[i]..blk.offsets[i + 1]]);
                        }
                        let fv = f.finish();
                        debug_assert_eq!((!s, fv), (blk.crc, blk.expected_fold[0]));
                        acc = acc.wrapping_add(fv ^ u64::from(!s));
                    }
                    acc
                }),
            ),
            (
                "F1b_piece_same_loop_stock",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        let mut s = !0u32;
                        let mut f = Fold::default();
                        for &idx in &blk.order[0] {
                            let i = idx as usize;
                            let bytes = &blk.buf_padded[blk.offsets[i]..blk.offsets[i + 1]];
                            s = crc::update_with(s, bytes, k);
                            f.feed(bytes);
                        }
                        let fv = f.finish();
                        debug_assert_eq!((!s, fv), (blk.crc, blk.expected_fold[0]));
                        acc = acc.wrapping_add(fv ^ u64::from(!s));
                    }
                    acc
                }),
            ),
            (
                "F2_fused_live_lane_64b_fold",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        let (c, fv) = fused_live_lane_fold_crc(&blk.buf_padded, &blk.offsets, &blk.order[0]);
                        debug_assert_eq!((c, fv), (blk.crc, blk.expected_fold[0]));
                        acc = acc.wrapping_add(fv ^ u64::from(c));
                    }
                    acc
                }),
            ),
            (
                "F3_fused_l1_stitch_4k_fold",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        let (c, fv) = fused_l1_stitch_4k_fold_crc(&blk.buf_padded, &blk.offsets, &blk.order[0]);
                        debug_assert_eq!((c, fv), (blk.crc, blk.expected_fold[0]));
                        acc = acc.wrapping_add(fv ^ u64::from(c));
                    }
                    acc
                }),
            ),
            (
                "F4_fused_phys_bdr_fold_0scatter",
                Box::new(move || {
                    let mut scratch = BdrScratch::default();
                    let mut acc = 0u64;
                    for blk in blks {
                        let (c, fv) = fused_phys_bdr_fold_crc(&blk.buf_padded, &blk.offsets, &blk.order[0], tables, &mut scratch);
                        debug_assert_eq!((c, fv), (blk.crc, blk.expected_fold[0]));
                        acc = acc.wrapping_add(fv ^ u64::from(c));
                    }
                    acc
                }),
            ),
        ];
        run_paired_bench("Exp 1C: Priority-N (#3103, 3.99M pcs) Storage::Row — Joint CRC + Fold", rounds, arms);
    }

    // =========================================================================
    // EXPERIMENT 2: Priority-N (#3103) Storage::Row — L2/L3-Warm per-block regime
    // (Repeat each block 4x consecutively while resident in L2/L3, sum / 4 -> 1 copy equivalent)
    // =========================================================================
    {
        let blks = &prio_row;
        const REPS: usize = 4;
        let arms: Vec<(&str, Box<dyn FnMut() -> u64 + '_>)> = vec![
            (
                "C0_whole_warm",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        for _ in 0..REPS {
                            acc ^= u64::from(crc::crc32(&blk.logical, k));
                        }
                    }
                    acc
                }),
            ),
            (
                "C1_piece_stock_warm",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        for _ in 0..REPS {
                            let mut s = !0u32;
                            for &idx in &blk.order[0] {
                                let i = idx as usize;
                                s = crc::update_with(s, &blk.buf_padded[blk.offsets[i]..blk.offsets[i + 1]], k);
                            }
                            acc ^= u64::from(!s);
                        }
                    }
                    acc
                }),
            ),
            (
                "M1_live_lane_64b_warm",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        for _ in 0..REPS {
                            acc ^= u64::from(crc_live_lane_64b(&blk.buf_padded, &blk.offsets, &blk.order[0]));
                        }
                    }
                    acc
                }),
            ),
            (
                "M3_phys_bdr_warm",
                Box::new(move || {
                    let mut scratch = BdrScratch::default();
                    let mut acc = 0u64;
                    for blk in blks {
                        for _ in 0..REPS {
                            acc ^= u64::from(crc_phys_bdr(&blk.buf_padded, &blk.offsets, &blk.order[0], tables, &mut scratch));
                        }
                    }
                    acc
                }),
            ),
            (
                "M4_phys_bdr_batch4_warm",
                Box::new(move || {
                    let mut scratch = BdrScratch::default();
                    let mut acc = 0u64;
                    for blk in blks {
                        for _ in 0..REPS {
                            acc ^= u64::from(crc_phys_bdr_batch4(&blk.buf_padded, &blk.offsets, &blk.order[0], tables, &mut scratch));
                        }
                    }
                    acc
                }),
            ),
            (
                "F2_fused_live_lane_fold_warm",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        for _ in 0..REPS {
                            let (c, fv) = fused_live_lane_fold_crc(&blk.buf_padded, &blk.offsets, &blk.order[0]);
                            acc = acc.wrapping_add(fv ^ u64::from(c));
                        }
                    }
                    acc
                }),
            ),
            (
                "F4_fused_phys_bdr_fold_warm",
                Box::new(move || {
                    let mut scratch = BdrScratch::default();
                    let mut acc = 0u64;
                    for blk in blks {
                        for _ in 0..REPS {
                            let (c, fv) = fused_phys_bdr_fold_crc(&blk.buf_padded, &blk.offsets, &blk.order[0], tables, &mut scratch);
                            acc = acc.wrapping_add(fv ^ u64::from(c));
                        }
                    }
                    acc
                }),
            ),
        ];
        run_paired_bench("Exp 2: Priority-N (#3103) Storage::Row — L2/L3-Warm (4x per-block reps; divide ms by 4)", 5, arms);
    }

    // Free Priority-N memory before building #3102 witness programs so peak RSS stays modest
    drop(prio_row_digests);
    drop(prio_row_early_digests);
    drop(prio_row);
    drop(prio_stable);
    drop(prio_nat);

    // =========================================================================
    // EXPERIMENT 3: Deferred-Placement Two-Order (#3102, 12,068 pieces) + Render-Fused
    // =========================================================================
    println!("\nBuilding #3102 deferred-placement witness blocks & real Spelling::render programs...");
    let (wit_blks, wit_progs, wit_streams) = build_witness_blocks(&data);
    verify_stream_crcs(&wit_blks, &wit_streams, &stream_lengths);
    print_census("Deferred-Placement Two-Order (#3102) Storage::Row", &wit_blks);

    // Verify 100% exactness on BOTH order[0] and order[1] AND render_fused_digests!
    {
        let mut scratch = BdrScratch::default();
        let mut out = Vec::new();
        let mut offsets = Vec::new();
        let mut digests = Vec::new();
        let mut fold_totals = [0u64; 2];
        for (bi, (blk, prog)) in wit_blks.iter().zip(wit_progs.iter()).enumerate() {
            let total = prog.render_fused_digests(&mut out, &mut offsets, &mut digests);
            assert_eq!(total, blk.total_len, "witness render len blk {bi}");
            assert_eq!(offsets, blk.offsets, "witness render offsets blk {bi}");
            assert_eq!(&out[..total], &blk.buf_padded[..total], "witness render bytes blk {bi}");
            for side in 0..2 {
                let ord = &blk.order[side];
                let want = (blk.crc, blk.expected_fold[side]);
                assert_eq!(crc_live_lane_64b(&blk.buf_padded, &blk.offsets, ord), blk.crc, "wit M1 s{side} b{bi}");
                assert_eq!(crc_phys_bdr(&blk.buf_padded, &blk.offsets, ord, tables, &mut scratch), blk.crc, "wit M3 s{side} b{bi}");
                assert_eq!(compose_digests_horner(&digests, &offsets, ord, tables), blk.crc, "wit M5 render-fused s{side} b{bi}");
                assert_eq!(fused_live_lane_fold_crc(&blk.buf_padded, &blk.offsets, ord), want, "wit F2 s{side} b{bi}");
                assert_eq!(fused_phys_bdr_fold_crc(&blk.buf_padded, &blk.offsets, ord, tables, &mut scratch), want, "wit F4 s{side} b{bi}");
                fold_totals[side] = fold_totals[side].wrapping_add(blk.expected_fold[side]);
            }
        }
        assert_eq!(fold_totals[0].wrapping_mul(4), 2207528678264994632);
        println!(
            "  #3102 Witness: 431/431 blocks exact on BOTH order[0] & order[1] + Render-Fused! folds={fold_totals:?}"
        );
    }

    // Exp 3A: #3102 Verification (1 order and BOTH orders from ONE physical buffer)
    {
        let blks = &wit_blks;
        let wit_digests: Vec<Vec<u32>> = blks
            .iter()
            .map(|blk| {
                let mut d = Vec::new();
                compute_piece_digests(&blk.buf_padded, &blk.offsets, &mut d);
                d
            })
            .collect();
        let digs = &wit_digests;
        let arms: Vec<(&str, Box<dyn FnMut() -> u64 + '_>)> = vec![
            (
                "W_C0_whole_contiguous",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        acc ^= u64::from(crc::crc32(&blk.logical, k));
                    }
                    acc
                }),
            ),
            (
                "W_C1_stock_1order",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        let mut s = !0u32;
                        for &idx in &blk.order[0] {
                            let i = idx as usize;
                            s = crc::update_with(s, &blk.buf_padded[blk.offsets[i]..blk.offsets[i + 1]], k);
                        }
                        acc ^= u64::from(!s);
                    }
                    acc
                }),
            ),
            (
                "W_C1_stock_2orders",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        for side in 0..2 {
                            let mut s = !0u32;
                            for &idx in &blk.order[side] {
                                let i = idx as usize;
                                s = crc::update_with(s, &blk.buf_padded[blk.offsets[i]..blk.offsets[i + 1]], k);
                            }
                            acc ^= u64::from(!s);
                        }
                    }
                    acc
                }),
            ),
            (
                "W_M1_live_lane_1order",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        acc ^= u64::from(crc_live_lane_64b(&blk.buf_padded, &blk.offsets, &blk.order[0]));
                    }
                    acc
                }),
            ),
            (
                "W_M3_phys_bdr_1order",
                Box::new(move || {
                    let mut scratch = BdrScratch::default();
                    let mut acc = 0u64;
                    for blk in blks {
                        acc ^= u64::from(crc_phys_bdr(&blk.buf_padded, &blk.offsets, &blk.order[0], tables, &mut scratch));
                    }
                    acc
                }),
            ),
            (
                "W_M5_digest_plus_horner_1order",
                Box::new(move || {
                    let mut d = Vec::new();
                    let mut acc = 0u64;
                    for blk in blks {
                        compute_piece_digests(&blk.buf_padded, &blk.offsets, &mut d);
                        acc ^= u64::from(compose_digests_horner(&d, &blk.offsets, &blk.order[0], tables));
                    }
                    acc
                }),
            ),
            (
                "W_M5_digest_plus_horner_2orders",
                Box::new(move || {
                    let mut d = Vec::new();
                    let mut acc = 0u64;
                    for blk in blks {
                        compute_piece_digests(&blk.buf_padded, &blk.offsets, &mut d);
                        let c0 = compose_digests_horner(&d, &blk.offsets, &blk.order[0], tables);
                        let c1 = compose_digests_horner(&d, &blk.offsets, &blk.order[1], tables);
                        acc ^= u64::from(c0 ^ c1);
                    }
                    acc
                }),
            ),
            (
                "W_M5_phase2_horner_only_1order",
                Box::new(move || {
                    let mut acc = 0u64;
                    for (blk, d) in blks.iter().zip(digs.iter()) {
                        acc ^= u64::from(compose_digests_horner(d, &blk.offsets, &blk.order[0], tables));
                    }
                    acc
                }),
            ),
            (
                "W_F1_stock_crc_plus_fold_1ord",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        let mut s = !0u32;
                        let mut f = Fold::default();
                        for &idx in &blk.order[0] {
                            let i = idx as usize;
                            let bytes = &blk.buf_padded[blk.offsets[i]..blk.offsets[i + 1]];
                            s = crc::update_with(s, bytes, k);
                            f.feed(bytes);
                        }
                        acc = acc.wrapping_add(f.finish() ^ u64::from(!s));
                    }
                    acc
                }),
            ),
            (
                "W_F2_fused_live_lane_fold_1ord",
                Box::new(move || {
                    let mut acc = 0u64;
                    for blk in blks {
                        let (c, fv) = fused_live_lane_fold_crc(&blk.buf_padded, &blk.offsets, &blk.order[0]);
                        acc = acc.wrapping_add(fv ^ u64::from(c));
                    }
                    acc
                }),
            ),
            (
                "W_F4_fused_phys_bdr_fold_1ord",
                Box::new(move || {
                    let mut scratch = BdrScratch::default();
                    let mut acc = 0u64;
                    for blk in blks {
                        let (c, fv) = fused_phys_bdr_fold_crc(&blk.buf_padded, &blk.offsets, &blk.order[0], tables, &mut scratch);
                        acc = acc.wrapping_add(fv ^ u64::from(c));
                    }
                    acc
                }),
            ),
        ];
        run_paired_bench("Exp 3A: Deferred-Placement (#3102, 12k pcs) — Verify & Fold (1 & 2 orders)", rounds, arms);
    }

    // Exp 3B: Real End-to-End Render (`Cursor::direct`) + Verification (Fused vs Unfused)
    {
        let progs = &wit_progs;
        let arms: Vec<(&str, Box<dyn FnMut() -> u64 + '_>)> = vec![
            (
                "R0_render_only_no_crc",
                Box::new(move || {
                    let mut out = Vec::with_capacity(1 << 20);
                    let mut offsets = Vec::with_capacity(512);
                    let mut acc = 0u64;
                    for prog in progs {
                        let n = prog.render_unfused(&mut out, &mut offsets);
                        acc = acc.wrapping_add(n as u64 ^ u64::from(out[0]));
                    }
                    acc
                }),
            ),
            (
                "R1_render_plus_stock_crc_1ord",
                Box::new(move || {
                    let mut out = Vec::with_capacity(1 << 20);
                    let mut offsets = Vec::with_capacity(512);
                    let mut acc = 0u64;
                    for prog in progs {
                        prog.render_unfused(&mut out, &mut offsets);
                        let mut s = !0u32;
                        for &idx in &prog.order[0] {
                            let i = idx as usize;
                            s = crc::update_with(s, &out[offsets[i]..offsets[i + 1]], k);
                        }
                        debug_assert_eq!(!s, prog.crc);
                        acc ^= u64::from(!s);
                    }
                    acc
                }),
            ),
            (
                "R1b_render_plus_stock_crc_2ord",
                Box::new(move || {
                    let mut out = Vec::with_capacity(1 << 20);
                    let mut offsets = Vec::with_capacity(512);
                    let mut acc = 0u64;
                    for prog in progs {
                        prog.render_unfused(&mut out, &mut offsets);
                        for side in 0..2 {
                            let mut s = !0u32;
                            for &idx in &prog.order[side] {
                                let i = idx as usize;
                                s = crc::update_with(s, &out[offsets[i]..offsets[i + 1]], k);
                            }
                            debug_assert_eq!(!s, prog.crc);
                            acc ^= u64::from(!s);
                        }
                    }
                    acc
                }),
            ),
            (
                "R2_render_plus_live_lane_1ord",
                Box::new(move || {
                    let mut out = Vec::with_capacity(1 << 20);
                    let mut offsets = Vec::with_capacity(512);
                    let mut acc = 0u64;
                    for prog in progs {
                        prog.render_unfused(&mut out, &mut offsets);
                        let c = crc_live_lane_64b(&out, &offsets, &prog.order[0]);
                        debug_assert_eq!(c, prog.crc);
                        acc ^= u64::from(c);
                    }
                    acc
                }),
            ),
            (
                "R3_render_plus_phys_bdr_1ord",
                Box::new(move || {
                    let mut out = Vec::with_capacity(1 << 20);
                    let mut offsets = Vec::with_capacity(512);
                    let mut scratch = BdrScratch::default();
                    let mut acc = 0u64;
                    for prog in progs {
                        prog.render_unfused(&mut out, &mut offsets);
                        let c = crc_phys_bdr(&out, &offsets, &prog.order[0], tables, &mut scratch);
                        debug_assert_eq!(c, prog.crc);
                        acc ^= u64::from(c);
                    }
                    acc
                }),
            ),
            (
                "R4_render_fused_dig_horner_1ord",
                Box::new(move || {
                    let mut out = Vec::with_capacity(1 << 20);
                    let mut offsets = Vec::with_capacity(512);
                    let mut digests = Vec::with_capacity(512);
                    let mut acc = 0u64;
                    for prog in progs {
                        prog.render_fused_digests(&mut out, &mut offsets, &mut digests);
                        let c = compose_digests_horner(&digests, &offsets, &prog.order[0], tables);
                        debug_assert_eq!(c, prog.crc);
                        acc ^= u64::from(c);
                    }
                    acc
                }),
            ),
            (
                "R4b_render_fused_dig_horner_2ord",
                Box::new(move || {
                    let mut out = Vec::with_capacity(1 << 20);
                    let mut offsets = Vec::with_capacity(512);
                    let mut digests = Vec::with_capacity(512);
                    let mut acc = 0u64;
                    for prog in progs {
                        prog.render_fused_digests(&mut out, &mut offsets, &mut digests);
                        let c0 = compose_digests_horner(&digests, &offsets, &prog.order[0], tables);
                        let c1 = compose_digests_horner(&digests, &offsets, &prog.order[1], tables);
                        debug_assert_eq!(c0, prog.crc);
                        debug_assert_eq!(c1, prog.crc);
                        acc ^= u64::from(c0 ^ c1);
                    }
                    acc
                }),
            ),
        ];
        run_paired_bench("Exp 3B: Real Spelling::render (Cursor::direct) + Verify — Fused vs Unfused (#3102)", rounds, arms);
    }
}
