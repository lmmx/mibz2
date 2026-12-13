#![forbid(unsafe_code)]

use crate::corpus::{fold, ScannedBlock, StreamingFold};
use crate::open_param::OpenParam;
use crate::part1_factorial::{Cursor, Lap, Tape, TapeKind};
use mibz2::{
    bwt::{InverseBwt, OpenCells, Segmented},
    Kernels,
};
use std::time::Instant;

/// Complete acquisition-to-delivery cost ledger for one paid architecture.
#[derive(Default, Clone, Debug)]
pub struct PaidLedger {
    pub arm: String,
    pub total_bytes: usize,
    pub fold: u64,
    pub open_blocks: usize,
    pub fallback_blocks: usize,
    pub mtf_ms: f64,
    pub construct_ms: f64,
    pub acquire_ms: f64,
    pub eval_rle_ms: f64,
    pub place_ms: f64,
    pub crc_fold_ms: f64,
    pub total_ms: f64,
    /// Persistent representation bytes kept across blocks (e.g. 75.3 MB for supplied tape, 0 for ephemeral).
    pub persistent_bytes: usize,
    /// Peak per-worker working-set bytes allocated across all buffers.
    pub peak_worker_bytes: usize,
    /// Logical intermediate bytes written to temporary/tape buffers before final output.
    pub logical_intermediate_writes: usize,
    /// Seam-repair events across anchored segments (for C4).
    pub seam_events: usize,
    /// Total sparse count stops discovered (for C1/CTRL_REF).
    pub sparse_stops: usize,
}

/// Exactness check helper comparing a single block's output against the reference raw corpus.
#[inline]
fn verify_block(
    out: &[u8],
    expected_crc: u32,
    stream_end: Option<u32>,
    combined: &mut u32,
    total_bytes: &mut usize,
    reference: Option<&[u8]>,
    k: Kernels,
) {
    assert_eq!(
        mibz2::crc::crc32(out, k),
        expected_crc,
        "block CRC mismatch at byte {}",
        *total_bytes
    );
    *combined = combined.rotate_left(1) ^ expected_crc;
    if let Some(end_crc) = stream_end {
        assert_eq!(*combined, end_crc, "combined stream CRC mismatch");
        *combined = 0;
    }
    if let Some(raw) = reference {
        let p = *total_bytes % raw.len();
        assert_eq!(
            out,
            &raw[p..p + out.len()],
            "byte parity mismatch at byte {}",
            *total_bytes
        );
    }
    *total_bytes += out.len();
}

/// Paid control 1: shipped `mibz2::bwt::OpenCells` + `unrle` + `crc32` + `fold`.
pub fn run_ctrl_mibz2(
    blocks: &[ScannedBlock],
    copies: usize,
    k: Kernels,
    reference: Option<&[u8]>,
) -> PaidLedger {
    let mut ledger = PaidLedger {
        arm: "CTRL_MIBZ2".to_string(),
        ..Default::default()
    };
    let mut open = OpenCells::default();
    let mut ll = Vec::with_capacity(900_000);
    let mut pre = Vec::with_capacity(900_000);
    let mut out = Vec::with_capacity(950_000);
    let mut combined = 0u32;
    let mut sum = 0u64;
    let mut mtf_ns = 0u128;
    let mut inv_ns = 0u128;
    let mut rle_ns = 0u128;
    let mut crc_ns = 0u128;
    let t_all = Instant::now();

    for _ in 0..copies {
        for blk in blocks {
            let mut counts = [0u32; 256];
            let t0 = Instant::now();
            ll.clear();
            mibz2::mtf::mtf(&blk.syms, &mut ll, &mut counts, k).unwrap();
            mtf_ns += t0.elapsed().as_nanos();

            let t1 = Instant::now();
            open.invert(&ll, &counts, blk.syms.orig_ptr, &mut pre);
            inv_ns += t1.elapsed().as_nanos();
            ledger.logical_intermediate_writes += pre.len();

            let t2 = Instant::now();
            out.clear();
            mibz2::rle::unrle(&pre, &mut out, k).unwrap();
            rle_ns += t2.elapsed().as_nanos();

            let t3 = Instant::now();
            verify_block(
                &out,
                blk.syms.crc,
                blk.stream_end_crc,
                &mut combined,
                &mut ledger.total_bytes,
                reference,
                k,
            );
            sum = fold(sum, std::hint::black_box(&out));
            crc_ns += t3.elapsed().as_nanos();
        }
    }
    assert_eq!(combined, 0);
    ledger.total_ms = t_all.elapsed().as_secs_f64() * 1e3;
    ledger.mtf_ms = mtf_ns as f64 / 1e6;
    ledger.construct_ms = inv_ns as f64 / 1e6;
    ledger.eval_rle_ms = rle_ns as f64 / 1e6;
    ledger.crc_fold_ms = crc_ns as f64 / 1e6;
    ledger.fold = sum;
    ledger.open_blocks = blocks.len() * copies;
    ledger.peak_worker_bytes = ll.capacity() + pre.capacity() + out.capacity() + 2 * 1024 * 1024;
    ledger
}

/// Paid control 2: PR #3053's dense LF + HashMap island construction + sparse Cursor::direct.
pub fn run_ctrl_ref_island(
    blocks: &[ScannedBlock],
    copies: usize,
    k: Kernels,
    reference: Option<&[u8]>,
) -> PaidLedger {
    let mut ledger = PaidLedger {
        arm: "CTRL_REF_ISLAND".to_string(),
        ..Default::default()
    };
    let mut out = Vec::with_capacity(950_000);
    let mut ll = Vec::with_capacity(900_000);
    let mut combined = 0u32;
    let mut sum = 0u64;
    let mut mtf_ns = 0u128;
    let mut dense_ns = 0u128;
    let mut acq_ns = 0u128;
    let mut eval_ns = 0u128;
    let mut crc_ns = 0u128;
    let t_all = Instant::now();

    for _ in 0..copies {
        for blk in blocks {
            let mut counts = [0u32; 256];
            let t0 = Instant::now();
            ll.clear();
            mibz2::mtf::mtf(&blk.syms, &mut ll, &mut counts, k).unwrap();
            mtf_ns += t0.elapsed().as_nanos();

            let t1 = Instant::now();
            let lap = Lap::from_column(&ll, counts, blk.syms.orig_ptr as usize);
            dense_ns += t1.elapsed().as_nanos();

            let t2 = Instant::now();
            let mut tape = Tape::build(
                &lap,
                TapeKind::Islands { h: 8, min: 8 },
                blk.syms.crc,
                blk.stream_end_crc,
            );
            let cuts = Cursor::classify(&lap.bytes);
            let cur = Cursor::attach(&mut tape, &cuts);
            acq_ns += t2.elapsed().as_nanos();

            let prog_bytes = tape.pool.len() + 4 * tape.ops.len() + 8 * cur.stops.len();
            ledger.persistent_bytes += prog_bytes;
            ledger.logical_intermediate_writes +=
                lap.bytes.len() * 12 + lap.bytes.len() * 5 + prog_bytes;
            ledger.sparse_stops += cur.stops.len();
            let peak_this = ll.capacity()
                + lap.bytes.len() * 12
                + lap.bytes.len() * 5
                + prog_bytes
                + out.capacity();
            ledger.peak_worker_bytes = ledger.peak_worker_bytes.max(peak_this);

            let t3 = Instant::now();
            cur.direct(&tape, &mut out);
            eval_ns += t3.elapsed().as_nanos();

            let t4 = Instant::now();
            verify_block(
                &out,
                blk.syms.crc,
                blk.stream_end_crc,
                &mut combined,
                &mut ledger.total_bytes,
                reference,
                k,
            );
            sum = fold(sum, std::hint::black_box(&out));
            crc_ns += t4.elapsed().as_nanos();
        }
    }
    assert_eq!(combined, 0);
    ledger.total_ms = t_all.elapsed().as_secs_f64() * 1e3;
    ledger.mtf_ms = mtf_ns as f64 / 1e6;
    ledger.construct_ms = dense_ns as f64 / 1e6;
    ledger.acquire_ms = acq_ns as f64 / 1e6;
    ledger.eval_rle_ms = eval_ns as f64 / 1e6;
    ledger.crc_fold_ms = crc_ns as f64 / 1e6;
    ledger.fold = sum;
    ledger.open_blocks = blocks.len() * copies;
    ledger
}

