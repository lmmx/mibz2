//! CLI runner for `move-pointer-band-squaring`:
//! `--stage census | dev | confirm | guards` with nanosecond thread CPU timing
//! (`/proc/thread-self/schedstat`, `#![forbid(unsafe_code)]`), wall time, `WARM` & `COLD_64M`,
//! interleaved order-rotating rounds, exact byte & CRC verification, and TSV output.

#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

use mibz2::block::Symbols;
use mibz2::bwt::{build, walk, InverseBwt, OpenCells, Segmented, TVector};
use mibz2::crc::crc32;
use mibz2::rle::unrle;
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use move_pointer_band_squaring::*;
use std::fs::{self, File};
use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

const COLD_FLUSH_BYTES: usize = 64 * 1024 * 1024;
const TRAIN_SPLIT_BLOCKS: usize = 117;

/// Read current thread's nanosecond CPU time from `/proc/thread-self/schedstat` field 0.
fn thread_cpu_ns() -> u64 {
    let s = fs::read_to_string("/proc/thread-self/schedstat")
        .expect("read /proc/thread-self/schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

struct LoadedBlock {
    syms: Option<Symbols>,
    runs: Runs,
    n: usize,
    orig_ptr: u32,
    expected_bwt: Vec<u8>,
    expected_crc: u32,
    expected_decoded_len: usize,
    l_buf: Vec<u8>,
    counts: [u32; 256],
    takes_runs: bool,
}

fn load_corpus(path: &Path, open_only: bool) -> Vec<LoadedBlock> {
    let raw = fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms_buf = Vec::new();
    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];
    let mut tv = TVector::default();
    let mut blocks = Vec::new();

    while let Event::Block { symbols: blk, .. } = scanner
        .next(std::mem::take(&mut syms_buf))
        .expect("scan block")
    {
        mtf::mtf(&blk, &mut l_buf, &mut counts, kernels).expect("mtf");
        let n = l_buf.len();
        let mut r = 0usize;
        if n > 0 {
            r = 1;
            for i in 1..n {
                if l_buf[i] != l_buf[i - 1] {
                    r += 1;
                }
            }
        }
        let open_admitted = r * 64 >= n && r * 100 < n * 21;
        if open_only {
            if !open_admitted {
                syms_buf = blk.syms;
                continue;
            }
        } else if n < 1024 {
            syms_buf = blk.syms;
            continue;
        }
        let mut expected_bwt = Vec::with_capacity(n);
        build(&l_buf, &counts, &mut tv);
        walk(&tv, blk.orig_ptr, &mut expected_bwt);

        let mut decoded = Vec::with_capacity(n);
        unrle(&expected_bwt, &mut decoded, kernels).expect("unrle");
        let got_crc = crc32(&decoded, kernels);
        let block_crc = blk.crc;
        assert_eq!(got_crc, block_crc, "corpus CRC sanity check failed");

        let tr = runs::takes_runs(&blk);
        let mut r_obj = Runs::default();
        if tr {
            let rn = runs::front(&blk, &mut r_obj, kernels).expect("runs::front");
            assert_eq!(rn, n);
        }

        let orig_ptr = blk.orig_ptr;
        blocks.push(LoadedBlock {
            syms: Some(blk),
            runs: r_obj,
            n,
            orig_ptr,
            expected_bwt,
            expected_crc: block_crc,
            expected_decoded_len: decoded.len(),
            l_buf: l_buf.clone(),
            counts,
            takes_runs: tr,
        });
    }
    blocks
}

fn make_guard_corpora() -> Vec<(&'static str, Vec<LoadedBlock>)> {
    let mut rng = 20261202u64;
    let mut next_u64 = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let mut tv = TVector::default();
    let kernels = Kernels::detect();
    let make_block = |l: Vec<u8>, orig_ptr: u32, tv: &mut TVector| -> LoadedBlock {
        let mut counts = [0u32; 256];
        for &b in &l {
            counts[b as usize] += 1;
        }
        let n = l.len();
        let mut expected_bwt = Vec::with_capacity(n);
        build(&l, &counts, tv);
        walk(tv, orig_ptr, &mut expected_bwt);
        let mut decoded = Vec::with_capacity(n);
        unrle(&expected_bwt, &mut decoded, kernels).expect("unrle guard");
        let expected_crc = crc32(&decoded, kernels);
        LoadedBlock {
            syms: None,
            runs: Runs::default(),
            n,
            orig_ptr,
            expected_bwt,
            expected_crc,
            expected_decoded_len: decoded.len(),
            l_buf: l,
            counts,
            takes_runs: false,
        }
    };

    let mut g_rand = Vec::new();
    for _ in 0..8 {
        let n = 100_000usize;
        let l: Vec<u8> = (0..n).map(|_| (next_u64() & 0xFF) as u8).collect();
        let p = (next_u64() as usize % n) as u32;
        g_rand.push(make_block(l, p, &mut tv));
    }

    let mut g_runs = Vec::new();
    for _ in 0..8 {
        let n = 200_000usize;
        let mut l = Vec::with_capacity(n);
        while l.len() < n {
            let b = (next_u64() % 64) as u8;
            let rl = 32 + (next_u64() as usize % 160);
            let take = rl.min(n - l.len());
            l.resize(l.len() + take, b);
        }
        let p = (next_u64() as usize % n) as u32;
        g_runs.push(make_block(l, p, &mut tv));
    }

    let mut g_per = Vec::new();
    for i in 0..8 {
        let n = 100_000usize;
        let period = 7 + i * 3;
        let pat: Vec<u8> = (0..period).map(|_| (next_u64() % 16) as u8).collect();
        let l: Vec<u8> = (0..n).map(|j| pat[j % period]).collect();
        let p = (next_u64() as usize % n) as u32;
        g_per.push(make_block(l, p, &mut tv));
    }

    vec![
        ("guard_random", g_rand),
        ("guard_runs", g_runs),
        ("guard_periodic", g_per),
    ]
}

fn flush_cold(buf: &mut [u8]) {
    let mut acc = 0u64;
    for chunk in buf.as_chunks_mut::<64>().0 {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(chunk[0] as u64);
    }
    black_box(acc);
}

fn median(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.total_cmp(b));
    let n = vals.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        vals[n / 2]
    } else {
        0.5 * (vals[n / 2 - 1] + vals[n / 2])
    }
}

