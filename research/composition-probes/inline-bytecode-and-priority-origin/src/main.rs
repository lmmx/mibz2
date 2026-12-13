#![forbid(unsafe_code)]
mod crc_gf2;
mod inline_bc;
mod island_ref;
mod priority_origin;

use inline_bc::{Fused32Program, InlineProgram, Pair32Program, RunExchangeScratch};
use island_ref::{compute_rotation_residency, fold_u64, IslandTape, Lap};
use mibz2::{
    bits::Bits,
    block::{read_item, Item, Symbols},
    bwt::{InverseBwt, OpenCells},
    runs::Runs,
    Kernels,
};
use priority_origin::{run_priority_origin_pipeline, run_serial_full_baseline};
use std::{
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};

struct RawBlock {
    syms: Symbols,
    end: Option<u32>,
}

fn scan_all_blocks(data: &[u8]) -> Vec<RawBlock> {
    let mut blocks = Vec::new();
    let mut pos = 0usize;
    while pos < data.len() {
        assert_eq!(&data[pos..pos + 3], b"BZh");
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(data, 8 * (pos as u64 + 4));
        loop {
            match read_item(&mut br, level, Vec::new()).unwrap() {
                Item::Block(b) => blocks.push(RawBlock { syms: b, end: None }),
                Item::End(crc) => {
                    if let Some(last) = blocks.last_mut() {
                        last.end = Some(crc);
                    }
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    blocks
}

#[derive(Default)]
struct LoanBuf {
    out: Vec<u8>,
    ends: Vec<usize>,
}

fn eval_island_stream(
    items: &[IslandTape],
    group: bool,
    workers: usize,
    reference: Option<&[u8]>,
    k: Kernels,
) -> (usize, u64, Duration) {
    let mut groups: Vec<&[IslandTape]> = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let mut j = i + 1;
        let mut enc = items[i].n;
        while group && enc < 450_000 && j < items.len() {
            enc += items[j].n;
            j += 1;
        }
        groups.push(&items[i..j]);
        i = j;
    }

    let start = Instant::now();
    let (mut total, mut sum, mut combined) = (0usize, 0u64, 0u32);
    let mut consume = |batch: &[IslandTape], b: &LoanBuf| {
        let mut from = 0;
        for (e, &end) in batch.iter().zip(&b.ends) {
            let bytes = &b.out[from..end];
            from = end;
            combined = combined.rotate_left(1) ^ e.crc;
            if let Some(ec) = e.end {
                assert_eq!(combined, ec);
                combined = 0;
            }
            if let Some(raw) = reference {
                let p = total % raw.len();
                assert_eq!(bytes, &raw[p..p + bytes.len()]);
            }
            total += bytes.len();
            sum = fold_u64(sum, std::hint::black_box(bytes));
        }
    };

    if workers <= 1 {
        let mut loan = LoanBuf::default();
        for &batch in &groups {
            loan.ends.clear();
            loan.out.clear();
            for e in batch {
                let from = loan.out.len();
                e.direct_into(&mut loan.out, from);
                assert_eq!(mibz2::crc::crc32(&loan.out[from..], k), e.crc);
                loan.ends.push(loan.out.len());
            }
            consume(batch, &loan);
        }
    } else {
        std::thread::scope(|s| {
            let mut channels = Vec::new();
            let mut handles = Vec::new();
            for id in 0..workers {
                let (give, take) = sync_channel::<LoanBuf>(2);
                let (send, recv) = sync_channel::<LoanBuf>(2);
                give.send(LoanBuf::default()).unwrap();
                give.send(LoanBuf::default()).unwrap();
                channels.push((give, recv));
                let work = groups.iter().skip(id).step_by(workers);
                handles.push(s.spawn(move || {
                    for &batch in work {
                        let mut loan = take.recv().unwrap();
                        loan.ends.clear();
                        loan.out.clear();
                        for e in batch {
                            let from = loan.out.len();
                            e.direct_into(&mut loan.out, from);
                            assert_eq!(mibz2::crc::crc32(&loan.out[from..], k), e.crc);
                            loan.ends.push(loan.out.len());
                        }
                        send.send(loan).unwrap();
                    }
                    let _ = take.recv();
                    let _ = take.recv();
                }));
            }
            for (gi, &batch) in groups.iter().enumerate() {
                let (give, recv) = &channels[gi % workers];
                let loan = recv.recv().unwrap();
                consume(batch, &loan);
                let _ = give.send(loan);
            }
            drop(channels);
            for h in handles {
                h.join().unwrap();
            }
        });
    }
    assert_eq!(combined, 0);
    (total, sum, start.elapsed())
}

fn eval_inline_stream(
    items: &[InlineProgram],
    group: bool,
    workers: usize,
    reference: Option<&[u8]>,
    k: Kernels,
) -> (usize, u64, Duration) {
    let mut groups: Vec<&[InlineProgram]> = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let mut j = i + 1;
        let mut enc = items[i].n;
        while group && enc < 450_000 && j < items.len() {
            enc += items[j].n;
            j += 1;
        }
        groups.push(&items[i..j]);
        i = j;
    }

    let start = Instant::now();
    let (mut total, mut sum, mut combined) = (0usize, 0u64, 0u32);
    let mut consume = |batch: &[InlineProgram], b: &LoanBuf| {
        let mut from = 0;
        for (e, &end) in batch.iter().zip(&b.ends) {
            let bytes = &b.out[from..end];
            from = end;
            combined = combined.rotate_left(1) ^ e.crc;
            if let Some(ec) = e.end {
                assert_eq!(combined, ec);
                combined = 0;
            }
            if let Some(raw) = reference {
                let p = total % raw.len();
                assert_eq!(bytes, &raw[p..p + bytes.len()]);
            }
            total += bytes.len();
            sum = fold_u64(sum, std::hint::black_box(bytes));
        }
    };

    if workers <= 1 {
        let mut loan = LoanBuf::default();
        for &batch in &groups {
            loan.ends.clear();
            loan.out.clear();
            for e in batch {
                let from = loan.out.len();
                e.eval_into(&mut loan.out, from);
                assert_eq!(mibz2::crc::crc32(&loan.out[from..], k), e.crc);
                loan.ends.push(loan.out.len());
            }
            consume(batch, &loan);
        }
    } else {
        std::thread::scope(|s| {
            let mut channels = Vec::new();
            let mut handles = Vec::new();
            for id in 0..workers {
                let (give, take) = sync_channel::<LoanBuf>(2);
                let (send, recv) = sync_channel::<LoanBuf>(2);
                give.send(LoanBuf::default()).unwrap();
                give.send(LoanBuf::default()).unwrap();
                channels.push((give, recv));
                let work = groups.iter().skip(id).step_by(workers);
                handles.push(s.spawn(move || {
                    for &batch in work {
                        let mut loan = take.recv().unwrap();
                        loan.ends.clear();
                        loan.out.clear();
                        for e in batch {
                            let from = loan.out.len();
                            e.eval_into(&mut loan.out, from);
                            assert_eq!(mibz2::crc::crc32(&loan.out[from..], k), e.crc);
                            loan.ends.push(loan.out.len());
                        }
                        send.send(loan).unwrap();
                    }
                    let _ = take.recv();
                    let _ = take.recv();
                }));
            }
            for (gi, &batch) in groups.iter().enumerate() {
                let (give, recv) = &channels[gi % workers];
                let loan = recv.recv().unwrap();
                consume(batch, &loan);
                let _ = give.send(loan);
            }
            drop(channels);
            for h in handles {
                h.join().unwrap();
            }
        });
    }
    assert_eq!(combined, 0);
    (total, sum, start.elapsed())
}

fn eval_pair32_stream(
    items: &[Pair32Program],
    group: bool,
    workers: usize,
    reference: Option<&[u8]>,
    k: Kernels,
) -> (usize, u64, Duration) {
    let mut groups: Vec<&[Pair32Program]> = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let mut j = i + 1;
        let mut enc = items[i].n;
        while group && enc < 450_000 && j < items.len() {
            enc += items[j].n;
            j += 1;
        }
        groups.push(&items[i..j]);
        i = j;
    }

    let start = Instant::now();
    let (mut total, mut sum, mut combined) = (0usize, 0u64, 0u32);
    let mut consume = |batch: &[Pair32Program], b: &LoanBuf| {
        let mut from = 0;
        for (e, &end) in batch.iter().zip(&b.ends) {
            let bytes = &b.out[from..end];
            from = end;
            combined = combined.rotate_left(1) ^ e.crc;
            if let Some(ec) = e.end {
                assert_eq!(combined, ec);
                combined = 0;
            }
            if let Some(raw) = reference {
                let p = total % raw.len();
                assert_eq!(bytes, &raw[p..p + bytes.len()]);
            }
            total += bytes.len();
            sum = fold_u64(sum, std::hint::black_box(bytes));
        }
    };

    if workers <= 1 {
        let mut loan = LoanBuf::default();
        for &batch in &groups {
            loan.ends.clear();
            loan.out.clear();
            for e in batch {
                let from = loan.out.len();
                e.eval_into(&mut loan.out, from);
                assert_eq!(mibz2::crc::crc32(&loan.out[from..], k), e.crc);
                loan.ends.push(loan.out.len());
            }
            consume(batch, &loan);
        }
    } else {
        std::thread::scope(|s| {
            let mut channels = Vec::new();
            let mut handles = Vec::new();
            for id in 0..workers {
                let (give, take) = sync_channel::<LoanBuf>(2);
                let (send, recv) = sync_channel::<LoanBuf>(2);
                give.send(LoanBuf::default()).unwrap();
                give.send(LoanBuf::default()).unwrap();
                channels.push((give, recv));
                let work = groups.iter().skip(id).step_by(workers);
                handles.push(s.spawn(move || {
                    for &batch in work {
                        let mut loan = take.recv().unwrap();
                        loan.ends.clear();
                        loan.out.clear();
                        for e in batch {
                            let from = loan.out.len();
                            e.eval_into(&mut loan.out, from);
                            assert_eq!(mibz2::crc::crc32(&loan.out[from..], k), e.crc);
                            loan.ends.push(loan.out.len());
                        }
                        send.send(loan).unwrap();
                    }
                    let _ = take.recv();
                    let _ = take.recv();
                }));
            }
            for (gi, &batch) in groups.iter().enumerate() {
                let (give, recv) = &channels[gi % workers];
                let loan = recv.recv().unwrap();
                consume(batch, &loan);
                let _ = give.send(loan);
            }
            drop(channels);
            for h in handles {
                h.join().unwrap();
            }
        });
    }
    assert_eq!(combined, 0);
    (total, sum, start.elapsed())
}

fn eval_fused32_stream(
    items: &[Fused32Program],
    group: bool,
    workers: usize,
    reference: Option<&[u8]>,
    k: Kernels,
) -> (usize, u64, Duration) {
    let mut groups: Vec<&[Fused32Program]> = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let mut j = i + 1;
        let mut enc = items[i].n;
        while group && enc < 450_000 && j < items.len() {
            enc += items[j].n;
            j += 1;
        }
        groups.push(&items[i..j]);
        i = j;
    }
    let start = Instant::now();
    let (mut total, mut sum, mut combined) = (0usize, 0u64, 0u32);
    let mut consume = |batch: &[Fused32Program], b: &LoanBuf| {
        let mut from = 0;
        for (e, &end) in batch.iter().zip(&b.ends) {
            let bytes = &b.out[from..end];
            from = end;
            combined = combined.rotate_left(1) ^ e.crc;
            if let Some(ec) = e.end {
                assert_eq!(combined, ec);
                combined = 0;
            }
            if let Some(raw) = reference {
                let p = total % raw.len();
                assert_eq!(bytes, &raw[p..p + bytes.len()]);
            }
            total += bytes.len();
            sum = fold_u64(sum, std::hint::black_box(bytes));
        }
    };
    if workers <= 1 {
        let mut loan = LoanBuf::default();
        for &batch in &groups {
            loan.ends.clear();
            loan.out.clear();
            for e in batch {
                let from = loan.out.len();
                e.eval_into(&mut loan.out, from);
                assert_eq!(mibz2::crc::crc32(&loan.out[from..], k), e.crc);
                loan.ends.push(loan.out.len());
            }
            consume(batch, &loan);
        }
    } else {
        std::thread::scope(|s| {
            let mut channels = Vec::new();
            let mut handles = Vec::new();
            for id in 0..workers {
                let (give, take) = sync_channel::<LoanBuf>(2);
                let (send, recv) = sync_channel::<LoanBuf>(2);
                give.send(LoanBuf::default()).unwrap();
                give.send(LoanBuf::default()).unwrap();
                channels.push((give, recv));
                let work = groups.iter().skip(id).step_by(workers);
                handles.push(s.spawn(move || {
                    for &batch in work {
                        let mut loan = take.recv().unwrap();
                        loan.ends.clear();
                        loan.out.clear();
                        for e in batch {
                            let from = loan.out.len();
                            e.eval_into(&mut loan.out, from);
                            assert_eq!(mibz2::crc::crc32(&loan.out[from..], k), e.crc);
                            loan.ends.push(loan.out.len());
                        }
                        send.send(loan).unwrap();
                    }
                    let _ = take.recv();
                    let _ = take.recv();
                }));
            }
            for (gi, &batch) in groups.iter().enumerate() {
                let (give, recv) = &channels[gi % workers];
                let loan = recv.recv().unwrap();
                consume(batch, &loan);
                let _ = give.send(loan);
            }
            drop(channels);
            for h in handles {
                h.join().unwrap();
            }
        });
    }
    assert_eq!(combined, 0);
    (total, sum, start.elapsed())
}

