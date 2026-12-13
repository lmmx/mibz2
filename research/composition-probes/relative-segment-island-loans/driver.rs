//! Complete acquisition-to-delivery cost ledger and paired benchmark comparing:
//! - `B0`: Shipped `mibz2` (`OpenCells`/`Segmented` -> pre-RLE1 -> dense `unrle` -> dense `crc32` -> fold)
//! - `S1A`: Joint Relative-Destination `ChunkList` Slice-Loan (in-walk L1d RLE1+CRC + `crc32_combine`)
//! - `S1B`: Joint Relative-Destination `PerSegContig` 16-Piece Loan (front-padded prefix splicing)
//! - `S2`: Joint Relative-Destination `PerSegContig` + Exact-Extent Single-Pass Contiguous Gather
//! - `S1B_NOFAST`: Ablation of `S1B` without the L1d-hot zero-count fast-path
//! - `I9_C`: `island-loans-i9` reference arm `C` (both full paid acquisition AND supplied evaluator-only)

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

use cursor::Cursor as I9Cursor;
use lap::Lap as I9Lap;
use tape::Tape as I9Tape;

use mibz2::bits::Bits;
use mibz2::block::{read_item, Item, Symbols};
use mibz2::open::rel_lanes::{LayoutMode, RelLoan};
use mibz2::open::{StageTimings, WorkerState};
use mibz2::Kernels;
use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};

struct ScannedBlock {
    syms: Symbols,
    end_crc: Option<u32>,
}

fn scan_corpus(data: &[u8]) -> (Vec<ScannedBlock>, Duration) {
    let t0 = Instant::now();
    let mut blocks = Vec::new();
    let mut pos = 0usize;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        loop {
            match read_item(&mut br, level, Vec::new()).unwrap() {
                Item::Block(b) => {
                    blocks.push(ScannedBlock {
                        syms: b,
                        end_crc: None,
                    });
                }
                Item::End(crc) => {
                    blocks.last_mut().unwrap().end_crc = Some(crc);
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    (blocks, t0.elapsed())
}

#[derive(Clone, Copy, Debug)]
enum Arm {
    B0,
    S1A,
    S1AHot,
    S1B,
    S2,
    S1BNoFast,
    S1C4K,
    S1C8K,
    S1C16K,
    S1C8KGather,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::B0 => "B0",
            Arm::S1A => "S1A",
            Arm::S1AHot => "S1A_HOT",
            Arm::S1B => "S1B",
            Arm::S2 => "S2",
            Arm::S1BNoFast => "S1B_NOFAST",
            Arm::S1C4K => "S1C_4K",
            Arm::S1C8K => "S1C_8K",
            Arm::S1C16K => "S1C_16K",
            Arm::S1C8KGather => "S1C_8K_GATHER",
        }
    }
}

/// Exact nanosecond on-CPU time for the calling thread from Linux `/proc/thread-self/schedstat`
/// (100% safe Rust, immune to sibling-peer scheduling contention on the shared devbox).
#[inline]
fn thread_cpu_ns() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") {
        if let Some(tok) = s.split_whitespace().next() {
            if let Ok(ns) = tok.parse::<u64>() {
                return ns;
            }
        }
    }
    0
}

struct RunSummary {
    wall_ns: u64,
    cpu_ns: u64,
    fold_ns: u64,
    total_bytes: usize,
    fold_sum: u64,
    stages: StageTimings,
    peak_loan_cap: usize,
    peak_worker_scratch_cap: usize,
}

fn run_single_worker(
    blocks: &[ScannedBlock],
    indices: &[usize],
    arm: Arm,
    k: Kernels,
    reference: Option<&[u8]>,
    record_timing: bool,
) -> RunSummary {
    let mut ws = WorkerState::new();
    let mut loan = RelLoan::new();
    let mut stages = StageTimings::default();
    let mut check_buf = Vec::new();

    let t_all = Instant::now();
    let cpu_start = thread_cpu_ns();
    let mut fold_ns = 0u64;
    let mut total_bytes = 0usize;
    let mut fold_sum = 0u64;
    let mut combined = 0u32;
    let check_stream_crc = indices.len() == blocks.len();

    for &idx in indices {
        let blk = &blocks[idx];
        let st = match arm {
            Arm::B0 => ws
                .decode_block_shipped(&blk.syms, k, &mut loan, record_timing)
                .unwrap(),
            Arm::S1A => ws
                .decode_block_rel(
                    &blk.syms,
                    LayoutMode::ChunkList,
                    true,
                    false,
                    k,
                    &mut loan,
                    record_timing,
                )
                .unwrap(),
            Arm::S1AHot => ws
                .decode_block_rel(
                    &blk.syms,
                    LayoutMode::ChunkList,
                    true,
                    true,
                    k,
                    &mut loan,
                    record_timing,
                )
                .unwrap(),
            Arm::S1B => ws
                .decode_block_rel(
                    &blk.syms,
                    LayoutMode::PerSegContig,
                    true,
                    false,
                    k,
                    &mut loan,
                    record_timing,
                )
                .unwrap(),
            Arm::S2 => ws
                .decode_block_rel(
                    &blk.syms,
                    LayoutMode::PerSegGather,
                    true,
                    false,
                    k,
                    &mut loan,
                    record_timing,
                )
                .unwrap(),
            Arm::S1BNoFast => ws
                .decode_block_rel(
                    &blk.syms,
                    LayoutMode::PerSegContig,
                    false,
                    false,
                    k,
                    &mut loan,
                    record_timing,
                )
                .unwrap(),
            Arm::S1C4K => ws
                .decode_block_rel_direct::<4096>(&blk.syms, false, k, &mut loan, record_timing)
                .unwrap(),
            Arm::S1C8K => ws
                .decode_block_rel_direct::<8192>(&blk.syms, false, k, &mut loan, record_timing)
                .unwrap(),
            Arm::S1C16K => ws
                .decode_block_rel_direct::<16384>(&blk.syms, false, k, &mut loan, record_timing)
                .unwrap(),
            Arm::S1C8KGather => ws
                .decode_block_rel_direct::<8192>(&blk.syms, true, k, &mut loan, record_timing)
                .unwrap(),
        };
        assert_eq!(
            loan.crc,
            blk.syms.crc,
            "block {idx} CRC mismatch on {}",
            arm.name()
        );
        if check_stream_crc {
            combined = combined.rotate_left(1) ^ loan.crc;
            if let Some(end_crc) = blk.end_crc {
                assert_eq!(
                    combined, end_crc,
                    "stream combined CRC mismatch at block {idx}"
                );
                combined = 0;
            }
        }
        if let Some(raw_ref) = reference {
            loan.copy_to_vec(&mut check_buf);
            let p = total_bytes % raw_ref.len();
            assert!(
                check_buf.as_slice() == &raw_ref[p..p + check_buf.len()],
                "byte mismatch on block {idx} arm {}",
                arm.name()
            );
        }
        let t_f = if record_timing {
            Some(Instant::now())
        } else {
            None
        };
        fold_sum = loan.fold_into(fold_sum);
        if let Some(t) = t_f {
            fold_ns += t.elapsed().as_nanos() as u64;
        }
        total_bytes += loan.total_len;
        stages.add(&st);
    }
    if check_stream_crc {
        assert_eq!(combined, 0);
    }

    RunSummary {
        wall_ns: t_all.elapsed().as_nanos() as u64,
        cpu_ns: thread_cpu_ns().saturating_sub(cpu_start),
        fold_ns,
        total_bytes,
        fold_sum,
        stages,
        peak_loan_cap: loan.capacity_bytes(),
        peak_worker_scratch_cap: ws.worker_scratch_capacity_bytes(),
    }
}

