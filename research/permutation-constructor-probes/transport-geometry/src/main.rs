//! CLI runner for `transport-geometry`:
//! `--stage census | dev | confirm | guards` with nanosecond thread CPU timing
//! (`/proc/thread-self/schedstat`, `#![forbid(unsafe_code)]`), wall time, `WARM` & `COLD_64M`,
//! order-rotating interleaved rounds, exact byte-for-byte verification, and TSV output.

#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

use mibz2::bwt::{build, walk, InverseBwt, OpenCells, Segmented, TVector};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::fs::{self, File};
use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use transport_geometry::constructors::{
    build_ctrl_fl_online, build_ref_2257_bwt, build_v1_adj2_direct, build_v2_adj3_fused,
    build_v3_adj4_layered, build_v4_weiner_runspace, build_v5_band_native, consume_v5_band_native,
    BandNativeMap, BuildScratch,
};
use transport_geometry::lf_transport::{
    build_ctrl_lf_online, build_v6_lf2_hot42, build_v6b_lf2_runopt, build_v7_lf3_hot,
    consume_lf_multilane, LfBuildScratch, LfConsumerScratch, OnlineLfUnified16, LF_LANES_4,
    LF_LANES_8,
};
use transport_geometry::{
    consume_online_1lane, consume_online_4lane, discover_pruned_weiner, eval_selection_census,
    run_global_depth_census, BlockData, DepthCensus, OnlineConsumerScratch, OnlineUnified16,
    ScoreMode, SelectionCensus, ROW_MASK_20,
};

const COLD_FLUSH_BYTES: usize = 64 * 1024 * 1024;
const TRAIN_SPLIT_BLOCKS: usize = 117;
const MIN_MULTILANE_N: usize = 2048;

struct LoadedBlock {
    blk: BlockData,
    expected: Vec<u8>,
}

fn load_corpus(path: &Path, open_only: bool) -> Vec<LoadedBlock> {
    let raw = fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];
    let mut tv = TVector::default();
    let mut blocks = Vec::new();

    while let Event::Block { symbols: blk, .. } =
        scanner.next(std::mem::take(&mut syms)).expect("scan block")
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
                syms = blk.syms;
                continue;
            }
        } else if n < 1024 {
            syms = blk.syms;
            continue;
        }
        let mut expected = Vec::with_capacity(n);
        build(&l_buf, &counts, &mut tv);
        walk(&tv, blk.orig_ptr, &mut expected);
        let bd = BlockData::from_l(l_buf.clone(), blk.orig_ptr as usize);
        blocks.push(LoadedBlock { blk: bd, expected });
        syms = blk.syms;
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
    let make_block = |l: Vec<u8>, orig_ptr: usize, tv: &mut TVector| -> LoadedBlock {
        let bd = BlockData::from_l(l, orig_ptr);
        let mut expected = Vec::with_capacity(bd.n);
        build(&bd.l, &bd.counts, tv);
        walk(tv, orig_ptr as u32, &mut expected);
        LoadedBlock { blk: bd, expected }
    };

    let mut g_rand = Vec::new();
    for _ in 0..8 {
        let n = 100_000usize;
        let l: Vec<u8> = (0..n).map(|_| (next_u64() & 0xFF) as u8).collect();
        let p = next_u64() as usize % n;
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
        let p = next_u64() as usize % n;
        g_runs.push(make_block(l, p, &mut tv));
    }

    let mut g_per = Vec::new();
    for i in 0..8 {
        let n = 100_000usize;
        let pat_len = 5 + i * 3;
        let pat: Vec<u8> = (0..pat_len)
            .map(|_| b'a' + (next_u64() % 12) as u8)
            .collect();
        let l: Vec<u8> = (0..n).map(|k| pat[k % pat_len]).collect();
        let p = next_u64() as usize % n;
        g_per.push(make_block(l, p, &mut tv));
    }

    vec![
        ("guard_random", g_rand),
        ("guard_runs", g_runs),
        ("guard_periodic", g_per),
    ]
}

