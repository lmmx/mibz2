#![forbid(unsafe_code)]

use mibz2::block::Symbols;
use mibz2::bwt::{InverseBwt, OpenCells, Segmented};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode, decode_block, ErrorKind, Kernels, Scratch};
use openlf_decoupled_overlaid::open_fwd::{OpenFwdSotaCells, OpenFwdSotaKernel};
use openlf_decoupled_overlaid::open_lf::{
    open_cap, Cap, LfConfig, LfWalkKind, OpenLfCells, OpenLfKernel, WireVariant,
};
use std::env;
use std::fs;
use std::hint::black_box;
use std::path::Path;
use std::time::Instant;

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }
    fn usize(&mut self, bound: usize) -> usize {
        ((self.next() >> 16) as usize) % bound
    }
}

fn plain_inverse(l: &[u8], p: u32) -> Vec<u8> {
    let mut counts = [0u32; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut out = Vec::new();
    mibz2::bwt::Plain::default().invert(l, &counts, p, &mut out);
    out
}

fn column_to_records(l: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < l.len() {
        let b = l[i];
        let mut w = 1usize;
        while i + w < l.len() && l[i + w] == b {
            w += 1;
        }
        let mut left = w;
        while left > 0 {
            let take = left.min(127);
            recs.push((u16::from(b) << 8) | (take as u16));
            left -= take;
        }
        i += w;
    }
    recs
}

fn scan_bz2(path: &Path) -> Vec<Symbols> {
    let data = fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut blocks = Vec::new();
    while let Event::Block { symbols, .. } = scanner
        .next(Vec::new())
        .unwrap_or_else(|e| panic!("scan {}: {e:?}", path.display()))
    {
        blocks.push(symbols);
    }
    blocks
}

fn read_schedstat_cpu_ns() -> u64 {
    fs::read_to_string("/proc/self/schedstat")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse().ok())
        .unwrap_or(0)
}

fn read_vm_hwm_kib() -> u64 {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|text| {
            text.lines().find_map(|l| {
                l.strip_prefix("VmHWM:")?
                    .split_whitespace()
                    .next()?
                    .parse()
                    .ok()
            })
        })
        .unwrap_or(0)
}

struct PreparedBlock {
    runs: Runs,
    n: usize,
    orig_ptr: u32,
}

fn prepare_runs(blocks: &[Symbols], k: Kernels) -> Vec<PreparedBlock> {
    let mut out = Vec::with_capacity(blocks.len());
    for sym in blocks {
        let mut r = Runs::default();
        let n = runs::front(sym, &mut r, k).expect("runs::front");
        out.push(PreparedBlock {
            runs: r,
            n,
            orig_ptr: sym.orig_ptr,
        });
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Arm {
    CtrlShipped,
    CtrlFwdSota,
    CtrlFwdSotaLit,
    LfC4L16,
    LfD4S16,
    LfD8S16,
    LfD8S32B64,
    LfD8S32B128,
    LfD8S32B128Fast4,
    LfD8S32B128Lit,
    LfD8S48B128,
    LfD10S32B128,
    LfD12S32B128,
    LfRevFwdK8S32,
    LfRevFwdK8S32Lit,
    LfD8S32L24,
    LfD8S32L32,
    CtrlSegmented,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::CtrlShipped => "ctrl_shipped",
            Arm::CtrlFwdSota => "ctrl_fwd_sota",
            Arm::CtrlFwdSotaLit => "ctrl_fwd_sota_lit",
            Arm::LfC4L16 => "lf_c4_l16",
            Arm::LfD4S16 => "lf_d4_s16_b128",
            Arm::LfD8S16 => "lf_d8_s16_b128",
            Arm::LfD8S32B64 => "lf_d8_s32_b64",
            Arm::LfD8S32B128 => "lf_d8_s32_b128",
            Arm::LfD8S32B128Fast4 => "lf_d8_s32_fast4",
            Arm::LfD8S32B128Lit => "lf_d8_s32_lit",
            Arm::LfD8S48B128 => "lf_d8_s48_b128",
            Arm::LfD10S32B128 => "lf_d10_s32_b128",
            Arm::LfD12S32B128 => "lf_d12_s32_b128",
            Arm::LfRevFwdK8S32 => "lf_revfwd_k8_s32",
            Arm::LfRevFwdK8S32Lit => "lf_revfwd_k8_lit",
            Arm::LfD8S32L24 => "lf_d8_s32_l24",
            Arm::LfD8S32L32 => "lf_d8_s32_l32",
            Arm::CtrlSegmented => "ctrl_segmented",
        }
    }

    fn from_name(s: &str) -> Option<Self> {
        let all = [
            Arm::CtrlShipped,
            Arm::CtrlFwdSota,
            Arm::CtrlFwdSotaLit,
            Arm::LfC4L16,
            Arm::LfD4S16,
            Arm::LfD8S16,
            Arm::LfD8S32B64,
            Arm::LfD8S32B128,
            Arm::LfD8S32B128Fast4,
            Arm::LfD8S32B128Lit,
            Arm::LfD8S48B128,
            Arm::LfD10S32B128,
            Arm::LfD12S32B128,
            Arm::LfRevFwdK8S32,
            Arm::LfRevFwdK8S32Lit,
            Arm::LfD8S32L24,
            Arm::LfD8S32L32,
            Arm::CtrlSegmented,
        ];
        all.into_iter().find(|a| a.name() == s)
    }

    fn lf_config(self) -> Option<LfConfig> {
        Some(match self {
            Arm::LfC4L16 => LfConfig::COUPLED4_L16,
            Arm::LfD4S16 => LfConfig {
                limit: 16,
                walk: LfWalkKind::BackRaK4S16B128,
                wire: WireVariant::Fast8,
            },
            Arm::LfD8S16 => LfConfig {
                limit: 16,
                walk: LfWalkKind::BackRaK8S16B128,
                wire: WireVariant::Fast8,
            },
            Arm::LfD8S32B64 => LfConfig {
                limit: 16,
                walk: LfWalkKind::BackRaK8S32B64,
                wire: WireVariant::Fast8,
            },
            Arm::LfD8S32B128 => LfConfig::BACKRA_K8_S32_B128_L16,
            Arm::LfD8S32B128Fast4 => LfConfig {
                limit: 16,
                walk: LfWalkKind::BackRaK8S32B128,
                wire: WireVariant::Fast4,
            },
            Arm::LfD8S32B128Lit => LfConfig {
                limit: 16,
                walk: LfWalkKind::BackRaK8S32B128Lit,
                wire: WireVariant::Fast8,
            },
            Arm::LfD8S48B128 => LfConfig {
                limit: 16,
                walk: LfWalkKind::BackRaK8S48B128,
                wire: WireVariant::Fast8,
            },
            Arm::LfD10S32B128 => LfConfig {
                limit: 16,
                walk: LfWalkKind::BackRaK10S32B128,
                wire: WireVariant::Fast8,
            },
            Arm::LfD12S32B128 => LfConfig {
                limit: 16,
                walk: LfWalkKind::BackRaK12S32B128,
                wire: WireVariant::Fast8,
            },
            Arm::LfRevFwdK8S32 => LfConfig::REVFWD_K8_S32_B128_L16,
            Arm::LfRevFwdK8S32Lit => LfConfig {
                limit: 16,
                walk: LfWalkKind::RevFwdK8S32B128Lit,
                wire: WireVariant::Fast8,
            },
            Arm::LfD8S32L24 => LfConfig::BACKRA_K8_S32_B128_L24,
            Arm::LfD8S32L32 => LfConfig::BACKRA_K8_S32_B128_L32,
            _ => return None,
        })
    }
}

