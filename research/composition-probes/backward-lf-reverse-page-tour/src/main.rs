use backward_lf_reverse_page_tour::fused_mtf::{front_fused_open_lf, FusedMtfScratch};
use backward_lf_reverse_page_tour::open_lf::{Cap, OpenLfKernel, StageTimings, WireKind, LIMIT};
use backward_lf_reverse_page_tour::tour_rev::Run;
use mibz2::block::Symbols;
use mibz2::bwt::{InverseBwt, OpenCells, Segmented};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, ErrorKind, Kernels, Scratch};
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

#[allow(clippy::too_many_arguments)]
fn decode_worker_lf(
    b: &Symbols,
    runs: &mut Runs,
    lf: &mut OpenLfKernel,
    seg: &mut Segmented,
    rle_runs: &mut Vec<Run>,
    out: &mut Vec<u8>,
    wire_kind: WireKind,
    k: Kernels,
    mut timings: Option<&mut StageTimings>,
) -> Result<u32, ErrorKind> {
    let n = runs::front(b, runs, k)?;
    if (b.orig_ptr as usize) >= n {
        return Err(ErrorKind::BadOrigPtr);
    }
    let recs = runs.records();
    if let Some(cap) = Cap::for_block(n, recs.len()) {
        if let Some(res) = lf.try_run_settle(
            recs,
            n,
            b.orig_ptr,
            LIMIT,
            cap,
            wire_kind,
            out,
            rle_runs,
            k,
            timings.as_deref_mut(),
        ) {
            if let Ok(crc) = res {
                if let Some(t) = timings {
                    t.open_blocks += 1;
                }
                if crc != b.crc {
                    return Err(ErrorKind::BlockCrc {
                        stored: b.crc,
                        computed: crc,
                    });
                }
                return Ok(crc);
            }
        }
    }
    let t0 = timings.as_ref().map(|_| Instant::now());
    let _ = seg.invert_runs(runs, n, b.orig_ptr, out, k);
    let mut unrl = Vec::with_capacity(out.len());
    mibz2::rle::unrle(out, &mut unrl, k)?;
    *out = unrl;
    let crc = mibz2::crc::crc32(out, k);
    if let (Some(t), Some(start)) = (timings, t0) {
        t.fallback_ns += start.elapsed().as_nanos() as u64;
        t.fallback_blocks += 1;
    }
    if crc != b.crc {
        return Err(ErrorKind::BlockCrc {
            stored: b.crc,
            computed: crc,
        });
    }
    Ok(crc)
}

#[allow(clippy::too_many_arguments)]
fn decode_worker_fused(
    b: &Symbols,
    runs: &mut Runs,
    lf: &mut OpenLfKernel,
    fused_scratch: &mut FusedMtfScratch,
    seg: &mut Segmented,
    rle_runs: &mut Vec<Run>,
    out: &mut Vec<u8>,
    wire_kind: WireKind,
    k: Kernels,
    mut timings: Option<&mut StageTimings>,
) -> Result<u32, ErrorKind> {
    let t0 = timings.as_ref().map(|_| Instant::now());
    let maybe = front_fused_open_lf(b, &mut lf.edges, fused_scratch, k)?;
    if let (Some(t), Some(start)) = (timings.as_deref_mut(), t0) {
        t.pass1_ns += start.elapsed().as_nanos() as u64;
    }
    if let Some((n, fp)) = maybe {
        if let Ok(crc) = lf.finish_settle(
            &fp,
            &fused_scratch.runs,
            n,
            b.orig_ptr,
            LIMIT,
            wire_kind,
            out,
            rle_runs,
            k,
            timings.as_deref_mut(),
        ) {
            if let Some(t) = timings {
                t.open_blocks += 1;
            }
            if crc != b.crc {
                return Err(ErrorKind::BlockCrc {
                    stored: b.crc,
                    computed: crc,
                });
            }
            return Ok(crc);
        }
    }
    let t1 = timings.as_ref().map(|_| Instant::now());
    let n = runs::front(b, runs, k)?;
    if (b.orig_ptr as usize) >= n {
        return Err(ErrorKind::BadOrigPtr);
    }
    let _ = seg.invert_runs(runs, n, b.orig_ptr, out, k);
    let mut unrl = Vec::with_capacity(out.len());
    mibz2::rle::unrle(out, &mut unrl, k)?;
    *out = unrl;
    let crc = mibz2::crc::crc32(out, k);
    if let (Some(t), Some(start)) = (timings, t1) {
        t.fallback_ns += start.elapsed().as_nanos() as u64;
        t.fallback_blocks += 1;
    }
    if crc != b.crc {
        return Err(ErrorKind::BlockCrc {
            stored: b.crc,
            computed: crc,
        });
    }
    Ok(crc)
}

