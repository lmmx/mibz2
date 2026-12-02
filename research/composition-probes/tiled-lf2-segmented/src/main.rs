#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

use mibz2::bwt::Segmented;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use std::fs::{self, File};
use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Instant;
use tiled_lf2_segmented::{
    build_lf1_safe, build_sentinel_cmov, build_sentinel_indep, build_tiled16_cmov,
    build_v6b_branched, consume_lf1_room_fused, consume_lf2_fast, consume_lf2_room_fused,
    consume_v6b_8lane_separate_rle_crc, run_reference_oracle, run_ship_seg_rle_crc, BuildScratch,
    LfTable, ProbeError, RoomConsumerScratch, SEGMENTS_DEFAULT,
};

const COLD_FLUSH_BYTES: usize = 64 * 1024 * 1024;
const TRAIN_SPLIT_BLOCKS: usize = 117;

struct LoadedBlock {
    ll: Vec<u8>,
    counts: [u32; 256],
    orig_ptr: usize,
    expected_out: Vec<u8>,
    expected_crc: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arm {
    C0ShipSeg,
    C1SafeLf1_32l,
    C1bSafeLf1_16l,
    C2V6b8lSep,
    V1SentH32_32l,
    V2SentH42_32l,
    V3SentH16_32l,
    V3SentH24_32l,
    V3SentH32_16l,
    V3Tiled16_32l,
    V4aIndepH42_16l,
    V4bIndepH42_12l,
    V4cIndepH42_8l,
    V4dIndepH32_12l,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::C0ShipSeg => "c0_ship_seg_rle_crc",
            Arm::C1SafeLf1_32l => "c1_safe_lf1_32l_fused",
            Arm::C1bSafeLf1_16l => "c1b_safe_lf1_16l_fused",
            Arm::C2V6b8lSep => "c2_v6b_8l_sep_rle_crc",
            Arm::V1SentH32_32l => "v1_sent_h32_32l_fused",
            Arm::V2SentH42_32l => "v2_sent_h42_32l_fused",
            Arm::V3SentH16_32l => "v3_sent_h16_32l_fused",
            Arm::V3SentH24_32l => "v3_sent_h24_32l_fused",
            Arm::V3SentH32_16l => "v3_sent_h32_16l_fused",
            Arm::V3Tiled16_32l => "v3_tiled16_32l_fused",
            Arm::V4aIndepH42_16l => "v4a_indep_h42_16l_fast",
            Arm::V4bIndepH42_12l => "v4b_indep_h42_12l_fast",
            Arm::V4cIndepH42_8l => "v4c_indep_h42_8l_fast",
            Arm::V4dIndepH32_12l => "v4d_indep_h32_12l_fast",
        }
    }

    fn all() -> &'static [Arm] {
        &[
            Arm::C0ShipSeg,
            Arm::C1SafeLf1_32l,
            Arm::C1bSafeLf1_16l,
            Arm::C2V6b8lSep,
            Arm::V1SentH32_32l,
            Arm::V2SentH42_32l,
            Arm::V3SentH16_32l,
            Arm::V3SentH24_32l,
            Arm::V3SentH32_16l,
            Arm::V3Tiled16_32l,
            Arm::V4aIndepH42_16l,
            Arm::V4bIndepH42_12l,
            Arm::V4cIndepH42_8l,
            Arm::V4dIndepH32_12l,
        ]
    }

    fn from_name(s: &str) -> Option<Arm> {
        Arm::all().iter().copied().find(|a| a.name() == s)
    }
}

struct ArmState {
    seg: Segmented,
    raw_buf: Vec<u8>,
    out_buf: Vec<u8>,
    rep: LfTable,
    bscratch: BuildScratch,
    cscratch: RoomConsumerScratch,
}

impl Default for ArmState {
    fn default() -> Self {
        Self {
            seg: Segmented::default(),
            raw_buf: Vec::with_capacity(900_000),
            out_buf: Vec::with_capacity(950_000),
            rep: LfTable::default(),
            bscratch: BuildScratch::default(),
            cscratch: RoomConsumerScratch::default(),
        }
    }
}