fn verify_column_all(
    lf_k: &mut OpenLfKernel,
    fwd_k: &mut OpenFwdSotaKernel,
    l: &[u8],
    p: u32,
    limits: &[u32],
    checks: &mut usize,
) {
    let recs = column_to_records(l);
    let want = plain_inverse(l, p);
    let mut out = Vec::new();

    // Test Ctrl_Fwd_Sota at limit=16
    if limits.contains(&16) {
        out.clear();
        out.extend(want.iter().map(|&b| !b));
        assert!(fwd_k.try_run(&recs, l.len(), p, Cap::NONE, &mut out));
        assert_eq!(out, want, "Ctrl_Fwd_Sota mismatch n={} p={}", l.len(), p);
        *checks += 1;
    }

    let walk_modes = [
        LfWalkKind::Coupled4,
        LfWalkKind::BackRaK4S16B128,
        LfWalkKind::BackRaK8S16B128,
        LfWalkKind::BackRaK8S32B128,
        LfWalkKind::BackRaK8S32B128Lit,
        LfWalkKind::BackRaK12S32B128,
        LfWalkKind::RevFwdK8S32B128,
        LfWalkKind::RevFwdK8S32B128Lit,
    ];
    for &limit in limits {
        for &walk in &walk_modes {
            let cfg = LfConfig {
                limit,
                walk,
                wire: WireVariant::Fast8,
            };
            out.clear();
            out.extend(want.iter().map(|&b| !b));
            let res = lf_k.try_run(&recs, l.len(), p, cfg, Cap::NONE, &mut out);
            assert!(res.is_some());
            assert_eq!(
                out,
                want,
                "OpenLF mismatch walk={walk:?} limit={limit} n={} p={}",
                l.len(),
                p
            );
            *checks += 1;
        }
    }
}

