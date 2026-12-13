#![forbid(unsafe_code)]

mod counts;
mod crc_combine;
mod csrf;
mod direct_island;

use counts::{CountCandidate, CountFinder};
use crc_combine::{fold_contiguous, CarryFold};
use csrf::{BlockPhaseTimings, CsrfWorker};
use direct_island::{analyze_block_anatomy, eval_island_cursor, BlockAnatomy};
use mibz2::{
    bits::Bits,
    block::{read_item, Item, Symbols},
    bwt::{InverseBwt, OpenCells, Segmented},
    crc, mtf, rle, runs, Kernels,
};
use std::{
    fs::File,
    io::{BufWriter, Write},
    sync::mpsc::sync_channel,
    time::{Duration, Instant},
};

struct BlockRaw {
    syms: Symbols,
    stream_end_crc: Option<u32>,
}

fn scan_all_blocks(data: &[u8]) -> (Vec<BlockRaw>, Duration) {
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
                    blocks.push(BlockRaw {
                        syms: b,
                        stream_end_crc: None,
                    });
                }
                Item::End(stream_crc) => {
                    blocks.last_mut().unwrap().stream_end_crc = Some(stream_crc);
                    break;
                }
            }
        }
        assert!(!br.overran());
        pos = br.bit_pos().div_ceil(8) as usize;
    }
    (blocks, t0.elapsed())
}

#[derive(Clone)]
struct RefIslandBlock {
    pool: Vec<u8>,
    ops: Vec<u32>,
    stops: Vec<(u32, u32)>,
    raw_n: usize,
    crc: u32,
    stream_end_crc: Option<u32>,
}

fn run_adversarial_block_tests(k: Kernels) {
    // Construct a 6,000-byte adversarial block with dense overlapping `aaaaa`, `aaaabbbb`,
    // `aaaabbbbb`, count=0, count=255, and repeated thick motifs so Open admits it too!
    let mut text = Vec::new();
    let motif = b"{\"id\":\"Q42\",\"type\":\"item\",\"claims\":{\"P31\":[]}}\n";
    for i in 0..80 {
        text.extend_from_slice(motif);
        match i % 6 {
            0 => text.extend_from_slice(&[b'A', b'A', b'A', b'A', 0]), // zero count
            1 => text.extend_from_slice(&[b'B', b'B', b'B', b'B', 255]), // max count
            2 => text.extend_from_slice(&[b'C', b'C', b'C', b'C', b'C', b'x']), // aaaaa overlap
            3 => text.extend_from_slice(&[b'D', b'D', b'D', b'D', b'E', b'E', b'E', b'E', b'z']), // aaaabbbb overlap
            4 => text.extend_from_slice(&[b'F', b'F', b'F', b'F', b'G', b'G', b'G', b'G', b'G', 3]), // aaaabbbbb + count
            _ => text.extend_from_slice(&[b'H', b'H', b'H', b'H', 4]),
        }
    }
    // Append a trailing normal byte (valid) and also test a truncated-tail variant!
    for truncated in [false, true] {
        let mut t = text.clone();
        if truncated {
            t.extend_from_slice(b"ZZZZ");
        }
        let n = t.len();
        let mut rots: Vec<usize> = (0..n).collect();
        rots.sort_by(|&a, &b| {
            for off in 0..n {
                let ca = t[(a + off) % n];
                let cb = t[(b + off) % n];
                if ca != cb {
                    return ca.cmp(&cb);
                }
            }
            a.cmp(&b)
        });
        let mut l = Vec::with_capacity(n);
        let mut counts = [0u32; 256];
        let mut orig_ptr = 0u32;
        for (row, &rot) in rots.iter().enumerate() {
            if rot == 0 {
                orig_ptr = row as u32;
            }
            let b = t[(rot + n - 1) % n];
            l.push(b);
            counts[b as usize] += 1;
        }
        let mut records = Vec::new();
        let mut i = 0;
        while i < n {
            let b = l[i];
            let mut j = i + 1;
            while j < n && l[j] == b {
                j += 1;
            }
            let mut left = j - i;
            while left > 0 {
                let chunk = left.min(127);
                records.push((u16::from(b) << 8) | (chunk as u16));
                left -= chunk;
            }
            i = j;
        }
        let mut finder = CountFinder::new();
        let mut cands = Vec::new();
        finder.find_from_records(&records, &mut cands);

        let mut worker = CsrfWorker::default();
        if truncated {
            for force_open in [false, true] {
                let res = worker.decode_from_runs(
                    &records,
                    &counts,
                    n as u32,
                    orig_ptr,
                    0,
                    &cands,
                    k,
                    force_open,
                );
                assert_eq!(res.unwrap_err(), csrf::CsrfError::TruncatedRle1);
            }
        } else {
            let mut ref_out = Vec::new();
            rle::unrle(&t, &mut ref_out, k).unwrap();
            let ref_crc = crc::crc32(&ref_out, k);
            let ref_fold = fold_contiguous(0, &ref_out);
            for force_open in [false, true] {
                let (exp, tm) = worker
                    .decode_from_runs(
                        &records,
                        &counts,
                        n as u32,
                        orig_ptr,
                        ref_crc,
                        &cands,
                        k,
                        force_open,
                    )
                    .unwrap();
                assert_eq!(exp, ref_out.len());
                assert!(tm.accepted_counts > 50 && tm.suppressed_counts > 20);
                assert_eq!(worker.deliver_slice_fold(0), ref_fold);
                worker.scatter_contiguous(exp);
                assert_eq!(worker.contig_out, ref_out);
            }
        }
    }
    println!("ADVERSARIAL_BLOCK_TESTS PASS: valid + truncated-tail Open & Non-Open exact");
}