fn run_census(corpora_dir: &Path, out_path: &Path) {
    let wiki = load_corpus(&corpora_dir.join("wikidata.bz2"), true);
    let docs = load_corpus(&corpora_dir.join("docs_md-base.bz2"), false);
    let src_rs = load_corpus(&corpora_dir.join("src_rs-base.bz2"), false);
    let repo_json = load_corpus(&corpora_dir.join("repo_json-base.bz2"), false);

    let panels: Vec<(&str, &[LoadedBlock])> = vec![
        ("wikidata_train", &wiki[..TRAIN_SPLIT_BLOCKS]),
        ("wikidata_heldout", &wiki[TRAIN_SPLIT_BLOCKS..]),
        ("docs_md", &docs),
        ("src_rs", &src_rs),
        ("repo_json", &repo_json),
    ];

    let mut f = BufWriter::new(File::create(out_path).expect("create census tsv"));
    writeln!(
        f,
        "corpus\tblocks\ttotal_n\tr1\tr1_over_n\tm2\tm4\tm8\tm16\tm32\tm8_over_r1\tm16_over_r1\tm32_over_r1\tk8_mean_extra\tk8_max_extra\tk8_d4_m\tk8_d4_mean_extra\tk8_d4_max_extra\tadapt8_16_t4_m\tadapt8_16_t4_long_row_frac"
    )
    .unwrap();

    let mut sq = SquareScratch::default();
    let mut map8 = MoveMap8::default();
    let mut map8_d4 = MoveMap8::default();
    let mut map16 = MoveMap16::default();

    for (name, blks) in panels {
        let mut total_n = 0usize;
        let mut r1 = 0usize;
        let mut m2 = 0usize;
        let mut m4 = 0usize;
        let mut m8 = 0usize;
        let mut m16 = 0usize;
        let mut m32 = 0usize;
        let mut k8_steps = 0usize;
        let mut k8_extra = 0usize;
        let mut k8_max = 0usize;
        let mut d4_m = 0usize;
        let mut d4_steps = 0usize;
        let mut d4_extra = 0usize;
        let mut d4_max = 0usize;
        let mut ad_m = 0usize;
        let mut ad_long_rows = 0usize;

        for blk in blks {
            total_n += blk.n;
            if blk.takes_runs {
                sq.base.build_from_records(blk.runs.records(), blk.n);
            } else {
                sq.base.build_from_l(&blk.l_buf);
            }
            r1 += sq.base.r;

            build_layer_u64_to_depth(&mut sq, 2);
            m2 += sq.cur64.m;
            square_layer_u64(
                &sq.cur64,
                &mut sq.nxt64,
                &mut sq.src_off,
                &mut sq.b_deg,
                &mut sq.img_off,
            );
            std::mem::swap(&mut sq.cur64, &mut sq.nxt64);
            m4 += sq.cur64.m;
            square_layer_u64(
                &sq.cur64,
                &mut sq.nxt64,
                &mut sq.src_off,
                &mut sq.b_deg,
                &mut sq.img_off,
            );
            std::mem::swap(&mut sq.cur64, &mut sq.nxt64);
            m8 += sq.cur64.m;

            // Diagnose k=8 unbalanced vs d=4 balanced
            map8.build_from_layer(&sq.cur64, &sq.base, blk.orig_ptr, 1, 0, &mut sq.guards);
            let (st, ex, mx) = diagnose_chase_move8(&map8);
            k8_steps += st;
            k8_extra += ex;
            k8_max = k8_max.max(mx);

            map8_d4.build_from_layer(&sq.cur64, &sq.base, blk.orig_ptr, 1, 4, &mut sq.guards);
            d4_m += map8_d4.bands.len();
            let (st4, ex4, mx4) = diagnose_chase_move8(&map8_d4);
            d4_steps += st4;
            d4_extra += ex4;
            d4_max = d4_max.max(mx4);

            // Adaptive (8, 16) tau=4
            map16.build_adaptive_from_u64(
                &sq.cur64,
                &sq.base,
                4,
                blk.orig_ptr,
                1,
                &mut sq.src_off,
                &mut sq.b_deg,
                &mut sq.img_off,
                &mut sq.guards,
            );
            ad_m += map16.nav.len();
            for &nv in &map16.nav {
                if (nv & ADAPT_LONG_BIT) != 0 {
                    ad_long_rows += (nv & MASK20) as usize;
                }
            }

            // k=16 and k=32 geometry
            let (s16, i16, p16) = square_geometry_only(
                &sq.cur64.src_start,
                &sq.cur64.img_start,
                &sq.cur64.pi,
                blk.n,
            );
            m16 += p16.len();
            let (_s32, _i32, p32) = square_geometry_only(&s16, &i16, &p16, blk.n);
            m32 += p32.len();
        }

        let line = format!(
            "{}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\t{:.3}\t{}\t{}\t{:.4}",
            name,
            blks.len(),
            total_n,
            r1,
            r1 as f64 / total_n as f64,
            m2,
            m4,
            m8,
            m16,
            m32,
            m8 as f64 / r1 as f64,
            m16 as f64 / r1 as f64,
            m32 as f64 / r1 as f64,
            k8_extra as f64 / k8_steps.max(1) as f64,
            k8_max,
            d4_m,
            d4_extra as f64 / d4_steps.max(1) as f64,
            d4_max,
            ad_m,
            ad_long_rows as f64 / total_n as f64,
        );
        println!("{line}");
        writeln!(f, "{line}").unwrap();
    }
}

use move_pointer_band_squaring::v2::{
    build_v2_aos128_k16, build_v2_aos64, build_v3_aos128_k16, build_v3_aos64, consume_fast16_1lane,
    consume_fast16_multilane, consume_fast8_1lane, consume_fast8_multilane, consume_v3_16_1lane,
    consume_v3_16_multilane, consume_v3_8_1lane, consume_v3_8_multilane, FastMoveMap16,
    FastMoveMap8, V2ConsumerScratch, V2Scratch,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arm {
    CtrlOpenRuns,
    CtrlSegRuns,
    CtrlShiftDirK8,
    MpK4L4,
    MpK8L1,
    MpK8L4,
    MpK8L8,
    MpK8L4D4,
    MpK16L1,
    MpK16L4,
    MpK16L8,
    MpAdapt8_16T4L4,
    MpAdapt4_8T4L4,
    // v2: AoS-16B/32B zero-alloc squaring + zero-split STOP_BIT + exact fixed-point d=2 branchless 2-cmov
    V2K4D2L1,
    V2K4D2L4,
    V2K8UnbalL1,
    V2K8D2L1,
    V2K8D2L4,
    V2K8D2L8,
    V2K16D2L1,
    V2K16D2L4,
    V2K16D2L8,
    // v3: deferred 1-miss-per-step resolution + fast 2-round capped balancing
    V3K8D4R2L1,
    V3K8D4R2L4,
    V3K8D4R2L8,
    V3K8D2R2L4,
    V3K16D4R2L1,
    V3K16D4R2L4,
    V3K16D4R2L8,
    V3K16D2R2L4,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::CtrlOpenRuns => "ctrl_mibz2_open_runs",
            Arm::CtrlSegRuns => "ctrl_mibz2_seg_runs",
            Arm::CtrlShiftDirK8 => "ctrl_shift_dir_k8",
            Arm::MpK4L4 => "mp_k4_4l",
            Arm::MpK8L1 => "mp_k8_1l",
            Arm::MpK8L4 => "mp_k8_4l",
            Arm::MpK8L8 => "mp_k8_8l",
            Arm::MpK8L4D4 => "mp_k8_4l_d4",
            Arm::MpK16L1 => "mp_k16_1l",
            Arm::MpK16L4 => "mp_k16_4l",
            Arm::MpK16L8 => "mp_k16_8l",
            Arm::MpAdapt8_16T4L4 => "mp_adapt_8_16_t4_4l",
            Arm::MpAdapt4_8T4L4 => "mp_adapt_4_8_t4_4l",
            Arm::V2K4D2L1 => "v2_k4_d2_1l",
            Arm::V2K4D2L4 => "v2_k4_d2_4l",
            Arm::V2K8UnbalL1 => "v2_k8_unbal_1l",
            Arm::V2K8D2L1 => "v2_k8_d2_1l",
            Arm::V2K8D2L4 => "v2_k8_d2_4l",
            Arm::V2K8D2L8 => "v2_k8_d2_8l",
            Arm::V2K16D2L1 => "v2_k16_d2_1l",
            Arm::V2K16D2L4 => "v2_k16_d2_4l",
            Arm::V2K16D2L8 => "v2_k16_d2_8l",
            Arm::V3K8D4R2L1 => "v3_k8_d4r2_1l",
            Arm::V3K8D4R2L4 => "v3_k8_d4r2_4l",
            Arm::V3K8D4R2L8 => "v3_k8_d4r2_8l",
            Arm::V3K8D2R2L4 => "v3_k8_d2r2_4l",
            Arm::V3K16D4R2L1 => "v3_k16_d4r2_1l",
            Arm::V3K16D4R2L4 => "v3_k16_d4r2_4l",
            Arm::V3K16D4R2L8 => "v3_k16_d4r2_8l",
            Arm::V3K16D2R2L4 => "v3_k16_d2r2_4l",
        }
    }
}

