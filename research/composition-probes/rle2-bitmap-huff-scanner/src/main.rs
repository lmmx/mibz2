#![deny(unsafe_op_in_unsafe_fn)]
//! `rle2-bitmap-huff-scanner`: Standalone research harness for `V1` (4 KiB run-collapsed `u32`),
//! `V2` (8 KiB branchless bit-accumulator `u64`, `B=10`), and `V3` (4 KiB branchless bit-accumulator
//! `u64`, `B=9`) against matched controls `C0_shipped` (`Vec<u16>`) and `C1_u8_handover` (`SymBuf`).

mod bits;
mod c0_shipped;
mod mtf;
mod parse;
mod v1_rle_u32;
mod v2_bmp_u64;
mod v4_rescue;

use crate::bits::Reg;
use crate::c0_shipped::{build_tables_c0, decode_block_c0, ScratchU32};
use crate::mtf::{front_scalar_dense, mtf_c0_u16, mtf_c1_u8, mtf_dense, MtfOut};
use crate::parse::{
    parse_corpus, takes_runs_bitmap, BitmapBuf, OutSink, ParsedBlock, SymBuf, GROUP,
};
use crate::v1_rle_u32::{build_tables_v1, decode_block_v1, ScratchV1};
use crate::v2_bmp_u64::{build_tables_bmp, decode_block_bmp, ScratchV2, ScratchV3};
use crate::v4_rescue::{
    build_tables_v4, build_tables_v5, decode_block_v4, decode_block_v5, ScratchV4a, ScratchV4b,
    ScratchV5a, ScratchV5b,
};
use mibz2::ErrorKind;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

#[repr(C)]
struct Timespec {
    tv_sec: i64,
    tv_nsec: i64,
}

#[cfg(target_os = "linux")]
extern "C" {
    fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
}

