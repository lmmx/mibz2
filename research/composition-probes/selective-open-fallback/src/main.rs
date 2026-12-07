//! CLI runner for `decoder-composition--selective-open-fallback`:
//! Stage 0 proofs & structural census, Q1 prebuilt oracle, Q2 paid online composition, and guards.

#![forbid(unsafe_code)]

use mibz2::bwt::{InverseBwt, OpenCells};
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{crc, mtf, rle, Kernels};
use selective_open_fallback::open_core::OpenCore;
use selective_open_fallback::{
    census_open_graph_block, construct_open_core, contract_v1_band_local, contract_v2_1pass,
    contract_v5_compact, emit_bounded_4lane, run_stage0_proof_verification, sample_anchors,
    BoundedSlabArena, OnlineContractScratch, OpenGraphCensus, Q1BlockGeom, UnifiedTop3OpenHybrid,
};
use std::fs::{self, File};
use std::hint::black_box;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const COLD_FLUSH_BYTES: usize = 64 * 1024 * 1024;

/// Read nanosecond thread CPU time from `/proc/thread-self/schedstat` field 0 (`#![forbid(unsafe_code)]`).
fn thread_cpu_ns() -> u64 {
    let s = fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    s.split_whitespace()
        .next()
        .and_then(|tok| tok.parse::<u64>().ok())
        .unwrap_or(0)
}

fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::with_capacity(l.len() / 4 + 16);
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

struct ScannedBlock {
    runs: Runs,
    records: Vec<u16>,
    l_col: Vec<u8>,
    counts: [u32; 256],
    n: usize,
    orig_ptr: u32,
    expected_crc: u32,
    expected_bwt_out: Vec<u8>,
    expected_decoded: Vec<u8>,
    is_open: bool,
}

fn load_scanned_blocks(path: &Path, open_only: bool) -> Vec<ScannedBlock> {
    let raw = fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    let kernels = Kernels::detect();
    let mut scanner = Scanner::new(SliceSource(&raw));
    let mut syms = Vec::new();
    let mut l_col = Vec::new();
    let mut counts = [0u32; 256];
    let mut blocks = Vec::new();
    let mut open_prod = OpenCells::default();
    let mut probe_core = OpenCore::default();
    let mut probe_out = Vec::new();

    loop {
        match scanner
            .next(std::mem::take(&mut syms))
            .expect("scan failed")
        {
            Event::Done => break,
            Event::Block { symbols: b, .. } => {
                mtf::mtf(&b, &mut l_col, &mut counts, kernels).expect("mtf failed");
                let n = l_col.len();
                let records = records_of(&l_col);
                let mut runs = Runs::default();
                let n_runs = runs::front(&b, &mut runs, kernels).expect("runs::front failed");
                assert_eq!(n_runs, n);
                let is_open = construct_open_core(
                    &mut probe_core,
                    &records,
                    n as u32,
                    b.orig_ptr,
                    &mut probe_out,
                )
                .is_some();
                if open_only && !is_open {
                    syms = b.syms;
                    continue;
                }
                let mut bwt_out = Vec::new();
                if !open_prod.invert_runs(&runs, n, b.orig_ptr, &mut bwt_out, kernels) {
                    open_prod.invert(&l_col, &counts, b.orig_ptr, &mut bwt_out);
                }
                let mut decoded = Vec::new();
                rle::unrle(&bwt_out, &mut decoded, kernels).expect("unrle failed");
                let got_crc = crc::crc32(&decoded, kernels);
                assert_eq!(
                    got_crc, b.crc,
                    "production CRC mismatch while loading corpus"
                );
                blocks.push(ScannedBlock {
                    runs,
                    records,
                    l_col: l_col.clone(),
                    counts,
                    n,
                    orig_ptr: b.orig_ptr,
                    expected_crc: b.crc,
                    expected_bwt_out: bwt_out,
                    expected_decoded: decoded,
                    is_open,
                });
                syms = b.syms;
            }
        }
    }
    blocks
}

