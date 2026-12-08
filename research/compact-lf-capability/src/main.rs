use std::env;
use std::fs;
use std::path::Path;

use compact_lf_capability::*;
use mibz2::bwt::{InverseBwt, Segmented, TVector};
use mibz2::mtf;
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}
extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
}
const CLOCK_THREAD_CPUTIME_ID: i32 = 3;

#[inline]
fn thread_cpu_ns() -> u64 {
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts);
    }
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
}

struct BlockInput {
    ll: Vec<u8>,
    counts: [u32; 256],
    orig_ptr: u32,
    takes_runs: bool,
    runs_obj: Option<Runs>,
    runs_records: Vec<u16>,
    expected: Vec<u8>,
}

fn load_blocks(path: &Path, limit: Option<usize>) -> Vec<BlockInput> {
    let data = fs::read(path).expect("read corpus");
    let k = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut blocks = Vec::new();
    let mut seg = Segmented::default();

    while let Event::Block { symbols: b, .. } = scanner.next(Vec::new()).expect("scan") {
        let mut ll = Vec::new();
        let mut counts = [0u32; 256];
        let n = mtf::mtf(&b, &mut ll, &mut counts, k).expect("mtf");

        // Ground-truth output via shipped mibz2::bwt::Segmented.
        let mut expected = Vec::new();
        seg.invert(&ll, &counts, b.orig_ptr, &mut expected);

        let takes = runs::takes_runs(&b);
        let (runs_obj, runs_records) = if takes {
            let mut r = Runs::default();
            let rn = runs::front(&b, &mut r, k).expect("runs::front");
            assert_eq!(rn, n);
            let recs = r.records().to_vec();
            (Some(r), recs)
        } else {
            (None, Vec::new())
        };

        blocks.push(BlockInput {
            ll,
            counts,
            orig_ptr: b.orig_ptr,
            takes_runs: takes,
            runs_obj,
            runs_records,
            expected,
        });
        if let Some(lim) = limit {
            if blocks.len() >= lim {
                break;
            }
        }
    }
    blocks
}

fn evict_l3(trash: &mut [u8]) {
    let mut acc = 0u8;
    for chunk in trash.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(1);
        acc ^= chunk[0];
    }
    std::hint::black_box(acc);
}

fn median(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.total_cmp(b));
    let n = vals.len();
    if n % 2 == 1 {
        vals[n / 2]
    } else {
        0.5 * (vals[n / 2 - 1] + vals[n / 2])
    }
}

/// Exact order-statistic 95% CI for median of n paired ratios (for n=11: indices [1, 9] -> 98.83%).
fn ratio_ci(ratios: &mut [f64]) -> (f64, f64, f64) {
    ratios.sort_by(|a, b| a.total_cmp(b));
    let n = ratios.len();
    let med = if n % 2 == 1 {
        ratios[n / 2]
    } else {
        0.5 * (ratios[n / 2 - 1] + ratios[n / 2])
    };
    let (lo, hi) = if n >= 11 {
        (ratios[1], ratios[n - 2]) // 98.8% exact binomial coverage for n=11
    } else {
        (ratios[0], ratios[n - 1])
    };
    (med, lo, hi)
}

