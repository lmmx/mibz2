#![forbid(unsafe_code)]
mod crc_gf2;
mod inline_bc;
mod island_ref;
mod priority_origin;

use inline_bc::{
    thread_cpu_ns, Fused32Program, InlineProgram, Pair32BigProgram, Pair32Program,
    RunExchangeScratch, RunExchangeTimings,
};
use island_ref::{compute_rotation_residency, fold_u64, IslandTape, Lap};
use mibz2::{
    bits::Bits,
    block::{read_item, Item, Symbols},
    bwt::{InverseBwt, LazyCells, OpenCells},
    runs::Runs,
    Kernels,
};
use priority_origin::{
    run_coarse_cut_pipeline, run_priority_origin_pipeline, run_serial_full_baseline,
};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::sync_channel,
    },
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

trait EvalBlock: Sync {
    fn enc_len(&self) -> usize;
    fn block_crc(&self) -> u32;
    fn stream_end(&self) -> Option<u32>;
    fn eval_into(&self, out: &mut Vec<u8>, base: usize);
}

impl EvalBlock for IslandTape {
    #[inline]
    fn enc_len(&self) -> usize {
        self.n
    }
    #[inline]
    fn block_crc(&self) -> u32 {
        self.crc
    }
    #[inline]
    fn stream_end(&self) -> Option<u32> {
        self.end
    }
    #[inline]
    fn eval_into(&self, out: &mut Vec<u8>, base: usize) {
        self.direct_into(out, base);
    }
}

impl EvalBlock for InlineProgram {
    #[inline]
    fn enc_len(&self) -> usize {
        self.n
    }
    #[inline]
    fn block_crc(&self) -> u32 {
        self.crc
    }
    #[inline]
    fn stream_end(&self) -> Option<u32> {
        self.end
    }
    #[inline]
    fn eval_into(&self, out: &mut Vec<u8>, base: usize) {
        InlineProgram::eval_into(self, out, base);
    }
}

impl EvalBlock for Pair32Program {
    #[inline]
    fn enc_len(&self) -> usize {
        self.n
    }
    #[inline]
    fn block_crc(&self) -> u32 {
        self.crc
    }
    #[inline]
    fn stream_end(&self) -> Option<u32> {
        self.end
    }
    #[inline]
    fn eval_into(&self, out: &mut Vec<u8>, base: usize) {
        Pair32Program::eval_into(self, out, base);
    }
}

struct Pair32FastRef<'a>(&'a Pair32Program);

impl EvalBlock for Pair32FastRef<'_> {
    #[inline]
    fn enc_len(&self) -> usize {
        self.0.n
    }
    #[inline]
    fn block_crc(&self) -> u32 {
        self.0.crc
    }
    #[inline]
    fn stream_end(&self) -> Option<u32> {
        self.0.end
    }
    #[inline]
    fn eval_into(&self, out: &mut Vec<u8>, base: usize) {
        self.0.eval_into_fast(out, base);
    }
}

impl EvalBlock for Pair32BigProgram {
    #[inline]
    fn enc_len(&self) -> usize {
        self.n
    }
    #[inline]
    fn block_crc(&self) -> u32 {
        self.crc
    }
    #[inline]
    fn stream_end(&self) -> Option<u32> {
        self.end
    }
    #[inline]
    fn eval_into(&self, out: &mut Vec<u8>, base: usize) {
        Pair32BigProgram::eval_into(self, out, base);
    }
}

impl EvalBlock for Fused32Program {
    #[inline]
    fn enc_len(&self) -> usize {
        self.n
    }
    #[inline]
    fn block_crc(&self) -> u32 {
        self.crc
    }
    #[inline]
    fn stream_end(&self) -> Option<u32> {
        self.end
    }
    #[inline]
    fn eval_into(&self, out: &mut Vec<u8>, base: usize) {
        Fused32Program::eval_into(self, out, base);
    }
}

