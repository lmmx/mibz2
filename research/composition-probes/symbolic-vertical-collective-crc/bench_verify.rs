//! Comprehensive exactness verifier and paid benchmark for:
//!   - Workload W1: #3103 Priority-N half-selector partition (3,992,660 pieces, mean 52.5 B)
//!   - Workload W2: #3102 Deferred-placement two-order loan + Island Grammar (12,068 pieces, 2 orders)
//!   - Workload W3: Persistent III full-lap weighted relocation (24,643,809 pieces, mean 8.51 B)
//!
//! All arms verify 100% exact CRC-32/BZIP2 on all 431 Wikidata blocks (209,700,196 bytes)
//! and exact Fold on W2 (both Order 0 and Order 1) on every measured round.

#![allow(dead_code)]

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

mod algebra;
mod grammar_crc;
mod phase_fold;
mod weighted_workload;

use algebra::{compute_suffix_dists, simd, WeightedShifter};
use fold::Fold;
use grammar_crc::GrammarProgram;
use mibz2::{crc, Kernels};
use phase_fold::PieceFoldDigest;
use std::hint::black_box;
use std::time::Instant;
use weighted_workload::{build_weighted_block, WeightedBlock, WeightedStats};

const ROUNDS: usize = 7;

fn reference_fold(x: &[u8]) -> u64 {
    let mut sum = 0u64;
    for w in x.chunks(8) {
        let value = if w.len() == 8 {
            u64::from_le_bytes(w.try_into().unwrap())
        } else {
            w.iter().map(|&x| u64::from(x)).sum()
        };
        sum = sum.wrapping_add(value);
    }
    sum
}

fn fast_fold(x: &[u8]) -> u64 {
    let mut f = Fold::default();
    f.feed(x);
    f.finish()
}

fn summarize(mut times_ms: Vec<f64>) -> (f64, f64, f64, f64) {
    times_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = times_ms.len();
    let med = times_ms[n / 2];
    let q1 = times_ms[n / 4];
    let q3 = times_ms[(3 * n) / 4];
    let min = times_ms[0];
    let max = times_ms[n - 1];
    (med, q3 - q1, min, max)
}

fn print_row(
    workload: &str,
    arm: &str,
    times: Vec<f64>,
    bytes: usize,
    c1_med: f64,
    c0_med: f64,
    lookups: u64,
    barretts: u64,
    aux_bytes: usize,
    note: &str,
) -> f64 {
    let (med, iqr, min, max) = summarize(times);
    let gbps = (bytes as f64 / 1e9) / (med / 1e3);
    let vs_c1 = if c1_med > 0.0 { c1_med / med } else { 1.0 };
    let vs_c0 = if c0_med > 0.0 { med / c0_med } else { 1.0 };
    println!(
        "{workload}\t{arm}\t{med:.3}\t{iqr:.3}\t{min:.3}\t{max:.3}\t{gbps:.3}\t{vs_c1:.3}x\t{vs_c0:.3}x\t{lookups}\t{barretts}\t{aux_bytes}\t{note}"
    );
    med
}

// ============================================================================
// Workload W1: #3103 Priority-N Half-Selector Partition (3,992,660 pieces)
// ============================================================================

struct W1Block {
    crc: u32,
    expected_fold: u64,
    total_len: usize,
    /// Contiguous logical buffer (for C0 whole-block lower bound).
    contig: Vec<u8>,
    /// Physical Storage::Row buffer + 32B red zone.
    phys: Vec<u8>,
    /// Physical piece boundaries `offsets[0..M+1]`.
    offsets: Vec<u32>,
    /// Logical permutation `order[0..M]` -> physical piece index.
    order: Vec<u32>,
}

