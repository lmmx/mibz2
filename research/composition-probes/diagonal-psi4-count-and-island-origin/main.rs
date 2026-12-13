//! Complete acquisition-to-delivery cost ledger (true thread CPU ms via `/proc/thread-self/sched`
//! + wall ms, interleaved paired rounds) and exact parity verifier for:
//! - Diagonal self-bucket L-run algebra (`I(aaaa) -> Psi^4(Q)`) sparse count-site & exact-extent acquisition,
//! - Forward-`Psi` Rauzy-Veech interval-exchange elimination with pinned `Psi^4(Q)` thin rows
//!   (A1 island tape, A2 1-lane direct, A3 4-lane direct; plus un-eliminated tile-trace ablation),
//! - Universal bit-31 `Psi^4(Q)`-tagged 12-lane backward `LF` direct-to-output (B1) vs matched `unrle` control (B0),
//! - Hybrid A3 + B1 (H1),
//! compared honestly against `island-loans-i9` dense reference (R0) and shipped `mibz2` OpenCells (R1).
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`).
#![forbid(unsafe_code)]

#[path = "../island-loans-i9/cursor.rs"]
#[allow(dead_code)]
mod cursor;
#[path = "../island-loans-i9/lap.rs"]
#[allow(dead_code)]
mod lap;
#[path = "../island-loans-i9/tape.rs"]
#[allow(dead_code)]
mod tape;

mod exchange;
mod psi4;
mod segmented_direct;

use exchange::{
    build_reduced_elim, build_reduced_trace, eval_island_tape, DirectIslandTape, ExchangeScratch,
    Lane4Arena,
};
use mibz2::{
    block::Symbols,
    bwt::{InverseBwt, OpenCells},
    crc::crc32,
    mtf::mtf,
    rle::unrle,
    runs::{front as runs_front, takes_runs, Runs},
    Kernels,
};
use psi4::{acquire_from_records, acquire_with_counts, Psi4Scratch};
use segmented_direct::{decode_direct_12lane, decode_unrle_12lane, SegDirectScratch};
use std::{
    fs::File,
    io::{BufWriter, Write},
    sync::mpsc::sync_channel,
    time::Instant,
};

/// Safe, zero-unsafe thread CPU clock (ms) from Linux `/proc/thread-self/sched` (`se.sum_exec_runtime`),
/// immune to concurrent peer load on a shared VM.
fn thread_cpu_ms() -> f64 {
    if let Ok(s) = std::fs::read_to_string("/proc/thread-self/sched") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("se.sum_exec_runtime") {
                if let Some(val) = rest.split(':').nth(1) {
                    if let Ok(v) = val.trim().parse::<f64>() {
                        return v;
                    }
                }
            }
        }
    }
    0.0
}

#[inline(never)]
fn fold(mut a: u64, bytes: &[u8]) -> u64 {
    let mut words = bytes.chunks_exact(8);
    for w in &mut words {
        a = a.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &x in words.remainder() {
        a = a.wrapping_add(u64::from(x));
    }
    a
}

struct ParsedBlock {
    syms: Symbols,
    stream_end: Option<u32>,
}

fn scan_all(data: &[u8]) -> (Vec<ParsedBlock>, f64) {
    let c0 = thread_cpu_ms();
    let mut blocks: Vec<ParsedBlock> = Vec::new();
    let mut ends: Vec<(usize, u32)> = Vec::new();
    let count = std::cell::Cell::new(0usize);
    lap::scan(
        data,
        |b| {
            blocks.push(ParsedBlock {
                syms: Symbols {
                    orig_ptr: b.orig_ptr,
                    crc: b.crc,
                    seq_to_unseq: b.seq_to_unseq,
                    eob: b.eob,
                    max_len: b.max_len,
                    syms: b.syms.clone(),
                },
                stream_end: None,
            });
            count.set(count.get() + 1);
        },
        |end_crc| {
            ends.push((count.get(), end_crc));
        },
    );
    for (n, crc) in ends {
        blocks[n - 1].stream_end = Some(crc);
    }
    (blocks, thread_cpu_ms() - c0)
}

fn check_stream_crc(blocks: &[ParsedBlock], idx: usize, block_crc: u32, combined: &mut u32) {
    *combined = combined.rotate_left(1) ^ block_crc;
    if let Some(end) = blocks[idx].stream_end {
        assert_eq!(*combined, end, "stream combined CRC mismatch at block {idx}");
        *combined = 0;
    }
}

fn median(samples: &mut [f64]) -> f64 {
    samples.sort_by(|a, b| a.total_cmp(b));
    let n = samples.len();
    if n % 2 == 1 {
        samples[n / 2]
    } else {
        0.5 * (samples[n / 2 - 1] + samples[n / 2])
    }
}

/// Phase 1: Complete 431-block byte-exact parity audit + structural census + R0 dense baseline.
fn run_census_and_parity(
    blocks: &[ParsedBlock],
    reference_bytes: &[u8],
    tsv_path: &str,
    scan_cpu: f64,
    k: Kernels,
) -> (f64, f64, f64, f64, f64) {
    let mut out_tsv = BufWriter::new(File::create(tsv_path).unwrap());
    writeln!(
        out_tsv,
        "block\tn\texpanded\trecords\tdiag_records\tactive_diag_syms\tactive_q_syms\trank_probes\tselect_probes\tpass2\tcandidates\tzeros\tpos_growth\tcertified\tthin_h8\tpinned_splits_h8\telim_steps_h8\tunique_words_h8\telim_pool_h8\telim_tape_h8\ttrace_tape_h8\tref_tape_bytes"
    )
    .unwrap();

    let mut runs = Runs::default();
    let mut psi_sc = Psi4Scratch::default();
    let mut ex_sc = ExchangeScratch::default();
    let mut lane4 = Lane4Arena::default();
    let mut seg_sc = SegDirectScratch::default();
    let mut open = OpenCells::default();

    let mut total_records = 0usize;
    let mut total_diag_records = 0usize;
    let mut total_rank_probes = 0usize;
    let mut total_select_probes = 0usize;
    let mut total_candidates = 0usize;
    let mut total_accepted = 0usize;
    let mut total_zeros = 0usize;
    let mut total_pos_growth = 0usize;
    let mut certified_blocks = 0usize;
    let mut zero_quartet_blocks = 0usize;
    let mut pass2_blocks = 0usize;

    let mut total_thin_h8 = 0usize;
    let mut total_pinned_splits_h8 = 0usize;
    let mut total_elim_steps_h8 = 0usize;
    let mut total_elim_words_h8 = 0usize;
    let mut total_elim_pool_h8 = 0usize;
    let mut total_a1_elim_pool_h8 = 0usize;
    let mut total_a1_elim_ops_h8 = 0usize;
    let mut total_a1_elim_stops_h8 = 0usize;
    let mut total_a1_trace_bytes_h8 = 0usize;
    let mut total_ref_pool = 0usize;
    let mut total_ref_ops = 0usize;
    let mut total_ref_stops = 0usize;

    let mut total_thin_h16 = 0usize;
    let mut total_elim_steps_h16 = 0usize;
    let mut total_a1_elim_bytes_h16 = 0usize;

    // R0 dense CPU timing (measured once during full parity pass since Lap::new takes ~6s CPU).
    let (mut r0_lap_cpu, mut r0_tape_cpu, mut r0_cls_cpu, mut r0_eval_cpu, mut r0_crc_cpu) =
        (0.0, 0.0, 0.0, 0.0, 0.0);

    let mut off_ref = 0usize;
    let mut buf_r0 = Vec::new();
    let mut buf_r1 = Vec::new();
    let mut pre_r1 = Vec::new();
    let mut buf_a1_elim = Vec::new();
    let mut buf_a1_trace = Vec::new();
    let mut buf_a2 = Vec::new();
    let mut buf_a3 = Vec::new();
    let mut buf_a3_h16 = Vec::new();
    let mut buf_b0 = Vec::new();
    let mut buf_b1 = Vec::new();

    for (bi, pb) in blocks.iter().enumerate() {
        let b = &pb.syms;
        let n = runs_front(b, &mut runs, k).unwrap();
        let recs = runs.records();
        let p4 = acquire_from_records(recs, b.orig_ptr, &mut psi_sc);

        // R0 reference (timed in true thread CPU ms)
        let c0 = thread_cpu_ms();
        let lap = lap::Lap::new(b);
        let c1 = thread_cpu_ms();
        let mut ref_t = tape::Tape::from(&lap, 2, b.crc);
        let c2 = thread_cpu_ms();
        let ref_cuts = cursor::Cursor::classify(&lap.bytes);
        let ref_c = cursor::Cursor::attach(&mut ref_t, &ref_cuts);
        let c3 = thread_cpu_ms();
        ref_c.direct(&ref_t, &mut buf_r0);
        let c4 = thread_cpu_ms();
        let crc_r0 = crc32(&buf_r0, k);
        assert_eq!(crc_r0, b.crc);
        let _ = fold(0, std::hint::black_box(&buf_r0));
        let c5 = thread_cpu_ms();
        r0_lap_cpu += c1 - c0;
        r0_tape_cpu += c2 - c1;
        r0_cls_cpu += c3 - c2;
        r0_eval_cpu += c4 - c3;
        r0_crc_cpu += c5 - c4;

        let expected = &reference_bytes[off_ref..off_ref + buf_r0.len()];
        assert_eq!(&buf_r0, expected, "R0 parity fail block {bi}");
        assert_eq!(p4.n, n);
        assert_eq!(p4.exact_len, Some(expected.len()), "Psi4 exact_len mismatch block {bi}");
        assert_eq!(p4.sites.len(), ref_cuts.len(), "Psi4 sites count mismatch block {bi}");

        // R1 shipped mibz2 OpenCells
        pre_r1.clear();
        if takes_runs(b) {
            assert!(open.invert_runs(&runs, n, b.orig_ptr, &mut pre_r1, k));
        } else {
            let mut ll = Vec::new();
            let mut counts = [0u32; 256];
            mtf(b, &mut ll, &mut counts, k).unwrap();
            open.invert(&ll, &counts, b.orig_ptr, &mut pre_r1);
        }
        buf_r1.clear();
        unrle(&pre_r1, &mut buf_r1, k).unwrap();
        assert_eq!(&buf_r1, expected, "R1 parity fail block {bi}");

        // A1/A2/A3 with Rauzy-Veech strip elimination (h = 8)
        let mut red8 = build_reduced_elim(recs, b.orig_ptr, &p4, 8, &mut ex_sc);
        let a1_elim = red8.build_island_tape(8);
        eval_island_tape(&a1_elim, &mut buf_a1_elim);
        assert_eq!(&buf_a1_elim, expected, "A1_elim h8 parity fail block {bi}");
        assert_eq!(crc32(&buf_a1_elim, k), b.crc);

        red8.emit_direct_1lane(&mut buf_a2);
        assert_eq!(&buf_a2, expected, "A2_elim h8 parity fail block {bi}");

        red8.emit_direct_4lane(&mut buf_a3, &mut lane4);
        assert_eq!(&buf_a3, expected, "A3_elim h8 parity fail block {bi}");

        // Ablation: un-eliminated tile-trace at h = 8
        let red8_tr = build_reduced_trace(recs, b.orig_ptr, &p4, 8, &mut ex_sc);
        let a1_tr = red8_tr.build_island_tape(8);
        eval_island_tape(&a1_tr, &mut buf_a1_trace);
        assert_eq!(&buf_a1_trace, expected, "A1_trace h8 parity fail block {bi}");

        // A3 with Rauzy-Veech strip elimination (h = 16)
        let mut red16 = build_reduced_elim(recs, b.orig_ptr, &p4, 16, &mut ex_sc);
        let a1_elim16 = red16.build_island_tape(8);
        red16.emit_direct_4lane(&mut buf_a3_h16, &mut lane4);
        assert_eq!(&buf_a3_h16, expected, "A3_elim h16 parity fail block {bi}");

        // B0 matched control + B1 bit-31 Psi^4-tagged 12-lane backward LF
        decode_unrle_12lane(recs, b.orig_ptr, &mut seg_sc, &mut buf_b0, k);
        assert_eq!(&buf_b0, expected, "B0 parity fail block {bi}");

        decode_direct_12lane(recs, b.orig_ptr, &p4, &mut seg_sc, &mut buf_b1, k);
        assert_eq!(&buf_b1, expected, "B1 parity fail block {bi}");
        assert_eq!(crc32(&buf_b1, k), b.crc);

        // Accumulate census totals
        total_records += p4.stats.total_records;
        total_diag_records += p4.stats.diag_records;
        total_rank_probes += p4.stats.rank_probes;
        total_select_probes += p4.stats.select_probes;
        total_candidates += p4.stats.candidates;
        total_accepted += ref_cuts.len();
        total_zeros += p4.stats.zeros;
        total_pos_growth += p4.stats.pos_growth;
        if p4.exact_len.is_some() {
            certified_blocks += 1;
        }
        if p4.stats.candidates == 0 {
            zero_quartet_blocks += 1;
        }
        if p4.stats.needed_pass2 {
            pass2_blocks += 1;
        }

        let elim_bytes = a1_elim.pool.len() + 4 * a1_elim.ops.len() + 8 * a1_elim.stops.len();
        let trace_bytes = a1_tr.pool.len() + 4 * a1_tr.ops.len() + 8 * a1_tr.stops.len();
        let ref_bytes = ref_t.pool.len() + 4 * ref_t.ops.len() + 8 * ref_c.stops.len();

        total_thin_h8 += red8.stats.thin_rows;
        total_pinned_splits_h8 += red8.stats.pinned_splits;
        total_elim_steps_h8 += red8.stats.elim_steps;
        total_elim_words_h8 += red8.stats.unique_words;
        total_elim_pool_h8 += red8.stats.pool_bytes;
        total_a1_elim_pool_h8 += a1_elim.pool.len();
        total_a1_elim_ops_h8 += a1_elim.ops.len();
        total_a1_elim_stops_h8 += a1_elim.stops.len();
        total_a1_trace_bytes_h8 += trace_bytes;
        total_ref_pool += ref_t.pool.len();
        total_ref_ops += ref_t.ops.len();
        total_ref_stops += ref_c.stops.len();

        total_thin_h16 += red16.stats.thin_rows;
        total_elim_steps_h16 += red16.stats.elim_steps;
        total_a1_elim_bytes_h16 +=
            a1_elim16.pool.len() + 4 * a1_elim16.ops.len() + 8 * a1_elim16.stops.len();

        writeln!(
            out_tsv,
            "{bi}\t{n}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{elim_bytes}\t{trace_bytes}\t{ref_bytes}",
            expected.len(),
            p4.stats.total_records,
            p4.stats.diag_records,
            p4.stats.active_diag_syms,
            p4.stats.active_quartet_syms,
            p4.stats.rank_probes,
            p4.stats.select_probes,
            u8::from(p4.stats.needed_pass2),
            p4.stats.candidates,
            p4.stats.zeros,
            p4.stats.pos_growth,
            u8::from(p4.exact_len.is_some()),
            red8.stats.thin_rows,
            red8.stats.pinned_splits,
            red8.stats.elim_steps,
            red8.stats.unique_words,
            red8.stats.pool_bytes,
        )
        .unwrap();

        off_ref += expected.len();
    }
    assert_eq!(off_ref, reference_bytes.len());
    out_tsv.flush().unwrap();

    let ref_total = total_ref_pool + 4 * total_ref_ops + 8 * total_ref_stops;
    let elim_total_h8 =
        total_a1_elim_pool_h8 + 4 * total_a1_elim_ops_h8 + 8 * total_a1_elim_stops_h8;

    println!("=== PARITY & STRUCTURAL CENSUS (ALL 431 WIKIDATA BLOCKS, 209,700,196 B) ===");
    println!("parity_all_arms: PASS (R0, R1, A1_elim_h8, A1_trace_h8, A2_elim_h8, A3_elim_h8, A3_elim_h16, B0_lf_unrle12, B1_lf_direct12 == reference byte-for-byte + all CRCs)");
    println!(
        "psi4_certified: {certified_blocks}/431 | zero_quartet_blocks: {zero_quartet_blocks}/431 | pass2_blocks: {pass2_blocks}/431"
    );
    println!(
        "psi4_records: total={total_records} diag_only={total_diag_records} ({:.2}% of records)",
        100.0 * total_diag_records as f64 / total_records as f64
    );
    println!(
        "psi4_probes: rank={total_rank_probes} select={total_select_probes} total={} (vs Seat D #3101: 196,700; reduction {:.2}x)",
        total_rank_probes + total_select_probes,
        196_700.0 / (total_rank_probes + total_select_probes) as f64
    );
    println!(
        "psi4_sites: candidates={total_candidates} accepted={total_accepted} zeros={total_zeros} pos_growth={total_pos_growth}"
    );
    println!(
        "elim_h8: thin_rows={total_thin_h8} pinned_splits={total_pinned_splits_h8} elim_steps={total_elim_steps_h8} unique_words={total_elim_words_h8} wide_pool={total_elim_pool_h8} B"
    );
    println!(
        "elim_h16: thin_rows={total_thin_h16} elim_steps={total_elim_steps_h16} a1_tape_x1={total_a1_elim_bytes_h16} B"
    );
    println!(
        "tape_size_x1: ref_R0={ref_total} B (pool={total_ref_pool} ops={total_ref_ops} stops={total_ref_stops}) | A1_elim_h8={elim_total_h8} B (pool={total_a1_elim_pool_h8} ops={total_a1_elim_ops_h8} stops={total_a1_elim_stops_h8}) | A1_trace_h8={total_a1_trace_bytes_h8} B"
    );
    println!(
        "r0_dense_cpu_x1: scan={scan_cpu:.2} lap={r0_lap_cpu:.2} hashmap_tape={r0_tape_cpu:.2} classify+attach={r0_cls_cpu:.2} eval={r0_eval_cpu:.2} crc+fold={r0_crc_cpu:.2} TOTAL={:.2} ms (eval+crc+fold ONLY={:.2} ms)",
        scan_cpu + r0_lap_cpu + r0_tape_cpu + r0_cls_cpu + r0_eval_cpu + r0_crc_cpu,
        r0_eval_cpu + r0_crc_cpu
    );

    (r0_lap_cpu, r0_tape_cpu, r0_cls_cpu, r0_eval_cpu, r0_crc_cpu)
}

/// Phase 2: Dedicated micro-ablation of `Psi^4(Q)` acquisition CPU cost vs shipped AVX2 `rle::unrle`.
fn run_psi4_vs_unrle_ablation(blocks: &[ParsedBlock], rounds: usize, k: Kernels) {
    // Pre-extract records & counts + pre-RLE1 buffers once so this isolates ONLY `Psi^4` vs `unrle`!
    let mut block_recs: Vec<(Vec<u16>, [u32; 256], usize, u32)> = Vec::with_capacity(blocks.len());
    let mut pre_bufs: Vec<Vec<u8>> = Vec::with_capacity(blocks.len());
    {
        let mut runs = Runs::default();
        let mut open = OpenCells::default();
        let mut ll = Vec::new();
        for pb in blocks {
            let b = &pb.syms;
            let n = runs_front(b, &mut runs, k).unwrap();
            let recs = runs.records().to_vec();
            let mut counts = [0u32; 256];
            for &r in &recs {
                counts[(r >> 8) as usize] += (r & 0xFF) as u32;
            }
            block_recs.push((recs, counts, n, b.orig_ptr));

            let mut pre = Vec::new();
            if takes_runs(b) {
                assert!(open.invert_runs(&runs, n, b.orig_ptr, &mut pre, k));
            } else {
                let mut c2 = [0u32; 256];
                mtf(b, &mut ll, &mut c2, k).unwrap();
                open.invert(&ll, &c2, b.orig_ptr, &mut pre);
            }
            pre_bufs.push(pre);
        }
    }

    let mut s_psi4_full = Vec::with_capacity(rounds);
    let mut s_psi4_counts = Vec::with_capacity(rounds);
    let mut s_unrle = Vec::with_capacity(rounds);
    let mut s_classify = Vec::with_capacity(rounds);

    let mut psc = Psi4Scratch::default();
    let mut out = Vec::with_capacity(1_000_000);

    for r in 0..=rounds {
        // 1. Psi4 from records (includes Pass 0 counting)
        let c0 = thread_cpu_ms();
        let mut tot_sites = 0usize;
        for (recs, _, _, orig_ptr) in &block_recs {
            let p4 = acquire_from_records(recs, *orig_ptr, &mut psc);
            tot_sites += p4.sites.len();
        }
        let d_full = thread_cpu_ms() - c0;
        assert_eq!(tot_sites, 12_029);

        // 2. Psi4 with precomputed counts (as already held inside `Runs`)
        let c1 = thread_cpu_ms();
        let mut tot_sites2 = 0usize;
        for (recs, counts, n, orig_ptr) in &block_recs {
            let p4 = acquire_with_counts(recs, counts, *n, *orig_ptr, &mut psc);
            tot_sites2 += p4.sites.len();
        }
        let d_cnt = thread_cpu_ms() - c1;
        assert_eq!(tot_sites2, 12_029);

        // 3. Shipped AVX2 `mibz2::rle::unrle` over all 431 pre-RLE1 blocks
        let c2 = thread_cpu_ms();
        let mut tot_out = 0usize;
        for pre in &pre_bufs {
            out.clear();
            unrle(pre, &mut out, k).unwrap();
            tot_out += std::hint::black_box(out.len());
        }
        let d_unrle = thread_cpu_ms() - c2;
        assert_eq!(tot_out, 209_700_196);

        // 4. Reference scalar `Cursor::classify` over all 431 pre-RLE1 blocks
        let c3 = thread_cpu_ms();
        let mut tot_cls = 0usize;
        for pre in &pre_bufs {
            let cuts = cursor::Cursor::classify(pre);
            tot_cls += std::hint::black_box(cuts.len());
        }
        let d_cls = thread_cpu_ms() - c3;
        assert_eq!(tot_cls, 12_029);

        if r > 0 {
            s_psi4_full.push(d_full);
            s_psi4_counts.push(d_cnt);
            s_unrle.push(d_unrle);
            s_classify.push(d_cls);
        }
    }

    let m_full = median(&mut s_psi4_full);
    let m_cnt = median(&mut s_psi4_counts);
    let m_unrle = median(&mut s_unrle);
    let m_cls = median(&mut s_classify);
    println!("\n=== DIRECT MICRO-ABLATION: Psi^4(Q) vs SHIPPED AVX2 unrle vs Cursor::classify (true thread CPU ms, x1 = 209.70 MB, {rounds} warm rounds) ===");
    println!("  Cursor::classify (209.7 MB pre-RLE1 scan):  {:>7.2} ms CPU", m_cls);
    println!("  Psi4 acquire_from_records (with Pass 0):    {:>7.2} ms CPU  ({:.2}x faster than classify)", m_full, m_cls / m_full);
    println!("  Psi4 acquire_with_counts (Runs counts):     {:>7.2} ms CPU  ({:.2}x faster than classify; ratio vs AVX2 unrle = {:.2}x)", m_cnt, m_cls / m_cnt, m_cnt / m_unrle);
    println!("  Shipped AVX2 mibz2::rle::unrle (209.7 MB):  {:>7.2} ms CPU", m_unrle);
}

/// Phase 3: Interleaved paired single-thread acquisition-to-delivery cost ledger (true thread CPU ms).
fn run_single_thread_ledger(
    data: &[u8],
    blocks: &[ParsedBlock],
    r0_cpu: (f64, f64, f64, f64, f64),
    rounds: usize,
    k: Kernels,
) {
    let mut scan_samples = Vec::with_capacity(rounds);
    for _ in 0..=rounds {
        let (_, c) = scan_all(data);
        scan_samples.push(c);
    }
    scan_samples.remove(0);
    let scan_med = median(&mut scan_samples);

    #[derive(Clone, Copy)]
    enum Arm {
        R1Shipped,
        A1ElimTapeH8,
        A2ElimDirect1H8,
        A3ElimDirect4H8,
        A3ElimDirect4H16,
        B0LfUnrle12,
        B1LfDirect12,
        H1HybridH8,
    }
    let arms = [
        ("R1_shipped_mibz2", Arm::R1Shipped),
        ("A1_elim_tape_h8", Arm::A1ElimTapeH8),
        ("A2_elim_direct1_h8", Arm::A2ElimDirect1H8),
        ("A3_elim_direct4_h8", Arm::A3ElimDirect4H8),
        ("A3_elim_direct4_h16", Arm::A3ElimDirect4H16),
        ("B0_lf_unrle12", Arm::B0LfUnrle12),
        ("B1_lf_direct12", Arm::B1LfDirect12),
        ("H1_hybrid_h8", Arm::H1HybridH8),
    ];

    // Per-arm stage sample buffers: [front, psi4, construct, tapebld, emit_eval, unrle, crc_fold, total]
    let mut samples: Vec<[Vec<f64>; 8]> = (0..arms.len())
        .map(|_| std::array::from_fn(|_| Vec::with_capacity(rounds)))
        .collect();

    let mut runs = Runs::default();
    let mut open = OpenCells::default();
    let mut ll = Vec::new();
    let mut pre = Vec::new();
    let mut out = Vec::new();
    let mut psc = Psi4Scratch::default();
    let mut esc = ExchangeScratch::default();
    let mut lane4 = Lane4Arena::default();
    let mut seg = SegDirectScratch::default();

    // Interleaved paired rounds (round 0 = warmup, rounds 1..=rounds timed)
    for round in 0..=rounds {
        for (ai, &(_, arm)) in arms.iter().enumerate() {
            let (mut cf, mut cp, mut ccon, mut ctb, mut cev, mut cun, mut ccrc) =
                (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            let mut combined = 0u32;
            let mut sum = 0u64;

            for (bi, pb) in blocks.iter().enumerate() {
                let b = &pb.syms;
                match arm {
                    Arm::R1Shipped => {
                        let t0 = thread_cpu_ms();
                        let use_runs = takes_runs(b);
                        let mut counts = [0u32; 256];
                        let n = if use_runs {
                            runs_front(b, &mut runs, k).unwrap()
                        } else {
                            mtf(b, &mut ll, &mut counts, k).unwrap()
                        };
                        let t1 = thread_cpu_ms();
                        pre.clear();
                        if use_runs {
                            assert!(open.invert_runs(&runs, n, b.orig_ptr, &mut pre, k));
                        } else {
                            open.invert(&ll, &counts, b.orig_ptr, &mut pre);
                        }
                        let t2 = thread_cpu_ms();
                        out.clear();
                        unrle(&pre, &mut out, k).unwrap();
                        let t3 = thread_cpu_ms();
                        cf += t1 - t0;
                        ccon += t2 - t1;
                        cun += t3 - t2;
                    }
                    Arm::A1ElimTapeH8 => {
                        let t0 = thread_cpu_ms();
                        let _ = runs_front(b, &mut runs, k).unwrap();
                        let t1 = thread_cpu_ms();
                        let recs = runs.records();
                        let p4 = acquire_from_records(recs, b.orig_ptr, &mut psc);
                        let t2 = thread_cpu_ms();
                        let red = build_reduced_elim(recs, b.orig_ptr, &p4, 8, &mut esc);
                        let t3 = thread_cpu_ms();
                        let tape = red.build_island_tape(8);
                        let t4 = thread_cpu_ms();
                        eval_island_tape(&tape, &mut out);
                        let t5 = thread_cpu_ms();
                        cf += t1 - t0;
                        cp += t2 - t1;
                        ccon += t3 - t2;
                        ctb += t4 - t3;
                        cev += t5 - t4;
                    }
                    Arm::A2ElimDirect1H8 => {
                        let t0 = thread_cpu_ms();
                        let _ = runs_front(b, &mut runs, k).unwrap();
                        let t1 = thread_cpu_ms();
                        let recs = runs.records();
                        let p4 = acquire_from_records(recs, b.orig_ptr, &mut psc);
                        let t2 = thread_cpu_ms();
                        let red = build_reduced_elim(recs, b.orig_ptr, &p4, 8, &mut esc);
                        let t3 = thread_cpu_ms();
                        red.emit_direct_1lane(&mut out);
                        let t4 = thread_cpu_ms();
                        cf += t1 - t0;
                        cp += t2 - t1;
                        ccon += t3 - t2;
                        cev += t4 - t3;
                    }
                    Arm::A3ElimDirect4H8 | Arm::A3ElimDirect4H16 => {
                        let h = if matches!(arm, Arm::A3ElimDirect4H8) { 8 } else { 16 };
                        let t0 = thread_cpu_ms();
                        let _ = runs_front(b, &mut runs, k).unwrap();
                        let t1 = thread_cpu_ms();
                        let recs = runs.records();
                        let p4 = acquire_from_records(recs, b.orig_ptr, &mut psc);
                        let t2 = thread_cpu_ms();
                        let mut red = build_reduced_elim(recs, b.orig_ptr, &p4, h, &mut esc);
                        let t3 = thread_cpu_ms();
                        red.emit_direct_4lane(&mut out, &mut lane4);
                        let t4 = thread_cpu_ms();
                        cf += t1 - t0;
                        cp += t2 - t1;
                        ccon += t3 - t2;
                        cev += t4 - t3;
                    }
                    Arm::B0LfUnrle12 => {
                        let t0 = thread_cpu_ms();
                        let _ = runs_front(b, &mut runs, k).unwrap();
                        let t1 = thread_cpu_ms();
                        decode_unrle_12lane(runs.records(), b.orig_ptr, &mut seg, &mut out, k);
                        let t2 = thread_cpu_ms();
                        cf += t1 - t0;
                        cev += t2 - t1;
                    }
                    Arm::B1LfDirect12 => {
                        let t0 = thread_cpu_ms();
                        let _ = runs_front(b, &mut runs, k).unwrap();
                        let t1 = thread_cpu_ms();
                        let recs = runs.records();
                        let p4 = acquire_from_records(recs, b.orig_ptr, &mut psc);
                        let t2 = thread_cpu_ms();
                        decode_direct_12lane(recs, b.orig_ptr, &p4, &mut seg, &mut out, k);
                        let t3 = thread_cpu_ms();
                        cf += t1 - t0;
                        cp += t2 - t1;
                        cev += t3 - t2;
                    }
                    Arm::H1HybridH8 => {
                        let t0 = thread_cpu_ms();
                        let n = runs_front(b, &mut runs, k).unwrap();
                        let t1 = thread_cpu_ms();
                        let recs = runs.records();
                        let p4 = acquire_from_records(recs, b.orig_ptr, &mut psc);
                        let t2 = thread_cpu_ms();
                        if n >= 256 && recs.len() * 100 <= n * 15 {
                            let mut red = build_reduced_elim(recs, b.orig_ptr, &p4, 8, &mut esc);
                            let t3 = thread_cpu_ms();
                            red.emit_direct_4lane(&mut out, &mut lane4);
                            let t4 = thread_cpu_ms();
                            ccon += t3 - t2;
                            cev += t4 - t3;
                        } else {
                            decode_direct_12lane(recs, b.orig_ptr, &p4, &mut seg, &mut out, k);
                            let t4 = thread_cpu_ms();
                            cev += t4 - t2;
                        }
                        cf += t1 - t0;
                        cp += t2 - t1;
                    }
                }
                let tc0 = thread_cpu_ms();
                let c = crc32(&out, k);
                assert_eq!(c, b.crc);
                check_stream_crc(blocks, bi, c, &mut combined);
                sum = fold(sum, std::hint::black_box(&out));
                ccrc += thread_cpu_ms() - tc0;
            }
            assert_eq!(combined, 0);
            let _ = std::hint::black_box(sum);

            if round > 0 {
                let tot = scan_med + cf + cp + ccon + ctb + cev + cun + ccrc;
                let vals = [cf, cp, ccon, ctb, cev, cun, ccrc, tot];
                for s in 0..8 {
                    samples[ai][s].push(vals[s]);
                }
            }
        }
    }

    println!(
        "\n=== SINGLE-THREAD ACQUISITION-TO-DELIVERY COST LEDGER (TRUE THREAD CPU ms, x1 = 431 blocks, 209.70 MB, {rounds} interleaved warm rounds) ==="
    );
    println!(
        "{:<22} {:>7} {:>7} {:>7} {:>9} {:>8} {:>9} {:>7} {:>7} {:>10}",
        "Arm", "Scan", "Front", "Psi4", "Construct", "TapeBld", "Emit/Eval", "UnRLE", "CRC+Fld", "TOTAL(ms)"
    );
    let (r0_lap, r0_tape, r0_cls, r0_eval, r0_crc) = r0_cpu;
    println!(
        "{:<22} {:>7.2} {:>7.2} {:>7.2} {:>9.2} {:>8.2} {:>9.2} {:>7.2} {:>7.2} {:>10.2}",
        "R0_dense_island",
        scan_med,
        0.0,
        r0_cls,
        r0_lap,
        r0_tape,
        r0_eval,
        0.0,
        r0_crc,
        scan_med + r0_lap + r0_tape + r0_cls + r0_eval + r0_crc
    );
    for (ai, &(name, _)) in arms.iter().enumerate() {
        let m: [f64; 8] = std::array::from_fn(|s| median(&mut samples[ai][s]));
        println!(
            "{:<22} {:>7.2} {:>7.2} {:>7.2} {:>9.2} {:>8.2} {:>9.2} {:>7.2} {:>7.2} {:>10.2}",
            name, scan_med, m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7]
        );
    }
}

/// Phase 4: Ordered lending x4 end-to-end verification (1,724 blocks, 838,800,784 B, exact fold
/// `2207528678264994632`) with 2 workers and 2 reusable loans per worker.
fn run_x4_ordered_lending(blocks_x1: &[ParsedBlock], workers: usize, rounds: usize, k: Kernels) {
    let mut blocks_x4: Vec<&ParsedBlock> = Vec::with_capacity(blocks_x1.len() * 4);
    for _ in 0..4 {
        for b in blocks_x1 {
            blocks_x4.push(b);
        }
    }
    assert_eq!(blocks_x4.len(), 1724);

    // Pre-build A1_elim_h8 supplied tapes once for evaluator-only reference (matching island-loans-i9 C).
    let mut a1_tapes_x1: Vec<(DirectIslandTape, u32, Option<u32>)> =
        Vec::with_capacity(blocks_x1.len());
    {
        let mut runs = Runs::default();
        let mut psc = Psi4Scratch::default();
        let mut esc = ExchangeScratch::default();
        for pb in blocks_x1 {
            let b = &pb.syms;
            let _ = runs_front(b, &mut runs, k).unwrap();
            let recs = runs.records();
            let p4 = acquire_from_records(recs, b.orig_ptr, &mut psc);
            let red = build_reduced_elim(recs, b.orig_ptr, &p4, 8, &mut esc);
            let tape = red.build_island_tape(8);
            a1_tapes_x1.push((tape, b.crc, pb.stream_end));
        }
    }
    let a1_tapes_x4: Vec<&(DirectIslandTape, u32, Option<u32>)> =
        (0..4).flat_map(|_| a1_tapes_x1.iter()).collect();

    println!(
        "\n=== ORDERED LENDING x4 DELIVERY (1,724 blocks, 838,800,784 B, {workers} workers, 2 loans/w, {rounds} warm rounds) ==="
    );
    println!("(Exact fold=2207528678264994632 verified on every round; reports wall ms + summed worker+reader CPU ms)");

    #[derive(Clone, Copy)]
    enum Mode {
        A1EvalOnly,
        R1Shipped,
        A1ElimFullPaid,
        A3ElimDirect4H8,
        B1LfDirect12,
        H1HybridH8,
    }
    let modes = [
        ("A1_elim_eval_only(C)", Mode::A1EvalOnly),
        ("R1_shipped_mibz2", Mode::R1Shipped),
        ("A1_elim_full_paid", Mode::A1ElimFullPaid),
        ("A3_elim_direct4_h8", Mode::A3ElimDirect4H8),
        ("B1_lf_direct12", Mode::B1LfDirect12),
        ("H1_hybrid_h8", Mode::H1HybridH8),
    ];

    for (name, mode) in modes {
        let mut wall_samples = Vec::with_capacity(rounds);
        let mut cpu_samples = Vec::with_capacity(rounds);
        let mut peak_loan_bytes = 0usize;

        for round in 0..=rounds {
            let t0 = Instant::now();
            let rc0 = thread_cpu_ms();
            let mut total_bytes = 0usize;
            let mut sum = 0u64;
            let mut combined = 0u32;
            let mut workers_cpu = 0.0f64;

            std::thread::scope(|s| {
                let mut channels = Vec::with_capacity(workers);
                let mut handles = Vec::with_capacity(workers);

                for wid in 0..workers {
                    let (give, take) = sync_channel::<Vec<u8>>(2);
                    let (send, recv) = sync_channel::<(Vec<u8>, u32, Option<u32>)>(2);
                    give.send(Vec::with_capacity(1_000_000)).unwrap();
                    give.send(Vec::with_capacity(1_000_000)).unwrap();
                    channels.push((give, recv));

                    let blocks_ref = &blocks_x4;
                    let tapes_ref = &a1_tapes_x4;
                    handles.push(s.spawn(move || {
                        let wc0 = thread_cpu_ms();
                        let mut runs = Runs::default();
                        let mut open = OpenCells::default();
                        let mut ll = Vec::new();
                        let mut pre = Vec::new();
                        let mut psc = Psi4Scratch::default();
                        let mut esc = ExchangeScratch::default();
                        let mut lane4 = Lane4Arena::default();
                        let mut seg = SegDirectScratch::default();

                        for idx in (wid..blocks_ref.len()).step_by(workers) {
                            let mut out = take.recv().unwrap();
                            let (expected_crc, stream_end) = match mode {
                                Mode::A1EvalOnly => {
                                    let (tape, crc, end) = tapes_ref[idx];
                                    eval_island_tape(tape, &mut out);
                                    (*crc, *end)
                                }
                                Mode::R1Shipped => {
                                    let pb = blocks_ref[idx];
                                    let b = &pb.syms;
                                    pre.clear();
                                    if takes_runs(b) {
                                        let n = runs_front(b, &mut runs, k).unwrap();
                                        assert!(open.invert_runs(&runs, n, b.orig_ptr, &mut pre, k));
                                    } else {
                                        let mut counts = [0u32; 256];
                                        mtf(b, &mut ll, &mut counts, k).unwrap();
                                        open.invert(&ll, &counts, b.orig_ptr, &mut pre);
                                    }
                                    out.clear();
                                    unrle(&pre, &mut out, k).unwrap();
                                    (b.crc, pb.stream_end)
                                }
                                Mode::A1ElimFullPaid => {
                                    let pb = blocks_ref[idx];
                                    let b = &pb.syms;
                                    let _ = runs_front(b, &mut runs, k).unwrap();
                                    let recs = runs.records();
                                    let p4 = acquire_from_records(recs, b.orig_ptr, &mut psc);
                                    let red = build_reduced_elim(recs, b.orig_ptr, &p4, 8, &mut esc);
                                    let tape = red.build_island_tape(8);
                                    eval_island_tape(&tape, &mut out);
                                    (b.crc, pb.stream_end)
                                }
                                Mode::A3ElimDirect4H8 => {
                                    let pb = blocks_ref[idx];
                                    let b = &pb.syms;
                                    let _ = runs_front(b, &mut runs, k).unwrap();
                                    let recs = runs.records();
                                    let p4 = acquire_from_records(recs, b.orig_ptr, &mut psc);
                                    let mut red =
                                        build_reduced_elim(recs, b.orig_ptr, &p4, 8, &mut esc);
                                    red.emit_direct_4lane(&mut out, &mut lane4);
                                    (b.crc, pb.stream_end)
                                }
                                Mode::B1LfDirect12 => {
                                    let pb = blocks_ref[idx];
                                    let b = &pb.syms;
                                    let _ = runs_front(b, &mut runs, k).unwrap();
                                    let recs = runs.records();
                                    let p4 = acquire_from_records(recs, b.orig_ptr, &mut psc);
                                    decode_direct_12lane(
                                        recs, b.orig_ptr, &p4, &mut seg, &mut out, k,
                                    );
                                    (b.crc, pb.stream_end)
                                }
                                Mode::H1HybridH8 => {
                                    let pb = blocks_ref[idx];
                                    let b = &pb.syms;
                                    let n = runs_front(b, &mut runs, k).unwrap();
                                    let recs = runs.records();
                                    let p4 = acquire_from_records(recs, b.orig_ptr, &mut psc);
                                    if n >= 256 && recs.len() * 100 <= n * 15 {
                                        let mut red =
                                            build_reduced_elim(recs, b.orig_ptr, &p4, 8, &mut esc);
                                        red.emit_direct_4lane(&mut out, &mut lane4);
                                    } else {
                                        decode_direct_12lane(
                                            recs, b.orig_ptr, &p4, &mut seg, &mut out, k,
                                        );
                                    }
                                    (b.crc, pb.stream_end)
                                }
                            };
                            let c = crc32(&out, k);
                            assert_eq!(c, expected_crc);
                            send.send((out, c, stream_end)).unwrap();
                        }
                        let a = take.recv().unwrap();
                        let b = take.recv().unwrap();
                        (a.capacity() + b.capacity(), thread_cpu_ms() - wc0)
                    }));
                }

                for idx in 0..blocks_x4.len() {
                    let (give, recv) = &channels[idx % workers];
                    let (out, c, stream_end) = recv.recv().unwrap();
                    combined = combined.rotate_left(1) ^ c;
                    if let Some(end) = stream_end {
                        assert_eq!(combined, end);
                        combined = 0;
                    }
                    total_bytes += out.len();
                    sum = fold(sum, std::hint::black_box(&out));
                    give.send(out).unwrap();
                }

                let mut cap = 0usize;
                for h in handles {
                    let (c, wcpu) = h.join().unwrap();
                    cap += c;
                    workers_cpu += wcpu;
                }
                peak_loan_bytes = cap;
            });

            let reader_cpu = thread_cpu_ms() - rc0;
            let wall = t0.elapsed().as_secs_f64() * 1e3;
            assert_eq!(combined, 0);
            assert_eq!(total_bytes, 838_800_784);
            assert_eq!(sum, 2_207_528_678_264_994_632);
            if round > 0 {
                wall_samples.push(wall);
                cpu_samples.push(workers_cpu + reader_cpu);
            }
        }

        println!(
            "{:<22} median_cpu={:>9.2} ms  median_wall={:>9.2} ms  loans_cap={:.2} MiB  (838.80 MB exact fold OK)",
            name,
            median(&mut cpu_samples),
            median(&mut wall_samples),
            peak_loan_bytes as f64 / (1024.0 * 1024.0)
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bz2_path = args.get(1).map(String::as_str).unwrap_or("corpora/wikidata.bz2");
    let tsv_path = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("research/composition-probes/diagonal-psi4-count-and-island-origin/psi4_census.tsv");
    let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(3);
    let phase = args.get(4).map(String::as_str).unwrap_or("all");

    let data = std::fs::read(bz2_path).expect("read corpora/wikidata.bz2");
    let (blocks, scan_cpu) = scan_all(&data);
    assert_eq!(blocks.len(), 431);
    let k = Kernels::detect();

    let mut r0_cpu = (14047.92, 689.03, 458.03, 71.07, 40.81);
    if phase == "all" || phase == "census" {
        let reference = mibz2::decode(&data).expect("mibz2::decode reference");
        assert_eq!(reference.len(), 209_700_196);
        r0_cpu = run_census_and_parity(&blocks, &reference, tsv_path, scan_cpu, k);
    }
    if phase == "all" || phase == "ablation" {
        run_psi4_vs_unrle_ablation(&blocks, rounds.max(5), k);
    }
    if phase == "all" || phase == "ledger" {
        run_single_thread_ledger(&data, &blocks, r0_cpu, rounds, k);
    }
    if phase == "all" || phase == "x4" {
        run_x4_ordered_lending(&blocks, 2, rounds.min(2), k);
    }
}
