#![deny(unsafe_op_in_unsafe_fn)]
//! Research driver for `decoder-composition--budgeted-multilane-entropy`:
//! - `verify <CORPUS_DIR>`: Rule 0 exactness, false-positive magic & malformed-input parity
//! - `census <CORPUS_DIR>`: per-corpus active-table & selector-skew LUT budget census
//! - `bench-finder <CORPUS_DIR> [--rounds N]`: paired warm/cold 48-bit magic discovery benchmark
//! - `bench-scan <CORPUS_DIR> [--corpus NAME] [--split dev|heldout|all] [--rounds N] [--cold] [--arms ...]`
//! - `callgrind-arm <CORPUS_DIR> <CORPUS> <SPLIT> <ARM>`: single-arm target for Callgrind cache sim
//! - `bench-pipeline <CORPUS_DIR> [--rounds N]`: 2-core parallel scan & end-to-end decode benchmark

mod bits;
mod block;
mod finder;
mod huff;

use block::{
    assign_cand_levels, decode_block_u16, decode_block_u8, parse_block_header, reconcile_receipts,
    scan_cands_2lane_recycled, scan_cands_3lane_recycled, scan_stream_paid, BlockReceipt,
    BudgetPolicy, FinderKind, LaneState, SingleScratch, MAX_SELECTORS,
};
use huff::{PackedTables, SymBuf};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{bwt, decode_block, Kernels, Scratch};
use std::path::{Path, PathBuf};
use std::time::Instant;

// Use Linux CLOCK_THREAD_CPUTIME_ID for steal-immune single-thread CPU timing
fn thread_cpu_ns() -> u64 {
    #[cfg(target_os = "linux")]
    {
        #[repr(C)]
        struct Timespec {
            tv_sec: i64,
            tv_nsec: i64,
        }
        extern "C" {
            fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
        }
        const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
        let mut ts = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: valid pointer to stack-allocated Timespec.
        unsafe {
            clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts);
        }
        (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
    }
    #[cfg(not(target_os = "linux"))]
    {
        0
    }
}

fn process_cpu_ns() -> u64 {
    #[cfg(target_os = "linux")]
    {
        #[repr(C)]
        struct Timespec {
            tv_sec: i64,
            tv_nsec: i64,
        }
        extern "C" {
            fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
        }
        const CLOCK_PROCESS_CPUTIME_ID: i32 = 2;
        let mut ts = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: valid pointer to stack-allocated Timespec.
        unsafe {
            clock_gettime(CLOCK_PROCESS_CPUTIME_ID, &mut ts);
        }
        (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
    }
    #[cfg(not(target_os = "linux"))]
    {
        0
    }
}

fn vm_hwm_kib() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        for line in s.lines() {
            if let Some(rest) = line.strip_prefix("VmHWM:") {
                if let Some(num) = rest.split_whitespace().next() {
                    if let Ok(v) = num.parse::<u64>() {
                        return v;
                    }
                }
            }
        }
    }
    0
}

fn flush_l3(buf: &mut [u8]) -> u64 {
    let mut acc = 0u64;
    for chunk in buf.chunks_exact_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(chunk[0] as u64);
    }
    std::hint::black_box(acc)
}

fn load_corpus(dir: &Path, name: &str) -> Vec<u8> {
    let p: PathBuf = if name == "wikidata" {
        dir.join("wikidata.bz2")
    } else {
        dir.join("gen").join(format!("{name}.bz2"))
    };
    std::fs::read(&p).unwrap_or_else(|e| panic!("failed to read {}: {e}", p.display()))
}

struct RefBlock {
    start_bit: u64,
    level: u32,
    crc: u32,
    orig_ptr: u32,
    seq_to_unseq: [u8; 256],
    eob: u16,
    syms: Vec<u16>,
}

fn reference_scan(data: &[u8]) -> Result<Vec<RefBlock>, mibz2::Error> {
    let mut sc = Scanner::new(SliceSource(data));
    let mut out = Vec::new();
    loop {
        match sc.next(Vec::new())? {
            Event::Done => break,
            Event::Block {
                bit,
                level,
                symbols,
                ..
            } => {
                out.push(RefBlock {
                    start_bit: bit,
                    level,
                    crc: symbols.crc,
                    orig_ptr: symbols.orig_ptr,
                    seq_to_unseq: symbols.seq_to_unseq,
                    eob: symbols.eob,
                    syms: symbols.syms,
                });
            }
        }
    }
    Ok(out)
}

