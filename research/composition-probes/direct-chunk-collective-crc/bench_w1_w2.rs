#![forbid(unsafe_code)]

#[allow(dead_code)]
#[path = "../island-loans-i9/cursor.rs"]
mod cursor;
#[allow(dead_code)]
#[path = "../deferred-placement/fold.rs"]
mod fold;
#[allow(dead_code)]
#[path = "../island-loans-i9/lap.rs"]
mod lap;
#[allow(dead_code)]
#[path = "../deferred-placement/layout.rs"]
mod layout;
#[allow(dead_code)]
#[path = "../deferred-placement/price.rs"]
mod price;
#[allow(dead_code)]
#[path = "../deferred-placement/priority.rs"]
mod priority;
#[allow(dead_code)]
#[path = "../island-loans-i9/tape.rs"]
mod tape;

extern crate simd_crc;

use fold::Fold;
use mibz2::{crc, Kernels};
use simd_crc::{PieceSummary, Span};
use std::time::Instant;

struct BlockW1 {
    crc: u32,
    stream_id: usize,
    expanded_len: usize,
    /// Whole contiguous logical output (padded +16B red zone) for A0 floor.
    whole: Vec<u8>,
    /// Physical layouts: 0 = Natural, 1 = Stable, 2 = Row (each padded +16B red zone).
    phys_bufs: [Vec<u8>; 3],
    spans: [Vec<Span>; 3],
    orders: [Vec<u16>; 3],
}

struct BlockW2 {
    crc: u32,
    stream_id: usize,
    expanded_len: usize,
    phys_buf: Vec<u8>,
    spans: Vec<Span>,
    order: [Vec<u16>; 2],
}

fn expand_rle1(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let b = raw[i];
        out.push(b);
        if i + 3 < raw.len() && raw[i + 1] == b && raw[i + 2] == b && raw[i + 3] == b {
            out.push(b);
            out.push(b);
            out.push(b);
            let cnt = raw[i + 4] as usize;
            out.resize(out.len() + cnt, b);
            i += 5;
        } else {
            i += 1;
        }
    }
    out
}

fn build_w1_blocks(data: &[u8], k: Kernels) -> (Vec<BlockW1>, Vec<u32>) {
    let mut blocks = Vec::with_capacity(431);
    let mut stream_want_crcs = Vec::new();
    let cur_stream = std::cell::Cell::new(0usize);
    let mut sums = priority::Totals::default();
    let mut total_expanded = 0usize;
    let mut total_table = 0usize;
    let mut total_whole = 0usize;

    priority::scan(
        data,
        |b, active| {
            let l = lap::Lap::new(b);
            let d = priority::Partition::select(b, active, &l.bytes, &mut sums);
            let mut whole = expand_rle1(&l.bytes);
            let expanded_len = whole.len();
            assert_eq!(crc::crc32(&whole, k), b.crc);
            whole.resize(expanded_len + 16, 0);

            total_expanded += expanded_len;
            total_whole += simd_crc::shipped_table_lookups(expanded_len);
            for &(n, _) in &d.expanded {
                total_table += simd_crc::shipped_table_lookups(n);
            }

            let storages = [
                priority::Storage::Natural,
                priority::Storage::Stable,
                priority::Storage::Row,
            ];
            let mut phys_bufs: [Vec<u8>; 3] = Default::default();
            let mut spans: [Vec<Span>; 3] = Default::default();
            let mut orders: [Vec<u16>; 3] = Default::default();

            for (si, &st) in storages.iter().enumerate() {
                let layout = d.layout(st);
                let mut buf = Vec::with_capacity(expanded_len + 16);
                let mut sp = Vec::with_capacity(layout.spans.len());
                for r in &layout.spans {
                    let start = buf.len() as u32;
                    let piece_exp = expand_rle1(&l.bytes[r.clone()]);
                    buf.extend_from_slice(&piece_exp);
                    sp.push(Span {
                        start,
                        len: piece_exp.len() as u32,
                    });
                }
                assert_eq!(buf.len(), expanded_len);
                buf.resize(expanded_len + 16, 0);
                phys_bufs[si] = buf;
                spans[si] = sp;
                orders[si] = layout.order[0].clone();
            }

            blocks.push(BlockW1 {
                crc: b.crc,
                stream_id: cur_stream.get(),
                expanded_len,
                whole,
                phys_bufs,
                spans,
                orders,
            });
        },
        |scrc| {
            stream_want_crcs.push(scrc);
            cur_stream.set(cur_stream.get() + 1);
        },
    );

    assert_eq!(blocks.len(), 431);
    assert_eq!(stream_want_crcs.len(), 12);
    assert_eq!(total_expanded, 209_700_196);
    assert_eq!(sums.pieces, 3_992_660);
    assert_eq!(total_table, 191_735_268);
    assert_eq!(total_whole, 28_004);
    eprintln!(
        "[W1] built 431 blocks, 12 streams, expanded={total_expanded} B, pieces={}, shipped_lookups={total_table}, whole_lookups={total_whole}",
        sums.pieces
    );
    (blocks, stream_want_crcs)
}

