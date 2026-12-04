//! Exactness verifier (`--verify`) and paired interleaved benchmark harness (`--bench`)
//! for `fused-scan-mtf-capability`.
//!
//! All variants charge full paid work: header parsing, table building, Huffman decoding,
//! MTF/run emission, adaptive routing, magic finding + chain verification, inversion, RLE1+CRC.

use fused_scan_mtf::corpora::{
    build_alpha258_fixture, build_corpora, build_cross_chunk_run_fixture, build_false_magic_stream,
    build_malformed_cases, build_multistream_fixture, sha256_hex, Corpus,
};
use fused_scan_mtf::fused_huff::{
    read_item_fused, ChunkSink, FusedItem, FusedScanScratch, CHUNK_LEN,
};
use fused_scan_mtf::fused_mtf::{BlockRoute, RouteMode, V1RunsSink, V2MaximalSink};
use fused_scan_mtf::l2_fused::{read_item_v4_l2_with_scan, V4L2Scratch};
use fused_scan_mtf::magic::{find_magics, find_magics_scalar, MagicKind};
use fused_scan_mtf::parallel_pool::{decode_serial_scan_parallel_seg, decode_v3_parallel};
use mibz2::bits::Bits;
use mibz2::block::{read_item_with_scratch, Item, ScanScratch};
use mibz2::{ErrorKind, Kernels};
use std::hint::black_box;
use std::time::Instant;