/// Helper: run `Segmented` fallback for short / non-Open blocks.
fn decode_fallback(
    seg: &mut Segmented,
    ll: &[u8],
    counts: &[u32; 256],
    orig_ptr: u32,
    pre: &mut Vec<u8>,
    out: &mut Vec<u8>,
    k: Kernels,
) -> (u128, u128) {
    let t1 = Instant::now();
    seg.invert(ll, counts, orig_ptr, pre);
    let c_ns = t1.elapsed().as_nanos();
    let t2 = Instant::now();
    out.clear();
    mibz2::rle::unrle(pre, out, k).unwrap();
    let r_ns = t2.elapsed().as_nanos();
    (c_ns, r_ns)
}

/// Candidate C1: Zero-HashMap Per-Block Ephemeral Island Acquisition from Already-Paid Open Dictionary.
///
/// Uses `OpenParam(limit=h)` to obtain deduplicated wide excursions in `spelling` directly (ZERO dense LF,
/// ZERO HashMap interning, ZERO wide-excursion byte copying!). Walks `edges` once into a recycled per-block
/// ephemeral command buffer:
/// - `op`: bit 31 = source select (`0` = `lit_pool`, `1` = `open.spelling`), bits 6..30 = byte offset,
///   bits 0..5 = advance (`1..=32`).
/// - `stops`: `(stop_op_idx, count_byte)` discovered on the fly during coalescing with exact 3-byte carry!
/// Immediately evaluates via guarded 32B bursts into `out`, then CRCs and folds while L2/L3-hot.
pub fn run_c1_ephemeral_open_island(
    blocks: &[ScannedBlock],
    copies: usize,
    limit: u32,
    min_excursion: usize,
    k: Kernels,
    reference: Option<&[u8]>,
) -> PaidLedger {
    let mut ledger = PaidLedger {
        arm: format!("C1_EPHEM_ISLAND_h{limit}_m{min_excursion}"),
        ..Default::default()
    };
    let mut open = OpenParam::new();
    let mut seg = Segmented::default();
    let mut ll = Vec::with_capacity(900_000);
    let mut pre = Vec::with_capacity(900_000);
    let mut out = Vec::with_capacity(950_000);

    // Recycled per-block ephemeral island buffers (~300 KiB/worker, 0 persistent bytes!)
    let mut lit_pool: Vec<u8> = Vec::with_capacity(200_000);
    let mut ops: Vec<u32> = Vec::with_capacity(64_000);
    let mut stops: Vec<(u32, u8)> = Vec::with_capacity(256);

    let mut combined = 0u32;
    let mut sum = 0u64;
    let mut mtf_ns = 0u128;
    let mut con_ns = 0u128;
    let mut acq_ns = 0u128;
    let mut eval_ns = 0u128;
    let mut crc_ns = 0u128;
    let t_all = Instant::now();

    for _ in 0..copies {
        for blk in blocks {
            let mut counts = [0u32; 256];
            let t0 = Instant::now();
            ll.clear();
            mibz2::mtf::mtf(&blk.syms, &mut ll, &mut counts, k).unwrap();
            mtf_ns += t0.elapsed().as_nanos();

            let n = ll.len();
            let try_open = n >= 4096;
            let built = if try_open {
                let t1 = Instant::now();
                let res = open.construct(&ll, &counts, blk.syms.orig_ptr, limit, false);
                con_ns += t1.elapsed().as_nanos();
                res.is_some() && (open.m as usize) * 4 <= n * 3
            } else {
                false
            };

            if !built {
                ledger.fallback_blocks += 1;
                let (c_ns, r_ns) =
                    decode_fallback(&mut seg, &ll, &counts, blk.syms.orig_ptr, &mut pre, &mut out, k);
                con_ns += c_ns;
                eval_ns += r_ns;
            } else {
                ledger.open_blocks += 1;
                let t2 = Instant::now();
                lit_pool.clear();
                ops.clear();
                stops.clear();

                // Acquire ephemeral split-pool island tape + exact sparse count stops in ONE walk over `edges`.
                // Maintain exact RLE1 quartet state `(run_byte, run_len ∈ 0..=4)` across literal/excursion seams!
                let mut cur_lit_start = 0usize;
                let mut run_byte = 0u8;
                let mut run_len = 0u8;
                let mut emitted_pre = 0usize;
                let mut row = open.mark;
                let mut ok = true;

                // Flush current contiguous literal island `[cur_lit_start..lit_pool.len())` into 32B ops.
                #[inline]
                fn flush_lit(lit_start: &mut usize, lit_len: usize, ops: &mut Vec<u32>) {
                    let mut p = *lit_start;
                    while p < lit_len {
                        let chunk = (lit_len - p).min(32);
                        ops.push(((p as u32) << 6) | (chunk as u32));
                        p += chunk;
                    }
                    *lit_start = lit_len;
                }

                // Emit a contiguous slice from `src_pool` (source bit `src_flag`: 0=lit, 1<<31=spelling)
                // while splitting on any exact RLE1 count byte!
                #[inline]
                #[allow(clippy::too_many_arguments)]
                fn emit_slice_checking_rle(
                    slice: &[u8],
                    base_off: usize,
                    src_flag: u32,
                    ops: &mut Vec<u32>,
                    stops: &mut Vec<(u32, u8)>,
                    run_byte: &mut u8,
                    run_len: &mut u8,
                ) {
                    let mut seg_start = 0usize;
                    let mut i = 0usize;
                    let len = slice.len();
                    while i < len {
                        let b = slice[i];
                        if *run_len == 4 {
                            // `b` is an accepted RLE1 count byte! Emit preceding chunk before `i`, then record stop.
                            let mut p = base_off + seg_start;
                            let mut rem = i - seg_start;
                            while rem > 0 {
                                let c = rem.min(32);
                                ops.push(src_flag | ((p as u32) << 6) | (c as u32));
                                p += c;
                                rem -= c;
                            }
                            stops.push((ops.len() as u32, b));
                            *run_len = 0;
                            i += 1;
                            seg_start = i;
                            continue;
                        }
                        if *run_len > 0 && b == *run_byte {
                            *run_len += 1;
                        } else {
                            *run_byte = b;
                            *run_len = 1;
                        }
                        i += 1;
                    }
                    if seg_start < len {
                        let mut p = base_off + seg_start;
                        let mut rem = len - seg_start;
                        while rem > 0 {
                            let c = rem.min(32);
                            ops.push(src_flag | ((p as u32) << 6) | (c as u32));
                            p += c;
                            rem -= c;
                        }
                    }
                }

                // Append bytes into `lit_pool`, splitting cleanly on any RLE1 count byte.
                #[inline]
                fn push_lit_bytes(
                    bytes: &[u8],
                    lit_pool: &mut Vec<u8>,
                    cur_lit_start: &mut usize,
                    ops: &mut Vec<u32>,
                    stops: &mut Vec<(u32, u8)>,
                    run_byte: &mut u8,
                    run_len: &mut u8,
                ) {
                    for &b in bytes {
                        if *run_len == 4 {
                            flush_lit(cur_lit_start, lit_pool.len(), ops);
                            stops.push((ops.len() as u32, b));
                            *run_len = 0;
                        } else {
                            lit_pool.push(b);
                            if *run_len > 0 && b == *run_byte {
                                *run_len += 1;
                            } else {
                                *run_byte = b;
                                *run_len = 1;
                            }
                        }
                    }
                }

                for _ in 0..open.m {
                    let (next, code) = open.step(row);
                    row = next;
                    if code < 256 {
                        emitted_pre += 1;
                        push_lit_bytes(
                            &[code as u8],
                            &mut lit_pool,
                            &mut cur_lit_start,
                            &mut ops,
                            &mut stops,
                            &mut run_byte,
                            &mut run_len,
                        );
                    } else {
                        let wm = open.meta[code as usize];
                        let wlen = wm.len as usize;
                        let off = wm.off as usize;
                        emitted_pre += wlen;
                        let wide_len = wlen - 1;
                        if wide_len >= min_excursion {
                            // Flush any pending literal island before this wide excursion.
                            flush_lit(&mut cur_lit_start, lit_pool.len(), &mut ops);
                            // Reference wide excursion directly in `open.spelling` (zero copy, zero HashMap!).
                            emit_slice_checking_rle(
                                &open.spelling[off..off + wide_len],
                                off,
                                1u32 << 31,
                                &mut ops,
                                &mut stops,
                                &mut run_byte,
                                &mut run_len,
                            );
                            // Trailing thin byte begins the next literal island.
                            let thin_b = open.spelling[off + wide_len];
                            push_lit_bytes(
                                &[thin_b],
                                &mut lit_pool,
                                &mut cur_lit_start,
                                &mut ops,
                                &mut stops,
                                &mut run_byte,
                                &mut run_len,
                            );
                        } else {
                            // Short return: coalesce directly into literal island.
                            push_lit_bytes(
                                &open.spelling[off..off + wlen],
                                &mut lit_pool,
                                &mut cur_lit_start,
                                &mut ops,
                                &mut stops,
                                &mut run_byte,
                                &mut run_len,
                            );
                        }
                    }
                }
                flush_lit(&mut cur_lit_start, lit_pool.len(), &mut ops);
                // Guard against periodic short cycle or unfinished run.
                if emitted_pre != n || run_len == 4 {
                    ok = false;
                }
                lit_pool.extend_from_slice(&[0u8; 32]);
                acq_ns += t2.elapsed().as_nanos();

                if !ok {
                    ledger.open_blocks -= 1;
                    ledger.fallback_blocks += 1;
                    let (c_ns, r_ns) = decode_fallback(
                        &mut seg,
                        &ll,
                        &counts,
                        blk.syms.orig_ptr,
                        &mut pre,
                        &mut out,
                        k,
                    );
                    con_ns += c_ns;
                    eval_ns += r_ns;
                } else {
                    ledger.sparse_stops += stops.len();
                    ledger.logical_intermediate_writes +=
                        lit_pool.len() + 4 * ops.len() + 8 * stops.len();
                    let peak_this = ll.capacity()
                        + open.allocated_bytes()
                        + lit_pool.capacity()
                        + ops.capacity() * 4
                        + stops.capacity() * 8
                        + out.capacity();
                    ledger.peak_worker_bytes = ledger.peak_worker_bytes.max(peak_this);

                    // Evaluate ephemeral split-pool island tape directly into `out`!
                    let t3 = Instant::now();
                    out.resize(n + 32, 0);
                    let mut dst_pos = 0usize;
                    let mut start_op = 0usize;
                    let mut growth = 0isize;
                    for &(stop_op, count) in &stops {
                        let stop_op = stop_op as usize;
                        dst_pos = burst_split(
                            &ops[start_op..stop_op],
                            &lit_pool,
                            &open.spelling,
                            &mut out,
                            dst_pos,
                        );
                        let byte = out[dst_pos - 1];
                        let fill_n = count as usize;
                        growth += fill_n as isize - 1;
                        let need = (n as isize + growth) as usize + 32;
                        if out.len() < need {
                            out.resize(need, 0);
                        }
                        out[dst_pos..dst_pos + fill_n].fill(byte);
                        dst_pos += fill_n;
                        start_op = stop_op;
                    }
                    dst_pos = burst_split(
                        &ops[start_op..],
                        &lit_pool,
                        &open.spelling,
                        &mut out,
                        dst_pos,
                    );
                    out.truncate(dst_pos);
                    eval_ns += t3.elapsed().as_nanos();
                }
            }

            let t4 = Instant::now();
            verify_block(
                &out,
                blk.syms.crc,
                blk.stream_end_crc,
                &mut combined,
                &mut ledger.total_bytes,
                reference,
                k,
            );
            sum = fold(sum, std::hint::black_box(&out));
            crc_ns += t4.elapsed().as_nanos();
        }
    }
    assert_eq!(combined, 0);
    ledger.total_ms = t_all.elapsed().as_secs_f64() * 1e3;
    ledger.mtf_ms = mtf_ns as f64 / 1e6;
    ledger.construct_ms = con_ns as f64 / 1e6;
    ledger.acquire_ms = acq_ns as f64 / 1e6;
    ledger.eval_rle_ms = eval_ns as f64 / 1e6;
    ledger.crc_fold_ms = crc_ns as f64 / 1e6;
    ledger.fold = sum;
    ledger
}