fn cmd_verify(corpora_dir: &Path) {
    let mut lf_k = OpenLfKernel::default();
    let mut fwd_k = OpenFwdSotaKernel::default();
    let mut checks = 0usize;

    // 1. Exhaustive binary n = 1..=8
    let mut bin_checks = 0usize;
    for n in 1..=8usize {
        for mask in 0..(1u32 << n) {
            let l: Vec<u8> = (0..n).map(|i| b'a' + ((mask >> i) & 1) as u8).collect();
            for p in 0..n as u32 {
                verify_column_all(
                    &mut lf_k,
                    &mut fwd_k,
                    &l,
                    p,
                    &[1, 2, 3, 4, 16],
                    &mut bin_checks,
                );
            }
        }
    }
    checks += bin_checks;
    println!("PASS exhaustive binary n=1..=8: {bin_checks} checks");

    // 2. Exhaustive ternary n = 1..=5
    let mut ter_checks = 0usize;
    for n in 1..=5usize {
        let total = 3usize.pow(n as u32);
        for code in 0..total {
            let mut x = code;
            let mut l = Vec::with_capacity(n);
            for _ in 0..n {
                l.push(b'a' + (x % 3) as u8);
                x /= 3;
            }
            for p in 0..n as u32 {
                verify_column_all(&mut lf_k, &mut fwd_k, &l, p, &[1, 2, 16], &mut ter_checks);
            }
        }
    }
    checks += ter_checks;
    println!("PASS exhaustive ternary n=1..=5: {ter_checks} checks");

    // 3. Edge cases & boundary stress: single-byte, periodic, LONG > 4096, m in {255,256,257,65535,65536}, anchor-hit boundaries, 250 seeded
    let mut edge_checks = 0usize;
    for &n in &[1usize, 2, 16, 255, 256, 257, 1024, 4096, 8192] {
        let l = vec![b'Z'; n];
        for &p in &[0u32, (n / 2) as u32, (n - 1) as u32] {
            verify_column_all(&mut lf_k, &mut fwd_k, &l, p, &[1, 16], &mut edge_checks);
        }
    }
    // Multi-cycle periodic columns
    for &(period, reps) in &[(2usize, 300), (3, 250), (5, 200), (7, 150), (13, 80)] {
        let mut l = Vec::with_capacity(period * reps);
        for _ in 0..reps {
            for b in 0..period {
                l.push(b'A' + b as u8);
            }
        }
        verify_column_all(&mut lf_k, &mut fwd_k, &l, 0, &[1, 16], &mut edge_checks);
        verify_column_all(
            &mut lf_k,
            &mut fwd_k,
            &l,
            (l.len() / 2) as u32,
            &[1, 16],
            &mut edge_checks,
        );
    }
    // Very long word (> 4096 bytes spanning multiple 2 KiB and 4 KiB slabs)
    {
        let mut l = Vec::with_capacity(12000);
        l.extend(std::iter::repeat_n(b'a', 5500));
        l.push(b'b');
        l.extend(std::iter::repeat_n(b'c', 5500));
        l.push(b'd');
        for _ in 0..300 {
            l.push(b'e');
            l.push(b'f');
        }
        for &p in &[0u32, 2750, 5500, 8000, (l.len() - 1) as u32] {
            verify_column_all(
                &mut lf_k,
                &mut fwd_k,
                &l,
                p,
                &[16, 24, 32],
                &mut edge_checks,
            );
        }
    }
    // Exact m boundary stress: m = 255, 256, 257, and > 65536 (multi-epoch OutQ16 + large m)
    let mut rng = Lcg(0xDEAD_BEEF_CAFE_BABEu64);
    for &target_n in &[300usize, 512, 1024, 4096, 70_000] {
        let mut l = Vec::with_capacity(target_n);
        let alpha = if target_n > 10_000 { 16 } else { 4 };
        while l.len() < target_n {
            let b = b'a' + rng.usize(alpha) as u8;
            let w = if rng.usize(5) == 0 {
                rng.usize(40) + 17
            } else {
                rng.usize(4) + 1
            };
            let take = w.min(target_n - l.len());
            l.extend(std::iter::repeat_n(b, take));
        }
        let p = rng.usize(l.len()) as u32;
        verify_column_all(
            &mut lf_k,
            &mut fwd_k,
            &l,
            p,
            &[16, 24, 32],
            &mut edge_checks,
        );
    }
    // 250 seeded random columns
    for _ in 0..250 {
        let n = rng.usize(1800) + 20;
        let alpha = rng.usize(8) + 2;
        let mut l = Vec::with_capacity(n);
        while l.len() < n {
            let b = b'a' + rng.usize(alpha) as u8;
            let w = if rng.usize(4) == 0 {
                rng.usize(30) + 1
            } else {
                rng.usize(3) + 1
            };
            let take = w.min(n - l.len());
            l.extend(std::iter::repeat_n(b, take));
        }
        let p = rng.usize(l.len()) as u32;
        verify_column_all(
            &mut lf_k,
            &mut fwd_k,
            &l,
            p,
            &[16, 24, 32],
            &mut edge_checks,
        );
    }
    checks += edge_checks;
    println!("PASS edge & stress suite: {edge_checks} checks");

    // 4. Real-corpus parity across every .bz2 file in corpora_dir
    let k = Kernels::detect();
    let mut entries: Vec<_> = fs::read_dir(corpora_dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", corpora_dir.display()))
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bz2"))
        .collect();
    entries.sort();

    let test_arms = [
        Arm::CtrlFwdSota,
        Arm::CtrlFwdSotaLit,
        Arm::LfC4L16,
        Arm::LfD4S16,
        Arm::LfD8S16,
        Arm::LfD8S32B64,
        Arm::LfD8S32B128,
        Arm::LfD8S32B128Fast4,
        Arm::LfD8S32B128Lit,
        Arm::LfD8S48B128,
        Arm::LfD10S32B128,
        Arm::LfD12S32B128,
        Arm::LfRevFwdK8S32,
        Arm::LfRevFwdK8S32Lit,
        Arm::LfD8S32L24,
        Arm::LfD8S32L32,
    ];
    let mut corpus_blocks = 0usize;
    let mut corpus_checks = 0usize;
    for path in &entries {
        let raw_bz2 = fs::read(path).unwrap();
        let ref_bytes = decode(&raw_bz2).expect("mibz2::decode reference");
        let blocks = scan_bz2(path);
        corpus_blocks += blocks.len();

        // Check full-worker decode_block parity for all arms
        for &arm in &test_arms {
            let mut got = Vec::with_capacity(ref_bytes.len());
            let mut blk_out = Vec::new();
            match arm {
                Arm::CtrlFwdSota | Arm::CtrlFwdSotaLit => {
                    OpenFwdSotaCells::set_next_default_lit(arm == Arm::CtrlFwdSotaLit);
                    let mut scratch = Scratch::<OpenFwdSotaCells>::default();
                    for sym in &blocks {
                        blk_out.clear();
                        let crc = decode_block(sym, k, &mut scratch, &mut blk_out).expect("decode");
                        assert_eq!(crc, sym.crc);
                        got.extend_from_slice(&blk_out);
                    }
                }
                _ => {
                    let cfg = arm.lf_config().unwrap();
                    OpenLfCells::set_next_default_cfg(cfg);
                    let mut scratch = Scratch::<OpenLfCells>::default();
                    for sym in &blocks {
                        blk_out.clear();
                        let crc = decode_block(sym, k, &mut scratch, &mut blk_out).expect("decode");
                        assert_eq!(crc, sym.crc);
                        got.extend_from_slice(&blk_out);
                    }
                }
            }
            assert_eq!(
                got,
                ref_bytes,
                "Corpus parity mismatch on {} arm={}",
                path.display(),
                arm.name()
            );
            corpus_checks += blocks.len();
        }
    }
    checks += corpus_checks;
    println!(
        "PASS real-corpus parity: {} files, {} blocks x {} arms = {} block checks",
        entries.len(),
        corpus_blocks,
        test_arms.len(),
        corpus_checks
    );

    // 5. Adversarial malformed-input ErrorKind parity
    let sample_path = corpora_dir.join("open_low_rn.bz2");
    let valid_bz2 = fs::read(&sample_path).unwrap();
    let mut bad_cases: Vec<(&str, Vec<u8>)> = Vec::new();
    bad_cases.push(("truncated_half", valid_bz2[..valid_bz2.len() / 2].to_vec()));
    let mut bad_magic = valid_bz2.clone();
    bad_magic[0] ^= 0xFF;
    bad_cases.push(("bad_magic", bad_magic));
    let mut bad_crc = valid_bz2.clone();
    bad_crc[11] ^= 0x5A;
    bad_cases.push(("bad_block_crc", bad_crc));
    let mut bad_ptr = valid_bz2.clone();
    bad_ptr[15] = 0xFF;
    bad_ptr[16] = 0xFF;
    bad_cases.push(("bad_orig_ptr", bad_ptr));
    let mut bad_body = valid_bz2.clone();
    let mid = bad_body.len() / 3;
    bad_body[mid] ^= 0xFF;
    bad_cases.push(("corrupt_body", bad_body));

    let mut adv_checks = 0usize;
    OpenLfCells::set_next_default_cfg(LfConfig::BACKRA_K8_S32_B128_L16);
    for (label, bytes) in &bad_cases {
        let want_err: ErrorKind = decode(bytes).expect_err(label).kind;
        let got_fwd = mibz2::decode_with::<OpenFwdSotaCells>(bytes, k)
            .expect_err(label)
            .kind;
        let got_lf = mibz2::decode_with::<OpenLfCells>(bytes, k)
            .expect_err(label)
            .kind;
        assert_eq!(got_fwd, want_err, "Fwd ErrorKind mismatch on {label}");
        assert_eq!(got_lf, want_err, "LF ErrorKind mismatch on {label}");
        adv_checks += 2;
    }
    // Also verify non-injective records (adjacent equal-byte thin records) pass exactness
    let non_inj_recs: Vec<u16> = vec![
        (u16::from(b'a') << 8) | 3,
        (u16::from(b'a') << 8) | 4,
        (u16::from(b'b') << 8) | 20,
        (u16::from(b'c') << 8) | 2,
        (u16::from(b'c') << 8) | 2,
        (u16::from(b'a') << 8) | 25,
    ];
    let mut col = Vec::new();
    for &r in &non_inj_recs {
        col.extend(std::iter::repeat_n((r >> 8) as u8, usize::from(r & 0xFF)));
    }
    let want_ni = plain_inverse(&col, 10);
    let mut out_ni = Vec::new();
    assert!(fwd_k.try_run(&non_inj_recs, col.len(), 10, Cap::NONE, &mut out_ni));
    assert_eq!(out_ni, want_ni);
    out_ni.clear();
    assert!(lf_k
        .try_run(
            &non_inj_recs,
            col.len(),
            10,
            LfConfig::BACKRA_K8_S32_B128_L16,
            Cap::NONE,
            &mut out_ni
        )
        .is_some());
    assert_eq!(out_ni, want_ni);
    adv_checks += 2;
    checks += adv_checks;
    println!("PASS adversarial malformed & non-injective parity: {adv_checks} checks");
    println!("VERIFY_PASS: 0 mismatches across {checks} total checks");
}

fn cmd_census(corpora_dir: &Path) {
    let k = Kernels::detect();
    let mut entries: Vec<_> = fs::read_dir(corpora_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("bz2"))
        .collect();
    entries.sort();

    println!("corpus\tblocks\topen_blks\ttotal_n\tmean_rn\tmean_mn\teffK_4_16\teffK_8_16\teffK_8_32\teffK_8_48\teffK_10_32\teffK_12_32\tscratch_lf_kib\tarena_lf_kib\tscratch_fwd_kib\tarena_fwd_kib");
    for path in &entries {
        let name = path.file_stem().unwrap().to_str().unwrap();
        let blocks = scan_bz2(path);
        let prepped = prepare_runs(&blocks, k);
        let mut open_blks = 0usize;
        let mut total_n = 0usize;
        let mut sum_rn = 0.0f64;
        let mut sum_mn = 0.0f64;

        let configs = [
            LfWalkKind::Coupled4,
            LfWalkKind::BackRaK8S16B128,
            LfWalkKind::BackRaK8S32B128,
            LfWalkKind::BackRaK8S48B128,
            LfWalkKind::BackRaK10S32B128,
            LfWalkKind::BackRaK12S32B128,
        ];
        let mut effs = [0.0f64; 6];
        let mut scratch_lf = 0usize;
        let mut arena_lf = 0usize;
        for (ci, &wk) in configs.iter().enumerate() {
            let mut lfk = OpenLfKernel::default();
            let mut out = Vec::new();
            let cfg = LfConfig {
                limit: 16,
                walk: wk,
                wire: WireVariant::Fast8,
            };
            for pb in &prepped {
                if let Some(cap) = open_cap(pb.runs.records().len(), pb.n, pb.orig_ptr, 16, 21) {
                    if let Some(f) =
                        lfk.try_run(pb.runs.records(), pb.n, pb.orig_ptr, cfg, cap, &mut out)
                    {
                        if ci == 0 {
                            open_blks += 1;
                            total_n += pb.n;
                            sum_rn += pb.runs.records().len() as f64 / pb.n as f64;
                            sum_mn += f.m as f64 / pb.n as f64;
                        }
                    }
                }
            }
            effs[ci] = lfk.telemetry.eff_k();
            if ci == 2 {
                scratch_lf = lfk.scratch_bytes();
                arena_lf = lfk.arena_bytes();
            }
        }
        let mut fwdk = OpenFwdSotaKernel::default();
        let mut out = Vec::new();
        for pb in &prepped {
            if let Some(cap) = open_cap(pb.runs.records().len(), pb.n, pb.orig_ptr, 16, 21) {
                fwdk.try_run(pb.runs.records(), pb.n, pb.orig_ptr, cap, &mut out);
            }
        }
        let mean_rn = if open_blks > 0 {
            sum_rn / open_blks as f64
        } else {
            0.0
        };
        let mean_mn = if open_blks > 0 {
            sum_mn / open_blks as f64
        } else {
            0.0
        };
        println!(
            "{name}\t{}\t{open_blks}\t{total_n}\t{mean_rn:.4}\t{mean_mn:.4}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.1}\t{:.1}\t{:.1}\t{:.1}",
            prepped.len(),
            effs[0],
            effs[1],
            effs[2],
            effs[3],
            effs[4],
            effs[5],
            scratch_lf as f64 / 1024.0,
            arena_lf as f64 / 1024.0,
            fwdk.scratch_bytes() as f64 / 1024.0,
            fwdk.arena_bytes() as f64 / 1024.0,
        );
    }
}

fn evict_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    let mut i = 0;
    while i < buf.len() {
        buf[i] = buf[i].wrapping_add(1);
        acc = acc.wrapping_add(buf[i]);
        i += 64;
    }
    black_box(acc);
}