fn cmd_verify(dir: &Path) {
    let corpora = [
        "text.bz2",
        "random.bz2",
        "records.bz2",
        "wikidata.bz2",
        "runs.bz2",
        "pattern.bz2",
        "onebyte.bz2",
    ];
    let k = Kernels::detect();
    let mut scratch = WalkScratch::default();
    let mut out = Vec::new();
    let mut total_blocks = 0usize;
    let mut total_runs_blocks = 0usize;

    println!(
        "{:<14} {:>5} {:>5} {:>8} {:>8} {:>8} {:>8} {:>7} {:>7}",
        "corpus", "blks", "runs", "u32_MiB", "p10_MiB", "p11_MiB", "u21_MiB", "lut10B", "lut11B"
    );
    for name in corpora {
        let path = dir.join(name);
        if !path.exists() {
            continue;
        }
        let blocks = load_blocks(&path, None);
        let mut sum_u32 = 0usize;
        let mut sum_p10 = 0usize;
        let mut sum_p11 = 0usize;
        let mut sum_u21 = 0usize;
        let mut max_lut10 = 0usize;
        let mut max_lut11 = 0usize;
        let mut runs_cnt = 0usize;

        let mut tt32 = Vec::new();
        let mut tv = TVector::default();
        let mut buf24 = Vec::new();
        let mut rbuf = Vec::new();
        let mut pbuf10 = Vec::new();
        let mut pbuf11 = Vec::new();
        let mut wbuf21 = Vec::new();

        for (bi, blk) in blocks.iter().enumerate() {
            let n = blk.ll.len();
            sum_u32 += 4 * n;

            // 1. U32 control (col)
            build_u32_col(&blk.ll, &blk.counts, &mut tt32);
            walk_u32_32lane(&mut tt32, n, blk.orig_ptr, &mut scratch, &mut out);
            assert_eq!(out, blk.expected, "{name} blk {bi}: U32 col mismatch");

            // 2. U24 coarse branch (#1864 reference)
            let ft = CoarseFTable::build(&blk.counts, n);
            build_u24_unpadded_col(&blk.ll, &blk.counts, &mut buf24);
            walk_u24_coarse_branch(&mut buf24, n, blk.orig_ptr, &ft, &mut scratch, &mut out);
            assert_eq!(out, blk.expected, "{name} blk {bi}: U24 coarse mismatch");

            // 3. U24 rowpad S=512
            let rlay = RowPadLayout::<9>::build(&blk.counts);
            build_u24_rowpad_col(&blk.ll, &blk.counts, &rlay, &mut rbuf);
            walk_u24_rowpad_nr(
                &mut rbuf,
                n,
                blk.orig_ptr,
                &blk.counts,
                &rlay,
                &mut scratch,
                &mut out,
            );
            assert_eq!(out, blk.expected, "{name} blk {bi}: U24 rowpad512 mismatch");

            // 4. U24 page1024 (col + _cur + _nr)
            let lay10 = BytePageLayout::<10>::build(&blk.counts);
            sum_p10 += lay10.total_bytes;
            max_lut10 = max_lut10.max(lay10.f_lut.len());
            build_u24_page_col_reuse(&blk.ll, &blk.counts, &lay10, &mut pbuf10);
            walk_u24_page_cur(
                &mut pbuf10,
                n,
                blk.orig_ptr,
                &blk.counts,
                &lay10,
                &mut scratch,
                &mut out,
            );
            assert_eq!(
                out, blk.expected,
                "{name} blk {bi}: U24 page1024_cur col mismatch"
            );
            walk_u24_page_nr(
                &mut pbuf10,
                n,
                blk.orig_ptr,
                &blk.counts,
                &lay10,
                &mut scratch,
                &mut out,
            );
            assert_eq!(
                out, blk.expected,
                "{name} blk {bi}: U24 page1024_nr col mismatch"
            );
            walk_u24_page_defer(
                &mut pbuf10,
                n,
                blk.orig_ptr,
                &blk.counts,
                &lay10,
                &mut scratch,
                &mut out,
            );
            assert_eq!(
                out, blk.expected,
                "{name} blk {bi}: U24 page1024_defer col mismatch"
            );

            // 5. U24 page2048 (col + _cur)
            let lay11 = BytePageLayout::<11>::build(&blk.counts);
            sum_p11 += lay11.total_bytes;
            max_lut11 = max_lut11.max(lay11.f_lut.len());
            build_u24_page_col_reuse(&blk.ll, &blk.counts, &lay11, &mut pbuf11);
            walk_u24_page_cur(
                &mut pbuf11,
                n,
                blk.orig_ptr,
                &blk.counts,
                &lay11,
                &mut scratch,
                &mut out,
            );
            assert_eq!(
                out, blk.expected,
                "{name} blk {bi}: U24 page2048_cur col mismatch"
            );

            // 6. U21 pad384 (col + _cur)
            let lay21 = U21PageLayout::build(&blk.counts);
            sum_u21 += lay21.total_words * 8;
            build_u21_page_col(&blk.ll, &blk.counts, &lay21, &mut wbuf21);
            walk_u21_page_cur(
                &mut wbuf21,
                n,
                blk.orig_ptr,
                &blk.counts,
                &lay21,
                &mut scratch,
                &mut out,
            );
            assert_eq!(
                out, blk.expected,
                "{name} blk {bi}: U21 pad384 col mismatch"
            );

            // 7. Runs builders when takes_runs holds
            if blk.takes_runs {
                runs_cnt += 1;
                let r_obj = blk.runs_obj.as_ref().unwrap();
                assert!(runs::fill(r_obj, n, &mut tv, k));

                build_u24_page_runs_scalar(&blk.runs_records, &blk.counts, &lay10, &mut pbuf10);
                walk_u24_page_cur(
                    &mut pbuf10,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay10,
                    &mut scratch,
                    &mut out,
                );
                assert_eq!(
                    out, blk.expected,
                    "{name} blk {bi}: U24 page1024 runs scalar mismatch"
                );

                #[cfg(target_arch = "x86_64")]
                if is_x86_feature_detected!("avx2") {
                    unsafe {
                        build_u24_page_runs_avx2(
                            &blk.runs_records,
                            &blk.counts,
                            &lay10,
                            &mut pbuf10,
                        );
                    }
                    walk_u24_page_cur(
                        &mut pbuf10,
                        n,
                        blk.orig_ptr,
                        &blk.counts,
                        &lay10,
                        &mut scratch,
                        &mut out,
                    );
                    assert_eq!(
                        out, blk.expected,
                        "{name} blk {bi}: U24 page1024 runs avx2 mismatch"
                    );

                    unsafe {
                        build_u24_page_runs_v4(&blk.runs_records, &blk.counts, &lay10, &mut pbuf10);
                    }
                    walk_u24_page_cur(
                        &mut pbuf10,
                        n,
                        blk.orig_ptr,
                        &blk.counts,
                        &lay10,
                        &mut scratch,
                        &mut out,
                    );
                    assert_eq!(
                        out, blk.expected,
                        "{name} blk {bi}: U24 page1024 runs v4 mismatch"
                    );

                    unsafe {
                        build_u24_page_runs_v8(&blk.runs_records, &blk.counts, &lay10, &mut pbuf10);
                    }
                    walk_u24_page_cur(
                        &mut pbuf10,
                        n,
                        blk.orig_ptr,
                        &blk.counts,
                        &lay10,
                        &mut scratch,
                        &mut out,
                    );
                    assert_eq!(
                        out, blk.expected,
                        "{name} blk {bi}: U24 page1024 runs v8 mismatch"
                    );

                    unsafe {
                        build_u24_page_runs_v8_1store(
                            &blk.runs_records,
                            &blk.counts,
                            &lay10,
                            &mut pbuf10,
                        );
                    }
                    walk_u24_page_cur(
                        &mut pbuf10,
                        n,
                        blk.orig_ptr,
                        &blk.counts,
                        &lay10,
                        &mut scratch,
                        &mut out,
                    );
                    assert_eq!(
                        out, blk.expected,
                        "{name} blk {bi}: U24 page1024 runs v8_1store mismatch"
                    );

                    unsafe {
                        build_u24_page_runs_avx2(
                            &blk.runs_records,
                            &blk.counts,
                            &lay11,
                            &mut pbuf11,
                        );
                    }
                    walk_u24_page_cur(
                        &mut pbuf11,
                        n,
                        blk.orig_ptr,
                        &blk.counts,
                        &lay11,
                        &mut scratch,
                        &mut out,
                    );
                    assert_eq!(
                        out, blk.expected,
                        "{name} blk {bi}: U24 page2048 runs avx2 mismatch"
                    );
                }

                build_u21_page_runs(&blk.runs_records, &blk.counts, &lay21, &mut wbuf21);
                walk_u21_page_cur(
                    &mut wbuf21,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay21,
                    &mut scratch,
                    &mut out,
                );
                assert_eq!(
                    out, blk.expected,
                    "{name} blk {bi}: U21 pad384 runs mismatch"
                );
            }
        }
        let nb = blocks.len().max(1) as f64;
        println!(
            "{:<14} {:>5} {:>5} {:>8.3} {:>8.3} {:>8.3} {:>8.3} {:>7} {:>7}",
            name,
            blocks.len(),
            runs_cnt,
            sum_u32 as f64 / nb / (1024.0 * 1024.0),
            sum_p10 as f64 / nb / (1024.0 * 1024.0),
            sum_p11 as f64 / nb / (1024.0 * 1024.0),
            sum_u21 as f64 / nb / (1024.0 * 1024.0),
            max_lut10,
            max_lut11
        );
        total_blocks += blocks.len();
        total_runs_blocks += runs_cnt;
    }
    println!(
        "VERIFY PASS: {total_blocks}/{total_blocks} blocks ({total_runs_blocks} runs-route) 100% bit-exact across all 7 variants."
    );
}