fn verify_malformed_streams() -> usize {
    let valid: Vec<u8> = vec![
        0x42, 0x5a, 0x68, 0x39, 0x31, 0x41, 0x59, 0x26, 0x53, 0x59, 0x19, 0x31, 0x65, 0x3d, 0x00,
        0x00, 0x00, 0x81, 0x00, 0x02, 0x44, 0xa0, 0x00, 0x21, 0x9a, 0x68, 0x33, 0x4d, 0x07, 0x33,
        0x8b, 0xb9, 0x22, 0x9c, 0x28, 0x48, 0x0c, 0x98, 0xb2, 0x9e, 0x80,
    ];
    assert_eq!(mibz2::decode(&valid).expect("valid hello"), b"hello");

    let mut cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", vec![]),
        ("bad_magic", b"NOTBZIP2".to_vec()),
        ("bad_level_0", b"BZh0".to_vec()),
        ("truncated_header", valid[..8].to_vec()),
        ("truncated_mid_block", valid[..22].to_vec()),
        ("truncated_before_eos", valid[..valid.len() - 4].to_vec()),
    ];

    let mut bad_bcrc = valid.clone();
    bad_bcrc[10] ^= 0xFF;
    cases.push(("bad_block_crc", bad_bcrc));

    let mut bad_scrc = valid.clone();
    let len = bad_scrc.len();
    bad_scrc[len - 2] ^= 0xFF;
    cases.push(("bad_stream_crc", bad_scrc));

    let mut rand_bit = valid.clone();
    rand_bit[14] |= 0x80;
    cases.push(("randomised_block", rand_bit));

    let mut trailing = valid.clone();
    trailing.extend_from_slice(b"GARBAGE");
    cases.push(("trailing_garbage", trailing));

    let kernels = Kernels::detect();
    let mut core = OpenCore::default();
    let mut arena = BoundedSlabArena::default();
    let mut scratch = OnlineContractScratch::default();

    let valid_got =
        decode_with_selective_pipeline(&valid, kernels, &mut core, &mut arena, &mut scratch)
            .expect("valid stream must decode");
    assert_eq!(valid_got, b"hello");

    let mut passed = 0usize;
    for (name, data) in &cases {
        let ref_err = mibz2::decode(data).expect_err(&format!("case {name} must fail"));
        let got_err =
            decode_with_selective_pipeline(data, kernels, &mut core, &mut arena, &mut scratch)
                .expect_err(&format!("pipeline case {name} must fail"));
        assert_eq!(
            got_err, ref_err.kind,
            "ErrorKind mismatch on malformed case {name}: got {:?}, expected {:?}",
            got_err, ref_err.kind
        );
        passed += 1;
    }
    passed
}

fn decode_with_selective_pipeline(
    data: &[u8],
    kernels: Kernels,
    core: &mut OpenCore,
    arena: &mut BoundedSlabArena,
    scratch: &mut OnlineContractScratch,
) -> Result<Vec<u8>, mibz2::ErrorKind> {
    let mut scanner = Scanner::new(SliceSource(data));
    let mut syms = Vec::new();
    let mut l_col = Vec::new();
    let mut counts = [0u32; 256];
    let mut bwt_out = Vec::new();
    let mut out = Vec::new();
    let mut fallback = OpenCells::default();

    loop {
        match scanner
            .next(std::mem::take(&mut syms))
            .map_err(|e| e.kind)?
        {
            Event::Done => break,
            Event::Block { symbols: b, .. } => {
                mtf::mtf(&b, &mut l_col, &mut counts, kernels)?;
                let n = l_col.len();
                let records = records_of(&l_col);
                if let Some(built) =
                    construct_open_core(core, &records, n as u32, b.orig_ptr, &mut bwt_out)
                {
                    let anchors = sample_anchors(built.m, built.mark);
                    let _ =
                        contract_v2_1pass::<true>(core, &built, &anchors, 8, 8, 16, 4096, scratch);
                    emit_bounded_4lane(
                        &mut core.edges[..built.m],
                        &core.extra,
                        &core.spelling,
                        &core.inline16,
                        &core.lens,
                        n,
                        built.mark,
                        built.bits,
                        &anchors,
                        arena,
                        &mut bwt_out,
                    );
                } else {
                    let mut runs = Runs::default();
                    let _ = runs::front(&b, &mut runs, kernels)?;
                    if !fallback.invert_runs(&runs, n, b.orig_ptr, &mut bwt_out, kernels) {
                        fallback.invert(&l_col, &counts, b.orig_ptr, &mut bwt_out);
                    }
                }
                let start = out.len();
                rle::unrle(&bwt_out, &mut out, kernels)?;
                let block_crc = crc::crc32(&out[start..], kernels);
                if block_crc != b.crc {
                    return Err(mibz2::ErrorKind::BlockCrc {
                        stored: b.crc,
                        computed: block_crc,
                    });
                }
                syms = b.syms;
            }
        }
    }
    Ok(out)
}

fn flush_caches(buf: &mut [u8]) {
    let mut acc = 0u64;
    for chunk in buf.as_chunks_mut::<64>().0 {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(u64::from(chunk[0]));
    }
    black_box(acc);
}

fn stats_f64(vals: &[f64]) -> (f64, f64, f64, f64) {
    let mut s = vals.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let med = s[s.len() / 2];
    let min = s[0];
    let max = s[s.len() - 1];
    let spread = if min > 0.0 { max / min } else { f64::INFINITY };
    (med, min, max, spread)
}