struct ArmTiming {
    c_cpu_ms: f64,
    e_cpu_ms: f64,
    ce_cpu_ms: f64,
    wall_ms: f64,
    peak_alloc_bytes: usize,
}

fn run_arm_once(
    arm: Arm,
    blocks: &[LoadedBlock],
    verify: bool,
    include_m_and_r: bool,
    kernels: Kernels,
) -> ArmTiming {
    let mut open_inv = OpenCells::default();
    let mut seg_inv = Segmented::default();
    let mut sq = SquareScratch::default();
    let mut map8 = MoveMap8::default();
    let mut map16 = MoveMap16::default();
    let mut sdir = ShiftDirMap8::default();
    let mut cs = ConsumerScratch::default();
    let mut v2sq = V2Scratch::default();
    let mut fm8 = FastMoveMap8::default();
    let mut fm16 = FastMoveMap16::default();
    let mut v2cs = V2ConsumerScratch::default();
    let mut runs_tmp = Runs::default();
    let mut out = Vec::with_capacity(950_000);
    let mut decoded_buf = Vec::with_capacity(950_000);

    let mut c_ns = 0u64;
    let mut e_ns = 0u64;
    let mut peak_bytes = 0usize;

    let wall_t0 = Instant::now();
    let total_cpu_t0 = thread_cpu_ns();

    for blk in blocks {
        let active_runs: Option<&Runs> = if include_m_and_r && blk.takes_runs {
            let rn = runs::front(blk.syms.as_ref().expect("syms"), &mut runs_tmp, kernels)
                .expect("runs::front");
            debug_assert_eq!(rn, blk.n);
            Some(&runs_tmp)
        } else if blk.takes_runs {
            Some(&blk.runs)
        } else {
            None
        };

        match arm {
            Arm::CtrlOpenRuns => {
                if let Some(r) = active_runs {
                    assert!(open_inv.invert_runs(r, blk.n, blk.orig_ptr, &mut out, kernels));
                } else {
                    open_inv.invert(&blk.l_buf, &blk.counts, blk.orig_ptr, &mut out);
                }
            }
            Arm::CtrlSegRuns => {
                if let Some(r) = active_runs {
                    assert!(seg_inv.invert_runs(r, blk.n, blk.orig_ptr, &mut out, kernels));
                } else {
                    seg_inv.invert(&blk.l_buf, &blk.counts, blk.orig_ptr, &mut out);
                }
            }
            Arm::CtrlShiftDirK8 => {
                let t0 = thread_cpu_ns();
                if let Some(r) = active_runs {
                    sq.base.build_from_records(r.records(), blk.n);
                } else {
                    sq.base.build_from_l(&blk.l_buf);
                }
                build_layer_u64_to_depth(&mut sq, 8);
                sdir.build_from_layer(&sq.cur64);
                let t1 = thread_cpu_ns();
                sdir.consume_1lane(blk.orig_ptr, &mut out);
                let t2 = thread_cpu_ns();
                c_ns += t1 - t0;
                e_ns += t2 - t1;
                peak_bytes = peak_bytes.max(
                    sq.allocated_bytes()
                        + sdir.src_start.capacity() * 4
                        + sdir.img_start.capacity() * 4
                        + sdir.words.capacity() * 8
                        + sdir.dir.capacity() * 4,
                );
            }
            Arm::MpK4L4 => {
                let t0 = thread_cpu_ns();
                if let Some(r) = active_runs {
                    sq.base.build_from_records(r.records(), blk.n);
                } else {
                    sq.base.build_from_l(&blk.l_buf);
                }
                build_layer_u64_to_depth(&mut sq, 4);
                map8.build_from_layer(
                    &sq.cur64,
                    &sq.base,
                    blk.orig_ptr,
                    DEFAULT_ANCHORS,
                    0,
                    &mut sq.guards,
                );
                let t1 = thread_cpu_ns();
                consume_move8_multilane::<4>(&map8, &mut cs, &mut out);
                let t2 = thread_cpu_ns();
                c_ns += t1 - t0;
                e_ns += t2 - t1;
                peak_bytes = peak_bytes
                    .max(sq.allocated_bytes() + map8.allocated_bytes() + cs.allocated_bytes());
            }
            Arm::MpK8L1 | Arm::MpK8L4 | Arm::MpK8L8 | Arm::MpK8L4D4 => {
                let n_anc = if arm == Arm::MpK8L1 {
                    1
                } else {
                    DEFAULT_ANCHORS
                };
                let max_d = if arm == Arm::MpK8L4D4 { 4 } else { 0 };
                let t0 = thread_cpu_ns();
                if let Some(r) = active_runs {
                    sq.base.build_from_records(r.records(), blk.n);
                } else {
                    sq.base.build_from_l(&blk.l_buf);
                }
                build_layer_u64_to_depth(&mut sq, 8);
                map8.build_from_layer(
                    &sq.cur64,
                    &sq.base,
                    blk.orig_ptr,
                    n_anc,
                    max_d,
                    &mut sq.guards,
                );
                let t1 = thread_cpu_ns();
                match arm {
                    Arm::MpK8L1 => consume_move8_k8_1lane(&map8, &mut out),
                    Arm::MpK8L4 | Arm::MpK8L4D4 => {
                        consume_move8_multilane::<4>(&map8, &mut cs, &mut out)
                    }
                    Arm::MpK8L8 => consume_move8_multilane::<8>(&map8, &mut cs, &mut out),
                    _ => unreachable!(),
                }
                let t2 = thread_cpu_ns();
                c_ns += t1 - t0;
                e_ns += t2 - t1;
                peak_bytes = peak_bytes
                    .max(sq.allocated_bytes() + map8.allocated_bytes() + cs.allocated_bytes());
            }
            Arm::MpK16L1 | Arm::MpK16L4 | Arm::MpK16L8 => {
                let n_anc = if arm == Arm::MpK16L1 {
                    1
                } else {
                    DEFAULT_ANCHORS
                };
                let t0 = thread_cpu_ns();
                if let Some(r) = active_runs {
                    sq.base.build_from_records(r.records(), blk.n);
                } else {
                    sq.base.build_from_l(&blk.l_buf);
                }
                build_layer_u128_k16(&mut sq);
                map16.build_from_layer(&sq.cur128, &sq.base, blk.orig_ptr, n_anc, &mut sq.guards);
                let t1 = thread_cpu_ns();
                match arm {
                    Arm::MpK16L1 => consume_move16_1lane(&map16, &mut out),
                    Arm::MpK16L4 => consume_move16_multilane::<4>(&map16, &mut cs, &mut out),
                    Arm::MpK16L8 => consume_move16_multilane::<8>(&map16, &mut cs, &mut out),
                    _ => unreachable!(),
                }
                let t2 = thread_cpu_ns();
                c_ns += t1 - t0;
                e_ns += t2 - t1;
                peak_bytes = peak_bytes
                    .max(sq.allocated_bytes() + map16.allocated_bytes() + cs.allocated_bytes());
            }
            Arm::MpAdapt8_16T4L4 | Arm::MpAdapt4_8T4L4 => {
                let base_k = if arm == Arm::MpAdapt8_16T4L4 { 8 } else { 4 };
                let t0 = thread_cpu_ns();
                if let Some(r) = active_runs {
                    sq.base.build_from_records(r.records(), blk.n);
                } else {
                    sq.base.build_from_l(&blk.l_buf);
                }
                build_layer_u64_to_depth(&mut sq, base_k);
                map16.build_adaptive_from_u64(
                    &sq.cur64,
                    &sq.base,
                    4,
                    blk.orig_ptr,
                    DEFAULT_ANCHORS,
                    &mut sq.src_off,
                    &mut sq.b_deg,
                    &mut sq.img_off,
                    &mut sq.guards,
                );
                let t1 = thread_cpu_ns();
                consume_move16_multilane::<4>(&map16, &mut cs, &mut out);
                let t2 = thread_cpu_ns();
                c_ns += t1 - t0;
                e_ns += t2 - t1;
                peak_bytes = peak_bytes
                    .max(sq.allocated_bytes() + map16.allocated_bytes() + cs.allocated_bytes());
            }
            Arm::V2K4D2L1 | Arm::V2K4D2L4 => {
                let n_anc = if arm == Arm::V2K4D2L1 {
                    1
                } else {
                    DEFAULT_ANCHORS
                };
                let t0 = thread_cpu_ns();
                if let Some(r) = active_runs {
                    v2sq.base.build_from_records(r.records(), blk.n);
                } else {
                    v2sq.base.build_from_l(&blk.l_buf);
                }
                build_v2_aos64(&mut v2sq, 4, true);
                fm8.build_zero_split(
                    &v2sq.cur64,
                    &v2sq.base,
                    blk.orig_ptr,
                    n_anc,
                    true,
                    &mut v2sq.guards,
                );
                let t1 = thread_cpu_ns();
                if arm == Arm::V2K4D2L1 {
                    consume_fast8_1lane(&fm8, &mut out);
                } else {
                    consume_fast8_multilane::<4>(&fm8, &mut v2cs, &mut out);
                }
                let t2 = thread_cpu_ns();
                c_ns += t1 - t0;
                e_ns += t2 - t1;
                peak_bytes = peak_bytes
                    .max(v2sq.allocated_bytes() + fm8.allocated_bytes() + v2cs.allocated_bytes());
            }
            Arm::V2K8UnbalL1 | Arm::V2K8D2L1 | Arm::V2K8D2L4 | Arm::V2K8D2L8 => {
                let bal = arm != Arm::V2K8UnbalL1;
                let n_anc = if matches!(arm, Arm::V2K8UnbalL1 | Arm::V2K8D2L1) {
                    1
                } else {
                    DEFAULT_ANCHORS
                };
                let t0 = thread_cpu_ns();
                if let Some(r) = active_runs {
                    v2sq.base.build_from_records(r.records(), blk.n);
                } else {
                    v2sq.base.build_from_l(&blk.l_buf);
                }
                build_v2_aos64(&mut v2sq, 8, bal);
                fm8.build_zero_split(
                    &v2sq.cur64,
                    &v2sq.base,
                    blk.orig_ptr,
                    n_anc,
                    bal,
                    &mut v2sq.guards,
                );
                let t1 = thread_cpu_ns();
                match arm {
                    Arm::V2K8UnbalL1 | Arm::V2K8D2L1 => consume_fast8_1lane(&fm8, &mut out),
                    Arm::V2K8D2L4 => consume_fast8_multilane::<4>(&fm8, &mut v2cs, &mut out),
                    Arm::V2K8D2L8 => consume_fast8_multilane::<8>(&fm8, &mut v2cs, &mut out),
                    _ => unreachable!(),
                }
                let t2 = thread_cpu_ns();
                c_ns += t1 - t0;
                e_ns += t2 - t1;
                peak_bytes = peak_bytes
                    .max(v2sq.allocated_bytes() + fm8.allocated_bytes() + v2cs.allocated_bytes());
            }
            Arm::V2K16D2L1 | Arm::V2K16D2L4 | Arm::V2K16D2L8 => {
                let n_anc = if arm == Arm::V2K16D2L1 {
                    1
                } else {
                    DEFAULT_ANCHORS
                };
                let t0 = thread_cpu_ns();
                if let Some(r) = active_runs {
                    v2sq.base.build_from_records(r.records(), blk.n);
                } else {
                    v2sq.base.build_from_l(&blk.l_buf);
                }
                build_v2_aos128_k16(&mut v2sq, true);
                fm16.build_zero_split(
                    &v2sq.cur128,
                    &v2sq.base,
                    blk.orig_ptr,
                    n_anc,
                    true,
                    &mut v2sq.guards,
                );
                let t1 = thread_cpu_ns();
                match arm {
                    Arm::V2K16D2L1 => consume_fast16_1lane(&fm16, &mut out),
                    Arm::V2K16D2L4 => consume_fast16_multilane::<4>(&fm16, &mut v2cs, &mut out),
                    Arm::V2K16D2L8 => consume_fast16_multilane::<8>(&fm16, &mut v2cs, &mut out),
                    _ => unreachable!(),
                }
                let t2 = thread_cpu_ns();
                c_ns += t1 - t0;
                e_ns += t2 - t1;
                peak_bytes = peak_bytes
                    .max(v2sq.allocated_bytes() + fm16.allocated_bytes() + v2cs.allocated_bytes());
            }
            Arm::V3K8D4R2L1 | Arm::V3K8D4R2L4 | Arm::V3K8D4R2L8 | Arm::V3K8D2R2L4 => {
                let d = if arm == Arm::V3K8D2R2L4 { 2 } else { 4 };
                let n_anc = if arm == Arm::V3K8D4R2L1 {
                    1
                } else {
                    DEFAULT_ANCHORS
                };
                let t0 = thread_cpu_ns();
                if let Some(r) = active_runs {
                    v2sq.base.build_from_records(r.records(), blk.n);
                } else {
                    v2sq.base.build_from_l(&blk.l_buf);
                }
                build_v3_aos64(&mut v2sq, 8, d, 2);
                fm8.build_zero_split(
                    &v2sq.cur64,
                    &v2sq.base,
                    blk.orig_ptr,
                    n_anc,
                    false,
                    &mut v2sq.guards,
                );
                let t1 = thread_cpu_ns();
                match arm {
                    Arm::V3K8D4R2L1 => consume_v3_8_1lane(&fm8, &mut out),
                    Arm::V3K8D4R2L4 | Arm::V3K8D2R2L4 => {
                        consume_v3_8_multilane::<4>(&fm8, &mut v2cs, &mut out)
                    }
                    Arm::V3K8D4R2L8 => consume_v3_8_multilane::<8>(&fm8, &mut v2cs, &mut out),
                    _ => unreachable!(),
                }
                let t2 = thread_cpu_ns();
                c_ns += t1 - t0;
                e_ns += t2 - t1;
                peak_bytes = peak_bytes
                    .max(v2sq.allocated_bytes() + fm8.allocated_bytes() + v2cs.allocated_bytes());
            }
            Arm::V3K16D4R2L1 | Arm::V3K16D4R2L4 | Arm::V3K16D4R2L8 | Arm::V3K16D2R2L4 => {
                let d = if arm == Arm::V3K16D2R2L4 { 2 } else { 4 };
                let n_anc = if arm == Arm::V3K16D4R2L1 {
                    1
                } else {
                    DEFAULT_ANCHORS
                };
                let t0 = thread_cpu_ns();
                if let Some(r) = active_runs {
                    v2sq.base.build_from_records(r.records(), blk.n);
                } else {
                    v2sq.base.build_from_l(&blk.l_buf);
                }
                build_v3_aos128_k16(&mut v2sq, d, 2);
                fm16.build_zero_split(
                    &v2sq.cur128,
                    &v2sq.base,
                    blk.orig_ptr,
                    n_anc,
                    false,
                    &mut v2sq.guards,
                );
                let t1 = thread_cpu_ns();
                match arm {
                    Arm::V3K16D4R2L1 => consume_v3_16_1lane(&fm16, &mut out),
                    Arm::V3K16D4R2L4 | Arm::V3K16D2R2L4 => {
                        consume_v3_16_multilane::<4>(&fm16, &mut v2cs, &mut out)
                    }
                    Arm::V3K16D4R2L8 => consume_v3_16_multilane::<8>(&fm16, &mut v2cs, &mut out),
                    _ => unreachable!(),
                }
                let t2 = thread_cpu_ns();
                c_ns += t1 - t0;
                e_ns += t2 - t1;
                peak_bytes = peak_bytes
                    .max(v2sq.allocated_bytes() + fm16.allocated_bytes() + v2cs.allocated_bytes());
            }
        }

        if include_m_and_r {
            decoded_buf.clear();
            unrle(&out, &mut decoded_buf, kernels).expect("unrle");
            let crc = crc32(&decoded_buf, kernels);
            black_box(crc);
            if verify {
                assert_eq!(
                    decoded_buf.len(),
                    blk.expected_decoded_len,
                    "decoded len mismatch on {}",
                    arm.name()
                );
                assert_eq!(crc, blk.expected_crc, "CRC mismatch on {}", arm.name());
            }
        } else if verify {
            assert_eq!(out, blk.expected_bwt, "BWT byte mismatch on {}", arm.name());
        }
        black_box(out.len());
    }

    let total_cpu_ns = thread_cpu_ns() - total_cpu_t0;
    let wall_ms = wall_t0.elapsed().as_secs_f64() * 1e3;

    ArmTiming {
        c_cpu_ms: c_ns as f64 * 1e-6,
        e_cpu_ms: e_ns as f64 * 1e-6,
        ce_cpu_ms: total_cpu_ns as f64 * 1e-6,
        wall_ms,
        peak_alloc_bytes: peak_bytes,
    }
}

