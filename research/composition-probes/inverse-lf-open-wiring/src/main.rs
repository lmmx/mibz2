#![forbid(unsafe_code)]

//! CLI harness for `decoder-composition--inverse-lf-open-wiring`:
//!   - `verify <wikidata.bz2> <guard_dir>`
//!   - `bench <wikidata.bz2> <train|heldout|all> <warm|cold64m> <rounds> <open|full> <out.tsv>`
//!   - `guards <guard_dir> <rounds> <out.tsv>`
//!   - `peakmem <wikidata.bz2> <train|heldout|all>`
//!   - `callgrind <wikidata.bz2> <train|heldout|all> <arm>`

use inverse_lf_open_wiring::open::{Kernel, WireMode};
use mibz2::block::Symbols;
use mibz2::bwt::{InverseBwt, OpenCells};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;
use std::fs;
use std::hint::black_box;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

const COLD_FLUSH_BYTES: usize = 64 * 1024 * 1024;
const TRAIN_OPEN_BLOCKS: usize = 117;

struct ScannedBlock {
    symbols: Symbols,
    runs: Runs,
    n: usize,
    admitted: bool,
    expected_bwt_hash: u64,
    expected_crc: u32,
    expected_final_len: usize,
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Nanosecond thread CPU time from Linux `/proc/thread-self/schedstat` field 0 (100% safe Rust).
fn thread_cpu_ns() -> u64 {
    let s = fs::read_to_string("/proc/thread-self/schedstat")
        .expect("read /proc/thread-self/schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

fn load_blocks(path: &Path, open_only: bool) -> Vec<ScannedBlock> {
    let raw = fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms_buf = Vec::new();
    let mut prod_open = OpenCells::default();
    let mut blocks = Vec::new();

    while let Event::Block { symbols: blk, .. } =
        scanner.next(std::mem::take(&mut syms_buf)).expect("scan")
    {
        let mut r_buf = Runs::default();
        let n = runs::front(&blk, &mut r_buf, kernels).expect("runs::front");
        let rec_len = r_buf.records().len();
        let admitted = rec_len * 64 >= n && rec_len * 100 < n * 21 && n > 0 && n <= 900_000;
        if open_only && !admitted {
            syms_buf = blk.syms;
            continue;
        }
        let mut bwt_out = Vec::with_capacity(n + 64);
        assert!(
            prod_open.invert_runs(&r_buf, n, blk.orig_ptr, &mut bwt_out, kernels),
            "prod OpenCells invert_runs failed"
        );
        let bwt_hash = fnv1a(&bwt_out);
        let mut final_out = Vec::with_capacity(n + 64);
        mibz2::rle::unrle(&bwt_out, &mut final_out, kernels).expect("unrle");
        let crc = mibz2::crc::crc32(&final_out, kernels);
        assert_eq!(crc, blk.crc, "CRC mismatch on load");

        blocks.push(ScannedBlock {
            symbols: blk,
            runs: r_buf,
            n,
            admitted,
            expected_bwt_hash: bwt_hash,
            expected_crc: crc,
            expected_final_len: final_out.len(),
        });
    }
    blocks
}

fn select_split<'a>(blocks: &'a [ScannedBlock], split: &str) -> &'a [ScannedBlock] {
    match split {
        "train" => &blocks[..TRAIN_OPEN_BLOCKS.min(blocks.len())],
        "heldout" => &blocks[TRAIN_OPEN_BLOCKS.min(blocks.len())..],
        "all" => blocks,
        other => panic!("unknown split: {other}"),
    }
}

fn thrash_l3(buf: &mut [u8], seed: u8) {
    let mut acc = seed;
    for chunk in buf.as_chunks_mut::<64>().0 {
        acc = acc.wrapping_add(1);
        chunk[0] = chunk[0].wrapping_add(acc);
    }
    black_box(acc);
}

#[derive(Clone, Copy)]
enum OpenArm {
    C0ProdOpen,
    C1MatchedFwd,
    V1aInvReread,
    V1bInvThinBuf,
    V1cInvThinBufV4,
    V1dInvThinBufU8,
    V2InvLim24Vec4,
    V2InvLim24U8,
    V2InvLim32U8,
}

impl OpenArm {
    fn name(self) -> &'static str {
        match self {
            Self::C0ProdOpen => "c0_prod_open",
            Self::C1MatchedFwd => "c1_matched_fwd",
            Self::V1aInvReread => "v1a_inv_reread",
            Self::V1bInvThinBuf => "v1b_inv_thinbuf",
            Self::V1cInvThinBufV4 => "v1c_inv_thinbuf_v4",
            Self::V1dInvThinBufU8 => "v1d_inv_thinbuf_u8",
            Self::V2InvLim24Vec4 => "v2_inv_lim24_v4",
            Self::V2InvLim24U8 => "v2_inv_lim24_u8",
            Self::V2InvLim32U8 => "v2_inv_lim32_u8",
        }
    }