fn build_w2_blocks(data: &[u8]) -> (Vec<BlockW2>, Vec<u32>) {
    let choices = layout::selections();
    let mut blocks = Vec::with_capacity(431);
    let mut stream_want_crcs = Vec::new();
    let cur_stream = std::cell::Cell::new(0usize);
    let mut id = 0usize;
    let mut total_pieces_changed = 0usize;
    lap::scan(
        data,
        |b| {
            let (l, partition) = layout::Pieces::from(b, &choices[id]);
            let spelling = partition.spelling(&l, b.crc);
            let mut out = Vec::new();
            let mut offsets = Vec::new();
            spelling.render(&mut out, &mut offsets);
            let expanded_len = out.len();
            let count = offsets.len() - 1;
            if count > 1 {
                total_pieces_changed += count;
            }
            let mut spans = Vec::with_capacity(count);
            for w in offsets.windows(2) {
                spans.push(Span {
                    start: w[0] as u32,
                    len: (w[1] - w[0]) as u32,
                });
            }
            out.resize(expanded_len + 16, 0);
            blocks.push(BlockW2 {
                crc: b.crc,
                stream_id: cur_stream.get(),
                expanded_len,
                phys_buf: out,
                spans,
                order: partition.order,
            });
            id += 1;
        },
        |scrc| {
            stream_want_crcs.push(scrc);
            cur_stream.set(cur_stream.get() + 1);
        },
    );
    assert_eq!(blocks.len(), 431);
    assert_eq!(stream_want_crcs.len(), 12);
    assert_eq!(total_pieces_changed, 12_068);
    eprintln!("[W2] built 431 blocks, 12 streams (233 changed, {total_pieces_changed} pieces, dual orders)");
    (blocks, stream_want_crcs)
}

fn median_iqr(mut v: Vec<f64>) -> (f64, f64, f64) {
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    let med = v[n / 2];
    let q1 = v[n / 4];
    let q3 = v[(3 * n) / 4];
    (med, q3 - q1, v[0])
}

fn fold_whole(bytes: &[u8]) -> u64 {
    let mut f = Fold::default();
    f.feed(bytes);
    f.finish()
}

fn fold_logical_pieces(buf: &[u8], spans: &[Span], order: &[u16]) -> u64 {
    let mut f = Fold::default();
    for &ord in order {
        let sp = spans[ord as usize];
        f.feed(&buf[sp.start as usize..(sp.start + sp.len) as usize]);
    }
    f.finish()
}