/// Evaluate any supplied programme under identical ordered-loan delivery, returning
/// `(total_bytes, u64_fold, wall_duration, total_cpu_ns)`.
/// Per #3151, worker CPU time is read inside each worker right before exit and summed after join.
fn eval_stream<T: EvalBlock>(
    items: &[T],
    group: bool,
    workers: usize,
    reference: Option<&[u8]>,
    k: Kernels,
) -> (usize, u64, Duration, u64) {
    let mut groups: Vec<&[T]> = Vec::new();
    let mut i = 0;
    while i < items.len() {
        let mut j = i + 1;
        let mut enc = items[i].enc_len();
        while group && enc < 450_000 && j < items.len() {
            enc += items[j].enc_len();
            j += 1;
        }
        groups.push(&items[i..j]);
        i = j;
    }

    let start = Instant::now();
    let main_cpu_start = thread_cpu_ns();
    let worker_cpu_ns = AtomicU64::new(0);
    let (mut total, mut sum, mut combined) = (0usize, 0u64, 0u32);
    let mut consume = |batch: &[T], b: &LoanBuf| {
        let mut from = 0;
        for (e, &end) in batch.iter().zip(&b.ends) {
            let bytes = &b.out[from..end];
            from = end;
            combined = combined.rotate_left(1) ^ e.block_crc();
            if let Some(ec) = e.stream_end() {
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
                assert_eq!(mibz2::crc::crc32(&loan.out[from..], k), e.block_crc());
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
                let w_acc = &worker_cpu_ns;
                handles.push(s.spawn(move || {
                    let c0 = thread_cpu_ns();
                    for &batch in work {
                        let mut loan = take.recv().unwrap();
                        loan.ends.clear();
                        loan.out.clear();
                        for e in batch {
                            let from = loan.out.len();
                            e.eval_into(&mut loan.out, from);
                            assert_eq!(mibz2::crc::crc32(&loan.out[from..], k), e.block_crc());
                            loan.ends.push(loan.out.len());
                        }
                        send.send(loan).unwrap();
                    }
                    let _ = take.recv();
                    let _ = take.recv();
                    let c1 = thread_cpu_ns();
                    w_acc.fetch_add(c1.saturating_sub(c0), Ordering::Relaxed);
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
    let main_cpu = thread_cpu_ns().saturating_sub(main_cpu_start);
    let total_cpu = main_cpu + worker_cpu_ns.load(Ordering::Relaxed);
    assert_eq!(combined, 0);
    (total, sum, start.elapsed(), total_cpu)
}

fn median_f64(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn paired_summary(arm: &[f64], base: &[f64]) -> (f64, f64, f64, usize) {
    let mut r: Vec<f64> = arm.iter().zip(base).map(|(a, b)| a / b).collect();
    let wins = r.iter().filter(|&&x| x <= 1.05).count();
    r.sort_by(|a, b| a.total_cmp(b));
    let med = median_f64(&r);
    (med, r[0], r[r.len() - 1], wins)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let corpus_path = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("corpora/wikidata.bz2");
    let only_b75 = args.iter().any(|a| a == "--part-b75");
    let data = std::fs::read(corpus_path).expect("failed to read corpus");
    let k = Kernels::detect();

    let reference = mibz2::decode(&data).expect("reference decode failed");
    assert_eq!(reference.len(), 209_700_196);
    println!(
        "CORPUS: {corpus_path} ({} B compressed -> {} B expanded)",
        data.len(),
        reference.len()
    );

    if only_b75 {
        let (_, want_fold_x1) = run_serial_full_baseline(&data, Some(&reference), k);
        let (s1, f1) = run_serial_full_baseline(&data, None, k);
        assert_eq!(f1, want_fold_x1);
        let (s2, f2) = run_serial_full_baseline(&data, None, k);
        assert_eq!(f2, want_fold_x1);
        let (s3, f3) = run_serial_full_baseline(&data, None, k);
        assert_eq!(f3, want_fold_x1);
        let m_ser_w = median_f64(&[
            s1.total_ns() as f64 / 1e6,
            s2.total_ns() as f64 / 1e6,
            s3.total_ns() as f64 / 1e6,
        ]);
        let m_ser_c = median_f64(&[
            s1.total_cpu_ns() as f64 / 1e6,
            s2.total_cpu_ns() as f64 / 1e6,
            s3.total_cpu_ns() as f64 / 1e6,
        ]);
        let ser_front_c = (s3.read_item_cpu_ns + s3.mtf_runs_cpu_ns) as f64 / 1e6;
        println!(
            "Serial_Full       : wall={m_ser_w:7.2} ms | cpu={m_ser_c:7.2} ms | cpu_stages=[read_item={:.2}, mtf_runs={:.2}, bwt_open={:.2}, unrle={:.2}, crc+fold={:.2}]",
            s3.read_item_cpu_ns as f64 / 1e6,
            s3.mtf_runs_cpu_ns as f64 / 1e6,
            s3.bwt_open_cpu_ns as f64 / 1e6,
            s3.unrle_cpu_ns as f64 / 1e6,
            s3.crc_fold_cpu_ns as f64 / 1e6,
        );
        let (l_chk, f_chk) = run_priority_origin_pipeline(&data, 3, 4, Some(&reference), k);
        assert_eq!(f_chk, want_fold_x1);
        assert_eq!(l_chk.total_out_bytes, 209_700_196);
        let (l1, pf1) = run_priority_origin_pipeline(&data, 3, 4, None, k);
        assert_eq!(pf1, want_fold_x1);
        let (l2, pf2) = run_priority_origin_pipeline(&data, 3, 4, None, k);
        assert_eq!(pf2, want_fold_x1);
        let med_w = median_f64(&[l1.total_ns() as f64 / 1e6, l2.total_ns() as f64 / 1e6]);
        let med_c = median_f64(&[
            l1.total_cpu_ns() as f64 / 1e6,
            l2.total_cpu_ns() as f64 / 1e6,
        ]);
        let early_c = (l2.header_and_rank_cpu_ns
            + l2.serial_huff_entrance_cpu_ns
            + l2.anon_mtf_bind_cpu_ns) as f64
            / 1e6;
        println!(
            "Prio_Header_75    : wall={med_w:7.2} ms | cpu={med_c:7.2} ms ({:.3}x Serial_Full) | early_entrance_cpu={early_c:.2} ms ({:.3}x Serial front={ser_front_c:.2} ms)",
            med_c / m_ser_c,
            early_c / ser_front_c
        );
        println!(
            "  cpu_stages (ms): hdr+rank={:.2}, serial_huff_scan={:.2}, anon_mtf_bind={:.2}, lf+psi+rle1={:.2}, early_pieces={:.2}, late_relocate+gf2+fold={:.2}",
            l2.header_and_rank_cpu_ns as f64 / 1e6,
            l2.serial_huff_entrance_cpu_ns as f64 / 1e6,
            l2.anon_mtf_bind_cpu_ns as f64 / 1e6,
            l2.vertex_rle1_chain_cpu_ns as f64 / 1e6,
            l2.early_piece_build_cpu_ns as f64 / 1e6,
            l2.late_relocate_crc_cpu_ns as f64 / 1e6,
        );
        println!(
            "  obligations: sels={}/{} early={} | payload_bits={}/{} ({:.2}%) | disjoint_early_regions={} | anon_entrance={} B | late_mtf_shifts={} | pieces_ge32={} ({} raw B, {:.2}%) | primary_attached={} B | total_pieces={} | rle1_cands={} accepted={}",
            l2.used_selectors,
            l2.total_selectors,
            l2.early_selectors,
            l2.early_payload_bits,
            l2.total_payload_bits,
            100.0 * l2.early_payload_bits as f64 / l2.total_payload_bits as f64,
            l2.disjoint_early_regions,
            l2.anonymous_entrance_bytes,
            l2.late_mtf_shift_bytes,
            l2.early_pieces_ge32,
            l2.early_raw_bytes_ge32,
            100.0 * l2.early_raw_bytes_ge32 as f64 / 209_706_557.0,
            l2.primary_attached_bytes,
            l2.total_pieces,
            l2.vertex_count_candidates,
            l2.vertex_count_accepted,
        );
        return;
    }

    let blocks = scan_all_blocks(&data);
    assert_eq!(blocks.len(), 431);

    // ========================================================================
    // PART A1: Programme Footprint & #3101 20 MiB L3 Rotation Residency Audit
    // ========================================================================
    println!("\n=== PART A1: PROGRAMME FOOTPRINT & #3101 20 MiB L3 ROTATION RESIDENCY ===");
    let mut is_x1 = Vec::with_capacity(blocks.len());
    let mut ib_std_x1 = Vec::with_capacity(blocks.len());
    let mut ib_pair_x1 = Vec::with_capacity(blocks.len());
    let mut ib_pair256_x1 = Vec::with_capacity(blocks.len());
    let mut ib_fused_x1 = Vec::with_capacity(blocks.len());
    let mut ib_run_x1 = Vec::with_capacity(blocks.len());

    let (mut is_lit_b, mut is_exc_dict_b, mut is_exc_out_b) = (0usize, 0usize, 0usize);
    let mut max_dict_pool = 0usize;
    let mut total_spilled_256 = 0usize;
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
        max_dict_pool = max_dict_pool.max(ib.dict_pool.len());
        ib_std_x1.push(ib);

        let mut ibp = Pair32Program::from_lap(&lap, 8, 8, rb.syms.crc);
        ibp.end = rb.end;
        ib_pair_x1.push(ibp);

        let mut ibp256 = Pair32BigProgram::from_lap(&lap, 8, 8, rb.syms.crc);
        ibp256.end = rb.end;
        total_spilled_256 += ibp256.spilled_excursions;
        ib_pair256_x1.push(ibp256);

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

    let mut is_x4 = Vec::with_capacity(blocks.len() * 4);
    let mut ib_std_x4 = Vec::with_capacity(blocks.len() * 4);
    let mut ib_pair_x4 = Vec::with_capacity(blocks.len() * 4);
    let mut ib_pair256_x4 = Vec::with_capacity(blocks.len() * 4);
    let mut ib_fused_x4 = Vec::with_capacity(blocks.len() * 4);
    let mut ib_run_x4 = Vec::with_capacity(blocks.len() * 4);
    for _ in 0..4 {
        is_x4.extend(is_x1.iter().cloned());
        ib_std_x4.extend(ib_std_x1.iter().cloned());
        ib_pair_x4.extend(ib_pair_x1.iter().cloned());
        ib_pair256_x4.extend(ib_pair256_x1.iter().cloned());
        ib_fused_x4.extend(ib_fused_x1.iter().cloned());
        ib_run_x4.extend(ib_run_x1.iter().cloned());
    }
    let ib_pair_fast_x4: Vec<Pair32FastRef<'_>> = ib_pair_x4.iter().map(Pair32FastRef).collect();

    // Rule 0 exactness gate on x4 for ALL SEVEN Part A evaluators!
    let (n_is, f_is, _, _) = eval_stream(&is_x4, false, 1, Some(&reference), k);
    let (n_ibs, f_ibs, _, _) = eval_stream(&ib_std_x4, false, 1, Some(&reference), k);
    let (n_ibp, f_ibp, _, _) = eval_stream(&ib_pair_x4, false, 1, Some(&reference), k);
    let (n_ibpf, f_ibpf, _, _) = eval_stream(&ib_pair_fast_x4, false, 1, Some(&reference), k);
    let (n_ibp256, f_ibp256, _, _) = eval_stream(&ib_pair256_x4, false, 1, Some(&reference), k);
    let (n_ibf, f_ibf, _, _) = eval_stream(&ib_fused_x4, false, 1, Some(&reference), k);
    let (n_ibr, f_ibr, _, _) = eval_stream(&ib_run_x4, false, 1, Some(&reference), k);
    let want_x4 = (838_800_784usize, 2_207_528_678_264_994_632u64);
    assert_eq!((n_is, f_is), want_x4);
    assert_eq!((n_ibs, f_ibs), want_x4);
    assert_eq!((n_ibp, f_ibp), want_x4);
    assert_eq!((n_ibpf, f_ibpf), want_x4);
    assert_eq!((n_ibp256, f_ibp256), want_x4);
    assert_eq!((n_ibf, f_ibf), want_x4);
    assert_eq!((n_ibr, f_ibr), want_x4);
    let (n_x1, want_fold_x1, _, _) = eval_stream(&is_x1, false, 1, Some(&reference), k);
    assert_eq!(n_x1, 209_700_196);
    assert_eq!(want_fold_x1.wrapping_mul(4), want_x4.1);
    println!(
        "PARITY PASS (x4): all 7 Part A evaluators exact 838,800,784 B, fold=2207528678264994632 (x1 fold={want_fold_x1}); max_block_dict_pool={max_dict_pool} B, IB_pair32_256 spilled={total_spilled_256}"
    );

    let is_tot_x4: usize = is_x4.iter().map(|e| e.logical_prog_bytes()).sum();
    let ibs_tot_x4: usize = ib_std_x4.iter().map(|e| e.logical_prog_bytes()).sum();
    let ibp_tot_x4: usize = ib_pair_x4.iter().map(|e| e.logical_prog_bytes()).sum();
    let ibp256_tot_x4: usize = ib_pair256_x4.iter().map(|e| e.logical_prog_bytes()).sum();
    let ibf_tot_x4: usize = ib_fused_x4.iter().map(|e| e.logical_prog_bytes()).sum();
    let ibr_tot_x4: usize = ib_run_x4.iter().map(|e| e.logical_prog_bytes()).sum();

    println!(
        "x1 breakdown: literal_islands={} B, distinct_excursions={} B, excursion_output={} B",
        is_lit_b, is_exc_dict_b, is_exc_out_b
    );
    println!(
        "IS_ref       x4: TOTAL={} B ({:.2} MB) | pool={} ops={} ({} ops) stops={}",
        is_tot_x4,
        is_tot_x4 as f64 / 1e6,
        is_x4.iter().map(|e| e.pool.len()).sum::<usize>(),
        is_x4.iter().map(|e| 4 * e.ops.len()).sum::<usize>(),
        is_x4.iter().map(|e| e.ops.len()).sum::<usize>(),
        is_x4.iter().map(|e| 8 * e.stops.len()).sum::<usize>(),
    );
    println!(
        "IB_std       x4: TOTAL={} B ({:.2} MB, {:.2}% vs IS_ref) | dict={} meta={} stream={}",
        ibs_tot_x4,
        ibs_tot_x4 as f64 / 1e6,
        100.0 * (ibs_tot_x4 as f64 / is_tot_x4 as f64 - 1.0),
        ib_std_x4.iter().map(|e| e.dict_pool.len()).sum::<usize>(),
        ib_std_x4
            .iter()
            .map(|e| 8 * e.dict_meta.len())
            .sum::<usize>(),
        ib_std_x4.iter().map(|e| e.stream.len()).sum::<usize>(),
    );
    println!(
        "IB_pair32    x4: TOTAL={} B ({:.2} MB, {:.2}% vs IS_ref) | dict={} lit={} ops={} ({} ops) stops={}",
        ibp_tot_x4,
        ibp_tot_x4 as f64 / 1e6,
        100.0 * (ibp_tot_x4 as f64 / is_tot_x4 as f64 - 1.0),
        ib_pair_x4.iter().map(|e| e.dict_pool.len()).sum::<usize>(),
        ib_pair_x4.iter().map(|e| e.lit_stream.len()).sum::<usize>(),
        ib_pair_x4.iter().map(|e| 4 * e.ops.len()).sum::<usize>(),
        ib_pair_x4.iter().map(|e| e.ops.len()).sum::<usize>(),
        ib_pair_x4.iter().map(|e| 8 * e.stops.len()).sum::<usize>(),
    );
    println!(
        "IB_pair32_256 x4: TOTAL={} B ({:.2} MB, {:.2}% vs IS_ref) | dict={} lit={} ops={} ({} ops) stops={}",
        ibp256_tot_x4,
        ibp256_tot_x4 as f64 / 1e6,
        100.0 * (ibp256_tot_x4 as f64 / is_tot_x4 as f64 - 1.0),
        ib_pair256_x4.iter().map(|e| e.dict_pool.len()).sum::<usize>(),
        ib_pair256_x4.iter().map(|e| e.lit_stream.len()).sum::<usize>(),
        ib_pair256_x4.iter().map(|e| 4 * e.ops.len()).sum::<usize>(),
        ib_pair256_x4.iter().map(|e| e.ops.len()).sum::<usize>(),
        ib_pair256_x4.iter().map(|e| 8 * e.stops.len()).sum::<usize>(),
    );
    println!(
        "IB_fused32   x4: TOTAL={} B ({:.2} MB, {:.2}% vs IS_ref) | dict={} lit={} ops={} ({} ops)",
        ibf_tot_x4,
        ibf_tot_x4 as f64 / 1e6,
        100.0 * (ibf_tot_x4 as f64 / is_tot_x4 as f64 - 1.0),
        ib_fused_x4.iter().map(|e| e.dict_pool.len()).sum::<usize>(),
        ib_fused_x4
            .iter()
            .map(|e| e.lit_stream.len())
            .sum::<usize>(),
        ib_fused_x4.iter().map(|e| 4 * e.ops.len()).sum::<usize>(),
        ib_fused_x4.iter().map(|e| e.ops.len()).sum::<usize>(),
    );
    println!(
        "IB_run       x4: TOTAL={} B ({:.2} MB, {:.2}% vs IS_ref) | dict={} meta={} stream={}",
        ibr_tot_x4,
        ibr_tot_x4 as f64 / 1e6,
        100.0 * (ibr_tot_x4 as f64 / is_tot_x4 as f64 - 1.0),
        ib_run_x4.iter().map(|e| e.dict_pool.len()).sum::<usize>(),
        ib_run_x4
            .iter()
            .map(|e| 8 * e.dict_meta.len())
            .sum::<usize>(),
        ib_run_x4.iter().map(|e| e.stream.len()).sum::<usize>(),
    );

    let enc_x4: Vec<usize> = is_x4.iter().map(|e| e.n).collect();
    let out_x4: Vec<usize> = is_x4.iter().map(|e| e.out_len).collect();
    let is_prog_x4: Vec<usize> = is_x4.iter().map(|e| e.logical_prog_bytes()).collect();
    let ibs_prog_x4: Vec<usize> = ib_std_x4.iter().map(|e| e.logical_prog_bytes()).collect();
    let ibp_prog_x4: Vec<usize> = ib_pair_x4.iter().map(|e| e.logical_prog_bytes()).collect();
    let ibp256_prog_x4: Vec<usize> = ib_pair256_x4
        .iter()
        .map(|e| e.logical_prog_bytes())
        .collect();
    let ibf_prog_x4: Vec<usize> = ib_fused_x4.iter().map(|e| e.logical_prog_bytes()).collect();
    let ibr_prog_x4: Vec<usize> = ib_run_x4.iter().map(|e| e.logical_prog_bytes()).collect();

    println!("\n#3101 Rotation Residency Audit (x4, 20 MiB = 20,971,520 B):");
    println!(
        "| Prog | Cell | W | Groups | Windows | Median B | Max B | >20 MiB | >19 MiB | >18 MiB |"
    );
    for (pname, pvec) in [
        ("IS_ref", &is_prog_x4),
        ("IB_std", &ibs_prog_x4),
        ("IB_pair32", &ibp_prog_x4),
        ("IB_pair32_256", &ibp256_prog_x4),
        ("IB_fused32", &ibf_prog_x4),
        ("IB_run", &ibr_prog_x4),
    ] {
        for (cname, grp, w) in [
            ("P", true, 9),
            ("C", false, 9),
            ("F", true, 5),
            ("S", true, 7),
        ] {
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
    // PART A2: Supplied Evaluator Benchmark (7 paired shuffled rounds, x4, Wall & CPU)
    // ========================================================================
    println!("\n=== PART A2: SUPPLIED EVALUATOR BENCHMARK (7 rounds, x4 = 838.8 MB/call, Wall + Exact CPU) ===");
    // Warmup
    let _ = eval_stream(&is_x4, false, 1, None, k);
    let _ = eval_stream(&ib_std_x4, false, 1, None, k);
    let _ = eval_stream(&ib_pair_x4, false, 1, None, k);
    let _ = eval_stream(&ib_pair_fast_x4, false, 1, None, k);
    let _ = eval_stream(&ib_pair256_x4, false, 1, None, k);
    let _ = eval_stream(&ib_fused_x4, false, 1, None, k);
    let _ = eval_stream(&ib_run_x4, false, 1, None, k);

    let arm_names = [
        "IS_ref",
        "IB_std",
        "IB_pair32",
        "IB_pair32_fast",
        "IB_pair32_256",
        "IB_fused32",
        "IB_run",
    ];
    const N_A2: usize = 7;
    let a2_rounds = 7usize;

    for &(label, grp, w) in &[("1T_single", false, 1), ("2W_grouped", true, 2)] {
        let mut wall: [Vec<f64>; N_A2] = Default::default();
        let mut cpu: [Vec<f64>; N_A2] = Default::default();
        for r in 0..a2_rounds {
            // Deterministic per-round permutation (Fisher-Yates with LCG)
            let mut order = [0usize, 1, 2, 3, 4, 5, 6];
            let mut seed = 2026121304u64.wrapping_add((r as u64 + 1) * 0x9E37_79B9_7F4A_7C15);
            for i in (1..N_A2).rev() {
                seed = seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let j = ((seed >> 33) as usize) % (i + 1);
                order.swap(i, j);
            }
            let mut r_wall = [0.0f64; N_A2];
            let mut r_cpu = [0.0f64; N_A2];
            for &arm in &order {
                let (_, fold, dw, dc) = match arm {
                    0 => eval_stream(&is_x4, grp, w, None, k),
                    1 => eval_stream(&ib_std_x4, grp, w, None, k),
                    2 => eval_stream(&ib_pair_x4, grp, w, None, k),
                    3 => eval_stream(&ib_pair_fast_x4, grp, w, None, k),
                    4 => eval_stream(&ib_pair256_x4, grp, w, None, k),
                    5 => eval_stream(&ib_fused_x4, grp, w, None, k),
                    _ => eval_stream(&ib_run_x4, grp, w, None, k),
                };
                assert_eq!(fold, want_x4.1);
                r_wall[arm] = dw.as_secs_f64() * 1000.0;
                r_cpu[arm] = dc as f64 / 1e6;
            }
            for i in 0..N_A2 {
                wall[i].push(r_wall[i]);
                cpu[i].push(r_cpu[i]);
            }
        }
        println!("-- {label} (median ms, paired ratio vs IS_ref [min, max], <=1.05x count) --");
        for i in 0..N_A2 {
            let mw = median_f64(&wall[i]);
            let mc = median_f64(&cpu[i]);
            if i == 0 {
                println!(
                    "  {:15}: wall={:7.2} ms | cpu={:7.2} ms (baseline)",
                    arm_names[i], mw, mc
                );
            } else {
                let (rw, rw_lo, rw_hi, ww) = paired_summary(&wall[i], &wall[0]);
                let (rc, rc_lo, rc_hi, wc) = paired_summary(&cpu[i], &cpu[0]);
                println!(
                    "  {:15}: wall={:7.2} ms ({:.4}x [{:.4},{:.4}] {}/{}) | cpu={:7.2} ms ({:.4}x [{:.4},{:.4}] {}/{})",
                    arm_names[i],
                    mw,
                    rw,
                    rw_lo,
                    rw_hi,
                    ww,
                    a2_rounds,
                    mc,
                    rc,
                    rc_lo,
                    rc_hi,
                    wc,
                    a2_rounds,
                );
            }
        }
    }

    drop(ib_pair_fast_x4);
    drop(is_x4);
    drop(ib_std_x4);
    drop(ib_pair_x4);
    drop(ib_pair256_x4);
    drop(ib_fused_x4);
    drop(ib_run_x4);

    // ========================================================================
    // PART A3: Complete Paid Acquisition-to-Delivery Ledger & Dissection (x1, 5 rounds)
    // ========================================================================
    println!("\n=== PART A3: COMPLETE PAID ACQUISITION-TO-DELIVERY LEDGER (x1, 431 blocks, 5 rounds, Wall + Exact CPU) ===");
    // First verify exact byte parity of IB_run_direct at h=8 and h=16 on all 431 blocks!
    for &h in &[8u32, 16u32] {
        let mut r_runs = Runs::default();
        let mut rx = RunExchangeScratch::default();
        let mut out = Vec::new();
        let mut ref_off = 0usize;
        let mut fold = 0u64;
        for rb in &blocks {
            let n = mibz2::runs::front(&rb.syms, &mut r_runs, k).unwrap();
            rx.decode_direct_from_runs(
                r_runs.records(),
                n,
                rb.syms.orig_ptr,
                h,
                8,
                &mut out,
                false,
            )
            .unwrap();
            assert_eq!(mibz2::crc::crc32(&out, k), rb.syms.crc);
            assert_eq!(&out[..], &reference[ref_off..ref_off + out.len()]);
            ref_off += out.len();
            fold = fold_u64(fold, &out);
        }
        assert_eq!(ref_off, reference.len());
        assert_eq!(fold, want_fold_x1);
    }
    println!(
        "PARITY PASS (x1): IB_run_direct (h=8, h=16) exact 209,700,196 B, fold={want_fold_x1}"
    );

    let a3_rounds = 5usize;
    let mut ship_w = Vec::new();
    let mut ship_c = Vec::new();
    let mut ship_st_c = [0.0f64; 4];

    let mut ib_h8_w = Vec::new();
    let mut ib_h8_c = Vec::new();
    let mut ib_h8_st_c = [0.0f64; 3];
    let mut ib_h8_rx = RunExchangeTimings::default();

    let mut ib_h16_w = Vec::new();
    let mut ib_h16_c = Vec::new();
    let mut ib_h16_st_c = [0.0f64; 3];
    let mut ib_h16_rx = RunExchangeTimings::default();

    let mut dir_h8_w = Vec::new();
    let mut dir_h8_c = Vec::new();
    let mut dir_h8_st_c = [0.0f64; 3];
    let mut dir_h8_rx = RunExchangeTimings::default();

    let mut dir_h16_w = Vec::new();
    let mut dir_h16_c = Vec::new();
    let mut dir_h16_st_c = [0.0f64; 3];
    let mut dir_h16_rx = RunExchangeTimings::default();

    let mut ib_glb_w = Vec::new();
    let mut ib_glb_c = Vec::new();

    let mut isref_w = Vec::new();
    let mut isref_c = Vec::new();
    let mut isref_st_c = [0.0f64; 3];

    for round in 0..a3_rounds {
        let last = round == a3_rounds - 1;
        // 1) Shipped mibz2
        {
            let mut runs = Runs::default();
            let mut inv = OpenCells::default();
            let mut fallback = LazyCells::default();
            let mut l_col = Vec::new();
            let mut raw = Vec::new();
            let mut out = Vec::new();
            let (mut c_runs, mut c_bwt, mut c_rle, mut c_crc) = (0u64, 0u64, 0u64, 0u64);
            let mut fold = 0u64;
            let tw = Instant::now();
            let tc = thread_cpu_ns();
            for rb in &blocks {
                let s0 = thread_cpu_ns();
                let n = mibz2::runs::front(&rb.syms, &mut runs, k).unwrap();
                c_runs += thread_cpu_ns().saturating_sub(s0);

                let s1 = thread_cpu_ns();
                raw.clear();
                if !inv.invert_runs(&runs, n, rb.syms.orig_ptr, &mut raw, k) {
                    l_col.clear();
                    let mut counts = [0u32; 256];
                    mibz2::mtf::mtf(&rb.syms, &mut l_col, &mut counts, k).unwrap();
                    fallback.invert(&l_col, &counts, rb.syms.orig_ptr, &mut raw);
                }
                c_bwt += thread_cpu_ns().saturating_sub(s1);

                let s2 = thread_cpu_ns();
                out.clear();
                mibz2::rle::unrle(&raw, &mut out, k).unwrap();
                c_rle += thread_cpu_ns().saturating_sub(s2);

                let s3 = thread_cpu_ns();
                assert_eq!(mibz2::crc::crc32(&out, k), rb.syms.crc);
                fold = fold_u64(fold, std::hint::black_box(&out));
                c_crc += thread_cpu_ns().saturating_sub(s3);
            }
            let dc = thread_cpu_ns().saturating_sub(tc);
            let dw = tw.elapsed();
            assert_eq!(fold, want_fold_x1);
            ship_w.push(dw.as_secs_f64() * 1000.0);
            ship_c.push(dc as f64 / 1e6);
            if last {
                ship_st_c = [
                    c_runs as f64 / 1e6,
                    c_bwt as f64 / 1e6,
                    c_rle as f64 / 1e6,
                    c_crc as f64 / 1e6,
                ];
            }
        }

        // 2 & 3) IB_run_local at h=8 and h=16
        for (h, w_vec, c_vec, st_arr, rx_acc) in [
            (
                8u32,
                &mut ib_h8_w,
                &mut ib_h8_c,
                &mut ib_h8_st_c,
                &mut ib_h8_rx,
            ),
            (
                16u32,
                &mut ib_h16_w,
                &mut ib_h16_c,
                &mut ib_h16_st_c,
                &mut ib_h16_rx,
            ),
        ] {
            let mut runs = Runs::default();
            let mut rx = RunExchangeScratch::default();
            let mut out = Vec::new();
            let (mut c_runs, mut c_build, mut c_eval) = (0u64, 0u64, 0u64);
            let mut rx_tim = RunExchangeTimings::default();
            let mut fold = 0u64;
            let tw = Instant::now();
            let tc = thread_cpu_ns();
            for rb in &blocks {
                let s0 = thread_cpu_ns();
                let n = mibz2::runs::front(&rb.syms, &mut runs, k).unwrap();
                c_runs += thread_cpu_ns().saturating_sub(s0);

                let s1 = thread_cpu_ns();
                let t_blk = rx
                    .build_from_runs_timed(
                        runs.records(),
                        n,
                        rb.syms.orig_ptr,
                        h,
                        8,
                        rb.syms.crc,
                        last,
                    )
                    .unwrap();
                c_build += thread_cpu_ns().saturating_sub(s1);
                if last {
                    rx_tim.add_assign(t_blk);
                }

                let s2 = thread_cpu_ns();
                out.clear();
                rx.prog.eval_into(&mut out, 0);
                assert_eq!(mibz2::crc::crc32(&out, k), rb.syms.crc);
                fold = fold_u64(fold, std::hint::black_box(&out));
                c_eval += thread_cpu_ns().saturating_sub(s2);
            }
            let dc = thread_cpu_ns().saturating_sub(tc);
            let dw = tw.elapsed();
            assert_eq!(fold, want_fold_x1);
            w_vec.push(dw.as_secs_f64() * 1000.0);
            c_vec.push(dc as f64 / 1e6);
            if last {
                *st_arr = [
                    c_runs as f64 / 1e6,
                    c_build as f64 / 1e6,
                    c_eval as f64 / 1e6,
                ];
                *rx_acc = rx_tim;
            }
        }

        // 4 & 5) IB_run_direct (zero bytecode, direct post-RLE1 emission) at h=8 and h=16
        for (h, w_vec, c_vec, st_arr, rx_acc) in [
            (
                8u32,
                &mut dir_h8_w,
                &mut dir_h8_c,
                &mut dir_h8_st_c,
                &mut dir_h8_rx,
            ),
            (
                16u32,
                &mut dir_h16_w,
                &mut dir_h16_c,
                &mut dir_h16_st_c,
                &mut dir_h16_rx,
            ),
        ] {
            let mut runs = Runs::default();
            let mut rx = RunExchangeScratch::default();
            let mut out = Vec::new();
            let (mut c_runs, mut c_dir, mut c_crc) = (0u64, 0u64, 0u64);
            let mut rx_tim = RunExchangeTimings::default();
            let mut fold = 0u64;
            let tw = Instant::now();
            let tc = thread_cpu_ns();
            for rb in &blocks {
                let s0 = thread_cpu_ns();
                let n = mibz2::runs::front(&rb.syms, &mut runs, k).unwrap();
                c_runs += thread_cpu_ns().saturating_sub(s0);

                let s1 = thread_cpu_ns();
                let t_blk = rx
                    .decode_direct_from_runs(
                        runs.records(),
                        n,
                        rb.syms.orig_ptr,
                        h,
                        8,
                        &mut out,
                        last,
                    )
                    .unwrap();
                c_dir += thread_cpu_ns().saturating_sub(s1);
                if last {
                    rx_tim.add_assign(t_blk);
                }

                let s2 = thread_cpu_ns();
                assert_eq!(mibz2::crc::crc32(&out, k), rb.syms.crc);
                fold = fold_u64(fold, std::hint::black_box(&out));
                c_crc += thread_cpu_ns().saturating_sub(s2);
            }
            let dc = thread_cpu_ns().saturating_sub(tc);
            let dw = tw.elapsed();
            assert_eq!(fold, want_fold_x1);
            w_vec.push(dw.as_secs_f64() * 1000.0);
            c_vec.push(dc as f64 / 1e6);
            if last {
                *st_arr = [c_runs as f64 / 1e6, c_dir as f64 / 1e6, c_crc as f64 / 1e6];
                *rx_acc = rx_tim;
            }
        }

        // 6) IB_run_global (h=8, materialised x1 Vec<InlineProgram>)
        {
            let mut runs = Runs::default();
            let mut rx = RunExchangeScratch::default();
            let mut progs = Vec::with_capacity(blocks.len());
            let tw = Instant::now();
            let tc = thread_cpu_ns();
            for rb in &blocks {
                let n = mibz2::runs::front(&rb.syms, &mut runs, k).unwrap();
                rx.build_from_runs(runs.records(), n, rb.syms.orig_ptr, 8, 8, rb.syms.crc)
                    .unwrap();
                let mut p = rx.prog.clone();
                p.end = rb.end;
                progs.push(p);
            }
            let mut out = Vec::new();
            let mut fold = 0u64;
            for p in &progs {
                out.clear();
                p.eval_into(&mut out, 0);
                assert_eq!(mibz2::crc::crc32(&out, k), p.crc);
                fold = fold_u64(fold, std::hint::black_box(&out));
            }
            let dc = thread_cpu_ns().saturating_sub(tc);
            let dw = tw.elapsed();
            assert_eq!(fold, want_fold_x1);
            ib_glb_w.push(dw.as_secs_f64() * 1000.0);
            ib_glb_c.push(dc as f64 / 1e6);
        }

        // 7) IS_ref_paid (2 rounds)
        if round < 2 {
            let (mut c_lap, mut c_tape, mut c_eval) = (0u64, 0u64, 0u64);
            let mut out = Vec::new();
            let mut fold = 0u64;
            let tw = Instant::now();
            let tc = thread_cpu_ns();
            for rb in &blocks {
                let s0 = thread_cpu_ns();
                let lap = Lap::from_symbols(&rb.syms, k);
                c_lap += thread_cpu_ns().saturating_sub(s0);

                let s1 = thread_cpu_ns();
                let (tape, _, _, _) = IslandTape::from_lap(&lap, 8, 8, rb.syms.crc);
                c_tape += thread_cpu_ns().saturating_sub(s1);

                let s2 = thread_cpu_ns();
                out.clear();
                tape.direct_into(&mut out, 0);
                assert_eq!(mibz2::crc::crc32(&out, k), rb.syms.crc);
                fold = fold_u64(fold, std::hint::black_box(&out));
                c_eval += thread_cpu_ns().saturating_sub(s2);
            }
            let dc = thread_cpu_ns().saturating_sub(tc);
            let dw = tw.elapsed();
            assert_eq!(fold, want_fold_x1);
            isref_w.push(dw.as_secs_f64() * 1000.0);
            isref_c.push(dc as f64 / 1e6);
            isref_st_c = [c_lap as f64 / 1e6, c_tape as f64 / 1e6, c_eval as f64 / 1e6];
        }
    }

    let ms_w = median_f64(&ship_w);
    let ms_c = median_f64(&ship_c);
    let mis_c = median_f64(&isref_c);
    println!(
        "Shipped (Open/Cells+unrle+crc): wall={ms_w:.2} ms | cpu={ms_c:.2} ms | cpu_stages=[runs={:.2}, bwt={:.2}, unrle={:.2}, crc+fold={:.2}]",
        ship_st_c[0], ship_st_c[1], ship_st_c[2], ship_st_c[3]
    );
    let print_rx = |label: &str,
                    wv: &[f64],
                    cv: &[f64],
                    st: &[f64; 3],
                    rx: &RunExchangeTimings,
                    eval_lbl: &str| {
        let mw = median_f64(wv);
        let mc = median_f64(cv);
        let (rc, rc_lo, rc_hi, _) = paired_summary(cv, &ship_c);
        println!(
            "{label:18}: wall={mw:7.2} ms | cpu={mc:7.2} ms ({rc:.3}x Shipped [{rc_lo:.3},{rc_hi:.3}], {:.3}x IS_ref) | cpu_stages=[runs={:.2}, rx={:.2}, {eval_lbl}={:.2}]",
            mc / mis_c,
            st[0],
            st[1],
            st[2]
        );
        println!(
            "  rx_cpu_dissect (ms): pass1={:.2}, tiles_dir={:.2}, trace={:.2}, wire={:.2}, cycle_emit={:.2}",
            rx.pass1_ns as f64 / 1e6,
            rx.tiles_dir_ns as f64 / 1e6,
            rx.trace_ns as f64 / 1e6,
            rx.wire_ns as f64 / 1e6,
            rx.cycle_emit_ns as f64 / 1e6,
        );
    };
    print_rx(
        "IB_run_local_h8",
        &ib_h8_w,
        &ib_h8_c,
        &ib_h8_st_c,
        &ib_h8_rx,
        "eval+crc",
    );
    print_rx(
        "IB_run_local_h16",
        &ib_h16_w,
        &ib_h16_c,
        &ib_h16_st_c,
        &ib_h16_rx,
        "eval+crc",
    );
    print_rx(
        "IB_run_direct_h8",
        &dir_h8_w,
        &dir_h8_c,
        &dir_h8_st_c,
        &dir_h8_rx,
        "crc+fold",
    );
    print_rx(
        "IB_run_direct_h16",
        &dir_h16_w,
        &dir_h16_c,
        &dir_h16_st_c,
        &dir_h16_rx,
        "crc+fold",
    );
    println!(
        "IB_run_global_h8  : wall={:7.2} ms | cpu={:7.2} ms ({:.3}x Shipped, {:.3}x IS_ref)",
        median_f64(&ib_glb_w),
        median_f64(&ib_glb_c),
        median_f64(&ib_glb_c) / ms_c,
        median_f64(&ib_glb_c) / mis_c
    );
    println!(
        "IS_ref_paid       : wall={:7.2} ms | cpu={:7.2} ms ({:.3}x Shipped) | cpu_stages=[mtf+lf+lap={:.2}, tape+stops={:.2}, eval+crc={:.2}]",
        median_f64(&isref_w),
        mis_c,
        mis_c / ms_c,
        isref_st_c[0],
        isref_st_c[1],
        isref_st_c[2]
    );

    // ========================================================================
    // PART B: Paid Header-Priority vs Post-#3178 Coarse-Cut Control (x1, raw .bz2 bits)
    // ========================================================================
    println!("\n=== PART B: PAID HEADER-PRIORITY & POST-#3178 COARSE-CUT LEDGER (x1, raw .bz2 bits, Wall + Exact CPU) ===");
    // Parity pass with reference verification
    let (_, sf0) = run_serial_full_baseline(&data, Some(&reference), k);
    assert_eq!(sf0, want_fold_x1);
    let (_, cg0) = run_coarse_cut_pipeline(&data, 193, true, Some(&reference), k);
    assert_eq!(cg0, want_fold_x1);
    let (_, cs0) = run_coarse_cut_pipeline(&data, 193, false, Some(&reference), k);
    assert_eq!(cs0, want_fold_x1);
    let (p50_chk, pf50) = run_priority_origin_pipeline(&data, 1, 2, Some(&reference), k);
    assert_eq!(pf50, want_fold_x1);
    assert_eq!(p50_chk.total_out_bytes, 209_700_196);
    let (p75_chk, pf75) = run_priority_origin_pipeline(&data, 3, 4, Some(&reference), k);
    assert_eq!(pf75, want_fold_x1);
    assert_eq!(p75_chk.total_out_bytes, 209_700_196);
    println!(
        "PARITY PASS (Part B, x1): Serial_Full, Coarse_193_Gather, Coarse_193_Slice, Prio_Header_50, Prio_Header_75 all exact 209,700,196 B, fold={want_fold_x1}"
    );

    // 3 paired rounds for Serial_Full, Coarse_193_Gather, Coarse_193_Slice; 2 paired rounds for Prio_Header_50/75
    let mut ser_w = Vec::new();
    let mut ser_c = Vec::new();
    let mut ser_last = run_serial_full_baseline(&data, None, k).0;
    ser_w.push(ser_last.total_ns() as f64 / 1e6);
    ser_c.push(ser_last.total_cpu_ns() as f64 / 1e6);

    let mut cg_w = Vec::new();
    let mut cg_c = Vec::new();
    let mut cg_last = run_coarse_cut_pipeline(&data, 193, true, None, k).0;
    cg_w.push(cg_last.total_ns() as f64 / 1e6);
    cg_c.push(cg_last.total_cpu_ns() as f64 / 1e6);

    let mut cs_w = Vec::new();
    let mut cs_c = Vec::new();
    let mut cs_last = run_coarse_cut_pipeline(&data, 193, false, None, k).0;
    cs_w.push(cs_last.total_ns() as f64 / 1e6);
    cs_c.push(cs_last.total_cpu_ns() as f64 / 1e6);

    for _ in 0..2 {
        let (l, f) = run_serial_full_baseline(&data, None, k);
        assert_eq!(f, want_fold_x1);
        ser_w.push(l.total_ns() as f64 / 1e6);
        ser_c.push(l.total_cpu_ns() as f64 / 1e6);
        ser_last = l;

        let (l, f) = run_coarse_cut_pipeline(&data, 193, true, None, k);
        assert_eq!(f, want_fold_x1);
        cg_w.push(l.total_ns() as f64 / 1e6);
        cg_c.push(l.total_cpu_ns() as f64 / 1e6);
        cg_last = l;

        let (l, f) = run_coarse_cut_pipeline(&data, 193, false, None, k);
        assert_eq!(f, want_fold_x1);
        cs_w.push(l.total_ns() as f64 / 1e6);
        cs_c.push(l.total_cpu_ns() as f64 / 1e6);
        cs_last = l;
    }

    let m_ser_w = median_f64(&ser_w);
    let m_ser_c = median_f64(&ser_c);
    let ser_front_c = (ser_last.read_item_cpu_ns + ser_last.mtf_runs_cpu_ns) as f64 / 1e6;
    println!(
        "Serial_Full       : wall={m_ser_w:7.2} ms | cpu={m_ser_c:7.2} ms | cpu_stages=[read_item={:.2}, mtf_runs={:.2}, bwt_open={:.2}, unrle={:.2}, crc+fold={:.2}]",
        ser_last.read_item_cpu_ns as f64 / 1e6,
        ser_last.mtf_runs_cpu_ns as f64 / 1e6,
        ser_last.bwt_open_cpu_ns as f64 / 1e6,
        ser_last.unrle_cpu_ns as f64 / 1e6,
        ser_last.crc_fold_cpu_ns as f64 / 1e6,
    );

    for (label, wv, cv, last) in [
        ("Coarse_193_Gather", &cg_w, &cg_c, &cg_last),
        ("Coarse_193_Slice", &cs_w, &cs_c, &cs_last),
    ] {
        let mw = median_f64(wv);
        let mc = median_f64(cv);
        println!(
            "{label:18}: wall={mw:7.2} ms | cpu={mc:7.2} ms ({:.3}x Serial_Full) | pieces={} | cpu_stages=[read_item={:.2}, mtf={:.2}, lf+psi+rle1={:.2}, piece_walk+crc={:.2}, relocate+gf2+fold={:.2}]",
            mc / m_ser_c,
            last.total_pieces,
            last.read_item_cpu_ns as f64 / 1e6,
            last.mtf_cpu_ns as f64 / 1e6,
            last.lf_psi_rle1_cpu_ns as f64 / 1e6,
            last.piece_build_cpu_ns as f64 / 1e6,
            last.relocate_crc_fold_cpu_ns as f64 / 1e6,
        );
    }

    for &(label, num, den) in &[("Prio_Header_50", 1usize, 2usize), ("Prio_Header_75", 3, 4)] {
        let (l1, f1) = run_priority_origin_pipeline(&data, num, den, None, k);
        assert_eq!(f1, want_fold_x1);
        let (l2, f2) = run_priority_origin_pipeline(&data, num, den, None, k);
        assert_eq!(f2, want_fold_x1);
        let med_w = median_f64(&[l1.total_ns() as f64 / 1e6, l2.total_ns() as f64 / 1e6]);
        let med_c = median_f64(&[
            l1.total_cpu_ns() as f64 / 1e6,
            l2.total_cpu_ns() as f64 / 1e6,
        ]);
        let early_c = (l2.header_and_rank_cpu_ns
            + l2.serial_huff_entrance_cpu_ns
            + l2.anon_mtf_bind_cpu_ns) as f64
            / 1e6;
        println!(
            "{label:18}: wall={med_w:7.2} ms | cpu={med_c:7.2} ms ({:.3}x Serial_Full) | early_entrance_cpu={early_c:.2} ms ({:.3}x Serial front={ser_front_c:.2} ms)",
            med_c / m_ser_c,
            early_c / ser_front_c
        );
        println!(
            "  cpu_stages (ms): hdr+rank={:.2}, serial_huff_scan={:.2}, anon_mtf_bind={:.2}, lf+psi+rle1={:.2}, early_pieces={:.2}, late_relocate+gf2+fold={:.2}",
            l2.header_and_rank_cpu_ns as f64 / 1e6,
            l2.serial_huff_entrance_cpu_ns as f64 / 1e6,
            l2.anon_mtf_bind_cpu_ns as f64 / 1e6,
            l2.vertex_rle1_chain_cpu_ns as f64 / 1e6,
            l2.early_piece_build_cpu_ns as f64 / 1e6,
            l2.late_relocate_crc_cpu_ns as f64 / 1e6,
        );
        println!(
            "  obligations: sels={}/{} early={} | payload_bits={}/{} ({:.2}%) | disjoint_early_regions={} | anon_entrance={} B | late_mtf_shifts={} | pieces_ge32={} ({} raw B, {:.2}%) | primary_attached={} B | total_pieces={} | rle1_cands={} accepted={}",
            l2.used_selectors,
            l2.total_selectors,
            l2.early_selectors,
            l2.early_payload_bits,
            l2.total_payload_bits,
            100.0 * l2.early_payload_bits as f64 / l2.total_payload_bits as f64,
            l2.disjoint_early_regions,
            l2.anonymous_entrance_bytes,
            l2.late_mtf_shift_bytes,
            l2.early_pieces_ge32,
            l2.early_raw_bytes_ge32,
            100.0 * l2.early_raw_bytes_ge32 as f64 / 209_706_557.0,
            l2.primary_attached_bytes,
            l2.total_pieces,
            l2.vertex_count_candidates,
            l2.vertex_count_accepted,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::priority_origin::{compute_vertex_rle1_accepted, FoldCarry};
    use mibz2::ErrorKind;

    /// Build exact synthetic BWT (L, orig_ptr, Runs records) from any pre-RLE1 string `pre`.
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

    fn is_single_cycle(psi: &[u32], orig_ptr: usize) -> bool {
        let n = psi.len();
        if n == 0 || orig_ptr >= n {
            return false;
        }
        let mut cur = orig_ptr;
        for step in 1..=n {
            cur = psi[cur] as usize;
            if cur == orig_ptr {
                return step == n;
            }
        }
        false
    }

    fn vertex_rle1_decode(l: &[u8], orig_ptr: usize) -> Option<Result<Vec<u8>, ErrorKind>> {
        let n = l.len();
        if n == 0 || orig_ptr >= n {
            return Some(Err(ErrorKind::BadOrigPtr));
        }
        let mut counts = [0u32; 256];
        for &b in l {
            counts[b as usize] += 1;
        }
        let mut first = [0u32; 256];
        let mut sum = 0u32;
        for a in 0..256 {
            first[a] = sum;
            sum += counts[a];
        }
        let mut cur_c = first;
        let mut lf = vec![0u32; n];
        for i in 0..n {
            let a = l[i] as usize;
            lf[i] = cur_c[a];
            cur_c[a] += 1;
        }
        let mut f_col = vec![0u8; n];
        for a in 0..256 {
            let s = first[a] as usize;
            let e = s + counts[a] as usize;
            f_col[s..e].fill(a as u8);
        }
        let mut psi = vec![0u32; n];
        for (x, &u) in lf.iter().enumerate() {
            psi[u as usize] = x as u32;
        }
        if !is_single_cycle(&psi, orig_ptr) {
            return None; // Periodic/multi-cycle block: same vertex repeats with differing RLE1 roles
        }
        let (acc, _) = match compute_vertex_rle1_accepted(l, &counts, &first, &lf, &psi, orig_ptr) {
            Ok(v) => v,
            Err(e) => return Some(Err(e)),
        };
        let mut is_acc = vec![false; n];
        for &y in &acc {
            is_acc[y as usize] = true;
        }
        let mut out = Vec::new();
        let mut cur = orig_ptr;
        for _ in 0..n {
            if is_acc[cur] {
                let cnt = f_col[cur] as usize;
                out.resize(out.len() + cnt, l[cur]);
            } else {
                out.push(f_col[cur]);
            }
            cur = psi[cur] as usize;
        }
        Some(Ok(out))
    }

    #[test]
    fn synthetic_edge_irregular_and_rle1_parity() {
        let k = Kernels::detect();
        let cases: Vec<Vec<u8>> = vec![
            vec![b'x'],
            b"ab".to_vec(),
            b"abababababababab".to_vec(),
            b"aaaa\x00".to_vec(),
            b"aaaa\x01".to_vec(),
            b"aaaa\xff".to_vec(),
            b"aaaa\x00aaaa\x05bbbb\x00c".to_vec(),
            b"aaaaaaaa\x03".to_vec(),
            b"aaaaaaaaaa".to_vec(), // 10 'a's: periodic (monochromatic), valid 2 counts of 'a'
            (0..=255u8).collect(),
            b"the quick brown fox jumps over the lazy dog! ".repeat(40),
            {
                // Irregular pseudo-random block where OpenCells declines
                let mut v = Vec::new();
                for i in 0..6000u32 {
                    v.push(((i.wrapping_mul(1664525).wrapping_add(1013904223)) >> 24) as u8);
                }
                v
            },
            {
                // Thick runs + embedded aaaa\x00 and aaaa\x0a + long excursion > 200B
                let mut v = b"{\"claims\":{\"P31\":[{\"mainsnak\":{\"snaktype\":\"value\",\"datavalue\":{\"value\":\"Q42\"}}}]}}".repeat(60);
                v.extend_from_slice(b"zzzz\x00");
                v.extend_from_slice(&b"{\"claims\":{\"P31\":[{\"mainsnak\":{\"snaktype\":\"value\",\"datavalue\":{\"value\":\"Q42\"}}}]}}".repeat(30));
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

            let mut counts = [0u32; 256];
            for &b in &l {
                counts[b as usize] += 1;
            }
            let lap = Lap::from_column(&l, counts, orig_ptr as usize);
            assert_eq!(lap.bytes, *pre, "lap mismatch on case {ci}");

            // IB_std
            let ib_std = InlineProgram::from_lap(&lap, 8, 8, crc);
            let mut got = Vec::new();
            ib_std.eval_into(&mut got, 0);
            assert_eq!(got, want, "IB_std mismatch on case {ci}");

            // IB_pair32 & IB_pair32_fast
            let ib_pair = Pair32Program::from_lap(&lap, 8, 8, crc);
            got.clear();
            ib_pair.eval_into(&mut got, 0);
            assert_eq!(got, want, "IB_pair32 mismatch on case {ci}");
            got.clear();
            ib_pair.eval_into_fast(&mut got, 0);
            assert_eq!(got, want, "IB_pair32_fast mismatch on case {ci}");

            // IB_pair32_256
            let ib_pair256 = Pair32BigProgram::from_lap(&lap, 8, 8, crc);
            got.clear();
            ib_pair256.eval_into(&mut got, 0);
            assert_eq!(got, want, "IB_pair32_256 mismatch on case {ci}");

            // IB_fused32
            let ib_fused = Fused32Program::from_lap(&lap, 8, 8, crc);
            got.clear();
            ib_fused.eval_into(&mut got, 0);
            assert_eq!(got, want, "IB_fused32 mismatch on case {ci}");

            // IB_run (h=8 and h=16) & IB_run_direct (h=8 and h=16)
            for &h in &[8u32, 16u32] {
                rx.build_from_runs(&recs, pre.len(), orig_ptr, h, 8, crc)
                    .unwrap();
                got.clear();
                rx.prog.eval_into(&mut got, 0);
                assert_eq!(got, want, "IB_run(h={h}) mismatch on case {ci}");

                rx.decode_direct_from_runs(&recs, pre.len(), orig_ptr, h, 8, &mut got, false)
                    .unwrap();
                assert_eq!(got, want, "IB_run_direct(h={h}) mismatch on case {ci}");
            }

            // Vertex-local RLE1 (Part B) on every single-cycle (primitive) case
            if let Some(res) = vertex_rle1_decode(&l, orig_ptr as usize) {
                let got_v = res.unwrap();
                assert_eq!(got_v, want, "vertex_rle1 mismatch on case {ci}");
            }
        }
    }

    #[test]
    fn exhaustive_binary_rle1_and_run_unfinished_parity() {
        let k = Kernels::detect();
        let mut rx = RunExchangeScratch::default();
        let mut got_dir = Vec::new();
        let mut want = Vec::new();
        let mut checked = 0usize;
        let mut primitive_checked = 0usize;
        let mut unfinished = 0usize;
        // All binary words n = 1..=10 over {0x00, 0x01} (2,046 words; covers count=0, count=1,
        // overlapping runs, cyclic wrap-around, periodic blocks, and RunUnfinished at every position).
        for n in 1..=10usize {
            for mask in 0..(1usize << n) {
                let mut pre = Vec::with_capacity(n);
                for bit in 0..n {
                    pre.push(((mask >> bit) & 1) as u8);
                }
                want.clear();
                let ref_res = mibz2::rle::unrle(&pre, &mut want, k);
                let (l, orig_ptr, recs) = bwt_encode(&pre);
                let dir_res =
                    rx.decode_direct_from_runs(&recs, n, orig_ptr, 8, 8, &mut got_dir, false);
                let vr_opt = vertex_rle1_decode(&l, orig_ptr as usize);
                match ref_res {
                    Ok(()) => {
                        assert!(dir_res.is_ok(), "IB_run_direct false err on {pre:?}");
                        assert_eq!(got_dir, want, "IB_run_direct mismatch on {pre:?}");
                        if let Some(vr_res) = vr_opt {
                            primitive_checked += 1;
                            let got_v = vr_res.expect("vertex_rle1 false err");
                            assert_eq!(got_v, want, "vertex_rle1 mismatch on {pre:?}");
                        }
                    }
                    Err(e) => {
                        unfinished += 1;
                        assert_eq!(
                            dir_res.unwrap_err(),
                            e,
                            "IB_run_direct err mismatch on {pre:?}"
                        );
                        if let Some(vr_res) = vr_opt {
                            primitive_checked += 1;
                            assert_eq!(
                                vr_res.unwrap_err(),
                                e,
                                "vertex_rle1 err mismatch on {pre:?}"
                            );
                        }
                    }
                }
                checked += 1;
            }
        }
        assert_eq!(checked, 2046);
        assert!(primitive_checked > 1900);
        assert!(unfinished > 0);
    }

    #[test]
    fn malformed_input_and_fold_carry_parity() {
        let mut rx = RunExchangeScratch::default();
        let mut out = Vec::new();
        // Empty / BadOrigPtr
        assert_eq!(
            rx.build_from_runs(&[], 0, 0, 8, 8, 0).unwrap_err(),
            ErrorKind::BadOrigPtr
        );
        assert_eq!(
            rx.decode_direct_from_runs(&[], 0, 0, 8, 8, &mut out, false)
                .unwrap_err(),
            ErrorKind::BadOrigPtr
        );
        assert_eq!(
            rx.build_from_runs(&[(b'a' as u16) << 8 | 1], 1, 1, 8, 8, 0)
                .unwrap_err(),
            ErrorKind::BadOrigPtr
        );
        // RunUnfinished: 4, 9, and suffix aaaa
        for bad_pre in [
            b"aaaa".as_slice(),
            b"helloaaaa".as_slice(),
            b"aaaaaaaaa".as_slice(),
        ] {
            let (l, orig_ptr, recs) = bwt_encode(bad_pre);
            assert_eq!(
                rx.build_from_runs(&recs, bad_pre.len(), orig_ptr, 8, 8, 0)
                    .unwrap_err(),
                ErrorKind::RunUnfinished
            );
            assert_eq!(
                rx.decode_direct_from_runs(&recs, bad_pre.len(), orig_ptr, 8, 8, &mut out, false)
                    .unwrap_err(),
                ErrorKind::RunUnfinished
            );
            if let Some(vr) = vertex_rle1_decode(&l, orig_ptr as usize) {
                assert_eq!(vr.unwrap_err(), ErrorKind::RunUnfinished);
            }
        }

        // FoldCarry exactness across arbitrary slice splits (lengths 0..=19)
        let buf: Vec<u8> = (0..1234).map(|i| ((i * 73 + 19) & 0xFF) as u8).collect();
        let want_fold = fold_u64(0, &buf);
        for step in [1usize, 2, 3, 5, 7, 8, 9, 13, 17, 19, 64] {
            let mut fc = FoldCarry::default();
            let mut pos = 0;
            let mut s = step;
            while pos < buf.len() {
                let end = (pos + s).min(buf.len());
                fc.push(&buf[pos..end]);
                pos = end;
                s = (s % 19) + 1;
            }
            assert_eq!(
                fc.finish_block(),
                want_fold,
                "FoldCarry mismatch for step {step}"
            );
        }
    }
}