#[inline]
fn burst_split(
    ops: &[u32],
    lit_pool: &[u8],
    spelling: &[u8],
    dst: &mut [u8],
    mut x: usize,
) -> usize {
    for &op in ops {
        let p = ((op & 0x7FFF_FFFF) >> 6) as usize;
        let pool = if (op & 0x8000_0000) != 0 {
            spelling
        } else {
            lit_pool
        };
        dst[x..x + 32].copy_from_slice(&pool[p..p + 32]);
        x += (op & 63) as usize;
    }
    x
}

/// Candidate C2a: Zero-Tape Joint Streaming Acquisition + Inline Direct-to-Out RLE1 (1-lane).
/// Eliminates the literal pool, `ops` tape, AND the 900 KiB pre-RLE1 `temp` buffer completely!
pub fn run_c2_joint_zerotape(
    blocks: &[ScannedBlock],
    copies: usize,
    limit: u32,
    inline_rle: bool,
    k: Kernels,
    reference: Option<&[u8]>,
) -> PaidLedger {
    let mut ledger = PaidLedger {
        arm: if inline_rle {
            format!("C2a_ZEROTAPE_INLINE_RLE_h{limit}")
        } else {
            format!("C2b_ZEROTAPE_AVX2_RLE_h{limit}")
        },
        ..Default::default()
    };
    let mut open = OpenParam::new();
    let mut seg = Segmented::default();
    let mut ll = Vec::with_capacity(900_000);
    let mut pre = Vec::with_capacity(950_000);
    let mut out = Vec::with_capacity(950_000);

    let mut combined = 0u32;
    let mut sum = 0u64;
    let mut mtf_ns = 0u128;
    let mut con_ns = 0u128;
    let mut eval_ns = 0u128;
    let mut crc_ns = 0u128;
    let t_all = Instant::now();

    for _ in 0..copies {
        for blk in blocks {
            let mut counts = [0u32; 256];
            let t0 = Instant::now();
            ll.clear();
            mibz2::mtf::mtf(&blk.syms, &mut ll, &mut counts, k).unwrap();
            mtf_ns += t0.elapsed().as_nanos();

            let n = ll.len();
            let built = if n >= 4096 {
                let t1 = Instant::now();
                let res = open.construct(&ll, &counts, blk.syms.orig_ptr, limit, !inline_rle);
                con_ns += t1.elapsed().as_nanos();
                res.is_some() && (open.m as usize) * 4 <= n * 3
            } else {
                false
            };

            if !built {
                ledger.fallback_blocks += 1;
                let (c_ns, r_ns) =
                    decode_fallback(&mut seg, &ll, &counts, blk.syms.orig_ptr, &mut pre, &mut out, k);
                con_ns += c_ns;
                eval_ns += r_ns;
            } else {
                ledger.open_blocks += 1;
                let t2 = Instant::now();
                if inline_rle {
                    out.clear();
                    out.reserve(n + 1024);
                    let mut row = open.mark;
                    let mut run_byte = 0u8;
                    let mut run_len = 0u8;
                    let mut emitted_pre = 0usize;
                    for _ in 0..open.m {
                        let (next, code) = open.step(row);
                        row = next;
                        if code < 256 {
                            let b = code as u8;
                            emitted_pre += 1;
                            if run_len == 4 {
                                out.resize(out.len() + b as usize, run_byte);
                                run_len = 0;
                            } else {
                                out.push(b);
                                if run_len > 0 && b == run_byte {
                                    run_len += 1;
                                } else {
                                    run_byte = b;
                                    run_len = 1;
                                }
                            }
                        } else {
                            let wm = open.meta[code as usize];
                            let off = wm.off as usize;
                            let wlen = wm.len as usize;
                            emitted_pre += wlen;
                            for &b in &open.spelling[off..off + wlen] {
                                if run_len == 4 {
                                    out.resize(out.len() + b as usize, run_byte);
                                    run_len = 0;
                                } else {
                                    out.push(b);
                                    if run_len > 0 && b == run_byte {
                                        run_len += 1;
                                    } else {
                                        run_byte = b;
                                        run_len = 1;
                                    }
                                }
                            }
                        }
                    }
                    if emitted_pre != n || run_len == 4 {
                        ledger.open_blocks -= 1;
                        ledger.fallback_blocks += 1;
                        let (c_ns, r_ns) = decode_fallback(
                            &mut seg,
                            &ll,
                            &counts,
                            blk.syms.orig_ptr,
                            &mut pre,
                            &mut out,
                            k,
                        );
                        con_ns += c_ns;
                        eval_ns += r_ns;
                    } else {
                        eval_ns += t2.elapsed().as_nanos();
                        let peak_this = ll.capacity() + open.allocated_bytes() + out.capacity();
                        ledger.peak_worker_bytes = ledger.peak_worker_bytes.max(peak_this);
                    }
                } else {
                    // C2b: PackedWord32 + guarded 32B spelling bursts into `pre`, then AVX2 `unrle` -> `out`.
                    pre.resize(n + 32, 0);
                    let mut x = 0usize;
                    let mut row = open.mark;
                    for _ in 0..open.m {
                        let (next, code) = open.step(row);
                        row = next;
                        let wm = open.meta[code as usize];
                        let wlen = wm.len as usize;
                        if x + wlen > n {
                            x = usize::MAX;
                            break;
                        }
                        if wlen <= 32 {
                            pre[x..x + 32].copy_from_slice(&open.packed32[code as usize].bytes);
                            x += wlen;
                        } else {
                            let mut off = wm.off as usize;
                            let mut rem = wlen;
                            while rem > 0 {
                                let c = rem.min(32);
                                pre[x..x + 32].copy_from_slice(&open.spelling[off..off + 32]);
                                x += c;
                                off += c;
                                rem -= c;
                            }
                        }
                    }
                    if x != n {
                        ledger.open_blocks -= 1;
                        ledger.fallback_blocks += 1;
                        let (c_ns, r_ns) = decode_fallback(
                            &mut seg,
                            &ll,
                            &counts,
                            blk.syms.orig_ptr,
                            &mut pre,
                            &mut out,
                            k,
                        );
                        con_ns += c_ns;
                        eval_ns += r_ns;
                    } else {
                        pre.truncate(n);
                        ledger.logical_intermediate_writes += n;
                        out.clear();
                        mibz2::rle::unrle(&pre, &mut out, k).unwrap();
                        eval_ns += t2.elapsed().as_nanos();
                        let peak_this =
                            ll.capacity() + open.allocated_bytes() + pre.capacity() + out.capacity();
                        ledger.peak_worker_bytes = ledger.peak_worker_bytes.max(peak_this);
                    }
                }
            }

            let t4 = Instant::now();
            verify_block(
                &out,
                blk.syms.crc,
                blk.stream_end_crc,
                &mut combined,
                &mut ledger.total_bytes,
                reference,
                k,
            );
            sum = fold(sum, std::hint::black_box(&out));
            crc_ns += t4.elapsed().as_nanos();
        }
    }
    assert_eq!(combined, 0);
    ledger.total_ms = t_all.elapsed().as_secs_f64() * 1e3;
    ledger.mtf_ms = mtf_ns as f64 / 1e6;
    ledger.construct_ms = con_ns as f64 / 1e6;
    ledger.eval_rle_ms = eval_ns as f64 / 1e6;
    ledger.crc_fold_ms = crc_ns as f64 / 1e6;
    ledger.fold = sum;
    ledger
}