fn verify_column(kernel: &mut OpenLfKernel, l: &[u8], p: u32, limits: &[u32]) {
    let recs = column_to_records(l);
    let want = plain_inverse(l, p);
    let mut out = Vec::new();
    for &limit in limits {
        for &wk in &[WireKind::SafeSeq, WireKind::Avx2Ramp] {
            out.clear();
            out.extend(want.iter().map(|&b| !b));
            let res = kernel.try_run_bwt(&recs, l.len(), p, limit, Cap::NONE, wk, &mut out);
            assert!(res.is_some());
            assert_eq!(
                out,
                want,
                "MISMATCH n={} p={} limit={} wire={:?}",
                l.len(),
                p,
                limit,
                wk
            );
        }
    }
}

fn run_verify(corpora_dir: &Path) {
    let mut kernel = OpenLfKernel::default();
    let mut total_cases = 0usize;

    // 1. Exhaustive binary n = 1..=8
    let bin_limits = [1, 2, 3, 4, 16];
    let mut l = Vec::new();
    for n in 1..=8usize {
        for mask in 0..(1u32 << n) {
            l.clear();
            for i in 0..n {
                l.push(if (mask >> i) & 1 != 0 { b'b' } else { b'a' });
            }
            for p in 0..n as u32 {
                verify_column(&mut kernel, &l, p, &bin_limits);
                total_cases += bin_limits.len() * 2;
            }
        }
    }
    println!(
        "[PASS] Exhaustive binary n=1..=8 x all marks x 5 limits x 2 wire modes ({total_cases} checks)"
    );

    // 2. Exhaustive ternary n = 1..=5
    let tern_limits = [1, 2, 16];
    let mut tern_cases = 0usize;
    for n in 1..=5usize {
        let total = 3usize.pow(n as u32);
        for mut code in 0..total {
            l.clear();
            for _ in 0..n {
                l.push(b'a' + (code % 3) as u8);
                code /= 3;
            }
            for p in 0..n as u32 {
                verify_column(&mut kernel, &l, p, &tern_limits);
                tern_cases += tern_limits.len() * 2;
            }
        }
    }
    println!(
        "[PASS] Exhaustive ternary n=1..=5 x all marks x 3 limits x 2 wire modes ({tern_cases} checks)"
    );

    // 3. Edge cases: single-byte, periodic, mark-in-thick, LONG > 4096 B, m = 255/256/257/65536
    let mut edge_cases = 0usize;
    for &n in &[1usize, 2, 16, 17, 127, 128, 255, 256, 257, 5000] {
        let col = vec![b'Z'; n];
        for &p in &[0u32, (n / 2) as u32, (n - 1) as u32] {
            verify_column(&mut kernel, &col, p, &[16]);
            edge_cases += 2;
        }
    }
    // Seeded random columns with varying run lengths (including multi-cycle and LONG words)
    let mut rng = Lcg(0xDEAD_BEEF_CAFE_BABEu64);
    for case in 0..60 {
        let n = 500 + rng.usize(12_000);
        let alpha = 2 + (case % 6);
        let mut col = Vec::with_capacity(n);
        while col.len() < n {
            let b = b'a' + (rng.usize(alpha) as u8);
            let w = if rng.usize(10) == 0 {
                17 + rng.usize(80)
            } else {
                1 + rng.usize(16)
            };
            let take = w.min(n - col.len());
            col.extend(std::iter::repeat(b).take(take));
        }
        let p = rng.usize(n) as u32;
        verify_column(&mut kernel, &col, p, &[4, 16]);
        edge_cases += 4;
    }
    // Non-injective records (adjacent equal-byte records with w < 127)
    let non_inj = vec![(u16::from(b'a') << 8) | 3, (u16::from(b'a') << 8) | 5, (u16::from(b'b') << 8) | 2];
    let raw_ni = vec![b'a', b'a', b'a', b'a', b'a', b'a', b'a', b'a', b'b', b'b'];
    let want_ni = plain_inverse(&raw_ni, 4);
    let mut out_ni = Vec::new();
    assert!(kernel
        .try_run_bwt(&non_inj, raw_ni.len(), 4, 16, Cap::NONE, WireKind::Avx2Ramp, &mut out_ni)
        .is_some());
    assert_eq!(out_ni, want_ni);
    edge_cases += 1;
    println!("[PASS] Edge cases + seeded columns + non-injective fallback ({edge_cases} checks)");

    // 4. Real-corpus parity across Wikidata + non-Wikidata corpora
    let k = Kernels::detect();
    let files = [
        corpora_dir.join("wikidata.bz2"),
        corpora_dir.join("open-lf-fixtures/open_dense_rn.bz2"),
        corpora_dir.join("open-lf-fixtures/open_mid_rn.bz2"),
        corpora_dir.join("open-lf-fixtures/open_low_rn.bz2"),
        corpora_dir.join("open-lf-fixtures/open_low_rn_runts.bz2"),
        corpora_dir.join("rust_src.bz2"),
        corpora_dir.join("docs_md.bz2"),
    ];
    let mut total_blocks = 0usize;
    let mut total_open = 0usize;
    for path in &files {
        if !path.exists() {
            println!("[SKIP] Missing {}", path.display());
            continue;
        }
        let blocks = scan_bz2(path);
        let mut ctrl_scratch = Scratch::<OpenCells>::default();
        let mut runs = Runs::default();
        let mut lf = OpenLfKernel::default();
        let mut fused_scratch = FusedMtfScratch::default();
        let mut seg = Segmented::default();
        let mut rle_runs = Vec::new();
        let mut want_out = Vec::new();
        let mut out_a1 = Vec::new();
        let mut out_a2 = Vec::new();
        let mut out_a3 = Vec::new();
        let mut t_a2 = StageTimings::default();

        for (bi, b) in blocks.iter().enumerate() {
            want_out.clear();
            let want_crc = decode_block(b, k, &mut ctrl_scratch, &mut want_out)
                .unwrap_or_else(|e| panic!("ctrl fail {} block {bi}: {e:?}", path.display()));

            out_a1.clear();
            let c1 = decode_worker_lf(
                b,
                &mut runs,
                &mut lf,
                &mut seg,
                &mut rle_runs,
                &mut out_a1,
                WireKind::SafeSeq,
                k,
                None,
            )
            .unwrap_or_else(|e| panic!("A1 fail {} block {bi}: {e:?}", path.display()));
            assert_eq!(c1, want_crc, "A1 CRC mismatch {} block {bi}", path.display());
            assert_eq!(out_a1, want_out, "A1 byte mismatch {} block {bi}", path.display());

            out_a2.clear();
            let c2 = decode_worker_lf(
                b,
                &mut runs,
                &mut lf,
                &mut seg,
                &mut rle_runs,
                &mut out_a2,
                WireKind::Avx2Ramp,
                k,
                Some(&mut t_a2),
            )
            .unwrap_or_else(|e| panic!("A2 fail {} block {bi}: {e:?}", path.display()));
            assert_eq!(c2, want_crc, "A2 CRC mismatch {} block {bi}", path.display());
            assert_eq!(out_a2, want_out, "A2 byte mismatch {} block {bi}", path.display());

            out_a3.clear();
            let c3 = decode_worker_fused(
                b,
                &mut runs,
                &mut lf,
                &mut fused_scratch,
                &mut seg,
                &mut rle_runs,
                &mut out_a3,
                WireKind::Avx2Ramp,
                k,
                None,
            )
            .unwrap_or_else(|e| panic!("A3 fail {} block {bi}: {e:?}", path.display()));
            assert_eq!(c3, want_crc, "A3 CRC mismatch {} block {bi}", path.display());
            assert_eq!(out_a3, want_out, "A3 byte mismatch {} block {bi}", path.display());
        }
        println!(
            "[PASS] {:32} : {:4} blocks ({:4} Open, {:4} Seg) 100% byte+CRC exact across A1/A2/A3",
            path.file_name().unwrap().to_string_lossy(),
            blocks.len(),
            t_a2.open_blocks,
            t_a2.fallback_blocks
        );
        total_blocks += blocks.len();
        total_open += t_a2.open_blocks;
    }

    // 5. Malformed-input ErrorKind parity
    let clone_symbols = |s: &Symbols| Symbols {
        crc: s.crc,
        orig_ptr: s.orig_ptr,
        seq_to_unseq: s.seq_to_unseq,
        syms: s.syms.clone(),
        eob: s.eob,
        max_len: s.max_len,
    };
    let wd_path = corpora_dir.join("wikidata.bz2");
    if wd_path.exists() {
        let blocks = scan_bz2(&wd_path);
        let sample = blocks.iter().find(|b| b.syms.len() > 10_000).unwrap();
        let mut ctrl_scratch = Scratch::<OpenCells>::default();
        let mut runs = Runs::default();
        let mut lf = OpenLfKernel::default();
        let mut fused_scratch = FusedMtfScratch::default();
        let mut seg = Segmented::default();
        let mut rle_runs = Vec::new();
        let mut out = Vec::new();

        // BadOrigPtr
        let mut bad_ptr = clone_symbols(sample);
        bad_ptr.orig_ptr = 900_000;
        let e_ctrl = decode_block(&bad_ptr, k, &mut ctrl_scratch, &mut out).unwrap_err();
        let e_a2 = decode_worker_lf(
            &bad_ptr, &mut runs, &mut lf, &mut seg, &mut rle_runs, &mut out, WireKind::Avx2Ramp, k, None,
        ).unwrap_err();
        let e_a3 = decode_worker_fused(
            &bad_ptr, &mut runs, &mut lf, &mut fused_scratch, &mut seg, &mut rle_runs, &mut out, WireKind::Avx2Ramp, k, None,
        ).unwrap_err();
        assert_eq!(e_ctrl, ErrorKind::BadOrigPtr);
        assert_eq!(e_a2, ErrorKind::BadOrigPtr);
        assert_eq!(e_a3, ErrorKind::BadOrigPtr);

        // BlockCrc
        let mut bad_crc = clone_symbols(sample);
        bad_crc.crc ^= 1;
        let e_ctrl = decode_block(&bad_crc, k, &mut ctrl_scratch, &mut out).unwrap_err();
        let e_a2 = decode_worker_lf(
            &bad_crc, &mut runs, &mut lf, &mut seg, &mut rle_runs, &mut out, WireKind::Avx2Ramp, k, None,
        ).unwrap_err();
        let e_a3 = decode_worker_fused(
            &bad_crc, &mut runs, &mut lf, &mut fused_scratch, &mut seg, &mut rle_runs, &mut out, WireKind::Avx2Ramp, k, None,
        ).unwrap_err();
        assert!(matches!(e_ctrl, ErrorKind::BlockCrc { .. }));
        assert_eq!(e_a2, e_ctrl);
        assert_eq!(e_a3, e_ctrl);

        // BlockTooLong
        let mut too_long = clone_symbols(sample);
        too_long.max_len = 100;
        let e_ctrl = decode_block(&too_long, k, &mut ctrl_scratch, &mut out).unwrap_err();
        let e_a2 = decode_worker_lf(
            &too_long, &mut runs, &mut lf, &mut seg, &mut rle_runs, &mut out, WireKind::Avx2Ramp, k, None,
        ).unwrap_err();
        let e_a3 = decode_worker_fused(
            &too_long, &mut runs, &mut lf, &mut fused_scratch, &mut seg, &mut rle_runs, &mut out, WireKind::Avx2Ramp, k, None,
        ).unwrap_err();
        assert_eq!(e_ctrl, ErrorKind::BlockTooLong);
        assert_eq!(e_a2, ErrorKind::BlockTooLong);
        assert_eq!(e_a3, ErrorKind::BlockTooLong);

        // RunTooLong (25 consecutive RUNA symbols)
        let mut run_long = clone_symbols(sample);
        run_long.syms = vec![0u16; 25];
        run_long.syms.push(run_long.eob);
        let e_ctrl = decode_block(&run_long, k, &mut ctrl_scratch, &mut out).unwrap_err();
        let e_a2 = decode_worker_lf(
            &run_long, &mut runs, &mut lf, &mut seg, &mut rle_runs, &mut out, WireKind::Avx2Ramp, k, None,
        ).unwrap_err();
        let e_a3 = decode_worker_fused(
            &run_long, &mut runs, &mut lf, &mut fused_scratch, &mut seg, &mut rle_runs, &mut out, WireKind::Avx2Ramp, k, None,
        ).unwrap_err();
        assert_eq!(e_ctrl, ErrorKind::RunTooLong);
        assert_eq!(e_a2, ErrorKind::RunTooLong);
        assert_eq!(e_a3, ErrorKind::RunTooLong);

        println!("[PASS] Malformed-input ErrorKind parity (4/4: BadOrigPtr, BlockCrc, BlockTooLong, RunTooLong)");
    }

    println!("[ALL RULE 1 CHECKS PASSED] {total_blocks} real blocks ({total_open} Open)");
}