fn thread_cpu_ns() -> u64 {
    let s = fs::read_to_string("/proc/thread-self/schedstat")
        .expect("read /proc/thread-self/schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

fn flush_caches(buf: &mut [u8], round: usize) {
    let tag = (round as u8).wrapping_mul(37).wrapping_add(11);
    let mut acc = 0u64;
    for chunk in buf.chunks_mut(64) {
        chunk[0] = chunk[0].wrapping_add(tag);
        acc = acc.wrapping_add(u64::from(chunk[0]));
    }
    black_box(acc);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arm {
    CtrlFl1Lane,
    CtrlFlOnline4,
    CtrlLfOnline4,
    CtrlLfOnline8,
    CtrlMibz2Seg,
    CtrlMibz2Open,
    V1Adj2Direct,
    V2Adj3Fused,
    V3Adj4Layered,
    V4Weiner6,
    V5BandNative8,
    V6Lf2Hot42_4,
    V6bLf2Runopt8,
    V7Lf3Hot8,
    Ref2257Bwt,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::CtrlFl1Lane => "ctrl_fl_1lane",
            Arm::CtrlFlOnline4 => "ctrl_fl_online_4lane",
            Arm::CtrlLfOnline4 => "ctrl_lf_online_4lane",
            Arm::CtrlLfOnline8 => "ctrl_lf_online_8lane",
            Arm::CtrlMibz2Seg => "ctrl_mibz2_segmented",
            Arm::CtrlMibz2Open => "ctrl_mibz2_open",
            Arm::V1Adj2Direct => "v1_adj2_direct",
            Arm::V2Adj3Fused => "v2_adj3_fused",
            Arm::V3Adj4Layered => "v3_adj4_layered",
            Arm::V4Weiner6 => "v4_weiner_k6",
            Arm::V5BandNative8 => "v5_band_native_k8",
            Arm::V6Lf2Hot42_4 => "v6_lf2_hot42_4lane",
            Arm::V6bLf2Runopt8 => "v6b_lf2_runopt_8lane",
            Arm::V7Lf3Hot8 => "v7_lf3_hot_8lane",
            Arm::Ref2257Bwt => "ref_2257_bwt",
        }
    }
}

#[derive(Clone, Debug, Default)]
struct RunSample {
    c_cpu_ms: f64,
    e_cpu_ms: f64,
    ce_cpu_ms: f64,
    ce_wall_ms: f64,
    persist_bytes: u64,
    peak_scratch_bytes: u64,
}

struct ArmState {
    rep: OnlineUnified16,
    cscratch: OnlineConsumerScratch,
    bscratch: BuildScratch,
    lf_rep: OnlineLfUnified16,
    lf_bscratch: LfBuildScratch,
    lf_cscratch: LfConsumerScratch,
    band_rep: BandNativeMap,
    seg: Segmented,
    open: OpenCells,
    out: Vec<u8>,
}

impl Default for ArmState {
    fn default() -> Self {
        Self {
            rep: OnlineUnified16::default(),
            cscratch: OnlineConsumerScratch::default(),
            bscratch: BuildScratch::default(),
            lf_rep: OnlineLfUnified16::default(),
            lf_bscratch: LfBuildScratch::default(),
            lf_cscratch: LfConsumerScratch::default(),
            band_rep: BandNativeMap::default(),
            seg: Segmented::default(),
            open: OpenCells::default(),
            out: Vec::with_capacity(950_000),
        }
    }
}

fn count_fl_visits(rep: &OnlineUnified16) -> u64 {
    let mut x = rep.orig_ptr;
    let mut p = 0usize;
    let mut visits = 0u64;
    let n = rep.n;
    while p < n {
        let e = rep.base[x];
        let slot = &rep.dict[((e >> 20) & 0x7FF) as usize];
        x = (e & ROW_MASK_20) as usize;
        p += slot.len as usize;
        visits += 1;
    }
    visits
}

fn count_lf_visits(rep: &OnlineLfUnified16) -> u64 {
    let mut y = rep.orig_ptr;
    let mut p = 0usize;
    let mut visits = 0u64;
    let n = rep.n;
    while p < n {
        let e = rep.base[y];
        let slot = &rep.dict[((e >> 20) & 0x7FF) as usize];
        y = (e & ROW_MASK_20) as usize;
        p += slot.len as usize;
        visits += 1;
    }
    visits
}

fn run_arm_once(arm: Arm, blocks: &[LoadedBlock], state: &mut ArmState, verify: bool) -> RunSample {
    let mut c_ns = 0u64;
    let mut e_ns = 0u64;
    let mut persist_sum = 0u64;
    let mut peak_scratch_max = 0u64;

    let wall_t0 = Instant::now();
    for lb in blocks {
        let blk = &lb.blk;
        match arm {
            Arm::CtrlMibz2Seg => {
                let t0 = thread_cpu_ns();
                state
                    .seg
                    .invert(&blk.l, &blk.counts, blk.orig_ptr as u32, &mut state.out);
                let dt = thread_cpu_ns() - t0;
                e_ns += dt;
                persist_sum += (blk.n * 4) as u64;
                peak_scratch_max = peak_scratch_max.max((blk.n * 5) as u64);
            }
            Arm::CtrlMibz2Open => {
                let t0 = thread_cpu_ns();
                state
                    .open
                    .invert(&blk.l, &blk.counts, blk.orig_ptr as u32, &mut state.out);
                let dt = thread_cpu_ns() - t0;
                e_ns += dt;
                persist_sum += (blk.r * 16) as u64;
                peak_scratch_max = peak_scratch_max.max((blk.r * 48) as u64);
            }
            Arm::V5BandNative8 => {
                let t0 = thread_cpu_ns();
                build_v5_band_native(
                    &blk.l,
                    &blk.counts,
                    blk.orig_ptr,
                    8,
                    4,
                    &mut state.bscratch,
                    &mut state.band_rep,
                );
                let t1 = thread_cpu_ns();
                let _ = consume_v5_band_native(&state.band_rep, &mut state.out);
                let t2 = thread_cpu_ns();
                c_ns += t1 - t0;
                e_ns += t2 - t1;
                persist_sum += state.band_rep.persistent_bytes() as u64;
                peak_scratch_max = peak_scratch_max.max(state.bscratch.last_peak_scratch as u64);
            }
            Arm::CtrlLfOnline4
            | Arm::CtrlLfOnline8
            | Arm::V6Lf2Hot42_4
            | Arm::V6bLf2Runopt8
            | Arm::V7Lf3Hot8 => {
                let t0 = thread_cpu_ns();
                match arm {
                    Arm::CtrlLfOnline4 => {
                        build_ctrl_lf_online(
                            &blk.l,
                            &blk.counts,
                            blk.orig_ptr,
                            LF_LANES_4,
                            &mut state.lf_rep,
                            MIN_MULTILANE_N,
                        );
                    }
                    Arm::CtrlLfOnline8 => {
                        build_ctrl_lf_online(
                            &blk.l,
                            &blk.counts,
                            blk.orig_ptr,
                            LF_LANES_8,
                            &mut state.lf_rep,
                            MIN_MULTILANE_N,
                        );
                    }
                    Arm::V6Lf2Hot42_4 => {
                        build_v6_lf2_hot42(
                            &blk.l,
                            &blk.counts,
                            blk.orig_ptr,
                            LF_LANES_4,
                            &mut state.lf_bscratch,
                            &mut state.lf_rep,
                            MIN_MULTILANE_N,
                        );
                    }
                    Arm::V6bLf2Runopt8 => {
                        build_v6b_lf2_runopt(
                            &blk.l,
                            &blk.counts,
                            blk.orig_ptr,
                            LF_LANES_8,
                            &mut state.lf_bscratch,
                            &mut state.lf_rep,
                            MIN_MULTILANE_N,
                        );
                    }
                    Arm::V7Lf3Hot8 => {
                        build_v7_lf3_hot(
                            &blk.l,
                            &blk.counts,
                            blk.orig_ptr,
                            LF_LANES_8,
                            &mut state.lf_bscratch,
                            &mut state.lf_rep,
                            MIN_MULTILANE_N,
                        );
                    }
                    _ => unreachable!(),
                }
                let t1 = thread_cpu_ns();
                match arm {
                    Arm::CtrlLfOnline4 | Arm::V6Lf2Hot42_4 => {
                        consume_lf_multilane::<4>(
                            &state.lf_rep,
                            &mut state.lf_cscratch,
                            &mut state.out,
                        );
                    }
                    Arm::CtrlLfOnline8 | Arm::V6bLf2Runopt8 | Arm::V7Lf3Hot8 => {
                        consume_lf_multilane::<8>(
                            &state.lf_rep,
                            &mut state.lf_cscratch,
                            &mut state.out,
                        );
                    }
                    _ => unreachable!(),
                }
                let t2 = thread_cpu_ns();
                c_ns += t1 - t0;
                e_ns += t2 - t1;
                persist_sum += state.lf_rep.persistent_bytes() as u64;
                let scr = match arm {
                    Arm::CtrlLfOnline4 | Arm::CtrlLfOnline8 => state.lf_cscratch.allocated_bytes(),
                    _ => state.lf_bscratch.last_peak_scratch + state.lf_cscratch.allocated_bytes(),
                };
                peak_scratch_max = peak_scratch_max.max(scr as u64);
            }
            _ => {
                let t0 = thread_cpu_ns();
                match arm {
                    Arm::CtrlFl1Lane => {
                        build_ctrl_fl_online(
                            &blk.l,
                            &blk.counts,
                            blk.orig_ptr,
                            &mut state.rep,
                            usize::MAX,
                        );
                    }
                    Arm::CtrlFlOnline4 => {
                        build_ctrl_fl_online(
                            &blk.l,
                            &blk.counts,
                            blk.orig_ptr,
                            &mut state.rep,
                            MIN_MULTILANE_N,
                        );
                    }
                    Arm::V1Adj2Direct => {
                        build_v1_adj2_direct(
                            &blk.l,
                            &blk.counts,
                            blk.orig_ptr,
                            4,
                            &mut state.bscratch,
                            &mut state.rep,
                            MIN_MULTILANE_N,
                        );
                    }
                    Arm::V2Adj3Fused => {
                        build_v2_adj3_fused(
                            &blk.l,
                            &blk.counts,
                            blk.orig_ptr,
                            4,
                            32,
                            &mut state.bscratch,
                            &mut state.rep,
                            MIN_MULTILANE_N,
                        );
                    }
                    Arm::V3Adj4Layered => {
                        build_v3_adj4_layered(
                            &blk.l,
                            &blk.counts,
                            blk.orig_ptr,
                            4,
                            4,
                            32,
                            &mut state.bscratch,
                            &mut state.rep,
                            MIN_MULTILANE_N,
                        );
                    }
                    Arm::V4Weiner6 => {
                        build_v4_weiner_runspace(
                            &blk.l,
                            &blk.counts,
                            blk.orig_ptr,
                            6,
                            4,
                            &mut state.bscratch,
                            &mut state.rep,
                            MIN_MULTILANE_N,
                        );
                    }
                    Arm::Ref2257Bwt => {
                        build_ref_2257_bwt(
                            &blk.l,
                            &blk.counts,
                            blk.orig_ptr,
                            15,
                            4,
                            &mut state.rep,
                            MIN_MULTILANE_N,
                        );
                    }
                    _ => unreachable!(),
                }
                let t1 = thread_cpu_ns();
                if arm == Arm::CtrlFl1Lane {
                    consume_online_1lane(&state.rep, &mut state.out);
                } else {
                    consume_online_4lane(&state.rep, &mut state.cscratch, &mut state.out);
                }
                let t2 = thread_cpu_ns();
                c_ns += t1 - t0;
                e_ns += t2 - t1;
                persist_sum += state.rep.persistent_bytes() as u64;
                let scr = match arm {
                    Arm::CtrlFl1Lane => 0,
                    Arm::CtrlFlOnline4 => state.cscratch.allocated_bytes(),
                    Arm::Ref2257Bwt => blk.n * 10 + state.cscratch.allocated_bytes(),
                    _ => state.bscratch.last_peak_scratch + state.cscratch.allocated_bytes(),
                };
                peak_scratch_max = peak_scratch_max.max(scr as u64);
            }
        }
        if verify {
            assert_eq!(
                state.out,
                lb.expected,
                "EXACTNESS MISMATCH arm={} n={} orig_ptr={}",
                arm.name(),
                blk.n,
                blk.orig_ptr
            );
        }
        black_box(state.out.as_ptr());
    }
    let wall_ms = wall_t0.elapsed().as_secs_f64() * 1000.0;
    let c_ms = c_ns as f64 / 1e6;
    let e_ms = e_ns as f64 / 1e6;
    RunSample {
        c_cpu_ms: c_ms,
        e_cpu_ms: e_ms,
        ce_cpu_ms: c_ms + e_ms,
        ce_wall_ms: wall_ms,
        persist_bytes: persist_sum,
        peak_scratch_bytes: peak_scratch_max,
    }
}

fn median(xs: &[f64]) -> f64 {
    let mut v = xs.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn min_max_spread(xs: &[f64]) -> (f64, f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = 0.0f64;
    for &x in xs {
        lo = lo.min(x);
        hi = hi.max(x);
    }
    let sp = if lo > 0.0 { hi / lo } else { f64::INFINITY };
    (lo, hi, sp)
}

fn measure_exact_visits(arm: Arm, blocks: &[LoadedBlock]) -> u64 {
    let mut st = ArmState::default();
    let mut total = 0u64;
    for lb in blocks {
        let blk = &lb.blk;
        match arm {
            Arm::CtrlFl1Lane
            | Arm::CtrlFlOnline4
            | Arm::CtrlLfOnline4
            | Arm::CtrlLfOnline8
            | Arm::CtrlMibz2Seg => {
                total += blk.n as u64;
                continue;
            }
            Arm::CtrlMibz2Open => continue,
            Arm::V5BandNative8 => {
                build_v5_band_native(
                    &blk.l,
                    &blk.counts,
                    blk.orig_ptr,
                    8,
                    4,
                    &mut st.bscratch,
                    &mut st.band_rep,
                );
                total += consume_v5_band_native(&st.band_rep, &mut st.out);
                continue;
            }
            Arm::V6Lf2Hot42_4 | Arm::V6bLf2Runopt8 => {
                // Build with min_multilane_n=usize::MAX? No, v6 guards `n < min_multilane_n` to depth-1;
                // build normally with no sentinels by clearing STOP_BIT? Even simpler: pass `min_multilane_n=0`
                // and count on a fresh rep? No, `install_lf_sentinels` writes STOP_BIT!
                // Just count directly by simulating `v6` without sentinels:
                // Use `lf_rep` built with `build_v6_lf2_hot42(..., 0)`? Better: restore `orig_entries` temporarily!
                build_v6_lf2_hot42(
                    &blk.l,
                    &blk.counts,
                    blk.orig_ptr,
                    LF_LANES_4,
                    &mut st.lf_bscratch,
                    &mut st.lf_rep,
                    MIN_MULTILANE_N,
                );
                // Restore sentinel rows before counting 1-lane visits
                if st.lf_rep.use_multilane && st.lf_rep.suffix_period == 0 {
                    for x in 0..st.lf_rep.n {
                        let e = st.lf_rep.base[x];
                        if (e as i32) < 0 {
                            let j = (e & ROW_MASK_20) as usize;
                            st.lf_rep.base[x] = st.lf_rep.orig_entries[j];
                        }
                    }
                }
                total += count_lf_visits(&st.lf_rep);
                continue;
            }
            Arm::V7Lf3Hot8 => {
                build_v7_lf3_hot(
                    &blk.l,
                    &blk.counts,
                    blk.orig_ptr,
                    LF_LANES_8,
                    &mut st.lf_bscratch,
                    &mut st.lf_rep,
                    MIN_MULTILANE_N,
                );
                if st.lf_rep.use_multilane && st.lf_rep.suffix_period == 0 {
                    for x in 0..st.lf_rep.n {
                        let e = st.lf_rep.base[x];
                        if (e as i32) < 0 {
                            let j = (e & ROW_MASK_20) as usize;
                            st.lf_rep.base[x] = st.lf_rep.orig_entries[j];
                        }
                    }
                }
                total += count_lf_visits(&st.lf_rep);
                continue;
            }
            Arm::V1Adj2Direct => {
                build_v1_adj2_direct(
                    &blk.l,
                    &blk.counts,
                    blk.orig_ptr,
                    4,
                    &mut st.bscratch,
                    &mut st.rep,
                    usize::MAX,
                );
            }
            Arm::V2Adj3Fused => {
                build_v2_adj3_fused(
                    &blk.l,
                    &blk.counts,
                    blk.orig_ptr,
                    4,
                    32,
                    &mut st.bscratch,
                    &mut st.rep,
                    usize::MAX,
                );
            }
            Arm::V3Adj4Layered => {
                build_v3_adj4_layered(
                    &blk.l,
                    &blk.counts,
                    blk.orig_ptr,
                    4,
                    4,
                    32,
                    &mut st.bscratch,
                    &mut st.rep,
                    usize::MAX,
                );
            }
            Arm::V4Weiner6 => {
                build_v4_weiner_runspace(
                    &blk.l,
                    &blk.counts,
                    blk.orig_ptr,
                    6,
                    4,
                    &mut st.bscratch,
                    &mut st.rep,
                    usize::MAX,
                );
            }
            Arm::Ref2257Bwt => {
                build_ref_2257_bwt(
                    &blk.l,
                    &blk.counts,
                    blk.orig_ptr,
                    15,
                    4,
                    &mut st.rep,
                    usize::MAX,
                );
            }
        }
        total += count_fl_visits(&st.rep);
    }
    total
}

fn benchmark_corpus(
    corpus_name: &str,
    blocks: &[LoadedBlock],
    arms: &[Arm],
    rounds: usize,
    cold: bool,
    mut tsv_repeats: Option<&mut BufWriter<File>>,
    mut tsv_summary: Option<&mut BufWriter<File>>,
) {
    let total_n: u64 = blocks.iter().map(|b| b.blk.n as u64).sum();
    let total_r: u64 = blocks.iter().map(|b| b.blk.r as u64).sum();
    let cache_label = if cold { "COLD_64M" } else { "WARM" };

    let mut states: Vec<ArmState> = (0..arms.len()).map(|_| ArmState::default()).collect();
    let mut visits_by_arm = Vec::with_capacity(arms.len());
    for (ai, &arm) in arms.iter().enumerate() {
        let _ = run_arm_once(arm, blocks, &mut states[ai], true);
        visits_by_arm.push(measure_exact_visits(arm, blocks));
    }

    let mut flush_buf = if cold {
        vec![0u8; COLD_FLUSH_BYTES]
    } else {
        Vec::new()
    };

    let mut samples: Vec<Vec<RunSample>> = vec![Vec::with_capacity(rounds); arms.len()];
    for r in 0..rounds {
        for step in 0..arms.len() {
            let ai = (step + r) % arms.len();
            if cold {
                flush_caches(&mut flush_buf, r * arms.len() + step);
            }
            let s = run_arm_once(arms[ai], blocks, &mut states[ai], false);
            if let Some(ref mut w) = tsv_repeats {
                writeln!(
                    w,
                    "{corpus_name}\t{cache_label}\t{}\t{r}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}",
                    arms[ai].name(),
                    s.c_cpu_ms,
                    s.e_cpu_ms,
                    s.ce_cpu_ms,
                    s.ce_wall_ms,
                    s.persist_bytes,
                    s.peak_scratch_bytes,
                )
                .unwrap();
            }
            samples[ai].push(s);
        }
    }

    let ctrl_idx = arms
        .iter()
        .position(|&a| a == Arm::CtrlFlOnline4)
        .unwrap_or(0);
    let ctrl_ce_vals: Vec<f64> = samples[ctrl_idx].iter().map(|s| s.ce_cpu_ms).collect();
    let ctrl_ce_med = median(&ctrl_ce_vals);
    let (ctrl_lo, ctrl_hi, ctrl_spread) = min_max_spread(&ctrl_ce_vals);
    let valid_str = if ctrl_spread <= 1.25 { "VALID" } else { "VOID" };

    println!(
        "\n=== {corpus_name} [{cache_label}] ({} blks, {:.2} MB, r/n={:.4}) | ctrl spread={:.3} ({valid_str}) ===",
        blocks.len(),
        total_n as f64 / 1e6,
        total_r as f64 / total_n as f64,
        ctrl_spread
    );
    println!(
        "{:<22} | {:>7} | {:>7} | {:>8} | {:>17} | {:>7} | {:>5} | {:>6} | {:>7} | {:>7}",
        "arm", "C_ms", "E_ms", "CE_ms", "[min..max]", "vs_ctrl", "zo", "vis/n", "pers_MB", "pk_MiB"
    );

    for (ai, &arm) in arms.iter().enumerate() {
        let cs: Vec<f64> = samples[ai].iter().map(|s| s.c_cpu_ms).collect();
        let es: Vec<f64> = samples[ai].iter().map(|s| s.e_cpu_ms).collect();
        let ces: Vec<f64> = samples[ai].iter().map(|s| s.ce_cpu_ms).collect();
        let c_med = median(&cs);
        let e_med = median(&es);
        let ce_med = median(&ces);
        let (lo, hi, sp) = min_max_spread(&ces);
        let ratio = ce_med / ctrl_ce_med;
        let zo = if ai == ctrl_idx {
            "-"
        } else if hi < ctrl_lo {
            "FAST"
        } else if lo > ctrl_hi {
            "SLOW"
        } else {
            "OVLP"
        };
        let pers_mb = samples[ai][0].persist_bytes as f64 / 1e6;
        let pk_mib = samples[ai][0].peak_scratch_bytes as f64 / (1024.0 * 1024.0);
        let vis_ratio = visits_by_arm[ai] as f64 / total_n as f64;
        println!(
            "{:<22} | {:>7.2} | {:>7.2} | {:>8.2} | [{:>6.2}..{:>7.2}] | {:>6.3}x | {:>5} | {:>6.3} | {:>7.2} | {:>7.2}",
            arm.name(),
            c_med,
            e_med,
            ce_med,
            lo,
            hi,
            ratio,
            zo,
            vis_ratio,
            pers_mb,
            pk_mib,
        );
        if let Some(ref mut w) = tsv_summary {
            writeln!(
                w,
                "{corpus_name}\t{cache_label}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{:.4}\t{zo}\t{valid_str}\t{:.4}\t{:.3}\t{:.3}",
                arm.name(),
                c_med,
                e_med,
                ce_med,
                lo,
                hi,
                sp,
                ratio,
                vis_ratio,
                pers_mb,
                pk_mib,
            )
            .unwrap();
        }
    }
}

fn run_census_stage(corpora_dir: &Path) {
    let wiki_all = load_corpus(&corpora_dir.join("wikidata.bz2"), true);
    let wikidata_train20 = &wiki_all[..20.min(wiki_all.len())];
    let docs_md = load_corpus(&corpora_dir.join("docs_md-base.bz2"), false);
    let src_rs = load_corpus(&corpora_dir.join("src_rs-base.bz2"), false);
    let repo_json = load_corpus(&corpora_dir.join("repo_json-base.bz2"), false);

    for (name, blocks) in [
        ("wikidata_train20", wikidata_train20),
        ("docs_md", docs_md.as_slice()),
        ("src_rs", src_rs.as_slice()),
        ("repo_json", repo_json.as_slice()),
    ] {
        let total_n: u64 = blocks.iter().map(|b| b.blk.n as u64).sum();
        let total_r: u64 = blocks.iter().map(|b| b.blk.r as u64).sum();
        println!(
            "\n=== CENSUS: {name} ({} blks, n={total_n}, r={total_r}, r/n={:.4}) ===",
            blocks.len(),
            total_r as f64 / total_n as f64
        );
        let mut agg_depth: Vec<DepthCensus> = (1..=8)
            .map(|k| DepthCensus {
                k,
                ..Default::default()
            })
            .collect();
        for b in blocks {
            let res = run_global_depth_census(&b.blk, 8);
            for (a, r) in agg_depth.iter_mut().zip(res.iter()) {
                a.total_segs += r.total_segs;
                a.wide2_rows += r.wide2_rows;
                a.level_merge_steps += r.level_merge_steps;
                a.active_rows_t4 += r.active_rows_t4;
                a.active_segs_t4 += r.active_segs_t4;
            }
        }
        for d in &agg_depth {
            println!(
                "  k={} r_k={} r_k/n={:.3} mean_w={:.2}",
                d.k,
                d.total_segs,
                d.total_segs as f64 / total_n as f64,
                total_n as f64 / d.total_segs as f64
            );
        }
        let mut agg = SelectionCensus::default();
        for b in blocks {
            let wr = discover_pruned_weiner(&b.blk, 8, 4);
            let sc = eval_selection_census(&b.blk, &b.expected, &wr, 1792, 4, ScoreMode::GainOnly);
            agg.consumer_visits += sc.consumer_visits;
            agg.total_bytes_n += sc.total_bytes_n;
        }
        println!(
            "  k<=8 vis/n={:.4}",
            agg.consumer_visits as f64 / agg.total_bytes_n as f64
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut stage = "dev".to_string();
    let mut corpora_dir = PathBuf::from("/tmp/tg-corpora");
    let mut out_prefix: Option<PathBuf> = None;
    let mut rounds_override: Option<usize> = None;

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--stage" => {
                stage = args[i + 1].clone();
                i += 2;
            }
            "--corpora" => {
                corpora_dir = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--out" => {
                out_prefix = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--rounds" => {
                rounds_override = Some(args[i + 1].parse().expect("rounds"));
                i += 2;
            }
            other => panic!("unknown arg: {other}"),
        }
    }

    if stage == "census" {
        run_census_stage(&corpora_dir);
        return;
    }

    let (mut tsv_rep, mut tsv_sum) = if let Some(ref pref) = out_prefix {
        let rep_path = format!("{}_repeats.tsv", pref.display());
        let sum_path = format!("{}_summary.tsv", pref.display());
        let mut wr = BufWriter::new(File::create(rep_path).expect("create repeats tsv"));
        let mut ws = BufWriter::new(File::create(sum_path).expect("create summary tsv"));
        writeln!(
            wr,
            "corpus\tcache\tarm\tround\tc_cpu_ms\te_cpu_ms\tce_cpu_ms\tce_wall_ms\tpersist_bytes\tpeak_scratch_bytes"
        )
        .unwrap();
        writeln!(
            ws,
            "corpus\tcache\tarm\tc_med_ms\te_med_ms\tce_med_ms\tce_min_ms\tce_max_ms\tce_spread\tce_vs_ctrl\tzo_ctrl\tvalid\tvis_per_byte\tpersist_mb\tpeak_mib"
        )
        .unwrap();
        (Some(wr), Some(ws))
    } else {
        (None, None)
    };

    if stage == "guards" {
        let guards = make_guard_corpora();
        let rounds = rounds_override.unwrap_or(5);
        let arms = [
            Arm::CtrlFlOnline4,
            Arm::CtrlLfOnline8,
            Arm::CtrlMibz2Seg,
            Arm::V1Adj2Direct,
            Arm::V6bLf2Runopt8,
            Arm::V7Lf3Hot8,
            Arm::V4Weiner6,
        ];
        for (name, blks) in &guards {
            benchmark_corpus(
                name,
                blks,
                &arms,
                rounds,
                false,
                tsv_rep.as_mut(),
                tsv_sum.as_mut(),
            );
        }
        return;
    }

    let docs_md = load_corpus(&corpora_dir.join("docs_md-base.bz2"), false);
    let src_rs = load_corpus(&corpora_dir.join("src_rs-base.bz2"), false);
    let repo_json = load_corpus(&corpora_dir.join("repo_json-base.bz2"), false);
    let wiki_all = load_corpus(&corpora_dir.join("wikidata.bz2"), true);
    assert!(wiki_all.len() >= 233);

    if stage == "dev" {
        let rounds = rounds_override.unwrap_or(5);
        let wiki_train20 = &wiki_all[..20];
        let dense_arms = [
            Arm::CtrlFlOnline4,
            Arm::CtrlLfOnline4,
            Arm::CtrlLfOnline8,
            Arm::CtrlMibz2Seg,
            Arm::V1Adj2Direct,
            Arm::V6Lf2Hot42_4,
            Arm::V6bLf2Runopt8,
            Arm::V7Lf3Hot8,
        ];
        let wiki_arms = [
            Arm::CtrlFlOnline4,
            Arm::CtrlLfOnline8,
            Arm::CtrlMibz2Open,
            Arm::V1Adj2Direct,
            Arm::V6bLf2Runopt8,
            Arm::V7Lf3Hot8,
            Arm::V4Weiner6,
            Arm::V5BandNative8,
        ];
        for (name, blks) in [
            ("src_rs", src_rs.as_slice()),
            ("repo_json", repo_json.as_slice()),
            ("docs_md", docs_md.as_slice()),
        ] {
            benchmark_corpus(
                name,
                blks,
                &dense_arms,
                rounds,
                false,
                tsv_rep.as_mut(),
                tsv_sum.as_mut(),
            );
        }
        benchmark_corpus(
            "wikidata_train20",
            wiki_train20,
            &wiki_arms,
            rounds,
            false,
            tsv_rep.as_mut(),
            tsv_sum.as_mut(),
        );
    } else if stage == "confirm" {
        let rounds = rounds_override.unwrap_or(7);
        let wiki_heldout = &wiki_all[TRAIN_SPLIT_BLOCKS..233];
        let dense_arms = [
            Arm::CtrlFl1Lane,
            Arm::CtrlFlOnline4,
            Arm::CtrlLfOnline4,
            Arm::CtrlLfOnline8,
            Arm::CtrlMibz2Seg,
            Arm::V1Adj2Direct,
            Arm::V2Adj3Fused,
            Arm::V3Adj4Layered,
            Arm::V4Weiner6,
            Arm::V6Lf2Hot42_4,
            Arm::V6bLf2Runopt8,
            Arm::V7Lf3Hot8,
        ];
        let wiki_arms = [
            Arm::CtrlFlOnline4,
            Arm::CtrlLfOnline8,
            Arm::CtrlMibz2Open,
            Arm::V1Adj2Direct,
            Arm::V3Adj4Layered,
            Arm::V4Weiner6,
            Arm::V5BandNative8,
            Arm::V6bLf2Runopt8,
            Arm::V7Lf3Hot8,
        ];
        for cold in [false, true] {
            for (name, blks) in [
                ("src_rs", src_rs.as_slice()),
                ("repo_json", repo_json.as_slice()),
                ("docs_md", docs_md.as_slice()),
            ] {
                benchmark_corpus(
                    name,
                    blks,
                    &dense_arms,
                    rounds,
                    cold,
                    tsv_rep.as_mut(),
                    tsv_sum.as_mut(),
                );
            }
            benchmark_corpus(
                "wikidata_heldout",
                wiki_heldout,
                &wiki_arms,
                rounds,
                cold,
                tsv_rep.as_mut(),
                tsv_sum.as_mut(),
            );
        }
        // Single verified constructor reference round of `#2257` FL-chase on all 4 confirmation corpora
        println!("\n=== Reference #2257 FL-Chase Constructor (1 verified round, WARM) ===");
        for (name, blks) in [
            ("src_rs", src_rs.as_slice()),
            ("repo_json", repo_json.as_slice()),
            ("docs_md", docs_md.as_slice()),
            ("wikidata_heldout", wiki_heldout),
        ] {
            let mut st = ArmState::default();
            let s = run_arm_once(Arm::Ref2257Bwt, blks, &mut st, true);
            println!(
                "  {:<18} | ref_2257_bwt: C={:.2} ms, E={:.2} ms, CE={:.2} ms",
                name, s.c_cpu_ms, s.e_cpu_ms, s.ce_cpu_ms
            );
        }
    } else {
        panic!("unknown stage: {stage}");
    }
}