#[derive(Clone, Copy)]
enum Arm {
    U32Col,
    U32RunsAvx2,
    U24CoarseBranch,
    U24RowPad512Nr,
    U24Page1024Cur,
    U24Page1024Nr,
    U24Page1024Defer,
    U24Page2048Cur,
    U24Page1024RunsScalar,
    U24Page1024RunsAvx2,
    U24Page1024RunsV4,
    U24Page1024RunsV8,
    U24Page1024RunsV8OneStore,
    U24Page1024RunsV4Defer,
    U24Page2048RunsV4,
    U21Pad384Cur,
    U21Pad384Runs,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::U32Col => "u32_col",
            Arm::U32RunsAvx2 => "u32_runs_avx2",
            Arm::U24CoarseBranch => "u24_coarse_br",
            Arm::U24RowPad512Nr => "u24_rpad512_nr",
            Arm::U24Page1024Cur => "u24_p1024_cur",
            Arm::U24Page1024Nr => "u24_p1024_nr",
            Arm::U24Page1024Defer => "u24_p1024_defer",
            Arm::U24Page2048Cur => "u24_p2048_cur",
            Arm::U24Page1024RunsScalar => "u24_p1024_rscal",
            Arm::U24Page1024RunsAvx2 => "u24_p1024_ravx2",
            Arm::U24Page1024RunsV4 => "u24_p1024_rv4",
            Arm::U24Page1024RunsV8 => "u24_p1024_rv8",
            Arm::U24Page1024RunsV8OneStore => "u24_p1024_rv8s",
            Arm::U24Page1024RunsV4Defer => "u24_p1024_rv4df",
            Arm::U24Page2048RunsV4 => "u24_p2048_rv4",
            Arm::U21Pad384Cur => "u21_p384_cur",
            Arm::U21Pad384Runs => "u21_p384_runs",
        }
    }
}