/// Exact per-segment RLE1 expansion with inter-segment seam carry (`prev_tail`: 0..=4 bytes).
/// - Fast path (when `prev_tail` is empty and no quartet can straddle `seg` -> `next_first`):
///   calls full AVX2 `mibz2::rle::unrle` directly with zero overhead!
/// - Rare seam path (straddling quartet or incoming `prev_tail`): resolves exact RLE1 carry
///   across the seam, handing any safe interior back to AVX2 `unrle`, and leaving at most
///   `1..=4` uncommitted trailing identical bytes in `prev_tail` for the next segment.
/// Returns `Ok(seam_triggered)` or `Err(())` on `RunUnfinished` at block end.
pub fn unrle_segment_exact(
    prev_tail: &mut Vec<u8>,
    seg: &[u8],
    next_first: Option<u8>,
    out: &mut Vec<u8>,
    k: Kernels,
) -> Result<bool, ()> {
    out.clear();
    let tail_may_cross = match (seg.last().copied(), next_first) {
        (Some(last), Some(nf)) => {
            last == nf
                || (seg.len() >= 4
                    && seg[seg.len() - 4] == last
                    && seg[seg.len() - 3] == last
                    && seg[seg.len() - 2] == last)
        }
        (Some(last), None) => {
            // End of block: safe unless prev_tail is non-empty (normal unrle checks RunUnfinished).
            let _ = last;
            false
        }
        (None, _) => false,
    };

    if prev_tail.is_empty() && !tail_may_cross {
        mibz2::rle::unrle(seg, out, k).map_err(|_| ())?;
        return Ok(false);
    }

    // Rare seam path: exact stateful RLE1 across `prev_tail` + `seg`.
    // Invariant: `run_len` ∈ 0..=4 counts consecutive identical emitted bytes currently at the tail
    // (NOT yet followed by a count byte when `run_len == 4`).
    // Wait: bytes already pushed to `out` are finalized EXCEPT if a quartet starts right at the
    // end of `seg` and needs bytes from `next_first`! Since emitting the 4 `a` bytes themselves
    // is ALWAYS identical whether or not a count follows (only the 5th byte is the count!),
    // we can emit every byte of `a a a a` immediately to `out` and ONLY carry `(run_byte, run_len)`
    // in `prev_tail` (as `run_len` copies of `run_byte`)!
    // Check:
    // - If `run_len == 4`, the 4 `a`'s are ALREADY written to `out`! The NEXT byte `y` is the count
    //   byte: it is NOT emitted literally; instead `y` copies of `run_byte` are appended and `run_len = 0`!
    // - If `run_len < 4`, the `run_len` copies of `run_byte` are ALREADY written to `out`!
    // - Therefore `out` NEVER has to withhold or unwrite a single byte!!
    let mut run_byte = if prev_tail.is_empty() {
        0u8
    } else {
        prev_tail[0]
    };
    let mut run_len = prev_tail.len() as u8;
    prev_tail.clear();

    out.reserve(seg.len() + 64);
    let mut i = 0usize;
    let len = seg.len();

    // If `prev_tail` had a live run, consume until the run finishes or a non-matching byte clears it,
    // so if `tail_may_cross` is false we can immediately hand the bulk of `seg` to AVX2 `unrle`!
    if !tail_may_cross && run_len > 0 {
        while i < len && run_len > 0 {
            let b = seg[i];
            i += 1;
            if run_len == 4 {
                out.resize(out.len() + b as usize, run_byte);
                run_len = 0;
                break;
            } else if b == run_byte {
                out.push(b);
                run_len += 1;
            } else {
                // `b` starts a fresh run of length 1; step back 1 so AVX2 sees `b` cleanly!
                i -= 1;
                run_len = 0;
                break;
            }
        }
        if run_len == 0 && i < len {
            mibz2::rle::unrle(&seg[i..], out, k).map_err(|_| ())?;
            return Ok(true);
        }
    }

    // General exact scalar loop for the remaining bytes of this seam segment.
    while i < len {
        let b = seg[i];
        i += 1;
        if run_len == 4 {
            out.resize(out.len() + b as usize, run_byte);
            run_len = 0;
        } else {
            out.push(b);
            if run_len > 0 && b == run_byte {
                run_len += 1;
            } else {
                run_byte = b;
                run_len = 1;
            }
        }
    }

    if next_first.is_none() {
        if run_len == 4 {
            return Err(());
        }
    } else if run_len > 0 {
        // Carry only the exact trailing run state (`1..=4` copies of `run_byte`) into the next segment.
        prev_tail.resize(run_len as usize, run_byte);
    }
    Ok(true)
}