fn split_range(total: usize, split: &str) -> (usize, usize) {
    match split {
        "dev" => (0, total / 2),
        "heldout" => (total / 2, total),
        "all" => (0, total),
        other => panic!("unknown split: {other}"),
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

fn quantiles(vals: &mut [f64]) -> (f64, f64, f64) {
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = vals.len();
    let q25 = vals[n / 4];
    let q50 = median(vals);
    let q75 = vals[(3 * n) / 4];
    (q25, q50, q75)
}

// ============================================================================
// Subcommand: verify (Rule 0)
// ============================================================================

fn cmd_verify(corpus_dir: &Path) {
    println!("=== Rule 0 Verification ===");
    let finder_checks = finder::verify_finders().expect("exhaustive finder verification FAILED");
    println!("[PASS] Exhaustive finder verification: {finder_checks} cases exact (F0 == F4 == AVX2_5n == AVX2_6n == AVX2_6n64b)");

    let corpora = ["wikidata", "text", "runs", "records", "random", "pattern", "onebyte"];
    let arm_specs: &[(&str, FinderKind, usize, BudgetPolicy)] = &[
        ("s1_u8_b10", FinderKind::Avx2_6n64b, 1, BudgetPolicy::Uniform10),
        ("s2_unbudget_b10_2l", FinderKind::Avx2_6n64b, 2, BudgetPolicy::Uniform10),
        ("s3_uniform_b9_2l", FinderKind::Avx2_6n64b, 2, BudgetPolicy::Uniform9),
        ("m3_b14k_2l_paid", FinderKind::Avx2_6n64b, 2, BudgetPolicy::SymBudget(3584)),
        ("m4_b12k_2l_paid", FinderKind::Avx2_6n64b, 2, BudgetPolicy::SymBudget(3072)),
        ("m5_b8k_3l_paid", FinderKind::Avx2_6n64b, 3, BudgetPolicy::SymBudget(2176)),
        ("m6_ma14k_2l_paid", FinderKind::Avx2_6n64b, 2, BudgetPolicy::MultiAware(3584)),
        ("m8_regime_2l_paid", FinderKind::Avx2_5n64b, 2, BudgetPolicy::RegimeAware),
    ];

    let mut total_blocks_checked = 0usize;
    let mut total_syms_checked = 0usize;

    for cname in corpora {
        let data = load_corpus(corpus_dir, cname);
        // 1. Check all finders match F4 on real corpus
        let mut f4 = Vec::new();
        let mut a5 = Vec::new();
        let mut a5_64 = Vec::new();
        let mut a6 = Vec::new();
        let mut a64 = Vec::new();
        finder::find_f4_scalar(&data, &mut f4);
        finder::find_avx2_5n(&data, &mut a5);
        finder::find_avx2_5n_64b(&data, &mut a5_64);
        finder::find_avx2_6n(&data, &mut a6);
        finder::find_avx2_6n_64b(&data, &mut a64);
        assert_eq!(a5, f4, "AVX2_5n != F4 on {cname}");
        assert_eq!(a5_64, f4, "AVX2_5n_64b != F4 on {cname}");
        assert_eq!(a6, f4, "AVX2_6n != F4 on {cname}");
        assert_eq!(a64, f4, "AVX2_6n64b != F4 on {cname}");

        let ref_blocks = reference_scan(&data).expect("reference scan failed");

        // Verify S0_shipped_u16 block-by-block
        {
            let mut sc = SingleScratch::default();
            let mut syms = Vec::new();
            for rb in &ref_blocks {
                let got = decode_block_u16(
                    &data,
                    rb.start_bit,
                    rb.level,
                    BudgetPolicy::Uniform10,
                    &mut sc,
                    syms,
                )
                .expect("s0_u16 decode failed");
                assert_eq!(got.crc, rb.crc);
                assert_eq!(got.orig_ptr, rb.orig_ptr);
                assert_eq!(got.eob, rb.eob);
                assert_eq!(got.seq_to_unseq, rb.seq_to_unseq);
                assert_eq!(got.syms, rb.syms, "s0_u16 syms mismatch on {cname}");
                syms = got.syms;
            }
        }

        // Verify all paid multi-lane/budgeted arms
        for &(arm_name, fk, lanes, pol) in arm_specs {
            let out = scan_stream_paid(&data, fk, lanes, pol)
                .unwrap_or_else(|e| panic!("{arm_name} failed on {cname}: {e:?}"));
            assert!(
                !out.fallback_used,
                "{arm_name} unexpectedly fell back on valid corpus {cname}"
            );
            assert_eq!(
                out.blocks.len(),
                ref_blocks.len(),
                "{arm_name} block count mismatch on {cname}"
            );
            for (bi, (gb, rb)) in out.blocks.iter().zip(&ref_blocks).enumerate() {
                assert_eq!(gb.start_bit, rb.start_bit, "{arm_name} {cname} blk {bi} start_bit");
                assert_eq!(gb.crc, rb.crc, "{arm_name} {cname} blk {bi} crc");
                assert_eq!(gb.orig_ptr, rb.orig_ptr, "{arm_name} {cname} blk {bi} orig_ptr");
                assert_eq!(gb.eob, rb.eob, "{arm_name} {cname} blk {bi} eob");
                assert_eq!(gb.seq_to_unseq, rb.seq_to_unseq);
                let u16s = gb.syms.to_u16_vec();
                assert_eq!(u16s, rb.syms, "{arm_name} {cname} blk {bi} syms mismatch");
                total_syms_checked += u16s.len();
            }
            total_blocks_checked += out.blocks.len();
        }
        println!(
            "[PASS] {cname:<10}: {} blocks, {} candidates, 0 mismatches across 8 arms",
            ref_blocks.len(),
            f4.len()
        );
    }

    // Synthetic malformed, empty-stream, mixed-level, and planted false-positive tests
    let wiki = load_corpus(corpus_dir, "wikidata");
    let malformed_cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", vec![]),
        ("bad_header", b"BZx9".to_vec()),
        ("trunc_hdr", b"BZh9\x31\x41".to_vec()),
        ("bad_block_magic", b"BZh9\x00\x00\x00\x00\x00\x00".to_vec()),
        ("trunc_mid_blk0", wiki[..512].to_vec()),
        ("trunc_mid_blk5", wiki[..40000].to_vec()),
        ("trailing_garbage", {
            let mut v = wiki[..968019].to_vec(); // w00 stream
            v.extend_from_slice(b"GARBAGE");
            v
        }),
        ("randomised_bit", {
            let mut v = wiki[..968019].to_vec();
            // bit 4 + 6 + 4 = byte 14, MSB is randomised flag (bit 112 = byte 14 bit 7)
            v[14] ^= 0x80;
            v
        }),
        ("corrupt_payload", {
            let mut v = wiki[..968019].to_vec();
            for b in &mut v[2000..2064] {
                *b ^= 0xFF;
            }
            v
        }),
        ("empty_stream_valid", b"BZh9\x17\x72\x45\x38\x50\x90\x00\x00\x00\x00".to_vec()),
        ("mixed_empty_plus_w00", {
            let mut v = b"BZh1\x17\x72\x45\x38\x50\x90\x00\x00\x00\x00".to_vec();
            v.extend_from_slice(&wiki[..968019]);
            v
        }),
    ];

    for (name, bytes) in &malformed_cases {
        let ref_res = reference_scan(bytes);
        for &(arm_name, fk, lanes, pol) in &[
            ("m3_b14k_2l_paid", FinderKind::Avx2_6n64b, 2, BudgetPolicy::SymBudget(3584)),
            ("m4_b12k_2l_paid", FinderKind::Avx2_6n64b, 2, BudgetPolicy::SymBudget(3072)),
            ("m5_b8k_3l_paid", FinderKind::Avx2_6n64b, 3, BudgetPolicy::SymBudget(2176)),
        ] {
            let got_res = scan_stream_paid(bytes, fk, lanes, pol);
            match (&ref_res, &got_res) {
                (Ok(rb), Ok(gb)) => {
                    assert_eq!(rb.len(), gb.blocks.len(), "case {name} arm {arm_name} len");
                    for (r, g) in rb.iter().zip(&gb.blocks) {
                        assert_eq!(r.syms, g.syms.to_u16_vec(), "case {name} arm {arm_name} syms");
                    }
                }
                (Err(re), Err(ge)) => {
                    assert_eq!(
                        (&re.kind, re.block, re.bit),
                        (&ge.kind, ge.block, ge.bit),
                        "case {name} arm {arm_name} error parity mismatch: ref={re:?} got={ge:?}"
                    );
                }
                (r, g) => panic!(
                    "case {name} arm {arm_name} Ok/Err mismatch: ref={} got={}",
                    r.is_ok(),
                    g.is_ok()
                ),
            }
        }
    }
    println!(
        "[PASS] {} synthetic/malformed/edge cases exact Error {{ kind, block, bit }} parity",
        malformed_cases.len()
    );

    // Planted false-positive candidate inside decode_candidates_2lane + reconcile_chain
    {
        let w00 = &wiki[..968019];
        let ref_w00 = reference_scan(w00).unwrap();
        let mut cands = Vec::new();
        finder::find_avx2_6n_64b(w00, &mut cands);
        // Inject 5 bogus interior bit positions between real blocks
        let orig_n = cands.len();
        for i in 0..5 {
            cands.push(ref_w00[i].start_bit + 500);
        }
        cands.sort_unstable();
        let mut paired_cands = Vec::new();
        assign_cand_levels(w00, &cands, &mut paired_cands);
        let mut la = LaneState::default();
        let mut lb = LaneState::default();
        let mut receipts = Vec::new();
        scan_cands_2lane_recycled(
            w00,
            &paired_cands,
            BudgetPolicy::SymBudget(3584),
            &mut la,
            &mut lb,
            &mut receipts,
        );
        let (blks, _, _) = reconcile_receipts(w00, &cands, &receipts)
            .expect("reconcile_receipts failed with planted false positives");
        assert_eq!(blks, orig_n);
        println!("[PASS] Planted false-positive candidate rejection: 5 interior fakes discarded, {blks}/{orig_n} real blocks reconciled");
    }

    println!(
        "=== RULE 0 PASS: {total_blocks_checked} block-arm checks, {total_syms_checked} symbols verified ==="
    );
}

// ============================================================================
// Subcommand: census
// ============================================================================

fn cmd_census(corpus_dir: &Path) {
    println!(
        "corpus\tsplit\tblocks\tmean_act\tmax_act\ttop2_share\ttop3_share\tu10_entries\tb14k_entries\tb12k_entries\tb8k_entries\tred14k_pct\tred12k_pct"
    );
    let specs = [
        ("wikidata", "dev"),
        ("wikidata", "heldout"),
        ("wikidata", "all"),
        ("text", "all"),
        ("runs", "all"),
        ("records", "all"),
        ("random", "all"),
        ("pattern", "all"),
        ("onebyte", "all"),
    ];
    let mut runs = Box::new([(0u8, 0u16); MAX_SELECTORS]);
    let mut tables = PackedTables::default();

    for (cname, split) in specs {
        let data = load_corpus(corpus_dir, cname);
        let ref_blocks = reference_scan(&data).unwrap();
        let (lo, hi) = split_range(ref_blocks.len(), split);
        let slice = &ref_blocks[lo..hi];
        let mut sum_act = 0usize;
        let mut max_act = 0usize;
        let mut sum_sel = 0u64;
        let mut sum_top2 = 0u64;
        let mut sum_top3 = 0u64;
        let mut u10_ent = 0usize;
        let mut b14_ent = 0usize;
        let mut b12_ent = 0usize;
        let mut b8_ent = 0usize;

        for rb in slice {
            let (h10, _) = parse_block_header(
                &data,
                rb.start_bit,
                rb.level,
                BudgetPolicy::Uniform10,
                &mut runs,
                &mut tables,
            )
            .unwrap();
            let (h14, _) = parse_block_header(
                &data,
                rb.start_bit,
                rb.level,
                BudgetPolicy::SymBudget(3584),
                &mut runs,
                &mut tables,
            )
            .unwrap();
            let (h12, _) = parse_block_header(
                &data,
                rb.start_bit,
                rb.level,
                BudgetPolicy::SymBudget(3072),
                &mut runs,
                &mut tables,
            )
            .unwrap();
            let (h8, _) = parse_block_header(
                &data,
                rb.start_bit,
                rb.level,
                BudgetPolicy::SymBudget(2176),
                &mut runs,
                &mut tables,
            )
            .unwrap();
            sum_act += h10.active_tables as usize;
            max_act = max_act.max(h10.active_tables as usize);
            let mut cnts = h10.group_sel_counts;
            cnts.sort_unstable_by(|a, b| b.cmp(a));
            let tot: u64 = cnts.iter().map(|&x| x as u64).sum();
            sum_sel += tot;
            sum_top2 += (cnts[0] + cnts[1]) as u64;
            sum_top3 += (cnts[0] + cnts[1] + cnts[2]) as u64;
            u10_ent += h10.arena_used;
            b14_ent += h14.arena_used;
            b12_ent += h12.arena_used;
            b8_ent += h8.arena_used;
        }
        let nb = slice.len() as f64;
        let r14 = 100.0 * (1.0 - b14_ent as f64 / u10_ent as f64);
        let r12 = 100.0 * (1.0 - b12_ent as f64 / u10_ent as f64);
        println!(
            "{cname}\t{split}\t{}\t{:.2}\t{}\t{:.1}%\t{:.1}%\t{}\t{}\t{}\t{}\t{:.1}%\t{:.1}%",
            slice.len(),
            sum_act as f64 / nb,
            max_act,
            100.0 * sum_top2 as f64 / sum_sel.max(1) as f64,
            100.0 * sum_top3 as f64 / sum_sel.max(1) as f64,
            u10_ent,
            b14_ent,
            b12_ent,
            b8_ent,
            r14,
            r12
        );
    }
}

// ============================================================================
// Subcommand: bench-finder (Axis A)
// ============================================================================

fn cmd_bench_finder(corpus_dir: &Path, rounds: usize) {
    let mut flush_buf = vec![0u8; 32 * 1024 * 1024];
    let corpora = ["wikidata", "text", "random", "runs"];
    let arms: &[(&str, fn(&[u8], &mut Vec<u64>))] = &[
        ("F4_scalar", finder::find_f4_scalar),
        ("F_avx2_5n", finder::find_avx2_5n),
        ("F_avx2_5n_64b", finder::find_avx2_5n_64b),
        ("F_avx2_6n", finder::find_avx2_6n),
        ("F_avx2_6n_64b", finder::find_avx2_6n_64b),
    ];

    println!("corpus\tcache\tarm\tmed_ms\tiqr_ms\tgb_s\tratio_vs_f4\twins_vs_f4");
    for cname in corpora {
        let data = load_corpus(corpus_dir, cname);
        let bytes_gb = data.len() as f64 / 1e9;
        let mut out = Vec::with_capacity(1024);

        for cold in [false, true] {
            let cache_lbl = if cold { "cold32m" } else { "warm" };
            let mut times: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
            // Warmup
            for &(_, f) in arms {
                f(&data, &mut out);
                std::hint::black_box(out.len());
            }
            for r in 0..rounds {
                let order: Vec<usize> = if r % 2 == 0 {
                    (0..arms.len()).collect()
                } else {
                    (0..arms.len()).rev().collect()
                };
                for idx in order {
                    if cold {
                        flush_l3(&mut flush_buf);
                    }
                    let t0 = thread_cpu_ns();
                    (arms[idx].1)(&data, &mut out);
                    let dt = (thread_cpu_ns() - t0) as f64 / 1e6;
                    std::hint::black_box(out.len());
                    times[idx].push(dt);
                }
            }
            let base = times[0].clone();
            for (i, &(name, _)) in arms.iter().enumerate() {
                let mut v = times[i].clone();
                let (q25, med, q75) = quantiles(&mut v);
                let mut ratios: Vec<f64> = times[i]
                    .iter()
                    .zip(&base)
                    .map(|(a, b)| a / b)
                    .collect();
                let med_r = median(&mut ratios);
                let wins = times[i].iter().zip(&base).filter(|(a, b)| a < b).count();
                println!(
                    "{cname}\t{cache_lbl}\t{name}\t{:.3}\t{:.3}\t{:.2}\t{:.4}x\t{wins}/{rounds}",
                    med,
                    q75 - q25,
                    bytes_gb / (med / 1000.0),
                    med_r
                );
            }
        }
    }
}

// ============================================================================
// Subcommand: bench-scan & callgrind-arm (Axis B)
// ============================================================================

#[derive(Clone, Copy, Debug)]
enum ScanArm {
    S0U16,
    S1U8,
    S2B10_2L,
    S2B10_2LPaid,
    S3B9_2L,
    M1B14k2L,
    M2B12k2L,
    M3B14k2LPaid,
    M4B12k2LPaid,
    M5B8k3LPaid,
    M6Ma14k2LPaid,
    M7B14k2LF4Paid,
    M8Regime2L,
    M8Regime2LPaid,
}

impl ScanArm {
    fn from_name(s: &str) -> Self {
        match s {
            "s0_u16" => Self::S0U16,
            "s1_u8" => Self::S1U8,
            "s2_b10_2l" => Self::S2B10_2L,
            "s2_b10_2l_paid" => Self::S2B10_2LPaid,
            "s3_b9_2l" => Self::S3B9_2L,
            "m1_b14k_2l" => Self::M1B14k2L,
            "m2_b12k_2l" => Self::M2B12k2L,
            "m3_b14k_2l_paid" => Self::M3B14k2LPaid,
            "m4_b12k_2l_paid" => Self::M4B12k2LPaid,
            "m5_b8k_3l_paid" => Self::M5B8k3LPaid,
            "m6_ma14k_2l_paid" => Self::M6Ma14k2LPaid,
            "m7_b14k_2l_f4_paid" => Self::M7B14k2LF4Paid,
            "m8_regime_2l" => Self::M8Regime2L,
            "m8_regime_2l_paid" => Self::M8Regime2LPaid,
            other => panic!("unknown arm: {other}"),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::S0U16 => "s0_u16",
            Self::S1U8 => "s1_u8",
            Self::S2B10_2L => "s2_b10_2l",
            Self::S2B10_2LPaid => "s2_b10_2l_paid",
            Self::S3B9_2L => "s3_b9_2l",
            Self::M1B14k2L => "m1_b14k_2l",
            Self::M2B12k2L => "m2_b12k_2l",
            Self::M3B14k2LPaid => "m3_b14k_2l_paid",
            Self::M4B12k2LPaid => "m4_b12k_2l_paid",
            Self::M5B8k3LPaid => "m5_b8k_3l_paid",
            Self::M6Ma14k2LPaid => "m6_ma14k_2l_paid",
            Self::M7B14k2LF4Paid => "m7_b14k_2l_f4_paid",
            Self::M8Regime2L => "m8_regime_2l",
            Self::M8Regime2LPaid => "m8_regime_2l_paid",
        }
    }
}

struct ArmWorkspace {
    single: SingleScratch,
    syms_u16: Vec<u16>,
    syms_u8: SymBuf,
    la: LaneState,
    lb: LaneState,
    lc: LaneState,
    cand_bits: Vec<u64>,
    cands: Vec<(u64, u32)>,
    receipts: Vec<BlockReceipt>,
}

impl Default for ArmWorkspace {
    fn default() -> Self {
        Self {
            single: SingleScratch::default(),
            syms_u16: Vec::with_capacity(900_000),
            syms_u8: SymBuf {
                bytes: Vec::with_capacity(900_000),
                pos256: Vec::with_capacity(1024),
                eob: 0,
            },
            la: LaneState::default(),
            lb: LaneState::default(),
            lc: LaneState::default(),
            cand_bits: Vec::with_capacity(1024),
            cands: Vec::with_capacity(1024),
            receipts: Vec::with_capacity(1024),
        }
    }
}

/// Run one arm on `data` over the known `split_cands` (or full-slice paid discovery for `*_paid`
/// arms when `full_slice` is true; on dev/heldout splits, paid arms run discovery over the split's
/// compressed byte span `[lo_byte, hi_byte)` + reconciliation on the split's candidates!).
#[inline(never)]
fn run_scan_arm(
    arm: ScanArm,
    data: &[u8],
    split_cands: &[(u64, u32)],
    byte_range: (usize, usize),
    full_stream: bool,
    ws: &mut ArmWorkspace,
) -> (usize, u64) {
    match arm {
        ScanArm::S0U16 => {
            let mut total_syms = 0usize;
            let mut fold = 0u64;
            let mut syms = std::mem::take(&mut ws.syms_u16);
            for &(bit, lvl) in split_cands {
                let b = decode_block_u16(
                    data,
                    bit,
                    lvl,
                    BudgetPolicy::Uniform10,
                    &mut ws.single,
                    syms,
                )
                .unwrap();
                total_syms += b.syms.len();
                fold ^= (b.syms.len() as u64) ^ (b.crc as u64);
                syms = b.syms;
            }
            ws.syms_u16 = syms;
            (total_syms, fold)
        }
        ScanArm::S1U8 => {
            let mut total_syms = 0usize;
            let mut fold = 0u64;
            let mut sb = std::mem::take(&mut ws.syms_u8);
            for &(bit, lvl) in split_cands {
                let b = decode_block_u8(
                    data,
                    bit,
                    lvl,
                    BudgetPolicy::Uniform10,
                    &mut ws.single,
                    sb,
                )
                .unwrap();
                total_syms += b.syms.bytes.len() + 1;
                fold ^= (b.syms.bytes.len() as u64) ^ (b.crc as u64);
                sb = b.syms;
            }
            ws.syms_u8 = sb;
            (total_syms, fold)
        }
        ScanArm::S2B10_2L => {
            scan_cands_2lane_recycled(
                data,
                split_cands,
                BudgetPolicy::Uniform10,
                &mut ws.la,
                &mut ws.lb,
                &mut ws.receipts,
            );
            let syms: usize = ws.receipts.iter().map(|r| r.n_syms).sum();
            let fold: u64 = ws.receipts.iter().fold(0u64, |a, r| a ^ r.fold);
            (syms, fold)
        }
        ScanArm::S3B9_2L => {
            scan_cands_2lane_recycled(
                data,
                split_cands,
                BudgetPolicy::Uniform9,
                &mut ws.la,
                &mut ws.lb,
                &mut ws.receipts,
            );
            let syms: usize = ws.receipts.iter().map(|r| r.n_syms).sum();
            let fold: u64 = ws.receipts.iter().fold(0u64, |a, r| a ^ r.fold);
            (syms, fold)
        }
        ScanArm::M1B14k2L => {
            scan_cands_2lane_recycled(
                data,
                split_cands,
                BudgetPolicy::SymBudget(3584),
                &mut ws.la,
                &mut ws.lb,
                &mut ws.receipts,
            );
            let syms: usize = ws.receipts.iter().map(|r| r.n_syms).sum();
            let fold: u64 = ws.receipts.iter().fold(0u64, |a, r| a ^ r.fold);
            (syms, fold)
        }
        ScanArm::M2B12k2L => {
            scan_cands_2lane_recycled(
                data,
                split_cands,
                BudgetPolicy::SymBudget(3072),
                &mut ws.la,
                &mut ws.lb,
                &mut ws.receipts,
            );
            let syms: usize = ws.receipts.iter().map(|r| r.n_syms).sum();
            let fold: u64 = ws.receipts.iter().fold(0u64, |a, r| a ^ r.fold);
            (syms, fold)
        }
        ScanArm::M8Regime2L => {
            scan_cands_2lane_recycled(
                data,
                split_cands,
                BudgetPolicy::RegimeAware,
                &mut ws.la,
                &mut ws.lb,
                &mut ws.receipts,
            );
            let syms: usize = ws.receipts.iter().map(|r| r.n_syms).sum();
            let fold: u64 = ws.receipts.iter().fold(0u64, |a, r| a ^ r.fold);
            (syms, fold)
        }
        ScanArm::S2B10_2LPaid
        | ScanArm::M3B14k2LPaid
        | ScanArm::M4B12k2LPaid
        | ScanArm::M5B8k3LPaid
        | ScanArm::M6Ma14k2LPaid
        | ScanArm::M7B14k2LF4Paid
        | ScanArm::M8Regime2LPaid => {
            // finder_mode: 0 = F4, 1 = Avx2_6n_64b, 2 = Avx2_5n_64b
            let (lanes, pol, fmode) = match arm {
                ScanArm::S2B10_2LPaid => (2, BudgetPolicy::Uniform10, 2u8),
                ScanArm::M3B14k2LPaid => (2, BudgetPolicy::SymBudget(3584), 1u8),
                ScanArm::M4B12k2LPaid => (2, BudgetPolicy::SymBudget(3072), 1u8),
                ScanArm::M5B8k3LPaid => (3, BudgetPolicy::SymBudget(2176), 1u8),
                ScanArm::M6Ma14k2LPaid => (2, BudgetPolicy::MultiAware(3584), 1u8),
                ScanArm::M7B14k2LF4Paid => (2, BudgetPolicy::SymBudget(3584), 0u8),
                ScanArm::M8Regime2LPaid => (2, BudgetPolicy::RegimeAware, 2u8),
                _ => unreachable!(),
            };
            ws.cand_bits.clear();
            let (from_b, to_b) = byte_range;
            if full_stream {
                match fmode {
                    0 => finder::find_f4_scalar(data, &mut ws.cand_bits),
                    1 => finder::find_avx2_6n_64b(data, &mut ws.cand_bits),
                    _ => finder::find_avx2_5n_64b(data, &mut ws.cand_bits),
                }
            } else {
                // Range-exact discovery over the split's byte span (aligned to 4B/2B)
                let a = (from_b / 4) * 4;
                let b = ((to_b + 3) / 4) * 4;
                match fmode {
                    0 => finder::find_f4_scalar_range(
                        data,
                        a,
                        b.min(data.len()),
                        &mut ws.cand_bits,
                    ),
                    1 => finder::find_avx2_6n_64b_range(
                        data,
                        a,
                        b.min(data.len()),
                        &mut ws.cand_bits,
                    ),
                    _ => finder::find_avx2_5n_64b_range(
                        data,
                        a,
                        b.min(data.len()),
                        &mut ws.cand_bits,
                    ),
                }
                // Filter to the split's exact bit window [first_bit, last_bit]
                let lo_bit = split_cands.first().unwrap().0;
                let hi_bit = split_cands.last().unwrap().0;
                ws.cand_bits.retain(|&bit| bit >= lo_bit && bit <= hi_bit);
            }
            assign_cand_levels(data, &ws.cand_bits, &mut ws.cands);
            if lanes == 2 {
                scan_cands_2lane_recycled(
                    data,
                    &ws.cands,
                    pol,
                    &mut ws.la,
                    &mut ws.lb,
                    &mut ws.receipts,
                );
            } else {
                scan_cands_3lane_recycled(
                    data,
                    &ws.cands,
                    pol,
                    &mut ws.la,
                    &mut ws.lb,
                    &mut ws.lc,
                    &mut ws.receipts,
                );
            }
            if full_stream {
                let (_, syms, fold) =
                    reconcile_receipts(data, &ws.cand_bits, &ws.receipts).unwrap();
                (syms, fold)
            } else {
                // Verify chain contiguity across split blocks (charging exact reconciliation walk)
                let mut syms = 0usize;
                let mut fold = 0u64;
                let mut ci = 0usize;
                for &(want_bit, _) in split_cands {
                    while ci < ws.cand_bits.len() && ws.cand_bits[ci] < want_bit {
                        ci += 1;
                    }
                    assert_eq!(ws.cand_bits[ci], want_bit);
                    let r = ws.receipts[ci];
                    assert!(r.valid);
                    syms += r.n_syms;
                    fold ^= r.fold;
                    ci += 1;
                }
                (syms, fold)
            }
        }
    }
}

fn prepare_split(data: &[u8], split: &str) -> (Vec<(u64, u32)>, (usize, usize), bool) {
    let ref_blocks = reference_scan(data).unwrap();
    let (lo, hi) = split_range(ref_blocks.len(), split);
    let cands: Vec<(u64, u32)> = ref_blocks[lo..hi]
        .iter()
        .map(|rb| (rb.start_bit, rb.level))
        .collect();
    let full = lo == 0 && hi == ref_blocks.len();
    let lo_byte = (cands.first().unwrap().0 / 8) as usize;
    let hi_byte = if hi < ref_blocks.len() {
        (ref_blocks[hi].start_bit / 8) as usize + 8
    } else {
        data.len()
    };
    (cands, (lo_byte, hi_byte.min(data.len())), full)
}

fn cmd_bench_scan(
    corpus_dir: &Path,
    corpus: &str,
    split: &str,
    rounds: usize,
    cold: bool,
    arm_names: &[String],
) {
    let data = load_corpus(corpus_dir, corpus);
    let (split_cands, byte_range, full) = prepare_split(&data, split);
    let arms: Vec<ScanArm> = arm_names.iter().map(|s| ScanArm::from_name(s)).collect();
    let mut workspaces: Vec<ArmWorkspace> = (0..arms.len()).map(|_| ArmWorkspace::default()).collect();
    let mut flush_buf = if cold {
        vec![0u8; 32 * 1024 * 1024]
    } else {
        Vec::new()
    };

    // Warmup + parity check
    let mut want_syms = None;
    for (i, &arm) in arms.iter().enumerate() {
        let (syms, fold) = run_scan_arm(arm, &data, &split_cands, byte_range, full, &mut workspaces[i]);
        std::hint::black_box(fold);
        match want_syms {
            None => want_syms = Some(syms),
            Some(w) => assert_eq!(syms, w, "symbol count mismatch for {}", arm.name()),
        }
    }

    let mut times: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    for r in 0..rounds {
        // Balanced cyclic + reversed rotation per round to cancel thermal/load drift
        let mut order: Vec<usize> = (0..arms.len()).map(|k| (k + r) % arms.len()).collect();
        if r % 2 == 1 {
            order.reverse();
        }
        for idx in order {
            if cold {
                flush_l3(&mut flush_buf);
            }
            let t0 = thread_cpu_ns();
            let (syms, fold) = run_scan_arm(
                arms[idx],
                &data,
                &split_cands,
                byte_range,
                full,
                &mut workspaces[idx],
            );
            let dt = (thread_cpu_ns() - t0) as f64 / 1e6;
            std::hint::black_box((syms, fold));
            times[idx].push(dt);
        }
    }

    let s0_idx = arms.iter().position(|a| matches!(a, ScanArm::S0U16));
    let s1_idx = arms.iter().position(|a| matches!(a, ScanArm::S1U8));
    let s2_idx = arms.iter().position(|a| matches!(a, ScanArm::S2B10_2L));

    let cache_lbl = if cold { "cold32m" } else { "warm" };
    println!(
        "# corpus={corpus} split={split} blocks={} syms={} cache={cache_lbl} rounds={rounds}",
        split_cands.len(),
        want_syms.unwrap()
    );
    println!("arm\tmed_ms\tiqr_ms\tvs_s0\twins_s0\tvs_s1\twins_s1\tvs_s2");
    for (i, &arm) in arms.iter().enumerate() {
        let mut v = times[i].clone();
        let (q25, med, q75) = quantiles(&mut v);
        let fmt_ratio = |ref_i: Option<usize>| -> (String, String) {
            if let Some(ri) = ref_i {
                let mut rs: Vec<f64> = times[i]
                    .iter()
                    .zip(&times[ri])
                    .map(|(a, b)| a / b)
                    .collect();
                let mr = median(&mut rs);
                let wins = times[i].iter().zip(&times[ri]).filter(|(a, b)| a < b).count();
                (format!("{mr:.4}x"), format!("{wins}/{rounds}"))
            } else {
                ("-".into(), "-".into())
            }
        };
        let (rs0, ws0) = fmt_ratio(s0_idx);
        let (rs1, ws1) = fmt_ratio(s1_idx);
        let (rs2, _) = fmt_ratio(s2_idx);
        println!(
            "{}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{}\t{}",
            arm.name(),
            med,
            q75 - q25,
            rs0,
            ws0,
            rs1,
            ws1,
            rs2
        );
    }
}

fn cmd_callgrind_arm(corpus_dir: &Path, corpus: &str, split: &str, arm_name: &str) {
    let data = load_corpus(corpus_dir, corpus);
    let (split_cands, byte_range, full) = prepare_split(&data, split);
    let arm = ScanArm::from_name(arm_name);
    let mut ws = ArmWorkspace::default();
    let (syms, fold) = run_scan_arm(arm, &data, &split_cands, byte_range, full, &mut ws);
    println!(
        "callgrind_done corpus={corpus} split={split} arm={} blocks={} syms={} fold={fold:#x}",
        arm.name(),
        split_cands.len(),
        syms
    );
}

// ============================================================================
// Subcommand: bench-pipeline (Axis C — 2-core parallel scan & end-to-end decode)
// ============================================================================

fn cmd_bench_pipeline(corpus_dir: &Path, rounds: usize) {
    println!("=== Axis C: Multi-Core Parallel Scan & End-to-End Decode (VM 2-vCPU Diagnostic) ===");
    for cname in ["wikidata", "text", "records", "random"] {
        let data = load_corpus(corpus_dir, cname);
        let ref_decoded = mibz2::decode(&data).expect("mibz2::decode ref failed");
        let ref_len = ref_decoded.len();
        let ref_fold = ref_decoded.iter().fold(0u64, |acc, &b| {
            acc.wrapping_mul(131).wrapping_add(b as u64)
        });

        let mut t_1t_s0 = Vec::with_capacity(rounds);
        let mut t_1t_m8 = Vec::with_capacity(rounds);
        let mut t_2t_s1_wall = Vec::with_capacity(rounds);
        let mut t_2t_s1_cpu = Vec::with_capacity(rounds);
        let mut t_2t_m8_wall = Vec::with_capacity(rounds);
        let mut t_2t_m8_cpu = Vec::with_capacity(rounds);

        let (all_cands, byte_range, full) = prepare_split(&data, "all");
        let mut ws0 = ArmWorkspace::default();
        let mut ws8 = ArmWorkspace::default();

        for _ in 0..rounds {
            // 1T S0
            let c0 = process_cpu_ns();
            let (s0, _) = run_scan_arm(ScanArm::S0U16, &data, &all_cands, byte_range, full, &mut ws0);
            t_1t_s0.push((process_cpu_ns() - c0) as f64 / 1e6);

            // 1T M8_regime_paid (full discovery + scan + reconciliation)
            let c1 = process_cpu_ns();
            let (s1, _) =
                run_scan_arm(ScanArm::M8Regime2LPaid, &data, &all_cands, byte_range, full, &mut ws8);
            assert_eq!(s0, s1);
            t_1t_m8.push((process_cpu_ns() - c1) as f64 / 1e6);

            // 2T parallel stripe scan: single-lane B=10 u8 per thread + full bit-chain reconciliation
            let w0 = Instant::now();
            let cp0 = process_cpu_ns();
            let mid = ((data.len() / 2) / 4) * 4;
            let (cb1, rc1, cb2, rc2) = std::thread::scope(|s| {
                let d = &data;
                let h1 = s.spawn(move || {
                    let mut cbits = Vec::new();
                    finder::find_avx2_5n_64b_range(d, 0, mid, &mut cbits);
                    let mut cands = Vec::new();
                    assign_cand_levels(d, &cbits, &mut cands);
                    let mut sc = SingleScratch::default();
                    let mut sb = SymBuf::default();
                    let mut rc = Vec::with_capacity(cands.len());
                    for &(bit, lvl) in &cands {
                        if let Ok(b) = decode_block_u8(d, bit, lvl, BudgetPolicy::Uniform10, &mut sc, sb) {
                            rc.push(BlockReceipt {
                                valid: true,
                                start_bit: b.start_bit,
                                end_bit: b.end_bit,
                                orig_ptr: b.orig_ptr,
                                crc: b.crc,
                                n_syms: b.syms.bytes.len() + 1,
                                fold: b.syms.bytes.len() as u64,
                            });
                            sb = b.syms;
                        } else {
                            rc.push(BlockReceipt::default());
                            sb = SymBuf::default();
                        }
                    }
                    (cbits, rc)
                });
                let h2 = s.spawn(move || {
                    let mut cbits = Vec::new();
                    finder::find_avx2_5n_64b_range(d, mid, d.len(), &mut cbits);
                    let mut cands = Vec::new();
                    assign_cand_levels(d, &cbits, &mut cands);
                    let mut sc = SingleScratch::default();
                    let mut sb = SymBuf::default();
                    let mut rc = Vec::with_capacity(cands.len());
                    for &(bit, lvl) in &cands {
                        if let Ok(b) = decode_block_u8(d, bit, lvl, BudgetPolicy::Uniform10, &mut sc, sb) {
                            rc.push(BlockReceipt {
                                valid: true,
                                start_bit: b.start_bit,
                                end_bit: b.end_bit,
                                orig_ptr: b.orig_ptr,
                                crc: b.crc,
                                n_syms: b.syms.bytes.len() + 1,
                                fold: b.syms.bytes.len() as u64,
                            });
                            sb = b.syms;
                        } else {
                            rc.push(BlockReceipt::default());
                            sb = SymBuf::default();
                        }
                    }
                    (cbits, rc)
                });
                let (a, b) = h1.join().unwrap();
                let (c, e) = h2.join().unwrap();
                (a, b, c, e)
            });
            let mut all_cb = cb1;
            all_cb.extend_from_slice(&cb2);
            let mut all_rc = rc1;
            all_rc.extend_from_slice(&rc2);
            let (_, sy_2t_s1, _) = reconcile_receipts(&data, &all_cb, &all_rc).unwrap();
            t_2t_s1_wall.push(w0.elapsed().as_secs_f64() * 1000.0);
            t_2t_s1_cpu.push((process_cpu_ns() - cp0) as f64 / 1e6);
            assert_eq!(sy_2t_s1, s0);

            // 2T parallel stripe scan: 2-lane RegimeAware per thread + full bit-chain reconciliation
            let w1 = Instant::now();
            let cp1 = process_cpu_ns();
            let (cb1, rc1, cb2, rc2) = std::thread::scope(|s| {
                let d = &data;
                let h1 = s.spawn(move || {
                    let mut cbits = Vec::new();
                    finder::find_avx2_5n_64b_range(d, 0, mid, &mut cbits);
                    let mut cands = Vec::new();
                    assign_cand_levels(d, &cbits, &mut cands);
                    let mut la = LaneState::default();
                    let mut lb = LaneState::default();
                    let mut rc = Vec::new();
                    scan_cands_2lane_recycled(d, &cands, BudgetPolicy::RegimeAware, &mut la, &mut lb, &mut rc);
                    (cbits, rc)
                });
                let h2 = s.spawn(move || {
                    let mut cbits = Vec::new();
                    finder::find_avx2_5n_64b_range(d, mid, d.len(), &mut cbits);
                    let mut cands = Vec::new();
                    assign_cand_levels(d, &cbits, &mut cands);
                    let mut la = LaneState::default();
                    let mut lb = LaneState::default();
                    let mut rc = Vec::new();
                    scan_cands_2lane_recycled(d, &cands, BudgetPolicy::RegimeAware, &mut la, &mut lb, &mut rc);
                    (cbits, rc)
                });
                let (a, b) = h1.join().unwrap();
                let (c, e) = h2.join().unwrap();
                (a, b, c, e)
            });
            let mut all_cb = cb1;
            all_cb.extend_from_slice(&cb2);
            let mut all_rc = rc1;
            all_rc.extend_from_slice(&rc2);
            let (_, sy_2t_m8, _) = reconcile_receipts(&data, &all_cb, &all_rc).unwrap();
            t_2t_m8_wall.push(w1.elapsed().as_secs_f64() * 1000.0);
            t_2t_m8_cpu.push((process_cpu_ns() - cp1) as f64 / 1e6);
            assert_eq!(sy_2t_m8, s0);
        }

        // End-to-end byte-exact decode check using M8_regime_paid symbols -> OpenCells
        {
            let outcome = scan_stream_paid(&data, FinderKind::Avx2_5n64b, 2, BudgetPolicy::RegimeAware)
                .expect("paid scan failed");
            let kernels = Kernels::detect();
            let mut scratch = Scratch::<bwt::OpenCells>::default();
            let mut out_all = Vec::with_capacity(ref_len);
            let mut blk_out = Vec::new();
            for blk in outcome.blocks {
                let mut mib_syms = mibz2::block::Symbols {
                    crc: blk.crc,
                    orig_ptr: blk.orig_ptr,
                    seq_to_unseq: blk.seq_to_unseq,
                    syms: blk.syms.to_u16_vec(),
                    eob: blk.eob,
                    max_len: blk.max_len,
                };
                blk_out.clear();
                decode_block(&mut mib_syms, kernels, &mut scratch, &mut blk_out)
                    .expect("end-to-end OpenCells decode failed");
                out_all.extend_from_slice(&blk_out);
            }
            assert_eq!(out_all.len(), ref_len);
            let got_fold = out_all
                .iter()
                .fold(0u64, |acc, &b| acc.wrapping_mul(131).wrapping_add(b as u64));
            assert_eq!(got_fold, ref_fold, "end-to-end decoded bytes mismatch on {cname}");
        }

        let m_1s0 = median(&mut t_1t_s0);
        let m_1m8 = median(&mut t_1t_m8);
        let m_2s1_w = median(&mut t_2t_s1_wall);
        let m_2s1_c = median(&mut t_2t_s1_cpu);
        let m_2m8_w = median(&mut t_2t_m8_wall);
        let m_2m8_c = median(&mut t_2t_m8_cpu);
        println!(
            "corpus={cname} decoded_bytes={ref_len} parity=EXACT VmHWM={}KiB\n  1T_S0={:.2}ms  1T_M8_regime_paid={:.2}ms ({:.4}x)\n  2T_S1_paid: wall={:.2}ms cpu={:.2}ms\n  2T_M8_regime_paid: wall={:.2}ms ({:.4}x vs 2T_S1, {:.4}x vs 1T_S0) cpu={:.2}ms ({:.4}x vs 2T_S1)",
            vm_hwm_kib(),
            m_1s0,
            m_1m8,
            m_1m8 / m_1s0,
            m_2s1_w,
            m_2s1_c,
            m_2m8_w,
            m_2m8_w / m_2s1_w,
            m_2m8_w / m_1s0,
            m_2m8_c,
            m_2m8_c / m_2s1_c
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: {} <verify|census|bench-finder|bench-scan|callgrind-arm|bench-pipeline> <CORPUS_DIR> [opts]", args[0]);
        std::process::exit(2);
    }
    let cmd = args[1].as_str();
    let corpus_dir = Path::new(&args[2]);
    match cmd {
        "verify" => cmd_verify(corpus_dir),
        "census" => cmd_census(corpus_dir),
        "bench-finder" => {
            let mut rounds = 11usize;
            let mut i = 3;
            while i < args.len() {
                if args[i] == "--rounds" && i + 1 < args.len() {
                    rounds = args[i + 1].parse().unwrap();
                    i += 2;
                } else {
                    i += 1;
                }
            }
            cmd_bench_finder(corpus_dir, rounds);
        }
        "bench-scan" => {
            let mut corpus = "wikidata".to_string();
            let mut split = "dev".to_string();
            let mut rounds = 11usize;
            let mut cold = false;
            let mut arms: Vec<String> = vec![
                "s0_u16",
                "s1_u8",
                "s2_b10_2l",
                "s2_b10_2l_paid",
                "s3_b9_2l",
                "m1_b14k_2l",
                "m2_b12k_2l",
                "m3_b14k_2l_paid",
                "m4_b12k_2l_paid",
                "m5_b8k_3l_paid",
                "m6_ma14k_2l_paid",
                "m7_b14k_2l_f4_paid",
                "m8_regime_2l",
                "m8_regime_2l_paid",
            ]
            .into_iter()
            .map(String::from)
            .collect();
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--corpus" => {
                        corpus = args[i + 1].clone();
                        i += 2;
                    }
                    "--split" => {
                        split = args[i + 1].clone();
                        i += 2;
                    }
                    "--rounds" => {
                        rounds = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--cold" => {
                        cold = true;
                        i += 1;
                    }
                    "--arms" => {
                        arms = args[i + 1].split(',').map(String::from).collect();
                        i += 2;
                    }
                    other => panic!("unknown arg: {other}"),
                }
            }
            cmd_bench_scan(corpus_dir, &corpus, &split, rounds, cold, &arms);
        }
        "callgrind-arm" => {
            let corpus = &args[3];
            let split = &args[4];
            let arm = &args[5];
            cmd_callgrind_arm(corpus_dir, corpus, split, arm);
        }
        "bench-pipeline" => {
            let mut rounds = 7usize;
            if args.len() >= 5 && args[3] == "--rounds" {
                rounds = args[4].parse().unwrap();
            }
            cmd_bench_pipeline(corpus_dir, rounds);
        }
        other => panic!("unknown command: {other}"),
    }
}