    fn all() -> &'static [OpenArm] {
        &[
            Self::C0ProdOpen,
            Self::C1MatchedFwd,
            Self::V1aInvReread,
            Self::V1bInvThinBuf,
            Self::V1cInvThinBufV4,
            Self::V1dInvThinBufU8,
            Self::V2InvLim24Vec4,
            Self::V2InvLim24U8,
            Self::V2InvLim32U8,
        ]
    }
}

fn run_open_arm(
    arm: OpenArm,
    blocks: &[ScannedBlock],
    prod: &mut OpenCells,
    kernel: &mut Kernel,
    out: &mut Vec<u8>,
    kernels: Kernels,
) -> u64 {
    let mut check = 0u64;
    for b in blocks {
        match arm {
            OpenArm::C0ProdOpen => {
                assert!(prod.invert_runs(&b.runs, b.n, b.symbols.orig_ptr, out, kernels));
            }
            OpenArm::C1MatchedFwd => {
                kernel.run_fwd(b.runs.records(), b.n, b.symbols.orig_ptr, 16, out);
            }
            OpenArm::V1aInvReread => {
                kernel.run_inv(
                    b.runs.records(),
                    b.n,
                    b.symbols.orig_ptr,
                    16,
                    WireMode::Reread,
                    out,
                );
            }
            OpenArm::V1bInvThinBuf => {
                kernel.run_inv(
                    b.runs.records(),
                    b.n,
                    b.symbols.orig_ptr,
                    16,
                    WireMode::ThinBufBranch,
                    out,
                );
            }
            OpenArm::V1cInvThinBufV4 => {
                kernel.run_inv(
                    b.runs.records(),
                    b.n,
                    b.symbols.orig_ptr,
                    16,
                    WireMode::ThinBufVec4,
                    out,
                );
            }
            OpenArm::V1dInvThinBufU8 => {
                kernel.run_inv(
                    b.runs.records(),
                    b.n,
                    b.symbols.orig_ptr,
                    16,
                    WireMode::ThinBufUncond8,
                    out,
                );
            }
            OpenArm::V2InvLim24Vec4 => {
                kernel.run_inv(
                    b.runs.records(),
                    b.n,
                    b.symbols.orig_ptr,
                    24,
                    WireMode::ThinBufVec4,
                    out,
                );
            }
            OpenArm::V2InvLim24U8 => {
                kernel.run_inv(
                    b.runs.records(),
                    b.n,
                    b.symbols.orig_ptr,
                    24,
                    WireMode::ThinBufUncond8,
                    out,
                );
            }
            OpenArm::V2InvLim32U8 => {
                kernel.run_inv(
                    b.runs.records(),
                    b.n,
                    b.symbols.orig_ptr,
                    32,
                    WireMode::ThinBufUncond8,
                    out,
                );
            }
        }
        debug_assert_eq!(out.len(), b.n);
        // Touch first/mid/last byte cheaply so optimizer cannot elide output while avoiding O(n) hash in timed loop.
        check = check
            .wrapping_mul(1315423911)
            .wrapping_add(u64::from(out[0]))
            .wrapping_add((u64::from(out[b.n / 2]) << 8) | (u64::from(out[b.n - 1]) << 16));
    }
    black_box(check)
}

#[derive(Clone, Copy)]
enum FullArm {
    F0ShippedAvx2,
    F1MatchedFwdAvx2,
    F2InvAvx2MtfL16,
    F3InvAvx2MtfL24,
    F4InvAvx2MtfL32,
    F5InvFusedSafeMtfL16,
    F6InvFusedSafeMtfL24,
    F7InvFusedSafeMtfL32,
    F8ShippedScalarMtf,
}

impl FullArm {
    fn name(self) -> &'static str {
        match self {
            Self::F0ShippedAvx2 => "f0_shipped_avx2_open",
            Self::F1MatchedFwdAvx2 => "f1_matched_fwd_avx2",
            Self::F2InvAvx2MtfL16 => "f2_inv_avx2_mtf_l16",
            Self::F3InvAvx2MtfL24 => "f3_inv_avx2_mtf_l24",
            Self::F4InvAvx2MtfL32 => "f4_inv_avx2_mtf_l32",
            Self::F5InvFusedSafeMtfL16 => "f5_inv_fused_safe_mtf_l16",
            Self::F6InvFusedSafeMtfL24 => "f6_inv_fused_safe_mtf_l24",
            Self::F7InvFusedSafeMtfL32 => "f7_inv_fused_safe_mtf_l32",
            Self::F8ShippedScalarMtf => "f8_shipped_scalar_mtf_open",
        }
    }

    fn all() -> &'static [FullArm] {
        &[
            Self::F0ShippedAvx2,
            Self::F1MatchedFwdAvx2,
            Self::F2InvAvx2MtfL16,
            Self::F3InvAvx2MtfL24,
            Self::F4InvAvx2MtfL32,
            Self::F5InvFusedSafeMtfL16,
            Self::F6InvFusedSafeMtfL24,
            Self::F7InvFusedSafeMtfL32,
            Self::F8ShippedScalarMtf,
        ]
    }
}