#[cfg(target_os = "linux")]
#[inline(always)]
fn thread_cpu_ns() -> u64 {
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid aligned `Timespec` pointer; `clock_gettime` writes it.
    let rc = unsafe { clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    debug_assert_eq!(rc, 0);
    (ts.tv_sec as u64) * 1_000_000_000 + (ts.tv_nsec as u64)
}

#[cfg(not(target_os = "linux"))]
fn thread_cpu_ns() -> u64 {
    0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arm {
    C0,
    C1,
    V1,
    V2,
    V3,
    V4a,
    V4b,
    V5a,
    V5b,
}

impl Arm {
    fn name(self) -> &'static str {
        match self {
            Arm::C0 => "C0_shipped",
            Arm::C1 => "C1_u8_handover",
            Arm::V1 => "V1_rle_u32_b10",
            Arm::V2 => "V2_bmp_u64_b10",
            Arm::V3 => "V3_bmp_u64_b9",
            Arm::V4a => "V4a_bmp_st_b10",
            Arm::V4b => "V4b_bmp_st_b9",
            Arm::V5a => "V5a_k6_u64_b10",
            Arm::V5b => "V5b_k6_u64_b9",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "c0" | "C0" | "C0_shipped" => Arm::C0,
            "c1" | "C1" | "C1_u8_handover" => Arm::C1,
            "v1" | "V1" | "V1_rle_u32_b10" => Arm::V1,
            "v2" | "V2" | "V2_bmp_u64_b10" => Arm::V2,
            "v3" | "V3" | "V3_bmp_u64_b9" => Arm::V3,
            "v4a" | "V4a" | "V4a_bmp_st_b10" => Arm::V4a,
            "v4b" | "V4b" | "V4b_bmp_st_b9" => Arm::V4b,
            "v5a" | "V5a" | "V5a_k6_u64_b10" => Arm::V5a,
            "v5b" | "V5b" | "V5b_k6_u64_b9" => Arm::V5b,
            _ => panic!("unknown arm: {s}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    A2,
    Scan,
    Full,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::A2 => "a2",
            Mode::Scan => "scan",
            Mode::Full => "full",
        }
    }

    fn parse(s: &str) -> Self {
        match s {
            "a2" => Mode::A2,
            "scan" => Mode::Scan,
            "full" => Mode::Full,
            _ => panic!("unknown mode: {s}"),
        }
    }
}

struct AllScratch {
    c0: ScratchU32,
    v1: ScratchV1,
    v2: ScratchV2,
    v3: ScratchV3,
    v4a: ScratchV4a,
    v4b: ScratchV4b,
    v5a: ScratchV5a,
    v5b: ScratchV5b,
    syms: Vec<u16>,
    sb: SymBuf,
    bmp: BitmapBuf,
    mtf: MtfOut,
}

impl Default for AllScratch {
    fn default() -> Self {
        Self {
            c0: ScratchU32::default(),
            v1: ScratchV1::default(),
            v2: ScratchV2::default(),
            v3: ScratchV3::default(),
            v4a: ScratchV4a::default(),
            v4b: ScratchV4b::default(),
            v5a: ScratchV5a::default(),
            v5b: ScratchV5b::default(),
            syms: Vec::with_capacity(950_000),
            sb: SymBuf::default(),
            bmp: BitmapBuf::default(),
            mtf: MtfOut::default(),
        }
    }
}

fn load_corpora(dir: &Path, split: &str) -> Vec<(String, Vec<u8>, Vec<ParsedBlock>)> {
    let mut list = Vec::new();
    let wiki_path = dir.join("wikidata.bz2");
    if wiki_path.exists() {
        let data = std::fs::read(&wiki_path).expect("read wikidata.bz2");
        let all = parse_corpus(&data);
        let blocks = match split {
            "dev" => all[..215.min(all.len())].to_vec(),
            "heldout" => all[215.min(all.len())..].to_vec(),
            "all" => all,
            _ => panic!("unknown split: {split}"),
        };
        list.push((format!("wikidata_{split}"), data, blocks));
    }
    let gen_dir = dir.join("gen");
    for name in ["text", "runs", "records", "random", "pattern", "onebyte"] {
        let p = gen_dir.join(format!("{name}.bz2"));
        if p.exists() {
            let data = std::fs::read(&p).expect("read gen corpus");
            let blocks = parse_corpus(&data);
            list.push((name.to_string(), data, blocks));
        }
    }
    assert!(!list.is_empty(), "no corpora found in {}", dir.display());
    list
}

fn run_arm_pass(
    arm: Arm,
    mode: Mode,
    data: &[u8],
    blocks: &[ParsedBlock],
    sc: &mut AllScratch,
) -> (u64, usize) {
    let mut checksum = 0u64;
    let mut total_handover = 0usize;

    match arm {
        Arm::C0 => {
            for blk in blocks {
                build_tables_c0(blk, &mut sc.c0);
                if mode == Mode::A2 {
                    checksum ^= sc.c0.tables[0].lut[0] as u64;
                    continue;
                }
                sc.syms.clear();
                let mut sink = OutSink::U16(&mut sc.syms);
                let end_bit = decode_block_c0(blk, data, &mut sc.c0, &mut sink).expect("c0 decode");
                total_handover += sc.syms.len() * 2;
                checksum = checksum.wrapping_add(end_bit ^ (sc.syms.len() as u64));
                if mode == Mode::Full {
                    let n = mtf_c0_u16(
                        &blk.seq_to_unseq,
                        blk.eob,
                        blk.max_len,
                        blk.takes_runs,
                        &sc.syms,
                        &mut sc.mtf,
                    )
                    .expect("c0 mtf");
                    checksum = checksum.wrapping_add(
                        (n as u64) ^ (sc.mtf.counts[0] as u64) ^ (sc.mtf.runs.len() as u64),
                    );
                }
            }
        }
        Arm::C1 => {
            for blk in blocks {
                build_tables_c0(blk, &mut sc.c0);
                if mode == Mode::A2 {
                    checksum ^= sc.c0.tables[0].lut[0] as u64;
                    continue;
                }
                sc.sb.clear_keep();
                sc.sb.reserve_block(blk.n_sel * GROUP + 16);
                let mut sink = OutSink::U8(&mut sc.sb);
                let end_bit = decode_block_c0(blk, data, &mut sc.c0, &mut sink).expect("c1 decode");
                total_handover += sc.sb.handover_bytes();
                checksum = checksum.wrapping_add(end_bit ^ (sc.sb.bytes.len() as u64));
                if mode == Mode::Full {
                    let n = mtf_c1_u8(
                        &blk.seq_to_unseq,
                        blk.max_len,
                        blk.takes_runs,
                        &sc.sb,
                        &mut sc.mtf,
                    )
                    .expect("c1 mtf");
                    checksum = checksum.wrapping_add(
                        (n as u64) ^ (sc.mtf.counts[0] as u64) ^ (sc.mtf.runs.len() as u64),
                    );
                }
            }
        }
        Arm::V1 => {
            for blk in blocks {
                build_tables_v1(blk, &mut sc.v1);
                if mode == Mode::A2 {
                    checksum ^= sc.v1.tables[0].lut[0] as u64;
                    continue;
                }
                sc.bmp.clear_keep();
                sc.bmp.reserve_block(blk.n_sel * GROUP + 16);
                let end_bit =
                    decode_block_v1(blk, data, &mut sc.v1, &mut sc.bmp).expect("v1 decode");
                total_handover += sc.bmp.handover_bytes();
                checksum = checksum.wrapping_add(end_bit ^ (sc.bmp.end as u64));
                if mode == Mode::Full {
                    let tr = takes_runs_bitmap(blk.max_len, &sc.bmp);
                    let n = mtf_dense(&blk.seq_to_unseq, blk.max_len, tr, &sc.bmp, &mut sc.mtf)
                        .expect("v1 mtf");
                    checksum = checksum.wrapping_add(
                        (n as u64) ^ (sc.mtf.counts[0] as u64) ^ (sc.mtf.runs.len() as u64),
                    );
                }
            }
        }
        Arm::V2 => {
            for blk in blocks {
                build_tables_bmp(blk, &mut sc.v2);
                if mode == Mode::A2 {
                    checksum ^= sc.v2.tables[0].lut[0];
                    continue;
                }
                sc.bmp.clear_keep();
                sc.bmp.reserve_block(blk.n_sel * GROUP + 16);
                let end_bit =
                    decode_block_bmp(blk, data, &mut sc.v2, &mut sc.bmp).expect("v2 decode");
                total_handover += sc.bmp.handover_bytes();
                checksum = checksum.wrapping_add(end_bit ^ (sc.bmp.end as u64));
                if mode == Mode::Full {
                    let tr = takes_runs_bitmap(blk.max_len, &sc.bmp);
                    let n = mtf_dense(&blk.seq_to_unseq, blk.max_len, tr, &sc.bmp, &mut sc.mtf)
                        .expect("v2 mtf");
                    checksum = checksum.wrapping_add(
                        (n as u64) ^ (sc.mtf.counts[0] as u64) ^ (sc.mtf.runs.len() as u64),
                    );
                }
            }
        }
        Arm::V3 => {
            for blk in blocks {
                build_tables_bmp(blk, &mut sc.v3);
                if mode == Mode::A2 {
                    checksum ^= sc.v3.tables[0].lut[0];
                    continue;
                }
                sc.bmp.clear_keep();
                sc.bmp.reserve_block(blk.n_sel * GROUP + 16);
                let end_bit =
                    decode_block_bmp(blk, data, &mut sc.v3, &mut sc.bmp).expect("v3 decode");
                total_handover += sc.bmp.handover_bytes();
                checksum = checksum.wrapping_add(end_bit ^ (sc.bmp.end as u64));
                if mode == Mode::Full {
                    let tr = takes_runs_bitmap(blk.max_len, &sc.bmp);
                    let n = mtf_dense(&blk.seq_to_unseq, blk.max_len, tr, &sc.bmp, &mut sc.mtf)
                        .expect("v3 mtf");
                    checksum = checksum.wrapping_add(
                        (n as u64) ^ (sc.mtf.counts[0] as u64) ^ (sc.mtf.runs.len() as u64),
                    );
                }
            }
        }
        Arm::V4a => {
            for blk in blocks {
                build_tables_v4(blk, &mut sc.v4a);
                if mode == Mode::A2 {
                    checksum ^= sc.v4a.tables[0].lut[0];
                    continue;
                }
                sc.bmp.clear_keep();
                sc.bmp.reserve_block(blk.n_sel * GROUP + 16);
                let end_bit =
                    decode_block_v4(blk, data, &mut sc.v4a, &mut sc.bmp).expect("v4a decode");
                total_handover += sc.bmp.handover_bytes();
                checksum = checksum.wrapping_add(end_bit ^ (sc.bmp.end as u64));
                if mode == Mode::Full {
                    let tr = takes_runs_bitmap(blk.max_len, &sc.bmp);
                    let n = mtf_dense(&blk.seq_to_unseq, blk.max_len, tr, &sc.bmp, &mut sc.mtf)
                        .expect("v4a mtf");
                    checksum = checksum.wrapping_add(
                        (n as u64) ^ (sc.mtf.counts[0] as u64) ^ (sc.mtf.runs.len() as u64),
                    );
                }
            }
        }
        Arm::V4b => {
            for blk in blocks {
                build_tables_v4(blk, &mut sc.v4b);
                if mode == Mode::A2 {
                    checksum ^= sc.v4b.tables[0].lut[0];
                    continue;
                }
                sc.bmp.clear_keep();
                sc.bmp.reserve_block(blk.n_sel * GROUP + 16);
                let end_bit =
                    decode_block_v4(blk, data, &mut sc.v4b, &mut sc.bmp).expect("v4b decode");
                total_handover += sc.bmp.handover_bytes();
                checksum = checksum.wrapping_add(end_bit ^ (sc.bmp.end as u64));
                if mode == Mode::Full {
                    let tr = takes_runs_bitmap(blk.max_len, &sc.bmp);
                    let n = mtf_dense(&blk.seq_to_unseq, blk.max_len, tr, &sc.bmp, &mut sc.mtf)
                        .expect("v4b mtf");
                    checksum = checksum.wrapping_add(
                        (n as u64) ^ (sc.mtf.counts[0] as u64) ^ (sc.mtf.runs.len() as u64),
                    );
                }
            }
        }
        Arm::V5a => {
            for blk in blocks {
                build_tables_v5(blk, &mut sc.v5a);
                if mode == Mode::A2 {
                    checksum ^= sc.v5a.tables[0].lut[0];
                    continue;
                }
                sc.sb.clear_keep();
                sc.sb.reserve_block(blk.n_sel * GROUP + 16);
                let mut sink = OutSink::U8(&mut sc.sb);
                let end_bit =
                    decode_block_v5(blk, data, &mut sc.v5a, &mut sink).expect("v5a decode");
                total_handover += sc.sb.handover_bytes();
                checksum = checksum.wrapping_add(end_bit ^ (sc.sb.bytes.len() as u64));
                if mode == Mode::Full {
                    let n = mtf_c1_u8(
                        &blk.seq_to_unseq,
                        blk.max_len,
                        blk.takes_runs,
                        &sc.sb,
                        &mut sc.mtf,
                    )
                    .expect("v5a mtf");
                    checksum = checksum.wrapping_add(
                        (n as u64) ^ (sc.mtf.counts[0] as u64) ^ (sc.mtf.runs.len() as u64),
                    );
                }
            }
        }
        Arm::V5b => {
            for blk in blocks {
                build_tables_v5(blk, &mut sc.v5b);
                if mode == Mode::A2 {
                    checksum ^= sc.v5b.tables[0].lut[0];
                    continue;
                }
                sc.sb.clear_keep();
                sc.sb.reserve_block(blk.n_sel * GROUP + 16);
                let mut sink = OutSink::U8(&mut sc.sb);
                let end_bit =
                    decode_block_v5(blk, data, &mut sc.v5b, &mut sink).expect("v5b decode");
                total_handover += sc.sb.handover_bytes();
                checksum = checksum.wrapping_add(end_bit ^ (sc.sb.bytes.len() as u64));
                if mode == Mode::Full {
                    let n = mtf_c1_u8(
                        &blk.seq_to_unseq,
                        blk.max_len,
                        blk.takes_runs,
                        &sc.sb,
                        &mut sc.mtf,
                    )
                    .expect("v5b mtf");
                    checksum = checksum.wrapping_add(
                        (n as u64) ^ (sc.mtf.counts[0] as u64) ^ (sc.mtf.runs.len() as u64),
                    );
                }
            }
        }
    }
    (checksum, total_handover)
}

fn cmd_verify(dir: &Path) {
    let corpora = load_corpora(dir, "all");
    let mut sc = AllScratch::default();
    let mut ref_mtf = MtfOut::default();
    let mut scalar_mtf = MtfOut::default();
    let mut total_blocks = 0usize;
    let mut total_syms = 0u64;
    let mut alpha258_blocks = 0usize;

    for (name, data, blocks) in &corpora {
        for blk in blocks {
            if blk.alpha == 258 {
                alpha258_blocks += 1;
            }
            // C0 reference
            build_tables_c0(blk, &mut sc.c0);
            sc.syms.clear();
            let mut sink0 = OutSink::U16(&mut sc.syms);
            let eb0 = decode_block_c0(blk, data, &mut sc.c0, &mut sink0).expect("c0");
            assert_eq!(eb0, blk.end_bit, "{name} blk {} C0 end_bit", blk.block_idx);
            assert_eq!(
                sc.syms, blk.ref_syms,
                "{name} blk {} C0 syms",
                blk.block_idx
            );
            let n0 = mtf_c0_u16(
                &blk.seq_to_unseq,
                blk.eob,
                blk.max_len,
                blk.takes_runs,
                &sc.syms,
                &mut ref_mtf,
            )
            .expect("c0 mtf");
            assert_eq!(n0, blk.ref_n, "{name} blk {} C0 n", blk.block_idx);

            // C1, V5a, V5b (SymBuf arms)
            for arm in [Arm::C1, Arm::V5a, Arm::V5b] {
                sc.sb.clear_keep();
                let mut sink = OutSink::U8(&mut sc.sb);
                let eb = match arm {
                    Arm::C1 => decode_block_c0(blk, data, &mut sc.c0, &mut sink).expect("c1"),
                    Arm::V5a => {
                        build_tables_v5(blk, &mut sc.v5a);
                        decode_block_v5(blk, data, &mut sc.v5a, &mut sink).expect("v5a")
                    }
                    Arm::V5b => {
                        build_tables_v5(blk, &mut sc.v5b);
                        decode_block_v5(blk, data, &mut sc.v5b, &mut sink).expect("v5b")
                    }
                    _ => unreachable!(),
                };
                assert_eq!(
                    eb,
                    blk.end_bit,
                    "{name} blk {} {} end_bit",
                    blk.block_idx,
                    arm.name()
                );
                assert_eq!(
                    sc.sb.to_u16_vec(),
                    blk.ref_syms,
                    "{name} blk {} {} syms",
                    blk.block_idx,
                    arm.name()
                );
                let n = mtf_c1_u8(
                    &blk.seq_to_unseq,
                    blk.max_len,
                    blk.takes_runs,
                    &sc.sb,
                    &mut sc.mtf,
                )
                .expect("u8 mtf");
                assert_eq!(n, n0);
                assert_eq!(
                    sc.mtf.counts,
                    ref_mtf.counts,
                    "{name} blk {} {} counts",
                    blk.block_idx,
                    arm.name()
                );
                if blk.takes_runs {
                    assert_eq!(
                        sc.mtf.runs,
                        ref_mtf.runs,
                        "{name} blk {} {} runs",
                        blk.block_idx,
                        arm.name()
                    );
                } else {
                    assert_eq!(
                        sc.mtf.ll,
                        ref_mtf.ll,
                        "{name} blk {} {} ll",
                        blk.block_idx,
                        arm.name()
                    );
                }
            }

            // V1, V2, V3, V4a, V4b (BitmapBuf arms)
            for arm in [Arm::V1, Arm::V2, Arm::V3, Arm::V4a, Arm::V4b] {
                sc.bmp.clear_keep();
                let eb = match arm {
                    Arm::V1 => {
                        build_tables_v1(blk, &mut sc.v1);
                        decode_block_v1(blk, data, &mut sc.v1, &mut sc.bmp).expect("v1")
                    }
                    Arm::V2 => {
                        build_tables_bmp(blk, &mut sc.v2);
                        decode_block_bmp(blk, data, &mut sc.v2, &mut sc.bmp).expect("v2")
                    }
                    Arm::V3 => {
                        build_tables_bmp(blk, &mut sc.v3);
                        decode_block_bmp(blk, data, &mut sc.v3, &mut sc.bmp).expect("v3")
                    }
                    Arm::V4a => {
                        build_tables_v4(blk, &mut sc.v4a);
                        decode_block_v4(blk, data, &mut sc.v4a, &mut sc.bmp).expect("v4a")
                    }
                    Arm::V4b => {
                        build_tables_v4(blk, &mut sc.v4b);
                        decode_block_v4(blk, data, &mut sc.v4b, &mut sc.bmp).expect("v4b")
                    }
                    _ => unreachable!(),
                };
                assert_eq!(
                    eb,
                    blk.end_bit,
                    "{name} blk {} {} end_bit",
                    blk.block_idx,
                    arm.name()
                );
                assert_eq!(
                    sc.bmp.to_u16_vec(blk.eob),
                    blk.ref_syms,
                    "{name} blk {} {} syms",
                    blk.block_idx,
                    arm.name()
                );
                // Check AVX2 MTF on exact same `takes_runs` route as C0
                let n = mtf_dense(
                    &blk.seq_to_unseq,
                    blk.max_len,
                    blk.takes_runs,
                    &sc.bmp,
                    &mut sc.mtf,
                )
                .expect("dense mtf");
                assert_eq!(n, n0, "{name} blk {} {} n", blk.block_idx, arm.name());
                assert_eq!(
                    sc.mtf.counts,
                    ref_mtf.counts,
                    "{name} blk {} {} counts",
                    blk.block_idx,
                    arm.name()
                );
                if blk.takes_runs {
                    assert_eq!(
                        sc.mtf.runs,
                        ref_mtf.runs,
                        "{name} blk {} {} runs",
                        blk.block_idx,
                        arm.name()
                    );
                    if arm == Arm::V2 {
                        // Also check portable safe scalar verifier matches AVX2 record-for-record!
                        let ns = front_scalar_dense(
                            &blk.seq_to_unseq,
                            blk.max_len,
                            &sc.bmp,
                            &mut scalar_mtf,
                        )
                        .expect("scalar dense");
                        assert_eq!(ns, n0);
                        assert_eq!(scalar_mtf.runs, ref_mtf.runs);
                        assert_eq!(scalar_mtf.counts, ref_mtf.counts);
                    }
                } else {
                    assert_eq!(
                        sc.mtf.ll,
                        ref_mtf.ll,
                        "{name} blk {} {} ll",
                        blk.block_idx,
                        arm.name()
                    );
                }
            }
            total_blocks += 1;
            total_syms += blk.ref_syms.len() as u64;
        }
        println!(
            "VERIFY PASS: {:14} ({:3} blocks, {:>10} syms)",
            name,
            blocks.len(),
            blocks.iter().map(|b| b.ref_syms.len() as u64).sum::<u64>()
        );
    }

    // Synthetic adversarial & malformed checks
    verify_adversarial();

    println!(
        "ALL VERIFY CHECKS PASSED: {total_blocks} blocks ({alpha258_blocks} alpha==258), {total_syms} total syms, 0 mismatches."
    );
}

fn verify_adversarial() {
    // 1. Synthetic alpha == 258 (all 256 bytes active -> SYM256 frequent!), cross-word & cross-selector runs
    let mut raw = Vec::with_capacity(200_000);
    for i in 0..200_000usize {
        if i % 100 < 60 {
            raw.push((i / 100) as u8); // long runs triggering multi-symbol RUNA/RUNB
        } else {
            raw.push(((i * 37 + 13) & 255) as u8); // exercises all 256 byte values incl MTF rank 255 -> SYM256!
        }
    }
    let bz2_bytes = compress_bzip2(&raw);
    let blocks = parse_corpus(&bz2_bytes);
    assert!(
        blocks.iter().any(|b| b.alpha == 258),
        "adversarial stream must exercise alpha == 258"
    );
    let mut sc = AllScratch::default();
    let mut ref_mtf = MtfOut::default();
    for blk in &blocks {
        build_tables_c0(blk, &mut sc.c0);
        sc.syms.clear();
        let mut s0 = OutSink::U16(&mut sc.syms);
        let eb0 = decode_block_c0(blk, &bz2_bytes, &mut sc.c0, &mut s0).expect("adv c0");
        let n0 = mtf_c0_u16(
            &blk.seq_to_unseq,
            blk.eob,
            blk.max_len,
            blk.takes_runs,
            &sc.syms,
            &mut ref_mtf,
        )
        .expect("adv c0 mtf");

        for arm in [Arm::V5a, Arm::V5b] {
            sc.sb.clear_keep();
            let mut sink = OutSink::U8(&mut sc.sb);
            let eb = match arm {
                Arm::V5a => {
                    build_tables_v5(blk, &mut sc.v5a);
                    decode_block_v5(blk, &bz2_bytes, &mut sc.v5a, &mut sink).expect("adv v5a")
                }
                Arm::V5b => {
                    build_tables_v5(blk, &mut sc.v5b);
                    decode_block_v5(blk, &bz2_bytes, &mut sc.v5b, &mut sink).expect("adv v5b")
                }
                _ => unreachable!(),
            };
            assert_eq!(eb, eb0);
            assert_eq!(sc.sb.to_u16_vec(), blk.ref_syms);
            let n = mtf_c1_u8(
                &blk.seq_to_unseq,
                blk.max_len,
                blk.takes_runs,
                &sc.sb,
                &mut sc.mtf,
            )
            .expect("adv u8 mtf");
            assert_eq!(n, n0);
            assert_eq!(sc.mtf.counts, ref_mtf.counts);
            if blk.takes_runs {
                assert_eq!(sc.mtf.runs, ref_mtf.runs);
            } else {
                assert_eq!(sc.mtf.ll, ref_mtf.ll);
            }
        }

        for arm in [Arm::V1, Arm::V2, Arm::V3, Arm::V4a, Arm::V4b] {
            sc.bmp.clear_keep();
            let eb = match arm {
                Arm::V1 => {
                    build_tables_v1(blk, &mut sc.v1);
                    decode_block_v1(blk, &bz2_bytes, &mut sc.v1, &mut sc.bmp).expect("adv v1")
                }
                Arm::V2 => {
                    build_tables_bmp(blk, &mut sc.v2);
                    decode_block_bmp(blk, &bz2_bytes, &mut sc.v2, &mut sc.bmp).expect("adv v2")
                }
                Arm::V3 => {
                    build_tables_bmp(blk, &mut sc.v3);
                    decode_block_bmp(blk, &bz2_bytes, &mut sc.v3, &mut sc.bmp).expect("adv v3")
                }
                Arm::V4a => {
                    build_tables_v4(blk, &mut sc.v4a);
                    decode_block_v4(blk, &bz2_bytes, &mut sc.v4a, &mut sc.bmp).expect("adv v4a")
                }
                Arm::V4b => {
                    build_tables_v4(blk, &mut sc.v4b);
                    decode_block_v4(blk, &bz2_bytes, &mut sc.v4b, &mut sc.bmp).expect("adv v4b")
                }
                _ => unreachable!(),
            };
            assert_eq!(eb, eb0);
            assert_eq!(sc.bmp.to_u16_vec(blk.eob), blk.ref_syms);
            let n = mtf_dense(
                &blk.seq_to_unseq,
                blk.max_len,
                blk.takes_runs,
                &sc.bmp,
                &mut sc.mtf,
            )
            .expect("adv dense mtf");
            assert_eq!(n, n0);
            assert_eq!(sc.mtf.counts, ref_mtf.counts);
            if blk.takes_runs {
                assert_eq!(sc.mtf.runs, ref_mtf.runs);
            } else {
                assert_eq!(sc.mtf.ll, ref_mtf.ll);
            }
        }
    }

    // 2. Malformed: SelectorOverrun (truncate runs to 1 group on a multi-group block)
    let mut bad_blk = blocks[0].clone();
    bad_blk.runs = vec![(bad_blk.runs[0].0, 1)];
    for arm in [
        Arm::V1,
        Arm::V2,
        Arm::V3,
        Arm::V4a,
        Arm::V4b,
        Arm::V5a,
        Arm::V5b,
    ] {
        sc.bmp.clear_keep();
        sc.sb.clear_keep();
        let err = match arm {
            Arm::V1 => {
                build_tables_v1(&bad_blk, &mut sc.v1);
                decode_block_v1(&bad_blk, &bz2_bytes, &mut sc.v1, &mut sc.bmp)
            }
            Arm::V2 => {
                build_tables_bmp(&bad_blk, &mut sc.v2);
                decode_block_bmp(&bad_blk, &bz2_bytes, &mut sc.v2, &mut sc.bmp)
            }
            Arm::V3 => {
                build_tables_bmp(&bad_blk, &mut sc.v3);
                decode_block_bmp(&bad_blk, &bz2_bytes, &mut sc.v3, &mut sc.bmp)
            }
            Arm::V4a => {
                build_tables_v4(&bad_blk, &mut sc.v4a);
                decode_block_v4(&bad_blk, &bz2_bytes, &mut sc.v4a, &mut sc.bmp)
            }
            Arm::V4b => {
                build_tables_v4(&bad_blk, &mut sc.v4b);
                decode_block_v4(&bad_blk, &bz2_bytes, &mut sc.v4b, &mut sc.bmp)
            }
            Arm::V5a => {
                build_tables_v5(&bad_blk, &mut sc.v5a);
                let mut sink = OutSink::U8(&mut sc.sb);
                decode_block_v5(&bad_blk, &bz2_bytes, &mut sc.v5a, &mut sink)
            }
            Arm::V5b => {
                build_tables_v5(&bad_blk, &mut sc.v5b);
                let mut sink = OutSink::U8(&mut sc.sb);
                decode_block_v5(&bad_blk, &bz2_bytes, &mut sc.v5b, &mut sink)
            }
            _ => unreachable!(),
        };
        assert_eq!(err, Err(ErrorKind::SelectorOverrun));
    }

    // 3. Malformed: Truncated payload
    let trunc = &bz2_bytes[..bz2_bytes
        .len()
        .min((blocks[0].payload_bit / 8) as usize + 4)];
    for arm in [
        Arm::V1,
        Arm::V2,
        Arm::V3,
        Arm::V4a,
        Arm::V4b,
        Arm::V5a,
        Arm::V5b,
    ] {
        sc.bmp.clear_keep();
        sc.sb.clear_keep();
        let err = match arm {
            Arm::V1 => {
                build_tables_v1(&blocks[0], &mut sc.v1);
                decode_block_v1(&blocks[0], trunc, &mut sc.v1, &mut sc.bmp)
            }
            Arm::V2 => {
                build_tables_bmp(&blocks[0], &mut sc.v2);
                decode_block_bmp(&blocks[0], trunc, &mut sc.v2, &mut sc.bmp)
            }
            Arm::V3 => {
                build_tables_bmp(&blocks[0], &mut sc.v3);
                decode_block_bmp(&blocks[0], trunc, &mut sc.v3, &mut sc.bmp)
            }
            Arm::V4a => {
                build_tables_v4(&blocks[0], &mut sc.v4a);
                decode_block_v4(&blocks[0], trunc, &mut sc.v4a, &mut sc.bmp)
            }
            Arm::V4b => {
                build_tables_v4(&blocks[0], &mut sc.v4b);
                decode_block_v4(&blocks[0], trunc, &mut sc.v4b, &mut sc.bmp)
            }
            Arm::V5a => {
                build_tables_v5(&blocks[0], &mut sc.v5a);
                let mut sink = OutSink::U8(&mut sc.sb);
                decode_block_v5(&blocks[0], trunc, &mut sc.v5a, &mut sink)
            }
            Arm::V5b => {
                build_tables_v5(&blocks[0], &mut sc.v5b);
                let mut sink = OutSink::U8(&mut sc.sb);
                decode_block_v5(&blocks[0], trunc, &mut sc.v5b, &mut sink)
            }
            _ => unreachable!(),
        };
        assert!(
            err.is_err(),
            "truncated stream must error for {}",
            arm.name()
        );
    }

    // 4. Malformed: RunTooLong (23 consecutive RUNA symbols in BitmapBuf)
    let long_run = BitmapBuf {
        end: 23,
        lit: vec![0, 0, 0],
        one: vec![1u64 << 23, 0, 0],
        ..Default::default()
    };
    let s2u: [u8; 256] = std::array::from_fn(|i| i as u8);
    assert_eq!(
        front_scalar_dense(&s2u, 900_000, &long_run, &mut sc.mtf),
        Err(ErrorKind::RunTooLong)
    );
    println!("ADVERSARIAL & MALFORMED PASS: alpha==258, SelectorOverrun, Truncated, RunTooLong.");
}

fn compress_bzip2(raw: &[u8]) -> Vec<u8> {
    use std::process::{Command, Stdio};
    let mut child = Command::new("bzip2")
        .arg("-9")
        .arg("-c")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn bzip2");
    child.stdin.take().unwrap().write_all(raw).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    out.stdout
}

fn cmd_census(dir: &Path, split: &str) {
    let corpora = load_corpora(dir, split);
    let mut sc = AllScratch::default();
    println!(
        "{:<16} {:>4} {:>5} {:>10} {:>6} | {:>10} {:>5} | {:>10} {:>5} {:>6} | {:>10} {:>5} {:>6} | {:>10} {:>5} {:>6} | {:>10} {:>5} {:>6} | {:>6}",
        "corpus", "blks", "utbl", "syms", "run%",
        "C0_lkp", "s/lk",
        "V2_lkp", "s/lk", "vsC0",
        "V3_lkp", "s/lk", "vsC0",
        "V5a_lkp", "s/lk", "vsC0",
        "V5b_lkp", "s/lk", "vsC0",
        "hb/C0"
    );
    for (name, data, blocks) in &corpora {
        let mut syms = 0u64;
        let mut run_syms = 0u64;
        let mut used_tbl_sum = 0u64;
        let (mut c0_lkp, mut v2_lkp, mut v3_lkp, mut v5a_lkp, mut v5b_lkp) =
            (0u64, 0u64, 0u64, 0u64, 0u64);
        let (mut c0_hb, mut bmp_hb) = (0usize, 0usize);

        for blk in blocks {
            used_tbl_sum += blk.used_groups.count_ones() as u64;
            for &s in &blk.ref_syms {
                if s != blk.eob {
                    syms += 1;
                    if s <= 1 {
                        run_syms += 1;
                    }
                }
            }
            c0_hb += blk.ref_syms.len() * 2;
            build_tables_c0(blk, &mut sc.c0);
            let mut r = Reg::at(data, blk.payload_bit);
            for &(g, n) in &blk.runs {
                let (lk, _, _, eob) =
                    sc.c0.tables[g as usize].census_run(&mut r, data, n as usize * GROUP);
                c0_lkp += lk;
                if eob {
                    break;
                }
            }

            build_tables_bmp(blk, &mut sc.v2);
            let mut r = Reg::at(data, blk.payload_bit);
            for &(g, n) in &blk.runs {
                let (lk, _, _, eob) =
                    sc.v2.tables[g as usize].census_run(&mut r, data, n as usize * GROUP);
                v2_lkp += lk;
                if eob {
                    break;
                }
            }

            build_tables_bmp(blk, &mut sc.v3);
            let mut r = Reg::at(data, blk.payload_bit);
            for &(g, n) in &blk.runs {
                let (lk, _, _, eob) =
                    sc.v3.tables[g as usize].census_run(&mut r, data, n as usize * GROUP);
                v3_lkp += lk;
                if eob {
                    break;
                }
            }

            build_tables_v5(blk, &mut sc.v5a);
            let mut r = Reg::at(data, blk.payload_bit);
            for &(g, n) in &blk.runs {
                let (lk, _, _, eob) =
                    sc.v5a.tables[g as usize].census_run(&mut r, data, n as usize * GROUP);
                v5a_lkp += lk;
                if eob {
                    break;
                }
            }

            build_tables_v5(blk, &mut sc.v5b);
            let mut r = Reg::at(data, blk.payload_bit);
            for &(g, n) in &blk.runs {
                let (lk, _, _, eob) =
                    sc.v5b.tables[g as usize].census_run(&mut r, data, n as usize * GROUP);
                v5b_lkp += lk;
                if eob {
                    break;
                }
            }

            sc.bmp.clear_keep();
            decode_block_bmp(blk, data, &mut sc.v2, &mut sc.bmp).expect("census bmp");
            bmp_hb += sc.bmp.handover_bytes();
        }
        let blks = blocks.len().max(1);
        println!(
            "{:<16} {:>4} {:>5.2} {:>10} {:>5.1}% | {:>10} {:>5.2} | {:>10} {:>5.2} {:>5.3}x | {:>10} {:>5.2} {:>5.3}x | {:>10} {:>5.2} {:>5.3}x | {:>10} {:>5.2} {:>5.3}x | {:>5.3}x",
            name,
            blks,
            used_tbl_sum as f64 / blks as f64,
            syms,
            100.0 * run_syms as f64 / syms.max(1) as f64,
            c0_lkp,
            syms as f64 / c0_lkp.max(1) as f64,
            v2_lkp,
            syms as f64 / v2_lkp.max(1) as f64,
            v2_lkp as f64 / c0_lkp.max(1) as f64,
            v3_lkp,
            syms as f64 / v3_lkp.max(1) as f64,
            v3_lkp as f64 / c0_lkp.max(1) as f64,
            v5a_lkp,
            syms as f64 / v5a_lkp.max(1) as f64,
            v5a_lkp as f64 / c0_lkp.max(1) as f64,
            v5b_lkp,
            syms as f64 / v5b_lkp.max(1) as f64,
            v5b_lkp as f64 / c0_lkp.max(1) as f64,
            bmp_hb as f64 / c0_hb.max(1) as f64,
        );
    }
}

fn evict_l3(buf: &mut [u8]) -> u64 {
    let mut acc = 0u64;
    for chunk in buf.as_chunks_mut::<64>().0 {
        chunk[0] = chunk[0].wrapping_add(1);
        acc = acc.wrapping_add(chunk[0] as u64);
    }
    std::hint::black_box(acc)
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

fn bootstrap_ratio_ci(cand: &[f64], base: &[f64]) -> (f64, f64, f64, f64, f64, usize) {
    let n = cand.len();
    let ratios: Vec<f64> = cand.iter().zip(base).map(|(c, b)| c / b).collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0).count();
    let min_r = ratios.iter().copied().fold(f64::INFINITY, f64::min);
    let max_r = ratios.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let med = median(&mut ratios.clone());
    let mut rng: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut boot = Vec::with_capacity(2000);
    let mut sample = vec![0.0f64; n];
    for _ in 0..2000 {
        for s in &mut sample {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            *s = ratios[(rng as usize) % n];
        }
        boot.push(median(&mut sample));
    }
    boot.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (med, boot[50], boot[1950], min_r, max_r, wins)
}

fn cmd_bench(
    dir: &Path,
    split: &str,
    mode: Mode,
    rounds: usize,
    cold_mb: usize,
    arms: &[Arm],
    tsv_path: Option<&Path>,
) {
    let corpora = load_corpora(dir, split);
    let mut sc = AllScratch::default();
    let mut evict_buf = if cold_mb > 0 {
        vec![0u8; cold_mb * 1024 * 1024]
    } else {
        Vec::new()
    };
    let regime = if cold_mb > 0 {
        format!("cold{cold_mb}")
    } else {
        "warm".to_string()
    };

    let mut tsv = tsv_path.map(|p| {
        let mut f = File::create(p).expect("create tsv");
        writeln!(
            f,
            "corpus\tsplit\tregime\tmode\tround\tarm\tcpu_ms\twall_ms\thandover_bytes\tchecksum"
        )
        .unwrap();
        f
    });

    println!(
        "=== BENCH mode={} split={} regime={} rounds={} arms={} ===",
        mode.name(),
        split,
        regime,
        rounds,
        arms.iter().map(|a| a.name()).collect::<Vec<_>>().join(",")
    );

    let c1_idx = arms.iter().position(|&a| a == Arm::C1);

    for (cname, data, blocks) in &corpora {
        // Warmup 1 pass per arm
        for &arm in arms {
            let _ = std::hint::black_box(run_arm_pass(arm, mode, data, blocks, &mut sc));
        }

        // Scale tiny corpora so each timed pass takes >= ~5 ms for clean CPU resolution
        let total_syms: usize = blocks.iter().map(|b| b.ref_syms.len()).sum();
        let reps: usize = if total_syms < 50_000 {
            64
        } else if total_syms < 500_000 {
            8
        } else if total_syms < 2_000_000 {
            2
        } else {
            1
        };

        let mut cpu_times: Vec<Vec<f64>> = (0..arms.len()).map(|_| vec![0.0; rounds]).collect();
        let mut hbytes = vec![0usize; arms.len()];

        #[allow(clippy::needless_range_loop)]
        for r in 0..rounds {
            for k in 0..arms.len() {
                let ai = (r + k) % arms.len();
                let arm = arms[ai];
                if !evict_buf.is_empty() {
                    evict_l3(&mut evict_buf);
                }
                let c0 = thread_cpu_ns();
                let w0 = Instant::now();
                let mut chk = 0u64;
                let mut hb = 0usize;
                for _ in 0..reps {
                    let (ck, h) = run_arm_pass(arm, mode, data, blocks, &mut sc);
                    chk ^= ck;
                    hb = h;
                }
                let wall_ms = w0.elapsed().as_secs_f64() * 1000.0 / reps as f64;
                let cpu_ms = (thread_cpu_ns() - c0) as f64 / 1_000_000.0 / reps as f64;
                std::hint::black_box(chk);
                cpu_times[ai][r] = cpu_ms;
                hbytes[ai] = hb;
                if let Some(ref mut f) = tsv {
                    writeln!(
                        f,
                        "{cname}\t{split}\t{regime}\t{}\t{r}\t{}\t{cpu_ms:.6}\t{wall_ms:.6}\t{hb}\t{chk}",
                        mode.name(),
                        arm.name()
                    )
                    .unwrap();
                }
            }
        }

        let c0_med = median(&mut cpu_times[0].clone());
        println!(
            "\nCorpus: {cname} (reps={reps}, {} med={c0_med:.3} ms, handover={:.1} KiB)",
            arms[0].name(),
            hbytes[0] as f64 / 1024.0
        );
        for (ai, &arm) in arms.iter().enumerate() {
            let med_ms = median(&mut cpu_times[ai].clone());
            if ai == 0 {
                let min_v = cpu_times[0].iter().copied().fold(f64::INFINITY, f64::min);
                let max_v = cpu_times[0]
                    .iter()
                    .copied()
                    .fold(f64::NEG_INFINITY, f64::max);
                println!(
                    "  {:<16} {:>8.3} ms  1.0000x  spread={:.4}  hb={:>7.1} KiB",
                    arm.name(),
                    med_ms,
                    max_v / min_v.max(1e-9),
                    hbytes[ai] as f64 / 1024.0
                );
            } else {
                let (rat, lo, hi, mn, mx, wins) = bootstrap_ratio_ci(&cpu_times[ai], &cpu_times[0]);
                let vs_c1 = if let Some(ci) = c1_idx {
                    if ai != ci {
                        let (r1, l1, h1, _, _, w1) =
                            bootstrap_ratio_ci(&cpu_times[ai], &cpu_times[ci]);
                        format!(" | vsC1={r1:.4}x [{l1:.4},{h1:.4}] w={w1:>2}/{rounds}")
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                };
                println!(
                    "  {:<16} {:>8.3} ms  {:.4}x [{:.4}, {:.4}] [{:.4}..{:.4}] w={:>2}/{}  hb={:>7.1}K ({:.3}x){}",
                    arm.name(),
                    med_ms,
                    rat,
                    lo,
                    hi,
                    mn,
                    mx,
                    wins,
                    rounds,
                    hbytes[ai] as f64 / 1024.0,
                    hbytes[ai] as f64 / hbytes[0].max(1) as f64,
                    vs_c1
                );
            }
        }
    }
}

fn cmd_callgrind(dir: &Path, split: &str, corpus_filter: &str, arm: Arm, mode: Mode) {
    let corpora = load_corpora(dir, split);
    let mut sc = AllScratch::default();
    for (name, data, blocks) in &corpora {
        if name != corpus_filter {
            continue;
        }
        let (chk, hb) = run_arm_pass(arm, mode, data, blocks, &mut sc);
        println!(
            "CALLGRIND {name} {} {} chk={chk} handover_bytes={hb}",
            arm.name(),
            mode.name()
        );
        return;
    }
    panic!("corpus {corpus_filter} not found");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!(
            "Usage:\n  {} verify <CORPUS_DIR>\n  {} census <CORPUS_DIR> [dev|heldout|all]\n  {} bench <CORPUS_DIR> [--split dev|heldout|all] [--mode a2|scan|full] [--rounds N] [--cold MB] [--arms a,b,...] [--tsv PATH]\n  {} callgrind <CORPUS_DIR> <SPLIT> <CORPUS_NAME> <ARM> <MODE>",
            args[0], args[0], args[0], args[0]
        );
        std::process::exit(1);
    }
    let dir = Path::new(&args[2]);
    match args[1].as_str() {
        "verify" => cmd_verify(dir),
        "census" => {
            let split = args.get(3).map(|s| s.as_str()).unwrap_or("dev");
            cmd_census(dir, split);
        }
        "bench" => {
            let mut split = "dev";
            let mut mode = Mode::Full;
            let mut rounds = 11usize;
            let mut cold_mb = 0usize;
            let mut arms = vec![Arm::C0, Arm::C1, Arm::V4a, Arm::V4b, Arm::V5a, Arm::V5b];
            let mut tsv: Option<&Path> = None;
            let mut i = 3usize;
            while i < args.len() {
                match args[i].as_str() {
                    "--split" => {
                        split = &args[i + 1];
                        i += 2;
                    }
                    "--mode" => {
                        mode = Mode::parse(&args[i + 1]);
                        i += 2;
                    }
                    "--rounds" => {
                        rounds = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--cold" => {
                        cold_mb = args[i + 1].parse().unwrap();
                        i += 2;
                    }
                    "--arms" => {
                        arms = args[i + 1].split(',').map(Arm::parse).collect();
                        i += 2;
                    }
                    "--tsv" => {
                        tsv = Some(Path::new(&args[i + 1]));
                        i += 2;
                    }
                    other => panic!("unknown arg: {other}"),
                }
            }
            cmd_bench(dir, split, mode, rounds, cold_mb, &arms, tsv);
        }
        "callgrind" => {
            let split = &args[3];
            let corpus_name = &args[4];
            let arm = Arm::parse(&args[5]);
            let mode = Mode::parse(&args[6]);
            cmd_callgrind(dir, split, corpus_name, arm, mode);
        }
        other => panic!("unknown subcommand: {other}"),
    }
}