fn cmd_stage0(corpora_dir: &Path, out_dir: &Path) {
    fs::create_dir_all(out_dir).unwrap();
    let rep = run_stage0_proof_verification();
    let mal = verify_malformed_streams();
    println!("=== Stage 0 Theorem & Malformed-Stream Verification ===");
    println!(
        "exhaustive_bijections={} exhaustive_checks={} random_bijections={} random_checks={} invalid_rejections={}/5 malformed_streams={}/10 failures={}",
        rep.exhaustive_bijections,
        rep.exhaustive_checks,
        rep.random_bijections,
        rep.random_checks,
        rep.invalid_rejections,
        mal,
        rep.failures
    );
    assert_eq!(rep.failures, 0);
    assert_eq!(rep.invalid_rejections, 5);
    assert_eq!(mal, 10);

    let wiki = load_scanned_blocks(&corpora_dir.join("wikidata.bz2"), true);
    assert_eq!(wiki.len(), 233);

    let mut core = OpenCore::default();
    let mut arena = BoundedSlabArena::default();
    let mut scratch = OnlineContractScratch::default();
    let mut out = Vec::new();
    let mut decoded = Vec::new();
    let kernels = Kernels::detect();

    for (split_name, slice) in [
        ("train", &wiki[..TRAIN_SPLIT_BLOCKS]),
        ("heldout", &wiki[TRAIN_SPLIT_BLOCKS..]),
    ] {
        let mut census = OpenGraphCensus::default();
        for blk in slice {
            let built = construct_open_core(
                &mut core,
                &blk.records,
                blk.n as u32,
                blk.orig_ptr,
                &mut out,
            )
            .unwrap();
            census_open_graph_block(&core, &built, blk.n, &mut census);
            let anchors = sample_anchors(built.m, built.mark);
            let _ = contract_v2_1pass::<true>(
                &mut core,
                &built,
                &anchors,
                8,
                8,
                16,
                4096,
                &mut scratch,
            );
            emit_bounded_4lane(
                &mut core.edges[..built.m],
                &core.extra,
                &core.spelling,
                &core.inline16,
                &core.lens,
                blk.n,
                built.mark,
                built.bits,
                &anchors,
                &mut arena,
                &mut out,
            );
            assert_eq!(out, blk.expected_bwt_out);
            decoded.clear();
            rle::unrle(&out, &mut decoded, kernels).unwrap();
            assert_eq!(crc::crc32(&decoded, kernels), blk.expected_crc);
        }
        println!(
            "Stage0 {split_name}: {} blks, m={}, V2c_chained exact=PASS",
            census.blocks, census.total_m
        );
    }
}