#[allow(clippy::too_many_arguments)]
fn run_full_arm(
    arm: FullArm,
    blocks: &[ScannedBlock],
    prod: &mut OpenCells,
    kernel: &mut Kernel,
    runs_scratch: &mut Runs,
    bwt_out: &mut Vec<u8>,
    final_out: &mut Vec<u8>,
    kernels: Kernels,
) -> u64 {
    let mut crc_acc = 0u64;
    for b in blocks {
        match arm {
            FullArm::F0ShippedAvx2 => {
                let n = runs::front(&b.symbols, runs_scratch, kernels).expect("runs::front");
                assert!(prod.invert_runs(runs_scratch, n, b.symbols.orig_ptr, bwt_out, kernels));
            }
            FullArm::F1MatchedFwdAvx2 => {
                let n = runs::front(&b.symbols, runs_scratch, kernels).expect("runs::front");
                kernel.run_fwd(runs_scratch.records(), n, b.symbols.orig_ptr, 16, bwt_out);
            }
            FullArm::F2InvAvx2MtfL16 => {
                let n = runs::front(&b.symbols, runs_scratch, kernels).expect("runs::front");
                kernel.run_inv(
                    runs_scratch.records(),
                    n,
                    b.symbols.orig_ptr,
                    16,
                    WireMode::ThinBufVec4,
                    bwt_out,
                );
            }
            FullArm::F3InvAvx2MtfL24 => {
                let n = runs::front(&b.symbols, runs_scratch, kernels).expect("runs::front");
                kernel.run_inv(
                    runs_scratch.records(),
                    n,
                    b.symbols.orig_ptr,
                    24,
                    WireMode::ThinBufVec4,
                    bwt_out,
                );
            }
            FullArm::F4InvAvx2MtfL32 => {
                let n = runs::front(&b.symbols, runs_scratch, kernels).expect("runs::front");
                kernel.run_inv(
                    runs_scratch.records(),
                    n,
                    b.symbols.orig_ptr,
                    32,
                    WireMode::ThinBufVec4,
                    bwt_out,
                );
            }
            FullArm::F5InvFusedSafeMtfL16 => {
                kernel
                    .run_inv_fused_mtf(&b.symbols, 16, WireMode::ThinBufVec4, bwt_out)
                    .expect("fused mtf");
            }
            FullArm::F6InvFusedSafeMtfL24 => {
                kernel
                    .run_inv_fused_mtf(&b.symbols, 24, WireMode::ThinBufVec4, bwt_out)
                    .expect("fused mtf");
            }
            FullArm::F7InvFusedSafeMtfL32 => {
                kernel
                    .run_inv_fused_mtf(&b.symbols, 32, WireMode::ThinBufVec4, bwt_out)
                    .expect("fused mtf");
            }
            FullArm::F8ShippedScalarMtf => {
                let n = runs::front_scalar(&b.symbols, runs_scratch).expect("runs::front_scalar");
                assert!(prod.invert_runs(runs_scratch, n, b.symbols.orig_ptr, bwt_out, kernels));
            }
        }
        final_out.clear();
        mibz2::rle::unrle(bwt_out, final_out, kernels).expect("unrle");
        let crc = mibz2::crc::crc32(final_out, kernels);
        assert_eq!(crc, b.expected_crc);
        assert_eq!(final_out.len(), b.expected_final_len);
        crc_acc = crc_acc.wrapping_add(u64::from(crc));
    }
    black_box(crc_acc)
}

fn median(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let m = v.len();
    if m % 2 == 1 {
        v[m / 2]
    } else {
        0.5 * (v[m / 2 - 1] + v[m / 2])
    }
}

fn paired_ratio_ci(cand: &[f64], ctrl: &[f64]) -> (f64, f64, f64) {
    let n = cand.len();
    let ratios: Vec<f64> = cand.iter().zip(ctrl).map(|(a, b)| a / b).collect();
    let pt = median(&ratios);
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut boots = Vec::with_capacity(10_000);
    let mut sample = vec![0.0; n];
    for _ in 0..10_000 {
        for slot in &mut sample {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let idx = ((state >> 33) as usize) % n;
            *slot = ratios[idx];
        }
        boots.push(median(&sample));
    }
    boots.sort_by(|a, b| a.total_cmp(b));
    (pt, boots[250], boots[9750])
}