fn bench_panel(
    panel_name: &str,
    blocks: &[LoadedBlock],
    arms: &[Arm],
    repeats: usize,
    cold: bool,
    include_m_and_r: bool,
    out_summary: &mut BufWriter<File>,
) {
    let kernels = Kernels::detect();
    let cache_label = if cold { "COLD_64M" } else { "WARM" };
    let mode_label = if include_m_and_r { "MCER" } else { "CE" };
    let mut cold_buf = if cold {
        vec![0u8; COLD_FLUSH_BYTES]
    } else {
        Vec::new()
    };

    // Exactness check pass (all blocks, all arms)
    for &arm in arms {
        let _ = run_arm_once(arm, blocks, true, include_m_and_r, kernels);
    }

    let n_arms = arms.len();
    let mut c_samples = vec![Vec::with_capacity(repeats); n_arms];
    let mut e_samples = vec![Vec::with_capacity(repeats); n_arms];
    let mut ce_samples = vec![Vec::with_capacity(repeats); n_arms];
    let mut wall_samples = vec![Vec::with_capacity(repeats); n_arms];
    let mut peak_bytes = vec![0usize; n_arms];

    for r in 0..repeats {
        for j in 0..n_arms {
            let idx = (r + j) % n_arms;
            if cold {
                flush_cold(&mut cold_buf);
            }
            let t = run_arm_once(arms[idx], blocks, false, include_m_and_r, kernels);
            c_samples[idx].push(t.c_cpu_ms);
            e_samples[idx].push(t.e_cpu_ms);
            ce_samples[idx].push(t.ce_cpu_ms);
            wall_samples[idx].push(t.wall_ms);
            peak_bytes[idx] = peak_bytes[idx].max(t.peak_alloc_bytes);
        }
    }

    let ctrl_ce_med = {
        let mut v = ce_samples[0].clone();
        median(&mut v)
    };
    let ctrl_min = ce_samples[0].iter().copied().fold(f64::INFINITY, f64::min);
    let ctrl_max = ce_samples[0].iter().copied().fold(0.0f64, f64::max);
    let ctrl_spread = if ctrl_min > 0.0 {
        ctrl_max / ctrl_min
    } else {
        f64::INFINITY
    };

    for idx in 0..n_arms {
        let mut cv = c_samples[idx].clone();
        let mut ev = e_samples[idx].clone();
        let mut cev = ce_samples[idx].clone();
        let mut wv = wall_samples[idx].clone();
        let c_med = median(&mut cv);
        let e_med = median(&mut ev);
        let ce_med = median(&mut cev);
        let ce_min = cev[0];
        let ce_max = cev[cev.len() - 1];
        let w_med = median(&mut wv);
        let ratio = if ctrl_ce_med > 0.0 {
            ce_med / ctrl_ce_med
        } else {
            0.0
        };
        let zo = if idx == 0 {
            "CTRL"
        } else if ce_max < ctrl_min {
            "FAST"
        } else if ce_min > ctrl_max {
            "SLOW"
        } else {
            "OVLP"
        };
        let valid = if ctrl_spread <= 1.25 { "VALID" } else { "VOID" };
        let line = format!(
            "{}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.3}\t{}\t{}\t{:.3}\t{:.2}",
            panel_name,
            mode_label,
            cache_label,
            arms[idx].name(),
            c_med,
            e_med,
            ce_med,
            ce_min,
            ce_max,
            w_med,
            ratio,
            zo,
            valid,
            ctrl_spread,
            peak_bytes[idx] as f64 / (1024.0 * 1024.0),
        );
        println!("{line}");
        writeln!(out_summary, "{line}").unwrap();
        out_summary.flush().unwrap();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut stage = String::from("census");
    let mut corpora_dir = PathBuf::from("/tmp/mpbs-corpora");
    let mut out_dir = PathBuf::from("data");
    let mut tag = String::from("run");
    let mut repeats = 5usize;
    let mut cache_mode = String::from("both");

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--stage" => {
                i += 1;
                stage = args[i].clone();
            }
            "--corpora" => {
                i += 1;
                corpora_dir = PathBuf::from(&args[i]);
            }
            "--out-dir" => {
                i += 1;
                out_dir = PathBuf::from(&args[i]);
            }
            "--tag" => {
                i += 1;
                tag = args[i].clone();
            }
            "--repeats" => {
                i += 1;
                repeats = args[i].parse().expect("parse repeats");
            }
            "--cache" => {
                i += 1;
                cache_mode = args[i].clone();
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    fs::create_dir_all(&out_dir).expect("mkdir out_dir");
    let do_warm = cache_mode == "both" || cache_mode == "warm";
    let do_cold = cache_mode == "both" || cache_mode == "cold";

    match stage.as_str() {
        "census" => {
            run_census(&corpora_dir, &out_dir.join("stage0_census.tsv"));
        }
        "dev" => {
            let wiki = load_corpus(&corpora_dir.join("wikidata.bz2"), true);
            let train = &wiki[..TRAIN_SPLIT_BLOCKS];
            let arms = [
                Arm::CtrlOpenRuns,
                Arm::CtrlSegRuns,
                Arm::CtrlShiftDirK8,
                Arm::MpK4L4,
                Arm::MpK8L1,
                Arm::MpK8L4,
                Arm::MpK8L8,
                Arm::MpK8L4D4,
                Arm::MpK16L1,
                Arm::MpK16L4,
                Arm::MpK16L8,
                Arm::MpAdapt8_16T4L4,
                Arm::MpAdapt4_8T4L4,
            ];
            let mut f = BufWriter::new(
                File::create(out_dir.join(format!("dev_{tag}.tsv"))).expect("create dev tsv"),
            );
            writeln!(
                f,
                "corpus\tmode\tcache\tarm\tc_ms\te_ms\tce_ms\tce_min\tce_max\twall_ms\tratio_vs_ctrl\tzo\tvalid\tctrl_spread\tpeak_mib"
            )
            .unwrap();
            f.flush().unwrap();
            if do_warm {
                bench_panel(
                    "wikidata_train",
                    train,
                    &arms,
                    repeats,
                    false,
                    false,
                    &mut f,
                );
            }
            if do_cold {
                bench_panel("wikidata_train", train, &arms, repeats, true, false, &mut f);
            }
        }
        "dev2" => {
            let wiki = load_corpus(&corpora_dir.join("wikidata.bz2"), true);
            let train = &wiki[..TRAIN_SPLIT_BLOCKS];
            let arms = [
                Arm::CtrlOpenRuns,
                Arm::CtrlSegRuns,
                Arm::CtrlShiftDirK8,
                Arm::V2K4D2L1,
                Arm::V2K4D2L4,
                Arm::V2K8UnbalL1,
                Arm::V2K8D2L1,
                Arm::V2K8D2L4,
                Arm::V2K8D2L8,
                Arm::V2K16D2L1,
                Arm::V2K16D2L4,
                Arm::V2K16D2L8,
            ];
            let mut f = BufWriter::new(
                File::create(out_dir.join(format!("dev2_{tag}.tsv"))).expect("create dev2 tsv"),
            );
            writeln!(
                f,
                "corpus\tmode\tcache\tarm\tc_ms\te_ms\tce_ms\tce_min\tce_max\twall_ms\tratio_vs_ctrl\tzo\tvalid\tctrl_spread\tpeak_mib"
            )
            .unwrap();
            f.flush().unwrap();
            if do_warm {
                bench_panel(
                    "wikidata_train",
                    train,
                    &arms,
                    repeats,
                    false,
                    false,
                    &mut f,
                );
            }
            if do_cold {
                bench_panel("wikidata_train", train, &arms, repeats, true, false, &mut f);
            }
        }
        "dev3" => {
            let wiki = load_corpus(&corpora_dir.join("wikidata.bz2"), true);
            let train = &wiki[..TRAIN_SPLIT_BLOCKS];
            let arms = [
                Arm::CtrlOpenRuns,
                Arm::CtrlSegRuns,
                Arm::CtrlShiftDirK8,
                Arm::V2K8UnbalL1,
                Arm::V3K8D4R2L1,
                Arm::V3K8D4R2L4,
                Arm::V3K8D4R2L8,
                Arm::V3K8D2R2L4,
                Arm::V3K16D4R2L1,
                Arm::V3K16D4R2L4,
                Arm::V3K16D4R2L8,
                Arm::V3K16D2R2L4,
            ];
            let mut f = BufWriter::new(
                File::create(out_dir.join(format!("dev3_{tag}.tsv"))).expect("create dev3 tsv"),
            );
            writeln!(
                f,
                "corpus\tmode\tcache\tarm\tc_ms\te_ms\tce_ms\tce_min\tce_max\twall_ms\tratio_vs_ctrl\tzo\tvalid\tctrl_spread\tpeak_mib"
            )
            .unwrap();
            f.flush().unwrap();
            if do_warm {
                bench_panel(
                    "wikidata_train",
                    train,
                    &arms,
                    repeats,
                    false,
                    false,
                    &mut f,
                );
            }
            if do_cold {
                bench_panel("wikidata_train", train, &arms, repeats, true, false, &mut f);
            }
        }
        "confirm_e" => {
            // Rule A isolated consumer confirmation on 116 held-out Wikidata Open blocks:
            // Prebuild maps ONCE (exactness verified on 116/116 blocks), then run `repeats`
            // interleaved order-rotating rounds of `E` across shift-6 directory vs unbalanced
            // vs exact d=2 fixed-point deferred 1-miss/step move-pointer consumers (k=8 & k=16).
            let wiki = load_corpus(&corpora_dir.join("wikidata.bz2"), true);
            let heldout = &wiki[TRAIN_SPLIT_BLOCKS..];
            let kernels = Kernels::detect();

            let mut sdir_maps: Vec<ShiftDirMap8> = Vec::with_capacity(heldout.len());
            let mut k8_unbal_maps: Vec<FastMoveMap8> = Vec::with_capacity(heldout.len());
            let mut k8_d2_maps: Vec<FastMoveMap8> = Vec::with_capacity(heldout.len());
            let mut k16_d2_maps: Vec<FastMoveMap16> = Vec::with_capacity(heldout.len());

            let mut sq = SquareScratch::default();
            let mut v2sq = V2Scratch::default();
            let mut k8_d2_bytes = 0usize;
            let mut k16_d2_bytes = 0usize;
            let mut sdir_bytes = 0usize;

            for blk in heldout {
                sq.base.build_from_records(blk.runs.records(), blk.n);
                build_layer_u64_to_depth(&mut sq, 8);
                let mut sd = ShiftDirMap8::default();
                sd.build_from_layer(&sq.cur64);
                sdir_bytes += sd.src_start.len() * 4
                    + sd.img_start.len() * 4
                    + sd.words.len() * 8
                    + sd.dir.len() * 4;
                sdir_maps.push(sd);

                v2sq.base.build_from_records(blk.runs.records(), blk.n);
                build_v3_aos64(&mut v2sq, 8, 0, 0);
                let mut m8u = FastMoveMap8::default();
                m8u.build_zero_split(
                    &v2sq.cur64,
                    &v2sq.base,
                    blk.orig_ptr,
                    1,
                    false,
                    &mut v2sq.guards,
                );
                k8_unbal_maps.push(m8u);

                build_v3_aos64(&mut v2sq, 8, 2, 16);
                let mut m8d = FastMoveMap8::default();
                m8d.build_zero_split(
                    &v2sq.cur64,
                    &v2sq.base,
                    blk.orig_ptr,
                    DEFAULT_ANCHORS,
                    true,
                    &mut v2sq.guards,
                );
                k8_d2_bytes += m8d.bands.len() * std::mem::size_of::<MoveBand8>();
                k8_d2_maps.push(m8d);

                build_v3_aos128_k16(&mut v2sq, 2, 16);
                let mut m16d = FastMoveMap16::default();
                m16d.build_zero_split(
                    &v2sq.cur128,
                    &v2sq.base,
                    blk.orig_ptr,
                    DEFAULT_ANCHORS,
                    true,
                    &mut v2sq.guards,
                );
                k16_d2_bytes += m16d.bands.len()
                    * std::mem::size_of::<move_pointer_band_squaring::v2::MoveBand16>();
                k16_d2_maps.push(m16d);
            }

            let e_names = [
                "ctrl_shift_dir_k8",
                "v2_k8_unbal_1l",
                "v3_k8_d2_1l",
                "v3_k8_d2_4l",
                "v3_k8_d2_8l",
                "v3_k16_d2_1l",
                "v3_k16_d2_4l",
                "v3_k16_d2_8l",
                "ctrl_mibz2_open_ce_ref",
            ];
            let e_mb = [
                sdir_bytes as f64 / (1024.0 * 1024.0),
                k8_unbal_maps
                    .iter()
                    .map(|m| m.bands.len() * 16)
                    .sum::<usize>() as f64
                    / (1024.0 * 1024.0),
                k8_d2_bytes as f64 / (1024.0 * 1024.0),
                k8_d2_bytes as f64 / (1024.0 * 1024.0),
                k8_d2_bytes as f64 / (1024.0 * 1024.0),
                k16_d2_bytes as f64 / (1024.0 * 1024.0),
                k16_d2_bytes as f64 / (1024.0 * 1024.0),
                k16_d2_bytes as f64 / (1024.0 * 1024.0),
                0.0,
            ];

            let mut f = BufWriter::new(
                File::create(out_dir.join(format!("confirm_e_{tag}.tsv")))
                    .expect("create confirm_e tsv"),
            );
            writeln!(
                f,
                "corpus\tmode\tcache\tarm\te_ms\te_min\te_max\twall_ms\tratio_vs_shift_dir\tzo\tvalid\tctrl_spread\ttotal_map_mib"
            )
            .unwrap();
            f.flush().unwrap();

            let mut v2cs = V2ConsumerScratch::default();
            let mut open_inv = OpenCells::default();
            let mut out = Vec::with_capacity(950_000);

            let run_one = |idx: usize,
                           verify: bool,
                           v2cs: &mut V2ConsumerScratch,
                           open_inv: &mut OpenCells,
                           out: &mut Vec<u8>|
             -> (f64, f64) {
                let wt0 = Instant::now();
                let ct0 = thread_cpu_ns();
                for (bi, blk) in heldout.iter().enumerate() {
                    match idx {
                        0 => sdir_maps[bi].consume_1lane(blk.orig_ptr, out),
                        1 => consume_v3_8_1lane(&k8_unbal_maps[bi], out),
                        2 => consume_v3_8_1lane(&k8_d2_maps[bi], out),
                        3 => consume_v3_8_multilane::<4>(&k8_d2_maps[bi], v2cs, out),
                        4 => consume_v3_8_multilane::<8>(&k8_d2_maps[bi], v2cs, out),
                        5 => consume_v3_16_1lane(&k16_d2_maps[bi], out),
                        6 => consume_v3_16_multilane::<4>(&k16_d2_maps[bi], v2cs, out),
                        7 => consume_v3_16_multilane::<8>(&k16_d2_maps[bi], v2cs, out),
                        8 => {
                            assert!(open_inv.invert_runs(
                                &blk.runs,
                                blk.n,
                                blk.orig_ptr,
                                out,
                                kernels
                            ));
                        }
                        _ => unreachable!(),
                    }
                    if verify {
                        assert_eq!(
                            out, &blk.expected_bwt,
                            "confirm_e mismatch on {}",
                            e_names[idx]
                        );
                    }
                    black_box(out.len());
                }
                let cpu_ms = (thread_cpu_ns() - ct0) as f64 * 1e-6;
                let wall_ms = wt0.elapsed().as_secs_f64() * 1e3;
                (cpu_ms, wall_ms)
            };

            // Verify 100% exactness on 116/116 held-out blocks across all 9 arms!
            for idx in 0..e_names.len() {
                let _ = run_one(idx, true, &mut v2cs, &mut open_inv, &mut out);
            }

            let mut cold_buf = if do_cold {
                vec![0u8; COLD_FLUSH_BYTES]
            } else {
                Vec::new()
            };
            for &cold in &[false, true] {
                if (cold && !do_cold) || (!cold && !do_warm) {
                    continue;
                }
                let clabel = if cold { "COLD_64M" } else { "WARM" };
                let na = e_names.len();
                let mut csamp = vec![Vec::with_capacity(repeats); na];
                let mut wsamp = vec![Vec::with_capacity(repeats); na];
                for r in 0..repeats {
                    for j in 0..na {
                        let idx = (r + j) % na;
                        if cold {
                            flush_cold(&mut cold_buf);
                        }
                        let (cm, wm) = run_one(idx, false, &mut v2cs, &mut open_inv, &mut out);
                        csamp[idx].push(cm);
                        wsamp[idx].push(wm);
                    }
                }
                let mut ctrl_v = csamp[0].clone();
                let ctrl_med = median(&mut ctrl_v);
                let ctrl_min = ctrl_v[0];
                let ctrl_max = ctrl_v[ctrl_v.len() - 1];
                let ctrl_spread = if ctrl_min > 0.0 {
                    ctrl_max / ctrl_min
                } else {
                    f64::INFINITY
                };
                let valid = if ctrl_spread <= 1.25 { "VALID" } else { "VOID" };
                for idx in 0..na {
                    let mut cv = csamp[idx].clone();
                    let mut wv = wsamp[idx].clone();
                    let med = median(&mut cv);
                    let mn = cv[0];
                    let mx = cv[cv.len() - 1];
                    let wm = median(&mut wv);
                    let zo = if idx == 0 {
                        "CTRL"
                    } else if mx < ctrl_min {
                        "FAST"
                    } else if mn > ctrl_max {
                        "SLOW"
                    } else {
                        "OVLP"
                    };
                    let line = format!(
                        "wikidata_heldout\tE_ONLY\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.3}\t{}\t{}\t{:.3}\t{:.2}",
                        clabel,
                        e_names[idx],
                        med,
                        mn,
                        mx,
                        wm,
                        med / ctrl_med,
                        zo,
                        valid,
                        ctrl_spread,
                        e_mb[idx],
                    );
                    println!("{line}");
                    writeln!(f, "{line}").unwrap();
                    f.flush().unwrap();
                }
            }
        }
        "confirm_paid" => {
            let wiki = load_corpus(&corpora_dir.join("wikidata.bz2"), true);
            let heldout = &wiki[TRAIN_SPLIT_BLOCKS..];
            let arms = [
                Arm::CtrlOpenRuns,
                Arm::CtrlSegRuns,
                Arm::CtrlShiftDirK8,
                Arm::V2K8UnbalL1,
                Arm::V3K8D4R2L4,
            ];
            let mut f = BufWriter::new(
                File::create(out_dir.join(format!("confirm_paid_{tag}.tsv")))
                    .expect("create confirm_paid tsv"),
            );
            writeln!(
                f,
                "corpus\tmode\tcache\tarm\tc_ms\te_ms\tce_ms\tce_min\tce_max\twall_ms\tratio_vs_ctrl\tzo\tvalid\tctrl_spread\tpeak_mib"
            )
            .unwrap();
            f.flush().unwrap();
            if do_warm {
                bench_panel(
                    "wikidata_heldout",
                    heldout,
                    &arms,
                    repeats,
                    false,
                    false,
                    &mut f,
                );
            }
            if do_cold {
                bench_panel(
                    "wikidata_heldout",
                    heldout,
                    &arms,
                    repeats,
                    true,
                    false,
                    &mut f,
                );
            }
            let mcer_arms = [Arm::CtrlOpenRuns, Arm::CtrlSegRuns, Arm::V3K8D4R2L4];
            if do_warm {
                bench_panel(
                    "wikidata_heldout",
                    heldout,
                    &mcer_arms,
                    repeats,
                    false,
                    true,
                    &mut f,
                );
            }
            if do_cold {
                bench_panel(
                    "wikidata_heldout",
                    heldout,
                    &mcer_arms,
                    repeats,
                    true,
                    true,
                    &mut f,
                );
            }
        }
        "confirm_dense" => {
            let docs = load_corpus(&corpora_dir.join("docs_md-base.bz2"), false);
            let src_rs = load_corpus(&corpora_dir.join("src_rs-base.bz2"), false);
            let repo_json = load_corpus(&corpora_dir.join("repo_json-base.bz2"), false);
            let guards = make_guard_corpora();
            let dense_arms = [Arm::CtrlSegRuns, Arm::CtrlOpenRuns, Arm::V3K8D4R2L4];
            let mut f = BufWriter::new(
                File::create(out_dir.join(format!("confirm_dense_{tag}.tsv")))
                    .expect("create confirm_dense tsv"),
            );
            writeln!(
                f,
                "corpus\tmode\tcache\tarm\tc_ms\te_ms\tce_ms\tce_min\tce_max\twall_ms\tratio_vs_ctrl\tzo\tvalid\tctrl_spread\tpeak_mib"
            )
            .unwrap();
            f.flush().unwrap();
            for (name, blks) in [
                ("docs_md", docs.as_slice()),
                ("src_rs", src_rs.as_slice()),
                ("repo_json", repo_json.as_slice()),
            ] {
                bench_panel(name, blks, &dense_arms, repeats, false, false, &mut f);
            }
            for (name, blks) in &guards {
                bench_panel(name, blks, &dense_arms, repeats, false, false, &mut f);
            }
        }
        "confirm" => {
            let wiki = load_corpus(&corpora_dir.join("wikidata.bz2"), true);
            let heldout = &wiki[TRAIN_SPLIT_BLOCKS..];
            let docs = load_corpus(&corpora_dir.join("docs_md-base.bz2"), false);
            let src_rs = load_corpus(&corpora_dir.join("src_rs-base.bz2"), false);
            let repo_json = load_corpus(&corpora_dir.join("repo_json-base.bz2"), false);
            let guards = make_guard_corpora();

            let arms = [
                Arm::CtrlOpenRuns,
                Arm::CtrlSegRuns,
                Arm::CtrlShiftDirK8,
                Arm::V2K8UnbalL1,
                Arm::V3K8D4R2L4,
                Arm::V3K8D2R2L4,
                Arm::V3K16D4R2L4,
                Arm::V3K16D2R2L4,
            ];
            let mut f = BufWriter::new(
                File::create(out_dir.join(format!("confirm_{tag}.tsv")))
                    .expect("create confirm tsv"),
            );
            writeln!(
                f,
                "corpus\tmode\tcache\tarm\tc_ms\te_ms\tce_ms\tce_min\tce_max\twall_ms\tratio_vs_ctrl\tzo\tvalid\tctrl_spread\tpeak_mib"
            )
            .unwrap();
            f.flush().unwrap();

            // Primary held-out Wikidata: CE + MCER, WARM + COLD_64M
            if do_warm {
                bench_panel(
                    "wikidata_heldout",
                    heldout,
                    &arms,
                    repeats,
                    false,
                    false,
                    &mut f,
                );
            }
            if do_cold {
                bench_panel(
                    "wikidata_heldout",
                    heldout,
                    &arms,
                    repeats,
                    true,
                    false,
                    &mut f,
                );
            }
            let mcer_arms = [
                Arm::CtrlOpenRuns,
                Arm::CtrlSegRuns,
                Arm::V3K8D4R2L4,
                Arm::V3K16D4R2L4,
            ];
            if do_warm {
                bench_panel(
                    "wikidata_heldout",
                    heldout,
                    &mcer_arms,
                    repeats,
                    false,
                    true,
                    &mut f,
                );
            }
            if do_cold {
                bench_panel(
                    "wikidata_heldout",
                    heldout,
                    &mcer_arms,
                    repeats,
                    true,
                    true,
                    &mut f,
                );
            }

            // Dense corpora + synthetic guards: exactness + timing check
            let dense_arms = [Arm::CtrlSegRuns, Arm::CtrlOpenRuns, Arm::V3K8D4R2L4];
            if do_warm {
                for (name, blks) in [
                    ("docs_md", docs.as_slice()),
                    ("src_rs", src_rs.as_slice()),
                    ("repo_json", repo_json.as_slice()),
                ] {
                    bench_panel(name, blks, &dense_arms, repeats, false, false, &mut f);
                }
                for (name, blks) in &guards {
                    bench_panel(name, blks, &dense_arms, repeats, false, false, &mut f);
                }
            }
        }
        other => panic!("unknown stage: {other}"),
    }
}
