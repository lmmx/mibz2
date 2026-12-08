#![forbid(unsafe_code)]

use mibz2::block::Symbols;
use mibz2::bwt::{InverseBwt, OpenCells, Segmented};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};
use open_lf_seq_wire::fused_mtf::{decode_block_fused_open_lf, FusedOutcome};
use open_lf_seq_wire::open_lf::{Cap, Config, OpenLfCells, OpenLfKernel};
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

/// Production reference inverse BWT (`mibz2::bwt::Plain`).
fn plain_inverse(l: &[u8], p: u32) -> Vec<u8> {
    let mut counts = [0u32; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut out = Vec::new();
    mibz2::bwt::Plain::default().invert(l, &counts, p, &mut out);
    out
}

/// Convert raw L column into `CAP = 127` packed `(byte << 8) | len` run records.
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

fn read_vm_hwm_kib() -> Option<u64> {
    let text = fs::read_to_string("/proc/self/status").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest.split_whitespace().next()?.parse().ok();
        }
    }
    None
}

fn verify_column_all_arms(kernel: &mut OpenLfKernel, l: &[u8], p: u32, limits: &[u32]) {
    let recs = column_to_records(l);
    let want = plain_inverse(l, p);
    let mut out = Vec::new();
    for &limit in limits {
        for &(wire, induce) in &[
            (
                open_lf_seq_wire::open_lf::WireMode::RereadRecords,
                open_lf_seq_wire::open_lf::InduceMode::Packed,
            ),
            (
                open_lf_seq_wire::open_lf::WireMode::ThinBytesInOut,
                open_lf_seq_wire::open_lf::InduceMode::Packed,
            ),
            (
                open_lf_seq_wire::open_lf::WireMode::ThinBytesInOut,
                open_lf_seq_wire::open_lf::InduceMode::Soa,
            ),
            (
                open_lf_seq_wire::open_lf::WireMode::FastRecords,
                open_lf_seq_wire::open_lf::InduceMode::Packed,
            ),
            (
                open_lf_seq_wire::open_lf::WireMode::FastRecords,
                open_lf_seq_wire::open_lf::InduceMode::Soa,
            ),
        ] {
            let cfg = Config {
                limit,
                wire,
                induce,
            };
            // Poison `out` to verify zero stale-byte leakage.
            out.clear();
            out.extend(want.iter().map(|&b| !b));
            let res = kernel.try_run(&recs, l.len(), p, cfg, Cap::NONE, &mut out);
            assert!(res.is_some());
            assert_eq!(
                out,
                want,
                "MISMATCH n={} p={} limit={} wire={:?} induce={:?}",
                l.len(),
                p,
                limit,
                wire,
                induce
            );
        }
    }
}