fn cmd_verify(wikidata: &Path, guard_dir: &Path) {
    let kernels = Kernels::detect();
    let mut kernel = Kernel::default();
    let mut out = Vec::new();
    let mut final_out = Vec::new();

    // 1. All 431 Wikidata blocks (including runts and non-Open)
    let all_wiki = load_blocks(wikidata, false);
    let open_count = all_wiki.iter().filter(|b| b.admitted).count();
    println!(
        "Loaded wikidata: {} total blocks, {} Open-admitted blocks",
        all_wiki.len(),
        open_count
    );
    let mut checks = 0usize;
    for (idx, b) in all_wiki.iter().enumerate() {
        for &limit in &[16u32, 24, 32] {
            for &mode in &[
                WireMode::Reread,
                WireMode::ThinBufBranch,
                WireMode::ThinBufVec4,
                WireMode::ThinBufUncond8,
            ] {
                kernel.run_inv(
                    b.runs.records(),
                    b.n,
                    b.symbols.orig_ptr,
                    limit,
                    mode,
                    &mut out,
                );
                assert_eq!(
                    fnv1a(&out),
                    b.expected_bwt_hash,
                    "wikidata block {idx} limit={limit} mode={mode:?} BWT mismatch"
                );
                final_out.clear();
                mibz2::rle::unrle(&out, &mut final_out, kernels).expect("unrle");
                assert_eq!(mibz2::crc::crc32(&final_out, kernels), b.expected_crc);
                assert_eq!(final_out.len(), b.expected_final_len);
                checks += 1;
            }
            let (_, n2) = kernel
                .run_inv_fused_mtf(&b.symbols, limit, WireMode::ThinBufUncond8, &mut out)
                .expect("fused mtf");
            assert_eq!(n2, b.n);
            assert_eq!(
                fnv1a(&out),
                b.expected_bwt_hash,
                "wikidata block {idx} limit={limit} fused_mtf mismatch"
            );
            checks += 1;
        }
    }
    println!(
        "Wikidata exactness PASS: {checks} block-arm checks across all {} blocks",
        all_wiki.len()
    );

    // 2. All 4 guard corpora
    let mut guard_checks = 0usize;
    for gname in [
        "guard_text.bz2",
        "guard_runs.bz2",
        "guard_random.bz2",
        "guard_records.bz2",
    ] {
        let gpath = guard_dir.join(gname);
        let gblocks = load_blocks(&gpath, false);
        for (idx, b) in gblocks.iter().enumerate() {
            for &limit in &[16u32, 24, 32] {
                for &mode in &[
                    WireMode::Reread,
                    WireMode::ThinBufBranch,
                    WireMode::ThinBufVec4,
                    WireMode::ThinBufUncond8,
                ] {
                    kernel.run_inv(
                        b.runs.records(),
                        b.n,
                        b.symbols.orig_ptr,
                        limit,
                        mode,
                        &mut out,
                    );
                    assert_eq!(
                        fnv1a(&out),
                        b.expected_bwt_hash,
                        "{gname} block {idx} limit={limit} mode={mode:?} mismatch"
                    );
                    guard_checks += 1;
                }
                let (_, n2) = kernel
                    .run_inv_fused_mtf(&b.symbols, limit, WireMode::ThinBufVec4, &mut out)
                    .expect("fused mtf guard");
                assert_eq!(n2, b.n);
                assert_eq!(fnv1a(&out), b.expected_bwt_hash);
                guard_checks += 1;
            }
        }
        println!("  {gname}: {} blocks exact", gblocks.len());
    }
    println!("Guard exactness PASS: {guard_checks} block-arm checks");

    // 3. Corrupt stream parity via mibz2::decode
    assert!(mibz2::decode(b"NOT_BZ2").is_err());
    let raw_runs = fs::read(guard_dir.join("guard_runs.bz2")).expect("read guard_runs");
    assert!(mibz2::decode(&raw_runs[..raw_runs.len() / 2]).is_err());
    let mut flipped = raw_runs.clone();
    let mid = flipped.len() / 2;
    flipped[mid] ^= 0xFF;
    assert!(mibz2::decode(&flipped).is_err());
    println!("Corrupt stream parity PASS (NotBz2, truncated, bit-flip CRC)");
}

fn cmd_peakmem(wikidata: &Path, split: &str) {
    let blocks = load_blocks(wikidata, true);
    let slice = select_split(&blocks, split);
    let kernels = Kernels::detect();
    let mut prod = OpenCells::default();
    let mut out = Vec::new();
    println!("arm\tmax_kernel_bytes\tmax_kernel_kib\tdelta_vs_c1_kib");
    let mut c1_peak = 0usize;
    for &arm in OpenArm::all() {
        let mut kernel = Kernel::default();
        let mut peak = 0usize;
        let is_bwd = !matches!(arm, OpenArm::C0ProdOpen | OpenArm::C1MatchedFwd);
        for b in slice {
            run_open_arm(
                arm,
                std::slice::from_ref(b),
                &mut prod,
                &mut kernel,
                &mut out,
                kernels,
            );
            let cur = kernel.allocated_bytes(is_bwd);
            if cur > peak {
                peak = cur;
            }
        }
        if matches!(arm, OpenArm::C1MatchedFwd) {
            c1_peak = peak;
        }
        let delta = (peak as isize - c1_peak as isize) as f64 / 1024.0;
        println!(
            "{}\t{}\t{:.1}\t{:+.1}",
            arm.name(),
            peak,
            peak as f64 / 1024.0,
            delta
        );
    }
}