/// Candidate C4: 4-Lane Relative-Destination L2-Hot Segment Settlement (Zero Slab-Permute-Shift,
/// Zero 301 MB Tape, Zero Count-Seam Splitting).
///
/// - 16 stride-anchored Open segments walked 4 lanes at a time using `PackedWord32` + guarded 32B
///   `spelling` bursts directly into 16 recycled L2-hot per-segment buffers (`~56 KiB` each).
/// - Per-segment AVX2 `unrle_segment_exact` expands each L2-hot segment in cycle order with exact
///   4-byte seam state carry, settling exact final output offsets via one `O(16)` prefix sum.
/// - `flat_place = true` (`C4a_RELDEST_4L_SETTLED`): copies the 16 settled slices once into flat `out`,
///   then `crc32` + `fold` (explicitly pricing contiguous final placement).
/// - `flat_place = false` (`C4b_RELDEST_4L_UNPLACED`): ZERO contiguous 900 KiB output buffer; runs
///   hardware PCLMULQDQ `mibz2::crc::update_with` + `StreamingFold` directly over the 16 L2-hot slices!
pub fn run_c4_reldest_4lane(
    blocks: &[ScannedBlock],
    copies: usize,
    limit: u32,
    flat_place: bool,
    k: Kernels,
    reference: Option<&[u8]>,
) -> PaidLedger {
    const ANCHORS: usize = 16;
    const TAG: u32 = 1 << 31;
    let mut ledger = PaidLedger {
        arm: if flat_place {
            format!("C4a_RELDEST_4L_SETTLED_h{limit}")
        } else {
            format!("C4b_RELDEST_4L_UNPLACED_h{limit}")
        },
        ..Default::default()
    };
    let mut open = OpenParam::new();
    let mut seg_fb = Segmented::default();
    let mut ll = Vec::with_capacity(900_000);
    let mut pre_fb = Vec::with_capacity(900_000);
    let mut out = Vec::with_capacity(if flat_place { 950_000 } else { 64_000 });

    // 16 recycled L2-hot relative-destination segment buffers (~56 KiB each).
    let mut seg_pre: Vec<Vec<u8>> = (0..ANCHORS).map(|_| Vec::with_capacity(72 * 1024)).collect();
    let mut seg_out: Vec<Vec<u8>> = (0..ANCHORS).map(|_| Vec::with_capacity(72 * 1024)).collect();
    let mut prev_tail: Vec<u8> = Vec::with_capacity(8);

    let mut combined = 0u32;
    let mut sum = 0u64;
    let mut mtf_ns = 0u128;
    let mut con_ns = 0u128;
    let mut eval_ns = 0u128;
    let mut place_ns = 0u128;
    let mut crc_ns = 0u128;
    let t_all = Instant::now();

    for _ in 0..copies {
        for blk in blocks {
            let mut counts = [0u32; 256];
            let t0 = Instant::now();
            ll.clear();
            mibz2::mtf::mtf(&blk.syms, &mut ll, &mut counts, k).unwrap();
            mtf_ns += t0.elapsed().as_nanos();

            let n = ll.len();
            let built = if n >= 4096 {
                let t1 = Instant::now();
                let res = open.construct(&ll, &counts, blk.syms.orig_ptr, limit, true);
                con_ns += t1.elapsed().as_nanos();
                res.is_some()
                    && !open.wide_codes
                    && open.m >= 256
                    && (open.m as usize) * 4 <= n * 3
                    && (open.meta.len() - 1) <= ((u32::MAX >> 1) >> open.bits) as usize
            } else {
                false
            };

            let mut used_reldest = false;
            if built {
                let t2 = Instant::now();
                let m = open.m;
                let mask = open.mask;
                let bits = open.bits;

                // Pick 16 distinct stride-spaced anchor rows starting at `open.mark` and tag bit 31.
                let mut anchors = [0u32; ANCHORS];
                let step = m / ANCHORS as u32;
                let mut a_row = open.mark;
                for a in &mut anchors {
                    *a = a_row;
                    open.edges[a_row as usize] |= TAG;
                    a_row += step;
                    if a_row >= m {
                        a_row -= m;
                    }
                }

                // Walk 4 lanes at a time across the 16 anchored segments, emitting each segment
                // ONCE directly into its own relative buffer `seg_pre[seg_idx]` (with +32B guard).
                let mut seg_next = [0u32; ANCHORS];
                let mut total_steps = 0u32;
                let mut total_pre = 0usize;
                let mut walk_ok = true;

                for group in 0..(ANCHORS / 4) {
                    let s0 = group * 4;
                    let mut rows = [
                        anchors[s0],
                        anchors[s0 + 1],
                        anchors[s0 + 2],
                        anchors[s0 + 3],
                    ];
                    let mut done = [false; 4];
                    let mut pos = [0usize; 4];
                    for lane in 0..4 {
                        let buf = &mut seg_pre[s0 + lane];
                        if buf.len() < 4096 + 32 {
                            buf.resize(4096 + 32, 0);
                        }
                    }

                    // 4-lane interleaved memory-level-parallel loop!
                    while !(done[0] && done[1] && done[2] && done[3]) {
                        // Issue 4 independent edge loads together (MLP).
                        let e0 = if done[0] { 0 } else { open.edges[rows[0] as usize] };
                        let e1 = if done[1] { 0 } else { open.edges[rows[1] as usize] };
                        let e2 = if done[2] { 0 } else { open.edges[rows[2] as usize] };
                        let e3 = if done[3] { 0 } else { open.edges[rows[3] as usize] };
                        let es = [e0, e1, e2, e3];

                        for lane in 0..4 {
                            if done[lane] {
                                continue;
                            }
                            let e = es[lane] & !TAG;
                            let next = e & mask;
                            let code = (e >> bits) as usize;
                            let wm = open.meta[code];
                            let wlen = wm.len as usize;
                            let buf = &mut seg_pre[s0 + lane];
                            let x = pos[lane];
                            if x + wlen + 32 > buf.len() {
                                let new_len = (buf.len() * 2).max(x + wlen + 32);
                                buf.resize(new_len, 0);
                            }
                            if wlen <= 32 {
                                buf[x..x + 32].copy_from_slice(&open.packed32[code].bytes);
                            } else {
                                let mut off = wm.off as usize;
                                let mut rem = wlen;
                                let mut wx = x;
                                while rem > 0 {
                                    let c = rem.min(32);
                                    buf[wx..wx + 32]
                                        .copy_from_slice(&open.spelling[off..off + 32]);
                                    wx += c;
                                    off += c;
                                    rem -= c;
                                }
                            }
                            pos[lane] = x + wlen;
                            total_steps += 1;
                            total_pre += wlen;
                            rows[lane] = next;
                            if (open.edges[next as usize] & TAG) != 0 {
                                done[lane] = true;
                                seg_next[s0 + lane] = next;
                            } else if total_steps > m || total_pre > n {
                                walk_ok = false;
                                done = [true; 4];
                                break;
                            }
                        }
                    }
                    for lane in 0..4 {
                        seg_pre[s0 + lane].truncate(pos[lane]);
                    }
                    if !walk_ok {
                        break;
                    }
                }

                // Clear anchor tags.
                for &a in &anchors {
                    open.edges[a as usize] &= !TAG;
                }

                // Recover exact cycle order of the 16 segments starting from `anchors[0] == open.mark`.
                let mut order = [0usize; ANCHORS];
                let mut count_ord = 0usize;
                if walk_ok && total_steps == m && total_pre == n {
                    let mut cur = 0usize;
                    let mut seen_seg = [false; ANCHORS];
                    while count_ord < ANCHORS && !seen_seg[cur] {
                        seen_seg[cur] = true;
                        order[count_ord] = cur;
                        count_ord += 1;
                        let nxt_row = seg_next[cur];
                        if let Some(idx) = anchors.iter().position(|&a| a == nxt_row) {
                            cur = idx;
                        } else {
                            walk_ok = false;
                            break;
                        }
                    }
                    if cur != 0 || count_ord != ANCHORS {
                        walk_ok = false;
                    }
                } else {
                    walk_ok = false;
                }

                if walk_ok {
                    // Expand each L2-hot segment in cycle order with exact seam reconciliation.
                    prev_tail.clear();
                    let mut settled_offsets = [0usize; ANCHORS + 1];
                    let mut rle_ok = true;
                    for ord_i in 0..ANCHORS {
                        let s_idx = order[ord_i];
                        let next_first = if ord_i + 1 < ANCHORS {
                            seg_pre[order[ord_i + 1]].first().copied()
                        } else {
                            None
                        };
                        match unrle_segment_exact(
                            &mut prev_tail,
                            &seg_pre[s_idx],
                            next_first,
                            &mut seg_out[s_idx],
                            k,
                        ) {
                            Ok(seam) => {
                                if seam {
                                    ledger.seam_events += 1;
                                }
                                settled_offsets[ord_i + 1] =
                                    settled_offsets[ord_i] + seg_out[s_idx].len();
                            }
                            Err(()) => {
                                rle_ok = false;
                                break;
                            }
                        }
                    }
                    eval_ns += t2.elapsed().as_nanos();

                    if rle_ok {
                        used_reldest = true;
                        ledger.open_blocks += 1;
                        let total_exp = settled_offsets[ANCHORS];
                        ledger.logical_intermediate_writes += n + if flat_place { total_exp } else { 0 };
                        let seg_mem: usize = seg_pre.iter().map(Vec::capacity).sum::<usize>()
                            + seg_out.iter().map(Vec::capacity).sum::<usize>();
                        let peak_this = ll.capacity()
                            + open.allocated_bytes()
                            + seg_mem
                            + if flat_place { out.capacity() } else { 0 };
                        ledger.peak_worker_bytes = ledger.peak_worker_bytes.max(peak_this);

                        if flat_place {
                            // C4a: settle contiguous placement by 1 sequential memcpy per segment!
                            let tp = Instant::now();
                            out.resize(total_exp, 0);
                            for ord_i in 0..ANCHORS {
                                let s_idx = order[ord_i];
                                let base = settled_offsets[ord_i];
                                let slice = &seg_out[s_idx];
                                out[base..base + slice.len()].copy_from_slice(slice);
                            }
                            place_ns += tp.elapsed().as_nanos();

                            let t4 = Instant::now();
                            verify_block(
                                &out,
                                blk.syms.crc,
                                blk.stream_end_crc,
                                &mut combined,
                                &mut ledger.total_bytes,
                                reference,
                                k,
                            );
                            sum = fold(sum, std::hint::black_box(&out));
                            crc_ns += t4.elapsed().as_nanos();
                        } else {
                            // C4b: ZERO contiguous 900 KiB output buffer!
                            // Incremental hardware PCLMULQDQ CRC-32 + exact StreamingFold over settled L2-hot slices.
                            let t4 = Instant::now();
                            let mut crc_reg = !0u32;
                            let mut sfold = StreamingFold::default();
                            for ord_i in 0..ANCHORS {
                                let slice = &seg_out[order[ord_i]];
                                crc_reg = mibz2::crc::update_with(crc_reg, slice, k);
                                if let Some(raw) = reference {
                                    let p = ledger.total_bytes % raw.len();
                                    assert_eq!(
                                        slice,
                                        &raw[p..p + slice.len()],
                                        "C4b slice parity mismatch at byte {}",
                                        ledger.total_bytes
                                    );
                                }
                                ledger.total_bytes += slice.len();
                                sfold.update(std::hint::black_box(slice));
                            }
                            let blk_crc = !crc_reg;
                            assert_eq!(blk_crc, blk.syms.crc, "C4b CRC mismatch");
                            combined = combined.rotate_left(1) ^ blk_crc;
                            if let Some(end_crc) = blk.stream_end_crc {
                                assert_eq!(combined, end_crc, "C4b combined CRC mismatch");
                                combined = 0;
                            }
                            sum = sum.wrapping_add(sfold.finish());
                            crc_ns += t4.elapsed().as_nanos();
                        }
                    }
                } else {
                    eval_ns += t2.elapsed().as_nanos();
                }
            }

            if !used_reldest {
                ledger.fallback_blocks += 1;
                let (c_ns, r_ns) = decode_fallback(
                    &mut seg_fb,
                    &ll,
                    &counts,
                    blk.syms.orig_ptr,
                    &mut pre_fb,
                    &mut out,
                    k,
                );
                con_ns += c_ns;
                eval_ns += r_ns;
                let t4 = Instant::now();
                verify_block(
                    &out,
                    blk.syms.crc,
                    blk.stream_end_crc,
                    &mut combined,
                    &mut ledger.total_bytes,
                    reference,
                    k,
                );
                sum = fold(sum, std::hint::black_box(&out));
                crc_ns += t4.elapsed().as_nanos();
            }
        }
    }
    assert_eq!(combined, 0);
    ledger.total_ms = t_all.elapsed().as_secs_f64() * 1e3;
    ledger.mtf_ms = mtf_ns as f64 / 1e6;
    ledger.construct_ms = con_ns as f64 / 1e6;
    ledger.eval_rle_ms = eval_ns as f64 / 1e6;
    ledger.place_ms = place_ns as f64 / 1e6;
    ledger.crc_fold_ms = crc_ns as f64 / 1e6;
    ledger.fold = sum;
    ledger
}