fn cmd_q1(corpora_dir: &Path, out_dir: &Path, rounds: usize, tag: &str) {
    fs::create_dir_all(out_dir).unwrap();
    let wiki = load_scanned_blocks(&corpora_dir.join("wikidata.bz2"), true);
    let heldout = &wiki[TRAIN_SPLIT_BLOCKS..];
    let n_blks = heldout.len();

    let mut ctrl_prebuilt: Vec<(OpenCore, usize, usize, u32, u32, [u32; 16])> =
        Vec::with_capacity(n_blks);
    let mut v2c_prebuilt: Vec<(OpenCore, usize, usize, u32, u32, [u32; 16])> =
        Vec::with_capacity(n_blks);
    let mut tmp_out = Vec::new();
    let mut scratch = OnlineContractScratch::default();
    let mut ctrl_bytes = 0usize;
    let mut ctrl_visits = 0u64;
    let mut v2c_bytes = 0usize;
    let mut v2c_visits = 0u64;
    let mut arena = BoundedSlabArena::default();

    for blk in heldout {
        let mut core = OpenCore::default();
        let built = construct_open_core(
            &mut core,
            &blk.records,
            blk.n as u32,
            blk.orig_ptr,
            &mut tmp_out,
        )
        .unwrap();
        let anchors = sample_anchors(built.m, built.mark);
        ctrl_bytes += built.m * 4
            + core.extra.len() * 4
            + core.inline16.len() * 16
            + core.lens.len()
            + core.spelling.len();
        ctrl_visits += built.m as u64;
        ctrl_prebuilt.push((core, built.m, blk.n, built.mark, built.bits, anchors));

        let mut core2 = OpenCore::default();
        let built2 = construct_open_core(
            &mut core2,
            &blk.records,
            blk.n as u32,
            blk.orig_ptr,
            &mut tmp_out,
        )
        .unwrap();
        let anchors2 = sample_anchors(built2.m, built2.mark);
        let _ = contract_v2_1pass::<true>(
            &mut core2,
            &built2,
            &anchors2,
            4,
            12,
            16,
            4096,
            &mut scratch,
        );
        let st = emit_bounded_4lane(
            &mut core2.edges[..built2.m],
            &core2.extra,
            &core2.spelling,
            &core2.inline16,
            &core2.lens,
            blk.n,
            built2.mark,
            built2.bits,
            &anchors2,
            &mut arena,
            &mut tmp_out,
        );
        assert_eq!(tmp_out, blk.expected_bwt_out);
        v2c_visits += st;
        v2c_bytes += built2.m * 4
            + core2.extra.len() * 4
            + core2.inline16.len() * 16
            + core2.lens.len()
            + core2.spelling.len();
        v2c_prebuilt.push((core2, built2.m, blk.n, built2.mark, built2.bits, anchors2));
    }

    let geoms: Vec<Q1BlockGeom> = heldout
        .iter()
        .map(|blk| Q1BlockGeom::from_l(blk.l_col.clone(), blk.orig_ptr as usize))
        .collect();
    let mut hyb_t2: Vec<UnifiedTop3OpenHybrid> = geoms
        .iter()
        .map(|g| UnifiedTop3OpenHybrid::build_prebuilt(g, 2))
        .collect();
    let mut hyb_t4: Vec<UnifiedTop3OpenHybrid> = geoms
        .iter()
        .map(|g| UnifiedTop3OpenHybrid::build_prebuilt(g, 4))
        .collect();
    let mut hyb_t8: Vec<UnifiedTop3OpenHybrid> = geoms
        .iter()
        .map(|g| UnifiedTop3OpenHybrid::build_prebuilt(g, 8))
        .collect();

    let mut out = Vec::with_capacity(900_032);
    let mut flush_buf = vec![0u8; COLD_FLUSH_BYTES];
    for i in 0..n_blks {
        let (core, m, n, mark, bits, anchors) = &mut ctrl_prebuilt[i];
        emit_bounded_4lane(
            &mut core.edges[..*m],
            &core.extra,
            &core.spelling,
            &core.inline16,
            &core.lens,
            *n,
            *mark,
            *bits,
            anchors,
            &mut arena,
            &mut out,
        );
        assert_eq!(out, heldout[i].expected_bwt_out);
        hyb_t2[i].consume_4lane(&mut arena, &mut out);
        assert_eq!(out, heldout[i].expected_bwt_out);
        hyb_t4[i].consume_4lane(&mut arena, &mut out);
        assert_eq!(out, heldout[i].expected_bwt_out);
        hyb_t8[i].consume_4lane(&mut arena, &mut out);
        assert_eq!(out, heldout[i].expected_bwt_out);
    }

    let arm_names = [
        "ctrl_open_4lane",
        "sel_top3_open_t2",
        "sel_top3_open_t4",
        "sel_top3_open_t8",
        "pi_open_v2c_16b",
    ];
    let arm_bytes = [
        ctrl_bytes,
        hyb_t2.iter().map(|h| h.total_bytes()).sum::<usize>(),
        hyb_t4.iter().map(|h| h.total_bytes()).sum::<usize>(),
        hyb_t8.iter().map(|h| h.total_bytes()).sum::<usize>(),
        v2c_bytes,
    ];
    let arm_visits = [
        ctrl_visits,
        hyb_t2.iter().map(|h| h.total_visits).sum::<u64>(),
        hyb_t4.iter().map(|h| h.total_visits).sum::<u64>(),
        hyb_t8.iter().map(|h| h.total_visits).sum::<u64>(),
        v2c_visits,
    ];

    let mut sum_f =
        BufWriter::new(File::create(out_dir.join(format!("{tag}_q1_summary.tsv"))).unwrap());
    let mut raw_f =
        BufWriter::new(File::create(out_dir.join(format!("{tag}_q1_raw.tsv"))).unwrap());
    writeln!(raw_f, "regime\tround\tarm\tcpu_ms\twall_ms").unwrap();
    writeln!(sum_f, "regime\tarm\tbytes_mb\tvisits\tcpu_med_ms\tcpu_min_ms\tcpu_max_ms\tcpu_spread\tratio_vs_ctrl\tdisjoint\tvalid\twall_med_ms").unwrap();

    for regime in ["WARM", "COLD_64M"] {
        let mut cpu_ms: [Vec<f64>; 5] = Default::default();
        let mut wall_ms: [Vec<f64>; 5] = Default::default();
        for r in 0..=rounds {
            let order: [usize; 5] = if r % 2 == 0 {
                [0, 1, 2, 3, 4]
            } else {
                [4, 3, 2, 1, 0]
            };
            for &arm in &order {
                if regime == "COLD_64M" {
                    flush_caches(&mut flush_buf);
                }
                let c0 = thread_cpu_ns();
                let t0 = Instant::now();
                let mut chk = 0u64;
                match arm {
                    0 => {
                        for (core, m, n, mark, bits, anchors) in &mut ctrl_prebuilt {
                            emit_bounded_4lane(
                                &mut core.edges[..*m],
                                &core.extra,
                                &core.spelling,
                                &core.inline16,
                                &core.lens,
                                *n,
                                *mark,
                                *bits,
                                anchors,
                                &mut arena,
                                &mut out,
                            );
                            chk = chk.wrapping_add(u64::from(out[0]) + u64::from(out[*n - 1]));
                        }
                    }
                    1 => {
                        for h in &mut hyb_t2 {
                            h.consume_4lane(&mut arena, &mut out);
                            chk = chk.wrapping_add(u64::from(out[0]) + u64::from(out[h.n - 1]));
                        }
                    }
                    2 => {
                        for h in &mut hyb_t4 {
                            h.consume_4lane(&mut arena, &mut out);
                            chk = chk.wrapping_add(u64::from(out[0]) + u64::from(out[h.n - 1]));
                        }
                    }
                    3 => {
                        for h in &mut hyb_t8 {
                            h.consume_4lane(&mut arena, &mut out);
                            chk = chk.wrapping_add(u64::from(out[0]) + u64::from(out[h.n - 1]));
                        }
                    }
                    4 => {
                        for (core, m, n, mark, bits, anchors) in &mut v2c_prebuilt {
                            emit_bounded_4lane(
                                &mut core.edges[..*m],
                                &core.extra,
                                &core.spelling,
                                &core.inline16,
                                &core.lens,
                                *n,
                                *mark,
                                *bits,
                                anchors,
                                &mut arena,
                                &mut out,
                            );
                            chk = chk.wrapping_add(u64::from(out[0]) + u64::from(out[*n - 1]));
                        }
                    }
                    _ => unreachable!(),
                }
                black_box(chk);
                let dt_wall = t0.elapsed().as_secs_f64() * 1e3;
                let dt_cpu = (thread_cpu_ns().saturating_sub(c0)) as f64 / 1e6;
                if r > 0 {
                    cpu_ms[arm].push(dt_cpu);
                    wall_ms[arm].push(dt_wall);
                    writeln!(
                        raw_f,
                        "{regime}\t{r}\t{}\t{dt_cpu:.4}\t{dt_wall:.4}",
                        arm_names[arm]
                    )
                    .unwrap();
                }
            }
        }
        let (c_med, c_min, c_max, c_sp) = stats_f64(&cpu_ms[0]);
        println!("\n=== Q1 Prebuilt Consumer ({tag} {regime}, n={rounds}) ===");
        for arm in 0..5 {
            let (med, min, max, sp) = stats_f64(&cpu_ms[arm]);
            let (wmed, _, _, _) = stats_f64(&wall_ms[arm]);
            let ratio = med / c_med;
            let valid = sp <= 1.25 && c_sp <= 1.25;
            let disjoint = if arm == 0 {
                "CTRL"
            } else if max < c_min {
                "DISJOINT_FASTER"
            } else if min > c_max {
                "DISJOINT_SLOWER"
            } else {
                "OVERLAP"
            };
            println!(
                "  {:<18} {:>6.2}MB {:>9}v  cpu={:>7.2}ms [{:.2}..{:.2}] sp={:.3} ratio={:.3}x {:<15} valid={} wall={:.2}ms",
                arm_names[arm],
                arm_bytes[arm] as f64 / 1e6,
                arm_visits[arm],
                med,
                min,
                max,
                sp,
                ratio,
                disjoint,
                valid,
                wmed
            );
            writeln!(
                sum_f,
                "{regime}\t{}\t{:.4}\t{}\t{med:.4}\t{min:.4}\t{max:.4}\t{sp:.4}\t{ratio:.4}\t{disjoint}\t{valid}\t{wmed:.4}",
                arm_names[arm],
                arm_bytes[arm] as f64 / 1e6,
                arm_visits[arm]
            )
            .unwrap();
        }
    }
    raw_f.flush().unwrap();
    sum_f.flush().unwrap();
}