fn thread_cpu_ns() -> u64 {
    let s = fs::read_to_string("/proc/thread-self/schedstat").expect("read schedstat");
    s.split_whitespace()
        .next()
        .expect("schedstat field 0")
        .parse::<u64>()
        .expect("parse schedstat ns")
}

fn read_vm_hwm_kib() -> u64 {
    let Ok(s) = fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            if let Some(tok) = rest.split_whitespace().next() {
                if let Ok(v) = tok.parse::<u64>() {
                    return v;
                }
            }
        }
    }
    0
}

fn flush_caches(buf: &mut [u8]) {
    let mut acc = 0u64;
    let mut i = 0usize;
    while i < buf.len() {
        buf[i] = buf[i].wrapping_add(1);
        acc = acc.wrapping_add(u64::from(buf[i]));
        i += 64;
    }
    black_box(acc);
}

fn run_arm_block(
    arm: Arm,
    blk: &LoadedBlock,
    st: &mut ArmState,
    kernels: Kernels,
) -> Result<(u32, u64, u64), ProbeError> {
    match arm {
        Arm::C0ShipSeg => {
            let t0 = Instant::now();
            let crc = run_ship_seg_rle_crc(
                &mut st.seg,
                &blk.ll,
                &blk.counts,
                blk.orig_ptr,
                &mut st.raw_buf,
                &mut st.out_buf,
                kernels,
            )?;
            let dt = t0.elapsed().as_nanos() as u64;
            Ok((crc, 0, dt))
        }
        Arm::C1SafeLf1_32l => {
            let t0 = Instant::now();
            build_lf1_safe(
                &blk.ll,
                &blk.counts,
                blk.orig_ptr,
                SEGMENTS_DEFAULT,
                &mut st.rep,
                &mut st.bscratch,
            )?;
            let tc = t0.elapsed().as_nanos() as u64;
            let t1 = Instant::now();
            let crc = consume_lf1_room_fused::<32>(
                &st.rep,
                &mut st.cscratch,
                &mut st.out_buf,
                kernels,
            )?;
            let te = t1.elapsed().as_nanos() as u64;
            Ok((crc, tc, te))
        }
        Arm::C1bSafeLf1_16l => {
            let t0 = Instant::now();
            build_lf1_safe(
                &blk.ll,
                &blk.counts,
                blk.orig_ptr,
                SEGMENTS_DEFAULT,
                &mut st.rep,
                &mut st.bscratch,
            )?;
            let tc = t0.elapsed().as_nanos() as u64;
            let t1 = Instant::now();
            let crc = consume_lf1_room_fused::<16>(
                &st.rep,
                &mut st.cscratch,
                &mut st.out_buf,
                kernels,
            )?;
            let te = t1.elapsed().as_nanos() as u64;
            Ok((crc, tc, te))
        }
        Arm::C2V6b8lSep => {
            let t0 = Instant::now();
            build_v6b_branched(
                &blk.ll,
                &blk.counts,
                blk.orig_ptr,
                SEGMENTS_DEFAULT,
                &mut st.rep,
                &mut st.bscratch,
            )?;
            let tc = t0.elapsed().as_nanos() as u64;
            let t1 = Instant::now();
            let crc = consume_v6b_8lane_separate_rle_crc(
                &st.rep,
                &mut st.cscratch,
                &mut st.out_buf,
                kernels,
            )?;
            let te = t1.elapsed().as_nanos() as u64;
            Ok((crc, tc, te))
        }
        Arm::V1SentH32_32l => {
            let t0 = Instant::now();
            build_sentinel_cmov::<32>(
                &blk.ll,
                &blk.counts,
                blk.orig_ptr,
                SEGMENTS_DEFAULT,
                &mut st.rep,
                &mut st.bscratch,
            )?;
            let tc = t0.elapsed().as_nanos() as u64;
            let t1 = Instant::now();
            let crc = consume_lf2_room_fused::<32>(
                &st.rep,
                &mut st.cscratch,
                &mut st.out_buf,
                kernels,
            )?;
            let te = t1.elapsed().as_nanos() as u64;
            Ok((crc, tc, te))
        }
        Arm::V2SentH42_32l => {
            let t0 = Instant::now();
            build_sentinel_cmov::<42>(
                &blk.ll,
                &blk.counts,
                blk.orig_ptr,
                SEGMENTS_DEFAULT,
                &mut st.rep,
                &mut st.bscratch,
            )?;
            let tc = t0.elapsed().as_nanos() as u64;
            let t1 = Instant::now();
            let crc = consume_lf2_room_fused::<32>(
                &st.rep,
                &mut st.cscratch,
                &mut st.out_buf,
                kernels,
            )?;
            let te = t1.elapsed().as_nanos() as u64;
            Ok((crc, tc, te))
        }
        Arm::V3SentH16_32l => {
            let t0 = Instant::now();
            build_sentinel_cmov::<16>(
                &blk.ll,
                &blk.counts,
                blk.orig_ptr,
                SEGMENTS_DEFAULT,
                &mut st.rep,
                &mut st.bscratch,
            )?;
            let tc = t0.elapsed().as_nanos() as u64;
            let t1 = Instant::now();
            let crc = consume_lf2_room_fused::<32>(
                &st.rep,
                &mut st.cscratch,
                &mut st.out_buf,
                kernels,
            )?;
            let te = t1.elapsed().as_nanos() as u64;
            Ok((crc, tc, te))
        }
        Arm::V3SentH24_32l => {
            let t0 = Instant::now();
            build_sentinel_cmov::<24>(
                &blk.ll,
                &blk.counts,
                blk.orig_ptr,
                SEGMENTS_DEFAULT,
                &mut st.rep,
                &mut st.bscratch,
            )?;
            let tc = t0.elapsed().as_nanos() as u64;
            let t1 = Instant::now();
            let crc = consume_lf2_room_fused::<32>(
                &st.rep,
                &mut st.cscratch,
                &mut st.out_buf,
                kernels,
            )?;
            let te = t1.elapsed().as_nanos() as u64;
            Ok((crc, tc, te))
        }
        Arm::V3SentH32_16l => {
            let t0 = Instant::now();
            build_sentinel_cmov::<32>(
                &blk.ll,
                &blk.counts,
                blk.orig_ptr,
                SEGMENTS_DEFAULT,
                &mut st.rep,
                &mut st.bscratch,
            )?;
            let tc = t0.elapsed().as_nanos() as u64;
            let t1 = Instant::now();
            let crc = consume_lf2_room_fused::<16>(
                &st.rep,
                &mut st.cscratch,
                &mut st.out_buf,
                kernels,
            )?;
            let te = t1.elapsed().as_nanos() as u64;
            Ok((crc, tc, te))
        }
        Arm::V3Tiled16_32l => {
            let t0 = Instant::now();
            build_tiled16_cmov(
                &blk.ll,
                &blk.counts,
                blk.orig_ptr,
                SEGMENTS_DEFAULT,
                &mut st.rep,
                &mut st.bscratch,
            )?;
            let tc = t0.elapsed().as_nanos() as u64;
            let t1 = Instant::now();
            let crc = consume_lf2_room_fused::<32>(
                &st.rep,
                &mut st.cscratch,
                &mut st.out_buf,
                kernels,
            )?;
            let te = t1.elapsed().as_nanos() as u64;
            Ok((crc, tc, te))
        }
        Arm::V4aIndepH42_16l => {
            let t0 = Instant::now();
            build_sentinel_indep::<42>(
                &blk.ll,
                &blk.counts,
                blk.orig_ptr,
                SEGMENTS_DEFAULT,
                &mut st.rep,
                &mut st.bscratch,
            )?;
            let tc = t0.elapsed().as_nanos() as u64;
            let t1 = Instant::now();
            let crc = consume_lf2_fast::<16>(&st.rep, &mut st.cscratch, &mut st.out_buf, kernels)?;
            let te = t1.elapsed().as_nanos() as u64;
            Ok((crc, tc, te))
        }
        Arm::V4bIndepH42_12l => {
            let t0 = Instant::now();
            build_sentinel_indep::<42>(
                &blk.ll,
                &blk.counts,
                blk.orig_ptr,
                SEGMENTS_DEFAULT,
                &mut st.rep,
                &mut st.bscratch,
            )?;
            let tc = t0.elapsed().as_nanos() as u64;
            let t1 = Instant::now();
            let crc = consume_lf2_fast::<12>(&st.rep, &mut st.cscratch, &mut st.out_buf, kernels)?;
            let te = t1.elapsed().as_nanos() as u64;
            Ok((crc, tc, te))
        }
        Arm::V4cIndepH42_8l => {
            let t0 = Instant::now();
            build_sentinel_indep::<42>(
                &blk.ll,
                &blk.counts,
                blk.orig_ptr,
                SEGMENTS_DEFAULT,
                &mut st.rep,
                &mut st.bscratch,
            )?;
            let tc = t0.elapsed().as_nanos() as u64;
            let t1 = Instant::now();
            let crc = consume_lf2_fast::<8>(&st.rep, &mut st.cscratch, &mut st.out_buf, kernels)?;
            let te = t1.elapsed().as_nanos() as u64;
            Ok((crc, tc, te))
        }
        Arm::V4dIndepH32_12l => {
            let t0 = Instant::now();
            build_sentinel_indep::<32>(
                &blk.ll,
                &blk.counts,
                blk.orig_ptr,
                SEGMENTS_DEFAULT,
                &mut st.rep,
                &mut st.bscratch,
            )?;
            let tc = t0.elapsed().as_nanos() as u64;
            let t1 = Instant::now();
            let crc = consume_lf2_fast::<12>(&st.rep, &mut st.cscratch, &mut st.out_buf, kernels)?;
            let te = t1.elapsed().as_nanos() as u64;
            Ok((crc, tc, te))
        }
    }
}