fn median_f64(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn iqr_over_med(vals: &[f64]) -> f64 {
    let mut v = vals.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n < 4 {
        return 0.0;
    }
    let q1 = v[n / 4];
    let q3 = v[(3 * n) / 4];
    let med = median_f64(&v);
    if med > 0.0 {
        (q3 - q1) / med
    } else {
        0.0
    }
}

fn bootstrap_ratio_ci(cand: &[f64], base: &[f64]) -> (f64, f64, f64, usize) {
    let n = cand.len();
    let ratios: Vec<f64> = (0..n).map(|i| cand[i] / base[i]).collect();
    let med = median_f64(&ratios);
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let mut rng = Lcg(0x1234_5678_9ABC_DEF0u64);
    let mut boots = Vec::with_capacity(2000);
    let mut sample = vec![0.0f64; n];
    for _ in 0..2000 {
        for s in &mut sample {
            *s = ratios[rng.usize(n)];
        }
        boots.push(median_f64(&sample));
    }
    boots.sort_by(|a, b| a.total_cmp(b));
    (med, boots[50], boots[1950], wins)
}

#[allow(clippy::too_many_arguments)]
fn run_open_arm(
    arm: Arm,
    prepped: &[PreparedBlock],
    k: Kernels,
    shipped: &mut OpenCells,
    fwd: &mut OpenFwdSotaKernel,
    lf: &mut OpenLfKernel,
    seg: &mut Segmented,
    out: &mut Vec<u8>,
    max_rn_pct: usize,
) -> usize {
    let mut total_bytes = 0usize;
    match arm {
        Arm::CtrlShipped => {
            for pb in prepped {
                out.clear();
                shipped.invert_runs(&pb.runs, pb.n, pb.orig_ptr, out, k);
                total_bytes += out.len();
            }
        }
        Arm::CtrlSegmented => {
            for pb in prepped {
                out.clear();
                seg.invert_runs(&pb.runs, pb.n, pb.orig_ptr, out, k);
                total_bytes += out.len();
            }
        }
        Arm::CtrlFwdSota | Arm::CtrlFwdSotaLit => {
            let lit = arm == Arm::CtrlFwdSotaLit;
            for pb in prepped {
                out.clear();
                let mut ok = false;
                if let Some(cap) =
                    open_cap(pb.runs.records().len(), pb.n, pb.orig_ptr, 16, max_rn_pct)
                {
                    ok = if lit {
                        fwd.try_run_lit(pb.runs.records(), pb.n, pb.orig_ptr, cap, out)
                    } else {
                        fwd.try_run(pb.runs.records(), pb.n, pb.orig_ptr, cap, out)
                    };
                }
                if !ok {
                    seg.invert_runs(&pb.runs, pb.n, pb.orig_ptr, out, k);
                }
                total_bytes += out.len();
            }
        }
        _ => {
            let cfg = arm.lf_config().unwrap();
            for pb in prepped {
                out.clear();
                let mut ok = false;
                if let Some(cap) = open_cap(
                    pb.runs.records().len(),
                    pb.n,
                    pb.orig_ptr,
                    cfg.limit,
                    max_rn_pct,
                ) {
                    ok = lf
                        .try_run(pb.runs.records(), pb.n, pb.orig_ptr, cfg, cap, out)
                        .is_some();
                }
                if !ok {
                    seg.invert_runs(&pb.runs, pb.n, pb.orig_ptr, out, k);
                }
                total_bytes += out.len();
            }
        }
    }
    black_box(total_bytes)
}

#[allow(clippy::too_many_arguments)]
fn run_worker_arm(
    arm: Arm,
    blocks: &[Symbols],
    k: Kernels,
    sc_ship: &mut Scratch<OpenCells>,
    sc_fwd: &mut Scratch<OpenFwdSotaCells>,
    sc_fwd_lit: &mut Scratch<OpenFwdSotaCells>,
    sc_lf: &mut Scratch<OpenLfCells>,
    sc_seg: &mut Scratch<Segmented>,
    out: &mut Vec<u8>,
) -> usize {
    let mut total_bytes = 0usize;
    match arm {
        Arm::CtrlShipped => {
            for sym in blocks {
                out.clear();
                decode_block(sym, k, sc_ship, out).unwrap();
                total_bytes += out.len();
            }
        }
        Arm::CtrlSegmented => {
            for sym in blocks {
                out.clear();
                decode_block(sym, k, sc_seg, out).unwrap();
                total_bytes += out.len();
            }
        }
        Arm::CtrlFwdSota => {
            for sym in blocks {
                out.clear();
                decode_block(sym, k, sc_fwd, out).unwrap();
                total_bytes += out.len();
            }
        }
        Arm::CtrlFwdSotaLit => {
            for sym in blocks {
                out.clear();
                decode_block(sym, k, sc_fwd_lit, out).unwrap();
                total_bytes += out.len();
            }
        }
        _ => {
            for sym in blocks {
                out.clear();
                decode_block(sym, k, sc_lf, out).unwrap();
                total_bytes += out.len();
            }
        }
    }
    black_box(total_bytes)
}

fn run_bench_arms(corpus_path: &Path, arms: &[Arm], rounds: usize, cold: bool, worker_mode: bool) {
    let k = Kernels::detect();
    let blocks = scan_bz2(corpus_path);
    let prepped = if worker_mode {
        Vec::new()
    } else {
        prepare_runs(&blocks, k)
    };
    let mut evict_buf = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    let mut shipped = OpenCells::default();
    let mut fwd = OpenFwdSotaKernel::default();
    let mut lfs: Vec<OpenLfKernel> = arms.iter().map(|_| OpenLfKernel::default()).collect();
    let mut seg = Segmented::default();

    let mut sc_ship = Scratch::<OpenCells>::default();
    OpenFwdSotaCells::set_next_default_lit(false);
    let mut sc_fwd = Scratch::<OpenFwdSotaCells>::default();
    OpenFwdSotaCells::set_next_default_lit(true);
    let mut sc_fwd_lit = Scratch::<OpenFwdSotaCells>::default();
    let mut sc_lfs: Vec<Scratch<OpenLfCells>> = arms
        .iter()
        .map(|a| {
            if let Some(cfg) = a.lf_config() {
                OpenLfCells::set_next_default_cfg(cfg);
            }
            Scratch::<OpenLfCells>::default()
        })
        .collect();
    let mut sc_seg = Scratch::<Segmented>::default();
    let mut out = Vec::new();

    // 1 unmeasured warmup round
    for (ai, &arm) in arms.iter().enumerate() {
        if worker_mode {
            run_worker_arm(
                arm,
                &blocks,
                k,
                &mut sc_ship,
                &mut sc_fwd,
                &mut sc_fwd_lit,
                &mut sc_lfs[ai],
                &mut sc_seg,
                &mut out,
            );
        } else {
            run_open_arm(
                arm,
                &prepped,
                k,
                &mut shipped,
                &mut fwd,
                &mut lfs[ai],
                &mut seg,
                &mut out,
                21,
            );
        }
    }

    let mut wall_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::with_capacity(rounds); arms.len()];
    let mut rng = Lcg(0xCAFE_1234_5678_9ABCu64);
    let mut order: Vec<usize> = (0..arms.len()).collect();

    for r in 0..rounds {
        if r % 2 == 1 {
            order.reverse();
        } else {
            for i in (1..order.len()).rev() {
                let j = rng.usize(i + 1);
                order.swap(i, j);
            }
        }
        for &ai in &order {
            let arm = arms[ai];
            if cold {
                evict_l3(&mut evict_buf);
            }
            let c0 = read_schedstat_cpu_ns();
            let t0 = Instant::now();
            if worker_mode {
                run_worker_arm(
                    arm,
                    &blocks,
                    k,
                    &mut sc_ship,
                    &mut sc_fwd,
                    &mut sc_fwd_lit,
                    &mut sc_lfs[ai],
                    &mut sc_seg,
                    &mut out,
                );
            } else {
                run_open_arm(
                    arm,
                    &prepped,
                    k,
                    &mut shipped,
                    &mut fwd,
                    &mut lfs[ai],
                    &mut seg,
                    &mut out,
                    21,
                );
            }
            let w_ms = t0.elapsed().as_secs_f64() * 1e3;
            let c1 = read_schedstat_cpu_ns();
            let c_ms = (c1.saturating_sub(c0)) as f64 * 1e-6;
            wall_ms[ai].push(w_ms);
            cpu_ms[ai].push(if c_ms > 0.0 { c_ms } else { w_ms });
        }
    }

    let cname = corpus_path.file_stem().unwrap().to_str().unwrap();
    let mode_s = if worker_mode { "worker" } else { "open" };
    let cache_s = if cold { "COLD64M" } else { "WARM" };
    let base_idx = arms
        .iter()
        .position(|&a| a == Arm::CtrlShipped)
        .unwrap_or(0);
    let fwd_idx = arms
        .iter()
        .position(|&a| a == Arm::CtrlFwdSotaLit)
        .or_else(|| arms.iter().position(|&a| a == Arm::CtrlFwdSota));

    println!(
        "# corpus={cname} mode={mode_s} cache={cache_s} rounds={rounds} vm_hwm_kib={}",
        read_vm_hwm_kib()
    );
    println!("arm\twall_med_ms\twall_iqr\twall_vs_ship\twall_ci_lo\twall_ci_hi\twall_wins\tcpu_med_ms\tcpu_iqr\tcpu_vs_ship\tcpu_ci_lo\tcpu_ci_hi\tcpu_vs_fwd\tcpu_fwd_lo\tcpu_fwd_hi\tscratch_kib\tarena_kib\tvalid");
    for (ai, &arm) in arms.iter().enumerate() {
        let w_med = median_f64(&wall_ms[ai]);
        let w_iqr = iqr_over_med(&wall_ms[ai]);
        let (wr, wlo, whi, wwins) = bootstrap_ratio_ci(&wall_ms[ai], &wall_ms[base_idx]);
        let c_med = median_f64(&cpu_ms[ai]);
        let c_iqr = iqr_over_med(&cpu_ms[ai]);
        let (cr, clo, chi, _) = bootstrap_ratio_ci(&cpu_ms[ai], &cpu_ms[base_idx]);
        let (fr, flo, fhi) = if let Some(fi) = fwd_idx {
            let (r, lo, hi, _) = bootstrap_ratio_ci(&cpu_ms[ai], &cpu_ms[fi]);
            (r, lo, hi)
        } else {
            (0.0, 0.0, 0.0)
        };
        let (scr, arn) = match arm {
            Arm::CtrlFwdSota | Arm::CtrlFwdSotaLit if !worker_mode => {
                (fwd.scratch_bytes(), fwd.arena_bytes())
            }
            _ if !worker_mode && arm.lf_config().is_some() => {
                (lfs[ai].scratch_bytes(), lfs[ai].arena_bytes())
            }
            _ => (0, 0),
        };
        let valid = if c_iqr <= 0.15 { "VALID" } else { "NOISY" };
        println!(
            "{}\t{w_med:.3}\t{w_iqr:.3}\t{wr:.4}\t{wlo:.4}\t{whi:.4}\t{wwins}/{rounds}\t{c_med:.3}\t{c_iqr:.3}\t{cr:.4}\t{clo:.4}\t{chi:.4}\t{fr:.4}\t{flo:.4}\t{fhi:.4}\t{:.1}\t{:.1}\t{valid}",
            arm.name(),
            scr as f64 / 1024.0,
            arn as f64 / 1024.0,
        );
    }
}