fn run_w1(data: &[u8], k: Kernels) {
    eprintln!("=== Building Workload W1 (#3103 Priority-N) ===");
    let mut sums = priority::Totals::default();
    let mut blocks = Vec::with_capacity(431);
    let mut total_bytes = 0usize;
    let mut total_pieces = 0usize;
    let mut c1_lookups = 0u64;
    let mut c0_lookups = 0u64;
    let mut max_pieces = 0usize;

    priority::scan(
        data,
        |b, active| {
            let l = lap::Lap::new(b);
            let part = priority::Partition::select(b, active, &l.bytes, &mut sums);
            let layout_row = part.layout(priority::Storage::Row);
            let spelling = layout_row.spelling(&l, b.crc);
            let mut phys = Vec::new();
            let mut offsets_usize = Vec::new();
            spelling.render(&mut phys, &mut offsets_usize);
            let total_len = phys.len();
            let offsets: Vec<u32> = offsets_usize.iter().map(|&x| x as u32).collect();
            let order: Vec<u32> = layout_row.order[0].iter().map(|&x| x as u32).collect();

            // Build contiguous logical output for C0 control & exact CRC verification.
            let mut contig = Vec::with_capacity(total_len);
            for &idx in &order {
                let i = idx as usize;
                let s = &phys[offsets[i] as usize..offsets[i + 1] as usize];
                c1_lookups += price::table(s.len()) as u64;
                contig.extend_from_slice(s);
            }
            assert_eq!(contig.len(), total_len);
            assert_eq!(crc::crc32(&contig, k), b.crc, "W1 C0 mismatch");
            let expected_fold = fast_fold(&contig);
            assert_eq!(expected_fold, reference_fold(&contig));
            c0_lookups += price::table(total_len) as u64;
            max_pieces = max_pieces.max(order.len());
            total_pieces += order.len();
            total_bytes += total_len;

            // Append 32-byte red zone to physical buffer.
            phys.resize(total_len + 32, 0);

            blocks.push(W1Block {
                crc: b.crc,
                expected_fold,
                total_len,
                contig,
                phys,
                offsets,
                order,
            });
        },
        |_| {},
    );

    // Exact #3103 GEOMETRY.md census assertions!
    assert_eq!(blocks.len(), 431);
    assert_eq!(total_bytes, 209_700_196);
    assert_eq!(total_pieces, 3_992_660);
    assert_eq!(c1_lookups, 191_735_268);
    assert_eq!(c0_lookups, 28_004);
    assert_eq!(
        (
            sums.selectors,
            sums.picked,
            sums.links,
            sums.mass,
            sums.spans,
            sums.crc_short,
            sums.short_bytes
        ),
        (
            501_448,
            250_613,
            185_062_748,
            125_153_425,
            2_162_434,
            3_810_930,
            176_028_951
        )
    );
    eprintln!(
        "W1 census exact: 431 blocks, {total_bytes} B, {total_pieces} pieces (max {max_pieces}/blk), C1={c1_lookups} lookups, C0={c0_lookups} lookups"
    );

    let shifter = WeightedShifter::new();
    let max_blk_bytes = blocks.iter().map(|b| b.total_len).max().unwrap();

    // Corruption fidelity check on 10 real Wikidata W1 blocks.
    for blk in blocks.iter().take(10) {
        let mut bad_phys = blk.phys.clone();
        bad_phys[blk.total_len / 2] ^= 0x01;
        let mut sdist = Vec::new();
        compute_suffix_dists(&blk.offsets, &blk.order, &mut sdist);
        let c_p = unsafe {
            simd::vertical_collective_crc_physical(&bad_phys, &blk.offsets, &sdist, blk.total_len)
        };
        let c_l = unsafe {
            simd::vertical_collective_crc_logical(
                &bad_phys,
                &blk.offsets,
                &blk.order,
                blk.total_len,
            )
        };
        assert_ne!(c_p, blk.crc);
        assert_eq!(c_p, c_l);
    }

    let mut t_c0 = Vec::with_capacity(ROUNDS);
    let mut t_c1 = Vec::with_capacity(ROUNDS);
    let mut t_c2 = Vec::with_capacity(ROUNDS);
    let mut t_c3 = Vec::with_capacity(ROUNDS);
    let mut t_c3_shift_only = Vec::with_capacity(ROUNDS);
    let mut t_a1a = Vec::with_capacity(ROUNDS);
    let mut t_a1b = Vec::with_capacity(ROUNDS);
    let mut t_a1b_sdist = Vec::with_capacity(ROUNDS);
    let mut t_a1b_scan = Vec::with_capacity(ROUNDS);
    let mut t_a1c = Vec::with_capacity(ROUNDS);
    let mut t_a1c_digest = Vec::with_capacity(ROUNDS);
    let mut t_a1c_compose = Vec::with_capacity(ROUNDS);

    let mut gather_buf = Vec::with_capacity(max_blk_bytes);
    let mut sdist_buf = Vec::with_capacity(max_pieces);
    let mut digests_buf = Vec::with_capacity(max_pieces);
    let mut lens_buf = Vec::with_capacity(max_pieces);
    let mut log_pairs = Vec::with_capacity(max_pieces);

    for round in 0..=ROUNDS {
        // C0: whole-block shipped
        let t0 = Instant::now();
        let mut xor_acc = 0u32;
        for blk in &blocks {
            let got = crc::crc32(&blk.contig, k);
            assert_eq!(got, blk.crc);
            xor_acc ^= got;
        }
        black_box(xor_acc);
        let dt = t0.elapsed().as_secs_f64() * 1e3;
        if round > 0 {
            t_c0.push(dt);
        }

        // C1: per-piece shipped (logical order)
        let t0 = Instant::now();
        let mut xor_acc = 0u32;
        for blk in &blocks {
            let mut s = !0u32;
            for &idx in &blk.order {
                let i = idx as usize;
                let slice = &blk.phys[blk.offsets[i] as usize..blk.offsets[i + 1] as usize];
                s = crc::update_with(s, slice, k);
            }
            let got = !s;
            assert_eq!(got, blk.crc);
            xor_acc ^= got;
        }
        black_box(xor_acc);
        let dt = t0.elapsed().as_secs_f64() * 1e3;
        if round > 0 {
            t_c1.push(dt);
        }

        // C2: gather to contiguous buffer, then whole-block shipped CRC
        let t0 = Instant::now();
        let mut xor_acc = 0u32;
        for blk in &blocks {
            gather_buf.clear();
            for &idx in &blk.order {
                let i = idx as usize;
                gather_buf.extend_from_slice(
                    &blk.phys[blk.offsets[i] as usize..blk.offsets[i + 1] as usize],
                );
            }
            let got = crc::crc32(&gather_buf, k);
            assert_eq!(got, blk.crc);
            xor_acc ^= got;
        }
        black_box(xor_acc);
        let dt = t0.elapsed().as_secs_f64() * 1e3;
        if round > 0 {
            t_c2.push(dt);
        }

        // A1a: vertical-clmul-logical (0 lookups, 431 Barrett, no suffix_dists array!)
        let t0 = Instant::now();
        let mut xor_acc = 0u32;
        for blk in &blocks {
            let got = unsafe {
                simd::vertical_collective_crc_logical(
                    &blk.phys,
                    &blk.offsets,
                    &blk.order,
                    blk.total_len,
                )
            };
            assert_eq!(got, blk.crc);
            xor_acc ^= got;
        }
        black_box(xor_acc);
        let dt = t0.elapsed().as_secs_f64() * 1e3;
        if round > 0 {
            t_a1a.push(dt);
        }

        // A1b: vertical-clmul-physical (strict sequential physical scan; charges suffix_dists!)
        let mut sdist_ms = 0.0;
        let mut scan_ms = 0.0;
        let mut xor_acc = 0u32;
        for blk in &blocks {
            let ts = Instant::now();
            let tot = compute_suffix_dists(&blk.offsets, &blk.order, &mut sdist_buf);
            sdist_ms += ts.elapsed().as_secs_f64() * 1e3;
            let tp = Instant::now();
            let got = unsafe {
                simd::vertical_collective_crc_physical(&blk.phys, &blk.offsets, &sdist_buf, tot)
            };
            scan_ms += tp.elapsed().as_secs_f64() * 1e3;
            assert_eq!(got, blk.crc);
            xor_acc ^= got;
        }
        black_box(xor_acc);
        if round > 0 {
            t_a1b.push(sdist_ms + scan_ms);
            t_a1b_sdist.push(sdist_ms);
            t_a1b_scan.push(scan_ms);
        }

        // A1c: pre-placement digest (physical order) + zero-output-read collective compose
        let mut dig_ms = 0.0;
        let mut comp_ms = 0.0;
        let mut xor_acc = 0u32;
        for blk in &blocks {
            let td = Instant::now();
            unsafe {
                simd::digest_pieces_physical(
                    &blk.phys,
                    &blk.offsets,
                    &mut digests_buf,
                    &mut lens_buf,
                );
            }
            dig_ms += td.elapsed().as_secs_f64() * 1e3;
            let tc = Instant::now();
            let got = unsafe {
                simd::compose_digests_logical(&digests_buf, &lens_buf, &blk.order, blk.total_len)
            };
            comp_ms += tc.elapsed().as_secs_f64() * 1e3;
            assert_eq!(got, blk.crc);
            xor_acc ^= got;
        }
        black_box(xor_acc);
        if round > 0 {
            t_a1c.push(dig_ms + comp_ms);
            t_a1c_digest.push(dig_ms);
            t_a1c_compose.push(comp_ms);
        }

        // C3: Persistent III WeightedShifter baseline (digest + 32x32 GF(2) Shifter)
        let mut shift_ms = 0.0;
        let mut dig3_ms = 0.0;
        let mut xor_acc = 0u32;
        for blk in &blocks {
            let td = Instant::now();
            unsafe {
                simd::digest_pieces_physical(
                    &blk.phys,
                    &blk.offsets,
                    &mut digests_buf,
                    &mut lens_buf,
                );
            }
            dig3_ms += td.elapsed().as_secs_f64() * 1e3;
            let ts = Instant::now();
            log_pairs.clear();
            for &idx in &blk.order {
                let p = idx as usize;
                log_pairs.push((digests_buf[p], lens_buf[p]));
            }
            let got = shifter.combine_logical(&log_pairs);
            shift_ms += ts.elapsed().as_secs_f64() * 1e3;
            assert_eq!(got, blk.crc);
            xor_acc ^= got;
        }
        black_box(xor_acc);
        if round > 0 {
            t_c3.push(dig3_ms + shift_ms);
            t_c3_shift_only.push(shift_ms);
        }
    }

    let c0_m = print_row(
        "W1_3103_3.99M",
        "C0_whole_block_shipped",
        t_c0,
        total_bytes,
        0.0,
        0.0,
        c0_lookups,
        0,
        0,
        "contiguous lower bound",
    );
    let c1_m = print_row(
        "W1_3103_3.99M",
        "C1_per_piece_shipped",
        t_c1,
        total_bytes,
        0.0,
        c0_m,
        c1_lookups,
        0,
        0,
        "#3103 baseline",
    );
    print_row(
        "W1_3103_3.99M",
        "C2_gather_then_whole",
        t_c2,
        total_bytes,
        c1_m,
        c0_m,
        c0_lookups,
        0,
        max_blk_bytes,
        "gather logical -> contiguous CRC",
    );
    print_row(
        "W1_3103_3.99M",
        "C3_weighted_shifter_total",
        t_c3,
        total_bytes,
        c1_m,
        c0_m,
        0,
        total_pieces as u64,
        max_pieces * 16 + 4096,
        "clmul digest + GF(2) 32x32 Shifter",
    );
    print_row(
        "W1_3103_3.99M",
        "C3_shifter_compose_only",
        t_c3_shift_only,
        total_bytes,
        c1_m,
        c0_m,
        0,
        0,
        max_pieces * 8 + 4096,
        "Shifter combine only (pre-digested)",
    );
    print_row(
        "W1_3103_3.99M",
        "A1a_vertical_clmul_logical",
        t_a1a,
        total_bytes,
        c1_m,
        c0_m,
        0,
        431,
        36_864,
        "4-piece vertical unreduced, logical order, 0 lookups",
    );
    print_row(
        "W1_3103_3.99M",
        "A1b_vertical_clmul_physical",
        t_a1b,
        total_bytes,
        c1_m,
        c0_m,
        0,
        431,
        36_864 + max_pieces * 4,
        "suffix_dists + strict sequential physical scan",
    );
    print_row(
        "W1_3103_3.99M",
        "A1b_breakdown_suffix_dists",
        t_a1b_sdist,
        total_bytes,
        c1_m,
        c0_m,
        0,
        0,
        max_pieces * 4,
        "paid suffix_dists acquisition share",
    );
    print_row(
        "W1_3103_3.99M",
        "A1b_breakdown_phys_scan",
        t_a1b_scan,
        total_bytes,
        c1_m,
        c0_m,
        0,
        431,
        36_864,
        "strict sequential physical scan share",
    );
    print_row(
        "W1_3103_3.99M",
        "A1c_predigest_plus_compose",
        t_a1c,
        total_bytes,
        c1_m,
        c0_m,
        0,
        total_pieces as u64 + 431,
        36_864 + max_pieces * 8,
        "pre-placement digest + zero-read compose",
    );
    print_row(
        "W1_3103_3.99M",
        "A1c_breakdown_digest_only",
        t_a1c_digest,
        total_bytes,
        c1_m,
        c0_m,
        0,
        total_pieces as u64,
        max_pieces * 8,
        "pre-placement physical digest share",
    );
    print_row(
        "W1_3103_3.99M",
        "A1c_breakdown_compose_only",
        t_a1c_compose,
        total_bytes,
        c1_m,
        c0_m,
        0,
        431,
        36_864 + max_pieces * 8,
        "zero-output-read collective compose only",
    );

    // Supplementary confrontation with #3178 (i9 deferred-placement reader-fold reversal):
    // On W1's 3,992,660 fine pieces in Storage::Row, compare CRC+Fold across contiguous (E),
    // split logical Fold (U), split logical CRC+Fold (R), gather+CRC+Fold (G), and zero-scatter
    // physical-order PhaseFold / single-pass fused CRC+PhaseFold (A3c).
    let mut t_cf_c0 = Vec::with_capacity(ROUNDS);
    let mut t_cf_c1_fold = Vec::with_capacity(ROUNDS);
    let mut t_cf_c1_both = Vec::with_capacity(ROUNDS);
    let mut t_cf_c2_gather = Vec::with_capacity(ROUNDS);
    let mut t_cf_a3c_fold = Vec::with_capacity(ROUNDS);
    let mut t_cf_a3c_both = Vec::with_capacity(ROUNDS);
    let mut t_cf_a3c_scan = Vec::with_capacity(ROUNDS);

    for round in 0..=ROUNDS {
        // C0: whole-block CRC + Fold
        let t0 = Instant::now();
        let mut x = 0u64;
        for blk in &blocks {
            let c = crc::crc32(&blk.contig, k);
            let f = fast_fold(&blk.contig);
            assert_eq!(c, blk.crc);
            assert_eq!(f, blk.expected_fold);
            x ^= f ^ (c as u64);
        }
        black_box(x);
        if round > 0 {
            t_cf_c0.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // C1 Fold-only: logical per-piece Fold::feed (#3178 arm U)
        let t0 = Instant::now();
        let mut x = 0u64;
        for blk in &blocks {
            let mut f = Fold::default();
            for &idx in &blk.order {
                let i = idx as usize;
                f.feed(&blk.phys[blk.offsets[i] as usize..blk.offsets[i + 1] as usize]);
            }
            let fv = f.finish();
            assert_eq!(fv, blk.expected_fold);
            x ^= fv;
        }
        black_box(x);
        if round > 0 {
            t_cf_c1_fold.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // C1 CRC+Fold: logical per-piece update_with + Fold::feed (#3178 arm R)
        let t0 = Instant::now();
        let mut x = 0u64;
        for blk in &blocks {
            let mut s = !0u32;
            let mut f = Fold::default();
            for &idx in &blk.order {
                let i = idx as usize;
                let sl = &blk.phys[blk.offsets[i] as usize..blk.offsets[i + 1] as usize];
                s = crc::update_with(s, sl, k);
                f.feed(sl);
            }
            let fv = f.finish();
            assert_eq!(!s, blk.crc);
            assert_eq!(fv, blk.expected_fold);
            x ^= fv ^ (!s as u64);
        }
        black_box(x);
        if round > 0 {
            t_cf_c1_both.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // C2 Gather + whole CRC + whole Fold (#3178 arm G)
        let t0 = Instant::now();
        let mut x = 0u64;
        for blk in &blocks {
            gather_buf.clear();
            for &idx in &blk.order {
                let i = idx as usize;
                gather_buf.extend_from_slice(
                    &blk.phys[blk.offsets[i] as usize..blk.offsets[i + 1] as usize],
                );
            }
            let c = crc::crc32(&gather_buf, k);
            let f = fast_fold(&gather_buf);
            assert_eq!(c, blk.crc);
            assert_eq!(f, blk.expected_fold);
            x ^= f ^ (c as u64);
        }
        black_box(x);
        if round > 0 {
            t_cf_c2_gather.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // A3c Fold-only: paid suffix_dists + zero-scatter physical-order SIMD PhaseFold
        let t0 = Instant::now();
        let mut x = 0u64;
        for blk in &blocks {
            let tot = compute_suffix_dists(&blk.offsets, &blk.order, &mut sdist_buf);
            let fv = unsafe {
                simd::phase_fold_physical_simd(&blk.phys, &blk.offsets, &sdist_buf, &blk.order, tot)
            };
            assert_eq!(fv, blk.expected_fold);
            x ^= fv;
        }
        black_box(x);
        if round > 0 {
            t_cf_a3c_fold.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // A3c Fused CRC+Fold: paid suffix_dists + single-pass zero-scatter physical CRC+PhaseFold
        let mut sdist_ms = 0.0f64;
        let mut scan_ms = 0.0f64;
        let mut x = 0u64;
        for blk in &blocks {
            let ts = Instant::now();
            let tot = compute_suffix_dists(&blk.offsets, &blk.order, &mut sdist_buf);
            sdist_ms += ts.elapsed().as_secs_f64() * 1e3;
            let tc = Instant::now();
            let (c, fv) = unsafe {
                simd::vertical_fused_crc_and_phase_fold_physical(
                    &blk.phys,
                    &blk.offsets,
                    &sdist_buf,
                    &blk.order,
                    tot,
                )
            };
            scan_ms += tc.elapsed().as_secs_f64() * 1e3;
            assert_eq!(c, blk.crc);
            assert_eq!(fv, blk.expected_fold);
            x ^= fv ^ (c as u64);
        }
        black_box(x);
        if round > 0 {
            t_cf_a3c_both.push(sdist_ms + scan_ms);
            t_cf_a3c_scan.push(scan_ms);
        }
    }

    let cf_c0 = print_row(
        "W1_3178_CF",
        "C0_w1_whole_crc_fold",
        t_cf_c0,
        total_bytes,
        0.0,
        0.0,
        c0_lookups,
        0,
        0,
        "contiguous CRC + Fold::feed (#3178 E lower bound)",
    );
    let cf_c1_both = print_row(
        "W1_3178_CF",
        "C1_w1_piece_crc_fold",
        t_cf_c1_both,
        total_bytes,
        0.0,
        cf_c0,
        c1_lookups,
        0,
        0,
        "logical per-piece CRC + Fold::feed (#3178 R)",
    );
    print_row(
        "W1_3178_CF",
        "C1_w1_piece_fold_only",
        t_cf_c1_fold,
        total_bytes,
        cf_c1_both,
        cf_c0,
        0,
        0,
        0,
        "logical per-piece Fold::feed alone (#3178 U)",
    );
    print_row(
        "W1_3178_CF",
        "C2_w1_gather_crc_fold",
        t_cf_c2_gather,
        total_bytes,
        cf_c1_both,
        cf_c0,
        c0_lookups,
        0,
        max_blk_bytes,
        "gather logical -> contiguous CRC + Fold (#3178 G)",
    );
    print_row(
        "W1_3178_CF",
        "A3c_w1_phys_fold_only",
        t_cf_a3c_fold,
        total_bytes,
        cf_c1_both,
        cf_c0,
        0,
        0,
        max_pieces * 4 + 384,
        "paid suffix_dists + zero-scatter physical PhaseFold",
    );
    print_row(
        "W1_3178_CF",
        "A3c_w1_phys_fused_crc_fold",
        t_cf_a3c_both,
        total_bytes,
        cf_c1_both,
        cf_c0,
        0,
        431,
        36_864 + max_pieces * 4 + 384,
        "paid suffix_dists + 1-pass zero-scatter physical CRC+PhaseFold",
    );
    print_row(
        "W1_3178_CF",
        "A3c_w1_breakdown_fused_scan",
        t_cf_a3c_scan,
        total_bytes,
        cf_c1_both,
        cf_c0,
        0,
        431,
        36_864 + 384,
        "physical fused CRC+PhaseFold scan share (excl suffix_dists)",
    );
}

// ============================================================================
// Workload W2: #3102 Deferred-Placement Two-Order Loan + Island Grammar
// ============================================================================

struct W2Block {
    crc: u32,
    total_len: usize,
    changed: bool,
    /// Contiguous buffers for Order 0 and Order 1 (C0 lower bound & oracle check).
    contig: [Vec<u8>; 2],
    expected_folds: [u64; 2],
    /// Physical Storage::Row rendered output + 32B red zone.
    phys: Vec<u8>,
    offsets: Vec<u32>,
    orders: [Vec<u32>; 2],
    /// Pre-expansion excursion-level island grammar (for A2a, A2b, A3b).
    grammar: GrammarProgram,
}

fn run_w2(data: &[u8], k: Kernels) {
    eprintln!("=== Building Workload W2 (#3102 Two-Order Loan + Island Grammar) ===");
    let choices = layout::selections();
    let mut blocks = Vec::with_capacity(431);
    let mut id = 0usize;
    let mut total_bytes = 0usize;
    let mut total_pieces_changed = 0usize;
    let mut total_pieces_all = 0usize;
    let mut changed_blocks = 0usize;
    let mut folds_sum = [0u64; 2];
    let mut total_pool_bytes = 0usize;
    let mut total_lit_bytes = 0usize;
    let mut total_uniq_exc_bytes = 0usize;
    let mut total_emit_exc_bytes = 0usize;
    let mut total_exc_count = 0usize;
    let mut total_exc_refs = 0usize;
    let mut total_rle1_edits = 0usize;
    let mut total_rle1_bytes = 0usize;
    let mut total_grammar_ops = 0usize;
    let mut c1_lookups_1ord = 0u64;
    let mut c0_lookups_1ord = 0u64;

    let mut grammar_build_ms = 0.0f64;
    lap::scan(
        data,
        |b| {
            let (l, part) = layout::Pieces::from(b, &choices[id]);
            let spelling = part.spelling(&l, b.crc);
            let mut phys_ref = Vec::new();
            let mut off_ref = Vec::new();
            spelling.render(&mut phys_ref, &mut off_ref);

            // Build GrammarProgram and assert byte-for-byte identity with Spelling::render!
            let tg = Instant::now();
            let grammar = GrammarProgram::build(&l, &part.spans);
            grammar_build_ms += tg.elapsed().as_secs_f64() * 1e3;
            let mut phys = Vec::new();
            let mut offsets = Vec::new();
            grammar.render(&mut phys, &mut offsets);
            assert_eq!(
                phys, phys_ref,
                "GrammarProgram render byte mismatch block {id}"
            );
            assert_eq!(
                offsets.iter().map(|&x| x as usize).collect::<Vec<_>>(),
                off_ref,
                "GrammarProgram offset mismatch block {id}"
            );

            let total_len = phys.len();
            let orders = [
                part.order[0].iter().map(|&x| x as u32).collect::<Vec<_>>(),
                part.order[1].iter().map(|&x| x as u32).collect::<Vec<_>>(),
            ];
            let changed = orders[0] != orders[1];
            if changed {
                changed_blocks += 1;
                total_pieces_changed += orders[0].len();
            }
            total_pieces_all += orders[0].len();
            total_bytes += total_len;
            total_pool_bytes += grammar.pool_live_bytes;
            total_lit_bytes += grammar.literal_bytes;
            total_uniq_exc_bytes += grammar.unique_excursion_bytes;
            total_emit_exc_bytes += grammar.emitted_excursion_bytes;
            total_exc_count += grammar.excursions.len();
            total_exc_refs += grammar.excursion_refs;
            total_rle1_edits += grammar.rle1_edits;
            total_rle1_bytes += grammar.rle1_expanded_bytes;
            total_grammar_ops += grammar.ops.len();

            let mut contig = [Vec::with_capacity(total_len), Vec::with_capacity(total_len)];
            let mut expected_folds = [0u64; 2];
            for side in 0..2 {
                for &idx in &orders[side] {
                    let i = idx as usize;
                    let s = &phys[offsets[i] as usize..offsets[i + 1] as usize];
                    if side == 0 {
                        c1_lookups_1ord += price::table(s.len()) as u64;
                    }
                    contig[side].extend_from_slice(s);
                }
                assert_eq!(
                    crc::crc32(&contig[side], k),
                    b.crc,
                    "W2 side {side} blk {id}"
                );
                let fv = reference_fold(&contig[side]);
                expected_folds[side] = fv;
                folds_sum[side] = folds_sum[side].wrapping_add(fv);
            }
            c0_lookups_1ord += price::table(total_len) as u64;

            // Append 32B red zone to physical buffer.
            phys.resize(total_len + 32, 0);

            blocks.push(W2Block {
                crc: b.crc,
                total_len,
                changed,
                contig,
                expected_folds,
                phys,
                offsets,
                orders,
                grammar,
            });
            id += 1;
        },
        |_| {},
    );

    // Exact #3102 check.rs assertions!
    assert_eq!(blocks.len(), 431);
    assert_eq!(changed_blocks, 233);
    assert_eq!(total_pieces_changed, 12_068);
    assert_eq!(total_bytes, 209_700_196);
    assert_eq!(folds_sum[0].wrapping_mul(4), 2_207_528_678_264_994_632);
    eprintln!(
        "W2 census exact: 431 blocks (233 changed, {total_pieces_changed} pieces), pool={total_pool_bytes} B ({:.2}% of expanded; lit={total_lit_bytes} B, uniq_exc={total_uniq_exc_bytes} B -> emit_exc={total_emit_exc_bytes} B, {total_exc_count} uniq / {total_exc_refs} refs, {total_rle1_edits} RLE1 edits -> {total_rle1_bytes} B, {total_grammar_ops} ops), GrammarProgram::build={grammar_build_ms:.1} ms",
        100.0 * total_pool_bytes as f64 / total_bytes as f64
    );

    let max_blk_bytes = blocks.iter().map(|b| b.total_len).max().unwrap();
    let max_pieces = blocks.iter().map(|b| b.orders[0].len()).max().unwrap();
    let max_exc = blocks
        .iter()
        .map(|b| b.grammar.excursions.len())
        .max()
        .unwrap();

    let mut t_c0_crc_1 = Vec::with_capacity(ROUNDS);
    let mut t_c0_cf_2 = Vec::with_capacity(ROUNDS);
    let mut t_c1_crc_1 = Vec::with_capacity(ROUNDS);
    let mut t_c1_cf_1 = Vec::with_capacity(ROUNDS);
    let mut t_c1_cf_2 = Vec::with_capacity(ROUNDS);
    let mut t_c2_cf_2 = Vec::with_capacity(ROUNDS);
    let mut t_a1b_crc_1 = Vec::with_capacity(ROUNDS);
    let mut t_a1c_crc_2 = Vec::with_capacity(ROUNDS);
    let mut t_a2a_gram_crc_1 = Vec::with_capacity(ROUNDS);
    let mut t_a2a_gram_crc_2 = Vec::with_capacity(ROUNDS);
    let mut t_a3a_phys_cf_2 = Vec::with_capacity(ROUNDS);
    let mut t_a3a_ord1_only = Vec::with_capacity(ROUNDS);
    let mut t_a3b_gram_cf_2 = Vec::with_capacity(ROUNDS);
    let mut t_render_only = Vec::with_capacity(ROUNDS);
    let mut t_render_plus_c1 = Vec::with_capacity(ROUNDS);
    let mut t_a2b_render_fused = Vec::with_capacity(ROUNDS);

    let mut gather_buf = Vec::with_capacity(max_blk_bytes);
    let mut sdist_buf = Vec::with_capacity(max_pieces);
    let mut digests_buf = Vec::with_capacity(max_pieces);
    let mut lens_buf = Vec::with_capacity(max_pieces);
    let mut exc_crc_memo = Vec::with_capacity(max_exc);
    let mut exc_fold_memo = Vec::with_capacity(max_exc);
    let mut piece_folds = Vec::with_capacity(max_pieces);
    let mut render_out = Vec::with_capacity(max_blk_bytes + 32);
    let mut render_off = Vec::with_capacity(max_pieces + 1);

    for round in 0..=ROUNDS {
        // C0: whole-block CRC (1 order)
        let t0 = Instant::now();
        let mut x = 0u32;
        for blk in &blocks {
            let c = crc::crc32(&blk.contig[0], k);
            assert_eq!(c, blk.crc);
            x ^= c;
        }
        black_box(x);
        if round > 0 {
            t_c0_crc_1.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // C0: whole-block CRC + Fold::feed (both orders)
        let t0 = Instant::now();
        let mut x = 0u64;
        for blk in &blocks {
            for side in 0..2 {
                let c = crc::crc32(&blk.contig[side], k);
                let f = fast_fold(&blk.contig[side]);
                assert_eq!(c, blk.crc);
                assert_eq!(f, blk.expected_folds[side]);
                x ^= f ^ (c as u64);
            }
        }
        black_box(x);
        if round > 0 {
            t_c0_cf_2.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // C1: per-piece shipped CRC only (Order 0)
        let t0 = Instant::now();
        let mut x = 0u32;
        for blk in &blocks {
            let mut s = !0u32;
            for &idx in &blk.orders[0] {
                let i = idx as usize;
                s = crc::update_with(
                    s,
                    &blk.phys[blk.offsets[i] as usize..blk.offsets[i + 1] as usize],
                    k,
                );
            }
            assert_eq!(!s, blk.crc);
            x ^= !s;
        }
        black_box(x);
        if round > 0 {
            t_c1_crc_1.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // C1: per-piece shipped CRC + Fold::feed (Order 0)
        let t0 = Instant::now();
        let mut x = 0u64;
        for blk in &blocks {
            let mut s = !0u32;
            let mut f = Fold::default();
            for &idx in &blk.orders[0] {
                let i = idx as usize;
                let sl = &blk.phys[blk.offsets[i] as usize..blk.offsets[i + 1] as usize];
                s = crc::update_with(s, sl, k);
                f.feed(sl);
            }
            let fv = f.finish();
            assert_eq!(!s, blk.crc);
            assert_eq!(fv, blk.expected_folds[0]);
            x ^= fv;
        }
        black_box(x);
        if round > 0 {
            t_c1_cf_1.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // C1: per-piece shipped CRC + Fold::feed (BOTH Order 0 and Order 1)
        let t0 = Instant::now();
        let mut x = 0u64;
        for blk in &blocks {
            for side in 0..2 {
                let mut s = !0u32;
                let mut f = Fold::default();
                for &idx in &blk.orders[side] {
                    let i = idx as usize;
                    let sl = &blk.phys[blk.offsets[i] as usize..blk.offsets[i + 1] as usize];
                    s = crc::update_with(s, sl, k);
                    f.feed(sl);
                }
                let fv = f.finish();
                assert_eq!(!s, blk.crc);
                assert_eq!(fv, blk.expected_folds[side]);
                x ^= fv;
            }
        }
        black_box(x);
        if round > 0 {
            t_c1_cf_2.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // C2: gather + whole-block CRC + Fold (BOTH Order 0 and Order 1)
        let t0 = Instant::now();
        let mut x = 0u64;
        for blk in &blocks {
            for side in 0..2 {
                gather_buf.clear();
                for &idx in &blk.orders[side] {
                    let i = idx as usize;
                    gather_buf.extend_from_slice(
                        &blk.phys[blk.offsets[i] as usize..blk.offsets[i + 1] as usize],
                    );
                }
                let c = crc::crc32(&gather_buf, k);
                let f = fast_fold(&gather_buf);
                assert_eq!(c, blk.crc);
                assert_eq!(f, blk.expected_folds[side]);
                x ^= f;
            }
        }
        black_box(x);
        if round > 0 {
            t_c2_cf_2.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // A1b: vertical-clmul-physical (Order 0 CRC only)
        let t0 = Instant::now();
        let mut x = 0u32;
        for blk in &blocks {
            let tot = compute_suffix_dists(&blk.offsets, &blk.orders[0], &mut sdist_buf);
            let c = unsafe {
                simd::vertical_collective_crc_physical(&blk.phys, &blk.offsets, &sdist_buf, tot)
            };
            assert_eq!(c, blk.crc);
            x ^= c;
        }
        black_box(x);
        if round > 0 {
            t_a1b_crc_1.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // A1c: pre-placement digest ONCE + compose BOTH Order 0 & Order 1 CRCs (0 Order-1 reads!)
        let t0 = Instant::now();
        let mut x = 0u32;
        for blk in &blocks {
            unsafe {
                simd::digest_pieces_physical(
                    &blk.phys,
                    &blk.offsets,
                    &mut digests_buf,
                    &mut lens_buf,
                );
                let c0 = simd::compose_digests_logical(
                    &digests_buf,
                    &lens_buf,
                    &blk.orders[0],
                    blk.total_len,
                );
                let c1 = simd::compose_digests_logical(
                    &digests_buf,
                    &lens_buf,
                    &blk.orders[1],
                    blk.total_len,
                );
                assert_eq!(c0, blk.crc);
                assert_eq!(c1, blk.crc);
                x ^= c0 ^ c1;
            }
        }
        black_box(x);
        if round > 0 {
            t_a1c_crc_2.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // A2a: Pre-Expansion Symbolic Grammar CRC (ZERO expanded bytes materialized!)
        // Charges 100% of pool excursion memoization + symbolic op eval + O(1) RLE1 RUN_POLY!
        let t0 = Instant::now();
        let mut x = 0u32;
        for blk in &blocks {
            unsafe {
                blk.grammar
                    .pre_expand_piece_digests(&mut exc_crc_memo, &mut digests_buf);
                let c0 = simd::compose_digests_logical(
                    &digests_buf,
                    &blk.grammar.piece_expanded_lens,
                    &blk.orders[0],
                    blk.total_len,
                );
                assert_eq!(c0, blk.crc);
                x ^= c0;
            }
        }
        black_box(x);
        if round > 0 {
            t_a2a_gram_crc_1.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // A2a dual-order: Pre-Expansion Symbolic Grammar CRC for BOTH Order 0 and Order 1!
        let t0 = Instant::now();
        let mut x = 0u32;
        for blk in &blocks {
            unsafe {
                blk.grammar
                    .pre_expand_piece_digests(&mut exc_crc_memo, &mut digests_buf);
                let c0 = simd::compose_digests_logical(
                    &digests_buf,
                    &blk.grammar.piece_expanded_lens,
                    &blk.orders[0],
                    blk.total_len,
                );
                let c1 = simd::compose_digests_logical(
                    &digests_buf,
                    &blk.grammar.piece_expanded_lens,
                    &blk.orders[1],
                    blk.total_len,
                );
                assert_eq!(c0, blk.crc);
                assert_eq!(c1, blk.crc);
                x ^= c0 ^ c1;
            }
        }
        black_box(x);
        if round > 0 {
            t_a2a_gram_crc_2.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // A3a: Physical-order single-pass CRC + AVX2 8-lane PhaseFold ONCE -> BOTH Order 0 & 1!
        let mut ord1_ms = 0.0;
        let t0 = Instant::now();
        let mut x = 0u64;
        for blk in &blocks {
            unsafe {
                simd::digest_pieces_physical(
                    &blk.phys,
                    &blk.offsets,
                    &mut digests_buf,
                    &mut lens_buf,
                );
            }
            piece_folds.clear();
            let m = blk.offsets.len() - 1;
            for i in 0..m {
                let s = &blk.phys[blk.offsets[i] as usize..blk.offsets[i + 1] as usize];
                piece_folds.push(PieceFoldDigest::from_bytes(s));
            }
            let c0 = unsafe {
                simd::compose_digests_logical(
                    &digests_buf,
                    &lens_buf,
                    &blk.orders[0],
                    blk.total_len,
                )
            };
            let f0 = PieceFoldDigest::compose_zero_read(&piece_folds, &blk.orders[0]);
            assert_eq!(c0, blk.crc);
            assert_eq!(f0, blk.expected_folds[0]);

            let t1 = Instant::now();
            let c1 = unsafe {
                simd::compose_digests_logical(
                    &digests_buf,
                    &lens_buf,
                    &blk.orders[1],
                    blk.total_len,
                )
            };
            let f1 = PieceFoldDigest::compose_zero_read(&piece_folds, &blk.orders[1]);
            ord1_ms += t1.elapsed().as_secs_f64() * 1e3;
            assert_eq!(c1, blk.crc);
            assert_eq!(f1, blk.expected_folds[1]);
            x ^= f0 ^ f1;
        }
        black_box(x);
        if round > 0 {
            t_a3a_phys_cf_2.push(t0.elapsed().as_secs_f64() * 1e3);
            t_a3a_ord1_only.push(ord1_ms);
        }

        // A3b: Pre-Expansion Symbolic Grammar CRC + PhaseFold for BOTH orders (ZERO output rendered!)
        let t0 = Instant::now();
        let mut x = 0u64;
        for blk in &blocks {
            unsafe {
                blk.grammar.pre_expand_crc_and_phase_fold(
                    &mut exc_crc_memo,
                    &mut exc_fold_memo,
                    &mut digests_buf,
                    &mut piece_folds,
                );
                let c0 = simd::compose_digests_logical(
                    &digests_buf,
                    &blk.grammar.piece_expanded_lens,
                    &blk.orders[0],
                    blk.total_len,
                );
                let c1 = simd::compose_digests_logical(
                    &digests_buf,
                    &blk.grammar.piece_expanded_lens,
                    &blk.orders[1],
                    blk.total_len,
                );
                let f0 = PieceFoldDigest::compose_zero_read(&piece_folds, &blk.orders[0]);
                let f1 = PieceFoldDigest::compose_zero_read(&piece_folds, &blk.orders[1]);
                assert_eq!(c0, blk.crc);
                assert_eq!(c1, blk.crc);
                assert_eq!(f0, blk.expected_folds[0]);
                assert_eq!(f1, blk.expected_folds[1]);
                x ^= f0 ^ f1;
            }
        }
        black_box(x);
        if round > 0 {
            t_a3b_gram_cf_2.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // Render-only baseline (materialising `out` without CRC)
        let t0 = Instant::now();
        let mut x = 0usize;
        for blk in &blocks {
            blk.grammar.render(&mut render_out, &mut render_off);
            x ^= render_out.len();
        }
        black_box(x);
        if round > 0 {
            t_render_only.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // Render + separate per-piece shipped CRC (Order 0)
        let t0 = Instant::now();
        let mut x = 0u32;
        for blk in &blocks {
            blk.grammar.render(&mut render_out, &mut render_off);
            let mut s = !0u32;
            for &idx in &blk.orders[0] {
                let i = idx as usize;
                s = crc::update_with(
                    s,
                    &render_out[render_off[i] as usize..render_off[i + 1] as usize],
                    k,
                );
            }
            assert_eq!(!s, blk.crc);
            x ^= !s;
        }
        black_box(x);
        if round > 0 {
            t_render_plus_c1.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // A2b: Render fused with memoized Grammar CRC + collective compose (Order 0 & Order 1)
        let t0 = Instant::now();
        let mut x = 0u32;
        for blk in &blocks {
            unsafe {
                blk.grammar.render_fused_with_grammar_crc(
                    &mut render_out,
                    &mut render_off,
                    &mut exc_crc_memo,
                    &mut digests_buf,
                );
                let c0 = simd::compose_digests_logical(
                    &digests_buf,
                    &blk.grammar.piece_expanded_lens,
                    &blk.orders[0],
                    blk.total_len,
                );
                assert_eq!(c0, blk.crc);
                x ^= c0;
            }
        }
        black_box(x);
        if round > 0 {
            t_a2b_render_fused.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }

    let c0_1 = print_row(
        "W2_3102_12k",
        "C0_whole_crc_1ord",
        t_c0_crc_1,
        total_bytes,
        0.0,
        0.0,
        c0_lookups_1ord,
        0,
        0,
        "contiguous CRC 1 order",
    );
    let c1_1 = print_row(
        "W2_3102_12k",
        "C1_per_piece_crc_1ord",
        t_c1_crc_1,
        total_bytes,
        0.0,
        c0_1,
        c1_lookups_1ord,
        0,
        0,
        "per-piece CRC 1 order",
    );
    print_row(
        "W2_3102_12k",
        "A1b_vertical_phys_crc_1ord",
        t_a1b_crc_1,
        total_bytes,
        c1_1,
        c0_1,
        0,
        431,
        36_864 + max_pieces * 4,
        "strict sequential physical scan CRC 1 order",
    );
    print_row(
        "W2_3102_12k",
        "A2a_grammar_pre_expand_crc_1ord",
        t_a2a_gram_crc_1,
        total_bytes,
        c1_1,
        c0_1,
        0,
        total_exc_count as u64 + total_pieces_all as u64 + 431,
        36_864 + max_exc * 4 + max_pieces * 4,
        "ZERO output bytes materialized! 39.1MB pool memo + O(1) RLE1",
    );
    print_row(
        "W2_3102_12k",
        "A2a_grammar_pre_expand_crc_2ord",
        t_a2a_gram_crc_2,
        total_bytes * 2,
        c1_1 * 2.0,
        c0_1 * 2.0,
        0,
        total_exc_count as u64 + total_pieces_all as u64 + 862,
        36_864 + max_exc * 4 + max_pieces * 4,
        "BOTH orders verified BEFORE rendering! 0 output bytes",
    );
    print_row(
        "W2_3102_12k",
        "A1c_predigest_crc_2ord",
        t_a1c_crc_2,
        total_bytes * 2,
        c1_1 * 2.0,
        c0_1 * 2.0,
        0,
        total_pieces_all as u64 + 862,
        36_864 + max_pieces * 8,
        "physical digest once + BOTH orders CRC (0 reads on ord1)",
    );

    let c0_cf2 = print_row(
        "W2_3102_CF2",
        "C0_whole_crc_fold_2ord",
        t_c0_cf_2,
        total_bytes * 2,
        0.0,
        0.0,
        c0_lookups_1ord * 2,
        0,
        0,
        "contiguous CRC+Fold both orders",
    );
    print_row(
        "W2_3102_CF2",
        "C1_per_piece_crc_fold_1ord",
        t_c1_cf_1,
        total_bytes,
        0.0,
        c0_cf2 / 2.0,
        c1_lookups_1ord,
        0,
        0,
        "per-piece CRC+Fold::feed 1 order",
    );
    let c1_cf2 = print_row(
        "W2_3102_CF2",
        "C1_per_piece_crc_fold_2ord",
        t_c1_cf_2,
        total_bytes * 2,
        0.0,
        c0_cf2,
        c1_lookups_1ord * 2,
        0,
        0,
        "#3102 baseline: per-piece CRC+Fold::feed BOTH orders",
    );
    print_row(
        "W2_3102_CF2",
        "C2_gather_crc_fold_2ord",
        t_c2_cf_2,
        total_bytes * 2,
        c1_cf2,
        c0_cf2,
        c0_lookups_1ord * 2,
        0,
        max_blk_bytes,
        "gather + contiguous CRC+Fold BOTH orders",
    );
    print_row(
        "W2_3102_CF2",
        "A3a_phase_monoid_phys_2ord",
        t_a3a_phys_cf_2,
        total_bytes * 2,
        c1_cf2,
        c0_cf2,
        0,
        total_pieces_all as u64 + 862,
        36_864 + max_pieces * 52,
        "1 physical pass (CRC+AVX2 PhaseFold) -> BOTH orders",
    );
    print_row(
        "W2_3102_CF2",
        "A3a_breakdown_ord1_zero_read",
        t_a3a_ord1_only,
        total_bytes,
        c1_cf2 / 2.0,
        c0_cf2 / 2.0,
        0,
        431,
        max_pieces * 52,
        "Order 1 exact CRC+Fold with ZERO output byte reads!",
    );
    print_row(
        "W2_3102_CF2",
        "A3b_grammar_phase_monoid_2ord",
        t_a3b_gram_cf_2,
        total_bytes * 2,
        c1_cf2,
        c0_cf2,
        0,
        total_exc_count as u64 + total_pieces_all as u64 + 862,
        36_864 + max_exc * 48 + max_pieces * 52,
        "ZERO output bytes! Grammar memo CRC+PhaseFold BOTH orders",
    );

    let r_only = print_row(
        "W2_3102_REND",
        "R0_grammar_render_only",
        t_render_only,
        total_bytes,
        0.0,
        0.0,
        0,
        0,
        max_blk_bytes,
        "render physical out buffer only (no CRC)",
    );
    let r_c1 = print_row(
        "W2_3102_REND",
        "R1_render_plus_per_piece_crc",
        t_render_plus_c1,
        total_bytes,
        0.0,
        r_only,
        c1_lookups_1ord,
        0,
        max_blk_bytes,
        "render + separate per-piece shipped CRC",
    );
    print_row(
        "W2_3102_REND",
        "A2b_render_fused_grammar_crc",
        t_a2b_render_fused,
        total_bytes,
        r_c1,
        r_only,
        0,
        total_exc_count as u64 + total_pieces_all as u64 + 431,
        max_blk_bytes + max_exc * 4 + max_pieces * 4,
        "render fused with lazy-memoized excursion CRC",
    );
}

// ============================================================================
// Workload W3: Persistent III Full-Lap Weighted Relocation (24,643,809 pieces!)
// ============================================================================

fn run_w3(data: &[u8], k: Kernels) {
    eprintln!("=== Building Workload W3 (Persistent III Full-Lap Weighted Relocation) ===");
    let mut stats = WeightedStats::default();
    let mut blocks: Vec<WeightedBlock> = Vec::with_capacity(431);
    let mut c0_lookups = 0u64;
    let mut max_pieces = 0usize;
    let mut max_blk_bytes = 0usize;

    let mut wb_build_ms = 0.0f64;
    priority::scan(
        data,
        |b, active| {
            let tw = Instant::now();
            let wb = build_weighted_block(b, active, &mut stats);
            wb_build_ms += tw.elapsed().as_secs_f64() * 1e3;
            c0_lookups += price::table(wb.total_len) as u64;
            max_pieces = max_pieces.max(wb.order.len());
            max_blk_bytes = max_blk_bytes.max(wb.total_len);
            blocks.push(wb);
        },
        |_| {},
    );

    // Exact assertions matching 2026-12-12-1652-inverse-relocation.md!
    assert_eq!(stats.blocks, 431);
    assert_eq!(stats.total_expanded, 209_700_196);
    assert_eq!(stats.total_pieces, 24_643_809);
    assert_eq!(stats.pieces_with_counts, 11_985);
    assert_eq!(stats.zero_delta_edited_pieces, 463);
    assert_eq!(stats.counts_at_front, 344);
    eprintln!(
        "W3 census exact: 431 blocks, {} B, {} pieces (mean {:.2} B/piece, max {max_pieces}/blk), <=16B: {} ({:.1}%), <128B: {} ({:.1}%), C1={} lookups, pieces_with_counts={}, counts_at_front={}, build_weighted_block={wb_build_ms:.1} ms",
        stats.total_expanded,
        stats.total_pieces,
        stats.total_expanded as f64 / stats.total_pieces as f64,
        stats.tiny_le_16,
        100.0 * stats.tiny_le_16 as f64 / stats.total_pieces as f64,
        stats.short_under_128,
        100.0 * stats.short_under_128 as f64 / stats.total_pieces as f64,
        stats.shipped_table_lookups,
        stats.pieces_with_counts,
        stats.counts_at_front,
    );

    let shifter = WeightedShifter::new();
    let total_bytes = stats.total_expanded;
    let total_pieces = stats.total_pieces as u64;

    let mut t_c0 = Vec::with_capacity(ROUNDS);
    let mut t_c1 = Vec::with_capacity(ROUNDS);
    let mut t_c2 = Vec::with_capacity(ROUNDS);
    let mut t_c3 = Vec::with_capacity(ROUNDS);
    let mut t_c3_shift = Vec::with_capacity(ROUNDS);
    let mut t_a1a = Vec::with_capacity(ROUNDS);
    let mut t_a1b = Vec::with_capacity(ROUNDS);
    let mut t_a1b_sdist = Vec::with_capacity(ROUNDS);
    let mut t_a1b_scan = Vec::with_capacity(ROUNDS);
    let mut t_a1c = Vec::with_capacity(ROUNDS);
    let mut t_a1c_compose = Vec::with_capacity(ROUNDS);

    let mut gather_buf = Vec::with_capacity(max_blk_bytes);
    let mut sdist_buf = Vec::with_capacity(max_pieces);
    let mut digests_buf = Vec::with_capacity(max_pieces);
    let mut lens_buf = Vec::with_capacity(max_pieces);
    let mut log_pairs = Vec::with_capacity(max_pieces);

    // Pre-build one reusable contiguous check? For C0, gather once into a block-level Vec?
    // To avoid 210 MB extra RAM, time C0 on a single reusable contiguous buffer gathered outside C0 clock?
    // Better: allocate contig per block? 210 MB fits easily in devbox RAM, or gather inside a per-block C0 loop!
    // Wait: let's keep a single contiguous buffer per block? No, `blocks` already holds 210 MB + 200 MB indices = 410 MB.
    // Let's measure C0 directly on each block's physical buffer length (same byte count, contiguous memory) —
    // wait: for strict exactness we verify C0 on the gathered logical buffer (gathered outside the C0 timer)!
    let mut c0_per_round = vec![0.0; ROUNDS + 1];
    for round in 0..=ROUNDS {
        // C0 (exact contiguous whole-block CRC on gathered logical buffer; gather excluded from C0 timer)
        let mut c0_ms = 0.0;
        let mut x = 0u32;
        for blk in &blocks {
            gather_buf.clear();
            for &idx in &blk.order {
                let i = idx as usize;
                gather_buf.extend_from_slice(
                    &blk.phys_buf[blk.offsets[i] as usize..blk.offsets[i + 1] as usize],
                );
            }
            let tc = Instant::now();
            let got = crc::crc32(&gather_buf, k);
            c0_ms += tc.elapsed().as_secs_f64() * 1e3;
            assert_eq!(got, blk.crc);
            x ^= got;
        }
        black_box(x);
        c0_per_round[round] = c0_ms;
        if round > 0 {
            t_c0.push(c0_ms);
        }

        // C1: per-piece shipped CRC (logical order)
        let t0 = Instant::now();
        let mut x = 0u32;
        for blk in &blocks {
            let mut s = !0u32;
            for &idx in &blk.order {
                let i = idx as usize;
                s = crc::update_with(
                    s,
                    &blk.phys_buf[blk.offsets[i] as usize..blk.offsets[i + 1] as usize],
                    k,
                );
            }
            assert_eq!(!s, blk.crc);
            x ^= !s;
        }
        black_box(x);
        if round > 0 {
            t_c1.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // C2: gather logical -> contiguous whole-block CRC (full paid gather + CRC)
        let t0 = Instant::now();
        let mut x = 0u32;
        for blk in &blocks {
            gather_buf.clear();
            for &idx in &blk.order {
                let i = idx as usize;
                gather_buf.extend_from_slice(
                    &blk.phys_buf[blk.offsets[i] as usize..blk.offsets[i + 1] as usize],
                );
            }
            let got = crc::crc32(&gather_buf, k);
            assert_eq!(got, blk.crc);
            x ^= got;
        }
        black_box(x);
        if round > 0 {
            t_c2.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // A1a: vertical-clmul-logical
        let t0 = Instant::now();
        let mut x = 0u32;
        for blk in &blocks {
            let got = unsafe {
                simd::vertical_collective_crc_logical(
                    &blk.phys_buf,
                    &blk.offsets,
                    &blk.order,
                    blk.total_len,
                )
            };
            assert_eq!(got, blk.crc);
            x ^= got;
        }
        black_box(x);
        if round > 0 {
            t_a1a.push(t0.elapsed().as_secs_f64() * 1e3);
        }

        // A1b: vertical-clmul-physical (strict sequential physical scan + paid suffix_dists!)
        let mut sdist_ms = 0.0;
        let mut scan_ms = 0.0;
        let mut x = 0u32;
        for blk in &blocks {
            let ts = Instant::now();
            let tot = compute_suffix_dists(&blk.offsets, &blk.order, &mut sdist_buf);
            sdist_ms += ts.elapsed().as_secs_f64() * 1e3;
            let tp = Instant::now();
            let got = unsafe {
                simd::vertical_collective_crc_physical(&blk.phys_buf, &blk.offsets, &sdist_buf, tot)
            };
            scan_ms += tp.elapsed().as_secs_f64() * 1e3;
            assert_eq!(got, blk.crc);
            x ^= got;
        }
        black_box(x);
        if round > 0 {
            t_a1b.push(sdist_ms + scan_ms);
            t_a1b_sdist.push(sdist_ms);
            t_a1b_scan.push(scan_ms);
        }

        // A1c: pre-placement digest + zero-output-read collective compose
        let mut dig_ms = 0.0;
        let mut comp_ms = 0.0;
        let mut x = 0u32;
        for blk in &blocks {
            let td = Instant::now();
            unsafe {
                simd::digest_pieces_physical(
                    &blk.phys_buf,
                    &blk.offsets,
                    &mut digests_buf,
                    &mut lens_buf,
                );
            }
            dig_ms += td.elapsed().as_secs_f64() * 1e3;
            let tc = Instant::now();
            let got = unsafe {
                simd::compose_digests_logical(&digests_buf, &lens_buf, &blk.order, blk.total_len)
            };
            comp_ms += tc.elapsed().as_secs_f64() * 1e3;
            assert_eq!(got, blk.crc);
            x ^= got;
        }
        black_box(x);
        if round > 0 {
            t_a1c.push(dig_ms + comp_ms);
            t_a1c_compose.push(comp_ms);
        }

        // C3: Persistent III WeightedShifter baseline (run on rounds 0..=3 to stay fast if slow, or all ROUNDS)
        if round <= 3 {
            let mut dig3_ms = 0.0;
            let mut shift_ms = 0.0;
            let mut x = 0u32;
            for blk in &blocks {
                let td = Instant::now();
                unsafe {
                    simd::digest_pieces_physical(
                        &blk.phys_buf,
                        &blk.offsets,
                        &mut digests_buf,
                        &mut lens_buf,
                    );
                }
                dig3_ms += td.elapsed().as_secs_f64() * 1e3;
                let ts = Instant::now();
                log_pairs.clear();
                for &idx in &blk.order {
                    let p = idx as usize;
                    log_pairs.push((digests_buf[p], lens_buf[p]));
                }
                let got = shifter.combine_logical(&log_pairs);
                shift_ms += ts.elapsed().as_secs_f64() * 1e3;
                assert_eq!(got, blk.crc);
                x ^= got;
            }
            black_box(x);
            if round > 0 {
                t_c3.push(dig3_ms + shift_ms);
                t_c3_shift.push(shift_ms);
            }
        }
    }

    let c0_m = print_row(
        "W3_PIII_24.6M",
        "C0_whole_block_shipped",
        t_c0,
        total_bytes,
        0.0,
        0.0,
        c0_lookups,
        0,
        0,
        "contiguous lower bound",
    );
    let c1_m = print_row(
        "W3_PIII_24.6M",
        "C1_per_piece_shipped",
        t_c1,
        total_bytes,
        0.0,
        c0_m,
        stats.shipped_table_lookups as u64,
        0,
        0,
        "per-piece shipped CRC (24.6M pieces, 8.51 B avg)",
    );
    print_row(
        "W3_PIII_24.6M",
        "C2_gather_then_whole",
        t_c2,
        total_bytes,
        c1_m,
        c0_m,
        c0_lookups,
        0,
        max_blk_bytes,
        "gather 24.6M pieces -> contiguous CRC",
    );
    print_row(
        "W3_PIII_24.6M",
        "C3_weighted_shifter_total",
        t_c3,
        total_bytes,
        c1_m,
        c0_m,
        0,
        total_pieces,
        max_pieces * 16 + 4096,
        "clmul digest + GF(2) 32x32 Shifter (3 rounds)",
    );
    print_row(
        "W3_PIII_24.6M",
        "C3_shifter_compose_only",
        t_c3_shift,
        total_bytes,
        c1_m,
        c0_m,
        0,
        0,
        max_pieces * 8 + 4096,
        "Shifter combine only on 24.6M pieces",
    );
    print_row(
        "W3_PIII_24.6M",
        "A1a_vertical_clmul_logical",
        t_a1a,
        total_bytes,
        c1_m,
        c0_m,
        0,
        431,
        36_864,
        "4-piece vertical unreduced, logical order, 0 lookups",
    );
    print_row(
        "W3_PIII_24.6M",
        "A1b_vertical_clmul_physical",
        t_a1b,
        total_bytes,
        c1_m,
        c0_m,
        0,
        431,
        36_864 + max_pieces * 4,
        "suffix_dists + strict sequential physical scan",
    );
    print_row(
        "W3_PIII_24.6M",
        "A1b_breakdown_suffix_dists",
        t_a1b_sdist,
        total_bytes,
        c1_m,
        c0_m,
        0,
        0,
        max_pieces * 4,
        "paid suffix_dists acquisition share",
    );
    print_row(
        "W3_PIII_24.6M",
        "A1b_breakdown_phys_scan",
        t_a1b_scan,
        total_bytes,
        c1_m,
        c0_m,
        0,
        431,
        36_864,
        "strict sequential physical scan share",
    );
    print_row(
        "W3_PIII_24.6M",
        "A1c_predigest_plus_compose",
        t_a1c,
        total_bytes,
        c1_m,
        c0_m,
        0,
        total_pieces + 431,
        36_864 + max_pieces * 8,
        "pre-placement digest + zero-read compose",
    );
    print_row(
        "W3_PIII_24.6M",
        "A1c_breakdown_compose_only",
        t_a1c_compose,
        total_bytes,
        c1_m,
        c0_m,
        0,
        431,
        36_864 + max_pieces * 8,
        "zero-output-read collective compose on 24.6M pieces",
    );
}

fn main() {
    assert!(
        simd::has_clmul(),
        "x86_64 PCLMULQDQ + SSE4.1 + SSSE3 required"
    );
    let data = std::fs::read("corpora/wikidata.bz2").expect("corpora/wikidata.bz2 missing");
    let k = Kernels::detect();
    assert!(k.clmul(), "mibz2 Kernels::detect() must enable clmul");

    println!(
        "workload\tarm\tmed_ms\tiqr_ms\tmin_ms\tmax_ms\tgbps\tspeedup_vs_c1\tratio_vs_c0\ttable_lookups\tbarrett_reds\taux_bytes\tnote"
    );

    let mode = std::env::args().nth(1).unwrap_or_else(|| "all".to_string());
    if mode == "all" || mode == "w1" {
        run_w1(&data, k);
    }
    if mode == "all" || mode == "w2" {
        run_w2(&data, k);
    }
    if mode == "all" || mode == "w3" {
        run_w3(&data, k);
    }
}