fn load_corpus(path: &Path, open_only: bool) -> Vec<LoadedBlock> {
    let raw = fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut l_buf = Vec::new();
    let mut counts = [0u32; 256];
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
        let (expected_out, expected_crc) =
            run_reference_oracle(&l_buf, &counts, blk.orig_ptr as usize, kernels)
                .expect("reference oracle on valid bz2 block");
        assert_eq!(
            expected_crc, blk.crc,
            "reference oracle CRC mismatch vs bz2 block header"
        );
        blocks.push(LoadedBlock {
            ll: l_buf.clone(),
            counts,
            orig_ptr: blk.orig_ptr as usize,
            expected_out,
            expected_crc,
        });
        syms = blk.syms;
    }
    blocks
}

fn make_guard_corpora() -> Vec<(&'static str, Vec<LoadedBlock>)> {
    let kernels = Kernels::detect();
    let mut rng = 2026_1202_u64;
    let mut next_u64 = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let make_blk = |ll: Vec<u8>, orig_ptr: usize| -> LoadedBlock {
        let mut counts = [0u32; 256];
        for &b in &ll {
            counts[b as usize] += 1;
        }
        let (expected_out, expected_crc) =
            run_reference_oracle(&ll, &counts, orig_ptr, kernels).expect("guard oracle");
        LoadedBlock {
            ll,
            counts,
            orig_ptr,
            expected_out,
            expected_crc,
        }
    };

    // 1. guard_random: 4 blocks x 200 KiB uniform random 256-byte alphabet (bails to LF^1)
    let mut guard_random = Vec::new();
    for _ in 0..4 {
        let mut ll = Vec::with_capacity(200_000);
        for _ in 0..200_000 {
            ll.push((next_u64() & 0xFF) as u8);
        }
        // Avoid accidental unfinished trailing RLE1 by picking safe orig_ptr
        let mut op = 0;
        loop {
            let mut counts = [0u32; 256];
            for &b in &ll {
                counts[b as usize] += 1;
            }
            if run_reference_oracle(&ll, &counts, op, kernels).is_ok() {
                break;
            }
            op += 1;
        }
        guard_random.push(make_blk(ll, op));
    }

    // 2. guard_runs: 4 blocks x 400 KiB long RLE-safe runs (max run length 3 so valid RLE1)
    let mut guard_runs = Vec::new();
    for blk_i in 0..4usize {
        let mut ll = Vec::with_capacity(400_000);
        let mut cur = (blk_i * 17) as u8;
        while ll.len() < 400_000 {
            let run_len = (16 + (next_u64() % 128) as usize).min(400_000 - ll.len());
            for _ in 0..run_len {
                ll.push(cur);
            }
            cur = cur.wrapping_add(1 + (next_u64() % 5) as u8);
        }
        // Keep trailing byte non-4-run by trying op until valid
        let mut op = 17usize;
        loop {
            let mut counts = [0u32; 256];
            for &b in &ll {
                counts[b as usize] += 1;
            }
            if run_reference_oracle(&ll, &counts, op, kernels).is_ok() {
                break;
            }
            op += 1;
        }
        guard_runs.push(make_blk(ll, op));
    }

    // 3. guard_periodic: 4 blocks x 200 KiB short-period cyclic columns
    let mut guard_periodic = Vec::new();
    for p in [3usize, 5, 7, 11] {
        let pat: Vec<u8> = (0..p).map(|i| b'a' + (i as u8)).collect();
        let ll: Vec<u8> = (0..200_000).map(|i| pat[i % p]).collect();
        guard_periodic.push(make_blk(ll, 0));
    }

    // 4. guard_onebyte: 1 block of 100,000 identical bytes (100_000 % 5 == 0 -> valid RLE1!)
    let guard_onebyte = vec![make_blk(vec![b'Z'; 100_000], 0)];

    // 5. guard_runt: 16 tiny blocks (n = 1..200)
    let mut guard_runt = Vec::new();
    for &n in &[1usize, 2, 3, 5, 8, 13, 31, 63, 64, 65, 127, 199] {
        let ll: Vec<u8> = (0..n).map(|i| b'a' + ((i * 7 + 3) % 23) as u8).collect();
        guard_runt.push(make_blk(ll, n / 2));
    }

    vec![
        ("guard_random", guard_random),
        ("guard_runs", guard_runs),
        ("guard_periodic", guard_periodic),
        ("guard_onebyte", guard_onebyte),
        ("guard_runt", guard_runt),
    ]
}