fn run_verify(corpora_dir: &Path) {
    let mut kernel = OpenLfKernel::default();
    let mut total_cases = 0usize;

    // 1. Exhaustive binary columns n = 1..=8
    let bin_limits = [1, 2, 3, 4, 16];
    let mut l = Vec::new();
    for n in 1..=8usize {
        for mask in 0..(1u32 << n) {
            l.clear();
            for i in 0..n {
                l.push(if (mask >> i) & 1 != 0 { b'b' } else { b'a' });
            }
            for p in 0..n as u32 {
                verify_column_all_arms(&mut kernel, &l, p, &bin_limits);
                total_cases += bin_limits.len() * 5;
            }
        }
    }
    println!(
        "[PASS] Exhaustive binary n=1..=8 x all marks x 5 limits x 5 modes ({total_cases} checks)"
    );

    // 2. Exhaustive ternary columns n = 1..=5
    let tern_limits = [1, 2, 16];
    let mut tern_cases = 0usize;
    for n in 1..=5usize {
        let count = 3usize.pow(n as u32);
        for code in 0..count {
            l.clear();
            let mut v = code;
            for _ in 0..n {
                l.push(b'a' + (v % 3) as u8);
                v /= 3;
            }
            for p in 0..n as u32 {
                verify_column_all_arms(&mut kernel, &l, p, &tern_limits);
                tern_cases += tern_limits.len() * 5;
            }
        }
    }
    println!(
        "[PASS] Exhaustive ternary n=1..=5 x all marks x 3 limits x 5 modes ({tern_cases} checks)"
    );

    // 3. Edge-case & stress columns (periodic, single-byte, m=255/256/257/65536, LONG > 4096)
    let mut edge_cases = 0usize;
    // Single-byte blocks
    for &n in &[1usize, 16, 17, 255, 256, 257, 4096, 8192] {
        let col = vec![b'z'; n];
        for &p in &[0u32, (n / 2) as u32, (n - 1) as u32] {
            verify_column_all_arms(&mut kernel, &col, p, &[1, 16, 32]);
            edge_cases += 15;
        }
    }
    // Periodic multi-cycle blocks
    for &n in &[512usize, 4096, 16384] {
        let col: Vec<u8> = (0..n).map(|i| b'a' + (i % 2) as u8).collect();
        verify_column_all_arms(&mut kernel, &col, 0, &[1, 16, 32]);
        verify_column_all_arms(&mut kernel, &col, (n / 2) as u32, &[1, 16, 32]);
        edge_cases += 30;
    }
    // Long word > 4096 bytes (spanning multiple slabs!) via large thick strip + thin anchors
    {
        let mut col = Vec::new();
        col.extend(std::iter::repeat_n(b'a', 5000));
        col.extend(std::iter::repeat_n(b'b', 300));
        for i in 0..300 {
            col.push(b'c' + (i % 5) as u8);
        }
        col.extend(std::iter::repeat_n(b'a', 4500));
        for &p in &[0u32, 2500, 5000, 5200, (col.len() - 1) as u32] {
            verify_column_all_arms(&mut kernel, &col, p, &[1, 16, 24, 32]);
            edge_cases += 20;
        }
    }
    // Boundary m = 255, 256, 257 and > 65536
    {
        let mut rng = Lcg(0xDEAD_BEEF_1234);
        for &n in &[255usize, 256, 257, 70_000] {
            let col: Vec<u8> = (0..n).map(|_| b'a' + (rng.usize(26) as u8)).collect();
            verify_column_all_arms(&mut kernel, &col, (n / 3) as u32, &[16, 32]);
            edge_cases += 10;
        }
    }
    // 250 seeded random columns with varied run lengths and alphabets
    {
        let mut rng = Lcg(0xCAFE_BABE_9999);
        for _ in 0..250 {
            let alpha = 2 + rng.usize(60);
            let target_n = 16 + rng.usize(4000);
            let mut col = Vec::with_capacity(target_n);
            while col.len() < target_n {
                let b = (rng.usize(alpha) as u8).wrapping_mul(3);
                let run_len = if rng.usize(10) == 0 {
                    17 + rng.usize(80)
                } else {
                    1 + rng.usize(6)
                };
                let take = run_len.min(target_n - col.len());
                col.extend(std::iter::repeat_n(b, take));
            }
            let p = rng.usize(col.len()) as u32;
            verify_column_all_arms(&mut kernel, &col, p, &[16, 24, 32]);
            edge_cases += 15;
        }
    }
    println!(
        "[PASS] Edge-case, multi-slab LONG, m-boundary & 250 seeded columns ({edge_cases} checks)"
    );

    // 4. Real-corpus block & full-worker parity across all generated .bz2 fixtures
    let k = Kernels::detect();
    let fixtures = [
        "open_low_rn.bz2",
        "open_low_rn_runts.bz2",
        "open_mid_rn.bz2",
        "open_dense_rn.bz2",
        "text_guard.bz2",
    ];
    let mut open_blocks_checked = 0usize;
    let mut worker_blocks_checked = 0usize;
    for name in fixtures {
        let path = corpora_dir.join(name);
        if !path.exists() {
            panic!("missing fixture {}", path.display());
        }
        let blocks = scan_bz2(&path);
        let mut s_ctrl: Scratch<OpenCells> = Scratch::default();
        let mut s_fb: Scratch<Segmented> = Scratch::default();
        let mut runs = Runs::default();
        let mut seg = Segmented::default();
        let mut ctrl_open = OpenCells::default();
        let mut lf_a1 = OpenLfCells::new(Config::A1);
        let mut lf_a2 = OpenLfCells::new(Config::A2);
        let mut lf_a3_16 = OpenLfCells::new(Config::A3_16);
        let mut lf_a3_24 = OpenLfCells::new(Config::A3_24);
        let mut lf_a3_32 = OpenLfCells::new(Config::A3_32);
        let mut fused_k = OpenLfKernel::default();
        let mut work_buf = Vec::new();
        let mut want_bwt = Vec::new();
        let mut got_bwt = Vec::new();
        let mut want_dec = Vec::new();
        let mut got_dec = Vec::new();

        for (bi, b) in blocks.iter().enumerate() {
            // Full worker parity: Ctrl vs A4 (LIMIT = 16, 24, 32)
            want_dec.clear();
            let want_crc = decode_block(b, k, &mut s_ctrl, &mut want_dec)
                .unwrap_or_else(|e| panic!("{name} blk {bi} ctrl failed: {e:?}"));

            for &(label, cfg) in &[
                ("A4_16", Config::A3_16),
                ("A4_24", Config::A3_24),
                ("A4_32", Config::A3_32),
            ] {
                got_dec.clear();
                let (_outcome, got_crc) = decode_block_fused_open_lf(
                    b,
                    &mut fused_k,
                    cfg,
                    &mut s_fb,
                    &mut work_buf,
                    &mut got_dec,
                    k,
                )
                .unwrap_or_else(|e| panic!("{name} blk {bi} {label} failed: {e:?}"));
                assert_eq!(got_crc, want_crc, "{name} blk {bi} {label} CRC mismatch");
                assert_eq!(got_dec, want_dec, "{name} blk {bi} {label} bytes mismatch");
            }
            worker_blocks_checked += 1;

            // Open-kernel parity on run-route blocks
            if runs::takes_runs(b) {
                let n = runs::front(b, &mut runs, k).unwrap();
                want_bwt.clear();
                seg.invert_runs(&runs, n, b.orig_ptr, &mut want_bwt, k);
                got_bwt.clear();
                ctrl_open.invert_runs(&runs, n, b.orig_ptr, &mut got_bwt, k);
                assert_eq!(got_bwt, want_bwt);

                for (arm_name, cells) in [
                    ("A1", &mut lf_a1),
                    ("A2", &mut lf_a2),
                    ("A3_16", &mut lf_a3_16),
                    ("A3_24", &mut lf_a3_24),
                    ("A3_32", &mut lf_a3_32),
                ] {
                    got_bwt.clear();
                    cells.invert_runs(&runs, n, b.orig_ptr, &mut got_bwt, k);
                    assert_eq!(
                        got_bwt, want_bwt,
                        "{name} blk {bi} {arm_name} invert_runs mismatch"
                    );
                }
                open_blocks_checked += 1;
            }
        }
        println!(
            "[PASS] {name:24}: blocks={:2} open_lf(A2)={:2} open_lf(A3_32)={:2} fb={:2}",
            blocks.len(),
            lf_a2.opened,
            lf_a3_32.opened,
            lf_a3_32.fallback_count
        );
    }

    // 5. Adversarial malformed-input ErrorKind parity (BadOrigPtr, RunTooLong, BlockTooLong, BlockCrc, RunUnfinished)
    {
        let blocks = scan_bz2(&corpora_dir.join("open_low_rn.bz2"));
        let base = &blocks[0];
        let mut s_ctrl: Scratch<OpenCells> = Scratch::default();
        let mut s_fb: Scratch<Segmented> = Scratch::default();
        let mut fk = OpenLfKernel::default();
        let mut wb = Vec::new();
        let mut o1 = Vec::new();
        let mut o2 = Vec::new();

        let check_err = |name: &str,
                         bad: &Symbols,
                         s_ctrl: &mut Scratch<OpenCells>,
                         s_fb: &mut Scratch<Segmented>,
                         fk: &mut OpenLfKernel,
                         wb: &mut Vec<u8>,
                         o1: &mut Vec<u8>,
                         o2: &mut Vec<u8>| {
            o1.clear();
            o2.clear();
            let e1 = decode_block(bad, k, s_ctrl, o1).unwrap_err();
            let e2 = decode_block_fused_open_lf(bad, fk, Config::A3_24, s_fb, wb, o2, k)
                .err()
                .unwrap_or_else(|| panic!("{name}: fused succeeded on bad block"));
            assert_eq!(
                std::mem::discriminant(&e1),
                std::mem::discriminant(&e2),
                "{name}: ErrorKind mismatch ctrl={e1:?} vs fused={e2:?}"
            );
            assert!(o2.is_empty(), "{name}: fused leaked partial bytes on error");
        };

        let clone_symbols = |s: &Symbols| Symbols {
            crc: s.crc,
            orig_ptr: s.orig_ptr,
            seq_to_unseq: s.seq_to_unseq,
            syms: s.syms.clone(),
            eob: s.eob,
            max_len: s.max_len,
        };

        // BadOrigPtr
        let mut b_ptr = clone_symbols(base);
        b_ptr.orig_ptr = 900_001;
        check_err(
            "BadOrigPtr",
            &b_ptr,
            &mut s_ctrl,
            &mut s_fb,
            &mut fk,
            &mut wb,
            &mut o1,
            &mut o2,
        );

        // BlockCrc
        let mut b_crc = clone_symbols(base);
        b_crc.crc ^= 0x1234_5678;
        check_err(
            "BlockCrc",
            &b_crc,
            &mut s_ctrl,
            &mut s_fb,
            &mut fk,
            &mut wb,
            &mut o1,
            &mut o2,
        );

        // RunTooLong (25 RUNB symbols -> weight overflow)
        let mut b_rtl = clone_symbols(base);
        b_rtl.syms = vec![1u16; 25];
        b_rtl.syms.push(b_rtl.eob);
        check_err(
            "RunTooLong",
            &b_rtl,
            &mut s_ctrl,
            &mut s_fb,
            &mut fk,
            &mut wb,
            &mut o1,
            &mut o2,
        );

        // BlockTooLong (max_len = 100)
        let mut b_btl = clone_symbols(base);
        b_btl.max_len = 100;
        check_err(
            "BlockTooLong",
            &b_btl,
            &mut s_ctrl,
            &mut s_fb,
            &mut fk,
            &mut wb,
            &mut o1,
            &mut o2,
        );

        // Non-injective seq_to_unseq (valid bytes, tests merging path)
        let mut b_noninj = clone_symbols(base);
        b_noninj.seq_to_unseq[1] = b_noninj.seq_to_unseq[0];
        o1.clear();
        o2.clear();
        let r1 = decode_block(&b_noninj, k, &mut s_ctrl, &mut o1);
        let r2 = decode_block_fused_open_lf(
            &b_noninj,
            &mut fk,
            Config::A3_24,
            &mut s_fb,
            &mut wb,
            &mut o2,
            k,
        );
        assert_eq!(r1.is_ok(), r2.is_ok());
        if let (Err(e1), Err(e2)) = (r1, r2) {
            assert_eq!(e1, e2, "non-injective ErrorKind mismatch");
        }
    }
    println!(
        "[PASS] Adversarial ErrorKind parity (5 cases) + {open_blocks_checked} Open blocks + {worker_blocks_checked} worker blocks"
    );
}