fn cmd_bench(
    wikidata: &Path,
    split: &str,
    cache: &str,
    rounds: usize,
    scope: &str,
    out_tsv: &Path,
) {
    let cold = match cache {
        "warm" => false,
        "cold64m" => true,
        other => panic!("unknown cache mode: {other}"),
    };
    let blocks = load_blocks(wikidata, true);
    let slice = select_split(&blocks, split);
    let total_bytes: usize = slice.iter().map(|b| b.n).sum();
    let kernels = Kernels::detect();
    let mut thrash = if cold {
        vec![0u8; COLD_FLUSH_BYTES]
    } else {
        Vec::new()
    };

    let mut prod = OpenCells::default();
    let mut kernel = Kernel::default();
    let mut runs_scratch = Runs::default();
    let mut bwt_out = Vec::with_capacity(900_064);
    let mut final_out = Vec::with_capacity(960_000);

    let mut f = fs::File::create(out_tsv).expect("create out tsv");
    writeln!(f, "round\tarm\tcpu_ms\twall_ms\tchecksum").unwrap();

    if scope == "open" {
        let arms = OpenArm::all();
        let na = arms.len();
        // Warmup pass
        for &arm in arms {
            run_open_arm(arm, slice, &mut prod, &mut kernel, &mut bwt_out, kernels);
        }
        let mut cpu_by_arm = vec![Vec::with_capacity(rounds); na];
        let mut wall_by_arm = vec![Vec::with_capacity(rounds); na];
        let mut ref_chk = None;

        for r in 0..rounds {
            for k in 0..na {
                let idx = (r + k) % na;
                let arm = arms[idx];
                if cold {
                    thrash_l3(&mut thrash, (r * 31 + idx) as u8);
                }
                let c0 = thread_cpu_ns();
                let w0 = Instant::now();
                let chk = run_open_arm(arm, slice, &mut prod, &mut kernel, &mut bwt_out, kernels);
                let wall_ms = w0.elapsed().as_secs_f64() * 1e3;
                let cpu_ms = (thread_cpu_ns() - c0) as f64 * 1e-6;
                if let Some(rc) = ref_chk {
                    assert_eq!(chk, rc, "checksum mismatch on arm {}", arm.name());
                } else {
                    ref_chk = Some(chk);
                }
                cpu_by_arm[idx].push(cpu_ms);
                wall_by_arm[idx].push(wall_ms);
                writeln!(f, "{r}\t{}\t{cpu_ms:.4}\t{wall_ms:.4}\t{chk}", arm.name()).unwrap();
            }
        }
        let c0_spread = cpu_by_arm[0].iter().cloned().fold(0.0f64, f64::max)
            / cpu_by_arm[0].iter().cloned().fold(f64::INFINITY, f64::min);
        let c1_spread = cpu_by_arm[1].iter().cloned().fold(0.0f64, f64::max)
            / cpu_by_arm[1].iter().cloned().fold(f64::INFINITY, f64::min);
        let valid = c0_spread <= 1.25 && c1_spread <= 1.25;
        println!(
            "=== OPEN split={split} ({} blks, {:.2} MB) cache={cache} rounds={rounds} c0_spread={c0_spread:.4} c1_spread={c1_spread:.4} VALID={valid} ===",
            slice.len(),
            total_bytes as f64 / 1e6
        );
        println!(
            "{:<22} {:>10} {:>10} {:>26} {:>26}",
            "arm", "cpu_ms", "wall_ms", "vs_c1 [95% CI]", "vs_c0 [95% CI]"
        );
        for (i, arm) in arms.iter().enumerate() {
            let cm = median(&cpu_by_arm[i]);
            let wm = median(&wall_by_arm[i]);
            let (r1, lo1, hi1) = paired_ratio_ci(&cpu_by_arm[i], &cpu_by_arm[1]);
            let (r0, lo0, hi0) = paired_ratio_ci(&cpu_by_arm[i], &cpu_by_arm[0]);
            println!(
                "{:<22} {:>10.3} {:>10.3} {:>6.4} [{:.4}, {:.4}] {:>6.4} [{:.4}, {:.4}]",
                arm.name(),
                cm,
                wm,
                r1,
                lo1,
                hi1,
                r0,
                lo0,
                hi0
            );
        }
    } else if scope == "full" {
        let arms = FullArm::all();
        let na = arms.len();
        for &arm in arms {
            run_full_arm(
                arm,
                slice,
                &mut prod,
                &mut kernel,
                &mut runs_scratch,
                &mut bwt_out,
                &mut final_out,
                kernels,
            );
        }
        let mut cpu_by_arm = vec![Vec::with_capacity(rounds); na];
        let mut wall_by_arm = vec![Vec::with_capacity(rounds); na];
        let mut ref_chk = None;

        for r in 0..rounds {
            for k in 0..na {
                let idx = (r + k) % na;
                let arm = arms[idx];
                if cold {
                    thrash_l3(&mut thrash, (r * 31 + idx) as u8);
                }
                let c0 = thread_cpu_ns();
                let w0 = Instant::now();
                let chk = run_full_arm(
                    arm,
                    slice,
                    &mut prod,
                    &mut kernel,
                    &mut runs_scratch,
                    &mut bwt_out,
                    &mut final_out,
                    kernels,
                );
                let wall_ms = w0.elapsed().as_secs_f64() * 1e3;
                let cpu_ms = (thread_cpu_ns() - c0) as f64 * 1e-6;
                if let Some(rc) = ref_chk {
                    assert_eq!(chk, rc, "checksum mismatch on arm {}", arm.name());
                } else {
                    ref_chk = Some(chk);
                }
                cpu_by_arm[idx].push(cpu_ms);
                wall_by_arm[idx].push(wall_ms);
                writeln!(f, "{r}\t{}\t{cpu_ms:.4}\t{wall_ms:.4}\t{chk}", arm.name()).unwrap();
            }
        }
        let f0_spread = cpu_by_arm[0].iter().cloned().fold(0.0f64, f64::max)
            / cpu_by_arm[0].iter().cloned().fold(f64::INFINITY, f64::min);
        let valid = f0_spread <= 1.25;
        println!(
            "=== FULL (MTF+C+E+RLE1+CRC) split={split} ({} blks, {:.2} MB) cache={cache} rounds={rounds} f0_spread={f0_spread:.4} VALID={valid} ===",
            slice.len(),
            total_bytes as f64 / 1e6
        );
        println!(
            "{:<26} {:>10} {:>10} {:>26} {:>26}",
            "arm", "cpu_ms", "wall_ms", "vs_f0_shipped [95% CI]", "vs_f1_matched [95% CI]"
        );
        for (i, arm) in arms.iter().enumerate() {
            let cm = median(&cpu_by_arm[i]);
            let wm = median(&wall_by_arm[i]);
            let (r0, lo0, hi0) = paired_ratio_ci(&cpu_by_arm[i], &cpu_by_arm[0]);
            let (r1, lo1, hi1) = paired_ratio_ci(&cpu_by_arm[i], &cpu_by_arm[1]);
            println!(
                "{:<26} {:>10.3} {:>10.3} {:>6.4} [{:.4}, {:.4}] {:>6.4} [{:.4}, {:.4}]",
                arm.name(),
                cm,
                wm,
                r0,
                lo0,
                hi0,
                r1,
                lo1,
                hi1
            );
        }
    } else {
        panic!("unknown scope: {scope}");
    }
}