fn run_verify_and_census(corpora: &[(&str, Vec<LoadedBlock>)], out_path: Option<&Path>) {
    let kernels = Kernels::detect();
    let mut writer: Option<BufWriter<File>> = out_path.map(|p| {
        if let Some(par) = p.parent() {
            fs::create_dir_all(par).expect("mkdir census parent");
        }
        BufWriter::new(File::create(p).expect("create census tsv"))
    });
    if let Some(w) = writer.as_mut() {
        writeln!(
            w,
            "corpus\tarm\tblocks\tn_bytes\tvisits\tvis_per_n\tpersistent_bytes\tpeak_scratch_bytes\tbailed_blocks\tavg_hot_cov"
        )
        .unwrap();
    }

    let mut total_checks = 0usize;
    for (cname, blocks) in corpora {
        let n_bytes: usize = blocks.iter().map(|b| b.ll.len()).sum();
        for &arm in Arm::all() {
            let mut st = ArmState::default();
            let mut visits = 0usize;
            let mut persist_sum = 0usize;
            let mut peak_scratch = 0usize;
            let mut bailed = 0usize;
            let mut hot_cov_sum = 0.0f64;

            for (bi, blk) in blocks.iter().enumerate() {
                let (crc, _, _) = run_arm_block(arm, blk, &mut st, kernels)
                    .unwrap_or_else(|e| panic!("FAIL {cname}/{}/blk{bi}: {e:?}", arm.name()));
                assert_eq!(
                    crc,
                    blk.expected_crc,
                    "CRC MISMATCH {cname}/{}/blk{bi}",
                    arm.name()
                );
                assert_eq!(
                    st.out_buf,
                    blk.expected_out,
                    "BYTE MISMATCH {cname}/{}/blk{bi}",
                    arm.name()
                );
                total_checks += 1;
                if arm == Arm::C0ShipSeg {
                    visits += blk.ll.len();
                    persist_sum += blk.ll.len() * 4;
                } else {
                    visits += st.cscratch.last_visits;
                    persist_sum += st.rep.persistent_bytes();
                    peak_scratch = peak_scratch
                        .max(st.bscratch.last_peak_scratch + st.cscratch.allocated_bytes());
                    if st.bscratch.last_bailed_guard {
                        bailed += 1;
                    }
                    hot_cov_sum += st.bscratch.last_hot_coverage;
                }
            }
            let vis_per_n = (visits as f64) / (n_bytes.max(1) as f64);
            let avg_cov = hot_cov_sum / (blocks.len().max(1) as f64);
            println!(
                "EXACT PASS {cname:<16} {:<24} blks={:<3} vis/n={:.4} persist={:.2}MB scratch={:.2}MiB bailed={} cov={:.3}",
                arm.name(),
                blocks.len(),
                vis_per_n,
                persist_sum as f64 / 1e6,
                peak_scratch as f64 / (1024.0 * 1024.0),
                bailed,
                avg_cov
            );
            if let Some(w) = writer.as_mut() {
                writeln!(
                    w,
                    "{cname}\t{}\t{}\t{n_bytes}\t{visits}\t{vis_per_n:.6}\t{persist_sum}\t{peak_scratch}\t{bailed}\t{avg_cov:.6}",
                    arm.name(),
                    blocks.len()
                )
                .unwrap();
            }
        }
    }
    println!("ALL EXACTNESS CHECKS PASSED: {total_checks} block-arm checks, 0 mismatches.");
}