fn cmd_crossover(corpora_dir: &Path, rounds: usize, cold: bool) {
    let k = Kernels::detect();
    let files = [
        "open_dense_rn.bz2",
        "repo_src_rs.bz2",
        "repo_docs_md.bz2",
        "repo_frontier.bz2",
    ];
    let mut all_blocks = Vec::new();
    for f in &files {
        let p = corpora_dir.join(f);
        if p.exists() {
            let syms = scan_bz2(&p);
            for pb in prepare_runs(&syms, k) {
                if pb.n >= 200_000 {
                    all_blocks.push((*f, pb));
                }
            }
        }
    }
    let bins: [(&str, f64, f64); 5] = [
        ("0.10-0.15", 0.10, 0.15),
        ("0.15-0.21", 0.15, 0.21),
        ("0.21-0.26", 0.21, 0.26),
        ("0.26-0.32", 0.26, 0.32),
        ("0.32-0.45", 0.32, 0.45),
    ];
    let mut evict_buf = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };
    let mut seg = Segmented::default();
    let mut ship = OpenCells::default();
    let mut fwd = OpenFwdSotaKernel::default();
    let mut lf16 = OpenLfKernel::default();
    let mut lf32 = OpenLfKernel::default();
    let mut out = Vec::new();

    println!(
        "# crossover cache={} rounds={rounds}",
        if cold { "COLD64M" } else { "WARM" }
    );
    println!("rn_bin\tn_blks\tseg_cpu_ms\tship_cpu_ms\tfwd_lit_cpu_ms\tlf16_lit_cpu_ms\tlf32_cpu_ms\tlf16_vs_seg\tlf32_vs_seg\tfwd_vs_seg");
    let lf16_cfg = LfConfig {
        limit: 16,
        walk: LfWalkKind::BackRaK8S32B128Lit,
        wire: WireVariant::Fast8,
    };
    for &(label, lo, hi) in &bins {
        let subset: Vec<&PreparedBlock> = all_blocks
            .iter()
            .filter(|(_, pb)| {
                let rn = pb.runs.records().len() as f64 / pb.n as f64;
                rn >= lo && rn < hi
            })
            .map(|(_, pb)| pb)
            .collect();
        if subset.is_empty() {
            continue;
        }
        let mut t_seg = Vec::new();
        let mut t_ship = Vec::new();
        let mut t_fwd = Vec::new();
        let mut t_lf16 = Vec::new();
        let mut t_lf32 = Vec::new();
        for r in 0..=rounds {
            if cold {
                evict_l3(&mut evict_buf);
            }
            let c0 = read_schedstat_cpu_ns();
            for pb in &subset {
                out.clear();
                seg.invert_runs(&pb.runs, pb.n, pb.orig_ptr, &mut out, k);
            }
            let d_seg = (read_schedstat_cpu_ns().saturating_sub(c0)) as f64 * 1e-6;

            if cold {
                evict_l3(&mut evict_buf);
            }
            let c0 = read_schedstat_cpu_ns();
            for pb in &subset {
                out.clear();
                ship.invert_runs(&pb.runs, pb.n, pb.orig_ptr, &mut out, k);
            }
            let d_ship = (read_schedstat_cpu_ns().saturating_sub(c0)) as f64 * 1e-6;

            if cold {
                evict_l3(&mut evict_buf);
            }
            let c0 = read_schedstat_cpu_ns();
            for pb in &subset {
                out.clear();
                fwd.try_run_lit(pb.runs.records(), pb.n, pb.orig_ptr, Cap::NONE, &mut out);
            }
            let d_fwd = (read_schedstat_cpu_ns().saturating_sub(c0)) as f64 * 1e-6;

            if cold {
                evict_l3(&mut evict_buf);
            }
            let c0 = read_schedstat_cpu_ns();
            for pb in &subset {
                out.clear();
                lf16.try_run(
                    pb.runs.records(),
                    pb.n,
                    pb.orig_ptr,
                    lf16_cfg,
                    Cap::NONE,
                    &mut out,
                );
            }
            let d_lf16 = (read_schedstat_cpu_ns().saturating_sub(c0)) as f64 * 1e-6;

            if cold {
                evict_l3(&mut evict_buf);
            }
            let c0 = read_schedstat_cpu_ns();
            for pb in &subset {
                out.clear();
                lf32.try_run(
                    pb.runs.records(),
                    pb.n,
                    pb.orig_ptr,
                    LfConfig::BACKRA_K8_S32_B128_L32,
                    Cap::NONE,
                    &mut out,
                );
            }
            let d_lf32 = (read_schedstat_cpu_ns().saturating_sub(c0)) as f64 * 1e-6;

            if r > 0 {
                t_seg.push(d_seg);
                t_ship.push(d_ship);
                t_fwd.push(d_fwd);
                t_lf16.push(d_lf16);
                t_lf32.push(d_lf32);
            }
        }
        let ms_seg = median_f64(&t_seg);
        let ms_ship = median_f64(&t_ship);
        let ms_fwd = median_f64(&t_fwd);
        let ms_lf16 = median_f64(&t_lf16);
        let ms_lf32 = median_f64(&t_lf32);
        println!(
            "{label}\t{}\t{ms_seg:.3}\t{ms_ship:.3}\t{ms_fwd:.3}\t{ms_lf16:.3}\t{ms_lf32:.3}\t{:.4}\t{:.4}\t{:.4}",
            subset.len(),
            ms_lf16 / ms_seg,
            ms_lf32 / ms_seg,
            ms_fwd / ms_seg,
        );
    }
}

