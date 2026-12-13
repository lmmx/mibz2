#![forbid(unsafe_code)]
#![allow(dead_code)]

mod counts;
mod crc_combine;
mod csrf;
mod direct_island;

use counts::{CountCandidate, CountFinder};
use crc_combine::fold_contiguous;
use csrf::CsrfWorker;
use direct_island::eval_island_cursor;
use mibz2::{
    bits::Bits,
    block::{read_item, Item, Symbols},
    bwt::{InverseBwt, OpenCells},
    crc, rle, runs, Kernels,
};

fn proc_cpu_ms() -> f64 {
    let s = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    if let Some(rparen) = s.rfind(')') {
        let fields: Vec<&str> = s[rparen + 2..].split_whitespace().collect();
        if fields.len() >= 13 {
            let utime: u64 = fields[11].parse().unwrap_or(0);
            let stime: u64 = fields[12].parse().unwrap_or(0);
            return (utime + stime) as f64 * 10.0;
        }
    }
    0.0
}

struct OpenBlockPrep {
    syms: Symbols,
    records: Vec<u16>,
    counts: [u32; 256],
    n: u32,
    cands: Vec<CountCandidate>,
    expected_crc: u32,
    expected_fold: u64,
}

fn main() {
    let corpus_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".to_string());
    let k = Kernels::detect();
    let data = std::fs::read(&corpus_path).expect("read corpus");

    // Scan all blocks and retain the 233 Open-admitted blocks (209.70 MB = 99.996% of Wikidata).
    let mut all_syms = Vec::new();
    let mut pos = 0usize;
    while pos < data.len() {
        let level = u32::from(data[pos + 3] - b'0');
        let mut br = Bits::at(&data, 8 * (pos as u64 + 4));
        loop {
            match read_item(&mut br, level, Vec::new()).unwrap() {
                Item::Block(b) => all_syms.push(b),
                Item::End(_) => break,
            }
        }
        pos = br.bit_pos().div_ceil(8) as usize;
    }

    let mut r = runs::Runs::default();
    let mut finder = CountFinder::new();
    let mut open_inv = OpenCells::default();
    let mut pre = Vec::new();
    let mut out = Vec::new();
    let mut probe_worker = CsrfWorker::default();

    let mut open_blocks = Vec::new();
    let mut total_open_fold = 0u64;
    let mut total_open_bytes = 0usize;

    for b in all_syms {
        if !runs::takes_runs(&b) {
            continue;
        }
        let n = runs::front(&b, &mut r, k).unwrap();
        let recs = r.records().to_vec();
        let mut cands = Vec::new();
        let (counts, n2, _) = finder.find_from_records(&recs, &mut cands);
        assert_eq!(n2 as usize, n);
        if probe_worker
            .build_open_only(&recs, &counts, n2, b.orig_ptr, &cands)
            .is_none()
        {
            continue;
        }
        pre.clear();
        out.clear();
        open_inv.invert_runs(&r, n, b.orig_ptr, &mut pre, k);
        rle::unrle(&pre, &mut out, k).unwrap();
        assert_eq!(crc::crc32(&out, k), b.crc);
        let bf = fold_contiguous(0, &out);
        total_open_fold = fold_contiguous(total_open_fold, &out);
        total_open_bytes += out.len();
        open_blocks.push(OpenBlockPrep {
            expected_crc: b.crc,
            expected_fold: bf,
            syms: b,
            records: recs,
            counts,
            n: n2,
            cands,
        });
    }
    println!(
        "ABLATION_SETUP: open_blocks={} decoded_bytes={} total_fold={}",
        open_blocks.len(),
        total_open_bytes,
        total_open_fold
    );

    // Pre-build ONE Open graph per block in a Vec<CsrfWorker> so we can measure PURE post-build
    // CPU cost across M0, M1, M2, M3 with zero graph-build confound!
    // (Wait: 233 workers would use ~400 MB; instead, build each block ONCE per outer pass and
    // run R=5 post-build replays per block inside the same L3-warm block context, measuring CPU!)
    const REPS: usize = 5;

    // 1. Measure sparse count discovery CPU ms (Pass 1+2+3 vs Pass 2+3 only, 10 reps -> 1 ms res)
    {
        let mut cands = Vec::new();
        let c0 = proc_cpu_ms();
        for _ in 0..10 {
            for blk in &open_blocks {
                let _ = finder.find_from_records(&blk.records, &mut cands);
                std::hint::black_box(cands.len());
            }
        }
        let full_ms = (proc_cpu_ms() - c0) / 10.0;

        let c1 = proc_cpu_ms();
        for _ in 0..10 {
            for blk in &open_blocks {
                let _ = finder.find_from_records_with_counts(&blk.records, &blk.counts, &mut cands);
                std::hint::black_box(cands.len());
            }
        }
        let pass23_ms = (proc_cpu_ms() - c1) / 10.0;

        println!(
            "COUNTS_CPU_1T (233 Open blocks, 10-rep avg): full_3pass={:.1} ms | fused_pass23_only={:.1} ms | pass1_hist={:.1} ms",
            full_ms,
            pass23_ms,
            full_ms - pass23_ms
        );
    }

    // 2. Measure incremental build overhead of adding forced count cuts D vs empty cuts
    {
        let mut w = CsrfWorker::default();
        let c0 = proc_cpu_ms();
        for _ in 0..2 {
            for blk in &open_blocks {
                let res =
                    w.build_open_only(&blk.records, &blk.counts, blk.n, blk.syms.orig_ptr, &[]);
                std::hint::black_box(res);
            }
        }
        let bld_no_d = (proc_cpu_ms() - c0) / 2.0;

        let c1 = proc_cpu_ms();
        for _ in 0..2 {
            for blk in &open_blocks {
                let res = w.build_open_only(
                    &blk.records,
                    &blk.counts,
                    blk.n,
                    blk.syms.orig_ptr,
                    &blk.cands,
                );
                std::hint::black_box(res);
            }
        }
        let bld_with_d = (proc_cpu_ms() - c1) / 2.0;
        println!(
            "BUILD_FORCED_CUTS_DELTA_CPU_1T (2-rep avg): without_D={:.1} ms | with_D={:.1} ms | delta={:+.1} ms ({:+.2}%)",
            bld_no_d,
            bld_with_d,
            bld_with_d - bld_no_d,
            100.0 * (bld_with_d - bld_no_d) / bld_no_d.max(0.1)
        );
    }

    // 3. Measure Shipped BASE-OPEN per-stage CPU ms (5 reps)
    {
        let (mut c_mtf, mut c_inv, mut c_rle, mut c_crc, mut c_fold) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let mut fold_chk = 0u64;
        for rep in 0..REPS {
            let mut f_acc = 0u64;
            for blk in &open_blocks {
                pre.clear();
                out.clear();
                let t0 = proc_cpu_ms();
                let n = runs::front(&blk.syms, &mut r, k).unwrap();
                let t1 = proc_cpu_ms();
                open_inv.invert_runs(&r, n, blk.syms.orig_ptr, &mut pre, k);
                let t2 = proc_cpu_ms();
                rle::unrle(&pre, &mut out, k).unwrap();
                let t3 = proc_cpu_ms();
                assert_eq!(crc::crc32(&out, k), blk.expected_crc);
                let t4 = proc_cpu_ms();
                f_acc = fold_contiguous(f_acc, std::hint::black_box(&out));
                let t5 = proc_cpu_ms();
                c_mtf += t1 - t0;
                c_inv += t2 - t1;
                c_rle += t3 - t2;
                c_crc += t4 - t3;
                c_fold += t5 - t4;
            }
            if rep == 0 {
                fold_chk = f_acc;
            }
            assert_eq!(f_acc, total_open_fold);
        }
        assert_eq!(fold_chk, total_open_fold);
        let denom = REPS as f64;
        println!(
            "SHIPPED_BASE_OPEN_CPU_1T ({REPS}-rep avg): total={:.1} ms | mtf={:.1} open_inv={:.1} unrle={:.1} crc={:.1} fold={:.1}",
            (c_mtf + c_inv + c_rle + c_crc + c_fold) / denom,
            c_mtf / denom,
            c_inv / denom,
            c_rle / denom,
            c_crc / denom,
            c_fold / denom
        );
    }

    // 4. MATCHED-GRAPH POST-BUILD ABLATION (holding the EXACT SAME built Open graph constant!)
    // For each block, build graph once, then run REPS=6 replays of M0, M1, M2, M3 on that exact graph!
    {
        let mut w = CsrfWorker::default();
        let mut pool = Vec::new();
        let mut ops = Vec::new();
        let mut stops = Vec::new();
        let mut pre_m0 = Vec::new();
        let mut out_m0 = Vec::new();
        let mut out_m3 = Vec::new();

        let (mut m0_walk, mut m0_rle, mut m0_crc, mut m0_fold) = (0.0, 0.0, 0.0, 0.0);
        let (mut m1_csrf, mut m1_sfold) = (0.0, 0.0);
        let (mut m2_csrf, mut m2_scat, mut m2_cfold) = (0.0, 0.0, 0.0);
        let (mut m3_tape, mut m3_eval, mut m3_crc, mut m3_fold) = (0.0, 0.0, 0.0, 0.0);
        const P_REPS: usize = 6;

        for blk in &open_blocks {
            let (_m, bits, wide) = w
                .build_open_only(
                    &blk.records,
                    &blk.counts,
                    blk.n,
                    blk.syms.orig_ptr,
                    &blk.cands,
                )
                .unwrap();

            // Warmup once per block
            let _ = w
                .eval_open_csrf(bits, wide, blk.n as usize, blk.expected_crc, k)
                .unwrap();

            // M0: Matched Dense (4-lane raw walk + 16-seg assembly -> unrle -> crc32 -> fold)
            let t0 = proc_cpu_ms();
            for _ in 0..P_REPS {
                w.eval_open_dense_matched(bits, wide, blk.n as usize, &mut pre_m0);
            }
            let t1 = proc_cpu_ms();
            for _ in 0..P_REPS {
                out_m0.clear();
                rle::unrle(&pre_m0, &mut out_m0, k).unwrap();
            }
            let t2 = proc_cpu_ms();
            for _ in 0..P_REPS {
                assert_eq!(crc::crc32(&out_m0, k), blk.expected_crc);
            }
            let t3 = proc_cpu_ms();
            for _ in 0..P_REPS {
                assert_eq!(
                    fold_contiguous(0, std::hint::black_box(&out_m0)),
                    blk.expected_fold
                );
            }
            let t4 = proc_cpu_ms();
            m0_walk += t1 - t0;
            m0_rle += t2 - t1;
            m0_crc += t3 - t2;
            m0_fold += t4 - t3;

            // M1: CSRF-v2-SLICE (4-lane in-place sparse RLE1 + L2-hot local CRC + GF(2) settle + zero-copy CarryFold)
            let t0 = proc_cpu_ms();
            let mut exp_len = 0usize;
            for _ in 0..P_REPS {
                exp_len = w
                    .eval_open_csrf(bits, wide, blk.n as usize, blk.expected_crc, k)
                    .unwrap();
            }
            let t1 = proc_cpu_ms();
            for _ in 0..P_REPS {
                assert_eq!(
                    std::hint::black_box(w.deliver_slice_fold(0)),
                    blk.expected_fold
                );
            }
            let t2 = proc_cpu_ms();
            m1_csrf += t1 - t0;
            m1_sfold += t2 - t1;

            // M2: CSRF-v2-CONTIG (M1 + exact-extent single-pass scatter + fold, zero re-CRC)
            let t0 = proc_cpu_ms();
            for _ in 0..P_REPS {
                let el = w
                    .eval_open_csrf(bits, wide, blk.n as usize, blk.expected_crc, k)
                    .unwrap();
                debug_assert_eq!(el, exp_len);
            }
            let t1 = proc_cpu_ms();
            for _ in 0..P_REPS {
                w.scatter_contiguous(exp_len);
            }
            let t2 = proc_cpu_ms();
            for _ in 0..P_REPS {
                assert_eq!(
                    fold_contiguous(0, std::hint::black_box(&w.contig_out)),
                    blk.expected_fold
                );
            }
            let t3 = proc_cpu_ms();
            m2_csrf += t1 - t0;
            m2_scat += t2 - t1;
            m2_cfold += t3 - t2;

            // M3: DIRECT-SLAB-TAPE (build Open-slab island tape -> Cursor::direct -> crc32 -> fold)
            let t0 = proc_cpu_ms();
            for _ in 0..P_REPS {
                w.eval_open_slab_tape_only(
                    bits,
                    wide,
                    blk.n as usize,
                    &mut pool,
                    &mut ops,
                    &mut stops,
                )
                .unwrap();
            }
            let t1 = proc_cpu_ms();
            for _ in 0..P_REPS {
                eval_island_cursor(&pool, &ops, &stops, blk.n as usize, &mut out_m3);
            }
            let t2 = proc_cpu_ms();
            for _ in 0..P_REPS {
                assert_eq!(crc::crc32(&out_m3, k), blk.expected_crc);
            }
            let t3 = proc_cpu_ms();
            for _ in 0..P_REPS {
                assert_eq!(
                    fold_contiguous(0, std::hint::black_box(&out_m3)),
                    blk.expected_fold
                );
            }
            let t4 = proc_cpu_ms();
            m3_tape += t1 - t0;
            m3_eval += t2 - t1;
            m3_crc += t3 - t2;
            m3_fold += t4 - t3;
        }

        let d = P_REPS as f64;
        let m0_tot = (m0_walk + m0_rle + m0_crc + m0_fold) / d;
        let m1_tot = (m1_csrf + m1_sfold) / d;
        let m2_tot = (m2_csrf + m2_scat + m2_cfold) / d;
        let m3_tot = (m3_tape + m3_eval + m3_crc + m3_fold) / d;

        println!("\n=== MATCHED-GRAPH POST-BUILD CPU ABLATION (233 Open blocks, 209.70 MB, {P_REPS}-rep avg CPU ms) ===");
        println!(
            "M0 MATCHED-DENSE   : total={:6.1} ms | walk+asm={:5.1} unrle={:5.1} crc={:5.1} fold={:4.1}",
            m0_tot, m0_walk / d, m0_rle / d, m0_crc / d, m0_fold / d
        );
        println!(
            "M1 CSRF-v2-SLICE   : total={:6.1} ms ({:.3}x vs M0!) | emit+inplRLE+localCRC+GF2={:5.1} slice_fold={:4.1}",
            m1_tot, m1_tot / m0_tot.max(0.1), m1_csrf / d, m1_sfold / d
        );
        println!(
            "M2 CSRF-v2-CONTIG  : total={:6.1} ms ({:.3}x vs M0!) | emit+inplRLE+localCRC+GF2={:5.1} scatter={:5.1} fold={:4.1}",
            m2_tot, m2_tot / m0_tot.max(0.1), m2_csrf / d, m2_scat / d, m2_cfold / d
        );
        println!(
            "M3 DIRECT-SLAB-TAPE: total={:6.1} ms ({:.3}x vs M0!) | tape_walk={:5.1} cursor_eval={:5.1} crc={:5.1} fold={:4.1}",
            m3_tot, m3_tot / m0_tot.max(0.1), m3_tape / d, m3_eval / d, m3_crc / d, m3_fold / d
        );
    }
}