fn median_f64(xs: &mut [f64]) -> f64 {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = xs.len();
    if n % 2 == 1 {
        xs[n / 2]
    } else {
        0.5 * (xs[n / 2 - 1] + xs[n / 2])
    }
}

fn bootstrap_ratio_ci(ctrl: &[f64], arm: &[f64]) -> (f64, f64, f64, usize) {
    let n = ctrl.len();
    let mut ratios: Vec<f64> = ctrl.iter().zip(arm).map(|(c, a)| a / c).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let med = median_f64(&mut ratios);
    let mut rng = Lcg(0x1234_5678_9ABC_DEF0);
    let mut boot = Vec::with_capacity(2000);
    let mut sample = vec![0.0; n];
    for _ in 0..2000 {
        for s in &mut sample {
            *s = ratios[rng.usize(n)];
        }
        boot.push(median_f64(&mut sample));
    }
    boot.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let lo = boot[(0.025 * boot.len() as f64) as usize];
    let hi = boot[(0.975 * boot.len() as f64) as usize];
    (med, lo, hi, wins)
}

fn run_bench(path: &Path, rounds: usize, fresh: bool) {
    let k = Kernels::detect();
    let blocks = scan_bz2(path);

    // Precompute total decoded bytes
    let mut total_raw_bytes = 0usize;
    {
        let mut sc = Scratch::<OpenCells>::default();
        let mut tmp = Vec::new();
        for b in &blocks {
            tmp.clear();
            let _ = decode_block(b, k, &mut sc, &mut tmp).unwrap();
            total_raw_bytes += tmp.len();
        }
    }

    let mut ctrl_scratch = Scratch::<OpenCells>::default();
    let mut runs = Runs::default();
    let mut lf = OpenLfKernel::default();
    let mut fused_scratch = FusedMtfScratch::default();
    let mut seg = Segmented::default();
    let mut rle_runs = Vec::new();
    let mut out = Vec::new();

    // Warmup + stage breakdown pass
    let mut t_a1 = StageTimings::default();
    let mut t_a2 = StageTimings::default();
    let mut t_a3 = StageTimings::default();
    for b in &blocks {
        out.clear();
        let _ = decode_block(b, k, &mut ctrl_scratch, &mut out).unwrap();
        out.clear();
        let _ = decode_worker_lf(b, &mut runs, &mut lf, &mut seg, &mut rle_runs, &mut out, WireKind::SafeSeq, k, Some(&mut t_a1)).unwrap();
        out.clear();
        let _ = decode_worker_lf(b, &mut runs, &mut lf, &mut seg, &mut rle_runs, &mut out, WireKind::Avx2Ramp, k, Some(&mut t_a2)).unwrap();
        out.clear();
        let _ = decode_worker_fused(b, &mut runs, &mut lf, &mut fused_scratch, &mut seg, &mut rle_runs, &mut out, WireKind::Avx2Ramp, k, Some(&mut t_a3)).unwrap();
    }
    let lf_scratch_kib = lf.scratch_bytes() as f64 / 1024.0;
    let fused_scratch_kib = (lf.scratch_bytes() + fused_scratch.scratch_bytes()) as f64 / 1024.0;

    let mut ctrl_ms = Vec::with_capacity(rounds);
    let mut a1_ms = Vec::with_capacity(rounds);
    let mut a2_ms = Vec::with_capacity(rounds);
    let mut a3_ms = Vec::with_capacity(rounds);

    for r in 0..rounds {
        let order = [
            (r) % 4,
            (r + 1) % 4,
            (r + 2) % 4,
            (r + 3) % 4,
        ];
        let mut res = [0.0f64; 4];
        for &arm in &order {
            let t0 = Instant::now();
            let mut acc_crc = 0u32;
            match arm {
                0 => {
                    for b in &blocks {
                        if fresh {
                            out = Vec::new();
                        } else {
                            out.clear();
                        }
                        acc_crc ^= decode_block(b, k, &mut ctrl_scratch, &mut out).unwrap();
                    }
                }
                1 => {
                    for b in &blocks {
                        if fresh {
                            out = Vec::new();
                        } else {
                            out.clear();
                        }
                        acc_crc ^= decode_worker_lf(
                            b, &mut runs, &mut lf, &mut seg, &mut rle_runs, &mut out, WireKind::SafeSeq, k, None,
                        ).unwrap();
                    }
                }
                2 => {
                    for b in &blocks {
                        if fresh {
                            out = Vec::new();
                        } else {
                            out.clear();
                        }
                        acc_crc ^= decode_worker_lf(
                            b, &mut runs, &mut lf, &mut seg, &mut rle_runs, &mut out, WireKind::Avx2Ramp, k, None,
                        ).unwrap();
                    }
                }
                3 => {
                    for b in &blocks {
                        if fresh {
                            out = Vec::new();
                        } else {
                            out.clear();
                        }
                        acc_crc ^= decode_worker_fused(
                            b, &mut runs, &mut lf, &mut fused_scratch, &mut seg, &mut rle_runs, &mut out, WireKind::Avx2Ramp, k, None,
                        ).unwrap();
                    }
                }
                _ => unreachable!(),
            }
            black_box(acc_crc);
            res[arm] = t0.elapsed().as_secs_f64() * 1000.0;
        }
        ctrl_ms.push(res[0]);
        a1_ms.push(res[1]);
        a2_ms.push(res[2]);
        a3_ms.push(res[3]);
    }

    let mut c_sorted = ctrl_ms.clone();
    let mut a1_sorted = a1_ms.clone();
    let mut a2_sorted = a2_ms.clone();
    let mut a3_sorted = a3_ms.clone();
    let c_med = median_f64(&mut c_sorted);
    let a1_med = median_f64(&mut a1_sorted);
    let a2_med = median_f64(&mut a2_sorted);
    let a3_med = median_f64(&mut a3_sorted);

    let (r1, lo1, hi1, w1) = bootstrap_ratio_ci(&ctrl_ms, &a1_ms);
    let (r2, lo2, hi2, w2) = bootstrap_ratio_ci(&ctrl_ms, &a2_ms);
    let (r3, lo3, hi3, w3) = bootstrap_ratio_ci(&ctrl_ms, &a3_ms);

    let mode = if fresh { "FRESH_OUT" } else { "REUSE_OUT" };
    println!(
        "\n=== {} ({} blocks: {} Open / {} Seg, {:.2} MB raw, n={}, {}) ===",
        path.file_name().unwrap().to_string_lossy(),
        blocks.len(),
        t_a2.open_blocks,
        t_a2.fallback_blocks,
        total_raw_bytes as f64 / 1e6,
        rounds,
        mode
    );
    println!("  Ctrl (v0.5.33) : {:8.2} ms  ({:.2} MB/s)", c_med, (total_raw_bytes as f64 / 1e6) / (c_med / 1e3));
    println!(
        "  A1_lf_safe     : {:8.2} ms  ratio={:.4} [{:.4}, {:.4}] ({}/{})  scratch={:.1} KiB",
        a1_med, r1, lo1, hi1, w1, rounds, lf_scratch_kib
    );
    println!(
        "  A2_lf_avx2     : {:8.2} ms  ratio={:.4} [{:.4}, {:.4}] ({}/{})  scratch={:.1} KiB",
        a2_med, r2, lo2, hi2, w2, rounds, lf_scratch_kib
    );
    println!(
        "  A3_fused_mtf   : {:8.2} ms  ratio={:.4} [{:.4}, {:.4}] ({}/{})  scratch={:.1} KiB",
        a3_med, r3, lo3, hi3, w3, rounds, fused_scratch_kib
    );

    let ms = |ns: u64| ns as f64 / 1e6;
    println!("  Stage breakdown (single pass, ms):");
    println!(
        "    A1_lf_safe   : Pass1={:6.2}  Ind={:6.2}  Wire={:6.2}  Chase={:6.2}  Spell+RLE1+CRC={:6.2}  Fallback={:6.2}",
        ms(t_a1.pass1_ns), ms(t_a1.induce_ns), ms(t_a1.wire_ns), ms(t_a1.chase_ns), ms(t_a1.spell_ns), ms(t_a1.fallback_ns)
    );
    println!(
        "    A2_lf_avx2   : Pass1={:6.2}  Ind={:6.2}  Wire={:6.2}  Chase={:6.2}  Spell+RLE1+CRC={:6.2}  Fallback={:6.2}",
        ms(t_a2.pass1_ns), ms(t_a2.induce_ns), ms(t_a2.wire_ns), ms(t_a2.chase_ns), ms(t_a2.spell_ns), ms(t_a2.fallback_ns)
    );
    println!(
        "    A3_fused_mtf : MTF+P1={:6.2} Ind={:6.2}  Wire={:6.2}  Chase={:6.2}  Spell+RLE1+CRC={:6.2}  Fallback={:6.2}",
        ms(t_a3.pass1_ns), ms(t_a3.induce_ns), ms(t_a3.wire_ns), ms(t_a3.chase_ns), ms(t_a3.spell_ns), ms(t_a3.fallback_ns)
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage:\n  verify <corpora_dir>\n  bench <corpus.bz2> [rounds=15] [reuse|fresh]");
        std::process::exit(1);
    }
    match args[1].as_str() {
        "verify" => run_verify(Path::new(&args[2])),
        "bench" => {
            let rounds: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(15);
            let fresh = args.get(4).map(|s| s == "fresh").unwrap_or(false);
            run_bench(Path::new(&args[2]), rounds, fresh);
        }
        other => {
            eprintln!("Unknown subcommand: {other}");
            std::process::exit(1);
        }
    }
}