/// Ordered 2-worker lending pipeline matching `island-loans-i9`'s two-reusable-loans-per-worker
/// channel contract (one fixed ordered reader folds every block and checks combined CRCs).
fn run_parallel_loans(
    blocks: &[ScannedBlock],
    copies: usize,
    arm: Arm,
    workers: usize,
    k: Kernels,
) -> (u64, usize, u64, usize) {
    let n_total = blocks.len() * copies;
    let t_all = Instant::now();
    let mut total_bytes = 0usize;
    let mut fold_sum = 0u64;
    let mut combined = 0u32;
    let mut total_loan_cap = 0usize;

    std::thread::scope(|s| {
        let mut channels = Vec::with_capacity(workers);
        let mut handles = Vec::with_capacity(workers);
        for wid in 0..workers {
            let (give, take) = sync_channel::<RelLoan>(2);
            let (send, recv) = sync_channel::<(usize, RelLoan)>(2);
            give.send(RelLoan::new()).unwrap();
            give.send(RelLoan::new()).unwrap();
            channels.push((give, recv));
            handles.push(s.spawn(move || {
                let mut ws = WorkerState::new();
                let mut i = wid;
                while i < n_total {
                    let blk = &blocks[i % blocks.len()];
                    let mut loan = take.recv().unwrap();
                    match arm {
                        Arm::B0 => {
                            ws.decode_block_shipped(&blk.syms, k, &mut loan, false)
                                .unwrap();
                        }
                        Arm::S1A => {
                            ws.decode_block_rel(
                                &blk.syms,
                                LayoutMode::ChunkList,
                                true,
                                false,
                                k,
                                &mut loan,
                                false,
                            )
                            .unwrap();
                        }
                        Arm::S1AHot => {
                            ws.decode_block_rel(
                                &blk.syms,
                                LayoutMode::ChunkList,
                                true,
                                true,
                                k,
                                &mut loan,
                                false,
                            )
                            .unwrap();
                        }
                        Arm::S1B => {
                            ws.decode_block_rel(
                                &blk.syms,
                                LayoutMode::PerSegContig,
                                true,
                                false,
                                k,
                                &mut loan,
                                false,
                            )
                            .unwrap();
                        }
                        Arm::S2 => {
                            ws.decode_block_rel(
                                &blk.syms,
                                LayoutMode::PerSegGather,
                                true,
                                false,
                                k,
                                &mut loan,
                                false,
                            )
                            .unwrap();
                        }
                        Arm::S1BNoFast => {
                            ws.decode_block_rel(
                                &blk.syms,
                                LayoutMode::PerSegContig,
                                false,
                                false,
                                k,
                                &mut loan,
                                false,
                            )
                            .unwrap();
                        }
                        Arm::S1C4K => {
                            ws.decode_block_rel_direct::<4096>(
                                &blk.syms, false, k, &mut loan, false,
                            )
                            .unwrap();
                        }
                        Arm::S1C8K => {
                            ws.decode_block_rel_direct::<8192>(
                                &blk.syms, false, k, &mut loan, false,
                            )
                            .unwrap();
                        }
                        Arm::S1C16K => {
                            ws.decode_block_rel_direct::<16384>(
                                &blk.syms, false, k, &mut loan, false,
                            )
                            .unwrap();
                        }
                        Arm::S1C8KGather => {
                            ws.decode_block_rel_direct::<8192>(
                                &blk.syms, true, k, &mut loan, false,
                            )
                            .unwrap();
                        }
                    }
                    assert_eq!(loan.crc, blk.syms.crc);
                    send.send((i, loan)).unwrap();
                    i += workers;
                }
                let l0 = take.recv().unwrap();
                let l1 = take.recv().unwrap();
                l0.capacity_bytes() + l1.capacity_bytes()
            }));
        }

        for i in 0..n_total {
            let (give, recv) = &channels[i % workers];
            let (got_i, loan) = recv.recv().unwrap();
            debug_assert_eq!(got_i, i);
            let blk = &blocks[i % blocks.len()];
            combined = combined.rotate_left(1) ^ loan.crc;
            if let Some(end_crc) = blk.end_crc {
                assert_eq!(combined, end_crc);
                combined = 0;
            }
            fold_sum = loan.fold_into(fold_sum);
            total_bytes += loan.total_len;
            give.send(loan).unwrap();
        }

        for h in handles {
            total_loan_cap += h.join().unwrap();
        }
    });
    assert_eq!(combined, 0);
    (
        t_all.elapsed().as_nanos() as u64,
        total_bytes,
        fold_sum,
        total_loan_cap,
    )
}