/// Candidate C3: 4-Lane Two-Pass Relative-Destination Direct Placement (Zero Slabs, Zero Permute,
/// Zero Backward Shift, Zero 16-Buffer Segment Staging).
///
/// - Pass A (length-only 4-lane walk over `edges`, writing ZERO output bytes): discovers exact
///   segment order and exact pre-RLE1 byte length of each of the 16 anchored segments, settling
///   exact destination offsets `seg_base[0..16]` via an `O(16)` prefix sum.
/// - Pass B (4-lane direct write into settled `pre[seg_base[s]..]` using `PackedWord32` + 32B
///   guarded `spelling` bursts): writes every byte once straight into its final pre-RLE1 slot,
///   then runs AVX2 `unrle` -> `out` -> `crc32` + `fold`.
/// Directly prices whether a zero-write length discovery pass beats 16-buffer L2-hot staging (C4).
pub fn run_c3_reldest_2pass(
    blocks: &[ScannedBlock],
    copies: usize,
    limit: u32,
    k: Kernels,
    reference: Option<&[u8]>,
) -> PaidLedger {
    const ANCHORS: usize = 16;
    const TAG: u32 = 1 << 31;
    let mut ledger = PaidLedger {
        arm: format!("C3_RELDEST_2PASS_h{limit}"),
        ..Default::default()
    };
    let mut open = OpenParam::new();
    let mut seg_fb = Segmented::default();
    let mut ll = Vec::with_capacity(900_000);
    let mut pre = Vec::with_capacity(950_000);
    let mut out = Vec::with_capacity(950_000);

    let mut combined = 0u32;
    let mut sum = 0u64;
    let mut mtf_ns = 0u128;
    let mut con_ns = 0u128;
    let mut acq_ns = 0u128;
    let mut eval_ns = 0u128;
    let mut crc_ns = 0u128;
    let t_all = Instant::now();

    for _ in 0..copies {
        for blk in blocks {
            let mut counts = [0u32; 256];
            let t0 = Instant::now();
            ll.clear();
            mibz2::mtf::mtf(&blk.syms, &mut ll, &mut counts, k).unwrap();
            mtf_ns += t0.elapsed().as_nanos();

            let n = ll.len();
            let built = if n >= 4096 {
                let t1 = Instant::now();
                let res = open.construct(&ll, &counts, blk.syms.orig_ptr, limit, true);
                con_ns += t1.elapsed().as_nanos();
                res.is_some()
                    && !open.wide_codes
                    && open.m >= 256
                    && (open.m as usize) * 4 <= n * 3
                    && (open.meta.len() - 1) <= ((u32::MAX >> 1) >> open.bits) as usize
            } else {
                false
            };

            let mut ok = false;
            if built {
                let ta = Instant::now();
                let m = open.m;
                let mask = open.mask;
                let bits = open.bits;
                let mut anchors = [0u32; ANCHORS];
                let step = m / ANCHORS as u32;
                let mut a_row = open.mark;
                for a in &mut anchors {
                    *a = a_row;
                    open.edges[a_row as usize] |= TAG;
                    a_row += step;
                    if a_row >= m {
                        a_row -= m;
                    }
                }

                // Pass A: zero-write 4-lane length & successor discovery.
                let mut seg_len = [0usize; ANCHORS];
                let mut seg_next = [0u32; ANCHORS];
                let mut total_steps = 0u32;
                let mut total_pre = 0usize;
                let mut walk_ok = true;

                for group in 0..(ANCHORS / 4) {
                    let s0 = group * 4;
                    let mut rows = [
                        anchors[s0],
                        anchors[s0 + 1],
                        anchors[s0 + 2],
                        anchors[s0 + 3],
                    ];
                    let mut done = [false; 4];
                    while !(done[0] && done[1] && done[2] && done[3]) {
                        let e0 = if done[0] { 0 } else { open.edges[rows[0] as usize] };
                        let e1 = if done[1] { 0 } else { open.edges[rows[1] as usize] };
                        let e2 = if done[2] { 0 } else { open.edges[rows[2] as usize] };
                        let e3 = if done[3] { 0 } else { open.edges[rows[3] as usize] };
                        let es = [e0, e1, e2, e3];
                        for lane in 0..4 {
                            if done[lane] {
                                continue;
                            }
                            let e = es[lane] & !TAG;
                            let next = e & mask;
                            let code = (e >> bits) as usize;
                            let wlen = open.meta[code].len as usize;
                            seg_len[s0 + lane] += wlen;
                            total_steps += 1;
                            total_pre += wlen;
                            rows[lane] = next;
                            if (open.edges[next as usize] & TAG) != 0 {
                                done[lane] = true;
                                seg_next[s0 + lane] = next;
                            } else if total_steps > m || total_pre > n {
                                walk_ok = false;
                                done = [true; 4];
                                break;
                            }
                        }
                    }
                    if !walk_ok {
                        break;
                    }
                }

                // Settle exact final pre-RLE1 base offsets via one O(16) prefix sum!
                let mut seg_base = [0usize; ANCHORS];
                if walk_ok && total_steps == m && total_pre == n {
                    let mut cur = 0usize;
                    let mut off = 0usize;
                    let mut seen_seg = [false; ANCHORS];
                    let mut count_ord = 0usize;
                    while count_ord < ANCHORS && !seen_seg[cur] {
                        seen_seg[cur] = true;
                        seg_base[cur] = off;
                        off += seg_len[cur];
                        count_ord += 1;
                        let nxt_row = seg_next[cur];
                        if let Some(idx) = anchors.iter().position(|&a| a == nxt_row) {
                            cur = idx;
                        } else {
                            walk_ok = false;
                            break;
                        }
                    }
                    if cur != 0 || count_ord != ANCHORS || off != n {
                        walk_ok = false;
                    }
                } else {
                    walk_ok = false;
                }
                acq_ns += ta.elapsed().as_nanos();

                if walk_ok {
                    // Pass B: 4-lane direct write straight into settled `pre[seg_base[s]..]`,
                    // writing each byte once with ZERO slab flush / permute / backward shift.
                    // Note: guarded 32B overlapping stores at a segment's tail could overwrite up to
                    // 31 bytes of the next segment if written concurrently, so we save/emit the last
                    // word of each segment or walk segments in cycle order in 4 non-adjacent groups?
                    // Even simpler and 100% safe: if we write segment `s` in `pre[base..base+len]`,
                    // only the final <= 31 bytes of segment `s` can overlap `seg_base[next_s]`.
                    // Running groups of 4 segments that are in cycle order (`ord_i = 0,4,8,12`, etc.):
                    // wait — if `seg_base[cur]` is written sequentially from low to high, a later
                    // segment never overwrites an earlier segment, and an earlier segment's trailing
                    // guard bytes are cleanly overwritten by the next segment's start!
                    // To make 4-lane concurrent writes strictly non-overlapping on arbitrary segment
                    // lengths (even < 32 B!), we simply clamp the last 32 B of each segment with
                    // exact slice copy (no guard bleed into the next segment!).
                    let tb = Instant::now();
                    pre.resize(n + 32, 0);
                    for group in 0..(ANCHORS / 4) {
                        let s0 = group * 4;
                        let mut rows = [
                            anchors[s0],
                            anchors[s0 + 1],
                            anchors[s0 + 2],
                            anchors[s0 + 3],
                        ];
                        let mut pos = [
                            seg_base[s0],
                            seg_base[s0 + 1],
                            seg_base[s0 + 2],
                            seg_base[s0 + 3],
                        ];
                        let end_pos = [
                            seg_base[s0] + seg_len[s0],
                            seg_base[s0 + 1] + seg_len[s0 + 1],
                            seg_base[s0 + 2] + seg_len[s0 + 2],
                            seg_base[s0 + 3] + seg_len[s0 + 3],
                        ];
                        let mut done = [false; 4];
                        while !(done[0] && done[1] && done[2] && done[3]) {
                            let e0 = if done[0] { 0 } else { open.edges[rows[0] as usize] };
                            let e1 = if done[1] { 0 } else { open.edges[rows[1] as usize] };
                            let e2 = if done[2] { 0 } else { open.edges[rows[2] as usize] };
                            let e3 = if done[3] { 0 } else { open.edges[rows[3] as usize] };
                            let es = [e0, e1, e2, e3];
                            for lane in 0..4 {
                                if done[lane] {
                                    continue;
                                }
                                let e = es[lane] & !TAG;
                                let next = e & mask;
                                let code = (e >> bits) as usize;
                                let wm = open.meta[code];
                                let wlen = wm.len as usize;
                                let x = pos[lane];
                                if x + 32 <= end_pos[lane] {
                                    if wlen <= 32 {
                                        pre[x..x + 32]
                                            .copy_from_slice(&open.packed32[code].bytes);
                                    } else {
                                        let mut off = wm.off as usize;
                                        let mut rem = wlen;
                                        let mut wx = x;
                                        while rem > 0 {
                                            if wx + 32 <= end_pos[lane] {
                                                let c = rem.min(32);
                                                pre[wx..wx + 32].copy_from_slice(
                                                    &open.spelling[off..off + 32],
                                                );
                                                wx += c;
                                                off += c;
                                                rem -= c;
                                            } else {
                                                pre[wx..wx + rem].copy_from_slice(
                                                    &open.spelling[off..off + rem],
                                                );
                                                break;
                                            }
                                        }
                                    }
                                } else if code < 256 {
                                    pre[x] = code as u8;
                                } else {
                                    let off = wm.off as usize;
                                    pre[x..x + wlen]
                                        .copy_from_slice(&open.spelling[off..off + wlen]);
                                }
                                pos[lane] = x + wlen;
                                rows[lane] = next;
                                if (open.edges[next as usize] & TAG) != 0 {
                                    done[lane] = true;
                                }
                            }
                        }
                    }
                    pre.truncate(n);
                    out.clear();
                    mibz2::rle::unrle(&pre, &mut out, k).unwrap();
                    eval_ns += tb.elapsed().as_nanos();
                    ok = true;
                    ledger.open_blocks += 1;
                    ledger.logical_intermediate_writes += n;
                    let peak_this =
                        ll.capacity() + open.allocated_bytes() + pre.capacity() + out.capacity();
                    ledger.peak_worker_bytes = ledger.peak_worker_bytes.max(peak_this);
                }

                for &a in &anchors {
                    open.edges[a as usize] &= !TAG;
                }
            }

            if !ok {
                ledger.fallback_blocks += 1;
                let (c_ns, r_ns) = decode_fallback(
                    &mut seg_fb,
                    &ll,
                    &counts,
                    blk.syms.orig_ptr,
                    &mut pre,
                    &mut out,
                    k,
                );
                con_ns += c_ns;
                eval_ns += r_ns;
            }

            let t4 = Instant::now();
            verify_block(
                &out,
                blk.syms.crc,
                blk.stream_end_crc,
                &mut combined,
                &mut ledger.total_bytes,
                reference,
                k,
            );
            sum = fold(sum, std::hint::black_box(&out));
            crc_ns += t4.elapsed().as_nanos();
        }
    }
    assert_eq!(combined, 0);
    ledger.total_ms = t_all.elapsed().as_secs_f64() * 1e3;
    ledger.mtf_ms = mtf_ns as f64 / 1e6;
    ledger.construct_ms = con_ns as f64 / 1e6;
    ledger.acquire_ms = acq_ns as f64 / 1e6;
    ledger.eval_rle_ms = eval_ns as f64 / 1e6;
    ledger.crc_fold_ms = crc_ns as f64 / 1e6;
    ledger.fold = sum;
    ledger
}