#[derive(Clone, Copy)]
enum Q2Arm {
    ProdOpen,
    MirrorOpen,
    V1Band2Pass,
    V2OnePass,
    V5aCompactL1d,
    V5bCompactHot,
    V5cCompactAll,
}

impl Q2Arm {
    const ALL: [Q2Arm; 7] = [
        Q2Arm::ProdOpen,
        Q2Arm::MirrorOpen,
        Q2Arm::V1Band2Pass,
        Q2Arm::V2OnePass,
        Q2Arm::V5aCompactL1d,
        Q2Arm::V5bCompactHot,
        Q2Arm::V5cCompactAll,
    ];

    fn name(self) -> &'static str {
        match self {
            Q2Arm::ProdOpen => "ctrl_prod_open",
            Q2Arm::MirrorOpen => "ctrl_mirror_open",
            Q2Arm::V1Band2Pass => "v1_band_2pass",
            Q2Arm::V2OnePass => "v2_1pass_16b",
            Q2Arm::V5aCompactL1d => "v5a_compact_l1d",
            Q2Arm::V5bCompactHot => "v5b_compact_hot",
            Q2Arm::V5cCompactAll => "v5c_compact_all",
        }
    }
}

#[derive(Default)]
struct PhaseAccum {
    construct_ns: u64,
    contract_ns: u64,
    emit_ns: u64,
    rle_crc_ns: u64,
    steps: u64,
    contracted: u64,
    added_words: u64,
    peak_extra_bytes: usize,
}