fn cmd_guards(guard_dir: &Path, rounds: usize, out_tsv: &Path) {
    let kernels = Kernels::detect();
    let mut prod = OpenCells::default();
    let mut kernel = Kernel::default();
    let mut bwt_out = Vec::with_capacity(900_064);
    let mut final_out = Vec::with_capacity(960_000);
    let mut f = fs::File::create(out_tsv).expect("create guards tsv");
    writeln!(f, "corpus\tround\tarm\tcpu_ms\twall_ms").unwrap();

    for gname in [
        "guard_text.bz2",
        "guard_runs.bz2",
        "guard_random.bz2",
        "guard_records.bz2",
    ] {
        let blocks = load_blocks(&guard_dir.join(gname), false);
        let open_blks: Vec<&ScannedBlock> = blocks.iter().filter(|b| b.admitted).collect();
        // Repeat enough iterations per round so CPU time >= ~40 ms (avoids sub-ms noise).
        let reps = if gname == "guard_runs.bz2" { 16 } else { 4 };
        let mut cpu_c0 = Vec::with_capacity(rounds);
        let mut cpu_c1 = Vec::with_capacity(rounds);
        let mut cpu_v1 = Vec::with_capacity(rounds);
        let mut cpu_v2 = Vec::with_capacity(rounds);

        for r in 0..rounds {
            for arm_idx in 0..4 {
                let idx = (r + arm_idx) % 4;
                let c0 = thread_cpu_ns();
                let w0 = Instant::now();
                for _ in 0..reps {
                    for b in &blocks {
                        if b.admitted {
                            match idx {
                                0 => {
                                    assert!(prod.invert_runs(
                                        &b.runs,
                                        b.n,
                                        b.symbols.orig_ptr,
                                        &mut bwt_out,
                                        kernels
                                    ));
                                }
                                1 => {
                                    kernel.run_fwd(
                                        b.runs.records(),
                                        b.n,
                                        b.symbols.orig_ptr,
                                        16,
                                        &mut bwt_out,
                                    );
                                }
                                2 => {
                                    kernel.run_inv(
                                        b.runs.records(),
                                        b.n,
                                        b.symbols.orig_ptr,
                                        16,
                                        WireMode::ThinBufVec4,
                                        &mut bwt_out,
                                    );
                                }
                                _ => {
                                    kernel.run_inv(
                                        b.runs.records(),
                                        b.n,
                                        b.symbols.orig_ptr,
                                        24,
                                        WireMode::ThinBufVec4,
                                        &mut bwt_out,
                                    );
                                }
                            }
                        } else {
                            assert!(prod.invert_runs(
                                &b.runs,
                                b.n,
                                b.symbols.orig_ptr,
                                &mut bwt_out,
                                kernels
                            ));
                        }
                        final_out.clear();
                        mibz2::rle::unrle(&bwt_out, &mut final_out, kernels).expect("unrle");
                        let crc = mibz2::crc::crc32(&final_out, kernels);
                        assert_eq!(crc, b.expected_crc);
                    }
                }
                let wall_ms = w0.elapsed().as_secs_f64() * 1e3;
                let cpu_ms = (thread_cpu_ns() - c0) as f64 * 1e-6;
                let name = match idx {
                    0 => "c0_prod_open",
                    1 => "c1_matched_fwd",
                    2 => "v1c_inv_l16",
                    _ => "v2_inv_l24",
                };
                writeln!(f, "{gname}\t{r}\t{name}\t{cpu_ms:.4}\t{wall_ms:.4}").unwrap();
                match idx {
                    0 => cpu_c0.push(cpu_ms),
                    1 => cpu_c1.push(cpu_ms),
                    2 => cpu_v1.push(cpu_ms),
                    _ => cpu_v2.push(cpu_ms),
                }
            }
        }
        let spread = cpu_c0.iter().cloned().fold(0.0f64, f64::max)
            / cpu_c0.iter().cloned().fold(f64::INFINITY, f64::min);
        let (r1, lo1, hi1) = paired_ratio_ci(&cpu_v1, &cpu_c0);
        let (r2, lo2, hi2) = paired_ratio_ci(&cpu_v2, &cpu_c0);
        println!(
            "{gname:<18} blks={:<2} open={:<2} reps={reps:<2} c0={:>7.2}ms spread={spread:.3} v1c/c0={r1:.4} [{lo1:.4},{hi1:.4}] v2_l24/c0={r2:.4} [{lo2:.4},{hi2:.4}]",
            blocks.len(),
            open_blks.len(),
            median(&cpu_c0)
        );
    }
}