fn run_bench_1t(
    corpora: &[(&str, Vec<LoadedBlock>, usize)],
    arms: &[Arm],
    rounds: usize,
    build_label: &str,
    cache_filter: &str,
    out_path: &Path,
) {
    let kernels = Kernels::detect();
    if let Some(par) = out_path.parent() {
        fs::create_dir_all(par).expect("mkdir bench parent");
    }
    let mut w = BufWriter::new(File::create(out_path).expect("create bench tsv"));
    writeln!(
        w,
        "build\tcache\tcorpus\tarm\tround\treps\tblocks\tn_bytes\tcpu_ns\twall_ns\tc_wall_ns\te_wall_ns\tchecksum\tvm_hwm_kib"
    )
    .unwrap();

    let mut flush_buf = vec![0u8; COLD_FLUSH_BYTES];
    let mut states: Vec<ArmState> = arms.iter().map(|_| ArmState::default()).collect();

    let modes: &[(&str, bool)] = match cache_filter {
        "WARM" => &[("WARM", false)],
        "COLD_64M" => &[("COLD_64M", true)],
        _ => &[("WARM", false), ("COLD_64M", true)],
    };

    for &(cache_mode, do_flush) in modes {
        for (cname, blocks, reps) in corpora {
            let n_bytes: usize = blocks.iter().map(|b| b.ll.len()).sum::<usize>() * (*reps);
            for (ai, &arm) in arms.iter().enumerate() {
                let st = &mut states[ai];
                for blk in blocks {
                    let (crc, _, _) = run_arm_block(arm, blk, st, kernels).expect("warmup");
                    assert_eq!(crc, blk.expected_crc);
                }
            }
            for round in 0..rounds {
                for slot in 0..arms.len() {
                    let ai = (slot + round) % arms.len();
                    let arm = arms[ai];
                    let st = &mut states[ai];
                    if do_flush {
                        flush_caches(&mut flush_buf);
                    }
                    let c0 = thread_cpu_ns();
                    let w0 = Instant::now();
                    let mut c_wall = 0u64;
                    let mut e_wall = 0u64;
                    let mut chk = 0u32;
                    for _ in 0..*reps {
                        for blk in blocks {
                            let (crc, tc, te) =
                                run_arm_block(arm, blk, st, kernels).expect("bench");
                            chk ^= crc;
                            c_wall += tc;
                            e_wall += te;
                            black_box(st.out_buf.len());
                        }
                    }
                    let wall_ns = w0.elapsed().as_nanos() as u64;
                    let cpu_ns = thread_cpu_ns().saturating_sub(c0);
                    let hwm = read_vm_hwm_kib();
                    writeln!(
                        w,
                        "{build_label}\t{cache_mode}\t{cname}\t{}\t{round}\t{reps}\t{}\t{n_bytes}\t{cpu_ns}\t{wall_ns}\t{c_wall}\t{e_wall}\t{chk:08x}\t{hwm}",
                        arm.name(),
                        blocks.len()
                    )
                    .unwrap();
                }
            }
            w.flush().unwrap();
            println!(
                "bench 1T done: {build_label} {cache_mode} {cname} ({rounds} rounds x {reps} reps)"
            );
        }
    }
}