fn cmd_profile(arm: Arm, corpus_path: &Path, worker_mode: bool) {
    let k = Kernels::detect();
    let blocks = scan_bz2(corpus_path);
    let mut out = Vec::new();
    if worker_mode {
        let mut sc_ship = Scratch::<OpenCells>::default();
        OpenFwdSotaCells::set_next_default_lit(false);
        let mut sc_fwd = Scratch::<OpenFwdSotaCells>::default();
        OpenFwdSotaCells::set_next_default_lit(true);
        let mut sc_fwd_lit = Scratch::<OpenFwdSotaCells>::default();
        if let Some(cfg) = arm.lf_config() {
            OpenLfCells::set_next_default_cfg(cfg);
        }
        let mut sc_lf = Scratch::<OpenLfCells>::default();
        let mut sc_seg = Scratch::<Segmented>::default();
        let n = run_worker_arm(
            arm,
            &blocks,
            k,
            &mut sc_ship,
            &mut sc_fwd,
            &mut sc_fwd_lit,
            &mut sc_lf,
            &mut sc_seg,
            &mut out,
        );
        println!("profile_done arm={} mode=worker bytes={n}", arm.name());
    } else {
        let prepped = prepare_runs(&blocks, k);
        let mut ship = OpenCells::default();
        let mut fwd = OpenFwdSotaKernel::default();
        let mut lf = OpenLfKernel::default();
        let mut seg = Segmented::default();
        let n = run_open_arm(
            arm, &prepped, k, &mut ship, &mut fwd, &mut lf, &mut seg, &mut out, 21,
        );
        println!("profile_done arm={} mode=open bytes={n}", arm.name());
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "usage: openlf-decoupled-overlaid <verify|census|sweep|bench|crossover|profile> ..."
        );
        std::process::exit(1);
    }
    match args[1].as_str() {
        "verify" => cmd_verify(Path::new(&args[2])),
        "census" => cmd_census(Path::new(&args[2])),
        "sweep" => {
            let corpus = Path::new(&args[2]);
            let rounds: usize = args[3].parse().unwrap();
            let cold = args[4] == "cold64m";
            let arms = [
                Arm::CtrlShipped,
                Arm::CtrlFwdSota,
                Arm::CtrlFwdSotaLit,
                Arm::LfC4L16,
                Arm::LfD4S16,
                Arm::LfD8S16,
                Arm::LfD8S32B64,
                Arm::LfD8S32B128,
                Arm::LfD8S32B128Fast4,
                Arm::LfD8S32B128Lit,
                Arm::LfD8S48B128,
                Arm::LfD10S32B128,
                Arm::LfD12S32B128,
                Arm::LfRevFwdK8S32,
                Arm::LfRevFwdK8S32Lit,
                Arm::LfD8S32L24,
                Arm::LfD8S32L32,
            ];
            run_bench_arms(corpus, &arms, rounds, cold, false);
        }
        "bench" => {
            let corpus = Path::new(&args[2]);
            let rounds: usize = args[3].parse().unwrap();
            let cold = args[4] == "cold64m";
            let worker_mode = args.get(5).map(|s| s == "worker").unwrap_or(false);
            let arms = [
                Arm::CtrlShipped,
                Arm::CtrlFwdSota,
                Arm::CtrlFwdSotaLit,
                Arm::LfC4L16,
                Arm::LfD8S32B128,
                Arm::LfD8S32B128Lit,
                Arm::LfD12S32B128,
                Arm::LfRevFwdK8S32,
                Arm::LfD8S32L32,
            ];
            run_bench_arms(corpus, &arms, rounds, cold, worker_mode);
        }
        "crossover" => {
            let dir = Path::new(&args[2]);
            let rounds: usize = args[3].parse().unwrap();
            let cold = args[4] == "cold64m";
            cmd_crossover(dir, rounds, cold);
        }
        "profile" => {
            let arm = Arm::from_name(&args[2]).expect("unknown arm");
            let corpus = Path::new(&args[3]);
            let worker_mode = args.get(4).map(|s| s == "worker").unwrap_or(false);
            cmd_profile(arm, corpus, worker_mode);
        }
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(1);
        }
    }
}