#[allow(clippy::too_many_arguments)]
fn run_q2_arm_on_blocks(
    arm: Q2Arm,
    blocks: &[ScannedBlock],
    kernels: Kernels,
    open_prod: &mut OpenCells,
    core: &mut OpenCore,
    arena: &mut BoundedSlabArena,
    scratch: &mut OnlineContractScratch,
    bwt_out: &mut Vec<u8>,
    decoded: &mut Vec<u8>,
    verify_exact: bool,
    record_phases: bool,
) -> (u64, PhaseAccum) {
    let mut chk = 0u64;
    let mut ph = PhaseAccum::default();

    for (idx, blk) in blocks.iter().enumerate() {
        let p0 = if record_phases { thread_cpu_ns() } else { 0 };
        match arm {
            Q2Arm::ProdOpen => {
                if !open_prod.invert_runs(&blk.runs, blk.n, blk.orig_ptr, bwt_out, kernels) {
                    open_prod.invert(&blk.l_col, &blk.counts, blk.orig_ptr, bwt_out);
                }
                if record_phases {
                    ph.emit_ns += thread_cpu_ns().saturating_sub(p0);
                }
            }
            _ => {
                if blk.is_open {
                    let built = construct_open_core(
                        core,
                        &blk.records,
                        blk.n as u32,
                        blk.orig_ptr,
                        bwt_out,
                    )
                    .unwrap();
                    let p1 = if record_phases { thread_cpu_ns() } else { 0 };
                    if record_phases {
                        ph.construct_ns += p1.saturating_sub(p0);
                    }
                    let anchors = sample_anchors(built.m, built.mark);
                    let orig_words = core.lens.len();
                    let (ce, aw) = match arm {
                        Q2Arm::MirrorOpen => (0, 0),
                        Q2Arm::V1Band2Pass => {
                            contract_v1_band_local(core, &built, &anchors, 8, 4, 8, 16, scratch)
                        }
                        Q2Arm::V2OnePass => contract_v2_1pass::<false>(
                            core, &built, &anchors, 8, 12, 16, 4096, scratch,
                        ),
                        Q2Arm::V5aCompactL1d => {
                            contract_v5_compact(core, &built, &anchors, 16, 8, 16, 1024, scratch)
                        }
                        Q2Arm::V5bCompactHot => {
                            contract_v5_compact(core, &built, &anchors, 32, 6, 16, 512, scratch)
                        }
                        Q2Arm::V5cCompactAll => {
                            contract_v5_compact(core, &built, &anchors, 4, 12, 16, 4096, scratch)
                        }
                        Q2Arm::ProdOpen => unreachable!(),
                    };
                    let p2 = if record_phases { thread_cpu_ns() } else { 0 };
                    if record_phases {
                        ph.contract_ns += p2.saturating_sub(p1);
                    }
                    ph.contracted += ce as u64;
                    ph.added_words += aw as u64;
                    let dict_extra = (core.lens.len() - orig_words) * 17;
                    let scratch_live = match arm {
                        Q2Arm::MirrorOpen => 0,
                        Q2Arm::V5aCompactL1d | Q2Arm::V5bCompactHot | Q2Arm::V5cCompactAll => {
                            orig_words * 12
                        }
                        _ => scratch.capacity_bytes(),
                    };
                    ph.peak_extra_bytes = ph.peak_extra_bytes.max(dict_extra + scratch_live);

                    let st = emit_bounded_4lane(
                        &mut core.edges[..built.m],
                        &core.extra,
                        &core.spelling,
                        &core.inline16,
                        &core.lens,
                        blk.n,
                        built.mark,
                        built.bits,
                        &anchors,
                        arena,
                        bwt_out,
                    );
                    ph.steps += st;
                    if record_phases {
                        ph.emit_ns += thread_cpu_ns().saturating_sub(p2);
                    }
                } else {
                    if !open_prod.invert_runs(&blk.runs, blk.n, blk.orig_ptr, bwt_out, kernels) {
                        open_prod.invert(&blk.l_col, &blk.counts, blk.orig_ptr, bwt_out);
                    }
                }
            }
        }
        let pr0 = if record_phases { thread_cpu_ns() } else { 0 };
        decoded.clear();
        rle::unrle(bwt_out, decoded, kernels).unwrap();
        let got_crc = crc::crc32(decoded, kernels);
        if record_phases {
            ph.rle_crc_ns += thread_cpu_ns().saturating_sub(pr0);
        }
        if verify_exact {
            assert_eq!(
                got_crc,
                blk.expected_crc,
                "CRC mismatch arm={} blk={idx}",
                arm.name()
            );
            assert_eq!(
                *decoded,
                blk.expected_decoded,
                "Decoded byte mismatch arm={} blk={idx}",
                arm.name()
            );
        }
        chk = chk.wrapping_add(u64::from(got_crc));
    }
    (chk, ph)
}