fn median_ms(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.total_cmp(b));
    let n = vals.len();
    if n % 2 == 1 {
        vals[n / 2]
    } else {
        0.5 * (vals[n / 2 - 1] + vals[n / 2])
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let corpus_path = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("corpora/wikidata.bz2");
    let data = std::fs::read(corpus_path).expect("failed to read corpus");
    let k = Kernels::detect();

    // Independent ground-truth decode via shipped mibz2::decode.
    let reference = mibz2::decode(&data).expect("reference decode failed");
    assert_eq!(reference.len(), 209_700_196);
    println!(
        "CORPUS: {corpus_path} ({} B compressed -> {} B expanded)",
        data.len(),
        reference.len()
    );

    let blocks = scan_all_blocks(&data);
    assert_eq!(blocks.len(), 431);

    // ========================================================================
    // PART A1: Build IS_ref, IB_std, IB_pair32, IB_fused32, IB_run (x1) & Residency Audit
    // ========================================================================
    println!("\n=== PART A1: PROGRAMME FOOTPRINT & #3101 20 MiB L3 ROTATION RESIDENCY ===");
    let mut is_x1 = Vec::with_capacity(blocks.len());
    let mut ib_std_x1 = Vec::with_capacity(blocks.len());
    let mut ib_pair_x1 = Vec::with_capacity(blocks.len());
    let mut ib_fused_x1 = Vec::with_capacity(blocks.len());
    let mut ib_run_x1 = Vec::with_capacity(blocks.len());

    let (mut is_lit_b, mut is_exc_dict_b, mut is_exc_out_b) = (0usize, 0usize, 0usize);
    let mut runs = Runs::default();
    let mut rx_scratch = RunExchangeScratch::default();

    for rb in &blocks {
        let lap = Lap::from_symbols(&rb.syms, k);
        let (mut tape, lb, edb, eob) = IslandTape::from_lap(&lap, 8, 8, rb.syms.crc);
        tape.end = rb.end;
        is_lit_b += lb;
        is_exc_dict_b += edb;
        is_exc_out_b += eob;
        is_x1.push(tape);

        let mut ib = InlineProgram::from_lap(&lap, 8, 8, rb.syms.crc);
        ib.end = rb.end;
        ib_std_x1.push(ib);

        let mut ibp = Pair32Program::from_lap(&lap, 8, 8, rb.syms.crc);
        ibp.end = rb.end;
        ib_pair_x1.push(ibp);

        let mut ibf = Fused32Program::from_lap(&lap, 8, 8, rb.syms.crc);
        ibf.end = rb.end;
        ib_fused_x1.push(ibf);

        let n = mibz2::runs::front(&rb.syms, &mut runs, k).unwrap();
        rx_scratch
            .build_from_runs(runs.records(), n, rb.syms.orig_ptr, 8, 8, rb.syms.crc)
            .unwrap();
        let mut ibr = rx_scratch.prog.clone();
        ibr.end = rb.end;
        ib_run_x1.push(ibr);
    }

    // Build x4 copies exactly matching island-loans-i9 (1,724 blocks, 838,800,784 B).
    let mut is_x4 = Vec::with_capacity(blocks.len() * 4);
    let mut ib_std_x4 = Vec::with_capacity(blocks.len() * 4);
    let mut ib_pair_x4 = Vec::with_capacity(blocks.len() * 4);
    let mut ib_fused_x4 = Vec::with_capacity(blocks.len() * 4);
    let mut ib_run_x4 = Vec::with_capacity(blocks.len() * 4);
    for _ in 0..4 {
        is_x4.extend(is_x1.iter().cloned());
        ib_std_x4.extend(ib_std_x1.iter().cloned());
        ib_pair_x4.extend(ib_pair_x1.iter().cloned());
        ib_fused_x4.extend(ib_fused_x1.iter().cloned());
        ib_run_x4.extend(ib_run_x1.iter().cloned());
    }

    // Rule 0 exactness check on x4 for ALL FIVE programmes!
    let (n_is, f_is, _) = eval_island_stream(&is_x4, false, 1, Some(&reference), k);
    let (n_ibs, f_ibs, _) = eval_inline_stream(&ib_std_x4, false, 1, Some(&reference), k);
    let (n_ibp, f_ibp, _) = eval_pair32_stream(&ib_pair_x4, false, 1, Some(&reference), k);
    let (n_ibf, f_ibf, _) = eval_fused32_stream(&ib_fused_x4, false, 1, Some(&reference), k);
    let (n_ibr, f_ibr, _) = eval_inline_stream(&ib_run_x4, false, 1, Some(&reference), k);
    assert_eq!((n_is, f_is), (838_800_784, 2_207_528_678_264_994_632));
    assert_eq!((n_ibs, f_ibs), (838_800_784, 2_207_528_678_264_994_632));
    assert_eq!((n_ibp, f_ibp), (838_800_784, 2_207_528_678_264_994_632));
    assert_eq!((n_ibf, f_ibf), (838_800_784, 2_207_528_678_264_994_632));
    assert_eq!((n_ibr, f_ibr), (838_800_784, 2_207_528_678_264_994_632));
    let (n_x1, want_fold_x1, _) = eval_island_stream(&is_x1, false, 1, Some(&reference), k);
    assert_eq!(n_x1, 209_700_196);
    assert_eq!(want_fold_x1.wrapping_mul(4), 2_207_528_678_264_994_632);
    println!("PARITY PASS (x4): IS_ref, IB_std, IB_pair32, IB_fused32, IB_run all exact 838,800,784 B, fold=2207528678264994632 (x1 per-block fold={want_fold_x1})");

    let is_pool_x4: usize = is_x4.iter().map(|e| e.pool.len()).sum();
    let is_ops_x4: usize = is_x4.iter().map(|e| 4 * e.ops.len()).sum();
    let is_stops_x4: usize = is_x4.iter().map(|e| 8 * e.stops.len()).sum();
    let is_hdr_x4 = is_x4.len() * 96;
    let is_tot_x4 = is_pool_x4 + is_ops_x4 + is_stops_x4 + is_hdr_x4;

    let ibs_dict_x4: usize = ib_std_x4.iter().map(|e| e.dict_pool.len()).sum();
    let ibs_meta_x4: usize = ib_std_x4.iter().map(|e| 8 * e.dict_meta.len()).sum();
    let ibs_stream_x4: usize = ib_std_x4.iter().map(|e| e.stream.len()).sum();
    let ibs_hdr_x4 = ib_std_x4.len() * 96;
    let ibs_tot_x4 = ibs_dict_x4 + ibs_meta_x4 + ibs_stream_x4 + ibs_hdr_x4;

    let ibp_dict_x4: usize = ib_pair_x4.iter().map(|e| e.dict_pool.len()).sum();
    let ibp_lit_x4: usize = ib_pair_x4.iter().map(|e| e.lit_stream.len()).sum();
    let ibp_ops_x4: usize = ib_pair_x4.iter().map(|e| 4 * e.ops.len()).sum();
    let ibp_stops_x4: usize = ib_pair_x4.iter().map(|e| 8 * e.stops.len()).sum();
    let ibp_hdr_x4 = ib_pair_x4.len() * 96;
    let ibp_tot_x4 = ibp_dict_x4 + ibp_lit_x4 + ibp_ops_x4 + ibp_stops_x4 + ibp_hdr_x4;

    let ibf_dict_x4: usize = ib_fused_x4.iter().map(|e| e.dict_pool.len()).sum();
    let ibf_lit_x4: usize = ib_fused_x4.iter().map(|e| e.lit_stream.len()).sum();
    let ibf_ops_x4: usize = ib_fused_x4.iter().map(|e| 4 * e.ops.len()).sum();
    let ibf_stops_x4: usize = ib_fused_x4.iter().map(|e| 8 * e.stops.len()).sum();
    let ibf_hdr_x4 = ib_fused_x4.len() * 96;
    let ibf_tot_x4 = ibf_dict_x4 + ibf_lit_x4 + ibf_ops_x4 + ibf_stops_x4 + ibf_hdr_x4;

    let ibr_dict_x4: usize = ib_run_x4.iter().map(|e| e.dict_pool.len()).sum();
    let ibr_meta_x4: usize = ib_run_x4.iter().map(|e| 8 * e.dict_meta.len()).sum();
    let ibr_stream_x4: usize = ib_run_x4.iter().map(|e| e.stream.len()).sum();
    let ibr_hdr_x4 = ib_run_x4.len() * 96;
    let ibr_tot_x4 = ibr_dict_x4 + ibr_meta_x4 + ibr_stream_x4 + ibr_hdr_x4;

    println!(
        "x1 breakdown: literal_islands={} B, distinct_excursions={} B, excursion_output={} B",
        is_lit_b, is_exc_dict_b, is_exc_out_b
    );
    println!(
        "IS_ref x4: pool={} B, ops={} B ({} ops), stops={} B, hdr={} B -> TOTAL={} B ({:.2} MB)",
        is_pool_x4,
        is_ops_x4,
        is_ops_x4 / 4,
        is_stops_x4,
        is_hdr_x4,
        is_tot_x4,
        is_tot_x4 as f64 / 1e6
    );
    println!(
        "IB_std x4: dict_pool={} B, dict_meta={} B, stream={} B, hdr={} B -> TOTAL={} B ({:.2} MB, {:.2}% vs IS_ref)",
        ibs_dict_x4,
        ibs_meta_x4,
        ibs_stream_x4,
        ibs_hdr_x4,
        ibs_tot_x4,
        ibs_tot_x4 as f64 / 1e6,
        100.0 * (ibs_tot_x4 as f64 / is_tot_x4 as f64 - 1.0)
    );
    println!(
        "IB_pair32 x4: dict_pool={} B, lit_stream={} B, ops={} B ({} ops), stops={} B, hdr={} B -> TOTAL={} B ({:.2} MB, {:.2}% vs IS_ref)",
        ibp_dict_x4,
        ibp_lit_x4,
        ibp_ops_x4,
        ibp_ops_x4 / 4,
        ibp_stops_x4,
        ibp_hdr_x4,
        ibp_tot_x4,
        ibp_tot_x4 as f64 / 1e6,
        100.0 * (ibp_tot_x4 as f64 / is_tot_x4 as f64 - 1.0)
    );
    println!(
        "IB_fused32 x4: dict_pool={} B, lit_stream={} B, ops={} B ({} ops), stops={} B, hdr={} B -> TOTAL={} B ({:.2} MB, {:.2}% vs IS_ref)",
        ibf_dict_x4,
        ibf_lit_x4,
        ibf_ops_x4,
        ibf_ops_x4 / 4,
        ibf_stops_x4,
        ibf_hdr_x4,
        ibf_tot_x4,
        ibf_tot_x4 as f64 / 1e6,
        100.0 * (ibf_tot_x4 as f64 / is_tot_x4 as f64 - 1.0)
    );
    println!(
        "IB_run x4: dict_pool={} B, dict_meta={} B, stream={} B, hdr={} B -> TOTAL={} B ({:.2} MB, {:.2}% vs IS_ref)",
        ibr_dict_x4,
        ibr_meta_x4,
        ibr_stream_x4,
        ibr_hdr_x4,
        ibr_tot_x4,
        ibr_tot_x4 as f64 / 1e6,
        100.0 * (ibr_tot_x4 as f64 / is_tot_x4 as f64 - 1.0)
    );

    // #3101 Rotation-window residency check across P (9W grouped), C (9W single), F (5W grouped), S (7W grouped)
    let enc_x4: Vec<usize> = is_x4.iter().map(|e| e.n).collect();
    let out_x4: Vec<usize> = is_x4.iter().map(|e| e.out_len).collect();
    let is_prog_x4: Vec<usize> = is_x4.iter().map(|e| e.logical_prog_bytes()).collect();
    let ibs_prog_x4: Vec<usize> = ib_std_x4.iter().map(|e| e.logical_prog_bytes()).collect();
    let ibp_prog_x4: Vec<usize> = ib_pair_x4.iter().map(|e| e.logical_prog_bytes()).collect();
    let ibf_prog_x4: Vec<usize> = ib_fused_x4.iter().map(|e| e.logical_prog_bytes()).collect();
    let ibr_prog_x4: Vec<usize> = ib_run_x4.iter().map(|e| e.logical_prog_bytes()).collect();

    println!("\n#3101 Rotation Residency Audit (x4, 20 MiB = 20,971,520 B):");
    println!("| Prog | Cell | W | Groups | Windows | Median B | Max B | >20 MiB | >19 MiB | >18 MiB |");
    for (pname, pvec) in [
        ("IS_ref", &is_prog_x4),
        ("IB_std", &ibs_prog_x4),
        ("IB_pair32", &ibp_prog_x4),
        ("IB_fused32", &ibf_prog_x4),
        ("IB_run", &ibr_prog_x4),
    ] {
        for (cname, grp, w) in [("P", true, 9), ("C", false, 9), ("F", true, 5), ("S", true, 7)] {
            let r = compute_rotation_residency(&enc_x4, &out_x4, pvec, grp, w);
            println!(
                "| {pname} | {cname} | {w} | {} | {} | {} | {} | {}/{} | {}/{} | {}/{} |",
                r.groups,
                r.windows,
                r.median_bytes,
                r.max_bytes,
                r.over_20mib,
                r.windows,
                r.over_19mib,
                r.windows,
                r.over_18mib,
                r.windows,
            );
        }
    }

    // ========================================================================
    // PART A2: Supplied Evaluator Benchmark (5 paired shuffled rounds, x4, 1T & 2W)
    // ========================================================================
    println!("\n=== PART A2: SUPPLIED EVALUATOR BENCHMARK (5 rounds, x4 = 838.8 MB/call) ===");
    let _ = eval_island_stream(&is_x4, false, 1, None, k);
    let _ = eval_inline_stream(&ib_std_x4, false, 1, None, k);
    let _ = eval_pair32_stream(&ib_pair_x4, false, 1, None, k);
    let _ = eval_fused32_stream(&ib_fused_x4, false, 1, None, k);
    let _ = eval_inline_stream(&ib_run_x4, false, 1, None, k);

    let rounds = 5usize;
    for &(label, grp, w) in &[("1T_single", false, 1), ("2W_grouped", true, 2)] {
        let mut t = [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        for r in 0..rounds {
            let mut res = [0.0f64; 5];
            for k_off in 0..5 {
                let arm = (r + k_off) % 5;
                let d = match arm {
                    0 => eval_island_stream(&is_x4, grp, w, None, k).2,
                    1 => eval_inline_stream(&ib_std_x4, grp, w, None, k).2,
                    2 => eval_pair32_stream(&ib_pair_x4, grp, w, None, k).2,
                    3 => eval_fused32_stream(&ib_fused_x4, grp, w, None, k).2,
                    _ => eval_inline_stream(&ib_run_x4, grp, w, None, k).2,
                };
                res[arm] = d.as_secs_f64() * 1000.0;
            }
            for i in 0..5 {
                t[i].push(res[i]);
            }
        }
        let m0 = median_ms(&mut t[0].clone());
        let ratio = |idx: usize| {
            let mut rv: Vec<f64> = t[idx].iter().zip(&t[0]).map(|(a, b)| a / b).collect();
            (median_ms(&mut t[idx].clone()), median_ms(&mut rv))
        };
        let (m1, r1) = ratio(1);
        let (m2, r2) = ratio(2);
        let (m3, r3) = ratio(3);
        let (m4, r4) = ratio(4);
        println!(
            "{label}: IS_ref={m0:.2} ms | IB_std={m1:.2} ms ({r1:.4}x) | IB_pair32={m2:.2} ms ({r2:.4}x) | IB_fused32={m3:.2} ms ({r3:.4}x) | IB_run={m4:.2} ms ({r4:.4}x)"
        );
    }

    // Free x4 programmes before Part A3 & Part B to keep memory clean.
    drop(is_x4);
    drop(ib_std_x4);
    drop(ib_pair_x4);
    drop(ib_fused_x4);
    drop(ib_run_x4);

    // ========================================================================
    // PART A3: Complete Paid Acquisition-to-Delivery Cost Ledger (x1 = 431 blocks, 5 rounds)
    // ========================================================================
    println!("\n=== PART A3: COMPLETE PAID ACQUISITION-TO-DELIVERY LEDGER (x1, 431 blocks, 5 rounds) ===");
    let a3_rounds = 5usize;
    let mut ship_tot = Vec::new();
    let mut ship_stages = [0.0f64; 4]; // runs, bwt, unrle, crc+fold

    let mut isref_tot = Vec::new();
    let mut isref_stages = [0.0f64; 3]; // mtf+lf+lap, tape+stops, eval+crc+fold

    let mut ib_local_tot = Vec::new();
    let mut ib_local_stages = [0.0f64; 3]; // runs, run_exch_build, eval+crc+fold

    let mut ib_global_tot = Vec::new();
    let mut ib_global_stages = [0.0f64; 3]; // runs, run_exch_build, eval+crc+fold

    for round in 0..a3_rounds {
        // 1) Shipped mibz2 (runs::front -> OpenCells -> AVX2 unrle -> crc32 -> fold)
        {
            let mut runs = Runs::default();
            let mut inv = OpenCells::default();
            let mut raw = Vec::new();
            let mut out = Vec::new();
            let (mut d_runs, mut d_bwt, mut d_rle, mut d_crc) =
                (Duration::ZERO, Duration::ZERO, Duration::ZERO, Duration::ZERO);
            let mut fold = 0u64;
            let t_all = Instant::now();
            for rb in &blocks {
                let t0 = Instant::now();
                let n = mibz2::runs::front(&rb.syms, &mut runs, k).unwrap();
                d_runs += t0.elapsed();

                let t1 = Instant::now();
                raw.clear();
                assert!(inv.invert_runs(&runs, n, rb.syms.orig_ptr, &mut raw, k));
                d_bwt += t1.elapsed();

                let t2 = Instant::now();
                out.clear();
                mibz2::rle::unrle(&raw, &mut out, k).unwrap();
                d_rle += t2.elapsed();

                let t3 = Instant::now();
                assert_eq!(mibz2::crc::crc32(&out, k), rb.syms.crc);
                fold = fold_u64(fold, std::hint::black_box(&out));
                d_crc += t3.elapsed();
            }
            assert_eq!(fold, want_fold_x1);
            ship_tot.push(t_all.elapsed().as_secs_f64() * 1000.0);
            if round == a3_rounds - 1 {
                ship_stages = [
                    d_runs.as_secs_f64() * 1000.0,
                    d_bwt.as_secs_f64() * 1000.0,
                    d_rle.as_secs_f64() * 1000.0,
                    d_crc.as_secs_f64() * 1000.0,
                ];
            }
        }

        // 2) IB_run block-local streaming (reusable per-worker scratch, ZERO global programme)
        {
            let mut runs = Runs::default();
            let mut rx = RunExchangeScratch::default();
            let mut out = Vec::new();
            let (mut d_runs, mut d_build, mut d_eval) =
                (Duration::ZERO, Duration::ZERO, Duration::ZERO);
            let mut fold = 0u64;
            let t_all = Instant::now();
            for rb in &blocks {
                let t0 = Instant::now();
                let n = mibz2::runs::front(&rb.syms, &mut runs, k).unwrap();
                d_runs += t0.elapsed();

                let t1 = Instant::now();
                rx.build_from_runs(runs.records(), n, rb.syms.orig_ptr, 8, 8, rb.syms.crc)
                    .unwrap();
                d_build += t1.elapsed();

                let t2 = Instant::now();
                out.clear();
                rx.prog.eval_into(&mut out, 0);
                assert_eq!(mibz2::crc::crc32(&out, k), rb.syms.crc);
                fold = fold_u64(fold, std::hint::black_box(&out));
                d_eval += t2.elapsed();
            }
            assert_eq!(fold, want_fold_x1);
            ib_local_tot.push(t_all.elapsed().as_secs_f64() * 1000.0);
            if round == a3_rounds - 1 {
                ib_local_stages = [
                    d_runs.as_secs_f64() * 1000.0,
                    d_build.as_secs_f64() * 1000.0,
                    d_eval.as_secs_f64() * 1000.0,
                ];
            }
        }

        // 3) IB_run global (materialises full x1 Vec<InlineProgram> then evaluates)
        {
            let mut runs = Runs::default();
            let mut rx = RunExchangeScratch::default();
            let mut progs = Vec::with_capacity(blocks.len());
            let (mut d_runs, mut d_build, mut d_eval) =
                (Duration::ZERO, Duration::ZERO, Duration::ZERO);
            let t_all = Instant::now();
            for rb in &blocks {
                let t0 = Instant::now();
                let n = mibz2::runs::front(&rb.syms, &mut runs, k).unwrap();
                d_runs += t0.elapsed();

                let t1 = Instant::now();
                rx.build_from_runs(runs.records(), n, rb.syms.orig_ptr, 8, 8, rb.syms.crc)
                    .unwrap();
                let mut p = rx.prog.clone();
                p.end = rb.end;
                progs.push(p);
                d_build += t1.elapsed();
            }
            let t2 = Instant::now();
            let mut out = Vec::new();
            let mut fold = 0u64;
            for p in &progs {
                out.clear();
                p.eval_into(&mut out, 0);
                assert_eq!(mibz2::crc::crc32(&out, k), p.crc);
                fold = fold_u64(fold, std::hint::black_box(&out));
            }
            d_eval += t2.elapsed();
            assert_eq!(fold, want_fold_x1);
            ib_global_tot.push(t_all.elapsed().as_secs_f64() * 1000.0);
            if round == a3_rounds - 1 {
                ib_global_stages = [
                    d_runs.as_secs_f64() * 1000.0,
                    d_build.as_secs_f64() * 1000.0,
                    d_eval.as_secs_f64() * 1000.0,
                ];
            }
        }

        // 4) IS_ref paid (only 2 rounds since dense prep takes ~2.5-3.5s/round)
        if round < 2 {
            let (mut d_lap, mut d_tape, mut d_eval) =
                (Duration::ZERO, Duration::ZERO, Duration::ZERO);
            let mut out = Vec::new();
            let mut fold = 0u64;
            let t_all = Instant::now();
            for rb in &blocks {
                let t0 = Instant::now();
                let lap = Lap::from_symbols(&rb.syms, k);
                d_lap += t0.elapsed();

                let t1 = Instant::now();
                let (tape, _, _, _) = IslandTape::from_lap(&lap, 8, 8, rb.syms.crc);
                d_tape += t1.elapsed();

                let t2 = Instant::now();
                out.clear();
                tape.direct_into(&mut out, 0);
                assert_eq!(mibz2::crc::crc32(&out, k), rb.syms.crc);
                fold = fold_u64(fold, std::hint::black_box(&out));
                d_eval += t2.elapsed();
            }
            assert_eq!(fold, want_fold_x1);
            isref_tot.push(t_all.elapsed().as_secs_f64() * 1000.0);
            isref_stages = [
                d_lap.as_secs_f64() * 1000.0,
                d_tape.as_secs_f64() * 1000.0,
                d_eval.as_secs_f64() * 1000.0,
            ];
        }
    }

    let m_ship = median_ms(&mut ship_tot);
    let m_ib_loc = median_ms(&mut ib_local_tot);
    let m_ib_glb = median_ms(&mut ib_global_tot);
    let m_isref = median_ms(&mut isref_tot);

    println!(
        "Shipped (Open/Cells+unrle+crc): median={m_ship:.2} ms | last=[runs={:.2}, bwt={:.2}, unrle={:.2}, crc+fold={:.2}]",
        ship_stages[0], ship_stages[1], ship_stages[2], ship_stages[3]
    );
    println!(
        "IB_run_local (zero-HashMap, 0 global prog): median={m_ib_loc:.2} ms ({:.3}x Shipped, {:.3}x IS_ref) | last=[runs={:.2}, rx_build={:.2}, eval+crc={:.2}]",
        m_ib_loc / m_ship,
        m_ib_loc / m_isref,
        ib_local_stages[0],
        ib_local_stages[1],
        ib_local_stages[2]
    );
    println!(
        "IB_run_global (materialised x1 prog): median={m_ib_glb:.2} ms ({:.3}x Shipped, {:.3}x IS_ref) | last=[runs={:.2}, rx_build+clone={:.2}, eval+crc={:.2}]",
        m_ib_glb / m_ship,
        m_ib_glb / m_isref,
        ib_global_stages[0],
        ib_global_stages[1],
        ib_global_stages[2]
    );
    println!(
        "IS_ref_paid (dense LF+HashMap+classify): median={m_isref:.2} ms ({:.3}x Shipped) | last=[mtf+lf+lap={:.2}, tape+stops={:.2}, eval+crc={:.2}]",
        m_isref / m_ship,
        isref_stages[0],
        isref_stages[1],
        isref_stages[2]
    );

    // ========================================================================
    // PART B: Complete Paid Header-Priority Partial-Piece Cost Ledger (x1, real .bz2 bits)
    // ========================================================================
    println!("\n=== PART B: PAID HEADER-PRIORITY PARTIAL-PIECE COST LEDGER (x1, from raw .bz2 bits) ===");
    let (serial_led, sf) = run_serial_full_baseline(&data, Some(&reference), k);
    assert_eq!(sf, want_fold_x1);

    // Run 3 rounds of Serial_Full and 2 rounds of Prio_Header_50 / Prio_Header_75
    let mut s_ms = Vec::new();
    let mut s_last = serial_led;
    for _ in 0..3 {
        let (led, f) = run_serial_full_baseline(&data, None, k);
        assert_eq!(f, want_fold_x1);
        s_ms.push(led.total_ns() as f64 / 1e6);
        s_last = led;
    }
    let m_serial = median_ms(&mut s_ms);
    println!(
        "Serial_Full (from .bz2): median={m_serial:.2} ms | last=[read_item={:.2}, mtf_runs={:.2}, bwt_open={:.2}, unrle={:.2}, crc+fold={:.2}]",
        s_last.read_item_ns as f64 / 1e6,
        s_last.mtf_runs_ns as f64 / 1e6,
        s_last.bwt_open_ns as f64 / 1e6,
        s_last.unrle_ns as f64 / 1e6,
        s_last.crc_fold_ns as f64 / 1e6,
    );

    for &(label, num, den) in &[("Prio_Header_50", 1usize, 2usize), ("Prio_Header_75", 3, 4)] {
        let (led_check, pf) = run_priority_origin_pipeline(&data, num, den, Some(&reference), k);
        assert_eq!(pf, want_fold_x1);
        assert_eq!(led_check.total_out_bytes, 209_700_196);
        let (led2, pf2) = run_priority_origin_pipeline(&data, num, den, None, k);
        assert_eq!(pf2, want_fold_x1);
        let tot_ms = led2.total_ns() as f64 / 1e6;
        let early_acq_ms =
            (led2.header_and_rank_ns + led2.serial_huff_entrance_ns + led2.anon_mtf_bind_ns) as f64
                / 1e6;
        let serial_front_ms = (s_last.read_item_ns + s_last.mtf_runs_ns) as f64 / 1e6;
        println!(
            "{label}: total={tot_ms:.2} ms ({:.3}x Serial_Full) | early_entrance_acq={early_acq_ms:.2} ms ({:.3}x Serial read_item+mtf={serial_front_ms:.2} ms)",
            tot_ms / m_serial,
            early_acq_ms / serial_front_ms
        );
        println!(
            "  stages (ms): hdr+rank={:.2}, serial_huff_scan={:.2}, anon_mtf_bind={:.2}, vertex_rle1={:.2}, early_pieces={:.2}, late_relocate+crc={:.2}",
            led2.header_and_rank_ns as f64 / 1e6,
            led2.serial_huff_entrance_ns as f64 / 1e6,
            led2.anon_mtf_bind_ns as f64 / 1e6,
            led2.vertex_rle1_chain_ns as f64 / 1e6,
            led2.early_piece_build_ns as f64 / 1e6,
            led2.late_relocate_crc_ns as f64 / 1e6,
        );
        println!(
            "  obligations: sels={}/{} early={} | payload_bits={}/{} ({:.2}%) | disjoint_early_regions={} | anon_entrance={} B | late_mtf_shifts={} | pieces_ge32={} ({} raw B, {:.2}%) | primary_attached={} B | total_pieces={} | rle1_cands={} accepted={}",
            led2.used_selectors,
            led2.total_selectors,
            led2.early_selectors,
            led2.early_payload_bits,
            led2.total_payload_bits,
            100.0 * led2.early_payload_bits as f64 / led2.total_payload_bits as f64,
            led2.disjoint_early_regions,
            led2.anonymous_entrance_bytes,
            led2.late_mtf_shift_bytes,
            led2.early_pieces_ge32,
            led2.early_raw_bytes_ge32,
            100.0 * led2.early_raw_bytes_ge32 as f64 / 209_706_557.0,
            led2.primary_attached_bytes,
            led2.total_pieces,
            led2.vertex_count_candidates,
            led2.vertex_count_accepted,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mibz2::ErrorKind;

    /// Build exact synthetic BWT (L, orig_ptr) from any pre-RLE1 string `pre` via explicit rotations.
    fn bwt_encode(pre: &[u8]) -> (Vec<u8>, u32, Vec<u16>) {
        let n = pre.len();
        let mut idx: Vec<usize> = (0..n).collect();
        idx.sort_by(|&a, &b| {
            for k in 0..n {
                let ca = pre[(a + k) % n];
                let cb = pre[(b + k) % n];
                if ca != cb {
                    return ca.cmp(&cb);
                }
            }
            a.cmp(&b)
        });
        let mut l = Vec::with_capacity(n);
        let mut orig_ptr = 0u32;
        for (row, &start) in idx.iter().enumerate() {
            if start == 0 {
                orig_ptr = row as u32;
            }
            l.push(pre[(start + n - 1) % n]);
        }
        // Encode maximal runs capped at 127 into `Runs`-format `Vec<u16>`.
        let mut records = Vec::new();
        let mut i = 0;
        while i < n {
            let c = l[i];
            let mut j = i + 1;
            while j < n && l[j] == c {
                j += 1;
            }
            let mut rem = j - i;
            while rem > 0 {
                let take = rem.min(127);
                records.push(((c as u16) << 8) | take as u16);
                rem -= take;
            }
            i = j;
        }
        (l, orig_ptr, records)
    }

    #[test]
    fn synthetic_edge_and_rle1_parity() {
        let k = Kernels::detect();
        let cases: Vec<Vec<u8>> = vec![
            vec![b'x'],
            b"ab".to_vec(),
            b"aaaa\x00".to_vec(),
            b"aaaa\x01".to_vec(),
            b"aaaa\xff".to_vec(),
            b"aaaa\x00aaaa\x05bbbb\x00c".to_vec(),
            b"aaaaaaaa\x03".to_vec(), // 4 a's + count='a'(97) + aaa + ...
            (0..=255u8).collect(),
            b"the quick brown fox jumps over the lazy dog! ".repeat(40),
            {
                let mut v = Vec::new();
                for i in 0..3000u32 {
                    v.push(((i.wrapping_mul(1664525).wrapping_add(1013904223)) >> 24) as u8);
                }
                v
            },
            {
                // Thick runs + embedded aaaa\x00 and aaaa\x0a
                let mut v = b"{\"claims\":{\"P31\":[{\"mainsnak\":{\"snaktype\":\"value\"}}]}}".repeat(60);
                v.extend_from_slice(b"zzzz\x00");
                v.extend_from_slice(&b"{\"claims\":{\"P31\":[{\"mainsnak\":{\"snaktype\":\"value\"}}]}}".repeat(30));
                v.extend_from_slice(b"9999\x0a");
                v
            },
        ];

        let mut rx = RunExchangeScratch::default();
        for (ci, pre) in cases.iter().enumerate() {
            let mut want = Vec::new();
            mibz2::rle::unrle(pre, &mut want, k).unwrap();
            let crc = mibz2::crc::crc32(&want, k);
            let (l, orig_ptr, recs) = bwt_encode(pre);

            // Check IB_std via Lap
            let mut counts = [0u32; 256];
            for &b in &l {
                counts[b as usize] += 1;
            }
            let lap = Lap::from_column(&l, counts, orig_ptr as usize);
            assert_eq!(lap.bytes, *pre, "lap mismatch on case {ci}");
            let ib_std = InlineProgram::from_lap(&lap, 8, 8, crc);
            let mut got_std = Vec::new();
            ib_std.eval_into(&mut got_std, 0);
            assert_eq!(got_std, want, "IB_std mismatch on case {ci}");

            // Check IB_pair32 via Lap
            let ib_pair = Pair32Program::from_lap(&lap, 8, 8, crc);
            let mut got_pair = Vec::new();
            ib_pair.eval_into(&mut got_pair, 0);
            assert_eq!(got_pair, want, "IB_pair32 mismatch on case {ci}");

            // Check IB_fused32 via Lap
            let ib_fused = Fused32Program::from_lap(&lap, 8, 8, crc);
            let mut got_fused = Vec::new();
            ib_fused.eval_into(&mut got_fused, 0);
            assert_eq!(got_fused, want, "IB_fused32 mismatch on case {ci}");

            // Check IB_run via RunExchangeScratch
            rx.build_from_runs(&recs, pre.len(), orig_ptr, 8, 8, crc)
                .unwrap();
            let mut got_run = Vec::new();
            rx.prog.eval_into(&mut got_run, 0);
            assert_eq!(got_run, want, "IB_run mismatch on case {ci}");
        }
    }

    #[test]
    fn malformed_input_parity() {
        let mut rx = RunExchangeScratch::default();
        // Empty / BadOrigPtr
        assert_eq!(
            rx.build_from_runs(&[], 0, 0, 8, 8, 0).unwrap_err(),
            ErrorKind::BadOrigPtr
        );
        assert_eq!(
            rx.build_from_runs(&[(b'a' as u16) << 8 | 1], 1, 1, 8, 8, 0)
                .unwrap_err(),
            ErrorKind::BadOrigPtr
        );
        // RunUnfinished: block ends with 4 identical bytes and no count byte
        let bad_pre = b"helloaaaa";
        let (_, orig_ptr, recs) = bwt_encode(bad_pre);
        assert_eq!(
            rx.build_from_runs(&recs, bad_pre.len(), orig_ptr, 8, 8, 0)
                .unwrap_err(),
            ErrorKind::RunUnfinished
        );
    }
}