fn median_ms(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.total_cmp(b));
    vals[vals.len() / 2]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("all");
    let corpus_path = args
        .get(2)
        .map(|s| s.as_str())
        .unwrap_or("corpora/wikidata.bz2");
    let out_dir = args
        .get(3)
        .map(|s| s.as_str())
        .unwrap_or("research/composition-probes/count-seam-relative-fragments");

    let k = Kernels::detect();
    println!("Kernels: avx2={} clmul={}", k.avx2(), k.clmul());

    if mode == "test" || mode == "all" {
        crc_combine::self_test(k);
        println!("CRC_COMBINE_SELF_TEST PASS");
        direct_island::verify_direct_count_seam_exhaustive(k);
        run_adversarial_block_tests(k);
        if mode == "test" {
            return;
        }
    }

    let data = std::fs::read(corpus_path).expect("read corpus");
    let ref_decoded = mibz2::decode(&data).expect("mibz2::decode oracle");
    assert_eq!(ref_decoded.len(), 209_700_196);
    let (blocks, scan_dur) = scan_all_blocks(&data);
    assert_eq!(blocks.len(), 431);
    println!(
        "Loaded {} ({} B compressed, {} blocks, {} B decoded); scan={:.2} ms",
        corpus_path,
        data.len(),
        blocks.len(),
        ref_decoded.len(),
        scan_dur.as_secs_f64() * 1e3
    );

    // Reference per-block fold and x4 fold check.
    let mut ref_x1_fold = 0u64;
    let mut ref_block_slices = Vec::with_capacity(blocks.len());
    {
        let mut open = OpenCells::default();
        let mut r = runs::Runs::default();
        let mut ll = Vec::new();
        let mut pre = Vec::new();
        let mut out = Vec::new();
        let mut off = 0usize;
        let mut combined = 0u32;
        for blk in &blocks {
            pre.clear();
            out.clear();
            let b = &blk.syms;
            if runs::takes_runs(b) {
                let n = runs::front(b, &mut r, k).unwrap();
                open.invert_runs(&r, n, b.orig_ptr, &mut pre, k);
            } else {
                let mut c = [0u32; 256];
                mtf::mtf(b, &mut ll, &mut c, k).unwrap();
                open.invert(&ll, &c, b.orig_ptr, &mut pre);
            }
            rle::unrle(&pre, &mut out, k).unwrap();
            assert_eq!(crc::crc32(&out, k), b.crc);
            combined = combined.rotate_left(1) ^ b.crc;
            if let Some(end) = blk.stream_end_crc {
                assert_eq!(combined, end);
                combined = 0;
            }
            assert_eq!(&out[..], &ref_decoded[off..off + out.len()]);
            ref_x1_fold = fold_contiguous(ref_x1_fold, &out);
            ref_block_slices.push((off, out.len()));
            off += out.len();
        }
        assert_eq!(off, ref_decoded.len());
        assert_eq!(combined, 0);
        // Check x4 fold matches island-loans-i9 frozen oracle!
        let ref_x4_fold = ref_x1_fold.wrapping_mul(4);
        assert_eq!(ref_x4_fold, 2207528678264994632);
        println!(
            "ORACLE PARITY PASS: x1_fold={} x4_fold={} (matches PR #3053)",
            ref_x1_fold, ref_x4_fold
        );
    }

    // === PART 1: CONSTRUCTIVE ANATOMY + FULL PARITY OF ALL 5 ARMS ===
    let mut ref_island_blocks = Vec::with_capacity(blocks.len());
    let mut anatomies = Vec::with_capacity(blocks.len());
    let (mut ref_d_mtf, mut ref_d_lap, mut ref_d_tape, mut ref_d_cls) = (
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
        Duration::ZERO,
    );
    let mut total_diag_runs = 0usize;
    let mut total_records = 0usize;
    let mut zero_cand_blocks = 0usize;
    let mut open_blocks = 0usize;
    let mut non_open_blocks = 0usize;

    {
        let mut r = runs::Runs::default();
        let mut finder = CountFinder::new();
        let mut worker = CsrfWorker::default();
        let mut cands: Vec<CountCandidate> = Vec::new();
        let mut ll = Vec::new();
        let mut csrf_slice_fold = 0u64;
        let mut csrf_contig_fold = 0u64;
        let mut slab_tape_fold = 0u64;
        let mut slab_pool = Vec::new();
        let mut slab_ops = Vec::new();
        let mut slab_stops = Vec::new();
        let mut slab_eval_out = Vec::new();
        let mut total_slab_tape_bytes = 0usize;
        let mut total_slab_pool_bytes = 0usize;
        let mut total_slab_ops_count = 0usize;
        let mut max_segs = 0usize;
        let mut total_segs = 0usize;
        let mut total_pieces = 0usize;
        let mut total_ambig = 0usize;
        let mut total_suppressed = 0usize;
        let mut total_accepted = 0usize;

        for (bi, blk) in blocks.iter().enumerate() {
            let (exp_off, exp_len_ref) = ref_block_slices[bi];
            let expected_bytes = &ref_decoded[exp_off..exp_off + exp_len_ref];

            // 1. Acquire sparse counts + CSRF-v2 decode & verify byte-for-byte!
            let (used_open, cand_count) = if runs::takes_runs(&blk.syms) {
                let n = runs::front(&blk.syms, &mut r, k).unwrap();
                let recs = r.records();
                total_records += recs.len();
                let (counts, n2, diag_r) = finder.find_from_records(recs, &mut cands);
                assert_eq!(n2 as usize, n);
                total_diag_runs += diag_r;
                if cands.is_empty() {
                    zero_cand_blocks += 1;
                }
                let (exp_len, tm) = worker
                    .decode_from_runs(
                        recs,
                        &counts,
                        n as u32,
                        blk.syms.orig_ptr,
                        blk.syms.crc,
                        &cands,
                        k,
                        false,
                    )
                    .unwrap_or_else(|e| panic!("CSRF failed on block {bi}: {e:?}"));
                assert_eq!(exp_len, exp_len_ref, "block {bi} expanded len");
                csrf_slice_fold = worker.deliver_slice_fold(csrf_slice_fold);
                worker.scatter_contiguous(exp_len);
                assert_eq!(&worker.contig_out[..], expected_bytes, "block {bi} CSRF byte mismatch");
                csrf_contig_fold = worker.deliver_contig_fold(csrf_contig_fold);

                max_segs = max_segs.max(tm.num_segments);
                total_segs += tm.num_segments;
                total_pieces += tm.num_pieces;
                total_ambig += tm.ambig_seam_counts;
                total_accepted += tm.accepted_counts;
                total_suppressed += tm.suppressed_counts;

                // Also verify DIRECT-SLAB-TAPE parity on Open blocks (and CSRF-fallback on non-Open).
                if let Some(_) = worker
                    .build_open_and_slab_tape(
                        recs,
                        &counts,
                        n as u32,
                        blk.syms.orig_ptr,
                        &cands,
                        &mut slab_pool,
                        &mut slab_ops,
                        &mut slab_stops,
                    )
                    .unwrap()
                {
                    eval_island_cursor(&slab_pool, &slab_ops, &slab_stops, n, &mut slab_eval_out);
                    assert_eq!(&slab_eval_out[..], expected_bytes, "block {bi} DIRECT-SLAB-TAPE mismatch");
                    assert_eq!(crc::crc32(&slab_eval_out, k), blk.syms.crc);
                    slab_tape_fold = fold_contiguous(slab_tape_fold, &slab_eval_out);
                    total_slab_pool_bytes += slab_pool.len();
                    total_slab_ops_count += slab_ops.len();
                    total_slab_tape_bytes +=
                        slab_pool.len() + 4 * slab_ops.len() + 8 * slab_stops.len();
                } else {
                    slab_tape_fold = fold_contiguous(slab_tape_fold, &worker.contig_out);
                }

                if tm.used_open {
                    open_blocks += 1;
                } else {
                    non_open_blocks += 1;
                }
                (tm.used_open, cands.len())
            } else {
                let mut counts = [0u32; 256];
                mtf::mtf(&blk.syms, &mut ll, &mut counts, k).unwrap();
                finder.find_from_column(&ll, &counts, &mut cands);
                if cands.is_empty() {
                    zero_cand_blocks += 1;
                }
                let (exp_len, tm) = worker
                    .decode_from_column(
                        &ll,
                        &counts,
                        blk.syms.orig_ptr,
                        blk.syms.crc,
                        &cands,
                        k,
                    )
                    .unwrap_or_else(|e| panic!("CSRF column failed on block {bi}: {e:?}"));
                assert_eq!(exp_len, exp_len_ref);
                csrf_slice_fold = worker.deliver_slice_fold(csrf_slice_fold);
                worker.scatter_contiguous(exp_len);
                assert_eq!(&worker.contig_out[..], expected_bytes);
                csrf_contig_fold = worker.deliver_contig_fold(csrf_contig_fold);
                slab_tape_fold = fold_contiguous(slab_tape_fold, &worker.contig_out);
                max_segs = max_segs.max(tm.num_segments);
                total_segs += tm.num_segments;
                total_pieces += tm.num_pieces;
                total_ambig += tm.ambig_seam_counts;
                total_accepted += tm.accepted_counts;
                total_suppressed += tm.suppressed_counts;
                non_open_blocks += 1;
                (false, cands.len())
            };

            // 2. Reference island-loans-i9 anatomy & supplied programme build + parity.
            let tm0 = Instant::now();
            let mut c_mtf = [0u32; 256];
            mtf::mtf(&blk.syms, &mut ll, &mut c_mtf, k).unwrap();
            ref_d_mtf += tm0.elapsed();

            let (mut an, pool, ops, stops, d_lap, d_tape, d_cls) = analyze_block_anatomy(
                bi,
                &ll,
                c_mtf,
                blk.syms.orig_ptr as usize,
                used_open,
                cand_count,
            );
            an.expanded_len = exp_len_ref;
            ref_d_lap += d_lap;
            ref_d_tape += d_tape;
            ref_d_cls += d_cls;

            // Verify REF-ISLAND-C byte parity!
            eval_island_cursor(&pool, &ops, &stops, ll.len(), &mut slab_eval_out);
            assert_eq!(&slab_eval_out[..], expected_bytes, "block {bi} REF-ISLAND-C mismatch");
            assert_eq!(crc::crc32(&slab_eval_out, k), blk.syms.crc);

            anatomies.push(an);
            ref_island_blocks.push(RefIslandBlock {
                pool,
                ops,
                stops,
                raw_n: ll.len(),
                crc: blk.syms.crc,
                stream_end_crc: blk.stream_end_crc,
            });
        }

        assert_eq!(csrf_slice_fold, ref_x1_fold);
        assert_eq!(csrf_contig_fold, ref_x1_fold);
        assert_eq!(slab_tape_fold, ref_x1_fold);

        println!(
            "ALL_5_ARMS_PARITY PASS (431/431 blocks, 209,700,196 B): open_blocks={} non_open_blocks={} zero_cand_blocks={} total_segs={} max_segs={} total_pieces={} ambig_seam_counts={} accepted_counts={} suppressed_counts={}",
            open_blocks, non_open_blocks, zero_cand_blocks, total_segs, max_segs, total_pieces, total_ambig, total_accepted, total_suppressed
        );
        println!(
            "DIAG_INDEX_SPARSITY: total_records={} total_diag_runs={} ({:.2}% of records)",
            total_records,
            total_diag_runs,
            100.0 * total_diag_runs as f64 / total_records.max(1) as f64
        );
        println!(
            "DIRECT_SLAB_TAPE (Open blocks): pool={} B, ops={} ({} B), total={} B ({:.2} MiB x1, {:.2} MiB x4)",
            total_slab_pool_bytes,
            total_slab_ops_count,
            4 * total_slab_ops_count,
            total_slab_tape_bytes,
            total_slab_tape_bytes as f64 / (1024.0 * 1024.0),
            4.0 * total_slab_tape_bytes as f64 / (1024.0 * 1024.0),
        );
    }

    // Write anatomy.tsv and print summary.
    {
        let tsv_path = format!("{out_dir}/anatomy.tsv");
        let mut w = BufWriter::new(File::create(&tsv_path).unwrap());
        writeln!(
            w,
            "block\traw_len\texpanded_len\topen_admitted\tlit_bytes\tlit_count\tlit_ops\texc_exp_bytes\texc_uniq_bytes\texc_occ\texc_uniq_cnt\texc_ops\tpool_bytes\ttotal_ops\tcand_counts\tacc_counts"
        )
        .unwrap();
        for a in &anatomies {
            writeln!(
                w,
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                a.block_idx,
                a.raw_len,
                a.expanded_len,
                u8::from(a.open_admitted),
                a.literal_island_bytes,
                a.literal_island_count,
                a.literal_island_ops,
                a.excursion_expanded_bytes,
                a.excursion_unique_bytes,
                a.excursion_occurrences,
                a.excursion_unique_count,
                a.excursion_ops,
                a.pool_bytes,
                a.total_ops,
                a.count_candidates,
                a.accepted_counts
            )
            .unwrap();
        }
        w.flush().unwrap();

        let sum_all = |f: fn(&BlockAnatomy) -> usize| -> usize { anatomies.iter().map(f).sum() };
        let sum_open = |f: fn(&BlockAnatomy) -> usize| -> usize {
            anatomies
                .iter()
                .filter(|a| a.open_admitted)
                .map(f)
                .sum()
        };
        let sum_non = |f: fn(&BlockAnatomy) -> usize| -> usize {
            anatomies
                .iter()
                .filter(|a| !a.open_admitted)
                .map(f)
                .sum()
        };

        let raw_all = sum_all(|a| a.raw_len);
        let lit_all = sum_all(|a| a.literal_island_bytes);
        let exc_exp = sum_all(|a| a.excursion_expanded_bytes);
        let exc_uniq = sum_all(|a| a.excursion_unique_bytes);
        let pool_all = sum_all(|a| a.pool_bytes);
        let ops_all = sum_all(|a| a.total_ops);
        let lit_ops = sum_all(|a| a.literal_island_ops);
        let exc_ops = sum_all(|a| a.excursion_ops);
        let acc_all = sum_all(|a| a.accepted_counts);
        let prog_x1 = pool_all + 4 * ops_all + 8 * acc_all;

        println!("\n=== CONSTRUCTIVE ANATOMY OF island-loans-i9 SUPPLIED PROGRAMME (x1 = 431 blocks) ===");
        println!("Total raw pre-RLE1 bytes:    {:>12} (Open: {:>12} [{:.2}%], Non-Open: {:>10} [{:.2}%])",
            raw_all, sum_open(|a| a.raw_len), 100.0 * sum_open(|a| a.raw_len) as f64 / raw_all as f64,
            sum_non(|a| a.raw_len), 100.0 * sum_non(|a| a.raw_len) as f64 / raw_all as f64);
        println!("Literal island bytes (1x):   {:>12} ({:.2}% of raw text; {:.2}% of pool!)",
            lit_all, 100.0 * lit_all as f64 / raw_all as f64, 100.0 * lit_all as f64 / pool_all as f64);
        println!("Excursion expanded bytes:    {:>12} ({:.2}% of raw text)",
            exc_exp, 100.0 * exc_exp as f64 / raw_all as f64);
        println!("Excursion unique pool bytes: {:>12} ({:.2}% of pool; reuse ratio = {:.2}x!)",
            exc_uniq, 100.0 * exc_uniq as f64 / pool_all as f64, exc_exp as f64 / exc_uniq.max(1) as f64);
        println!("Pool total (incl 32B guard): {:>12} B ({:.2} MiB x1, {:.2} MiB x4)",
            pool_all, pool_all as f64 / 1048576.0, 4.0 * pool_all as f64 / 1048576.0);
        println!("Ops total (4B each):         {:>12} ops = {} B (literal_ops={} [{:.1}%], exc_ops={} [{:.1}%])",
            ops_all, 4 * ops_all, lit_ops, 100.0 * lit_ops as f64 / ops_all as f64,
            exc_ops, 100.0 * exc_ops as f64 / ops_all as f64);
        println!("Accepted count stops (8B):   {:>12} stops = {} B", acc_all, 8 * acc_all);
        println!("Total programme logical:     {:>12} B ({:.2} MiB x1, {:.2} MiB x4)",
            prog_x1, prog_x1 as f64 / 1048576.0, 4.0 * prog_x1 as f64 / 1048576.0);
        println!("REF-ISLAND-C x1 prep time:   mtf={:.2} ms  dense_lap={:.2} ms  hash_tape={:.2} ms  classify+attach={:.2} ms  TOTAL_PREP={:.2} ms",
            ref_d_mtf.as_secs_f64() * 1e3,
            ref_d_lap.as_secs_f64() * 1e3,
            ref_d_tape.as_secs_f64() * 1e3,
            ref_d_cls.as_secs_f64() * 1e3,
            (ref_d_mtf + ref_d_lap + ref_d_tape + ref_d_cls).as_secs_f64() * 1e3);
    }

    if mode == "anatomy" {
        return;
    }

    fn proc_cpu_ms() -> f64 {
        let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
        if let Some(rparen) = s.rfind(')') {
            let fields: Vec<&str> = s[rparen + 2..].split_whitespace().collect();
            if fields.len() >= 13 {
                let utime: u64 = fields[11].parse().unwrap_or(0);
                let stime: u64 = fields[12].parse().unwrap_or(0);
                return (utime + stime) as f64 * 10.0; // USER_HZ = 100 -> 10 ms/tick
            }
        }
        0.0
    }

    // === PART 2: COMPLETE ACQUISITION-TO-DELIVERY COST LEDGER (1T, 1 warmup + 5 rounds) ===
    const ROUNDS: usize = 5;
    println!("\n=== PART 2: COMPLETE ACQUISITION-TO-DELIVERY LEDGER (1-Thread, 431 blocks, 209.7 MB, warmup+5 rounds) ===");

    let mut base_open_total = Vec::new();
    let mut base_open_cpu = Vec::new();
    let mut base_open_mtf = Vec::new();
    let mut base_open_inv = Vec::new();
    let mut base_open_rle = Vec::new();
    let mut base_open_crc = Vec::new();
    let mut base_open_fold = Vec::new();

    let mut base_seg_total = Vec::new();
    let mut base_seg_cpu = Vec::new();

    let mut ref_eval_total = Vec::new();
    let mut ref_eval_cpu = Vec::new();
    let mut ref_eval_cursor = Vec::new();
    let mut ref_eval_crc = Vec::new();
    let mut ref_eval_fold = Vec::new();

    let mut csrf_mtf_v = Vec::new();
    let mut csrf_cnt_v = Vec::new();
    let mut csrf_bld_v = Vec::new();
    let mut csrf_emit_v = Vec::new();
    let mut csrf_stl_v = Vec::new();
    let mut csrf_slice_del_v = Vec::new();
    let mut csrf_scatter_v = Vec::new();
    let mut csrf_contig_del_v = Vec::new();
    let mut csrf_slice_tot_v = Vec::new();
    let mut csrf_contig_tot_v = Vec::new();
    let mut csrf_slice_cpu = Vec::new();
    let mut csrf_contig_cpu = Vec::new();

    let mut slab_total_v = Vec::new();
    let mut slab_cpu_v = Vec::new();
    let mut slab_tape_v = Vec::new();
    let mut slab_eval_v = Vec::new();
    let mut slab_crc_v = Vec::new();
    let mut slab_fold_v = Vec::new();

    let mut open_inv = OpenCells::default();
    let mut seg_inv = Segmented::default();
    let mut r_buf = runs::Runs::default();
    let mut ll_buf = Vec::new();
    let mut pre_buf = Vec::new();
    let mut out_buf = Vec::new();
    let mut finder = CountFinder::new();
    let mut worker = CsrfWorker::default();
    let mut cands = Vec::new();
    let mut slab_pool = Vec::new();
    let mut slab_ops = Vec::new();
    let mut slab_stops = Vec::new();

    for round in 0..=ROUNDS {
        // 1. BASE-OPEN (shipped mibz2 OpenCells + unrle + crc32 + fold)
        {
            let (mut d_mtf, mut d_inv, mut d_rle, mut d_crc, mut d_fold) = (
                Duration::ZERO,
                Duration::ZERO,
                Duration::ZERO,
                Duration::ZERO,
                Duration::ZERO,
            );
            let mut fold = 0u64;
            let c0 = proc_cpu_ms();
            let t_all = Instant::now();
            for blk in &blocks {
                pre_buf.clear();
                out_buf.clear();
                let t0 = Instant::now();
                let took_runs = runs::takes_runs(&blk.syms);
                let mut n_runs = 0usize;
                let mut c_mtf = [0u32; 256];
                if took_runs {
                    n_runs = runs::front(&blk.syms, &mut r_buf, k).unwrap();
                } else {
                    mtf::mtf(&blk.syms, &mut ll_buf, &mut c_mtf, k).unwrap();
                }
                d_mtf += t0.elapsed();

                let t1 = Instant::now();
                if took_runs {
                    open_inv.invert_runs(&r_buf, n_runs, blk.syms.orig_ptr, &mut pre_buf, k);
                } else {
                    open_inv.invert(&ll_buf, &c_mtf, blk.syms.orig_ptr, &mut pre_buf);
                }
                d_inv += t1.elapsed();

                let t2 = Instant::now();
                rle::unrle(&pre_buf, &mut out_buf, k).unwrap();
                d_rle += t2.elapsed();

                let t3 = Instant::now();
                assert_eq!(crc::crc32(&out_buf, k), blk.syms.crc);
                d_crc += t3.elapsed();

                let t4 = Instant::now();
                fold = fold_contiguous(fold, std::hint::black_box(&out_buf));
                d_fold += t4.elapsed();
            }
            let d_all = t_all.elapsed();
            let d_cpu = proc_cpu_ms() - c0;
            assert_eq!(fold, ref_x1_fold);
            if round > 0 {
                base_open_total.push(d_all.as_secs_f64() * 1e3);
                base_open_cpu.push(d_cpu);
                base_open_mtf.push(d_mtf.as_secs_f64() * 1e3);
                base_open_inv.push(d_inv.as_secs_f64() * 1e3);
                base_open_rle.push(d_rle.as_secs_f64() * 1e3);
                base_open_crc.push(d_crc.as_secs_f64() * 1e3);
                base_open_fold.push(d_fold.as_secs_f64() * 1e3);
            }
        }

        // 2. BASE-SEG
        {
            let mut fold = 0u64;
            let c0 = proc_cpu_ms();
            let t_all = Instant::now();
            for blk in &blocks {
                pre_buf.clear();
                out_buf.clear();
                if runs::takes_runs(&blk.syms) {
                    let n = runs::front(&blk.syms, &mut r_buf, k).unwrap();
                    seg_inv.invert_runs(&r_buf, n, blk.syms.orig_ptr, &mut pre_buf, k);
                } else {
                    let mut c = [0u32; 256];
                    mtf::mtf(&blk.syms, &mut ll_buf, &mut c, k).unwrap();
                    seg_inv.invert(&ll_buf, &c, blk.syms.orig_ptr, &mut pre_buf);
                }
                rle::unrle(&pre_buf, &mut out_buf, k).unwrap();
                assert_eq!(crc::crc32(&out_buf, k), blk.syms.crc);
                fold = fold_contiguous(fold, std::hint::black_box(&out_buf));
            }
            let d_all = t_all.elapsed();
            let d_cpu = proc_cpu_ms() - c0;
            assert_eq!(fold, ref_x1_fold);
            if round > 0 {
                base_seg_total.push(d_all.as_secs_f64() * 1e3);
                base_seg_cpu.push(d_cpu);
            }
        }

        // 3. REF-ISLAND-C (supplied evaluation only)
        {
            let (mut d_cur, mut d_crc, mut d_fold) = (Duration::ZERO, Duration::ZERO, Duration::ZERO);
            let mut fold = 0u64;
            let c0 = proc_cpu_ms();
            let t_all = Instant::now();
            for rb in &ref_island_blocks {
                let t0 = Instant::now();
                eval_island_cursor(&rb.pool, &rb.ops, &rb.stops, rb.raw_n, &mut out_buf);
                d_cur += t0.elapsed();

                let t1 = Instant::now();
                assert_eq!(crc::crc32(&out_buf, k), rb.crc);
                d_crc += t1.elapsed();

                let t2 = Instant::now();
                fold = fold_contiguous(fold, std::hint::black_box(&out_buf));
                d_fold += t2.elapsed();
            }
            let d_all = t_all.elapsed();
            let d_cpu = proc_cpu_ms() - c0;
            assert_eq!(fold, ref_x1_fold);
            if round > 0 {
                ref_eval_total.push(d_all.as_secs_f64() * 1e3);
                ref_eval_cpu.push(d_cpu);
                ref_eval_cursor.push(d_cur.as_secs_f64() * 1e3);
                ref_eval_crc.push(d_crc.as_secs_f64() * 1e3);
                ref_eval_fold.push(d_fold.as_secs_f64() * 1e3);
            }
        }

        // 4a. CSRF-SLICE standalone pass (clean CPU time!)
        {
            let (mut d_mtf, mut d_cnt, mut d_bld, mut d_emit, mut d_stl, mut d_sdel) = (
                Duration::ZERO,
                Duration::ZERO,
                Duration::ZERO,
                Duration::ZERO,
                Duration::ZERO,
                Duration::ZERO,
            );
            let mut s_fold = 0u64;
            let c0 = proc_cpu_ms();
            let t_all = Instant::now();
            for blk in &blocks {
                let t0 = Instant::now();
                let took_runs = runs::takes_runs(&blk.syms);
                let mut n_runs = 0usize;
                let mut c_mtf = [0u32; 256];
                if took_runs {
                    n_runs = runs::front(&blk.syms, &mut r_buf, k).unwrap();
                } else {
                    mtf::mtf(&blk.syms, &mut ll_buf, &mut c_mtf, k).unwrap();
                }
                d_mtf += t0.elapsed();

                let (_exp_len, tm): (usize, BlockPhaseTimings) = if took_runs {
                    let t1 = Instant::now();
                    let recs = r_buf.records();
                    let (counts, n2, _) = finder.find_from_records(recs, &mut cands);
                    d_cnt += t1.elapsed();
                    debug_assert_eq!(n2 as usize, n_runs);
                    worker
                        .decode_from_runs(
                            recs,
                            &counts,
                            n2,
                            blk.syms.orig_ptr,
                            blk.syms.crc,
                            &cands,
                            k,
                            false,
                        )
                        .unwrap()
                } else {
                    let t1 = Instant::now();
                    finder.find_from_column(&ll_buf, &c_mtf, &mut cands);
                    d_cnt += t1.elapsed();
                    worker
                        .decode_from_column(
                            &ll_buf,
                            &c_mtf,
                            blk.syms.orig_ptr,
                            blk.syms.crc,
                            &cands,
                            k,
                        )
                        .unwrap()
                };
                d_bld += tm.graph_build;
                d_emit += tm.frag_emit_and_crc;
                d_stl += tm.seam_settle;

                let t_sd = Instant::now();
                s_fold = std::hint::black_box(worker.deliver_slice_fold(s_fold));
                d_sdel += t_sd.elapsed();
            }
            let d_all = t_all.elapsed();
            let d_cpu = proc_cpu_ms() - c0;
            assert_eq!(s_fold, ref_x1_fold);
            if round > 0 {
                csrf_mtf_v.push(d_mtf.as_secs_f64() * 1e3);
                csrf_cnt_v.push(d_cnt.as_secs_f64() * 1e3);
                csrf_bld_v.push(d_bld.as_secs_f64() * 1e3);
                csrf_emit_v.push(d_emit.as_secs_f64() * 1e3);
                csrf_stl_v.push(d_stl.as_secs_f64() * 1e3);
                csrf_slice_del_v.push(d_sdel.as_secs_f64() * 1e3);
                csrf_slice_tot_v.push(d_all.as_secs_f64() * 1e3);
                csrf_slice_cpu.push(d_cpu);
            }
        }

        // 4b. CSRF-CONTIG standalone pass (clean CPU time!)
        {
            let (mut d_scat, mut d_cdel) = (Duration::ZERO, Duration::ZERO);
            let mut c_fold = 0u64;
            let c0 = proc_cpu_ms();
            let t_all = Instant::now();
            for blk in &blocks {
                let took_runs = runs::takes_runs(&blk.syms);
                let exp_len = if took_runs {
                    let _n = runs::front(&blk.syms, &mut r_buf, k).unwrap();
                    let recs = r_buf.records();
                    let (counts, n2, _) = finder.find_from_records(recs, &mut cands);
                    worker
                        .decode_from_runs(
                            recs,
                            &counts,
                            n2,
                            blk.syms.orig_ptr,
                            blk.syms.crc,
                            &cands,
                            k,
                            false,
                        )
                        .unwrap()
                        .0
                } else {
                    let mut c_mtf = [0u32; 256];
                    mtf::mtf(&blk.syms, &mut ll_buf, &mut c_mtf, k).unwrap();
                    finder.find_from_column(&ll_buf, &c_mtf, &mut cands);
                    worker
                        .decode_from_column(
                            &ll_buf,
                            &c_mtf,
                            blk.syms.orig_ptr,
                            blk.syms.crc,
                            &cands,
                            k,
                        )
                        .unwrap()
                        .0
                };
                let t_sc = Instant::now();
                worker.scatter_contiguous(exp_len);
                d_scat += t_sc.elapsed();

                let t_cd = Instant::now();
                c_fold = fold_contiguous(c_fold, std::hint::black_box(&worker.contig_out));
                d_cdel += t_cd.elapsed();
            }
            let d_all = t_all.elapsed();
            let d_cpu = proc_cpu_ms() - c0;
            assert_eq!(c_fold, ref_x1_fold);
            if round > 0 {
                csrf_scatter_v.push(d_scat.as_secs_f64() * 1e3);
                csrf_contig_del_v.push(d_cdel.as_secs_f64() * 1e3);
                csrf_contig_tot_v.push(d_all.as_secs_f64() * 1e3);
                csrf_contig_cpu.push(d_cpu);
            }
        }

        // 5. DIRECT-SLAB-TAPE
        {
            let (mut d_tape, mut d_eval, mut d_crc, mut d_fold) = (
                Duration::ZERO,
                Duration::ZERO,
                Duration::ZERO,
                Duration::ZERO,
            );
            let mut fold = 0u64;
            let c0 = proc_cpu_ms();
            let t_all = Instant::now();
            for blk in &blocks {
                if runs::takes_runs(&blk.syms) {
                    let n = runs::front(&blk.syms, &mut r_buf, k).unwrap();
                    let recs = r_buf.records();
                    let (counts, n2, _) = finder.find_from_records(recs, &mut cands);
                    if let Some((_dg, dt)) = worker
                        .build_open_and_slab_tape(
                            recs,
                            &counts,
                            n2,
                            blk.syms.orig_ptr,
                            &cands,
                            &mut slab_pool,
                            &mut slab_ops,
                            &mut slab_stops,
                        )
                        .unwrap()
                    {
                        d_tape += dt;
                        let te = Instant::now();
                        eval_island_cursor(&slab_pool, &slab_ops, &slab_stops, n, &mut out_buf);
                        d_eval += te.elapsed();
                        let tc = Instant::now();
                        assert_eq!(crc::crc32(&out_buf, k), blk.syms.crc);
                        d_crc += tc.elapsed();
                        let tf = Instant::now();
                        fold = fold_contiguous(fold, std::hint::black_box(&out_buf));
                        d_fold += tf.elapsed();
                        continue;
                    }
                    let (exp_len, _) = worker
                        .decode_from_runs(
                            recs,
                            &counts,
                            n2,
                            blk.syms.orig_ptr,
                            blk.syms.crc,
                            &cands,
                            k,
                            false,
                        )
                        .unwrap();
                    worker.scatter_contiguous(exp_len);
                    let tf = Instant::now();
                    fold = fold_contiguous(fold, std::hint::black_box(&worker.contig_out));
                    d_fold += tf.elapsed();
                } else {
                    let mut c_mtf = [0u32; 256];
                    mtf::mtf(&blk.syms, &mut ll_buf, &mut c_mtf, k).unwrap();
                    finder.find_from_column(&ll_buf, &c_mtf, &mut cands);
                    let (exp_len, _) = worker
                        .decode_from_column(
                            &ll_buf,
                            &c_mtf,
                            blk.syms.orig_ptr,
                            blk.syms.crc,
                            &cands,
                            k,
                        )
                        .unwrap();
                    worker.scatter_contiguous(exp_len);
                    let tf = Instant::now();
                    fold = fold_contiguous(fold, std::hint::black_box(&worker.contig_out));
                    d_fold += tf.elapsed();
                }
            }
            let d_all = t_all.elapsed();
            let d_cpu = proc_cpu_ms() - c0;
            assert_eq!(fold, ref_x1_fold);
            if round > 0 {
                slab_total_v.push(d_all.as_secs_f64() * 1e3);
                slab_cpu_v.push(d_cpu);
                slab_tape_v.push(d_tape.as_secs_f64() * 1e3);
                slab_eval_v.push(d_eval.as_secs_f64() * 1e3);
                slab_crc_v.push(d_crc.as_secs_f64() * 1e3);
                slab_fold_v.push(d_fold.as_secs_f64() * 1e3);
            }
        }
    }

    let m_base_tot = median_ms(&mut base_open_total);
    let m_base_cpu = median_ms(&mut base_open_cpu);
    let m_base_mtf = median_ms(&mut base_open_mtf);
    let m_base_inv = median_ms(&mut base_open_inv);
    let m_base_rle = median_ms(&mut base_open_rle);
    let m_base_crc = median_ms(&mut base_open_crc);
    let m_base_fold = median_ms(&mut base_open_fold);
    let m_base_seg = median_ms(&mut base_seg_total);
    let m_base_seg_cpu = median_ms(&mut base_seg_cpu);

    let m_ref_eval = median_ms(&mut ref_eval_total);
    let m_ref_cpu = median_ms(&mut ref_eval_cpu);
    let m_ref_cur = median_ms(&mut ref_eval_cursor);
    let m_ref_crc = median_ms(&mut ref_eval_crc);
    let m_ref_fold = median_ms(&mut ref_eval_fold);
    let ref_prep_ms = (ref_d_mtf + ref_d_lap + ref_d_tape + ref_d_cls).as_secs_f64() * 1e3;

    let m_csrf_mtf = median_ms(&mut csrf_mtf_v);
    let m_csrf_cnt = median_ms(&mut csrf_cnt_v);
    let m_csrf_bld = median_ms(&mut csrf_bld_v);
    let m_csrf_emit = median_ms(&mut csrf_emit_v);
    let m_csrf_stl = median_ms(&mut csrf_stl_v);
    let m_csrf_sdel = median_ms(&mut csrf_slice_del_v);
    let m_csrf_scat = median_ms(&mut csrf_scatter_v);
    let m_csrf_cdel = median_ms(&mut csrf_contig_del_v);
    let m_csrf_slice_tot = median_ms(&mut csrf_slice_tot_v);
    let m_csrf_slice_cpu = median_ms(&mut csrf_slice_cpu);
    let m_csrf_contig_tot = median_ms(&mut csrf_contig_tot_v);
    let m_csrf_contig_cpu = median_ms(&mut csrf_contig_cpu);

    let m_slab_tot = median_ms(&mut slab_total_v);
    let m_slab_cpu = median_ms(&mut slab_cpu_v);
    let m_slab_tape = median_ms(&mut slab_tape_v);
    let m_slab_eval = median_ms(&mut slab_eval_v);
    let m_slab_crc = median_ms(&mut slab_crc_v);
    let m_slab_fold = median_ms(&mut slab_fold_v);

    let scan_ms = scan_dur.as_secs_f64() * 1e3;

    println!("\n--- 1T MEDIAN LEDGER (ms, 431 blocks, 209.7 MB; Huffman scan = {:.2} ms common to all) ---", scan_ms);
    println!(
        "BASE-OPEN        : wall={:7.2} ms  CPU={:7.1} ms | mtf={:5.2} inv={:6.2} unrle={:5.2} crc={:5.2} fold={:5.2}",
        m_base_tot, m_base_cpu, m_base_mtf, m_base_inv, m_base_rle, m_base_crc, m_base_fold
    );
    println!(
        "BASE-SEGMENTED   : wall={:7.2} ms  CPU={:7.1} ms",
        m_base_seg, m_base_seg_cpu
    );
    println!(
        "REF-ISLAND-C     : wall={:7.2} ms  CPU={:7.1} ms | cursor={:5.2} crc={:5.2} fold={:5.2} | PAID_PREP={:7.2} ms",
        m_ref_eval, m_ref_cpu, m_ref_cur, m_ref_crc, m_ref_fold, ref_prep_ms
    );
    println!(
        "CSRF-v2-SLICE    : wall={:7.2} ms  CPU={:7.1} ms | mtf={:5.2} cnt={:5.2} bld={:6.2} emit+crc={:6.2} settle={:4.2} slice_fold={:5.2}",
        m_csrf_slice_tot, m_csrf_slice_cpu, m_csrf_mtf, m_csrf_cnt, m_csrf_bld, m_csrf_emit, m_csrf_stl, m_csrf_sdel
    );
    println!(
        "CSRF-v2-CONTIG   : wall={:7.2} ms  CPU={:7.1} ms | scatter={:5.2} fold={:5.2}",
        m_csrf_contig_tot, m_csrf_contig_cpu, m_csrf_scat, m_csrf_cdel
    );
    println!(
        "DIRECT-SLAB-TAPE : wall={:7.2} ms  CPU={:7.1} ms | tape_walk={:6.2} cursor_eval={:5.2} crc={:5.2} fold={:5.2}",
        m_slab_tot, m_slab_cpu, m_slab_tape, m_slab_eval, m_slab_crc, m_slab_fold
    );

    // === PART 3: 2-THREAD ORDERED-LOAN WORKER POOL COMPARISON (2 loans/worker, 1 ordered reader) ===
    println!("\n=== PART 3: 2-THREAD ORDERED-LOAN PIPELINE (2 workers x 2 reusable loans -> 1 ordered reader, warmup+5 rounds) ===");
    let w_threads = 2usize;

    let mut par_base_ms = Vec::new();
    let mut par_ref_eval_ms = Vec::new();
    let mut par_csrf_slice_ms = Vec::new();
    let mut par_csrf_contig_ms = Vec::new();

    for round in 0..=ROUNDS {
        // 3a. BASE-OPEN 2-worker ordered loans
        {
            let t0 = Instant::now();
            let mut fold = 0u64;
            std::thread::scope(|s| {
                let mut chans = Vec::new();
                for wid in 0..w_threads {
                    let (give, take) = sync_channel::<Vec<u8>>(2);
                    let (send, recv) = sync_channel::<(Vec<u8>, u32, Option<u32>)>(2);
                    give.send(Vec::new()).unwrap();
                    give.send(Vec::new()).unwrap();
                    chans.push((give, recv));
                    let blks = &blocks;
                    s.spawn(move || {
                        let mut inv = OpenCells::default();
                        let mut r = runs::Runs::default();
                        let mut ll = Vec::new();
                        let mut pre = Vec::new();
                        for idx in (wid..blks.len()).step_by(w_threads) {
                            let blk = &blks[idx];
                            let mut loan = take.recv().unwrap();
                            pre.clear();
                            loan.clear();
                            if runs::takes_runs(&blk.syms) {
                                let n = runs::front(&blk.syms, &mut r, k).unwrap();
                                inv.invert_runs(&r, n, blk.syms.orig_ptr, &mut pre, k);
                            } else {
                                let mut c = [0u32; 256];
                                mtf::mtf(&blk.syms, &mut ll, &mut c, k).unwrap();
                                inv.invert(&ll, &c, blk.syms.orig_ptr, &mut pre);
                            }
                            rle::unrle(&pre, &mut loan, k).unwrap();
                            assert_eq!(crc::crc32(&loan, k), blk.syms.crc);
                            send.send((loan, blk.syms.crc, blk.stream_end_crc)).unwrap();
                        }
                    });
                }
                let mut combined = 0u32;
                for idx in 0..blocks.len() {
                    let (give, recv) = &chans[idx % w_threads];
                    let (loan, bcrc, end_crc) = recv.recv().unwrap();
                    combined = combined.rotate_left(1) ^ bcrc;
                    if let Some(e) = end_crc {
                        assert_eq!(combined, e);
                        combined = 0;
                    }
                    fold = fold_contiguous(fold, std::hint::black_box(&loan));
                    let _ = give.send(loan);
                }
                assert_eq!(combined, 0);
            });
            let dur = t0.elapsed();
            assert_eq!(fold, ref_x1_fold);
            if round > 0 {
                par_base_ms.push(dur.as_secs_f64() * 1e3);
            }
        }

        // 3b. REF-ISLAND-C 2-worker supplied evaluation ordered loans
        {
            let t0 = Instant::now();
            let mut fold = 0u64;
            std::thread::scope(|s| {
                let mut chans = Vec::new();
                for wid in 0..w_threads {
                    let (give, take) = sync_channel::<Vec<u8>>(2);
                    let (send, recv) = sync_channel::<(Vec<u8>, u32, Option<u32>)>(2);
                    give.send(Vec::new()).unwrap();
                    give.send(Vec::new()).unwrap();
                    chans.push((give, recv));
                    let rbs = &ref_island_blocks;
                    s.spawn(move || {
                        for idx in (wid..rbs.len()).step_by(w_threads) {
                            let rb = &rbs[idx];
                            let mut loan = take.recv().unwrap();
                            eval_island_cursor(&rb.pool, &rb.ops, &rb.stops, rb.raw_n, &mut loan);
                            assert_eq!(crc::crc32(&loan, k), rb.crc);
                            send.send((loan, rb.crc, rb.stream_end_crc)).unwrap();
                        }
                    });
                }
                let mut combined = 0u32;
                for idx in 0..ref_island_blocks.len() {
                    let (give, recv) = &chans[idx % w_threads];
                    let (loan, bcrc, end_crc) = recv.recv().unwrap();
                    combined = combined.rotate_left(1) ^ bcrc;
                    if let Some(e) = end_crc {
                        assert_eq!(combined, e);
                        combined = 0;
                    }
                    fold = fold_contiguous(fold, std::hint::black_box(&loan));
                    let _ = give.send(loan);
                }
                assert_eq!(combined, 0);
            });
            let dur = t0.elapsed();
            assert_eq!(fold, ref_x1_fold);
            if round > 0 {
                par_ref_eval_ms.push(dur.as_secs_f64() * 1e3);
            }
        }

        // 3c. CSRF-SLICE 2-worker ordered slice-loan delivery (zero-copy!)
        {
            struct SliceLoan {
                frag_bufs: Vec<Vec<u8>>,
                ops: Vec<csrf::DeliveryOp>,
            }
            let t0 = Instant::now();
            let mut fold = 0u64;
            std::thread::scope(|s| {
                let mut chans = Vec::new();
                for wid in 0..w_threads {
                    let (give, take) = sync_channel::<SliceLoan>(2);
                    let (send, recv) = sync_channel::<(SliceLoan, u32, Option<u32>)>(2);
                    for _ in 0..2 {
                        give.send(SliceLoan {
                            frag_bufs: Vec::new(),
                            ops: Vec::new(),
                        })
                        .unwrap();
                    }
                    chans.push((give, recv));
                    let blks = &blocks;
                    s.spawn(move || {
                        let mut r = runs::Runs::default();
                        let mut ll = Vec::new();
                        let mut finder = CountFinder::new();
                        let mut worker = CsrfWorker::default();
                        let mut cands = Vec::new();
                        for idx in (wid..blks.len()).step_by(w_threads) {
                            let blk = &blks[idx];
                            let mut loan = take.recv().unwrap();
                            std::mem::swap(&mut worker.frag_bufs, &mut loan.frag_bufs);
                            std::mem::swap(&mut worker.ops, &mut loan.ops);
                            if runs::takes_runs(&blk.syms) {
                                let _n = runs::front(&blk.syms, &mut r, k).unwrap();
                                let recs = r.records();
                                let (counts, n2, _) = finder.find_from_records(recs, &mut cands);
                                worker
                                    .decode_from_runs(
                                        recs,
                                        &counts,
                                        n2,
                                        blk.syms.orig_ptr,
                                        blk.syms.crc,
                                        &cands,
                                        k,
                                        false,
                                    )
                                    .unwrap();
                            } else {
                                let mut c = [0u32; 256];
                                mtf::mtf(&blk.syms, &mut ll, &mut c, k).unwrap();
                                finder.find_from_column(&ll, &c, &mut cands);
                                worker
                                    .decode_from_column(
                                        &ll,
                                        &c,
                                        blk.syms.orig_ptr,
                                        blk.syms.crc,
                                        &cands,
                                        k,
                                    )
                                    .unwrap();
                            }
                            std::mem::swap(&mut worker.frag_bufs, &mut loan.frag_bufs);
                            std::mem::swap(&mut worker.ops, &mut loan.ops);
                            send.send((loan, blk.syms.crc, blk.stream_end_crc)).unwrap();
                        }
                    });
                }
                let mut combined = 0u32;
                for idx in 0..blocks.len() {
                    let (give, recv) = &chans[idx % w_threads];
                    let (loan, bcrc, end_crc) = recv.recv().unwrap();
                    combined = combined.rotate_left(1) ^ bcrc;
                    if let Some(e) = end_crc {
                        assert_eq!(combined, e);
                        combined = 0;
                    }
                    let mut cf = CarryFold::new(fold);
                    for &op in &loan.ops {
                        match op {
                            csrf::DeliveryOp::Slice { buf_idx, off, len } => {
                                let b = &loan.frag_bufs[buf_idx as usize];
                                let ss = off as usize;
                                cf.push_slice(std::hint::black_box(&b[ss..ss + len as usize]));
                            }
                            csrf::DeliveryOp::Byte(byte) => cf.push_slice(&[byte]),
                            csrf::DeliveryOp::Fill { byte, count } => {
                                cf.push_repeat(byte, count as usize)
                            }
                        }
                    }
                    fold = cf.finish_block();
                    let _ = give.send(loan);
                }
                assert_eq!(combined, 0);
            });
            let dur = t0.elapsed();
            assert_eq!(fold, ref_x1_fold);
            if round > 0 {
                par_csrf_slice_ms.push(dur.as_secs_f64() * 1e3);
            }
        }

        // 3d. CSRF-CONTIG 2-worker ordered contiguous-loan delivery
        {
            let t0 = Instant::now();
            let mut fold = 0u64;
            std::thread::scope(|s| {
                let mut chans = Vec::new();
                for wid in 0..w_threads {
                    let (give, take) = sync_channel::<Vec<u8>>(2);
                    let (send, recv) = sync_channel::<(Vec<u8>, u32, Option<u32>)>(2);
                    give.send(Vec::new()).unwrap();
                    give.send(Vec::new()).unwrap();
                    chans.push((give, recv));
                    let blks = &blocks;
                    s.spawn(move || {
                        let mut r = runs::Runs::default();
                        let mut ll = Vec::new();
                        let mut finder = CountFinder::new();
                        let mut worker = CsrfWorker::default();
                        let mut cands = Vec::new();
                        for idx in (wid..blks.len()).step_by(w_threads) {
                            let blk = &blks[idx];
                            let mut loan = take.recv().unwrap();
                            let exp_len = if runs::takes_runs(&blk.syms) {
                                let _n = runs::front(&blk.syms, &mut r, k).unwrap();
                                let recs = r.records();
                                let (counts, n2, _) = finder.find_from_records(recs, &mut cands);
                                worker
                                    .decode_from_runs(
                                        recs,
                                        &counts,
                                        n2,
                                        blk.syms.orig_ptr,
                                        blk.syms.crc,
                                        &cands,
                                        k,
                                        false,
                                    )
                                    .unwrap()
                                    .0
                            } else {
                                let mut c = [0u32; 256];
                                mtf::mtf(&blk.syms, &mut ll, &mut c, k).unwrap();
                                finder.find_from_column(&ll, &c, &mut cands);
                                worker
                                    .decode_from_column(
                                        &ll,
                                        &c,
                                        blk.syms.orig_ptr,
                                        blk.syms.crc,
                                        &cands,
                                        k,
                                    )
                                    .unwrap()
                                    .0
                            };
                            std::mem::swap(&mut worker.contig_out, &mut loan);
                            worker.scatter_contiguous(exp_len);
                            std::mem::swap(&mut worker.contig_out, &mut loan);
                            send.send((loan, blk.syms.crc, blk.stream_end_crc)).unwrap();
                        }
                    });
                }
                let mut combined = 0u32;
                for idx in 0..blocks.len() {
                    let (give, recv) = &chans[idx % w_threads];
                    let (loan, bcrc, end_crc) = recv.recv().unwrap();
                    combined = combined.rotate_left(1) ^ bcrc;
                    if let Some(e) = end_crc {
                        assert_eq!(combined, e);
                        combined = 0;
                    }
                    fold = fold_contiguous(fold, std::hint::black_box(&loan));
                    let _ = give.send(loan);
                }
                assert_eq!(combined, 0);
            });
            let dur = t0.elapsed();
            assert_eq!(fold, ref_x1_fold);
            if round > 0 {
                par_csrf_contig_ms.push(dur.as_secs_f64() * 1e3);
            }
        }
    }

    println!(
        "2T BASE-OPEN    : median={:7.2} ms (rounds={:?})",
        median_ms(&mut par_base_ms.clone()),
        par_base_ms
            .iter()
            .map(|x| format!("{x:.1}"))
            .collect::<Vec<_>>()
    );
    println!(
        "2T REF-ISLAND-C : median={:7.2} ms (eval-only; rounds={:?})",
        median_ms(&mut par_ref_eval_ms.clone()),
        par_ref_eval_ms
            .iter()
            .map(|x| format!("{x:.1}"))
            .collect::<Vec<_>>()
    );
    println!(
        "2T CSRF-SLICE   : median={:7.2} ms (rounds={:?})",
        median_ms(&mut par_csrf_slice_ms.clone()),
        par_csrf_slice_ms
            .iter()
            .map(|x| format!("{x:.1}"))
            .collect::<Vec<_>>()
    );
    println!(
        "2T CSRF-CONTIG  : median={:7.2} ms (rounds={:?})",
        median_ms(&mut par_csrf_contig_ms.clone()),
        par_csrf_contig_ms
            .iter()
            .map(|x| format!("{x:.1}"))
            .collect::<Vec<_>>()
    );
}