fn load_blocks_fast(path: &Path, open_only: bool) -> Vec<ScannedBlock> {
    let raw = fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms_buf = Vec::new();
    let mut blocks = Vec::new();
    while let Event::Block { symbols: blk, .. } =
        scanner.next(std::mem::take(&mut syms_buf)).expect("scan")
    {
        let mut r_buf = Runs::default();
        let n = runs::front(&blk, &mut r_buf, kernels).expect("runs::front");
        let rec_len = r_buf.records().len();
        let admitted = rec_len * 64 >= n && rec_len * 100 < n * 21 && n > 0 && n <= 900_000;
        if open_only && !admitted {
            syms_buf = blk.syms;
            continue;
        }
        blocks.push(ScannedBlock {
            symbols: blk,
            runs: r_buf,
            n,
            admitted,
            expected_bwt_hash: 0,
            expected_crc: 0,
            expected_final_len: 0,
        });
    }
    blocks
}

fn cmd_phases(wikidata: &Path, split: &str, rounds: usize) {
    let blocks = load_blocks_fast(wikidata, true);
    let slice = select_split(&blocks, split);
    let mut kernel = Kernel::default();
    let mut out = Vec::with_capacity(900_064);
    println!(
        "{:<20} {:>8} {:>8} {:>8} {:>8} {:>8} {:>9}",
        "arm", "pass1", "induced", "align", "wire", "walk", "total_ms"
    );
    let arms: &[(&str, Option<(u32, WireMode)>)] = &[
        ("c1_matched_fwd", None),
        ("v1a_inv_reread", Some((16, WireMode::Reread))),
        ("v1b_inv_thinbuf", Some((16, WireMode::ThinBufBranch))),
        ("v1c_inv_thinbuf_v4", Some((16, WireMode::ThinBufVec4))),
        ("v1d_inv_thinbuf_u8", Some((16, WireMode::ThinBufUncond8))),
        ("v2_inv_lim24_u8", Some((24, WireMode::ThinBufUncond8))),
        ("v2_inv_lim32_u8", Some((32, WireMode::ThinBufUncond8))),
    ];
    for &(name, cfg) in arms {
        // 1 warmup
        for b in slice {
            match cfg {
                None => {
                    kernel.run_fwd_phased(b.runs.records(), b.n, b.symbols.orig_ptr, 16, &mut out);
                }
                Some((lim, mode)) => {
                    kernel.run_inv_phased(
                        b.runs.records(),
                        b.n,
                        b.symbols.orig_ptr,
                        lim,
                        mode,
                        &mut out,
                    );
                }
            }
        }
        let mut p_vecs = [
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ];
        for _ in 0..rounds {
            let mut sum = [0u64; 5];
            for b in slice {
                let t = match cfg {
                    None => kernel.run_fwd_phased(
                        b.runs.records(),
                        b.n,
                        b.symbols.orig_ptr,
                        16,
                        &mut out,
                    ),
                    Some((lim, mode)) => kernel.run_inv_phased(
                        b.runs.records(),
                        b.n,
                        b.symbols.orig_ptr,
                        lim,
                        mode,
                        &mut out,
                    ),
                };
                for k in 0..5 {
                    sum[k] += t[k];
                }
            }
            let tot: u64 = sum.iter().sum();
            for k in 0..5 {
                p_vecs[k].push(sum[k] as f64 * 1e-6);
            }
            p_vecs[5].push(tot as f64 * 1e-6);
        }
        println!(
            "{:<20} {:>8.2} {:>8.2} {:>8.2} {:>8.2} {:>8.2} {:>9.2}",
            name,
            median(&p_vecs[0]),
            median(&p_vecs[1]),
            median(&p_vecs[2]),
            median(&p_vecs[3]),
            median(&p_vecs[4]),
            median(&p_vecs[5]),
        );
    }
}