fn run_w1_benchmarks(blocks: &[BlockW1], stream_want_crcs: &[u32], k: Kernels) {
    let total_bytes = 209_700_196.0f64;

    // 1. Verify 100% bit-exactness on ALL 431 blocks, 12 streams & ALL 3 layouts + count ops
    let mut scratch = Vec::new();
    let mut gather_buf = Vec::with_capacity(1 << 20);
    let mut fold_check = 0u64;
    let mut ops_m1a_total = simd_crc::OpCounts::default();
    let mut coal_runs = [0usize; 3];
    let mut stream_acc = vec![0u32; stream_want_crcs.len()];

    for b in blocks {
        let want_fold = fold_whole(&b.whole[..b.expanded_len]);
        fold_check = fold_check.wrapping_add(want_fold);

        let c_a0 = crc::crc32(&b.whole[..b.expanded_len], k);
        assert_eq!(c_a0, b.crc);
        stream_acc[b.stream_id] = stream_acc[b.stream_id].rotate_left(1) ^ c_a0;

        let op = simd_crc::count_ops_m1a(&b.spans[2], &b.orders[2]);
        ops_m1a_total.table_lookups += op.table_lookups;
        ops_m1a_total.clmuls += op.clmuls;
        ops_m1a_total.barretts += op.barretts;
        ops_m1a_total.pieces_processed += op.pieces_processed;
        ops_m1a_total.groups_processed += op.groups_processed;

        for si in 0..3 {
            let buf = &b.phys_bufs[si];
            let sp = &b.spans[si];
            let ord = &b.orders[si];

            // Count coalesced runs
            let mut suf = vec![0u32; sp.len()];
            let mut s = b.expanded_len;
            for &o in ord {
                s -= sp[o as usize].len as usize;
                suf[o as usize] = s as u32;
            }
            let mut i = 0;
            while i < sp.len() {
                let mut end_p = sp[i].start + sp[i].len;
                let mut end_s = suf[i];
                i += 1;
                while i < sp.len() && sp[i].start == end_p && suf[i] + sp[i].len == end_s {
                    end_p += sp[i].len;
                    end_s = suf[i];
                    i += 1;
                }
                coal_runs[si] += 1;
            }

            // A1 shipped
            let mut st = !0u32;
            for &o in ord {
                let x = sp[o as usize];
                st = crc::update_with(st, &buf[x.start as usize..(x.start + x.len) as usize], k);
            }
            assert_eq!(!st, b.crc, "A1 mismatch");

            // A2 short16+Barrett
            assert_eq!(
                simd_crc::verify_short16_barrett(buf, b.expanded_len, sp, ord, k),
                b.crc,
                "A2 mismatch"
            );

            // A3 gather + whole
            gather_buf.clear();
            for &o in ord {
                let x = sp[o as usize];
                gather_buf.extend_from_slice(&buf[x.start as usize..(x.start + x.len) as usize]);
            }
            assert_eq!(crc::crc32(&gather_buf, k), b.crc, "A3 mismatch");

            // M1a
            assert_eq!(
                simd_crc::verify_m1a_logical(buf, b.expanded_len, sp, ord, k),
                b.crc,
                "M1a mismatch"
            );

            // M1b & M1b-coal
            assert_eq!(
                simd_crc::verify_m1b_physical(buf, b.expanded_len, sp, ord, false, &mut scratch, k),
                b.crc,
                "M1b mismatch"
            );
            assert_eq!(
                simd_crc::verify_m1b_physical(buf, b.expanded_len, sp, ord, true, &mut scratch, k),
                b.crc,
                "M1b-coal mismatch"
            );

            // Fold-log & Fold-phys & M1b-joint
            assert_eq!(fold_logical_pieces(buf, sp, ord), want_fold, "Fold-log mismatch");
            assert_eq!(
                simd_crc::verify_fold_physical_only(buf, b.expanded_len, sp, ord, &mut scratch),
                want_fold,
                "Fold-phys mismatch"
            );
            let (jc, jf) =
                simd_crc::verify_m1b_physical_joint_fold(buf, b.expanded_len, sp, ord, &mut scratch, k);
            assert_eq!((jc, jf), (b.crc, want_fold), "M1b-joint mismatch");
        }
    }
    assert_eq!(stream_acc, stream_want_crcs, "W1 12/12 stream combined CRCs");
    assert_eq!(fold_check.wrapping_mul(4), 2207528678264994632);
    println!("W1_EXACT\t431/431_blocks\t12/12_streams\t3/3_layouts\tfold_x4={}", fold_check.wrapping_mul(4));
    println!(
        "W1_OPS_M1A\tlookups={}\tclmuls={}\tbarretts={}\tpieces={}\tgroups={}\tcoal_runs_nat={}\tcoal_runs_stable={}\tcoal_runs_row={}",
        ops_m1a_total.table_lookups,
        ops_m1a_total.clmuls,
        ops_m1a_total.barretts,
        ops_m1a_total.pieces_processed,
        ops_m1a_total.groups_processed,
        coal_runs[0],
        coal_runs[1],
        coal_runs[2]
    );

    // 2. Interleaved timed rounds (1 warmup + 11 timed)
    let rounds = 11usize;
    let layout_names = ["Natural", "Stable", "Row"];

    // Arms per layout:
    // 0: A0_whole_crc (shared floor)
    // 1: A1_shipped_crc
    // 2: A2_short16_barrett_crc
    // 3: A3_gather_clmul_crc
    // 4: M1a_direct_chunk_log_crc
    // 5: M1b_direct_chunk_phys_crc
    // 6: M1b_coal_phys_crc
    // 7: Fold_whole_only
    // 8: Fold_logical_only
    // 9: Fold_physical_only
    // 10: Joint_A1_plus_Fold_log
    // 11: Joint_A3_gather_CRC_Fold
    // 12: Joint_M1a_plus_Fold_log
    // 13: Joint_M1b_phys_CRC_Fold
    let arm_names = [
        "A0_whole_crc",
        "A1_shipped_crc",
        "A2_short16_barrett_crc",
        "A3_gather_clmul_crc",
        "M1a_direct_chunk_log",
        "M1b_direct_chunk_phys",
        "M1b_coal_phys",
        "Fold_whole",
        "Fold_log_only",
        "Fold_phys_only",
        "Joint_A1_Fold_log",
        "Joint_A3_gather_CRC_Fold",
        "Joint_M1a_Fold_log",
        "Joint_M1b_phys_CRC_Fold",
    ];
    let n_arms = arm_names.len();
    let mut times: Vec<Vec<Vec<f64>>> = vec![vec![Vec::with_capacity(rounds); n_arms]; 3];

    let mut black_box = 0u64;
    for r in 0..=rounds {
        for si in 0..3 {
            for arm in 0..n_arms {
                let t0 = Instant::now();
                let mut acc = 0u64;
                for b in blocks {
                    let buf = &b.phys_bufs[si];
                    let sp = &b.spans[si];
                    let ord = &b.orders[si];
                    match arm {
                        0 => {
                            acc ^= crc::crc32(&b.whole[..b.expanded_len], k) as u64;
                        }
                        1 => {
                            let mut st = !0u32;
                            for &o in ord {
                                let x = sp[o as usize];
                                st = crc::update_with(
                                    st,
                                    &buf[x.start as usize..(x.start + x.len) as usize],
                                    k,
                                );
                            }
                            acc ^= (!st) as u64;
                        }
                        2 => {
                            acc ^= simd_crc::verify_short16_barrett(buf, b.expanded_len, sp, ord, k)
                                as u64;
                        }
                        3 => {
                            gather_buf.clear();
                            for &o in ord {
                                let x = sp[o as usize];
                                gather_buf.extend_from_slice(
                                    &buf[x.start as usize..(x.start + x.len) as usize],
                                );
                            }
                            acc ^= crc::crc32(&gather_buf, k) as u64;
                        }
                        4 => {
                            acc ^= simd_crc::verify_m1a_logical(buf, b.expanded_len, sp, ord, k)
                                as u64;
                        }
                        5 => {
                            acc ^= simd_crc::verify_m1b_physical(
                                buf,
                                b.expanded_len,
                                sp,
                                ord,
                                false,
                                &mut scratch,
                                k,
                            ) as u64;
                        }
                        6 => {
                            acc ^= simd_crc::verify_m1b_physical(
                                buf,
                                b.expanded_len,
                                sp,
                                ord,
                                true,
                                &mut scratch,
                                k,
                            ) as u64;
                        }
                        7 => {
                            acc = acc.wrapping_add(fold_whole(&b.whole[..b.expanded_len]));
                        }
                        8 => {
                            acc = acc.wrapping_add(fold_logical_pieces(buf, sp, ord));
                        }
                        9 => {
                            acc = acc.wrapping_add(simd_crc::verify_fold_physical_only(
                                buf,
                                b.expanded_len,
                                sp,
                                ord,
                                &mut scratch,
                            ));
                        }
                        10 => {
                            let mut st = !0u32;
                            let mut f = Fold::default();
                            for &o in ord {
                                let x = sp[o as usize];
                                let sl = &buf[x.start as usize..(x.start + x.len) as usize];
                                st = crc::update_with(st, sl, k);
                                f.feed(sl);
                            }
                            acc ^= (!st) as u64 ^ f.finish();
                        }
                        11 => {
                            gather_buf.clear();
                            for &o in ord {
                                let x = sp[o as usize];
                                gather_buf.extend_from_slice(
                                    &buf[x.start as usize..(x.start + x.len) as usize],
                                );
                            }
                            let c = crc::crc32(&gather_buf, k) as u64;
                            let f = fold_whole(&gather_buf);
                            acc ^= c ^ f;
                        }
                        12 => {
                            let c =
                                simd_crc::verify_m1a_logical(buf, b.expanded_len, sp, ord, k) as u64;
                            let f = fold_logical_pieces(buf, sp, ord);
                            acc ^= c ^ f;
                        }
                        13 => {
                            let (c, f) = simd_crc::verify_m1b_physical_joint_fold(
                                buf,
                                b.expanded_len,
                                sp,
                                ord,
                                &mut scratch,
                                k,
                            );
                            acc ^= (c as u64) ^ f;
                        }
                        _ => unreachable!(),
                    }
                }
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                black_box ^= acc;
                if r > 0 {
                    times[si][arm].push(ms);
                }
            }
        }
    }

    println!("\n=== W1 FULL-CORPUS STREAMING (209.70 MB, 431 blocks, 3,992,660 pieces, N={rounds}) ===");
    println!("layout\tarm\tmedian_ms\tiqr_ms\tmin_ms\teff_GBs\tratio_vs_A0\tspeedup_vs_A1\tspeedup_vs_A2");
    for si in 0..3 {
        let (a0_med, _, _) = median_iqr(times[si][0].clone());
        let (a1_med, _, _) = median_iqr(times[si][1].clone());
        let (a2_med, _, _) = median_iqr(times[si][2].clone());
        for arm in 0..n_arms {
            let (med, iqr, min) = median_iqr(times[si][arm].clone());
            let gbs = (total_bytes / 1e9) / (med / 1000.0);
            println!(
                "{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}x\t{:.3}x\t{:.3}x",
                layout_names[si],
                arm_names[arm],
                med,
                iqr,
                min,
                gbs,
                med / a0_med,
                a1_med / med,
                a2_med / med
            );
        }
    }

    // 3. Hot-L2/L3 per-block micro-dissection on 5 representative dense blocks (Row layout)
    // Pick the 5 blocks with highest piece counts (most heavily fragmented)
    let mut dense_ids: Vec<usize> = (0..blocks.len()).collect();
    dense_ids.sort_by_key(|&i| std::cmp::Reverse(blocks[i].spans[2].len()));
    dense_ids.truncate(5);
    let rep_reps = 40usize;
    let rep_bytes: usize = dense_ids.iter().map(|&i| blocks[i].expanded_len).sum();
    let rep_pieces: usize = dense_ids.iter().map(|&i| blocks[i].spans[2].len()).sum();
    println!(
        "\n=== W1 HOT-CACHE PER-BLOCK (top-5 most fragmented blocks, {} B, {} pieces, Row layout, {rep_reps}x per block) ===",
        rep_bytes, rep_pieces
    );
    println!("arm\tmedian_ms\teff_GBs\tspeedup_vs_A1\tspeedup_vs_A2");
    let hot_arms = [0, 1, 2, 3, 4, 5, 6];
    let mut hot_times = vec![Vec::with_capacity(rounds); hot_arms.len()];
    for r in 0..=rounds {
        for (hi, &arm) in hot_arms.iter().enumerate() {
            let t0 = Instant::now();
            let mut acc = 0u64;
            for &bid in &dense_ids {
                let b = &blocks[bid];
                let buf = &b.phys_bufs[2];
                let sp = &b.spans[2];
                let ord = &b.orders[2];
                for _ in 0..rep_reps {
                    match arm {
                        0 => acc ^= crc::crc32(&b.whole[..b.expanded_len], k) as u64,
                        1 => {
                            let mut st = !0u32;
                            for &o in ord {
                                let x = sp[o as usize];
                                st = crc::update_with(
                                    st,
                                    &buf[x.start as usize..(x.start + x.len) as usize],
                                    k,
                                );
                            }
                            acc ^= (!st) as u64;
                        }
                        2 => {
                            acc ^= simd_crc::verify_short16_barrett(buf, b.expanded_len, sp, ord, k)
                                as u64;
                        }
                        3 => {
                            gather_buf.clear();
                            for &o in ord {
                                let x = sp[o as usize];
                                gather_buf.extend_from_slice(
                                    &buf[x.start as usize..(x.start + x.len) as usize],
                                );
                            }
                            acc ^= crc::crc32(&gather_buf, k) as u64;
                        }
                        4 => {
                            acc ^= simd_crc::verify_m1a_logical(buf, b.expanded_len, sp, ord, k)
                                as u64;
                        }
                        5 => {
                            acc ^= simd_crc::verify_m1b_physical(
                                buf,
                                b.expanded_len,
                                sp,
                                ord,
                                false,
                                &mut scratch,
                                k,
                            ) as u64;
                        }
                        6 => {
                            acc ^= simd_crc::verify_m1b_physical(
                                buf,
                                b.expanded_len,
                                sp,
                                ord,
                                true,
                                &mut scratch,
                                k,
                            ) as u64;
                        }
                        _ => unreachable!(),
                    }
                }
            }
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            black_box ^= acc;
            if r > 0 {
                hot_times[hi].push(ms);
            }
        }
    }
    let (ha1, _, _) = median_iqr(hot_times[1].clone());
    let (ha2, _, _) = median_iqr(hot_times[2].clone());
    for (hi, &arm) in hot_arms.iter().enumerate() {
        let (med, _, _) = median_iqr(hot_times[hi].clone());
        let gbs = ((rep_bytes * rep_reps) as f64 / 1e9) / (med / 1000.0);
        println!(
            "{}\t{:.3}\t{:.3}\t{:.3}x\t{:.3}x",
            arm_names[arm],
            med,
            gbs,
            ha1 / med,
            ha2 / med
        );
    }
    eprintln!("black_box_w1={black_box}");
}