struct ArmState {
    tt32: Vec<u32>,
    tv: TVector,
    buf24: Vec<u8>,
    rbuf: Vec<u8>,
    pbuf10: Vec<u8>,
    pbuf11: Vec<u8>,
    wbuf21: Vec<u64>,
    scratch: WalkScratch,
    out: Vec<u8>,
}

impl Default for ArmState {
    fn default() -> Self {
        Self {
            tt32: Vec::with_capacity(MAX_BZIP2_BLOCK),
            tv: TVector::default(),
            buf24: Vec::with_capacity(3 * MAX_BZIP2_BLOCK + 32),
            rbuf: Vec::with_capacity(3 * 1_040_000),
            pbuf10: vec![0u8; 3_000_000],
            pbuf11: vec![0u8; 3_300_000],
            wbuf21: vec![0u64; 340_000],
            scratch: WalkScratch::default(),
            out: Vec::with_capacity(MAX_BZIP2_BLOCK),
        }
    }
}

/// Returns `(build_ns, walk_ns)` summed over all blocks in `blocks`.
fn run_arm(arm: Arm, blocks: &[BlockInput], st: &mut ArmState, k: Kernels) -> (u64, u64) {
    let mut b_ns = 0u64;
    let mut w_ns = 0u64;
    let mut checksum = 0u64;
    for blk in blocks {
        let n = blk.ll.len();
        let t0 = thread_cpu_ns();
        match arm {
            Arm::U32Col => {
                build_u32_col(&blk.ll, &blk.counts, &mut st.tt32);
                let t1 = thread_cpu_ns();
                walk_u32_32lane(&mut st.tt32, n, blk.orig_ptr, &mut st.scratch, &mut st.out);
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U32RunsAvx2 => {
                let r_obj = blk.runs_obj.as_ref().unwrap();
                let ok = runs::fill(r_obj, n, &mut st.tv, k);
                debug_assert!(ok);
                let t1 = thread_cpu_ns();
                let mut seg_s = mibz2::bwt::SegScratch::default();
                mibz2::bwt::walk_back_room(&mut st.tv, blk.orig_ptr, &mut st.out, &mut seg_s);
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U24CoarseBranch => {
                let ft = CoarseFTable::build(&blk.counts, n);
                build_u24_unpadded_col(&blk.ll, &blk.counts, &mut st.buf24);
                let t1 = thread_cpu_ns();
                walk_u24_coarse_branch(
                    &mut st.buf24,
                    n,
                    blk.orig_ptr,
                    &ft,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U24RowPad512Nr => {
                let lay = RowPadLayout::<9>::build(&blk.counts);
                build_u24_rowpad_col(&blk.ll, &blk.counts, &lay, &mut st.rbuf);
                let t1 = thread_cpu_ns();
                walk_u24_rowpad_nr(
                    &mut st.rbuf,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U24Page1024Cur => {
                let lay = BytePageLayout::<10>::build(&blk.counts);
                build_u24_page_col_reuse(&blk.ll, &blk.counts, &lay, &mut st.pbuf10);
                let t1 = thread_cpu_ns();
                walk_u24_page_cur(
                    &mut st.pbuf10,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U24Page1024Nr => {
                let lay = BytePageLayout::<10>::build(&blk.counts);
                build_u24_page_col_reuse(&blk.ll, &blk.counts, &lay, &mut st.pbuf10);
                let t1 = thread_cpu_ns();
                walk_u24_page_nr(
                    &mut st.pbuf10,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U24Page1024Defer => {
                let lay = BytePageLayout::<10>::build(&blk.counts);
                build_u24_page_col_reuse(&blk.ll, &blk.counts, &lay, &mut st.pbuf10);
                let t1 = thread_cpu_ns();
                walk_u24_page_defer(
                    &mut st.pbuf10,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U24Page2048Cur => {
                let lay = BytePageLayout::<11>::build(&blk.counts);
                build_u24_page_col_reuse(&blk.ll, &blk.counts, &lay, &mut st.pbuf11);
                let t1 = thread_cpu_ns();
                walk_u24_page_cur(
                    &mut st.pbuf11,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U24Page1024RunsScalar => {
                let lay = BytePageLayout::<10>::build(&blk.counts);
                build_u24_page_runs_scalar(&blk.runs_records, &blk.counts, &lay, &mut st.pbuf10);
                let t1 = thread_cpu_ns();
                walk_u24_page_cur(
                    &mut st.pbuf10,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U24Page1024RunsAvx2 => {
                let lay = BytePageLayout::<10>::build(&blk.counts);
                unsafe {
                    build_u24_page_runs_avx2(&blk.runs_records, &blk.counts, &lay, &mut st.pbuf10);
                }
                let t1 = thread_cpu_ns();
                walk_u24_page_cur(
                    &mut st.pbuf10,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U24Page1024RunsV4 => {
                let lay = BytePageLayout::<10>::build(&blk.counts);
                unsafe {
                    build_u24_page_runs_v4(&blk.runs_records, &blk.counts, &lay, &mut st.pbuf10);
                }
                let t1 = thread_cpu_ns();
                walk_u24_page_cur(
                    &mut st.pbuf10,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U24Page1024RunsV8 => {
                let lay = BytePageLayout::<10>::build(&blk.counts);
                unsafe {
                    build_u24_page_runs_v8(&blk.runs_records, &blk.counts, &lay, &mut st.pbuf10);
                }
                let t1 = thread_cpu_ns();
                walk_u24_page_cur(
                    &mut st.pbuf10,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U24Page1024RunsV8OneStore => {
                let lay = BytePageLayout::<10>::build(&blk.counts);
                unsafe {
                    build_u24_page_runs_v8_1store(
                        &blk.runs_records,
                        &blk.counts,
                        &lay,
                        &mut st.pbuf10,
                    );
                }
                let t1 = thread_cpu_ns();
                walk_u24_page_cur(
                    &mut st.pbuf10,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U24Page1024RunsV4Defer => {
                let lay = BytePageLayout::<10>::build(&blk.counts);
                unsafe {
                    build_u24_page_runs_v4(&blk.runs_records, &blk.counts, &lay, &mut st.pbuf10);
                }
                let t1 = thread_cpu_ns();
                walk_u24_page_defer(
                    &mut st.pbuf10,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U24Page2048RunsV4 => {
                let lay = BytePageLayout::<11>::build(&blk.counts);
                unsafe {
                    build_u24_page_runs_v4(&blk.runs_records, &blk.counts, &lay, &mut st.pbuf11);
                }
                let t1 = thread_cpu_ns();
                walk_u24_page_cur(
                    &mut st.pbuf11,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U21Pad384Cur => {
                let lay = U21PageLayout::build(&blk.counts);
                build_u21_page_col(&blk.ll, &blk.counts, &lay, &mut st.wbuf21);
                let t1 = thread_cpu_ns();
                walk_u21_page_cur(
                    &mut st.wbuf21,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            Arm::U21Pad384Runs => {
                let lay = U21PageLayout::build(&blk.counts);
                build_u21_page_runs(&blk.runs_records, &blk.counts, &lay, &mut st.wbuf21);
                let t1 = thread_cpu_ns();
                walk_u21_page_cur(
                    &mut st.wbuf21,
                    n,
                    blk.orig_ptr,
                    &blk.counts,
                    &lay,
                    &mut st.scratch,
                    &mut st.out,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
        }
        checksum ^= st.out[0] as u64 ^ ((st.out[n - 1] as u64) << 8);
    }
    std::hint::black_box(checksum);
    (b_ns, w_ns)
}

fn bench_corpus(
    label: &str,
    blocks: &[BlockInput],
    arms: &[Arm],
    control_idx: usize,
    rounds: usize,
    cold: bool,
) {
    let k = Kernels::detect();
    let mut st = ArmState::default();
    let mut seg_persistent = mibz2::bwt::SegScratch::default();
    let mut trash = if cold {
        vec![0u8; 64 * 1024 * 1024]
    } else {
        Vec::new()
    };

    // Warmup 1 pass
    for &arm in arms {
        if matches!(arm, Arm::U32RunsAvx2) {
            let mut b_ns = 0u64;
            let mut w_ns = 0u64;
            for blk in blocks {
                let n = blk.ll.len();
                let r_obj = blk.runs_obj.as_ref().unwrap();
                let t0 = thread_cpu_ns();
                let ok = runs::fill(r_obj, n, &mut st.tv, k);
                debug_assert!(ok);
                let t1 = thread_cpu_ns();
                mibz2::bwt::walk_back_room(
                    &mut st.tv,
                    blk.orig_ptr,
                    &mut st.out,
                    &mut seg_persistent,
                );
                let t2 = thread_cpu_ns();
                b_ns += t1 - t0;
                w_ns += t2 - t1;
            }
            std::hint::black_box((b_ns, w_ns));
        } else {
            let _ = run_arm(arm, blocks, &mut st, k);
        }
    }

    let n_arms = arms.len();
    let mut b_ms = vec![vec![0.0f64; rounds]; n_arms];
    let mut w_ms = vec![vec![0.0f64; rounds]; n_arms];
    let mut t_ms = vec![vec![0.0f64; rounds]; n_arms];

    for r in 0..rounds {
        // Interleaved alternating order across rounds (forward on even, reverse on odd).
        let order: Vec<usize> = if r % 2 == 0 {
            (0..n_arms).collect()
        } else {
            (0..n_arms).rev().collect()
        };
        for ai in order {
            if cold {
                evict_l3(&mut trash);
            }
            let (bn, wn) = if matches!(arms[ai], Arm::U32RunsAvx2) {
                let mut bn = 0u64;
                let mut wn = 0u64;
                for blk in blocks {
                    let n = blk.ll.len();
                    let r_obj = blk.runs_obj.as_ref().unwrap();
                    let t0 = thread_cpu_ns();
                    let ok = runs::fill(r_obj, n, &mut st.tv, k);
                    debug_assert!(ok);
                    let t1 = thread_cpu_ns();
                    mibz2::bwt::walk_back_room(
                        &mut st.tv,
                        blk.orig_ptr,
                        &mut st.out,
                        &mut seg_persistent,
                    );
                    let t2 = thread_cpu_ns();
                    bn += t1 - t0;
                    wn += t2 - t1;
                }
                (bn, wn)
            } else {
                run_arm(arms[ai], blocks, &mut st, k)
            };
            b_ms[ai][r] = bn as f64 / 1e6;
            w_ms[ai][r] = wn as f64 / 1e6;
            t_ms[ai][r] = (bn + wn) as f64 / 1e6;
        }
    }

    println!(
        "\n=== {label} (blocks={}, rounds={rounds}, mode={}) ===",
        blocks.len(),
        if cold { "L3-cold64" } else { "warm" }
    );
    println!(
        "{:<18} {:>8} {:>8} {:>8} | {:>7} {:>7} {:>7} {:>17}",
        "arm", "build_ms", "walk_ms", "tot_ms", "b_rat", "w_rat", "t_rat", "t_rat_95ci"
    );
    for ai in 0..n_arms {
        let mut bv = b_ms[ai].clone();
        let mut wv = w_ms[ai].clone();
        let mut tv = t_ms[ai].clone();
        let bm = median(&mut bv);
        let wm = median(&mut wv);
        let tm = median(&mut tv);

        let mut br: Vec<f64> = (0..rounds)
            .map(|r| b_ms[ai][r] / b_ms[control_idx][r])
            .collect();
        let mut wr: Vec<f64> = (0..rounds)
            .map(|r| w_ms[ai][r] / w_ms[control_idx][r])
            .collect();
        let mut tr: Vec<f64> = (0..rounds)
            .map(|r| t_ms[ai][r] / t_ms[control_idx][r])
            .collect();
        let (brm, _, _) = ratio_ci(&mut br);
        let (wrm, _, _) = ratio_ci(&mut wr);
        let (trm, trlo, trhi) = ratio_ci(&mut tr);
        println!(
            "{:<18} {:>8.2} {:>8.2} {:>8.2} | {:>6.3}x {:>6.3}x {:>6.3}x [{:.3}, {:.3}]",
            arms[ai].name(),
            bm,
            wm,
            tm,
            brm,
            wrm,
            trm,
            trlo,
            trhi
        );
    }
}

fn cmd_bench(dir: &Path, rounds: usize, cold: bool) {
    // Load first 8 full 900k blocks per corpus (matching #1864 bench_1w.rs 8x900k protocol).
    let text_blocks = load_blocks(&dir.join("text.bz2"), Some(8));
    let rand_blocks = load_blocks(&dir.join("random.bz2"), Some(8));
    let rec_blocks = load_blocks(&dir.join("records.bz2"), Some(8));

    // 1. text.bz2 Runs route (actual production Segmented route: 52/52 takes_runs!)
    let runs_arms = [
        Arm::U32RunsAvx2,
        Arm::U32Col,
        Arm::U24CoarseBranch,
        Arm::U24RowPad512Nr,
        Arm::U24Page1024RunsScalar,
        Arm::U24Page1024RunsAvx2,
        Arm::U24Page1024RunsV4,
        Arm::U24Page1024RunsV8,
        Arm::U24Page1024RunsV8OneStore,
        Arm::U24Page1024RunsV4Defer,
        Arm::U24Page2048RunsV4,
        Arm::U21Pad384Runs,
    ];
    bench_corpus(
        "text.bz2 (Runs route vs shipped U32RunsAvx2)",
        &text_blocks,
        &runs_arms,
        0,
        rounds,
        cold,
    );

    // 2. text.bz2 Column route (direct apples-to-apples vs #1864 bench_1w.rs)
    let col_arms = [
        Arm::U32Col,
        Arm::U24CoarseBranch,
        Arm::U24RowPad512Nr,
        Arm::U24Page1024Nr,
        Arm::U24Page1024Cur,
        Arm::U24Page1024Defer,
        Arm::U24Page2048Cur,
        Arm::U21Pad384Cur,
    ];
    bench_corpus(
        "text.bz2 (Column route vs U32Col)",
        &text_blocks,
        &col_arms,
        0,
        rounds,
        cold,
    );
    bench_corpus(
        "random.bz2 (Column route vs U32Col)",
        &rand_blocks,
        &col_arms,
        0,
        rounds,
        cold,
    );
    bench_corpus(
        "records.bz2 (Column route vs U32Col)",
        &rec_blocks,
        &col_arms,
        0,
        rounds,
        cold,
    );
}

fn cmd_sim(dir: &Path) {
    // Load 10 distinct full 900k blocks of text.bz2 for W=1..=10 multi-walker simulation.
    let blocks = load_blocks(&dir.join("text.bz2"), Some(10));
    let warmup_steps = 200_000usize;
    let trace_steps = 700_000usize; // 200k warmup + 500k steady-state steps/worker

    let mut t_u32 = Vec::new();
    let mut t_p10 = Vec::new();
    let mut t_p11 = Vec::new();
    let mut t_u21 = Vec::new();
    let mut mib_u32 = 0.0;
    let mut mib_p10 = 0.0;
    let mut mib_p11 = 0.0;
    let mut mib_u21 = 0.0;

    let mut tt32 = Vec::new();
    let mut pbuf10 = Vec::new();
    let mut pbuf11 = Vec::new();
    let mut wbuf21 = Vec::new();

    for blk in &blocks {
        let n = blk.ll.len();
        build_u32_col(&blk.ll, &blk.counts, &mut tt32);
        t_u32.push(trace_u32_offsets(&tt32, n, blk.orig_ptr, trace_steps));
        mib_u32 += (4 * n) as f64 / (1024.0 * 1024.0);

        let lay10 = BytePageLayout::<10>::build(&blk.counts);
        build_u24_page_col_reuse(&blk.ll, &blk.counts, &lay10, &mut pbuf10);
        t_p10.push(trace_u24_page_offsets(
            &pbuf10,
            n,
            blk.orig_ptr,
            &blk.counts,
            &lay10,
            trace_steps,
        ));
        mib_p10 += lay10.total_bytes as f64 / (1024.0 * 1024.0);

        let lay11 = BytePageLayout::<11>::build(&blk.counts);
        build_u24_page_col_reuse(&blk.ll, &blk.counts, &lay11, &mut pbuf11);
        t_p11.push(trace_u24_page_offsets(
            &pbuf11,
            n,
            blk.orig_ptr,
            &blk.counts,
            &lay11,
            trace_steps,
        ));
        mib_p11 += lay11.total_bytes as f64 / (1024.0 * 1024.0);

        let lay21 = U21PageLayout::build(&blk.counts);
        build_u21_page_col(&blk.ll, &blk.counts, &lay21, &mut wbuf21);
        t_u21.push(trace_u21_page_offsets(
            &wbuf21,
            n,
            blk.orig_ptr,
            &blk.counts,
            &lay21,
            trace_steps,
        ));
        mib_u21 += (lay21.total_words * 8) as f64 / (1024.0 * 1024.0);
    }
    let nb = blocks.len() as f64;
    mib_u32 /= nb;
    mib_p10 /= nb;
    mib_p11 /= nb;
    mib_u21 /= nb;

    for spatial in [true, false] {
        println!(
            "\n=== Comet Lake 20 MiB 16-way L3 (10x2048 sets) steady-state sim (text.bz2, 10 blks, {warmup_steps} warm + {} meas steps/w, spatial={}, u24_64B_splits=ON) ===",
            trace_steps - warmup_steps,
            if spatial { "ON" } else { "OFF" }
        );
        println!(
            "Avg table MiB/w: u32={mib_u32:.3}, u24_p1024={mib_p10:.3} ({:.1}%), u24_p2048={mib_p11:.3} ({:.1}%), u21_p384={mib_u21:.3} ({:.1}%)",
            (mib_p10 / mib_u32 - 1.0) * 100.0,
            (mib_p11 / mib_u32 - 1.0) * 100.0,
            (mib_u21 / mib_u32 - 1.0) * 100.0
        );
        println!(
            "{:>3} | {:>14} | {:>18} | {:>18} | {:>18}",
            "W", "u32 (L3m/step)", "u24_p1024 (ratio)", "u24_p2048 (ratio)", "u21_p384 (ratio)"
        );
        for w in [1, 4, 5, 6, 7, 8, 9, 10] {
            let r32 = simulate_comet_lake_l3(&t_u32, w, spatial, false, warmup_steps, mib_u32);
            let r10 = simulate_comet_lake_l3(&t_p10, w, spatial, true, warmup_steps, mib_p10);
            let r11 = simulate_comet_lake_l3(&t_p11, w, spatial, true, warmup_steps, mib_p11);
            let r21 = simulate_comet_lake_l3(&t_u21, w, spatial, false, warmup_steps, mib_u21);
            let m32 = r32.l3_misses as f64 / r32.steps as f64;
            let m10 = r10.l3_misses as f64 / r10.steps as f64;
            let m11 = r11.l3_misses as f64 / r11.steps as f64;
            let m21 = r21.l3_misses as f64 / r21.steps as f64;
            println!(
                "{:>3} | {:>14.4} | {:>8.4} ({:>6.3}x) | {:>8.4} ({:>6.3}x) | {:>8.4} ({:>6.3}x)",
                w,
                m32,
                m10,
                m10 / m32,
                m11,
                m11 / m32,
                m21,
                m21 / m32
            );
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "Usage: compact-lf-capability <verify|bench|sim> <corpora_dir> [--rounds N] [--cold]"
        );
        std::process::exit(2);
    }
    let mode = args[1].as_str();
    let dir = Path::new(&args[2]);
    let mut rounds = 11usize;
    let mut cold = false;
    let mut i = 3;
    while i < args.len() {
        match args[i].as_str() {
            "--rounds" => {
                rounds = args[i + 1].parse().expect("rounds");
                i += 2;
            }
            "--cold" => {
                cold = true;
                i += 1;
            }
            other => panic!("unknown arg: {other}"),
        }
    }
    match mode {
        "verify" => cmd_verify(dir),
        "bench" => cmd_bench(dir, rounds, cold),
        "sim" => cmd_sim(dir),
        _ => panic!("unknown mode: {mode}"),
    }
}