fn run_bench_2t(
    corpora: &[(&str, Vec<LoadedBlock>, usize)],
    arms: &[Arm],
    rounds: usize,
    build_label: &str,
    out_path: &Path,
) {
    let kernels = Kernels::detect();
    if let Some(par) = out_path.parent() {
        fs::create_dir_all(par).expect("mkdir bench2t parent");
    }
    let mut w = BufWriter::new(File::create(out_path).expect("create bench2t tsv"));
    writeln!(
        w,
        "build\tcorpus\tarm\tround\treps\tn_bytes_total\twall_ns\tsum_cpu_ns\tt0_cpu_ns\tt1_cpu_ns\tchecksum\tvm_hwm_kib"
    )
    .unwrap();

    for (cname, blocks, reps) in corpora {
        let blocks_arc: Arc<Vec<LoadedBlock>> = Arc::new(
            blocks
                .iter()
                .map(|b| LoadedBlock {
                    ll: b.ll.clone(),
                    counts: b.counts,
                    orig_ptr: b.orig_ptr,
                    expected_out: Vec::new(),
                    expected_crc: b.expected_crc,
                })
                .collect(),
        );
        let n_bytes_total = blocks.iter().map(|b| b.ll.len()).sum::<usize>() * (*reps) * 2;
        for round in 0..rounds {
            for slot in 0..arms.len() {
                let ai = (slot + round) % arms.len();
                let arm = arms[ai];
                let barrier = Arc::new(Barrier::new(2));
                let mut handles = Vec::with_capacity(2);
                for _tid in 0..2 {
                    let b_arc = Arc::clone(&blocks_arc);
                    let bar = Arc::clone(&barrier);
                    let rep_cnt = *reps;
                    handles.push(thread::spawn(move || {
                        let mut st = ArmState::default();
                        for blk in b_arc.iter() {
                            let (crc, _, _) =
                                run_arm_block(arm, blk, &mut st, kernels).expect("2t warm");
                            assert_eq!(crc, blk.expected_crc);
                        }
                        bar.wait();
                        let t0 = Instant::now();
                        let c0 = thread_cpu_ns();
                        let mut chk = 0u32;
                        for _ in 0..rep_cnt {
                            for blk in b_arc.iter() {
                                let (crc, _, _) =
                                    run_arm_block(arm, blk, &mut st, kernels).expect("2t run");
                                chk ^= crc;
                                black_box(st.out_buf.len());
                            }
                        }
                        let cpu = thread_cpu_ns().saturating_sub(c0);
                        let wall = t0.elapsed().as_nanos() as u64;
                        (wall, cpu, chk)
                    }));
                }
                let r0 = handles.remove(0).join().expect("join t0");
                let r1 = handles.remove(0).join().expect("join t1");
                let wall_ns = r0.0.max(r1.0);
                let sum_cpu = r0.1 + r1.1;
                let hwm = read_vm_hwm_kib();
                writeln!(
                    w,
                    "{build_label}\t{cname}\t{}\t{round}\t{reps}\t{n_bytes_total}\t{wall_ns}\t{sum_cpu}\t{}\t{}\t{:08x}\t{hwm}",
                    arm.name(),
                    r0.1,
                    r1.1,
                    r0.2 ^ r1.2
                )
                .unwrap();
            }
        }
        w.flush().unwrap();
        println!("bench 2T done: {build_label} {cname} ({rounds} rounds x {reps} reps)");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut mode = "verify".to_string();
    let mut corpora_dir = PathBuf::from("/tmp/tiled-lf2-corpora");
    let mut out_path = PathBuf::from("data/out.tsv");
    let mut build_label = "default".to_string();
    let mut cache_filter = "BOTH".to_string();
    let mut corpus_filter: Option<String> = None;
    let mut rounds = 11usize;
    let mut dense_reps = 4usize;
    let mut arms_arg: Option<String> = None;
    let mut include_wiki = true;
    let mut include_guards = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--mode" => {
                i += 1;
                mode = args[i].clone();
            }
            "--corpora" => {
                i += 1;
                corpora_dir = PathBuf::from(&args[i]);
            }
            "--out" => {
                i += 1;
                out_path = PathBuf::from(&args[i]);
            }
            "--build" => {
                i += 1;
                build_label = args[i].clone();
            }
            "--cache" => {
                i += 1;
                cache_filter = args[i].clone();
            }
            "--corpus" => {
                i += 1;
                corpus_filter = Some(args[i].clone());
            }
            "--rounds" => {
                i += 1;
                rounds = args[i].parse().expect("parse rounds");
            }
            "--reps" => {
                i += 1;
                dense_reps = args[i].parse().expect("parse reps");
            }
            "--arms" => {
                i += 1;
                arms_arg = Some(args[i].clone());
            }
            "--no-wiki" => include_wiki = false,
            "--guards" => include_guards = true,
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    let arms: Vec<Arm> = match arms_arg {
        Some(s) => s
            .split(',')
            .map(|tok| Arm::from_name(tok.trim()).unwrap_or_else(|| panic!("unknown arm: {tok}")))
            .collect(),
        None => Arm::all().to_vec(),
    };

    let want_corpus = |name: &str| -> bool {
        match &corpus_filter {
            Some(f) => f.split(',').any(|tok| tok.trim() == name),
            None => true,
        }
    };

    let docs = if want_corpus("docs_md") || mode == "verify" {
        load_corpus(&corpora_dir.join("docs_md-base.bz2"), false)
    } else {
        Vec::new()
    };
    let src_rs = if want_corpus("src_rs") || mode == "verify" {
        load_corpus(&corpora_dir.join("src_rs-base.bz2"), false)
    } else {
        Vec::new()
    };
    let repo_json = if want_corpus("repo_json") || mode == "verify" {
        load_corpus(&corpora_dir.join("repo_json-base.bz2"), false)
    } else {
        Vec::new()
    };
    let wiki_held = if include_wiki && (want_corpus("wikidata_heldout") || mode == "verify") {
        let mut w = load_corpus(&corpora_dir.join("wikidata.bz2"), true);
        assert!(w.len() > TRAIN_SPLIT_BLOCKS);
        w.split_off(TRAIN_SPLIT_BLOCKS)
    } else {
        Vec::new()
    };

    match mode.as_str() {
        "verify" => {
            let mut all: Vec<(&str, Vec<LoadedBlock>)> = vec![
                ("docs_md", docs),
                ("src_rs", src_rs),
                ("repo_json", repo_json),
            ];
            if !wiki_held.is_empty() {
                all.push(("wikidata_heldout", wiki_held));
            }
            all.extend(make_guard_corpora());
            run_verify_and_census(&all, Some(&out_path));
        }
        "bench" => {
            let mut list: Vec<(&str, Vec<LoadedBlock>, usize)> = Vec::new();
            if !src_rs.is_empty() {
                list.push(("src_rs", src_rs, dense_reps));
            }
            if !repo_json.is_empty() {
                list.push(("repo_json", repo_json, dense_reps));
            }
            if !docs.is_empty() {
                list.push(("docs_md", docs, dense_reps));
            }
            if !wiki_held.is_empty() {
                list.push(("wikidata_heldout", wiki_held, 1));
            }
            if include_guards {
                for (gn, gb) in make_guard_corpora() {
                    if (gn == "guard_random" || gn == "guard_runs" || gn == "guard_periodic")
                        && want_corpus(gn)
                    {
                        list.push((gn, gb, 24));
                    }
                }
            }
            run_bench_1t(&list, &arms, rounds, &build_label, &cache_filter, &out_path);
        }
        "bench2t" => {
            let mut list: Vec<(&str, Vec<LoadedBlock>, usize)> = Vec::new();
            if !src_rs.is_empty() {
                list.push(("src_rs", src_rs, dense_reps));
            }
            if !repo_json.is_empty() {
                list.push(("repo_json", repo_json, dense_reps));
            }
            if !docs.is_empty() {
                list.push(("docs_md", docs, dense_reps));
            }
            run_bench_2t(&list, &arms, rounds, &build_label, &out_path);
        }
        other => panic!("unknown mode: {other}"),
    }
}