#[inline(never)]
fn i9_fold(mut a: u64, bytes: &[u8]) -> u64 {
    let mut words = bytes.chunks_exact(8);
    for w in &mut words {
        a = a.wrapping_add(u64::from_le_bytes(w.try_into().unwrap()));
    }
    for &x in words.remainder() {
        a = a.wrapping_add(u64::from(x));
    }
    a
}

struct I9Item {
    t: I9Tape,
    c: I9Cursor,
}

fn benchmark_i9_reference(blocks: &[ScannedBlock], k: Kernels, raw_ref: &[u8]) {
    let mut dense_ns = 0u64;
    let mut tape_ns = 0u64;
    let mut classify_ns = 0u64;
    let mut attach_ns = 0u64;
    let mut items = Vec::with_capacity(blocks.len());

    for blk in blocks {
        let t0 = Instant::now();
        let lap = I9Lap::new(&blk.syms);
        dense_ns += t0.elapsed().as_nanos() as u64;

        let t1 = Instant::now();
        let mut tape = I9Tape::from(&lap, 2, blk.syms.crc);
        tape.end = blk.end_crc;
        tape_ns += t1.elapsed().as_nanos() as u64;

        let t2 = Instant::now();
        let cuts = I9Cursor::classify(&lap.bytes);
        classify_ns += t2.elapsed().as_nanos() as u64;

        let t3 = Instant::now();
        let cur = I9Cursor::attach(&mut tape, &cuts);
        attach_ns += t3.elapsed().as_nanos() as u64;

        items.push(I9Item { t: tape, c: cur });
    }

    let pool_bytes: usize = items.iter().map(|e| e.t.pool.len()).sum();
    let ops_bytes: usize = items.iter().map(|e| e.t.ops.len() * 4).sum();
    let stops_bytes: usize = items.iter().map(|e| e.c.stops.len() * 8).sum();
    let stops_count: usize = items.iter().map(|e| e.c.stops.len()).sum();
    let acq_total_ns = dense_ns + tape_ns + classify_ns + attach_ns;

    // Parity + 1 warm + 7 timed runs (1W supplied evaluator-only, and 2W supplied evaluator-only).
    let mut out = Vec::new();
    let mut eval_1w_ms = Vec::new();
    for r in 0..8usize {
        let t0 = Instant::now();
        let mut total = 0usize;
        let mut sum = 0u64;
        let mut combined = 0u32;
        for item in &items {
            item.c.direct(&item.t, &mut out);
            let c = mibz2::crc::crc32(&out, k);
            assert_eq!(c, item.t.crc);
            combined = combined.rotate_left(1) ^ c;
            if let Some(end) = item.t.end {
                assert_eq!(combined, end);
                combined = 0;
            }
            if r == 0 {
                assert!(out.as_slice() == &raw_ref[total..total + out.len()]);
            }
            sum = i9_fold(sum, std::hint::black_box(&out));
            total += out.len();
        }
        assert_eq!(combined, 0);
        assert_eq!(total, raw_ref.len());
        if r > 0 {
            eval_1w_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    eval_1w_ms.sort_by(|a, b| a.total_cmp(b));
    let med_1w = eval_1w_ms[eval_1w_ms.len() / 2];

    // 2W ordered lending supplied evaluator-only
    let items_ref: &[I9Item] = &items;
    let mut eval_2w_ms = Vec::new();
    for r in 0..8usize {
        let t0 = Instant::now();
        let mut total = 0usize;
        let mut sum = 0u64;
        let mut combined = 0u32;
        std::thread::scope(|s| {
            let mut chans = Vec::new();
            let mut handles = Vec::new();
            for wid in 0..2usize {
                let (give, take) = sync_channel::<Vec<u8>>(2);
                let (send, recv) = sync_channel::<(usize, Vec<u8>)>(2);
                give.send(Vec::new()).unwrap();
                give.send(Vec::new()).unwrap();
                chans.push((give, recv));
                handles.push(s.spawn(move || {
                    let mut i = wid;
                    while i < items_ref.len() {
                        let mut buf = take.recv().unwrap();
                        items_ref[i].c.direct(&items_ref[i].t, &mut buf);
                        assert_eq!(mibz2::crc::crc32(&buf, k), items_ref[i].t.crc);
                        send.send((i, buf)).unwrap();
                        i += 2;
                    }
                    let _ = take.recv().unwrap();
                    let _ = take.recv().unwrap();
                }));
            }
            for i in 0..items_ref.len() {
                let (give, recv) = &chans[i % 2];
                let (_, buf) = recv.recv().unwrap();
                combined = combined.rotate_left(1) ^ items_ref[i].t.crc;
                if let Some(end) = items_ref[i].t.end {
                    assert_eq!(combined, end);
                    combined = 0;
                }
                sum = i9_fold(sum, std::hint::black_box(&buf));
                total += buf.len();
                give.send(buf).unwrap();
            }
            for h in handles {
                h.join().unwrap();
            }
        });
        assert_eq!(combined, 0);
        assert_eq!(total, raw_ref.len());
        let _ = sum;
        if r > 0 {
            eval_2w_ms.push(t0.elapsed().as_secs_f64() * 1e3);
        }
    }
    eval_2w_ms.sort_by(|a, b| a.total_cmp(b));
    let med_2w = eval_2w_ms[eval_2w_ms.len() / 2];

    println!("\n=== ISLAND-LOANS-I9 REFERENCE (Arm C, Wikidata x1 = 431 blocks, 209.7 MB) ===");
    println!(
        "i9_c_programme\tpool_B={}\tops_B={}\tstops_B={}\tstops_n={}\ttotal_logical_B={}",
        pool_bytes,
        ops_bytes,
        stops_bytes,
        stops_count,
        pool_bytes + ops_bytes + stops_bytes
    );
    println!(
        "i9_c_acquisition_ms\tdense_lap={:.2}\ttape_intern={:.2}\tscalar_classify={:.2}\tsplit_attach={:.2}\ttotal_acq={:.2}",
        dense_ns as f64 / 1e6,
        tape_ns as f64 / 1e6,
        classify_ns as f64 / 1e6,
        attach_ns as f64 / 1e6,
        acq_total_ns as f64 / 1e6,
    );
    println!(
        "i9_c_eval_only_ms\tw1_med={:.2}\tw2_med={:.2}\tpaid_1w_total={:.2}",
        med_1w,
        med_2w,
        acq_total_ns as f64 / 1e6 + med_1w,
    );
}

fn median_and_iqr(vals: &[f64]) -> (f64, f64, f64) {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    let med = v[n / 2];
    let q1 = v[n / 4];
    let q3 = v[(3 * n) / 4];
    (med, q1, q3)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bz2_path = &args[1];
    let data = std::fs::read(bz2_path).expect("read wikidata.bz2");
    let k = Kernels::detect();
    let raw_ref = mibz2::decode(&data).expect("mibz2 reference decode");
    assert_eq!(raw_ref.len(), 209_700_196);

    let (blocks, scan_dur) = scan_corpus(&data);
    assert_eq!(blocks.len(), 431);
    println!(
        "CORPUS\tblocks={}\tdecoded_B={}\tscan_ms={:.2}\tkernels=avx2:{},clmul:{}",
        blocks.len(),
        raw_ref.len(),
        scan_dur.as_secs_f64() * 1e3,
        k.avx2(),
        k.clmul()
    );

    let all_idx: Vec<usize> = (0..blocks.len()).collect();

    // Identify the exact Open-admitted block indices via B0.
    let mut open_idx = Vec::new();
    {
        let mut ws = WorkerState::new();
        let mut loan = RelLoan::new();
        for (i, blk) in blocks.iter().enumerate() {
            let st = ws
                .decode_block_shipped(&blk.syms, k, &mut loan, false)
                .unwrap();
            if st.open_blocks == 1 {
                open_idx.push(i);
            }
        }
    }
    println!(
        "PARTITION\topen_blocks={}\tfallback_blocks={}",
        open_idx.len(),
        blocks.len() - open_idx.len()
    );

    let fast_mode = args.iter().any(|a| a == "--fast");
    let rescue_mode = args.iter().any(|a| a == "--rescue");
    if rescue_mode {
        run_rescue_suite(&blocks, &all_idx, &open_idx, k, &raw_ref);
        return;
    }
    let arms = [
        Arm::B0,
        Arm::S1A,
        Arm::S1AHot,
        Arm::S1B,
        Arm::S2,
        Arm::S1BNoFast,
    ];
    const N_ARMS: usize = 6;

    // 1. Exact byte-for-byte parity check + detailed sub-stage dissection on ALL 431 blocks (1W)
    println!("\n=== FULL PARITY & SUB-STAGE DISSECTION (1W, Wikidata x1 = 431 blocks) ===");
    let mut x1_fold_ref = 0u64;
    for &arm in &arms {
        let res = run_single_worker(&blocks, &all_idx, arm, k, Some(&raw_ref), true);
        assert_eq!(res.total_bytes, 209_700_196);
        if x1_fold_ref == 0 {
            x1_fold_ref = res.fold_sum;
        } else {
            assert_eq!(res.fold_sum, x1_fold_ref, "fold mismatch on {}", arm.name());
        }
        let s = &res.stages;
        let rs = &s.rel_stats;
        let total_slabs = rs.slab.slabs_zero_quartet + rs.slab.slabs_with_quartet;
        let zero_pct = if total_slabs > 0 {
            100.0 * rs.slab.slabs_zero_quartet as f64 / total_slabs as f64
        } else {
            0.0
        };
        println!(
            "DISSECT_ALL\tarm={}\tcpu_ms={:.2}\twall_ms={:.2}\tmtf={:.2}\tconstruct={:.2}\twalk={:.2}\tseam_crc={:.2}\tgather={:.2}\tfallback={:.2}\tunrle={:.2}\tcrc={:.2}\tfold={:.2}\tloan_KiB={:.1}\tscratch_KiB={:.1}\tslabs_zero={}/{}({:.1}%)\tquartets={}\tpref_raw_B={}\tpref_max={}\tseam_hits={}\tnon_coal={}\tslices={}",
            arm.name(),
            res.cpu_ns as f64 / 1e6,
            res.wall_ns as f64 / 1e6,
            s.mtf_ns as f64 / 1e6,
            s.open_construct_ns as f64 / 1e6,
            s.open_walk_ns as f64 / 1e6,
            s.seam_combine_ns as f64 / 1e6,
            s.gather_ns as f64 / 1e6,
            s.fallback_invert_ns as f64 / 1e6,
            s.unrle_ns as f64 / 1e6,
            s.crc_ns as f64 / 1e6,
            res.fold_ns as f64 / 1e6,
            res.peak_loan_cap as f64 / 1024.0,
            res.peak_worker_scratch_cap as f64 / 1024.0,
            rs.slab.slabs_zero_quartet,
            total_slabs,
            zero_pct,
            rs.slab.quartets_expanded,
            rs.prefix_raw_bytes,
            rs.max_prefix_raw,
            rs.seam_interactions,
            rs.non_coalesced_segs,
            rs.delivered_slices,
        );
    }

    // 2. Paired shuffled rounds (1 warm + 7 measured, thread-CPU + wall, no inner timers)
    println!("\n=== PAIRED SHUFFLED ROUNDS (7 rounds after 1 warm, thread-CPU + wall, no inner timers) ===");
    let mut open_1w_cpu: [Vec<f64>; N_ARMS] = Default::default();
    let mut all_1w_cpu: [Vec<f64>; N_ARMS] = Default::default();
    let mut open_1w: [Vec<f64>; N_ARMS] = Default::default();
    let mut all_1w: [Vec<f64>; N_ARMS] = Default::default();
    let mut all_2w: [Vec<f64>; N_ARMS] = Default::default();

    for round in 0..8usize {
        let mut order = [0usize, 1, 2, 3, 4, 5];
        let mut rng = 2026121210u64 + round as u64;
        for i in (1..order.len()).rev() {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let j = ((rng >> 32) as usize) % (i + 1);
            order.swap(i, j);
        }
        for &ai in &order {
            let r_open = run_single_worker(&blocks, &open_idx, arms[ai], k, None, false);
            let r_all = run_single_worker(&blocks, &all_idx, arms[ai], k, None, false);
            assert_eq!(r_all.total_bytes, 209_700_196);
            assert_eq!(r_all.fold_sum, x1_fold_ref);
            if !fast_mode {
                let (w2_ns, w2_bytes, w2_fold, _) = run_parallel_loans(&blocks, 1, arms[ai], 2, k);
                assert_eq!(w2_bytes, 209_700_196);
                assert_eq!(w2_fold, x1_fold_ref);
                if round > 0 {
                    all_2w[ai].push(w2_ns as f64 / 1e6);
                }
            }
            if round > 0 {
                open_1w_cpu[ai].push(r_open.cpu_ns as f64 / 1e6);
                all_1w_cpu[ai].push(r_all.cpu_ns as f64 / 1e6);
                open_1w[ai].push(r_open.wall_ns as f64 / 1e6);
                all_1w[ai].push(r_all.wall_ns as f64 / 1e6);
            }
        }
    }

    for (ai, &arm) in arms.iter().enumerate() {
        let (moc, q1oc, q3oc) = median_and_iqr(&open_1w_cpu[ai]);
        let (mac, q1ac, q3ac) = median_and_iqr(&all_1w_cpu[ai]);
        let (mo, q1o, q3o) = median_and_iqr(&open_1w[ai]);
        let (ma, q1a, q3a) = median_and_iqr(&all_1w[ai]);
        println!(
            "PAIRED_CPU\tarm={}\topen_1w_cpu_ms={:.2}[{:.2},{:.2}]\tall_1w_cpu_ms={:.2}[{:.2},{:.2}]",
            arm.name(), moc, q1oc, q3oc, mac, q1ac, q3ac
        );
        if !fast_mode {
            let (m2, q12, q32) = median_and_iqr(&all_2w[ai]);
            println!(
                "PAIRED_WALL\tarm={}\topen_1w_ms={:.2}[{:.2},{:.2}]\tall_1w_ms={:.2}[{:.2},{:.2}]\tall_2w_ms={:.2}[{:.2},{:.2}]",
                arm.name(), mo, q1o, q3o, ma, q1a, q3a, m2, q12, q32
            );
        }
    }

    for ai in 1..arms.len() {
        let roc: Vec<f64> = (0..7)
            .map(|r| open_1w_cpu[ai][r] / open_1w_cpu[0][r])
            .collect();
        let rac: Vec<f64> = (0..7)
            .map(|r| all_1w_cpu[ai][r] / all_1w_cpu[0][r])
            .collect();
        let (moc, loc, hoc) = median_and_iqr(&roc);
        let (mac, lac, hac) = median_and_iqr(&rac);
        println!(
            "RATIO_CPU_VS_B0\tarm={}\topen_1w_cpu={:.4}[{:.4},{:.4}]\tall_1w_cpu={:.4}[{:.4},{:.4}]",
            arms[ai].name(), moc, loc, hoc, mac, lac, hac
        );
    }

    // 2b. Exact B0 vs S1A_HOT single-worker thread-CPU sub-stage dissection on 233 Open blocks!
    println!("\n=== EXACT THREAD-CPU SUB-STAGE DISSECTION (233 Open blocks) ===");
    {
        let mut ws = WorkerState::new();
        let mut loan = RelLoan::new();
        let (mut mtf_ns, mut con_ns, mut walk_b0_ns, mut unrle_ns, mut crc_ns, mut fold_b0_ns) =
            (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
        let (mut walk_s1a_ns, mut fold_s1a_ns) = (0u64, 0u64);
        for &idx in &open_idx {
            let blk = &blocks[idx];
            let c0 = thread_cpu_ns();
            let n = mibz2::runs::front(&blk.syms, &mut ws.runs, k).unwrap();
            let c1 = thread_cpu_ns();
            let (n2, m, mark, bits) = ws.prepare_open_graph(&blk.syms, k).unwrap();
            assert_eq!(n, n2);
            let c2 = thread_cpu_ns();
            mtf_ns += c1.saturating_sub(c0);
            // prepare_open_graph ran front + construct; subtract front estimate or just time walk/unrle/crc:
            con_ns += c2.saturating_sub(c1).saturating_sub(c1.saturating_sub(c0));

            let cw0 = thread_cpu_ns();
            ws.walk_built_only(n, m, mark, bits);
            let cw1 = thread_cpu_ns();
            loan.clear_for_block();
            mibz2::rle::unrle(&ws.scratch_raw, &mut loan.contiguous, k).unwrap();
            let cw2 = thread_cpu_ns();
            loan.crc = mibz2::crc::crc32(&loan.contiguous, k);
            let cw3 = thread_cpu_ns();
            loan.total_len = loan.contiguous.len();
            loan.slices.push(mibz2::open::rel_lanes::SliceRef::Contig(
                0,
                loan.total_len as u32,
            ));
            let f_b0 = loan.fold_into(0);
            let cw4 = thread_cpu_ns();
            walk_b0_ns += cw1.saturating_sub(cw0);
            unrle_ns += cw2.saturating_sub(cw1);
            crc_ns += cw3.saturating_sub(cw2);
            fold_b0_ns += cw4.saturating_sub(cw3);

            let cs0 = thread_cpu_ns();
            ws.eval_built_rel(n, m, mark, bits, LayoutMode::ChunkList, true, k, &mut loan)
                .unwrap();
            let cs1 = thread_cpu_ns();
            let f_s1a = loan.fold_into(0);
            let cs2 = thread_cpu_ns();
            assert_eq!(loan.crc, blk.syms.crc);
            assert_eq!(f_s1a, f_b0);
            walk_s1a_ns += cs1.saturating_sub(cs0);
            fold_s1a_ns += cs2.saturating_sub(cs1);
        }
        println!(
            "CPU_STAGES_233\tmtf={:.2}\tconstruct={:.2}\tb0_walk_perm_shift={:.2}\tb0_unrle={:.2}\tb0_crc={:.2}\tb0_fold={:.2}\tb0_post_total={:.2}\ts1a_walk_rle_crc_seam={:.2}\ts1a_fold={:.2}\ts1a_post_total={:.2}",
            mtf_ns as f64 / 1e6,
            con_ns as f64 / 1e6,
            walk_b0_ns as f64 / 1e6,
            unrle_ns as f64 / 1e6,
            crc_ns as f64 / 1e6,
            fold_b0_ns as f64 / 1e6,
            (walk_b0_ns + unrle_ns + crc_ns + fold_b0_ns) as f64 / 1e6,
            walk_s1a_ns as f64 / 1e6,
            fold_s1a_ns as f64 / 1e6,
            (walk_s1a_ns + fold_s1a_ns) as f64 / 1e6,
        );
    }

    if !fast_mode {
        // 3. Full x4 Wikidata parity verification (1,724 blocks, 838,800,784 B, exact island-loans-i9 fold!)
        println!("\n=== WIKIDATA x4 EXACT FOLD & 2W ORDERED LOAN CHECK (838,800,784 B) ===");
        for &arm in &[Arm::B0, Arm::S1AHot, Arm::S1A, Arm::S1B, Arm::S2] {
            let (ns, bytes, sum, loan_cap) = run_parallel_loans(&blocks, 4, arm, 2, k);
            assert_eq!(bytes, 838_800_784);
            assert_eq!(
                sum,
                2207528678264994632,
                "x4 fold mismatch on {}",
                arm.name()
            );
            println!(
                "X4_2W\tarm={}\twall_ms={:.2}\tbytes={}\tfold={}\ttotal_loan_KiB={:.1}",
                arm.name(),
                ns as f64 / 1e6,
                bytes,
                sum,
                loan_cap as f64 / 1024.0
            );
        }

        // 4. `island-loans-i9` reference Arm C
        benchmark_i9_reference(&blocks, k, &raw_ref);
    } else {
        // Still verify S1A_HOT x4 exact fold!
        let (ns, bytes, sum, loan_cap) = run_parallel_loans(&blocks, 4, Arm::S1AHot, 2, k);
        assert_eq!(bytes, 838_800_784);
        assert_eq!(sum, 2207528678264994632);
        println!(
            "X4_2W\tarm=S1A_HOT\twall_ms={:.2}\tbytes={}\tfold={}\ttotal_loan_KiB={:.1}",
            ns as f64 / 1e6,
            bytes,
            sum,
            loan_cap as f64 / 1024.0
        );
    }
}

fn run_rescue_suite(
    blocks: &[ScannedBlock],
    all_idx: &[usize],
    open_idx: &[usize],
    k: Kernels,
    raw_ref: &[u8],
) {
    let arms = [
        Arm::B0,
        Arm::S1A,
        Arm::S1C4K,
        Arm::S1C8K,
        Arm::S1C16K,
        Arm::S1C8KGather,
    ];
    const N: usize = 6;

    println!(
        "\n=== APPENDIX A RESCUE: FULL PARITY & DISSECTION (1W, Wikidata x1 = 431 blocks) ==="
    );
    let mut x1_fold_ref = 0u64;
    for &arm in &arms {
        let res = run_single_worker(blocks, all_idx, arm, k, Some(raw_ref), true);
        assert_eq!(res.total_bytes, 209_700_196);
        if x1_fold_ref == 0 {
            x1_fold_ref = res.fold_sum;
        } else {
            assert_eq!(res.fold_sum, x1_fold_ref, "fold mismatch on {}", arm.name());
        }
        let s = &res.stages;
        let rs = &s.rel_stats;
        let slices_per_open = rs.delivered_slices as f64 / open_idx.len() as f64;
        println!(
            "RESCUE_DISSECT\tarm={}\tcpu_ms={:.2}\twall_ms={:.2}\tmtf={:.2}\tconstruct={:.2}\twalk={:.2}\tseam_crc={:.2}\tgather={:.2}\tunrle={:.2}\tcrc={:.2}\tfold={:.2}\tloan_KiB={:.1}\tscratch_KiB={:.1}\tslabs_direct={}\tslabs_fb={}\tpref_raw_B={}\tnon_coal={}\tslices={}\tslices_per_open={:.1}",
            arm.name(),
            res.cpu_ns as f64 / 1e6,
            res.wall_ns as f64 / 1e6,
            s.mtf_ns as f64 / 1e6,
            s.open_construct_ns as f64 / 1e6,
            s.open_walk_ns as f64 / 1e6,
            s.seam_combine_ns as f64 / 1e6,
            s.gather_ns as f64 / 1e6,
            s.unrle_ns as f64 / 1e6,
            s.crc_ns as f64 / 1e6,
            res.fold_ns as f64 / 1e6,
            res.peak_loan_cap as f64 / 1024.0,
            res.peak_worker_scratch_cap as f64 / 1024.0,
            rs.slab.slabs_direct_unrle,
            rs.slab.slabs_zero_quartet + rs.slab.slabs_with_quartet,
            rs.prefix_raw_bytes,
            rs.non_coalesced_segs,
            rs.delivered_slices,
            slices_per_open,
        );
    }

    println!("\n=== APPENDIX A RESCUE: PAIRED SHUFFLED FULL-DECODE ROUNDS (1 warm + 7 rounds, no inner timers) ===");
    let mut open_1w_cpu: [Vec<f64>; N] = Default::default();
    let mut all_1w_cpu: [Vec<f64>; N] = Default::default();
    let mut all_1w_wall: [Vec<f64>; N] = Default::default();
    let mut all_2w_wall: [Vec<f64>; N] = Default::default();

    for round in 0..8usize {
        let mut order = [0usize, 1, 2, 3, 4, 5];
        let mut rng = 2026121301u64 + round as u64;
        for i in (1..order.len()).rev() {
            rng = rng
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let j = ((rng >> 32) as usize) % (i + 1);
            order.swap(i, j);
        }
        for &ai in &order {
            let r_open = run_single_worker(blocks, open_idx, arms[ai], k, None, false);
            let r_all = run_single_worker(blocks, all_idx, arms[ai], k, None, false);
            assert_eq!(r_all.total_bytes, 209_700_196);
            assert_eq!(r_all.fold_sum, x1_fold_ref);
            let (w2_ns, w2_bytes, w2_fold, _) = run_parallel_loans(blocks, 1, arms[ai], 2, k);
            assert_eq!(w2_bytes, 209_700_196);
            assert_eq!(w2_fold, x1_fold_ref);
            if round > 0 {
                open_1w_cpu[ai].push(r_open.cpu_ns as f64 / 1e6);
                all_1w_cpu[ai].push(r_all.cpu_ns as f64 / 1e6);
                all_1w_wall[ai].push(r_all.wall_ns as f64 / 1e6);
                all_2w_wall[ai].push(w2_ns as f64 / 1e6);
            }
        }
    }

    for (ai, &arm) in arms.iter().enumerate() {
        let (moc, q1oc, q3oc) = median_and_iqr(&open_1w_cpu[ai]);
        let (mac, q1ac, q3ac) = median_and_iqr(&all_1w_cpu[ai]);
        let (maw, q1aw, q3aw) = median_and_iqr(&all_1w_wall[ai]);
        let (m2w, q12w, q32w) = median_and_iqr(&all_2w_wall[ai]);
        println!(
            "RESCUE_PAIRED\tarm={}\topen_1w_cpu={:.2}[{:.2},{:.2}]\tall_1w_cpu={:.2}[{:.2},{:.2}]\tall_1w_wall={:.2}[{:.2},{:.2}]\tall_2w_wall={:.2}[{:.2},{:.2}]",
            arm.name(), moc, q1oc, q3oc, mac, q1ac, q3ac, maw, q1aw, q3aw, m2w, q12w, q32w
        );
    }
    for ai in 1..N {
        let roc: Vec<f64> = (0..7)
            .map(|r| open_1w_cpu[ai][r] / open_1w_cpu[0][r])
            .collect();
        let rac: Vec<f64> = (0..7)
            .map(|r| all_1w_cpu[ai][r] / all_1w_cpu[0][r])
            .collect();
        let r2w: Vec<f64> = (0..7)
            .map(|r| all_2w_wall[ai][r] / all_2w_wall[0][r])
            .collect();
        let (moc, loc, hoc) = median_and_iqr(&roc);
        let (mac, lac, hac) = median_and_iqr(&rac);
        let (m2w, l2w, h2w) = median_and_iqr(&r2w);
        let wins_open = roc.iter().filter(|&&x| x < 1.0).count();
        let wins_all = rac.iter().filter(|&&x| x < 1.0).count();
        let wins_2w = r2w.iter().filter(|&&x| x < 1.0).count();
        println!(
            "RESCUE_RATIO_VS_B0\tarm={}\topen_1w_cpu={:.4}[{:.4},{:.4}]({}/7)\tall_1w_cpu={:.4}[{:.4},{:.4}]({}/7)\tall_2w_wall={:.4}[{:.4},{:.4}]({}/7)",
            arms[ai].name(), moc, loc, hoc, wins_open, mac, lac, hac, wins_all, m2w, l2w, h2w, wins_2w
        );
    }

    println!("\n=== APPENDIX A RESCUE: ZERO-SYSCALL ISOLATED POST-CONSTRUCTION CPU (233 Open blocks, 1 warm + 7 paired rounds) ===");
    {
        let mut ws_build = WorkerState::new();
        let mut graphs = Vec::with_capacity(open_idx.len());
        for &idx in open_idx {
            graphs.push(ws_build.build_open_graph(&blocks[idx].syms, k).unwrap());
        }
        let mut post_cpu: [Vec<f64>; N] = Default::default();
        let mut eval_only_cpu: [Vec<f64>; N] = Default::default();
        let mut open_fold_ref = 0u64;

        let mut ws = WorkerState::new();
        let mut loan = RelLoan::new();

        for round in 0..8usize {
            let mut order = [0usize, 1, 2, 3, 4, 5];
            let mut rng = 2026121399u64 + round as u64;
            for i in (1..order.len()).rev() {
                rng = rng
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let j = ((rng >> 32) as usize) % (i + 1);
                order.swap(i, j);
            }
            for &ai in &order {
                let arm = arms[ai];
                // 1. Walk + RLE1 + CRC + Fold (full post-construction)
                let c0 = thread_cpu_ns();
                let mut fsum = 0u64;
                for g in &mut graphs {
                    match arm {
                        Arm::B0 => ws.eval_graph_shipped(g, k, &mut loan).unwrap(),
                        Arm::S1A => ws
                            .eval_graph_rel(g, LayoutMode::ChunkList, true, k, &mut loan)
                            .unwrap(),
                        Arm::S1C4K => ws
                            .eval_graph_rel_direct::<4096>(g, false, k, &mut loan)
                            .unwrap(),
                        Arm::S1C8K => ws
                            .eval_graph_rel_direct::<8192>(g, false, k, &mut loan)
                            .unwrap(),
                        Arm::S1C16K => ws
                            .eval_graph_rel_direct::<16384>(g, false, k, &mut loan)
                            .unwrap(),
                        Arm::S1C8KGather => ws
                            .eval_graph_rel_direct::<8192>(g, true, k, &mut loan)
                            .unwrap(),
                        _ => unreachable!(),
                    }
                    assert_eq!(loan.crc, g.crc);
                    fsum = loan.fold_into(fsum);
                }
                let c1 = thread_cpu_ns();
                if open_fold_ref == 0 {
                    open_fold_ref = fsum;
                } else {
                    assert_eq!(
                        fsum,
                        open_fold_ref,
                        "post-construct fold mismatch on {}",
                        arm.name()
                    );
                }

                // 2. Walk + RLE1 + CRC ONLY (without fold, to isolate exact reader fold delta!)
                let e0 = thread_cpu_ns();
                for g in &mut graphs {
                    match arm {
                        Arm::B0 => ws.eval_graph_shipped(g, k, &mut loan).unwrap(),
                        Arm::S1A => ws
                            .eval_graph_rel(g, LayoutMode::ChunkList, true, k, &mut loan)
                            .unwrap(),
                        Arm::S1C4K => ws
                            .eval_graph_rel_direct::<4096>(g, false, k, &mut loan)
                            .unwrap(),
                        Arm::S1C8K => ws
                            .eval_graph_rel_direct::<8192>(g, false, k, &mut loan)
                            .unwrap(),
                        Arm::S1C16K => ws
                            .eval_graph_rel_direct::<16384>(g, false, k, &mut loan)
                            .unwrap(),
                        Arm::S1C8KGather => ws
                            .eval_graph_rel_direct::<8192>(g, true, k, &mut loan)
                            .unwrap(),
                        _ => unreachable!(),
                    }
                    assert_eq!(loan.crc, g.crc);
                }
                let e1 = thread_cpu_ns();

                if round > 0 {
                    post_cpu[ai].push(c1.saturating_sub(c0) as f64 / 1e6);
                    eval_only_cpu[ai].push(e1.saturating_sub(e0) as f64 / 1e6);
                }
            }
        }

        for (ai, &arm) in arms.iter().enumerate() {
            let (mp, q1p, q3p) = median_and_iqr(&post_cpu[ai]);
            let (me, q1e, q3e) = median_and_iqr(&eval_only_cpu[ai]);
            let rp: Vec<f64> = (0..7).map(|r| post_cpu[ai][r] / post_cpu[0][r]).collect();
            let (mr, lr, hr) = median_and_iqr(&rp);
            let wins = rp.iter().filter(|&&x| x < 1.0).count();
            println!(
                "RESCUE_POST_CPU\tarm={}\tpost_with_fold_ms={:.2}[{:.2},{:.2}]\teval_no_fold_ms={:.2}[{:.2},{:.2}]\tfold_diff_ms={:.2}\tratio_vs_B0={:.4}[{:.4},{:.4}]({}/7)",
                arm.name(), mp, q1p, q3p, me, q1e, q3e, mp - me, mr, lr, hr, wins
            );
        }
    }

    println!("\n=== APPENDIX A RESCUE: WIKIDATA x4 EXACT FOLD & 2W ORDERED LOAN CHECK (838,800,784 B) ===");
    for &arm in &arms {
        let (ns, bytes, sum, loan_cap) = run_parallel_loans(blocks, 4, arm, 2, k);
        assert_eq!(bytes, 838_800_784);
        assert_eq!(
            sum,
            2207528678264994632,
            "x4 fold mismatch on {}",
            arm.name()
        );
        println!(
            "RESCUE_X4_2W\tarm={}\twall_ms={:.2}\tbytes={}\tfold={}\ttotal_loan_KiB={:.1}",
            arm.name(),
            ns as f64 / 1e6,
            bytes,
            sum,
            loan_cap as f64 / 1024.0
        );
    }
}