fn cmd_callgrind(wikidata: &Path, split: &str, arm_name: &str) {
    let blocks = load_blocks_fast(wikidata, true);
    let slice = select_split(&blocks, split);
    let kernels = Kernels::detect();
    let mut prod = OpenCells::default();
    let mut kernel = Kernel::default();
    let mut runs_scratch = Runs::default();
    let mut bwt_out = Vec::with_capacity(900_064);
    let mut final_out = Vec::with_capacity(960_000);
    let chk = match arm_name {
        "c1_fwd" => run_open_arm(
            OpenArm::C1MatchedFwd,
            slice,
            &mut prod,
            &mut kernel,
            &mut bwt_out,
            kernels,
        ),
        "v1a_reread" => run_open_arm(
            OpenArm::V1aInvReread,
            slice,
            &mut prod,
            &mut kernel,
            &mut bwt_out,
            kernels,
        ),
        "v1b_thinbuf" => run_open_arm(
            OpenArm::V1bInvThinBuf,
            slice,
            &mut prod,
            &mut kernel,
            &mut bwt_out,
            kernels,
        ),
        "v1c_vec4" => run_open_arm(
            OpenArm::V1cInvThinBufV4,
            slice,
            &mut prod,
            &mut kernel,
            &mut bwt_out,
            kernels,
        ),
        "v1d_u8" => run_open_arm(
            OpenArm::V1dInvThinBufU8,
            slice,
            &mut prod,
            &mut kernel,
            &mut bwt_out,
            kernels,
        ),
        "v2_lim24" => run_open_arm(
            OpenArm::V2InvLim24U8,
            slice,
            &mut prod,
            &mut kernel,
            &mut bwt_out,
            kernels,
        ),
        "v2_lim32" => run_open_arm(
            OpenArm::V2InvLim32U8,
            slice,
            &mut prod,
            &mut kernel,
            &mut bwt_out,
            kernels,
        ),
        "f0_shipped" => run_full_arm(
            FullArm::F0ShippedAvx2,
            slice,
            &mut prod,
            &mut kernel,
            &mut runs_scratch,
            &mut bwt_out,
            &mut final_out,
            kernels,
        ),
        "f2_inv_l16" => run_full_arm(
            FullArm::F2InvAvx2MtfL16,
            slice,
            &mut prod,
            &mut kernel,
            &mut runs_scratch,
            &mut bwt_out,
            &mut final_out,
            kernels,
        ),
        "f5_fused_l16" => run_full_arm(
            FullArm::F5InvFusedSafeMtfL16,
            slice,
            &mut prod,
            &mut kernel,
            &mut runs_scratch,
            &mut bwt_out,
            &mut final_out,
            kernels,
        ),
        other => panic!("unknown callgrind arm: {other}"),
    };
    println!(
        "callgrind arm={arm_name} split={split} blocks={} chk={chk}",
        slice.len()
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "usage: inverse-lf-open-wiring <verify|peakmem|phases|bench|guards|callgrind> ..."
        );
        std::process::exit(2);
    }
    match args[1].as_str() {
        "verify" => cmd_verify(Path::new(&args[2]), Path::new(&args[3])),
        "peakmem" => cmd_peakmem(Path::new(&args[2]), &args[3]),
        "phases" => cmd_phases(
            Path::new(&args[2]),
            &args[3],
            args[4].parse().expect("rounds"),
        ),
        "bench" => cmd_bench(
            Path::new(&args[2]),
            &args[3],
            &args[4],
            args[5].parse().expect("rounds"),
            &args[6],
            Path::new(&args[7]),
        ),
        "guards" => cmd_guards(
            Path::new(&args[2]),
            args[3].parse().expect("rounds"),
            Path::new(&args[4]),
        ),
        "callgrind" => cmd_callgrind(Path::new(&args[2]), &args[3], &args[4]),
        other => panic!("unknown subcommand: {other}"),
    }
}