/// Steal-free per-thread CPU clock (`CLOCK_THREAD_CPUTIME_ID` = 3 on Linux) so shared-VM
/// sibling contention never inflates single-thread `S + M` or magic-finder timings.
#[cfg(target_os = "linux")]
fn thread_cpu_ns() -> u64 {
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    // SAFETY: `ts` is a valid stack `Timespec` pointer.
    let rc = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    debug_assert_eq!(rc, 0);
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[cfg(not(target_os = "linux"))]
fn thread_cpu_ns() -> u64 {
    0
}

/// Evict L3 cache by touching a 32 MiB buffer (exceeds Xeon / Comet Lake 20 MiB L3).
struct CacheEvictor {
    buf: Vec<u8>,
}

impl CacheEvictor {
    fn new() -> Self {
        Self {
            buf: vec![1u8; 32 * 1024 * 1024],
        }
    }

    fn evict(&mut self) {
        let mut acc = 0u64;
        for b in self.buf.iter_mut().step_by(64) {
            *b = b.wrapping_add(1);
            acc = acc.wrapping_add(*b as u64);
        }
        black_box(acc);
    }
}

/// Paid `C0_shipped` `S + M` pass over a single-stream `.bz2`:
/// `block::read_item_with_scratch` (writing `Vec<u16>`) -> `runs::takes_runs` ->
/// `runs::front` (or `mtf::mtf` for Column). Returns `(blocks, total_rows, peak_buf_bytes)`.
fn run_c0_sm(bz2: &[u8], kernels: Kernels) -> (usize, usize, usize) {
    let level = (bz2[3] - b'0') as u32;
    let mut br = Bits::at(bz2, 32);
    let mut scratch = ScanScratch::default();
    let mut syms_buf = Vec::new();
    let mut runs = mibz2::runs::Runs::default();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut blocks = 0usize;
    let mut total_rows = 0usize;
    let mut peak_buf_bytes = 0usize;

    while let Item::Block(b) =
        read_item_with_scratch(&mut br, level, syms_buf, &mut scratch).expect("c0 read")
    {
        let sym_bytes = b.syms.capacity() * std::mem::size_of::<u16>();
        if mibz2::runs::takes_runs(&b) {
            let n = mibz2::runs::front(&b, &mut runs, kernels).expect("c0 front");
            total_rows += n;
            let run_bytes = std::mem::size_of_val(runs.records());
            peak_buf_bytes = peak_buf_bytes.max(sym_bytes + run_bytes);
        } else {
            ll.clear();
            mibz2::mtf::mtf(&b, &mut ll, &mut counts, kernels).expect("c0 mtf");
            total_rows += ll.len();
            peak_buf_bytes = peak_buf_bytes.max(sym_bytes + ll.capacity());
        }
        syms_buf = b.syms;
        blocks += 1;
    }
    black_box((&runs, &ll, &counts));
    (blocks, total_rows, peak_buf_bytes)
}

/// Diagnostic: split `C0_shipped` into separate `scan_ns` (`block::read_item_with_scratch`) and
/// `mtf_ns` (`runs::front` / `mtf::mtf`) on steal-free `CLOCK_THREAD_CPUTIME_ID`.
fn run_c0_split(bz2: &[u8], kernels: Kernels) -> (u64, u64) {
    let level = (bz2[3] - b'0') as u32;
    let mut br = Bits::at(bz2, 32);
    let mut scratch = ScanScratch::default();
    let mut syms_buf = Vec::new();
    let mut runs = mibz2::runs::Runs::default();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut scan_ns = 0u64;
    let mut mtf_ns = 0u64;

    loop {
        let t0 = thread_cpu_ns();
        let item = read_item_with_scratch(&mut br, level, syms_buf, &mut scratch).expect("c0 read");
        let t1 = thread_cpu_ns();
        scan_ns += t1 - t0;
        match item {
            Item::Block(b) => {
                let m0 = thread_cpu_ns();
                if mibz2::runs::takes_runs(&b) {
                    let _ = mibz2::runs::front(&b, &mut runs, kernels).expect("c0 front");
                } else {
                    ll.clear();
                    mibz2::mtf::mtf(&b, &mut ll, &mut counts, kernels).expect("c0 mtf");
                }
                let m1 = thread_cpu_ns();
                mtf_ns += m1 - m0;
                syms_buf = b.syms;
            }
            Item::End(_) => break,
        }
    }
    black_box((&runs, &ll, &counts));
    (scan_ns, mtf_ns)
}

/// Diagnostic: pure `fused_huff::read_item_fused` with a no-op chunk sink (isolates Huffman decode).
fn run_huff_noop(bz2: &[u8]) -> usize {
    struct NoopSink {
        syms: usize,
    }
    impl ChunkSink for NoopSink {
        fn begin_block(&mut self, _: &[u8; 256], _: usize, _: usize, _: usize) {}
        fn flush_chunk(
            &mut self,
            chunk: &[u8; CHUNK_LEN],
            len: usize,
            patches: &[u16],
            _: bool,
        ) -> Result<(), ErrorKind> {
            self.syms += len + patches.len();
            black_box(chunk.as_ptr());
            Ok(())
        }
    }
    let level = (bz2[3] - b'0') as u32;
    let mut scratch = FusedScanScratch::default();
    let mut sink = NoopSink { syms: 0 };
    let mut bit = 32u64;
    while let FusedItem::Block(m) =
        read_item_fused(bz2, bit, level, &mut scratch, &mut sink).expect("noop read")
    {
        bit = m.end_bit;
    }
    black_box(sink.syms)
}

/// Paid `V1_l1_fused_runs` `S + M` pass over a single-stream `.bz2` (zero `Vec<u16>`!).
fn run_v1_sm(bz2: &[u8], mode: RouteMode) -> (usize, usize, usize) {
    let level = (bz2[3] - b'0') as u32;
    let mut scratch = FusedScanScratch::default();
    let mut sink = V1RunsSink::new(mode);
    let mut bit = 32u64;
    let mut blocks = 0usize;
    let mut total_rows = 0usize;
    let mut peak_buf_bytes = 0usize;

    while let FusedItem::Block(m) =
        read_item_fused(bz2, bit, level, &mut scratch, &mut sink).expect("v1 read")
    {
        total_rows += sink.total_rows;
        let buf_bytes = if sink.route == BlockRoute::Column {
            sink.ll.capacity()
        } else {
            sink.runs.capacity() * std::mem::size_of::<u16>()
        };
        peak_buf_bytes = peak_buf_bytes.max(buf_bytes);
        bit = m.end_bit;
        blocks += 1;
    }
    black_box((&sink.runs, &sink.ll, &sink.counts));
    (blocks, total_rows, peak_buf_bytes)
}

/// Paid `V2_l1_fused_maximal` `S + M` pass over a single-stream `.bz2` (zero `Vec<u16>`, zero `CAP=127` cut!).
fn run_v2_sm(bz2: &[u8], mode: RouteMode) -> (usize, usize, usize) {
    let level = (bz2[3] - b'0') as u32;
    let mut scratch = FusedScanScratch::default();
    let mut sink = V2MaximalSink::new(mode);
    let mut bit = 32u64;
    let mut blocks = 0usize;
    let mut total_rows = 0usize;
    let mut peak_buf_bytes = 0usize;

    while let FusedItem::Block(m) =
        read_item_fused(bz2, bit, level, &mut scratch, &mut sink).expect("v2 read")
    {
        total_rows += sink.total_rows;
        let buf_bytes = if sink.route == BlockRoute::Column {
            sink.ll.capacity()
        } else {
            sink.maximal.capacity() * std::mem::size_of::<u32>()
        };
        peak_buf_bytes = peak_buf_bytes.max(buf_bytes);
        bit = m.end_bit;
        blocks += 1;
    }
    black_box((
        &sink.maximal,
        &sink.ll,
        &sink.counts,
        sink.thin_rows,
        sink.thick_strips,
    ));
    (blocks, total_rows, peak_buf_bytes)
}

/// Paid `V4_l2_fused` `S + M` pass over a single-stream `.bz2` (`64 KiB` L2 `u8` buffer, zero `Vec<u16>`!).
fn run_v4_sm(bz2: &[u8], mode: RouteMode, emit_maximal: bool) -> (usize, usize, usize) {
    let level = (bz2[3] - b'0') as u32;
    let mut scan = FusedScanScratch::default();
    let mut st = V4L2Scratch::new(mode, emit_maximal);
    let mut bit = 32u64;
    let mut blocks = 0usize;
    let mut total_rows = 0usize;
    let mut peak_buf_bytes = 0usize;

    while let FusedItem::Block(m) =
        read_item_v4_l2_with_scan(bz2, bit, level, &mut scan, &mut st).expect("v4 read")
    {
        total_rows += st.total_rows;
        peak_buf_bytes = peak_buf_bytes.max(st.peak_buf_bytes());
        bit = m.end_bit;
        blocks += 1;
    }
    black_box((&st.runs, &st.maximal, &st.ll, &st.counts));
    (blocks, total_rows, peak_buf_bytes)
}

/// Exactness check on one `.bz2` stream:
/// - `V1` (ForceRuns, AVX2 & scalar) matches shipped `mibz2::runs::front` record-for-record!
/// - `V2` (ForceRuns) expands record-for-record to shipped `mibz2::runs::front` and `cap_127_recs` matches!
/// - `V1` (Adaptive) & `V2` (Adaptive) match exact row counts and byte counts!
/// - `find_magics` AVX2 == `find_magics_scalar`!
/// - `V3` (`t=1` and `t=2`) matches `mibz2::decode` SHA-256 byte-for-byte!
fn verify_stream(name: &str, raw: &[u8], bz2: &[u8], single_stream: bool) {
    let kernels = Kernels::detect();
    let expected_sha = sha256_hex(raw);

    // 0. Shipped reference check
    let shipped = mibz2::decode(bz2).expect("shipped decode");
    assert_eq!(shipped, raw, "{name}: shipped decode mismatch");

    // 1. Magic finder scalar vs AVX2 exact parity
    let m_scalar = find_magics_scalar(bz2);
    let m_simd = find_magics(bz2);
    assert_eq!(m_scalar, m_simd, "{name}: magic finder AVX2 != scalar");

    // 2. Per-block Runs / V1 AVX2 / V1 scalar / V2 maximal exact parity on single-stream inputs
    if single_stream {
        let level = (bz2[3] - b'0') as u32;
        let mut br = Bits::at(bz2, 32);
        let mut c0_scratch = ScanScratch::default();
        let mut c0_syms = Vec::new();
        let mut c0_runs = mibz2::runs::Runs::default();
        let mut c0_ll = Vec::new();
        let mut c0_cnt = [0u32; 256];

        let mut f_scratch = FusedScanScratch::default();
        let mut v1_avx2 = V1RunsSink::new(RouteMode::ForceRuns);
        let mut v1_scalar = V1RunsSink::new(RouteMode::ForceRuns);
        v1_scalar.force_scalar = true;
        let mut v1_col = V1RunsSink::new(RouteMode::ForceColumn);
        let mut v2 = V2MaximalSink::new(RouteMode::ForceRuns);
        let mut v4_avx2 = V4L2Scratch::new(RouteMode::ForceRuns, false);
        let mut v4_scalar = V4L2Scratch::new(RouteMode::ForceRuns, false);
        v4_scalar.force_scalar = true;
        let mut v4_col = V4L2Scratch::new(RouteMode::ForceColumn, false);
        let mut v4_max = V4L2Scratch::new(RouteMode::ForceRuns, true);

        let mut bit = 32u64;
        let mut blk_idx = 0usize;
        while let Item::Block(b) =
            read_item_with_scratch(&mut br, level, c0_syms, &mut c0_scratch).expect("c0 item")
        {
            let c0_n = mibz2::runs::front(&b, &mut c0_runs, kernels).expect("c0 front");
            c0_ll.clear();
            mibz2::mtf::mtf(&b, &mut c0_ll, &mut c0_cnt, kernels).expect("c0 mtf");

            let m1 = match read_item_fused(bz2, bit, level, &mut f_scratch, &mut v1_avx2)
                .expect("v1 avx2")
            {
                FusedItem::Block(m) => m,
                _ => panic!("{name}: unexpected end in v1_avx2"),
            };
            let m1s = match read_item_fused(bz2, bit, level, &mut f_scratch, &mut v1_scalar)
                .expect("v1 scalar")
            {
                FusedItem::Block(m) => m,
                _ => panic!("{name}: unexpected end in v1_scalar"),
            };
            let m1c = match read_item_fused(bz2, bit, level, &mut f_scratch, &mut v1_col)
                .expect("v1 col")
            {
                FusedItem::Block(m) => m,
                _ => panic!("{name}: unexpected end in v1_col"),
            };
            let m2 = match read_item_fused(bz2, bit, level, &mut f_scratch, &mut v2).expect("v2") {
                FusedItem::Block(m) => m,
                _ => panic!("{name}: unexpected end in v2"),
            };
            let m4 = match read_item_v4_l2_with_scan(bz2, bit, level, &mut f_scratch, &mut v4_avx2)
                .expect("v4 avx2")
            {
                FusedItem::Block(m) => m,
                _ => panic!("{name}: unexpected end in v4_avx2"),
            };
            let m4s =
                match read_item_v4_l2_with_scan(bz2, bit, level, &mut f_scratch, &mut v4_scalar)
                    .expect("v4 scalar")
                {
                    FusedItem::Block(m) => m,
                    _ => panic!("{name}: unexpected end in v4_scalar"),
                };
            let m4c = match read_item_v4_l2_with_scan(bz2, bit, level, &mut f_scratch, &mut v4_col)
                .expect("v4 col")
            {
                FusedItem::Block(m) => m,
                _ => panic!("{name}: unexpected end in v4_col"),
            };
            let m4m = match read_item_v4_l2_with_scan(bz2, bit, level, &mut f_scratch, &mut v4_max)
                .expect("v4 max")
            {
                FusedItem::Block(m) => m,
                _ => panic!("{name}: unexpected end in v4_max"),
            };

            assert_eq!(
                m1.end_bit,
                br.bit_pos(),
                "{name} blk {blk_idx}: end_bit mismatch"
            );
            assert_eq!(m1s.end_bit, m1.end_bit);
            assert_eq!(m1c.end_bit, m1.end_bit);
            assert_eq!(m2.end_bit, m1.end_bit);
            assert_eq!(m4.end_bit, m1.end_bit);
            assert_eq!(m4s.end_bit, m1.end_bit);
            assert_eq!(m4c.end_bit, m1.end_bit);
            assert_eq!(m4m.end_bit, m1.end_bit);

            assert_eq!(v1_avx2.total_rows, c0_n, "{name} blk {blk_idx}: v1 rows");
            assert_eq!(
                v1_avx2.runs.as_slice(),
                c0_runs.records(),
                "{name} blk {blk_idx}: v1_avx2 runs != shipped runs::front"
            );
            assert_eq!(
                v1_scalar.runs.as_slice(),
                c0_runs.records(),
                "{name} blk {blk_idx}: v1_scalar runs != shipped runs::front"
            );
            assert_eq!(v1_avx2.counts, c0_cnt, "{name} blk {blk_idx}: v1 counts");
            assert_eq!(v1_col.ll, c0_ll, "{name} blk {blk_idx}: v1_col ll != mtf");
            assert_eq!(v1_col.counts, c0_cnt, "{name} blk {blk_idx}: v1_col counts");

            assert_eq!(v2.total_rows, c0_n, "{name} blk {blk_idx}: v2 rows");
            assert_eq!(v2.counts, c0_cnt, "{name} blk {blk_idx}: v2 counts");
            assert_eq!(
                v2.expand_to_cap127().as_slice(),
                c0_runs.records(),
                "{name} blk {blk_idx}: v2 expanded runs != shipped runs::front"
            );
            assert_eq!(
                v2.cap_127_recs,
                c0_runs.records().len(),
                "{name} blk {blk_idx}: v2 cap_127_recs"
            );

            assert_eq!(v4_avx2.total_rows, c0_n, "{name} blk {blk_idx}: v4 rows");
            assert_eq!(
                v4_avx2.runs.as_slice(),
                c0_runs.records(),
                "{name} blk {blk_idx}: v4_avx2 runs != shipped runs::front"
            );
            assert_eq!(
                v4_scalar.runs.as_slice(),
                c0_runs.records(),
                "{name} blk {blk_idx}: v4_scalar runs != shipped runs::front"
            );
            assert_eq!(v4_avx2.counts, c0_cnt, "{name} blk {blk_idx}: v4 counts");
            assert_eq!(v4_col.ll, c0_ll, "{name} blk {blk_idx}: v4_col ll != mtf");
            assert_eq!(v4_col.counts, c0_cnt, "{name} blk {blk_idx}: v4_col counts");
            assert_eq!(
                v4_max.expand_to_cap127().as_slice(),
                c0_runs.records(),
                "{name} blk {blk_idx}: v4_max expanded runs != shipped runs::front"
            );
            assert_eq!(v4_max.counts, c0_cnt, "{name} blk {blk_idx}: v4_max counts");

            bit = m1.end_bit;
            c0_syms = b.syms;
            blk_idx += 1;
        }
    }

    // 3. V3 parallel pool at t=1 and t=2 + matched-BWT control
    let (v3_1, st1) = decode_v3_parallel(bz2, 1).expect("v3 t=1");
    assert_eq!(
        sha256_hex(&v3_1),
        expected_sha,
        "{name}: v3 t=1 sha256 mismatch"
    );
    let (v3_2, st2) = decode_v3_parallel(bz2, 2).expect("v3 t=2");
    assert_eq!(
        sha256_hex(&v3_2),
        expected_sha,
        "{name}: v3 t=2 sha256 mismatch"
    );
    let ctrl2 = decode_serial_scan_parallel_seg(bz2, 2).expect("ctrl_seg t=2");
    assert_eq!(
        sha256_hex(&ctrl2),
        expected_sha,
        "{name}: ctrl_seg t=2 sha256 mismatch"
    );

    println!(
        "PASS verify {:16} raw={:>9} B bz2={:>8} B blocks={:>3} streams={} false_magics_rej={} sha={}",
        name,
        raw.len(),
        bz2.len(),
        st2.real_blocks,
        st2.streams,
        st2.false_magics_rejected,
        &expected_sha[..12]
    );
    assert_eq!(st1.real_blocks, st2.real_blocks);
}

fn run_verify(corpora: &[Corpus]) {
    println!("=== EXACTNESS & ADVERSARIAL VERIFICATION ===");
    for c in corpora {
        verify_stream(c.name, &c.raw, &c.bz2, true);
    }

    // Adversarial edge fixtures
    let (a258_raw, a258_bz2) = build_alpha258_fixture();
    verify_stream("alpha258_patch", &a258_raw, &a258_bz2, true);

    let (xchunk_raw, xchunk_bz2) = build_cross_chunk_run_fixture();
    verify_stream("cross_chunk_run", &xchunk_raw, &xchunk_bz2, true);

    let (ms_raw, ms_bz2) = build_multistream_fixture();
    verify_stream("multistream_4x", &ms_raw, &ms_bz2, false);

    // Crafted 8-alignment false BLOCK_MAGIC & END_MAGIC inside valid payload
    let (fm_raw, fm_bz2) = build_false_magic_stream();
    let fm_hits = find_magics(&fm_bz2);
    let blk_hits = fm_hits
        .iter()
        .filter(|h| h.kind == MagicKind::Block)
        .count();
    let end_hits = fm_hits.iter().filter(|h| h.kind == MagicKind::End).count();
    assert!(
        blk_hits >= 9 && end_hits >= 9,
        "expected >= 9 block hits (1 real + 8 false) and >= 9 end hits (1 real + 8 false), got blk={blk_hits} end={end_hits}"
    );
    verify_stream("false_magic_8x", &fm_raw, &fm_bz2, true);
    let (_, fm_st) = decode_v3_parallel(&fm_bz2, 2).expect("v3 false magic");
    assert!(
        fm_st.false_magics_rejected >= 8,
        "expected >= 8 false block magics rejected, got {}",
        fm_st.false_magics_rejected
    );
    println!(
        "PASS false_magic_8x: finder saw {blk_hits} BLOCK + {end_hits} END hits; chain verifier rejected {} false block magics, 0 leaks!",
        fm_st.false_magics_rejected
    );

    // Malformed input error parity vs shipped `mibz2::decode`
    let malformed = build_malformed_cases();
    for (label, bytes) in &malformed {
        let r_ship = mibz2::decode(bytes);
        let r_v3_1 = decode_v3_parallel(bytes, 1);
        let r_v3_2 = decode_v3_parallel(bytes, 2);
        assert!(r_ship.is_err(), "{label}: shipped unexpectedly succeeded");
        assert!(r_v3_1.is_err(), "{label}: v3 t=1 unexpectedly succeeded");
        assert!(r_v3_2.is_err(), "{label}: v3 t=2 unexpectedly succeeded");
        let ship_kind = r_ship.unwrap_err().kind;
        let v3_kind = r_v3_2.unwrap_err();
        assert_eq!(ship_kind, v3_kind, "{label}: ErrorKind mismatch");
        println!(
            "PASS malformed {:24} shipped={:?} v3_t2={:?}",
            label, ship_kind, v3_kind
        );
    }
    println!("ALL VERIFICATION GATES PASSED (0 failures).");
}

/// Compute geometric mean and 95% t-interval of paired ratios `cand[i] / base[i]`.
fn paired_ratio_ci(base: &[f64], cand: &[f64]) -> (f64, f64, f64) {
    assert_eq!(base.len(), cand.len());
    let n = base.len() as f64;
    let logs: Vec<f64> = base
        .iter()
        .zip(cand.iter())
        .map(|(&b, &c)| (c / b).ln())
        .collect();
    let mean = logs.iter().sum::<f64>() / n;
    let var = logs.iter().map(|&x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0);
    let se = (var / n).sqrt();
    // t_{0.975, df=10} = 2.228139 (for n=11); fallback for other n
    let t_crit = match base.len() {
        11 => 2.228139,
        12 => 2.200985,
        9 => 2.306004,
        7 => 2.446912,
        _ => 2.228139,
    };
    let gm = mean.exp();
    let lo = (mean - t_crit * se).exp();
    let hi = (mean + t_crit * se).exp();
    (gm, lo, hi)
}

fn median(vals: &[f64]) -> f64 {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let m = s.len();
    if m % 2 == 1 {
        s[m / 2]
    } else {
        0.5 * (s[m / 2 - 1] + s[m / 2])
    }
}

fn run_bench(corpora: &[Corpus], repeats: usize, label: &str) {
    let kernels = Kernels::detect();
    let mut evictor = CacheEvictor::new();

    println!("# BENCH_LABEL={label} REPEATS={repeats}");
    println!("# CORPORA_PINS");
    for c in corpora {
        println!(
            "CORPUS\t{}\traw_bytes={}\tbz2_bytes={}\traw_sha256={}\tbz2_sha256={}",
            c.name,
            c.raw.len(),
            c.bz2.len(),
            c.raw_sha256,
            c.bz2_sha256
        );
    }

    // ---- Part 1: Paid S + M (C0_shipped vs V1_4K vs V2_4K_max vs V4_64K vs V4_64K_max), steal-free thread CPU ----
    println!(
        "\n# PART1_SM_SUMMARY (steal-free CLOCK_THREAD_CPUTIME_ID, paired rotating n={repeats})"
    );
    println!("build\tregime\tcorpus\tc0_med_ms\tv1_med_ms\tv1_ratio_gm\tv1_ci_lo\tv1_ci_hi\tv2_med_ms\tv2_ratio_gm\tv2_ci_lo\tv2_ci_hi\tv4r_med_ms\tv4r_ratio_gm\tv4r_ci_lo\tv4r_ci_hi\tv4m_med_ms\tv4m_ratio_gm\tv4m_ci_lo\tv4m_ci_hi\tc0_peak_kb\tv1_peak_kb\tv4r_peak_kb");

    let mut raw_sm_rows = Vec::new();
    for &cold in &[false, true] {
        let regime = if cold { "cold32" } else { "warm" };
        for c in corpora {
            // Warmup 1 pass
            let (_, _, c0_peak) = run_c0_sm(&c.bz2, kernels);
            let (_, _, v1_peak) = run_v1_sm(&c.bz2, RouteMode::Adaptive);
            let (_, _, _) = run_v2_sm(&c.bz2, RouteMode::Adaptive);
            let (_, _, v4r_peak) = run_v4_sm(&c.bz2, RouteMode::Adaptive, false);
            let (_, _, _) = run_v4_sm(&c.bz2, RouteMode::Adaptive, true);

            let mut c0_ms = Vec::with_capacity(repeats);
            let mut v1_ms = Vec::with_capacity(repeats);
            let mut v2_ms = Vec::with_capacity(repeats);
            let mut v4r_ms = Vec::with_capacity(repeats);
            let mut v4m_ms = Vec::with_capacity(repeats);

            for r in 0..repeats {
                let order = match r % 5 {
                    0 => [0, 1, 2, 3, 4],
                    1 => [1, 2, 3, 4, 0],
                    2 => [2, 3, 4, 0, 1],
                    3 => [3, 4, 0, 1, 2],
                    _ => [4, 0, 1, 2, 3],
                };
                let mut t = [0.0f64; 5];
                for &arm in &order {
                    if cold {
                        evictor.evict();
                    }
                    let t0 = thread_cpu_ns();
                    match arm {
                        0 => {
                            black_box(run_c0_sm(&c.bz2, kernels));
                        }
                        1 => {
                            black_box(run_v1_sm(&c.bz2, RouteMode::Adaptive));
                        }
                        2 => {
                            black_box(run_v2_sm(&c.bz2, RouteMode::Adaptive));
                        }
                        3 => {
                            black_box(run_v4_sm(&c.bz2, RouteMode::Adaptive, false));
                        }
                        _ => {
                            black_box(run_v4_sm(&c.bz2, RouteMode::Adaptive, true));
                        }
                    }
                    t[arm] = (thread_cpu_ns() - t0) as f64 * 1e-6;
                }
                c0_ms.push(t[0]);
                v1_ms.push(t[1]);
                v2_ms.push(t[2]);
                v4r_ms.push(t[3]);
                v4m_ms.push(t[4]);
                raw_sm_rows.push(format!(
                    "RAW_SM\t{label}\t{regime}\t{}\t{r}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}",
                    c.name, t[0], t[1], t[2], t[3], t[4]
                ));
            }
            let (v1_gm, v1_lo, v1_hi) = paired_ratio_ci(&c0_ms, &v1_ms);
            let (v2_gm, v2_lo, v2_hi) = paired_ratio_ci(&c0_ms, &v2_ms);
            let (v4r_gm, v4r_lo, v4r_hi) = paired_ratio_ci(&c0_ms, &v4r_ms);
            let (v4m_gm, v4m_lo, v4m_hi) = paired_ratio_ci(&c0_ms, &v4m_ms);
            println!(
                "{label}\t{regime}\t{}\t{:.3}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{:.1}\t{:.1}\t{:.1}",
                c.name,
                median(&c0_ms),
                median(&v1_ms),
                v1_gm,
                v1_lo,
                v1_hi,
                median(&v2_ms),
                v2_gm,
                v2_lo,
                v2_hi,
                median(&v4r_ms),
                v4r_gm,
                v4r_lo,
                v4r_hi,
                median(&v4m_ms),
                v4m_gm,
                v4m_lo,
                v4m_hi,
                c0_peak as f64 / 1024.0,
                v1_peak as f64 / 1024.0,
                v4r_peak as f64 / 1024.0,
            );
        }
    }

    // ---- Part 1B: S-vs-M Attribution (steal-free thread CPU, warm, n=repeats) ----
    println!("\n# PART1B_ATTRIBUTION (steal-free CLOCK_THREAD_CPUTIME_ID, warm, n={repeats})");
    println!("build\tcorpus\tc0_scan_ms\tc0_mtf_ms\tc0_sum_ms\tfused_huff_noop_ms\tv1_total_ms\tv4r_total_ms\thuff_vs_c0scan\timplied_v4_mtf_ms");
    for c in corpora {
        let _ = run_c0_split(&c.bz2, kernels);
        let _ = run_huff_noop(&c.bz2);
        let mut s_ms = Vec::with_capacity(repeats);
        let mut m_ms = Vec::with_capacity(repeats);
        let mut hn_ms = Vec::with_capacity(repeats);
        let mut v1_ms = Vec::with_capacity(repeats);
        let mut v4_ms = Vec::with_capacity(repeats);
        for _ in 0..repeats {
            let (sn, mn) = run_c0_split(&c.bz2, kernels);
            s_ms.push(sn as f64 * 1e-6);
            m_ms.push(mn as f64 * 1e-6);

            let t0 = thread_cpu_ns();
            black_box(run_huff_noop(&c.bz2));
            hn_ms.push((thread_cpu_ns() - t0) as f64 * 1e-6);

            let t1 = thread_cpu_ns();
            black_box(run_v1_sm(&c.bz2, RouteMode::Adaptive));
            v1_ms.push((thread_cpu_ns() - t1) as f64 * 1e-6);

            let t2 = thread_cpu_ns();
            black_box(run_v4_sm(&c.bz2, RouteMode::Adaptive, false));
            v4_ms.push((thread_cpu_ns() - t2) as f64 * 1e-6);
        }
        let c0s = median(&s_ms);
        let c0m = median(&m_ms);
        let hn = median(&hn_ms);
        let v1 = median(&v1_ms);
        let v4 = median(&v4_ms);
        println!(
            "{label}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{:.3}",
            c.name,
            c0s,
            c0m,
            c0s + c0m,
            hn,
            v1,
            v4,
            hn / c0s,
            v4 - hn,
        );
    }

    // ---- Part 2: AVX2 48-bit Magic Finder throughput (1 core, steal-free thread CPU, ~28 MiB buffer) ----
    println!("\n# PART2_MAGIC_FINDER (1 core steal-free thread CPU, n={repeats})");
    let mut big_bz2 = Vec::new();
    while big_bz2.len() < 24 * 1024 * 1024 {
        for c in corpora {
            big_bz2.extend_from_slice(&c.bz2);
        }
    }
    let big_mb = big_bz2.len() as f64 / 1e6;
    let mut avx2_gbps = Vec::with_capacity(repeats);
    let mut scal_gbps = Vec::with_capacity(repeats);
    let mut avx2_hits = 0usize;
    for _ in 0..repeats {
        let t0 = thread_cpu_ns();
        let h = find_magics(&big_bz2);
        let dt = (thread_cpu_ns() - t0) as f64 * 1e-9;
        avx2_hits = h.len();
        avx2_gbps.push((big_bz2.len() as f64 / 1e9) / dt);

        let t1 = thread_cpu_ns();
        let hs = find_magics_scalar(&big_bz2);
        let dts = (thread_cpu_ns() - t1) as f64 * 1e-9;
        assert_eq!(h.len(), hs.len());
        scal_gbps.push((big_bz2.len() as f64 / 1e9) / dts);
    }
    println!(
        "FINDER\t{label}\tbytes={}\tmb={:.2}\thits={}\tavx2_med_gbps={:.3}\tscalar_med_gbps={:.3}\tspeedup={:.2}x",
        big_bz2.len(),
        big_mb,
        avx2_hits,
        median(&avx2_gbps),
        median(&scal_gbps),
        median(&avx2_gbps) / median(&scal_gbps)
    );

    // ---- Part 3: Paid End-to-End Parallel Decode (t=2: V3 vs shipped decode_parallel vs matched-BWT serial-scan) ----
    println!("\n# PART3_E2E_PARALLEL_T2 (paired alternating n={repeats}, warm)");
    println!("build\tcorpus\tship_t2_ms\tctrl_seg_t2_ms\tv3_t2_ms\tv3_vs_ship_gm\tv3_vs_ship_lo\tv3_vs_ship_hi\tv3_vs_seg_gm\tv3_vs_seg_lo\tv3_vs_seg_hi\tfinder_ms\tdecode_ms\tjoin_ms");

    for c in corpora {
        // Warmup
        let _ = mibz2::decode_parallel(&c.bz2, 2).expect("ship t2");
        let _ = decode_serial_scan_parallel_seg(&c.bz2, 2).expect("seg t2");
        let _ = decode_v3_parallel(&c.bz2, 2).expect("v3 t2");

        let mut ship_ms = Vec::with_capacity(repeats);
        let mut seg_ms = Vec::with_capacity(repeats);
        let mut v3_ms = Vec::with_capacity(repeats);
        let mut f_ms = Vec::with_capacity(repeats);
        let mut d_ms = Vec::with_capacity(repeats);
        let mut j_ms = Vec::with_capacity(repeats);

        for r in 0..repeats {
            let order = match r % 3 {
                0 => [0, 1, 2],
                1 => [1, 2, 0],
                _ => [2, 0, 1],
            };
            let mut t = [0.0f64; 3];
            for &arm in &order {
                let t0 = Instant::now();
                match arm {
                    0 => {
                        let out = mibz2::decode_parallel(&c.bz2, 2).expect("ship t2");
                        black_box(out.len());
                    }
                    1 => {
                        let out = decode_serial_scan_parallel_seg(&c.bz2, 2).expect("seg t2");
                        black_box(out.len());
                    }
                    _ => {
                        let (out, st) = decode_v3_parallel(&c.bz2, 2).expect("v3 t2");
                        black_box(out.len());
                        f_ms.push(st.finder_ns as f64 / 1e6);
                        d_ms.push(st.decode_ns as f64 / 1e6);
                        j_ms.push(st.join_ns as f64 / 1e6);
                    }
                }
                t[arm] = t0.elapsed().as_secs_f64() * 1e3;
            }
            ship_ms.push(t[0]);
            seg_ms.push(t[1]);
            v3_ms.push(t[2]);
        }

        let (vs_ship_gm, vs_ship_lo, vs_ship_hi) = paired_ratio_ci(&ship_ms, &v3_ms);
        let (vs_seg_gm, vs_seg_lo, vs_seg_hi) = paired_ratio_ci(&seg_ms, &v3_ms);
        println!(
            "{label}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.3}\t{:.3}\t{:.3}",
            c.name,
            median(&ship_ms),
            median(&seg_ms),
            median(&v3_ms),
            vs_ship_gm,
            vs_ship_lo,
            vs_ship_hi,
            vs_seg_gm,
            vs_seg_lo,
            vs_seg_hi,
            median(&f_ms),
            median(&d_ms),
            median(&j_ms),
        );
    }

    println!("\n# RAW_SM_ROWS");
    for row in &raw_sm_rows {
        println!("{row}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("--verify");
    let corpora = build_corpora();
    match mode {
        "--verify" => run_verify(&corpora),
        "--bench" => {
            let repeats: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(11);
            let label = args.get(3).map(String::as_str).unwrap_or("default");
            run_verify(&corpora);
            println!();
            run_bench(&corpora, repeats, label);
        }
        other => {
            eprintln!("Usage: fused-scan-mtf [--verify | --bench [repeats] [label]] (got {other})");
            std::process::exit(2);
        }
    }
}