fn run_w2_benchmarks(blocks: &[BlockW2], stream_want_crcs: &[u32], k: Kernels) {
    let total_bytes = 209_700_196.0f64;
    let mut summaries: Vec<PieceSummary> = Vec::new();
    let mut suf0: Vec<u32> = Vec::new();
    let mut scratch: Vec<u32> = Vec::new();
    let mut gather_buf: Vec<u8> = Vec::with_capacity(1 << 20);

    // 1. Exact verification across ALL 431 blocks, 12 streams, BOTH orders
    let mut folds_ref = [0u64; 2];
    let mut stream_acc = [vec![0u32; stream_want_crcs.len()], vec![0u32; stream_want_crcs.len()]];
    let mut total_moved = 0usize;
    let mut total_pieces = 0usize;
    for b in blocks {
        total_pieces += b.spans.len();
        let mut ref_f = [0u64; 2];
        for side in 0..2 {
            let mut st = !0u32;
            let mut f = Fold::default();
            for &o in &b.order[side] {
                let x = b.spans[o as usize];
                let sl = &b.phys_buf[x.start as usize..(x.start + x.len) as usize];
                st = crc::update_with(st, sl, k);
                f.feed(sl);
            }
            assert_eq!(!st, b.crc, "W2 A1 mismatch side={side}");
            ref_f[side] = f.finish();
            folds_ref[side] = folds_ref[side].wrapping_add(ref_f[side]);

            let c_m1a = simd_crc::verify_m1a_logical(
                &b.phys_buf,
                b.expanded_len,
                &b.spans,
                &b.order[side],
                k,
            );
            assert_eq!(c_m1a, b.crc, "W2 M1a mismatch");

            let (jc, jf) = simd_crc::verify_m1b_physical_joint_fold(
                &b.phys_buf,
                b.expanded_len,
                &b.spans,
                &b.order[side],
                &mut scratch,
                k,
            );
            assert_eq!((jc, jf), (b.crc, ref_f[side]), "W2 M1b-joint mismatch");
        }
        let (c0, f0, c1, f1, moved) = simd_crc::verify_m3a_dual_order(
            &b.phys_buf,
            b.expanded_len,
            &b.spans,
            &b.order[0],
            &b.order[1],
            &mut summaries,
            &mut suf0,
            k,
        );
        assert_eq!((c0, f0, c1, f1), (b.crc, ref_f[0], b.crc, ref_f[1]), "W2 M3a mismatch");
        stream_acc[0][b.stream_id] = stream_acc[0][b.stream_id].rotate_left(1) ^ c0;
        stream_acc[1][b.stream_id] = stream_acc[1][b.stream_id].rotate_left(1) ^ c1;
        total_moved += moved;
    }
    assert_eq!(stream_acc[0], stream_want_crcs, "W2 Order 0 12/12 stream CRCs");
    assert_eq!(stream_acc[1], stream_want_crcs, "W2 Order 1 12/12 stream CRCs");
    assert_eq!(folds_ref[0].wrapping_mul(4), 2207528678264994632);
    let summary_bytes = total_pieces * std::mem::size_of::<PieceSummary>();
    println!(
        "\nW2_EXACT\t431/431_blocks\t12/12_streams\tdual_orders\tfold0_x4={}\tfold1={}\ttotal_pieces={}\tmoved_pieces={}\tsummary_bytes={}",
        folds_ref[0].wrapping_mul(4),
        folds_ref[1],
        total_pieces,
        total_moved,
        summary_bytes
    );

    // 2. Interleaved timed rounds (1 warmup + 11 timed)
    let rounds = 11usize;
    let arm_names = [
        "W2_A1_shipped_CRC_Fold_both_orders",
        "W2_A3_gather_CRC_Fold_both_orders",
        "W2_M1b_phys_joint_both_orders",
        "W2_M3a_pass1_summaries_and_order0",
        "W2_M3a_pass2_order1_sparse_delta_ONLY",
        "W2_M3a_total_both_orders",
    ];
    let n_arms = arm_names.len();
    let mut times = vec![Vec::with_capacity(rounds); n_arms];

    // Pre-allocated per-block summary store for split Pass 1 / Pass 2 measurement
    let mut all_summaries: Vec<Vec<PieceSummary>> = vec![Vec::new(); blocks.len()];
    let mut all_suf0: Vec<Vec<u32>> = vec![Vec::new(); blocks.len()];
    let mut all_acc0: Vec<[u64; 2]> = vec![[0; 2]; blocks.len()];

    let mut black_box = 0u64;
    for r in 0..=rounds {
        for arm in 0..n_arms {
            let t0 = Instant::now();
            let mut acc = 0u64;
            match arm {
                0 => {
                    for b in blocks {
                        for side in 0..2 {
                            let mut st = !0u32;
                            let mut f = Fold::default();
                            for &o in &b.order[side] {
                                let x = b.spans[o as usize];
                                let sl = &b.phys_buf[x.start as usize..(x.start + x.len) as usize];
                                st = crc::update_with(st, sl, k);
                                f.feed(sl);
                            }
                            acc ^= (!st) as u64 ^ f.finish();
                        }
                    }
                }
                1 => {
                    for b in blocks {
                        for side in 0..2 {
                            gather_buf.clear();
                            for &o in &b.order[side] {
                                let x = b.spans[o as usize];
                                gather_buf.extend_from_slice(
                                    &b.phys_buf[x.start as usize..(x.start + x.len) as usize],
                                );
                            }
                            let c = crc::crc32(&gather_buf, k) as u64;
                            let f = fold_whole(&gather_buf);
                            acc ^= c ^ f;
                        }
                    }
                }
                2 => {
                    for b in blocks {
                        for side in 0..2 {
                            let (c, f) = simd_crc::verify_m1b_physical_joint_fold(
                                &b.phys_buf,
                                b.expanded_len,
                                &b.spans,
                                &b.order[side],
                                &mut scratch,
                                k,
                            );
                            acc ^= (c as u64) ^ f;
                        }
                    }
                }
                3 => {
                    for (bi, b) in blocks.iter().enumerate() {
                        let (c0, f0, a0) = simd_crc::verify_m3a_pass1(
                            &b.phys_buf,
                            b.expanded_len,
                            &b.spans,
                            &b.order[0],
                            &mut all_summaries[bi],
                            &mut all_suf0[bi],
                            k,
                        );
                        all_acc0[bi] = a0;
                        acc ^= (c0 as u64) ^ f0;
                    }
                }
                4 => {
                    for (bi, b) in blocks.iter().enumerate() {
                        let (c1, f1, m) = simd_crc::verify_m3a_pass2_delta(
                            &b.phys_buf,
                            b.expanded_len,
                            &b.spans,
                            &all_summaries[bi],
                            all_acc0[bi],
                            &all_suf0[bi],
                            &b.order[1],
                            k,
                        );
                        acc ^= (c1 as u64) ^ f1 ^ (m as u64);
                    }
                }
                5 => {
                    for b in blocks {
                        let (c0, f0, c1, f1, _) = simd_crc::verify_m3a_dual_order(
                            &b.phys_buf,
                            b.expanded_len,
                            &b.spans,
                            &b.order[0],
                            &b.order[1],
                            &mut summaries,
                            &mut suf0,
                            k,
                        );
                        acc ^= (c0 as u64) ^ f0 ^ (c1 as u64) ^ f1;
                    }
                }
                _ => unreachable!(),
            }
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            black_box ^= acc;
            if r > 0 {
                times[arm].push(ms);
            }
        }
    }

    println!("\n=== W2 DUAL-ORDER DEFERRED PLACEMENT (209.70 MB x 2 orders = 419.40 MB logical, 12,068 pieces, N={rounds}) ===");
    println!("arm\tmedian_ms\tiqr_ms\tmin_ms\teff_GBs\tspeedup_vs_A1_both");
    let (a1_both, _, _) = median_iqr(times[0].clone());
    for arm in 0..n_arms {
        let (med, iqr, min) = median_iqr(times[arm].clone());
        let denom_bytes = if arm == 3 || arm == 4 {
            total_bytes
        } else {
            total_bytes * 2.0
        };
        let gbs = (denom_bytes / 1e9) / (med / 1000.0);
        println!(
            "{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}x",
            arm_names[arm],
            med,
            iqr,
            min,
            gbs,
            a1_both / med
        );
    }
    eprintln!("black_box_w2={black_box}");
}

fn main() {
    let k = Kernels::detect();
    assert!(k.clmul(), "x86_64 PCLMULQDQ required");
    let data = std::fs::read("corpora/wikidata.bz2").expect("corpora/wikidata.bz2 missing");
    let (w1, sc1) = build_w1_blocks(&data, k);
    run_w1_benchmarks(&w1, &sc1, k);
    drop(w1);
    let (w2, sc2) = build_w2_blocks(&data);
    run_w2_benchmarks(&w2, &sc2, k);
}