fn thrash_l3(buf: &mut [u8]) {
    let mut acc = 0u8;
    for i in (0..buf.len()).step_by(64) {
        buf[i] = buf[i].wrapping_add(1);
        acc ^= buf[i];
    }
    black_box(acc);
}

fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(|a, b| a.total_cmp(b));
    let n = xs.len();
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        0.5 * (xs[n / 2 - 1] + xs[n / 2])
    }
}

fn bootstrap_ratio_ci(cand: &[f64], base: &[f64]) -> (f64, f64, f64, usize) {
    let n = cand.len();
    let ratios: Vec<f64> = cand.iter().zip(base).map(|(c, b)| c / b).collect();
    let med = median(ratios.clone());
    let wins = cand.iter().zip(base).filter(|(c, b)| c < b).count();
    let mut rng = Lcg(0x5EED_C100_0001);
    let mut boots = Vec::with_capacity(2000);
    let mut sample = Vec::with_capacity(n);
    for _ in 0..2000 {
        sample.clear();
        for _ in 0..n {
            sample.push(ratios[rng.usize(n)]);
        }
        boots.push(median(sample.clone()));
    }
    boots.sort_by(|a, b| a.total_cmp(b));
    (med, boots[50], boots[1950], wins)
}

fn run_bench(bz2_path: &Path, rounds: usize, cold: bool) {
    let k = Kernels::detect();
    let blocks = scan_bz2(bz2_path);
    let mut prepared_runs: Vec<(Runs, usize, u32)> = Vec::new();
    let mut total_bwt_bytes = 0usize;
    for b in &blocks {
        if runs::takes_runs(b) {
            let mut r = Runs::default();
            let n = runs::front(b, &mut r, k).unwrap();
            if OpenLfCells::new(Config::A2)
                .cap(r.records().len(), n, b.orig_ptr)
                .is_some()
            {
                total_bwt_bytes += n;
                prepared_runs.push((r, n, b.orig_ptr));
            }
        }
    }
    let mut thrash = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    println!(
        "=== BENCH {} ({}, rounds={}, blocks={}, open_blocks={}, open_B={}) ===",
        bz2_path.file_name().unwrap().to_string_lossy(),
        if cold { "COLD64M" } else { "WARM" },
        rounds,
        blocks.len(),
        prepared_runs.len(),
        total_bwt_bytes
    );

    // Suite A: Open kernel only (Runs -> inverted BWT)
    let open_names = [
        "ctrl_open",
        "a1_reread",
        "a2_thin",
        "a5_packed16",
        "a5_soa16",
        "a5_soa24",
        "a5_soa32",
    ];
    let mut open_times = vec![Vec::with_capacity(rounds); open_names.len()];
    let mut ctrl_open = OpenCells::default();
    let mut lf_arms = [
        OpenLfCells::new(Config::A1),
        OpenLfCells::new(Config::A2),
        OpenLfCells::new(Config::A5_PACKED16),
        OpenLfCells::new(Config::A5_SOA16),
        OpenLfCells::new(Config::A5_SOA24),
        OpenLfCells::new(Config::A5_SOA32),
    ];
    let mut out_buf = Vec::with_capacity(900_016);

    // Warmup 1 pass
    for (r, n, p) in &prepared_runs {
        ctrl_open.invert_runs(r, *n, *p, &mut out_buf, k);
        for arm in &mut lf_arms {
            arm.invert_runs(r, *n, *p, &mut out_buf, k);
        }
    }

    for round in 0..rounds {
        for idx in 0..open_names.len() {
            let arm_idx = (idx + round) % open_names.len();
            if cold {
                thrash_l3(&mut thrash);
            }
            let t0 = Instant::now();
            let mut sum = 0usize;
            if arm_idx == 0 {
                for (r, n, p) in &prepared_runs {
                    ctrl_open.invert_runs(r, *n, *p, &mut out_buf, k);
                    sum = sum.wrapping_add(out_buf.len());
                }
            } else {
                let arm = &mut lf_arms[arm_idx - 1];
                for (r, n, p) in &prepared_runs {
                    arm.invert_runs(r, *n, *p, &mut out_buf, k);
                    sum = sum.wrapping_add(out_buf.len());
                }
            }
            black_box(sum);
            open_times[arm_idx].push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }

    println!("-- Suite A: Open kernel only (Runs -> BWT) --");
    let ctrl_med = median(open_times[0].clone());
    println!(
        "  {:12} median={:7.3} ms  ratio=1.0000",
        open_names[0], ctrl_med
    );
    for i in 1..open_names.len() {
        let med = median(open_times[i].clone());
        let (r, lo, hi, wins) = bootstrap_ratio_ci(&open_times[i], &open_times[0]);
        let scratch_kib = lf_arms[i - 1].kernel.scratch_bytes() as f64 / 1024.0;
        println!(
            "  {:12} median={:7.3} ms  ratio={:.4} [{:.4}, {:.4}]  wins={}/{}  kernel_scratch={:.1} KiB",
            open_names[i], med, r, lo, hi, wins, rounds, scratch_kib
        );
    }

    // Suite B: Full worker pipeline (Symbols -> decoded RLE1 + CRC)
    let worker_names = [
        "ctrl_worker",
        "a5_p16_wkr",
        "a5_s24_wkr",
        "a5_s32_wkr",
        "a4_fused16",
        "a4_fused24",
        "a4_fused32",
    ];
    let mut worker_times = vec![Vec::with_capacity(rounds); worker_names.len()];
    let mut s_ctrl: Scratch<OpenCells> = Scratch::default();
    let mut s_fb: Scratch<Segmented> = Scratch::default();
    let mut r_tmp = Runs::default();
    let mut lf_w = [
        OpenLfCells::new(Config::A5_PACKED16),
        OpenLfCells::new(Config::A5_SOA24),
        OpenLfCells::new(Config::A5_SOA32),
    ];
    let mut fk = [
        OpenLfKernel::default(),
        OpenLfKernel::default(),
        OpenLfKernel::default(),
    ];
    let fk_cfgs = [Config::A3_16, Config::A3_24, Config::A3_32];
    let mut work_buf = Vec::with_capacity(900_016);
    let mut dec_buf = Vec::with_capacity(1_000_000);

    // Warmup
    for b in &blocks {
        dec_buf.clear();
        let _ = decode_block(b, k, &mut s_ctrl, &mut dec_buf).unwrap();
        for (idx, cfg) in fk_cfgs.iter().enumerate() {
            dec_buf.clear();
            let _ = decode_block_fused_open_lf(
                b,
                &mut fk[idx],
                *cfg,
                &mut s_fb,
                &mut work_buf,
                &mut dec_buf,
                k,
            )
            .unwrap();
        }
    }

    for round in 0..rounds {
        for idx in 0..worker_names.len() {
            let arm_idx = (idx + round) % worker_names.len();
            if cold {
                thrash_l3(&mut thrash);
            }
            let t0 = Instant::now();
            let mut crc_xor = 0u32;
            match arm_idx {
                0 => {
                    for b in &blocks {
                        dec_buf.clear();
                        crc_xor ^= decode_block(b, k, &mut s_ctrl, &mut dec_buf).unwrap();
                    }
                }
                1..=3 => {
                    let cells = &mut lf_w[arm_idx - 1];
                    for b in &blocks {
                        dec_buf.clear();
                        if runs::takes_runs(b) {
                            let n = runs::front(b, &mut r_tmp, k).unwrap();
                            cells.invert_runs(&r_tmp, n, b.orig_ptr, &mut work_buf, k);
                            mibz2::rle::unrle(&work_buf, &mut dec_buf, k).unwrap();
                            let c = mibz2::crc::crc32(&dec_buf, k);
                            assert_eq!(c, b.crc);
                            crc_xor ^= c;
                        } else {
                            crc_xor ^= decode_block(b, k, &mut s_fb, &mut dec_buf).unwrap();
                        }
                    }
                }
                4..=6 => {
                    let fi = arm_idx - 4;
                    let cfg = fk_cfgs[fi];
                    let kern = &mut fk[fi];
                    for b in &blocks {
                        dec_buf.clear();
                        let (_o, c) = decode_block_fused_open_lf(
                            b,
                            kern,
                            cfg,
                            &mut s_fb,
                            &mut work_buf,
                            &mut dec_buf,
                            k,
                        )
                        .unwrap();
                        crc_xor ^= c;
                    }
                }
                _ => unreachable!(),
            }
            black_box(crc_xor);
            worker_times[arm_idx].push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }

    println!("-- Suite B: Full worker (Symbols -> decoded RLE1 + CRC) --");
    let w_ctrl_med = median(worker_times[0].clone());
    println!(
        "  {:12} median={:7.3} ms  ratio=1.0000",
        worker_names[0], w_ctrl_med
    );
    for i in 1..worker_names.len() {
        let med = median(worker_times[i].clone());
        let (r, lo, hi, wins) = bootstrap_ratio_ci(&worker_times[i], &worker_times[0]);
        println!(
            "  {:12} median={:7.3} ms  ratio={:.4} [{:.4}, {:.4}]  wins={}/{}",
            worker_names[i], med, r, lo, hi, wins, rounds
        );
    }
    if let Some(hwm) = read_vm_hwm_kib() {
        println!("  process VmHWM: {hwm} KiB");
    }
}

fn run_profile(arm: &str, bz2_path: &Path) {
    let k = Kernels::detect();
    let blocks = scan_bz2(bz2_path);
    let mut out_buf = Vec::with_capacity(900_016);
    let mut dec_buf = Vec::with_capacity(1_000_000);
    let mut crc_xor = 0u32;

    match arm {
        "ctrl_open" | "a1_reread" | "a2_thin" | "a3_soa16" | "a3_soa24" | "a3_soa32"
        | "a5_packed16" | "a5_soa16" | "a5_soa24" | "a5_soa32" => {
            let mut prepared = Vec::new();
            for b in &blocks {
                if runs::takes_runs(b) {
                    let mut r = Runs::default();
                    let n = runs::front(b, &mut r, k).unwrap();
                    if OpenLfCells::new(Config::A2)
                        .cap(r.records().len(), n, b.orig_ptr)
                        .is_some()
                    {
                        prepared.push((r, n, b.orig_ptr));
                    }
                }
            }
            if arm == "ctrl_open" {
                let mut c = OpenCells::default();
                for (r, n, p) in &prepared {
                    c.invert_runs(r, *n, *p, &mut out_buf, k);
                    crc_xor ^= out_buf.len() as u32;
                }
            } else {
                let cfg = match arm {
                    "a1_reread" => Config::A1,
                    "a2_thin" => Config::A2,
                    "a3_soa16" => Config::A3_16,
                    "a3_soa24" => Config::A3_24,
                    "a3_soa32" => Config::A3_32,
                    "a5_packed16" => Config::A5_PACKED16,
                    "a5_soa16" => Config::A5_SOA16,
                    "a5_soa24" => Config::A5_SOA24,
                    "a5_soa32" => Config::A5_SOA32,
                    _ => unreachable!(),
                };
                let mut c = OpenLfCells::new(cfg);
                for (r, n, p) in &prepared {
                    c.invert_runs(r, *n, *p, &mut out_buf, k);
                    crc_xor ^= out_buf.len() as u32;
                }
                eprintln!(
                    "profile {arm}: opened={} kernel_scratch_kib={:.1}",
                    c.opened,
                    c.kernel.scratch_bytes() as f64 / 1024.0
                );
            }
        }
        "ctrl_worker" => {
            let mut s: Scratch<OpenCells> = Scratch::default();
            for b in &blocks {
                dec_buf.clear();
                crc_xor ^= decode_block(b, k, &mut s, &mut dec_buf).unwrap();
            }
        }
        "a2_worker" | "a3_24_worker" | "a3_32_worker" | "a5_p16_wkr" | "a5_s24_wkr"
        | "a5_s32_wkr" => {
            let cfg = match arm {
                "a2_worker" => Config::A2,
                "a3_24_worker" => Config::A3_24,
                "a3_32_worker" => Config::A3_32,
                "a5_p16_wkr" => Config::A5_PACKED16,
                "a5_s24_wkr" => Config::A5_SOA24,
                "a5_s32_wkr" => Config::A5_SOA32,
                _ => unreachable!(),
            };
            let mut cells = OpenLfCells::new(cfg);
            let mut r_tmp = Runs::default();
            let mut s_fb: Scratch<Segmented> = Scratch::default();
            for b in &blocks {
                dec_buf.clear();
                if runs::takes_runs(b) {
                    let n = runs::front(b, &mut r_tmp, k).unwrap();
                    cells.invert_runs(&r_tmp, n, b.orig_ptr, &mut out_buf, k);
                    mibz2::rle::unrle(&out_buf, &mut dec_buf, k).unwrap();
                    let c = mibz2::crc::crc32(&dec_buf, k);
                    assert_eq!(c, b.crc);
                    crc_xor ^= c;
                } else {
                    crc_xor ^= decode_block(b, k, &mut s_fb, &mut dec_buf).unwrap();
                }
            }
            eprintln!(
                "profile {arm}: opened={} fb={} kernel_scratch_kib={:.1}",
                cells.opened,
                cells.fallback_count,
                cells.kernel.scratch_bytes() as f64 / 1024.0
            );
        }
        "a4_fused16" | "a4_fused24" | "a4_fused32" => {
            let cfg = match arm {
                "a4_fused16" => Config::A3_16,
                "a4_fused24" => Config::A3_24,
                "a4_fused32" => Config::A3_32,
                _ => unreachable!(),
            };
            let mut fk = OpenLfKernel::default();
            let mut s_fb: Scratch<Segmented> = Scratch::default();
            let mut done = 0usize;
            let mut fb = 0usize;
            for b in &blocks {
                dec_buf.clear();
                let (o, c) = decode_block_fused_open_lf(
                    b,
                    &mut fk,
                    cfg,
                    &mut s_fb,
                    &mut out_buf,
                    &mut dec_buf,
                    k,
                )
                .unwrap();
                match o {
                    FusedOutcome::Done(_) => done += 1,
                    FusedOutcome::Fallback => fb += 1,
                }
                crc_xor ^= c;
            }
            eprintln!(
                "profile {arm}: fused={done} fb={fb} kernel_scratch_kib={:.1}",
                fk.scratch_bytes() as f64 / 1024.0
            );
        }
        other => panic!("unknown arm {other}"),
    }
    black_box(crc_xor);
    if let Some(hwm) = read_vm_hwm_kib() {
        eprintln!("profile {arm}: VmHWM={hwm} KiB");
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("usage:\n  verify <corpora_dir>\n  bench <bz2_path> <rounds> [warm|cold]\n  profile <arm> <bz2_path>");
        std::process::exit(2);
    }
    match args[1].as_str() {
        "verify" => run_verify(Path::new(&args[2])),
        "bench" => {
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(11);
            let cold = args.get(4).map(|s| s == "cold").unwrap_or(false);
            run_bench(Path::new(&args[2]), rounds, cold);
        }
        "profile" => {
            run_profile(&args[2], Path::new(&args[3]));
        }
        other => panic!("unknown subcommand {other}"),
    }
}