fn cmd_q2(corpora_dir: &Path, out_dir: &Path, rounds: usize, tag: &str, split: &str) {
    fs::create_dir_all(out_dir).unwrap();
    let kernels = Kernels::detect();
    let wiki = load_scanned_blocks(&corpora_dir.join("wikidata.bz2"), true);
    let blocks = match split {
        "train" => &wiki[..TRAIN_SPLIT_BLOCKS],
        "heldout" => &wiki[TRAIN_SPLIT_BLOCKS..],
        other => panic!("unknown split {other}"),
    };

    let mut open_prod = OpenCells::default();
    let mut core = OpenCore::default();
    let mut arena = BoundedSlabArena::default();
    let mut scratch = OnlineContractScratch::default();
    let mut bwt_out = Vec::with_capacity(900_032);
    let mut decoded = Vec::with_capacity(900_032);
    let mut flush_buf = vec![0u8; COLD_FLUSH_BYTES];

    // Warm up allocator / CPU once before recording phases.
    let _ = run_q2_arm_on_blocks(
        Q2Arm::MirrorOpen,
        &blocks[..blocks.len().min(8)],
        kernels,
        &mut open_prod,
        &mut core,
        &mut arena,
        &mut scratch,
        &mut bwt_out,
        &mut decoded,
        true,
        false,
    );

    println!(
        "\n=== Q2 Exactness & Phase Attribution ({tag}, split={split}, {} blks) ===",
        blocks.len()
    );
    let mut ph_f =
        BufWriter::new(File::create(out_dir.join(format!("{tag}_q2_{split}_phases.tsv"))).unwrap());
    writeln!(
        ph_f,
        "arm\tconstruct_ms\tcontract_ms\temit_ms\trle_crc_ms\ttotal_ms\tsteps\tcontracted\tadded_words\tpeak_extra_kib"
    )
    .unwrap();
    for arm in Q2Arm::ALL {
        let (_, ph) = run_q2_arm_on_blocks(
            arm,
            blocks,
            kernels,
            &mut open_prod,
            &mut core,
            &mut arena,
            &mut scratch,
            &mut bwt_out,
            &mut decoded,
            true,
            true,
        );
        let c = ph.construct_ns as f64 / 1e6;
        let k = ph.contract_ns as f64 / 1e6;
        let e = ph.emit_ns as f64 / 1e6;
        let r = ph.rle_crc_ns as f64 / 1e6;
        let tot = c + k + e + r;
        let kib = ph.peak_extra_bytes as f64 / 1024.0;
        println!(
            "  {:<18} C={:>6.1}ms K={:>6.1}ms E={:>6.1}ms R={:>5.1}ms TOT={:>6.1}ms | steps={:>9} contr={:>8} +w={:>6} extra={:.1}KiB",
            arm.name(), c, k, e, r, tot, ph.steps, ph.contracted, ph.added_words, kib
        );
        writeln!(
            ph_f,
            "{}\t{c:.3}\t{k:.3}\t{e:.3}\t{r:.3}\t{tot:.3}\t{}\t{}\t{}\t{kib:.2}",
            arm.name(),
            ph.steps,
            ph.contracted,
            ph.added_words
        )
        .unwrap();
    }
    ph_f.flush().unwrap();

    let mut sum_f = BufWriter::new(
        File::create(out_dir.join(format!("{tag}_q2_{split}_summary.tsv"))).unwrap(),
    );
    let mut raw_f =
        BufWriter::new(File::create(out_dir.join(format!("{tag}_q2_{split}_raw.tsv"))).unwrap());
    writeln!(raw_f, "regime\tround\tarm\tcpu_ms\twall_ms").unwrap();
    writeln!(sum_f, "regime\tarm\tcpu_med_ms\tcpu_min_ms\tcpu_max_ms\tcpu_spread\tratio_vs_prod\tratio_vs_mirror\tdisjoint_prod\tvalid\twall_med_ms").unwrap();

    let n_arms = Q2Arm::ALL.len();
    for regime in ["WARM", "COLD_64M"] {
        let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::new(); n_arms];
        let mut wall_ms: Vec<Vec<f64>> = vec![Vec::new(); n_arms];
        for r in 0..=rounds {
            let order: Vec<usize> = if r % 2 == 0 {
                (0..n_arms).collect()
            } else {
                (0..n_arms).rev().collect()
            };
            for &ai in &order {
                if regime == "COLD_64M" {
                    flush_caches(&mut flush_buf);
                }
                let c0 = thread_cpu_ns();
                let t0 = Instant::now();
                let (chk, _) = run_q2_arm_on_blocks(
                    Q2Arm::ALL[ai],
                    blocks,
                    kernels,
                    &mut open_prod,
                    &mut core,
                    &mut arena,
                    &mut scratch,
                    &mut bwt_out,
                    &mut decoded,
                    false,
                    false,
                );
                black_box(chk);
                let dt_wall = t0.elapsed().as_secs_f64() * 1e3;
                let dt_cpu = (thread_cpu_ns().saturating_sub(c0)) as f64 / 1e6;
                if r > 0 {
                    cpu_ms[ai].push(dt_cpu);
                    wall_ms[ai].push(dt_wall);
                    writeln!(
                        raw_f,
                        "{regime}\t{r}\t{}\t{dt_cpu:.4}\t{dt_wall:.4}",
                        Q2Arm::ALL[ai].name()
                    )
                    .unwrap();
                }
            }
        }
        let (p_med, p_min, p_max, p_sp) = stats_f64(&cpu_ms[0]);
        let (m_med, _, _, _) = stats_f64(&cpu_ms[1]);
        println!("\n=== Q2 Paid Online End-to-End ({tag} {split} {regime}, n={rounds}) ===");
        for ai in 0..n_arms {
            let (med, min, max, sp) = stats_f64(&cpu_ms[ai]);
            let (wmed, _, _, _) = stats_f64(&wall_ms[ai]);
            let r_prod = med / p_med;
            let r_mir = med / m_med;
            let valid = sp <= 1.25 && p_sp <= 1.25;
            let disjoint = if ai == 0 {
                "CTRL"
            } else if max < p_min {
                "DISJOINT_FASTER"
            } else if min > p_max {
                "DISJOINT_SLOWER"
            } else {
                "OVERLAP"
            };
            println!(
                "  {:<18} cpu={:>7.2}ms [{:.2}..{:.2}] sp={:.3} vs_prod={:.3}x vs_mir={:.3}x {:<15} valid={} wall={:.2}ms",
                Q2Arm::ALL[ai].name(), med, min, max, sp, r_prod, r_mir, disjoint, valid, wmed
            );
            writeln!(
                sum_f,
                "{regime}\t{}\t{med:.4}\t{min:.4}\t{max:.4}\t{sp:.4}\t{r_prod:.4}\t{r_mir:.4}\t{disjoint}\t{valid}\t{wmed:.4}",
                Q2Arm::ALL[ai].name()
            )
            .unwrap();
        }
    }
    raw_f.flush().unwrap();
    sum_f.flush().unwrap();
}

fn cmd_guards(corpora_dir: &Path, out_dir: &Path, rounds: usize, tag: &str) {
    fs::create_dir_all(out_dir).unwrap();
    let kernels = Kernels::detect();
    let mut open_prod = OpenCells::default();
    let mut core = OpenCore::default();
    let mut arena = BoundedSlabArena::default();
    let mut scratch = OnlineContractScratch::default();
    let mut bwt_out = Vec::with_capacity(900_032);
    let mut decoded = Vec::with_capacity(900_032);

    let mut out_f =
        BufWriter::new(File::create(out_dir.join(format!("{tag}_guards_summary.tsv"))).unwrap());
    writeln!(
        out_f,
        "corpus\tblks\topen_blks\tarm\tcpu_med_ms\tcpu_min_ms\tcpu_max_ms\tcpu_spread\tratio_vs_prod\tvalid"
    )
    .unwrap();

    let guard_arms = [
        Q2Arm::ProdOpen,
        Q2Arm::MirrorOpen,
        Q2Arm::V5aCompactL1d,
        Q2Arm::V5bCompactHot,
    ];
    for name in ["guard_text", "guard_runs", "guard_random", "guard_records"] {
        let blocks = load_scanned_blocks(&corpora_dir.join(format!("{name}.bz2")), false);
        let open_blks = blocks.iter().filter(|b| b.is_open).count();
        // Exactness check on every arm!
        for &arm in &guard_arms {
            let _ = run_q2_arm_on_blocks(
                arm,
                &blocks,
                kernels,
                &mut open_prod,
                &mut core,
                &mut arena,
                &mut scratch,
                &mut bwt_out,
                &mut decoded,
                true,
                false,
            );
        }
        let mut cpu_ms: Vec<Vec<f64>> = vec![Vec::new(); guard_arms.len()];
        for r in 0..=rounds {
            for (ai, &arm) in guard_arms.iter().enumerate() {
                let c0 = thread_cpu_ns();
                let (chk, _) = run_q2_arm_on_blocks(
                    arm,
                    &blocks,
                    kernels,
                    &mut open_prod,
                    &mut core,
                    &mut arena,
                    &mut scratch,
                    &mut bwt_out,
                    &mut decoded,
                    false,
                    false,
                );
                black_box(chk);
                let dt = (thread_cpu_ns().saturating_sub(c0)) as f64 / 1e6;
                if r > 0 {
                    cpu_ms[ai].push(dt);
                }
            }
        }
        let (p_med, _, _, p_sp) = stats_f64(&cpu_ms[0]);
        println!(
            "\n=== Guard {name} ({} blks, {} open, {tag}, n={rounds}) ===",
            blocks.len(),
            open_blks
        );
        for (ai, &arm) in guard_arms.iter().enumerate() {
            let (med, min, max, sp) = stats_f64(&cpu_ms[ai]);
            let ratio = if p_med > 0.0 { med / p_med } else { 1.0 };
            let valid = sp <= 1.25 && p_sp <= 1.25;
            println!(
                "  {:<18} cpu={:>6.2}ms [{:.2}..{:.2}] sp={:.3} vs_prod={:.3}x valid={}",
                arm.name(),
                med,
                min,
                max,
                sp,
                ratio,
                valid
            );
            writeln!(
                out_f,
                "{name}\t{}\t{open_blks}\t{}\t{med:.4}\t{min:.4}\t{max:.4}\t{sp:.4}\t{ratio:.4}\t{valid}",
                blocks.len(),
                arm.name()
            )
            .unwrap();
        }
    }
    out_f.flush().unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("usage: selective-open-fallback <stage0|q1|q2|guards> <corpora_dir> <out_dir> [rounds] [tag] [split]");
        std::process::exit(2);
    }
    let cmd = args[1].as_str();
    let corpora_dir = PathBuf::from(&args[2]);
    let out_dir = PathBuf::from(&args[3]);
    let rounds: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(11);
    let tag = args.get(5).map(|s| s.as_str()).unwrap_or("baseline");
    let split = args.get(6).map(|s| s.as_str()).unwrap_or("heldout");

    match cmd {
        "stage0" => cmd_stage0(&corpora_dir, &out_dir),
        "q1" => cmd_q1(&corpora_dir, &out_dir, rounds, tag),
        "q2" => cmd_q2(&corpora_dir, &out_dir, rounds, tag, split),
        "guards" => cmd_guards(&corpora_dir, &out_dir, rounds, tag),
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}
